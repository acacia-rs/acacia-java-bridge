//! A Brigadier command tree and its `ClientboundCommandsPacket` encoding (javap of vanilla 26.3:
//! `list<Entry>`, root index; `Entry` = flags byte, children VarInts, optional redirect, then the literal's text or
//! the argument's name, parser registry id and parser options).

use crate::wire::var_int;

/// `play/clientbound` id of `minecraft:commands` in the 26.3 server's reports/packets.json.
pub(super) const COMMANDS_ID: u32 = 16;

const LITERAL: u8 = 1;
const ARGUMENT: u8 = 2;
const EXECUTABLE: u8 = 4;
const REDIRECT: u8 = 8;

/// The parsers the bridge uses. Registry ids are `minecraft:command_argument_type` in reports/registries.json.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parser {
    Integer,
    Float,
    /// One word.
    Word,
    /// One word or a quoted string.
    Quotable,
    /// The rest of the line.
    Greedy,
    Entity,
    /// Three coordinates; the client's `~` and `^` forms are accepted too.
    Vec3,
    /// Selectors and text up to the end; the only parser whose arguments the client signs.
    Message,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Literal(String),
    Argument(String, Parser),
}

impl Kind {
    pub fn name(&self) -> &str {
        match self {
            Kind::Literal(name) | Kind::Argument(name, _) => name,
        }
    }
}

#[derive(Debug)]
struct Node {
    kind: Option<Kind>,
    executable: bool,
    redirect: Option<usize>,
    children: Vec<usize>,
}

#[derive(Debug)]
pub struct Tree {
    nodes: Vec<Node>,
}

impl Default for Tree {
    fn default() -> Self {
        Self { nodes: vec![Node { kind: None, executable: false, redirect: None, children: Vec::new() }] }
    }
}

impl Tree {
    pub const ROOT: usize = 0;

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn child_named(&self, parent: usize, name: &str) -> Option<usize> {
        self.nodes[parent].children.iter().copied().find(|&c| self.nodes[c].kind.as_ref().is_some_and(|k| k.name() == name))
    }

    /// `kind` under every parent, as one node shared by the parents that have none yet; a parent that already has
    /// an equal child keeps it. Returns the distinct nodes now reachable. Sharing makes a later parameter hang off
    /// all of an enum's values at once, at the price of mixing overloads that merge (the tree accepts a superset).
    /// An argument whose name a parent already uses for another kind is renamed; a clashing literal skips that
    /// parent (Brigadier fuses same-named children).
    pub fn add(&mut self, parents: &[usize], mut kind: Kind) -> Vec<usize> {
        if let Kind::Argument(base, parser) = kind.clone() {
            let clashes = |tree: &Self, k: &Kind| parents.iter().any(|&p| tree.child_named(p, k.name()).is_some_and(|c| tree.nodes[c].kind.as_ref() != Some(k)));
            let mut n = 1;
            while clashes(self, &kind) {
                n += 1;
                kind = Kind::Argument(format!("{base}_{n}"), parser);
            }
        }
        let (mut out, mut fresh) = (Vec::new(), None);
        for &parent in parents {
            let node = match self.child_named(parent, kind.name()) {
                Some(existing) if self.nodes[existing].kind.as_ref() == Some(&kind) => existing,
                Some(_) => continue,
                None => *fresh.get_or_insert_with(|| self.push(kind.clone())),
            };
            if !self.nodes[parent].children.contains(&node) {
                self.nodes[parent].children.push(node);
            }
            if !out.contains(&node) {
                out.push(node);
            }
        }
        out
    }

    fn push(&mut self, kind: Kind) -> usize {
        self.nodes.push(Node { kind: Some(kind), executable: false, redirect: None, children: Vec::new() });
        self.nodes.len() - 1
    }

    pub fn set_executable(&mut self, nodes: &[usize]) {
        for &n in nodes {
            self.nodes[n].executable = true;
        }
    }

    /// A root literal that continues as `target` (vanilla registers its aliases this way). False if the name is taken.
    pub fn alias(&mut self, name: &str, target: usize) -> bool {
        if self.child_named(Self::ROOT, name).is_some() {
            return false;
        }
        let node = self.push(Kind::Literal(name.to_owned()));
        self.nodes[node].redirect = Some(target);
        self.nodes[Self::ROOT].children.push(node);
        true
    }

    pub fn frame(&self) -> Vec<u8> {
        let mut out = Vec::new();
        var_int(&mut out, COMMANDS_ID);
        var_int(&mut out, self.nodes.len() as u32);
        for node in &self.nodes {
            node.write(&mut out);
        }
        var_int(&mut out, Self::ROOT as u32);
        out
    }
}

fn string(out: &mut Vec<u8>, text: &str) {
    var_int(out, text.len() as u32);
    out.extend(text.as_bytes());
}

impl Node {
    fn write(&self, out: &mut Vec<u8>) {
        let kind = match &self.kind {
            None => 0,
            Some(Kind::Literal(_)) => LITERAL,
            Some(Kind::Argument(..)) => ARGUMENT,
        };
        let flags = kind | if self.executable { EXECUTABLE } else { 0 } | if self.redirect.is_some() { REDIRECT } else { 0 };
        out.push(flags);
        var_int(out, self.children.len() as u32);
        for &child in &self.children {
            var_int(out, child as u32);
        }
        if let Some(target) = self.redirect {
            var_int(out, target as u32);
        }
        match &self.kind {
            None => {}
            Some(Kind::Literal(text)) => string(out, text),
            Some(Kind::Argument(name, parser)) => {
                string(out, name);
                parser.write(out);
            }
        }
    }
}

impl Parser {
    /// The registry id, then the parser's options (`ArgumentTypeInfo.serializeToNetwork`).
    fn write(self, out: &mut Vec<u8>) {
        let (id, options): (u32, &[u8]) = match self {
            Parser::Float => (1, &[0]),
            Parser::Integer => (3, &[0]),
            Parser::Word => (5, &[0]),
            Parser::Quotable => (5, &[1]),
            Parser::Greedy => (5, &[2]),
            Parser::Entity => (6, &[0]),
            Parser::Vec3 => (10, &[]),
            Parser::Message => (20, &[]),
        };
        var_int(out, id);
        out.extend(options);
    }
}
