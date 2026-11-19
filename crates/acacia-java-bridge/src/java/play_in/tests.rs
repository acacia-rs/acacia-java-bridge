//! The serverbound packets acacia decodes, against what azalea writes (the frame azalea decoded before) and, for chat,
//! vanilla's signed layouts built by hand from javap (`ServerboundChatCommandSignedPacket`, `ServerboundChatPacket`,
//! `ArgumentSignatures`, `LastSeenMessages$Update`, `MessageSignature`, `RemoteChatSession$Data`).

use acacia_java_proto::{
    server::play::containers::{ContainerInput, HashedStack, PLAYER_CONTAINER},
    write_varint,
};
use azalea_buf::AzBufVar;
use azalea_inventory::operations::ClickType;
use azalea_protocol::packets::{
    ProtocolPacket,
    game::{
        ServerboundGamePacket,
        s_chat_ack::ServerboundChatAck,
        s_chat_command::ServerboundChatCommand,
        s_container_button_click::ServerboundContainerButtonClick,
        s_container_click::{HashedActualItem, HashedPatchMap, HashedStack as AzaleaHashed, ServerboundContainerClick},
        s_container_close::ServerboundContainerClose,
        s_edit_book::ServerboundEditBook,
        s_rename_item::ServerboundRenameItem,
        s_select_trade::ServerboundSelectTrade,
        s_set_beacon::ServerboundSetBeacon,
    },
};
use azalea_registry::builtin::ItemKind;
use azalea_registry::Registry;

use super::*;

fn azalea(packet: ServerboundGamePacket) -> Vec<u8> {
    let mut out = Vec::new();
    packet.id().azalea_write_var(&mut out).unwrap();
    packet.write(&mut out).unwrap();
    out
}

fn play(frame: &[u8]) -> PlayIn {
    PlayIn::decode(frame).expect("a play packet").expect("decodes")
}

#[test]
fn container_packets_read_what_azalea_writes() {
    let click = ServerboundContainerClick {
        container_id: 0,
        state_id: 300,
        slot_num: 36,
        button_num: 1,
        click_type: ClickType::QuickCraft,
        changed_slots: [(36u16, AzaleaHashed(Some(HashedActualItem { kind: ItemKind::Diamond, count: 3, components: HashedPatchMap { added_components: vec![], removed_components: vec![] } })))].into_iter().collect(),
        carried_item: AzaleaHashed(None),
    };
    let PlayIn::ContainerClick(p) = play(&azalea(ServerboundGamePacket::ContainerClick(click))) else { panic!("not a click") };
    assert_eq!((p.container, p.state_id, p.slot, p.button, p.input), (PLAYER_CONTAINER, 300, 36, 1, ContainerInput::QuickCraft));
    assert_eq!(p.changed, vec![(36, Some(HashedStack { item: ItemKind::Diamond.to_u32() as i32, count: 3, added: vec![], removed: vec![] }))]);
    assert_eq!(p.carried, None);

    let PlayIn::ContainerButtonClick(p) = play(&azalea(ServerboundGamePacket::ContainerButtonClick(ServerboundContainerButtonClick { container_id: 4, button_id: 2 }))) else { panic!() };
    assert_eq!((p.container.0, p.button.0), (4, 2));
    let PlayIn::ContainerClose(p) = play(&azalea(ServerboundGamePacket::ContainerClose(ServerboundContainerClose { container_id: 4 }))) else { panic!() };
    assert_eq!(p.container.0, 4);
    let PlayIn::SelectTrade(p) = play(&azalea(ServerboundGamePacket::SelectTrade(ServerboundSelectTrade { item: 3 }))) else { panic!() };
    assert_eq!(p.offer.0, 3);
    let beacon = ServerboundSetBeacon { primary: Some(1), secondary: None };
    let PlayIn::SetBeacon(p) = play(&azalea(ServerboundGamePacket::SetBeacon(beacon))) else { panic!() };
    assert_eq!((p.primary.map(|v| v.0), p.secondary), (Some(1), None));
    let book = ServerboundEditBook { slot: 3, pages: vec!["one".into(), "two".into()], title: Some("Saga".into()) };
    let PlayIn::EditBook(p) = play(&azalea(ServerboundGamePacket::EditBook(book))) else { panic!() };
    assert_eq!((p.slot.0, p.pages, p.title.as_deref()), (3, vec!["one".to_owned(), "two".into()], Some("Saga")));
    let PlayIn::RenameItem(p) = play(&azalea(ServerboundGamePacket::RenameItem(ServerboundRenameItem { name: "Excalibur".into() }))) else { panic!() };
    assert_eq!(p.name, "Excalibur");
}

#[test]
fn chat_packets_read_what_azalea_writes() {
    let PlayIn::ChatCommand(p) = play(&azalea(ServerboundGamePacket::ChatCommand(ServerboundChatCommand { command: "time set day".into() }))) else { panic!() };
    assert_eq!(p.command, "time set day");
    let PlayIn::ChatAck(p) = play(&azalea(ServerboundGamePacket::ChatAck(ServerboundChatAck { messages: 5 }))) else { panic!() };
    assert_eq!(p.offset.0, 5);
}

fn string(out: &mut Vec<u8>, s: &str) {
    write_varint(s.len() as i32, out);
    out.extend(s.as_bytes());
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
fn other_frames_are_left_to_azalea() {
    assert!(PlayIn::decode(&[id::ACCEPT_TELEPORTATION as u8, 1]).is_none());
    let mut plain = vec![id::SET_CARRIED_ITEM as u8];
    plain.extend(1i16.to_be_bytes());
    assert!(PlayIn::decode(&plain).is_none());
}
