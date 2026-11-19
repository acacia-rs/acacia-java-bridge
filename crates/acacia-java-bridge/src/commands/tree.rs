//! A Brigadier command tree built by the bridge, written as acacia's `Commands` packet (its node list encoding is
//! the codec's: javap of vanilla 26.3, see acacia-java-proto's `commands.rs`).

use acacia_java_proto::{
    ids::play::clientbound::COMMANDS,
    server::{
        frame::encode_packet,
        play::containers::{CommandNode, Commands, NodeKind, Parser as WireParser, StringKind},
    },
};

/// The parsers the bridge uses.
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

    pub fn commands(&self) -> Commands {
        let nodes = self
            .nodes
            .iter()
            .map(|node| CommandNode {
                kind: match &node.kind {
                    None => NodeKind::Root,
                    Some(Kind::Literal(text)) => NodeKind::Literal(text.clone()),
                    Some(Kind::Argument(name, parser)) => NodeKind::Argument { name: name.clone(), parser: parser.wire(), suggestions: None },
                },
                executable: node.executable,
                restricted: false,
                redirect: node.redirect.map(|target| target as i32),
                children: node.children.iter().map(|&child| child as i32).collect(),
            })
            .collect();
        Commands { nodes, root: Self::ROOT as i32 }
    }

    pub fn frame(&self) -> Vec<u8> {
        encode_packet(COMMANDS, &self.commands())
    }
}

#[cfg(test)]
mod tests;

impl Parser {
    fn wire(self) -> WireParser {
        match self {
            Parser::Float => WireParser::Float { min: None, max: None },
            Parser::Integer => WireParser::Integer { min: None, max: None },
            Parser::Word => WireParser::String(StringKind::SingleWord),
            Parser::Quotable => WireParser::String(StringKind::Quotable),
            Parser::Greedy => WireParser::String(StringKind::Greedy),
            Parser::Entity => WireParser::Entity { single: false, players_only: false },
            Parser::Vec3 => WireParser::Vec3,
            Parser::Message => WireParser::Message,
        }
    }
}
