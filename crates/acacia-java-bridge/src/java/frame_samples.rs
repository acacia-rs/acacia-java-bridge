//! Packets no qa scenario sends to the real client, pinned to the bytes the 26.3 client jar's own codec writes
//! (`tools/jar-oracle.sh`: decode, no trailing bytes, re-encode equal). Expected hex comes from the jar, not from
//! the encoder under test.

use acacia_java_proto::{
    VarInt,
    entity::LpVec3,
    server::play::{
        chunks::chunk_packet::ForgetLevelChunk,
        containers::ContainerClose,
        entities::{
            movement::SetEntityMotion,
            player_info::PlayerInfoRemove,
            status::{Animate, TakeItemEntity},
        },
        session::{PropertySet, StonecutterOption, UpdateRecipes},
    },
    types::ChunkPos,
};

use super::io::Outgoing;

fn frame(packet: impl Into<Outgoing>) -> String {
    let Outgoing::Frame(bytes) = packet.into();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn animate_critical_hit() {
    assert_eq!(frame(Animate { entity: VarInt(300), action: 1 }), "02ac0201");
}

#[test]
fn container_close() {
    assert_eq!(frame(ContainerClose { container: VarInt(3) }), "1103");
}

#[test]
fn forget_level_chunk_negative_x() {
    assert_eq!(frame(ForgetLevelChunk { pos: ChunkPos { x: -3, z: 7 } }), "2600000007fffffffd");
}

#[test]
fn player_info_remove() {
    assert_eq!(frame(PlayerInfoRemove { uuids: vec![0x0123_4567_89ab_cdef_0011_2233_4455_6677] }), "46010123456789abcdef0011223344556677");
}

#[test]
fn set_entity_motion() {
    assert_eq!(frame(SetEntityMotion { entity: VarInt(1), movement: LpVec3([0.25, -0.5, 0.0]) }), "6701f97f7ffe8002");
}

#[test]
fn take_item_entity() {
    assert_eq!(frame(TakeItemEntity { item: VarInt(9), collector: VarInt(1), amount: VarInt(3) }), "7f090103");
}

#[test]
fn update_recipes() {
    let sets = vec![PropertySet { key: "minecraft:smithing_base".into(), items: vec![VarInt(5), VarInt(700)] }];
    let cut = vec![StonecutterOption { input: vec![VarInt(2)], result: VarInt(3) }];
    assert_eq!(frame(UpdateRecipes { property_sets: sets, stonecutter: cut }), "880101176d696e6563726166743a736d697468696e675f626173650205bc050102020403");
}
