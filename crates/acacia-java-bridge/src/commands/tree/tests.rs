//! acacia's `Commands` against the hand encoder this replaced (kept here as the reference): same frame, byte for byte.

use super::*;

fn var_int(out: &mut Vec<u8>, mut v: u32) {
    while v >= 0x80 {
        out.push(v as u8 & 0x7F | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn string(out: &mut Vec<u8>, text: &str) {
    var_int(out, text.len() as u32);
    out.extend(text.as_bytes());
}

/// The registry id, then the options, as the old encoder wrote them (`minecraft:command_argument_type` ids).
fn old_parser(parser: Parser, out: &mut Vec<u8>) {
    let (id, options): (u32, &[u8]) = match parser {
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

fn old_frame(tree: &Tree) -> Vec<u8> {
    let mut out = Vec::new();
    var_int(&mut out, 16);
    var_int(&mut out, tree.nodes.len() as u32);
    for node in &tree.nodes {
        let kind = match &node.kind {
            None => 0,
            Some(Kind::Literal(_)) => 1,
            Some(Kind::Argument(..)) => 2,
        };
        out.push(kind | if node.executable { 4 } else { 0 } | if node.redirect.is_some() { 8 } else { 0 });
        var_int(&mut out, node.children.len() as u32);
        node.children.iter().for_each(|&child| var_int(&mut out, child as u32));
        if let Some(target) = node.redirect {
            var_int(&mut out, target as u32);
        }
        match &node.kind {
            None => {}
            Some(Kind::Literal(text)) => string(&mut out, text),
            Some(Kind::Argument(name, parser)) => {
                string(&mut out, name);
                old_parser(*parser, &mut out);
            }
        }
    }
    var_int(&mut out, Tree::ROOT as u32);
    out
}

#[test]
fn the_frame_is_what_the_hand_encoder_wrote() {
    let mut tree = Tree::default();
    let kinds = [
        Kind::Argument("a".into(), Parser::Float),
        Kind::Argument("b".into(), Parser::Integer),
        Kind::Argument("c".into(), Parser::Word),
        Kind::Argument("d".into(), Parser::Quotable),
        Kind::Argument("e".into(), Parser::Greedy),
        Kind::Argument("f".into(), Parser::Entity),
        Kind::Argument("g".into(), Parser::Vec3),
        Kind::Argument("h".into(), Parser::Message),
    ];
    let root = tree.add(&[Tree::ROOT], Kind::Literal("cmd".into()));
    let mut frontier = root.clone();
    for kind in kinds {
        frontier = tree.add(&frontier, kind);
    }
    tree.set_executable(&frontier);
    tree.set_executable(&root);
    assert!(tree.alias("c2", root[0]));
    assert_eq!(tree.frame(), old_frame(&tree));
}
