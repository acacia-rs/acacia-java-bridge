//! The Bedrock packets the value tests send.

use acacia_bot::proto::{
    Packet, RawPacket,
    packets::{AddEntity, AddItemEntity, AddPlayer, SetEntityData},
    types::{
        EntityProperties, ItemV4, ItemV4Extra, MetadataDictionary, MetadataDictionaryItem as Item, MetadataDictionaryItemKey as Key,
        MetadataDictionaryItemType as Type, MetadataDictionaryItemValue as Value, MetadataDictionaryItemValueDefault as Plain,
        MetadataFlags1 as Flag, Vec3f,
    },
};
use acacia_testserver::{Script, Step};

const SPAWNS: [u32; 3] = [AddEntity::ID, AddPlayer::ID, AddItemEntity::ID];

/// The recorded join without its own entities, so ours get the first Java ids.
pub fn script() -> Script {
    let mut script = Script::bds_spawn();
    script.steps.retain(|step| {
        let Step::Send { packet, .. } = step else { return true };
        !SPAWNS.contains(&RawPacket::parse(packet.clone()).expect("a script packet").id)
    });
    script
}

pub fn vec3([x, y, z]: [f32; 3]) -> Vec3f {
    Vec3f { x, y, z }
}

fn item(key: Key, kind: Type, value: Value) -> Item {
    let legacy_type = match kind {
        Type::Byte => 0,
        Type::Short => 1,
        Type::Int => 2,
        Type::String => 4,
        _ => 7,
    };
    Item { key, r#type: kind, legacy_type, value }
}

pub fn byte(key: Key, v: i8) -> Item {
    item(key, Type::Byte, Value::Default(Plain::Byte(v)))
}

pub fn int(key: Key, v: i32) -> Item {
    item(key, Type::Int, Value::Default(Plain::Int(v)))
}

pub fn text(key: Key, v: &str) -> Item {
    item(key, Type::String, Value::Default(Plain::String(v.into())))
}

pub fn flags(set: &[Flag]) -> Item {
    let bits = set.iter().fold(0, |bits, f| bits | f.0);
    item(Key::Flags, Type::Long, Value::Flags(Flag(bits)))
}

pub fn spawn(kind: &str, id: u64, at: [f32; 3], yaw: f32, metadata: MetadataDictionary) -> AddEntity {
    AddEntity {
        unique_id: id as i64,
        runtime_id: id,
        entity_type: kind.into(),
        position: vec3(at),
        velocity: vec3([0.0; 3]),
        pitch: 0.0,
        yaw,
        head_yaw: yaw,
        body_yaw: yaw,
        attributes: Vec::new(),
        metadata,
        properties: no_properties(),
        links: Vec::new(),
    }
}

fn no_properties() -> EntityProperties {
    EntityProperties { ints: Vec::new(), floats: Vec::new() }
}

pub fn data(id: u64, metadata: MetadataDictionary) -> SetEntityData {
    SetEntityData { runtime_entity_id: id, metadata, properties: no_properties(), tick: 0 }
}

pub fn stack(network_id: i16, count: u16) -> ItemV4 {
    ItemV4 { network_id, count, metadata: 0, has_stack_id: true, stack_id: Some(700), block_runtime_id: 0, extra: ItemV4Extra::Default(None) }
}
