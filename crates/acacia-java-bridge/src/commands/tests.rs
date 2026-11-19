use acacia_bot::proto::{
    packets::{AvailableCommandsCommandDataItem, AvailableCommandsCommandDataItemOverloadsItem, AvailableCommandsDynamicEnumsItem, AvailableCommandsEnumsItem},
    types::CommandFlags,
};

use super::*;
use crate::wire::Reader;

fn param(name: &str, value_type: u16, enum_type: EnumType, optional: bool) -> Param {
    Param { parameter_name: name.to_owned(), value_type, enum_type, optional, options: CommandFlags::default() }
}

fn valid(name: &str, value_type: u16) -> Param {
    param(name, value_type, EnumType::Valid, false)
}

fn command(name: &str, alias: i32, overloads: Vec<Vec<Param>>) -> AvailableCommandsCommandDataItem {
    AvailableCommandsCommandDataItem {
        name: name.to_owned(),
        description: String::new(),
        flags: 0,
        permission_level: "any".to_owned(),
        alias,
        chained_subcommand_offsets: Vec::new(),
        overloads: overloads.into_iter().map(|parameters| AvailableCommandsCommandDataItemOverloadsItem { chaining: false, parameters }).collect(),
    }
}

fn packet() -> AvailableCommands {
    AvailableCommands {
        values_len: 7,
        enum_values: ["tell", "w", "set", "survival", "creative", "adventure", "gm"].map(str::to_owned).to_vec(),
        chained_subcommand_values: Vec::new(),
        suffixes: Vec::new(),
        enums: vec![
            AvailableCommandsEnumsItem { name: "TellAliases".into(), values: vec![1] },
            AvailableCommandsEnumsItem { name: "Set".into(), values: vec![2] },
            AvailableCommandsEnumsItem { name: "GameMode".into(), values: vec![3, 4, 5] },
            AvailableCommandsEnumsItem { name: "GmAlias".into(), values: vec![6] },
        ],
        chained_subcommands: Vec::new(),
        command_data: vec![
            command("tell", 0, vec![vec![valid("target", TARGET), valid("message", MESSAGE)]]),
            command("time", -1, vec![vec![param("set", 1, EnumType::Enum, false), param("time", 0, EnumType::SoftEnum, false)]]),
            command("gamemode", 3, vec![vec![param("mode", 2, EnumType::Enum, false), param("player", TARGET, EnumType::Valid, true)]]),
            command("tp", -1, vec![vec![valid("destination", POSITION)], vec![valid("victim", TARGET), valid("destination", TARGET)]]),
            command("help", -1, vec![vec![param("page", INT, EnumType::Valid, true)]]),
            command("odd", -1, vec![vec![valid("what", 999), valid("rest", 998)]]),
        ],
        dynamic_enums: vec![AvailableCommandsDynamicEnumsItem { name: "Times".into(), values: vec!["day".into(), "night".into()] }],
        enum_constraints: Vec::new(),
    }
}

#[derive(Debug)]
struct Entry {
    flags: u8,
    children: Vec<usize>,
    redirect: Option<usize>,
    text: String,
    parser: Option<(u32, Vec<u8>)>,
}

/// The frame read back the way the client does: ids, then each entry; fails on any leftover byte.
fn decode(frame: &[u8]) -> (Vec<Entry>, usize) {
    let mut r = Reader::new(frame);
    assert_eq!(r.var_int().unwrap(), COMMANDS_ID as u32);
    let entries = (0..r.var_int().unwrap())
        .map(|_| {
            let flags = r.u8().unwrap();
            let children = (0..r.var_int().unwrap()).map(|_| r.var_int().unwrap() as usize).collect();
            let redirect = (flags & 8 != 0).then(|| r.var_int().unwrap() as usize);
            let (mut text, mut parser) = (String::new(), None);
            if flags & 3 != 0 {
                text = r.string(32767).unwrap().to_owned();
            }
            if flags & 3 == 2 {
                let id = r.var_int().unwrap();
                let options = match id {
                    1 | 3 | 5 | 6 => r.take(1).unwrap().to_vec(),
                    _ => Vec::new(),
                };
                parser = Some((id, options));
            }
            Entry { flags, children, redirect, text, parser }
        })
        .collect();
    let root = r.var_int().unwrap() as usize;
    assert!(r.is_empty(), "bytes left over");
    (entries, root)
}

use acacia_java_proto::ids::play::clientbound::COMMANDS as COMMANDS_ID;

fn child<'a>(entries: &'a [Entry], parent: usize, text: &str) -> Option<&'a Entry> {
    entries[parent].children.iter().map(|&c| &entries[c]).find(|e| e.text == text)
}

fn path<'a>(entries: &'a [Entry], root: usize, names: &[&str]) -> &'a Entry {
    let mut at = root;
    for name in names {
        at = entries[at].children.iter().copied().find(|&c| entries[c].text == *name).unwrap_or_else(|| panic!("no {name} in {names:?}"));
    }
    &entries[at]
}

#[test]
fn the_frame_reads_back_whole_and_every_index_resolves() {
    let (entries, root) = decode(&build(&packet()).frame());
    assert_eq!(root, 0);
    assert_eq!(entries[0].flags, 0);
    for e in &entries {
        assert!(e.children.iter().chain(&e.redirect).all(|&i| i < entries.len() && i != 0));
    }
}

#[test]
fn a_message_argument_is_the_signable_parser() {
    let (entries, root) = decode(&build(&packet()).frame());
    let target = path(&entries, root, &["tell", "target"]);
    assert_eq!(target.parser, Some((6, vec![0])));
    let message = path(&entries, root, &["tell", "target", "message"]);
    assert_eq!(message.parser, Some((20, vec![])));
    assert_eq!(message.flags & 4, 4, "the message ends the command");
    assert_eq!(target.flags & 4, 0);
}

#[test]
fn aliases_redirect_to_the_command() {
    let (entries, root) = decode(&build(&packet()).frame());
    let alias = child(&entries, root, "w").unwrap();
    let primary = entries.iter().position(|e| e.text == "tell").unwrap();
    assert_eq!(alias.redirect, Some(primary));
    assert!(alias.children.is_empty());
    assert!(child(&entries, root, "gm").is_some());
}

#[test]
fn enums_are_literals_with_a_word_for_anything_else() {
    let (entries, root) = decode(&build(&packet()).frame());
    let game = entries.iter().position(|e| e.text == "gamemode").unwrap();
    let values: Vec<&str> = entries[game].children.iter().map(|&c| entries[c].text.as_str()).collect();
    assert_eq!(values, ["survival", "creative", "adventure", "mode"]);
    let word = path(&entries, root, &["gamemode", "mode"]);
    assert_eq!(word.parser, Some((5, vec![0])));
    // every value leads to the same optional player node
    let player_of = |value: &str| path(&entries, root, &["gamemode", value]).children.clone();
    assert_eq!(player_of("survival"), player_of("adventure"));
    assert_eq!(player_of("mode"), player_of("creative"));
    let player = path(&entries, root, &["gamemode", "creative", "player"]);
    assert_eq!(player.flags & 4, 4);
    assert_eq!(path(&entries, root, &["gamemode", "creative"]).flags & 4, 4, "the player is optional");
}

#[test]
fn a_one_value_enum_is_a_subcommand_and_a_soft_enum_completes() {
    let (entries, root) = decode(&build(&packet()).frame());
    assert_eq!(path(&entries, root, &["time", "set"]).flags & 3, 1);
    let day = path(&entries, root, &["time", "set", "day"]);
    assert_eq!(day.flags & 4, 4);
    assert!(path(&entries, root, &["time", "set", "time"]).parser.is_some());
}

#[test]
fn overloads_merge_and_positions_are_vec3() {
    let (entries, root) = decode(&build(&packet()).frame());
    assert_eq!(path(&entries, root, &["tp", "destination"]).parser, Some((10, vec![])));
    let both = path(&entries, root, &["tp", "victim", "destination"]);
    assert_eq!(both.parser, Some((6, vec![0])));
    let tp = entries.iter().position(|e| e.text == "tp").unwrap();
    assert_eq!(entries[tp].children.len(), 2);
}

#[test]
fn optional_only_commands_run_bare_and_unknown_types_stay_accepting() {
    let (entries, root) = decode(&build(&packet()).frame());
    assert_eq!(child(&entries, root, "help").unwrap().flags & 4, 4);
    assert_eq!(path(&entries, root, &["odd", "what"]).parser, Some((5, vec![0])), "not last: one word");
    assert_eq!(path(&entries, root, &["odd", "what", "rest"]).parser, Some((5, vec![2])), "last: the rest of the line");
}

#[test]
fn clashing_names_are_renamed_not_fused() {
    let mut p = packet();
    p.command_data = vec![command("c", -1, vec![vec![valid("x", INT)], vec![valid("x", FLOAT)]])];
    let (entries, root) = decode(&build(&p).frame());
    let c = child(&entries, root, "c").unwrap();
    let names: Vec<&str> = c.children.iter().map(|&i| entries[i].text.as_str()).collect();
    assert_eq!(names, ["x", "x_2"]);
}

#[test]
fn a_huge_enum_after_a_wide_frontier_degrades_to_a_word() {
    let mut p = packet();
    let n = 300;
    p.enum_values = (0..n).map(|i| format!("v{i}")).collect();
    p.enums = vec![AvailableCommandsEnumsItem { name: "Big".into(), values: (0..n as u32).collect() }];
    p.command_data = vec![command("big", -1, vec![vec![param("a", 0, EnumType::Enum, false), param("b", 0, EnumType::Enum, false), param("c", 0, EnumType::Enum, false)]])];
    let tree = build(&p);
    assert!(tree.len() < 1500, "{} nodes", tree.len());
}
