//! The control packets in vanilla 26.3's layouts, built by hand from javap (`ServerboundMovePlayerPacket$*`,
//! `ServerboundMoveVehiclePacket`, `ServerboundPlayerActionPacket`, `ServerboundUseItemOnPacket`, ...).

use acacia_java_proto::{
    actions::{Action, Direction, Hand},
    packets::{COMMAND_START_FALL_FLYING, COMMAND_START_RIDING_JUMP},
    server::play::session::ClientAction,
    write_varint,
};

use super::*;

fn frame(packet: i32, body: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut f = Vec::new();
    write_varint(packet, &mut f);
    body(&mut f);
    f
}

fn control(frame: &[u8]) -> Control {
    Control::decode(frame).expect("a control packet").expect("decodes")
}

fn doubles(f: &mut Vec<u8>, v: [f64; 3]) {
    v.iter().for_each(|d| f.extend(d.to_be_bytes()));
}

fn floats(f: &mut Vec<u8>, v: [f32; 2]) {
    v.iter().for_each(|d| f.extend(d.to_be_bytes()));
}

#[test]
fn movement_follows_vanillas_layouts() {
    let pos = [1.5, 64.0, -2.25];
    let Control::Pos(p) = control(&frame(id::MOVE_PLAYER_POS, |f| {
        doubles(f, pos);
        f.push(3);
    })) else { panic!() };
    assert_eq!((p.x, p.y, p.z, p.flags), (1.5, 64.0, -2.25, 3));
    let Control::PosRot(p) = control(&frame(id::MOVE_PLAYER_POS_ROT, |f| {
        doubles(f, pos);
        floats(f, [90.5, -12.25]);
        f.push(1);
    })) else { panic!() };
    assert_eq!((p.x, p.y_rot, p.x_rot), (1.5, 90.5, -12.25));
    let Control::Rot(p) = control(&frame(id::MOVE_PLAYER_ROT, |f| {
        floats(f, [90.5, -12.25]);
        f.push(0);
    })) else { panic!() };
    assert_eq!((p.y_rot, p.x_rot, p.flags), (90.5, -12.25, 0));
    let Control::Teleported(p) = control(&frame(id::ACCEPT_TELEPORTATION, |f| {
        write_varint(300, f);
        doubles(f, pos);
        floats(f, [90.5, -12.25]);
    })) else { panic!() };
    assert_eq!((p.id.0, p.y), (300, 64.0));
}

#[test]
fn input_command_and_abilities_decode() {
    let Control::Input(p) = control(&frame(id::PLAYER_INPUT, |f| f.push(1 | 4 | 32 | 64))) else { panic!() };
    let keys = Keys::new(&p);
    assert_eq!([keys.forward(), keys.backward(), keys.left(), keys.right(), keys.jump(), keys.shift()], [true, false, true, false, false, true]);
    let Control::Command(p) = control(&frame(id::PLAYER_COMMAND, |f| {
        write_varint(1, f);
        write_varint(COMMAND_START_RIDING_JUMP, f);
        write_varint(55, f);
    })) else { panic!() };
    assert_eq!((p.action.0, p.data.0), (COMMAND_START_RIDING_JUMP, 55));
    let Control::Command(p) = control(&frame(id::PLAYER_COMMAND, |f| {
        write_varint(1, f);
        write_varint(COMMAND_START_FALL_FLYING, f);
        write_varint(0, f);
    })) else { panic!() };
    assert_eq!(p.action.0, COMMAND_START_FALL_FLYING);
    for is_flying in [true, false] {
        let Control::Abilities(p) = control(&frame(id::PLAYER_ABILITIES, |f| f.push(if is_flying { 2 } else { 0 }))) else { panic!() };
        assert_eq!(flying(&p), is_flying);
    }
}

#[test]
fn block_actions_decode() {
    let Control::Action(p) = control(&frame(id::PLAYER_ACTION, |f| {
        write_varint(0, f);
        acacia_java_proto::actions::BlockPos([1, -64, 3]).write(f);
        write_varint(5, f);
        write_varint(300, f);
    })) else { panic!() };
    assert_eq!((p.action, p.pos.0, p.face, p.sequence), (Action::StartDestroy, [1, -64, 3], Direction::East, 300));
    let Control::UseItemOn(p) = control(&frame(id::USE_ITEM_ON, |f| {
        write_varint(1, f);
        acacia_java_proto::actions::BlockPos([1, 2, 3]).write(f);
        write_varint(1, f);
        [0.5f32, 1.0, 0.25].iter().for_each(|v| f.extend(v.to_be_bytes()));
        f.extend([1, 0]);
        write_varint(7, f);
    })) else { panic!() };
    assert_eq!((p.hand, p.pos.0, p.face, p.click, p.inside, p.sequence), (Hand::Off, [1, 2, 3], Direction::Up, [0.5, 1.0, 0.25], true, 7));
}

/// Vanilla's `ChangeDestroyDirection` (1) sits between start and abort (javap `ServerboundPlayerActionPacket$Action`).
#[test]
fn player_actions_follow_vanilla_numbering() {
    let frame = |action: u8| {
        let mut buf = vec![id::PLAYER_ACTION as u8, action];
        acacia_java_proto::actions::BlockPos([1, 2, 3]).write(&mut buf);
        buf.extend([1, 7]);
        buf
    };
    let actions: Vec<_> = [0, 1, 2, 3, 4, 5, 6, 7]
        .into_iter()
        .map(|wire| match Control::decode(&frame(wire)).unwrap().unwrap() {
            Control::Action(p) => p.action,
            _ => panic!(),
        })
        .collect();
    assert_eq!(
        actions,
        [Action::StartDestroy, Action::ChangeDestroyDirection, Action::AbortDestroy, Action::StopDestroy, Action::DropAll, Action::Drop, Action::ReleaseUseItem, Action::SwapItemWithOffhand]
    );
    assert!(Control::decode(&frame(8)).unwrap().is_err(), "STAB is no action the bridge knows");
}

/// Vanilla 26.3 `ServerboundMoveVehiclePacket` (javap): Vec3 doubles, yRot and xRot floats, on-ground bool.
#[test]
fn move_vehicle_reads_the_ground_flag() {
    let short = frame(id::MOVE_VEHICLE, |f| {
        doubles(f, [1.5, 64.0, -2.25]);
        floats(f, [90.0, 0.0]);
    });
    let mut full = short.clone();
    full.push(1);
    let Control::Vehicle(p) = Control::decode(&full).unwrap().unwrap() else { panic!() };
    assert_eq!((p.pose.x, p.pose.y, p.pose.z, p.pose.y_rot, p.on_ground), (1.5, 64.0, -2.25, 90.0, true));
    assert!(Control::decode(&short).unwrap().is_err(), "without the flag the packet is short");
}

#[test]
fn session_packets_decode() {
    let Control::Payload(p) = control(&frame(id::CUSTOM_PAYLOAD, |f| {
        write_varint("acacia_bridge:form".len() as i32, f);
        f.extend(b"acacia_bridge:form{\"id\":1}");
    })) else { panic!() };
    assert_eq!((p.channel.as_str(), p.data.as_slice()), ("acacia_bridge:form", &b"{\"id\":1}"[..]));
    let Control::Client(p) = control(&frame(id::CLIENT_COMMAND, |f| write_varint(0, f))) else { panic!() };
    assert_eq!(p.action, ClientAction::PerformRespawn);
    assert!(matches!(control(&frame(id::PLAYER_LOADED, |_| {})), Control::Loaded));
}

#[test]
fn other_frames_are_not_control_packets() {
    for other in [vec![id::PICK_ITEM_FROM_BLOCK as u8, 0], vec![id::CHUNK_BATCH_RECEIVED as u8, 0, 0, 0, 0], vec![id::SET_CREATIVE_MODE_SLOT as u8, 0, 37]] {
        assert!(Control::decode(&other).is_none());
    }
}
