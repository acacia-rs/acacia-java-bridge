//! Current BDS has a block per skull kind (`skeleton_skull`, `creeper_head`, ...), which acacia-anvil maps to the Java
//! block of the same kind, and its block entity's `SkullType` is the legacy sentinel -1 (see docs/DESIGN.md, Skull
//! owners). This swap is only a fallback for a server that still keeps the kind in `SkullType` >= 0: it changes the
//! block, keeping rotation or facing. Bedrock player heads carry no owner, so they stay on Java's default skin.

use acacia_anvil::{
    column::JavaColumn,
    mapping::{self, JavaState},
    section::VOLUME,
};
use acacia_nbt::Value;

/// Java block names by `SkullType`: floor block, wall block.
const KINDS: [(&str, &str); 7] = [
    ("skeleton_skull", "skeleton_wall_skull"),
    ("wither_skeleton_skull", "wither_skeleton_wall_skull"),
    ("zombie_head", "zombie_wall_head"),
    ("player_head", "player_wall_head"),
    ("creeper_head", "creeper_wall_head"),
    ("dragon_head", "dragon_wall_head"),
    ("piglin_head", "piglin_wall_head"),
];

/// The Java block for skull kind `skull_type`, on a wall or on the floor.
fn block_name(skull_type: i64, wall: bool) -> Option<String> {
    let (floor, on_wall) = KINDS.get(usize::try_from(skull_type).ok()?)?;
    Some(format!("minecraft:{}", if wall { on_wall } else { floor }))
}

fn is_skull(block: &str) -> bool {
    KINDS.iter().any(|(floor, wall)| block.strip_prefix("minecraft:").is_some_and(|b| b == *floor || b == *wall))
}

fn skull_type(be: &Value) -> Option<i64> {
    match be.get("SkullType")? {
        Value::Byte(b) => Some(i64::from(*b)),
        Value::Int(i) => Some(i64::from(*i)),
        _ => None,
    }
}

/// Swaps each skull block in `col` for the one its `SkullType` names.
pub fn retype<'a>(col: &mut JavaColumn, block_entities: impl IntoIterator<Item = ([i32; 3], &'a Value)>, buf: &mut [JavaState; VOLUME]) {
    let j = mapping::java();
    let mut edits = Vec::new();
    for (pos, be) in block_entities {
        let (lx, ly, lz) = (pos[0] - col.x * 16, pos[1] - col.min_y(), pos[2] - col.z * 16);
        let Some(Value::String(id)) = be.get("id") else { continue };
        if &**id != "Skull" || !(0..16).contains(&lx) || !(0..16).contains(&lz) || !(0..col.height()).contains(&ly) {
            continue;
        }
        let state = col.block(lx as usize, pos[1], lz as usize);
        let current = j.block(state).name;        if !is_skull(current) {
            continue;
        }
        let Some(name) = skull_type(be).and_then(|t| block_name(t, current.contains("_wall_"))) else { continue };
        let props: Vec<_> = j.properties(state).collect();
        if let Some(new) = j.state(&name, &props).filter(|&n| n != state) {
            edits.push(([lx as usize, ly as usize, lz as usize], new));
        }
    }
    if !edits.is_empty() {
        col.apply_edits(&mut edits, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_pick_floor_or_wall_blocks() {
        assert_eq!(block_name(0, false).as_deref(), Some("minecraft:skeleton_skull"));
        assert_eq!(block_name(1, true).as_deref(), Some("minecraft:wither_skeleton_wall_skull"));
        assert_eq!(block_name(2, false).as_deref(), Some("minecraft:zombie_head"));
        assert_eq!(block_name(5, true).as_deref(), Some("minecraft:dragon_wall_head"));
        assert_eq!(block_name(7, false), None);
        assert_eq!(block_name(-1, false), None);
    }

    #[test]
    fn sentinel_type_leaves_the_block_alone() {
        let be = Value::Compound(vec![("SkullType".into(), Value::Byte(-1))]);
        assert_eq!(skull_type(&be), Some(-1));
        assert_eq!(skull_type(&be).and_then(|t| block_name(t, false)), None);
        assert_eq!(skull_type(&Value::Compound(vec![])), None);
    }

    #[test]
    fn every_kind_is_a_java_block() {
        let j = mapping::java();
        for (floor, wall) in KINDS {
            assert!(j.find_block(&format!("minecraft:{floor}")).is_some(), "{floor}");
            assert!(j.find_block(&format!("minecraft:{wall}")).is_some(), "{wall}");
        }
    }

    #[test]
    fn skull_blocks_are_recognised() {
        assert!(is_skull("minecraft:creeper_wall_head"));
        assert!(!is_skull("minecraft:stone"));
    }
}
