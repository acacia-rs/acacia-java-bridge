//! The control packets against azalea's writers (what the bridge decoded before). azalea's `ServerboundMoveVehicle` has no
//! on-ground byte and `PlayerAction` no `CHANGE_DESTROY_DIRECTION`: vanilla's javap layouts win there.

use acacia_java_proto::{
    actions::{Action, Direction, Hand},
    packets::{COMMAND_START_FALL_FLYING, COMMAND_START_RIDING_JUMP},
    server::play::session::ClientAction,
};
use azalea_buf::AzBufVar;
use azalea_core::{
    direction::Direction as AzDirection,
    entity_id::MinecraftEntityId,
    position::{BlockPos, Vec3},
};
use azalea_entity::LookDirection;
use azalea_protocol::{
    common::movements::MoveFlags,
    packets::{
        ProtocolPacket,
        game::{
            ServerboundGamePacket,
            s_accept_teleportation::ServerboundAcceptTeleportation,
            s_client_command::{Action as AzClientAction, ServerboundClientCommand},
            s_custom_payload::ServerboundCustomPayload,
            s_interact::InteractionHand,
            s_move_player_pos::ServerboundMovePlayerPos,
            s_move_player_pos_rot::ServerboundMovePlayerPosRot,
            s_move_player_rot::ServerboundMovePlayerRot,
            s_move_vehicle::ServerboundMoveVehicle,
            s_player_abilities::ServerboundPlayerAbilities,
            s_player_action::{Action as AzAction, ServerboundPlayerAction},
            s_player_command::{Action as AzCommand, ServerboundPlayerCommand},
            s_player_input::ServerboundPlayerInput,
            s_player_loaded::ServerboundPlayerLoaded,
            s_use_item_on::{BlockHit, ServerboundUseItemOn},
        },
    },
};

use super::*;

fn azalea(packet: ServerboundGamePacket) -> Vec<u8> {
    let mut out = Vec::new();
    packet.id().azalea_write_var(&mut out).unwrap();
    packet.write(&mut out).unwrap();
    out
}

fn control(packet: ServerboundGamePacket) -> Control {
    Control::decode(&azalea(packet)).expect("a control packet").expect("decodes")
}

#[test]
fn movement_reads_what_azalea_writes() {
    let pos = Vec3 { x: 1.5, y: 64.0, z: -2.25 };
    let flags = MoveFlags { on_ground: true, horizontal_collision: true };
    let Control::Pos(p) = control(ServerboundGamePacket::MovePlayerPos(ServerboundMovePlayerPos { pos, flags })) else { panic!() };
    assert_eq!((p.x, p.y, p.z, p.flags), (1.5, 64.0, -2.25, 3));
    let look = LookDirection::new(90.5, -12.25);
    let Control::PosRot(p) = control(ServerboundGamePacket::MovePlayerPosRot(ServerboundMovePlayerPosRot { pos, look_direction: look, flags })) else { panic!() };
    assert_eq!((p.x, p.y_rot, p.x_rot), (1.5, 90.5, -12.25));
    let Control::Rot(p) = control(ServerboundGamePacket::MovePlayerRot(ServerboundMovePlayerRot { look_direction: look, flags: MoveFlags::default() })) else { panic!() };
    assert_eq!((p.y_rot, p.x_rot, p.flags), (90.5, -12.25, 0));
    let accept = ServerboundAcceptTeleportation { id: 300, position: pos, direction: look };
    let Control::Teleported(p) = control(ServerboundGamePacket::AcceptTeleportation(accept)) else { panic!() };
    assert_eq!((p.id.0, p.y), (300, 64.0));
}

#[test]
fn input_command_and_abilities_read_what_azalea_writes() {
    let keys = ServerboundPlayerInput { forward: true, left: true, shift: true, sprint: true, ..Default::default() };
    let Control::Input(p) = control(ServerboundGamePacket::PlayerInput(keys)) else { panic!() };
    let keys = Keys::new(&p);
    assert_eq!([keys.forward(), keys.backward(), keys.left(), keys.right(), keys.jump(), keys.shift()], [true, false, true, false, false, true]);
    let jump = ServerboundPlayerCommand { id: MinecraftEntityId(1), action: AzCommand::StartRidingJump, data: 55 };
    let Control::Command(p) = control(ServerboundGamePacket::PlayerCommand(jump)) else { panic!() };
    assert_eq!((p.action.0, p.data.0), (COMMAND_START_RIDING_JUMP, 55));
    let glide = ServerboundPlayerCommand { id: MinecraftEntityId(1), action: AzCommand::StartFallFlying, data: 0 };
    let Control::Command(p) = control(ServerboundGamePacket::PlayerCommand(glide)) else { panic!() };
    assert_eq!(p.action.0, COMMAND_START_FALL_FLYING);
    for is_flying in [true, false] {
        let Control::Abilities(p) = control(ServerboundGamePacket::PlayerAbilities(ServerboundPlayerAbilities { is_flying })) else { panic!() };
        assert_eq!(flying(&p), is_flying);
    }
}

#[test]
fn block_actions_read_what_azalea_writes() {
    let dig = ServerboundPlayerAction { action: AzAction::StartDestroyBlock, pos: BlockPos::new(1, -64, 3), direction: AzDirection::East, seq: 300 };
    let Control::Action(p) = control(ServerboundGamePacket::PlayerAction(dig)) else { panic!() };
    assert_eq!((p.action, p.pos.0, p.face, p.sequence), (Action::StartDestroy, [1, -64, 3], Direction::East, 300));
    let block_hit = BlockHit { block_pos: BlockPos::new(1, 2, 3), direction: AzDirection::Up, location: Vec3 { x: 1.5, y: 3.0, z: 3.25 }, inside: true, world_border: false };
    let Control::UseItemOn(p) = control(ServerboundGamePacket::UseItemOn(ServerboundUseItemOn { hand: InteractionHand::OffHand, block_hit, seq: 7 })) else { panic!() };
    assert_eq!((p.hand, p.pos.0, p.face, p.click, p.inside, p.sequence), (Hand::Off, [1, 2, 3], Direction::Up, [0.5, 1.0, 0.25], true, 7));
}

/// Vanilla's `ChangeDestroyDirection` (1) is one azalea does not have, so its numbering after it is one lower: acacia's
/// actions follow vanilla (javap `ServerboundPlayerActionPacket$Action`).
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

/// Vanilla 26.3 `ServerboundMoveVehiclePacket` (javap): Vec3 doubles, yRot and xRot floats, on-ground bool. azalea reads
/// it without the bool.
#[test]
fn move_vehicle_reads_the_ground_flag_azalea_lacks() {
    let old = azalea(ServerboundGamePacket::MoveVehicle(ServerboundMoveVehicle { pos: Vec3 { x: 1.5, y: 64.0, z: -2.25 }, look_direction: LookDirection::new(90.0, 0.0) }));
    let mut frame = old.clone();
    frame.push(1);
    let Control::Vehicle(p) = Control::decode(&frame).unwrap().unwrap() else { panic!() };
    assert_eq!((p.pose.x, p.pose.y, p.pose.z, p.pose.y_rot, p.on_ground), (1.5, 64.0, -2.25, 90.0, true));
    assert!(Control::decode(&old).unwrap().is_err(), "without the flag the packet is short");
}

#[test]
fn session_packets_read_what_azalea_writes() {
    let payload = ServerboundCustomPayload { identifier: azalea_registry::identifier::Identifier::new("acacia_bridge:form"), data: azalea_buf::UnsizedByteArray(b"{\"id\":1}".to_vec()) };
    let Control::Payload(p) = control(ServerboundGamePacket::CustomPayload(payload)) else { panic!() };
    assert_eq!((p.channel.as_str(), p.data.as_slice()), ("acacia_bridge:form", &b"{\"id\":1}"[..]));
    let Control::Client(p) = control(ServerboundGamePacket::ClientCommand(ServerboundClientCommand { action: AzClientAction::PerformRespawn })) else { panic!() };
    assert_eq!(p.action, ClientAction::PerformRespawn);
    assert!(matches!(control(ServerboundGamePacket::PlayerLoaded(ServerboundPlayerLoaded)), Control::Loaded));
}

#[test]
fn other_frames_are_not_control_packets() {
    for other in [vec![id::PICK_ITEM_FROM_BLOCK as u8, 0], vec![id::CHUNK_BATCH_RECEIVED as u8, 0, 0, 0, 0], vec![id::SET_CREATIVE_MODE_SLOT as u8, 0, 37]] {
        assert!(Control::decode(&other).is_none());
    }
}
