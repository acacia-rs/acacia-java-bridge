//! The serverbound packets acacia decodes, from vanilla's layouts built by hand from javap
//! (`ServerboundContainerClickPacket`, `ServerboundEditBookPacket`, `ServerboundChatCommandSignedPacket`,
//! `ServerboundChatPacket`, `ArgumentSignatures`, `LastSeenMessages$Update`, `MessageSignature`,
//! `RemoteChatSession$Data`).

use acacia_java_proto::{
    server::play::containers::{ContainerInput, HashedStack, PLAYER_CONTAINER},
    write_varint,
};

use super::*;
use crate::registry::ItemKind;

fn play(frame: &[u8]) -> PlayIn {
    PlayIn::decode(frame).expect("a play packet").expect("decodes")
}

fn string(out: &mut Vec<u8>, s: &str) {
    write_varint(s.len() as i32, out);
    out.extend(s.as_bytes());
}

/// `ServerboundContainerClickPacket`: container VarInt, state id VarInt, slot short, button byte, input VarInt,
/// changed slots (VarInt count, short slot, optional hashed stack), the hashed carried stack.
#[test]
fn container_packets_follow_vanillas_layouts() {
    let diamond = ItemKind::named("diamond").0;
    let mut f = vec![id::CONTAINER_CLICK as u8, 0];
    write_varint(300, &mut f);
    f.extend(36i16.to_be_bytes());
    f.extend([1, 5]);
    f.push(1);
    f.extend(36i16.to_be_bytes());
    f.push(1);
    write_varint(diamond, &mut f);
    f.extend([3, 0, 0]);
    f.push(0);
    let PlayIn::ContainerClick(p) = play(&f) else { panic!("not a click") };
    assert_eq!((p.container, p.state_id, p.slot, p.button, p.input), (PLAYER_CONTAINER, 300, 36, 1, ContainerInput::QuickCraft));
    assert_eq!(p.changed, vec![(36, Some(HashedStack { item: diamond, count: 3, added: vec![], removed: vec![] }))]);
    assert_eq!(p.carried, None);

    let PlayIn::ContainerButtonClick(p) = play(&[id::CONTAINER_BUTTON_CLICK as u8, 4, 2]) else { panic!() };
    assert_eq!((p.container.0, p.button.0), (4, 2));
    let PlayIn::ContainerClose(p) = play(&[id::CONTAINER_CLOSE as u8, 4]) else { panic!() };
    assert_eq!(p.container.0, 4);
    let PlayIn::SelectTrade(p) = play(&[id::SELECT_TRADE as u8, 3]) else { panic!() };
    assert_eq!(p.offer.0, 3);
    let PlayIn::SetBeacon(p) = play(&[id::SET_BEACON as u8, 1, 1, 0]) else { panic!() };
    assert_eq!((p.primary.map(|v| v.0), p.secondary), (Some(1), None));
    let mut book = vec![id::EDIT_BOOK as u8, 3, 2];
    ["one", "two"].iter().for_each(|page| string(&mut book, page));
    book.push(1);
    string(&mut book, "Saga");
    let PlayIn::EditBook(p) = play(&book) else { panic!() };
    assert_eq!((p.slot.0, p.pages, p.title.as_deref()), (3, vec!["one".to_owned(), "two".into()], Some("Saga")));
    let mut rename = vec![id::RENAME_ITEM as u8];
    string(&mut rename, "Excalibur");
    let PlayIn::RenameItem(p) = play(&rename) else { panic!() };
    assert_eq!(p.name, "Excalibur");
}

#[test]
fn chat_commands_and_acks_decode() {
    let mut command = vec![id::CHAT_COMMAND as u8];
    string(&mut command, "time set day");
    let PlayIn::ChatCommand(p) = play(&command) else { panic!() };
    assert_eq!(p.command, "time set day");
    let PlayIn::ChatAck(p) = play(&[id::CHAT_ACK as u8, 5]) else { panic!() };
    assert_eq!(p.offset.0, 5);
}

/// `ServerboundChatCommandSignedPacket` as javap shows it: STRING_UTF8, INSTANT (long millis), LONG, ArgumentSignatures
/// (list of string(16) + 256 bytes), LastSeenMessages.Update.
fn signed_command(arguments: i32) -> Vec<u8> {
    let mut f = vec![id::CHAT_COMMAND_SIGNED as u8];
    string(&mut f, "msg Steve hello");
    f.extend(1_700_000_000_000u64.to_be_bytes());
    f.extend(0xDEAD_BEEFu64.to_be_bytes());
    write_varint(arguments, &mut f);
    for i in 0..arguments {
        string(&mut f, ["target", "message"][i as usize % 2]);
        f.extend([0xAB; 256]);
    }
    write_varint(300, &mut f);
    f.extend([0b0101_0101, 0xFF, 0x0F, 0x42]);
    f
}

fn signed_chat(text: &str, signature: bool) -> Vec<u8> {
    let mut f = vec![id::CHAT as u8];
    string(&mut f, text);
    f.extend([0; 16]);
    f.push(u8::from(signature));
    if signature {
        f.extend([7; 256]);
    }
    write_varint(3, &mut f);
    f.extend([1, 2, 3, 4]);
    f
}

#[test]
fn signed_chat_keeps_its_text() {
    let PlayIn::ChatCommandSigned(p) = play(&signed_command(2)) else { panic!("not a signed command") };
    assert_eq!((p.command.as_str(), p.arguments.len(), p.last_seen.offset), ("msg Steve hello", 2, 300));
    let PlayIn::Chat(p) = play(&signed_chat("h\u{e9}llo w\u{f6}rld", true)) else { panic!("not chat") };
    assert_eq!((p.message.as_str(), p.signature.is_some()), ("h\u{e9}llo w\u{f6}rld", true));
    let PlayIn::Chat(p) = play(&signed_chat("unsigned", false)) else { panic!() };
    assert!(p.signature.is_none());
}

#[test]
fn a_chat_session_update_decodes() {
    let mut f = vec![id::CHAT_SESSION_UPDATE as u8];
    f.extend([1; 24]);
    write_varint(294, &mut f);
    f.extend([2; 294]);
    write_varint(512, &mut f);
    f.extend([3; 512]);
    assert!(matches!(play(&f), PlayIn::ChatSessionUpdate(_)));
}

#[test]
fn layouts_off_vanillas_are_errors_not_panics() {
    assert!(PlayIn::decode(&signed_command(9)).unwrap().is_err(), "nine argument signatures");
    let mut f = signed_command(1);
    f.pop();
    assert!(PlayIn::decode(&f).unwrap().is_err(), "truncated");
    f = signed_command(1);
    f.push(0);
    assert!(PlayIn::decode(&f).unwrap().is_err(), "trailing byte");
    let mut f = signed_chat("x", true);
    f[3 + 16] = 0;
    assert!(PlayIn::decode(&f).unwrap().is_err(), "a signature flag of 0 with 256 bytes after it");
}

#[test]
fn other_frames_are_not_play_packets() {
    assert!(PlayIn::decode(&[id::ACCEPT_TELEPORTATION as u8, 1]).is_none());
    let mut plain = vec![id::SET_CARRIED_ITEM as u8];
    plain.extend(1i16.to_be_bytes());
    assert!(PlayIn::decode(&plain).is_none());
}
