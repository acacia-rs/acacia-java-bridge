//! Item frames: Bedrock's are blocks (`frame`, `glow_frame`) with an `ItemFrame` / `GlowItemFrame` block entity, never
//! entities. Java draws them as `item_frame` entities, so the bridge reads them off the bot's block entities and
//! spawns one entity per frame. Block entity layout (`RUST_LOG=frames=debug`): `Item` (save-format stack, a map's
//! `tag.map_uuid`), `ItemRotation` (float degrees), `ItemDropChance`; the facing is the block's `facing_direction`.

use std::collections::BTreeMap;

use acacia_bot::{Bot, state::ItemStack as BedrockStack};
use acacia_nbt::{Nbt, Value};
use azalea_core::{direction::Direction, position::Vec3};
use azalea_entity::{EntityDataItem, EntityDataValue};
use azalea_inventory::{ItemStack, ItemStackData};

use crate::items;

const DIRECTION: u8 = 8;
const ITEM: u8 = 9;
const ROTATION: u8 = 10;
/// Java frames turn in eighths of a circle.
const TURNS: i32 = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub position: Vec3,
    pub direction: Direction,
    pub glow: bool,
    pub item: ItemStack,
    pub rotation: i32,
    /// The Bedrock map the item shows, for the map pictures the client needs.
    pub map: Option<i64>,
}

impl Frame {
    /// Entity data 8 (direction), 9 (item) and 10 (rotation).
    pub fn data(&self) -> Vec<EntityDataItem> {
        vec![
            EntityDataItem { index: DIRECTION, value: EntityDataValue::Direction(self.direction) },
            EntityDataItem { index: ITEM, value: EntityDataValue::ItemStack(self.item.clone()) },
            EntityDataItem { index: ROTATION, value: EntityDataValue::Int(self.rotation) },
        ]
    }
}

/// Every frame in the bot's loaded block entities, by block position.
pub fn scan(bot: &Bot) -> BTreeMap<[i32; 3], Frame> {
    let mut out = BTreeMap::new();
    for (pos, nbt) in bot.state().block_entities.iter() {
        let Some(Value::String(id)) = nbt.value.get("id") else { continue };
        if !matches!(&**id, "ItemFrame" | "GlowItemFrame") {
            continue;
        }
        let Some(state) = bot.block_state(*pos) else { continue };
        if !state.name.ends_with("frame") {
            continue;
        }
        let Some(direction) = facing(state.properties) else { continue };
        let (item, map) = nbt.value.get("Item").and_then(convert).map_or((ItemStack::Empty, None), |(i, m)| (i, m));
        let frame = Frame {
            position: Vec3 { x: f64::from(pos[0]) + 0.5, y: f64::from(pos[1]) + 0.5, z: f64::from(pos[2]) + 0.5 },
            direction,
            glow: &**id == "GlowItemFrame" || state.name.contains("glow"),
            map,
            item,
            rotation: rotation(nbt.value.get("ItemRotation")),
        };
        out.insert(*pos, frame);
    }
    out
}

/// Bedrock's `facing_direction`: 0 down, 1 up, 2 north, 3 south, 4 west, 5 east, the way the frame's face points.
fn facing(properties: &str) -> Option<Direction> {
    let value = properties.split(',').find_map(|p| p.strip_prefix("facing_direction="))?;
    Some(match value.parse::<u8>().ok()? {
        0 => Direction::Down,
        1 => Direction::Up,
        2 => Direction::North,
        3 => Direction::South,
        4 => Direction::West,
        5 => Direction::East,
        _ => return None,
    })
}

fn rotation(value: Option<&Value>) -> i32 {
    let degrees = match value {
        Some(Value::Float(f)) => *f,
        Some(Value::Int(i)) => *i as f32,
        Some(Value::Byte(b)) => f32::from(*b),
        _ => 0.0,
    };
    ((degrees / 45.0).round() as i32).rem_euclid(TURNS)
}

/// A save-format stack (`Name`, `Count`, `Damage`, `tag`) as Java's stack, and the Bedrock map it shows.
fn convert(item: &Value) -> Option<(ItemStack, Option<i64>)> {
    let Some(Value::String(name)) = item.get("Name") else { return None };
    let count = match item.get("Count") {
        Some(Value::Byte(c)) => i32::from(*c).max(1),
        _ => 1,
    };
    let metadata = match item.get("Damage") {
        Some(Value::Short(d)) => *d as u32,
        _ => 0,
    };
    let nbt = match item.get("tag") {
        Some(tag @ Value::Compound(_)) => Some(Nbt { name: String::new(), value: tag.clone() }),
        _ => None,
    };
    let custom_name = match nbt.as_ref().and_then(|n| n.value.get("display")).and_then(|d| d.get("Name")) {
        Some(Value::String(s)) => Some(s.to_string()),
        _ => None,
    };
    let bedrock = BedrockStack { network_id: 1, count: count as u16, metadata, custom_name, nbt, ..Default::default() };
    let kind = items::java(name, metadata)?;
    let java = items::components::apply(ItemStack::Present(ItemStackData::new(kind, count)), &bedrock);
    Some((java, bedrock.map_id()))
}

#[cfg(test)]
mod tests {
    use azalea_registry::builtin::ItemKind;

    use super::*;

    fn compound(fields: Vec<(&str, Value)>) -> Value {
        Value::Compound(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    #[test]
    fn facing_reads_the_state_property() {
        assert_eq!(facing("facing_direction=2,item_frame_map_bit=0"), Some(Direction::North));
        assert_eq!(facing("facing_direction=5"), Some(Direction::East));
        assert_eq!(facing("facing_direction=1"), Some(Direction::Up));
        assert_eq!(facing("facing_direction=9"), None);
        assert_eq!(facing(""), None);
    }

    #[test]
    fn rotation_is_eighths_of_a_turn() {
        assert_eq!(rotation(None), 0);
        assert_eq!(rotation(Some(&Value::Float(45.0))), 1);
        assert_eq!(rotation(Some(&Value::Float(315.0))), 7);
        assert_eq!(rotation(Some(&Value::Float(360.0))), 0);
        assert_eq!(rotation(Some(&Value::Float(-45.0))), 7);
    }

    #[test]
    fn a_saved_stack_becomes_a_java_stack() {
        let item = compound(vec![("Name", Value::String("minecraft:diamond".into())), ("Count", Value::Byte(1)), ("Damage", Value::Short(0))]);
        let (java, map) = convert(&item).expect("diamond maps");
        assert_eq!((java.kind(), map), (ItemKind::Diamond, None));
        assert!(convert(&compound(vec![("Name", Value::String("".into()))])).is_none());
    }

    #[test]
    fn a_framed_map_keeps_its_bedrock_id() {
        let tag = compound(vec![("map_uuid", Value::Long(-4_294_967_295))]);
        let item = compound(vec![("Name", Value::String("minecraft:filled_map".into())), ("Count", Value::Byte(1)), ("tag", tag)]);
        let (java, map) = convert(&item).expect("filled map maps");
        assert_eq!((java.kind(), map), (ItemKind::FilledMap, Some(-4_294_967_295)));
    }
}
