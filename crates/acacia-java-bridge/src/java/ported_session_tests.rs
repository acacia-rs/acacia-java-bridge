//! The session, ride and ability packets of `java/ported.rs` against what the bridge sent before: azalea's full frame, id
//! included. Where azalea was wrong (`SwingAnimation`'s entity is an int there) the test pins the vanilla bytes.

use acacia_java_proto::{
    VarInt,
    actions::Hand,
    packets::{ClientboundAbilities, KeepAlive, SetPassengers, VehiclePose},
    server::{config::Disconnect, play::session::SwingAnimation},
};
use azalea_buf::AzBufVar;
use azalea_core::{entity_id::MinecraftEntityId, position::Vec3};
use azalea_entity::LookDirection;
use azalea_protocol::packets::{
    ProtocolPacket,
    game::{
        ClientboundGamePacket, c_disconnect::ClientboundDisconnect, c_keep_alive::ClientboundKeepAlive, c_move_vehicle::ClientboundMoveVehicle,
        c_player_abilities::{ClientboundPlayerAbilities, PlayerAbilitiesFlags}, c_set_passengers::ClientboundSetPassengers,
    },
};

use super::io::Outgoing;

fn azalea(packet: ClientboundGamePacket) -> Vec<u8> {
    let mut out = Vec::new();
    packet.id().azalea_write_var(&mut out).unwrap();
    packet.write(&mut out).unwrap();
    out
}

fn frame(out: impl Into<Outgoing>) -> Vec<u8> {
    let Outgoing::Frame(frame) = out.into();
    frame
}

/// Vanilla collapses an unstyled text component to a string tag (javap `ComponentSerialization`); azalea writes a
/// `{text: ..}` compound, so the vanilla bytes are pinned here: the string tag, in modified UTF-8.
#[test]
fn disconnect_is_a_collapsed_string_tag_and_keep_alive_is_unchanged() {
    let want = [32u8, 8, 0, 9, b'a', 0xC0, 0x80, 0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80];
    assert_eq!(frame(Disconnect::text("a\0\u{1F600}")), want);
    let old = azalea(ClientboundGamePacket::Disconnect(ClientboundDisconnect { reason: "plain".into() }));
    assert_eq!(old[0], 32, "the id agrees");
    let id = 1_700_000_123_456u64;
    assert_eq!(frame(KeepAlive { id: id as i64 }), azalea(ClientboundGamePacket::KeepAlive(ClientboundKeepAlive { id })));
}

#[test]
fn abilities_are_unchanged_for_every_mode() {
    for (flags, packed) in [
        (PlayerAbilitiesFlags { invulnerable: false, flying: false, can_fly: false, instant_break: false }, 0),
        (PlayerAbilitiesFlags { invulnerable: true, flying: false, can_fly: true, instant_break: true }, 13),
        (PlayerAbilitiesFlags { invulnerable: true, flying: false, can_fly: true, instant_break: false }, 5),
    ] {
        let old = azalea(ClientboundGamePacket::PlayerAbilities(ClientboundPlayerAbilities { flags, flying_speed: 0.05, walking_speed: 0.1 }));
        assert_eq!(frame(ClientboundAbilities { flags: packed, flying_speed: 0.05, walking_speed: 0.1 }), old);
    }
}

#[test]
fn passengers_and_vehicle_moves_are_unchanged() {
    for riders in [vec![], vec![1], vec![300, 2, 70000]] {
        let old = azalea(ClientboundGamePacket::SetPassengers(ClientboundSetPassengers {
            vehicle: MinecraftEntityId(512),
            passengers: riders.iter().map(|id| MinecraftEntityId(*id)).collect(),
        }));
        assert_eq!(frame(SetPassengers { vehicle: VarInt(512), passengers: riders.into_iter().map(VarInt).collect() }), old);
    }
    let look = LookDirection::new(-135.5, 12.25);
    let old = azalea(ClientboundGamePacket::MoveVehicle(ClientboundMoveVehicle { pos: Vec3 { x: 1.5, y: 64.0, z: -2.25 }, look_direction: look }));
    assert_eq!(frame(VehiclePose { x: 1.5, y: 64.0, z: -2.25, y_rot: look.y_rot(), x_rot: look.x_rot() }), old);
}

/// Vanilla 26.3 `ClientboundSwingAnimationPacket` (javap): entity VarInt, hand VarInt, type VarInt, duration VarInt.
#[test]
fn a_swing_is_the_vanilla_layout() {
    assert_eq!(frame(SwingAnimation { entity: VarInt(300), hand: Hand::Main, kind: VarInt(1), duration: VarInt(6) })[1..], [0xAC, 0x02, 0, 1, 6]);
}
