//! Bedrock's `AvailableCommands` as the Java client's command tree (`ClientboundCommands`), so the chat box
//! completes and the client sees which arguments are messages (those it signs). The tree only advises: the client
//! sends any typed command on and BDS is the judge, so every mapping errs towards accepting more.
//!
//! Each command and alias is a root literal (aliases redirect), each overload a chain of its parameters:
//! - a one-value enum is a literal (a subcommand); a longer enum or a soft enum is its values as literals plus a
//!   word that takes any other value (Bedrock matches case-insensitively and its lists change);
//! - int and float are Brigadier's numbers, string is a quotable string, message (`/say`, `/me`, `/tell`) is
//!   `minecraft:message`, target is an entity (the client then also completes player names), positions are `vec3`;
//! - JSON, command and chained subcommands take the rest of the line; any other type is one word, or the
//!   rest of the line when it is the last parameter.

mod tree;

use acacia_bot::proto::{
    Packet, RawPacket,
    packets::{
        AvailableCommands, AvailableCommandsCommandDataItemOverloadsItemParametersItem as Param,
        AvailableCommandsCommandDataItemOverloadsItemParametersItemEnumType as EnumType,
    },
};
use tree::{Kind, Parser, Tree};

/// `value_type`s as the pooled BDS sends them, read off its live packet (sample parameters: `say message`, `clone begin`,
/// `camera position`, `tellraw raw json message`, `execute command`). acacia's codegen table (tools/codegen/data/protocol.json)
/// is a BDS version behind: its message is 55, JSON 62, command 75. The numbers move with the BDS version.
const INT: u16 = 1;
const FLOAT: u16 = 3;
const TARGET: u16 = 8;
const WILDCARD_TARGET: u16 = 10;
const STRING: u16 = 56;
const BLOCK_POSITION: u16 = 64;
const POSITION: u16 = 65;
const MESSAGE: u16 = 68;
const JSON: u16 = 74;
const COMMAND: u16 = 90;

/// Enums longer than this stay a plain word.
const MAX_LITERALS: usize = 2048;
/// A parameter that would add more edges than this (values times the nodes before it) stays a plain word.
const MAX_EDGES: usize = 20_000;

/// The Bedrock packet to subscribe to.
pub const PACKET: u32 = AvailableCommands::ID;

/// The Java frame for a Bedrock `AvailableCommands`; `None` for any other packet.
pub fn frame(packet: &RawPacket) -> Option<Vec<u8>> {
    if packet.id != PACKET {
        return None;
    }
    match packet.decode::<AvailableCommands>() {
        Ok(commands) => {
            let tree = build(&commands);
            tracing::debug!(target: "chat", commands = commands.command_data.len(), nodes = tree.len(), "java command tree");
            Some(tree.frame())
        }
        Err(e) => {
            tracing::warn!(error = %e, "AvailableCommands did not decode; the client gets no command tree");
            None
        }
    }
}

fn argument(name: &str, parser: Parser) -> Kind {
    Kind::Argument(name.to_owned(), parser)
}

fn values(packet: &AvailableCommands, param: &Param) -> Vec<String> {
    let index = usize::from(param.value_type);
    match param.enum_type {
        EnumType::Enum => packet
            .enums
            .get(index)
            .into_iter()
            .flat_map(|e| &e.values)
            .filter_map(|&v| packet.enum_values.get(v as usize).cloned())
            .collect(),
        EnumType::SoftEnum => packet.dynamic_enums.get(index).map(|e| e.values.clone()).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The sibling nodes one parameter becomes.
fn alternatives(param: &Param, packet: &AvailableCommands, last: bool) -> Vec<Kind> {
    let name = param.parameter_name.as_str();
    let word = || argument(name, Parser::Word);
    match param.enum_type {
        EnumType::Enum | EnumType::SoftEnum => {
            let mut values = values(packet, param);
            values.retain(|v| !v.is_empty() && !v.contains(char::is_whitespace));
            match values.as_slice() {
                [only] if param.enum_type == EnumType::Enum => vec![Kind::Literal(only.clone())],
                v if v.len() > MAX_LITERALS => vec![word()],
                _ => values.into_iter().map(Kind::Literal).chain([word()]).collect(),
            }
        }
        EnumType::ChainedSubcommand => vec![argument(name, Parser::Greedy)],
        EnumType::Valid => vec![match param.value_type {
            INT => argument(name, Parser::Integer),
            FLOAT => argument(name, Parser::Float),
            STRING => argument(name, Parser::Quotable),
            MESSAGE =>argument(name, Parser::Message),
            JSON | COMMAND => argument(name, Parser::Greedy),
            TARGET | WILDCARD_TARGET => argument(name, Parser::Entity),
            POSITION | BLOCK_POSITION => argument(name, Parser::Vec3),
            _ if last => argument(name, Parser::Greedy),
            _ => word(),
        }],
        _ => vec![word()],
    }
}

fn build(packet: &AvailableCommands) -> Tree {
    let mut tree = Tree::default();
    for command in &packet.command_data {
        if command.name.is_empty() || command.name.contains(char::is_whitespace) {
            continue;
        }
        let Some(&root) = tree.add(&[Tree::ROOT], Kind::Literal(command.name.clone())).first() else { continue };
        if command.overloads.is_empty() {
            tree.set_executable(&[root]);
        }
        for overload in &command.overloads {
            let params = &overload.parameters;            let rest_optional = |from: usize| params[from..].iter().all(|p| p.optional);
            if rest_optional(0) {
                tree.set_executable(&[root]);
            }
            let mut frontier = vec![root];
            for (i, param) in params.iter().enumerate() {
                let mut kinds = alternatives(param, packet, i + 1 == params.len());
                if kinds.len() * frontier.len() > MAX_EDGES {
                    kinds = vec![argument(&param.parameter_name, Parser::Word)];
                }
                let next: Vec<usize> = kinds.into_iter().flat_map(|kind| tree.add(&frontier, kind)).collect();
                frontier = next;
                if rest_optional(i + 1) {
                    tree.set_executable(&frontier);
                }
            }
        }
        let aliases = usize::try_from(command.alias).ok().and_then(|a| packet.enums.get(a));
        for &v in aliases.into_iter().flat_map(|e| &e.values) {
            if let Some(alias) = packet.enum_values.get(v as usize).filter(|a| !a.is_empty() && !a.contains(char::is_whitespace)) {
                tree.alias(alias, root);
            }
        }
    }
    tree
}

#[cfg(test)]
mod tests;
