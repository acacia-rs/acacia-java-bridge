//! The reader task's decoders against frames the 26.3 client jar encoded from known values
//! (`tools/jar-oracle/Serverbound.java`): each asserts the values the jar was given.

use acacia_java_proto::{
    actions::{Action, Direction, Hand},
    packets::{COMMAND_START_FALL_FLYING, COMMAND_START_RIDING_JUMP, COMMAND_START_SPRINTING, COMMAND_STOP_SPRINTING},
    server::play::containers::{ContainerInput, HashedStack},
    server::play::session::ClientAction,
};

use super::{
    control_in::{Control, Keys, flying},
    entity_in::{EntityIn, Incoming},
    jar_values::{self, SERVERBOUND},
    play_in::PlayIn,
};

fn incoming(label: &str) -> Incoming {
    let frame = jar_values::frame(SERVERBOUND, label);
    Incoming::decode(&frame).unwrap_or_else(|| panic!("{label}: not read")).unwrap_or_else(|e| panic!("{label}: {e}"))
}

macro_rules! read {
    ($label:expr, $group:ident, $variant:pat => $value:expr) => {{
        let label: &str = &$label;
        match incoming(label) {
            Incoming::$group($variant) => $value,
            _ => panic!("{label}: decoded as another packet"),
        }
    }};
}

fn number(label: &str) -> i32 {
    jar_values::number(SERVERBOUND, label)
}

fn close<const N: usize>(got: [f64; N], want: [f64; N]) {
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 2e-4, "{got:?} {want:?}");
    }
}

#[test]
fn entity_packets() {
    for (label, id, hand, at, sneaking) in [("interact_off", 300, Hand::Off, [0.25, -0.5, 0.75], true), ("interact_main", 1, Hand::Main, [-1.5, 2.0, 0.0], false)] {
        let p = read!(label, Entity, EntityIn::Interact(p) => p);
        assert_eq!((p.entity.0, p.hand, p.using_secondary_action), (id, hand, sneaking));
        close(p.location.0, at);
    }
    assert_eq!(read!("attack", Entity, EntityIn::Attack(p) => p.entity.0), 70000);
    read!("punch", Entity, EntityIn::Punch(_) => ());
    for (label, want) in [("use_item_main", (Hand::Main, 300, 90.5, -12.25)), ("use_item_off", (Hand::Off, 0, -179.5, 89.0))] {
        let p = read!(label, Entity, EntityIn::UseItem(p) => p);
        assert_eq!((p.hand, p.sequence.0, p.y_rot, p.x_rot), want);
    }
    assert_eq!(read!("set_carried_item", Entity, EntityIn::SetCarriedItem(p) => p.slot), 8);
    let p = read!("pick_item_from_entity", Entity, EntityIn::PickItemFromEntity(p) => p);
    assert_eq!((p.entity.0, p.include_data), (12, true));
}

#[test]
fn chat_packets() {
    for (label, message, salt, signature) in [("chat_signed", "h\u{e9}llo \u{1f600}", -2, Some(7)), ("chat_unsigned", "plain", 5, None)] {
        let p = read!(label, Play, PlayIn::Chat(p) => p);
        assert_eq!((p.message.as_str(), p.timestamp_millis, p.salt), (message, 1_700_000_000_123, salt));
        assert_eq!(p.signature.map(|s| s.0), signature.map(|fill| [fill; 256]));
        assert_eq!((p.last_seen.offset, p.last_seen.acknowledged, p.last_seen.checksum), (300, [1, 2, 8], 0xd5));
    }
    assert_eq!(read!("chat_command", Play, PlayIn::ChatCommand(p) => p.command), "time set day");
    let p = read!("chat_command_signed", Play, PlayIn::ChatCommandSigned(p) => p);
    assert_eq!((p.command.as_str(), p.timestamp_millis, p.salt, p.last_seen.offset), ("msg Steve hello", 1_700_000_000_123, 0xdead_beef, 300));
    assert_eq!(p.arguments.len(), 1);
    assert_eq!((p.arguments[0].name.as_str(), p.arguments[0].signature.0), ("message", [0xab; 256]));
    let p = read!("chat_session_update", Play, PlayIn::ChatSessionUpdate(p) => p);
    assert_eq!(p.session_id, 0x0123_4567_89ab_cdef_0011_2233_4455_6677);
    assert_eq!((p.expires_at_millis, p.public_key, p.key_signature), (1_700_000_000_123, vec![1, 2, 3, 4, 5], vec![9, 8, 7]));
    assert_eq!(read!("chat_ack", Play, PlayIn::ChatAck(p) => p.offset.0), 300);
}

#[test]
fn container_clicks() {
    let stack = |item, count, added, removed| HashedStack { item: number(item), count, added, removed };
    let inputs = [
        ("pickup", ContainerInput::Pickup),
        ("quick_move", ContainerInput::QuickMove),
        ("swap", ContainerInput::Swap),
        ("clone", ContainerInput::Clone),
        ("throw", ContainerInput::Throw),
        ("quick_craft", ContainerInput::QuickCraft),
        ("pickup_all", ContainerInput::PickupAll),
    ];
    for (name, input) in inputs {
        let p = read!(format!("container_click_{name}"), Play, PlayIn::ContainerClick(p) => p);
        assert_eq!((p.container, p.state_id, p.slot, p.button, p.input), (2, 300, -999, -1, input));
        assert_eq!(p.changed, vec![(36, Some(stack("id_item_diamond", 3, vec![], vec![]))), (9, None)]);
        let patch = vec![(number("id_component_damage"), 0x8102_0304_u32 as i32)];
        assert_eq!(p.carried, Some(stack("id_item_diamond_sword", 1, patch, vec![number("id_component_lore")])));
    }
}

#[test]
fn window_packets() {
    let p = read!("container_button_click", Play, PlayIn::ContainerButtonClick(p) => p);
    assert_eq!((p.container.0, p.button.0), (4, 200));
    assert_eq!(read!("container_close", Play, PlayIn::ContainerClose(p) => p.container.0), 130);
    assert_eq!(read!("select_trade", Play, PlayIn::SelectTrade(p) => p.offer.0), 130);
    let p = read!("set_beacon_both", Play, PlayIn::SetBeacon(p) => p);
    assert_eq!((p.primary.map(|v| v.0), p.secondary.map(|v| v.0)), (Some(number("id_effect_speed")), Some(number("id_effect_regeneration"))));
    let p = read!("set_beacon_primary", Play, PlayIn::SetBeacon(p) => p);
    assert_eq!((p.primary.map(|v| v.0), p.secondary), (Some(number("id_effect_haste")), None));
    let p = read!("edit_book_signed", Play, PlayIn::EditBook(p) => p);
    assert_eq!((p.slot.0, p.pages, p.title.as_deref()), (40, vec!["one".into(), String::new(), "tw\u{f6}".into()], Some("Saga")));
    let p = read!("edit_book_draft", Play, PlayIn::EditBook(p) => p);
    assert_eq!((p.slot.0, p.pages, p.title), (3, Vec::<String>::new(), None));
    assert_eq!(read!("rename_item", Play, PlayIn::RenameItem(p) => p.name), "Excalibur \u{df}");
}

#[test]
fn movement_packets() {
    let p = read!("accept_teleportation", Control, Control::Teleported(p) => p);
    assert_eq!((p.id.0, p.x, p.y, p.z, p.y_rot, p.x_rot), (300, 1.5, 64.0, -2.25, 90.5, -12.25));
    let p = read!("move_pos", Control, Control::Pos(p) => p);
    assert_eq!((p.x, p.y, p.z, p.flags), (1.5, 64.0, -2.25, 3));
    let p = read!("move_pos_rot", Control, Control::PosRot(p) => p);
    assert_eq!((p.x, p.y, p.z, p.y_rot, p.x_rot, p.flags), (-3_000_000.5, -64.0, 7.125, 270.5, -90.0, 2));
    let p = read!("move_rot", Control, Control::Rot(p) => p);
    assert_eq!((p.y_rot, p.x_rot, p.flags), (-45.5, 33.0, 1));
    for (i, key) in ["forward", "backward", "left", "right", "jump", "shift", "sprint"].iter().enumerate() {
        let p = read!(format!("player_input_{key}"), Control, Control::Input(p) => p);
        let k = Keys::new(&p);
        let got = [k.forward(), k.backward(), k.left(), k.right(), k.jump(), k.shift()];
        assert_eq!(got, std::array::from_fn(|j| i == j), "{key}");
    }
    let command = |name: &str| {
        let p = read!(format!("player_command_{name}"), Control, Control::Command(p) => p);
        assert_eq!((p.entity.0, p.data.0), (1, 55));
        p.action.0
    };
    assert_eq!(command("start_sprinting"), COMMAND_START_SPRINTING);
    assert_eq!(command("stop_sprinting"), COMMAND_STOP_SPRINTING);
    assert_eq!(command("start_riding_jump"), COMMAND_START_RIDING_JUMP);
    assert_eq!(command("start_fall_flying"), COMMAND_START_FALL_FLYING);
    assert!(flying(&read!("abilities_true", Control, Control::Abilities(p) => p)));
    assert!(!flying(&read!("abilities_false", Control, Control::Abilities(p) => p)));
    let p = read!("move_vehicle", Control, Control::Vehicle(p) => p);
    assert_eq!((p.pose.x, p.pose.y, p.pose.z, p.pose.y_rot, p.pose.x_rot, p.on_ground), (1.5, 64.0, -2.25, 90.5, -12.25, true));
}

#[test]
fn block_and_session_packets() {
    let actions = [
        ("start_destroy_block", Action::StartDestroy),
        ("change_destroy_direction", Action::ChangeDestroyDirection),
        ("abort_destroy_block", Action::AbortDestroy),
        ("stop_destroy_block", Action::StopDestroy),
        ("drop_all_items", Action::DropAll),
        ("drop_item", Action::Drop),
        ("release_use_item", Action::ReleaseUseItem),
        ("swap_item_with_offhand", Action::SwapItemWithOffhand),
    ];
    for (name, action) in actions {
        let p = read!(format!("player_action_{name}"), Control, Control::Action(p) => p);
        assert_eq!((p.action, p.pos.0, p.face, p.sequence), (action, [-5, -64, 77], Direction::East, 300));
    }
    let stab = jar_values::frame(SERVERBOUND, "player_action_stab");
    assert!(Incoming::decode(&stab).unwrap().is_err(), "STAB is dropped, not read as another action");
    let faces = [("down", Direction::Down), ("up", Direction::Up), ("north", Direction::North), ("south", Direction::South), ("west", Direction::West), ("east", Direction::East)];
    for (name, face) in faces {
        assert_eq!(read!(format!("player_action_face_{name}"), Control, Control::Action(p) => p.face), face);
        let p = read!(format!("use_item_on_face_{name}"), Control, Control::UseItemOn(p) => p);
        assert_eq!((p.hand, p.pos.0, p.face, p.click, p.inside, p.world_border, p.sequence), (Hand::Main, [-5, -64, 77], face, [0.5, 1.0, 0.25], false, false, 2));
    }
    let p = read!("use_item_on_off", Control, Control::UseItemOn(p) => p);
    assert_eq!((p.hand, p.inside, p.world_border, p.sequence), (Hand::Off, true, true, 300));
    read!("player_loaded", Control, Control::Loaded => ());
    let p = read!("custom_payload", Control, Control::Payload(p) => p);
    assert_eq!((p.channel.as_str(), p.data.as_slice()), ("minecraft:brand", &b"\x0dacacia-bridge"[..]));
    let respawn = read!("client_command_perform_respawn", Control, Control::Client(p) => p.action);
    assert_eq!(respawn, ClientAction::PerformRespawn);
    assert_eq!(read!("client_command_request_stats", Control, Control::Client(p) => p.action), ClientAction::RequestStats);
}
