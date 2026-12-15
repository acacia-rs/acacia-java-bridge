//! Bedrock block entity NBT → Java block entity data for the ones that change what is drawn: signs and banners.
//! Beds, flower pots, shulker boxes, lecterns and chests only change block states, which acacia-anvil's
//! `blockentity::apply` already folds into the column; the client makes their (data-less) entities itself.
//! Skull kinds are block swaps too (`skull.rs`).

use acacia_anvil::{column::JavaColumn, mapping};
use acacia_java_proto::tag::Tag;
use acacia_nbt::Value;

use super::banner;
use crate::registry::BlockEntityKind;

#[derive(Clone, Debug, PartialEq)]
pub struct JavaBlockEntity {
    pub pos: [i32; 3],
    pub kind: BlockEntityKind,
    pub tag: Tag,
}

/// Bedrock ids whose data the Java renderer needs.
pub const WATCHED: [&str; 9] = ["Sign", "HangingSign", "Banner", "Bed", "FlowerPot", "Skull", "ShulkerBox", "Lectern", "Chest"];

/// Java `DyeColor` order and its sign text colour (RGB), for the nearest match to Bedrock's `SignTextColor`.
pub const DYES: [(&str, u32); 16] = [
    ("white", 0xF9FFFE),
    ("orange", 0xF9801D),
    ("magenta", 0xC74EBD),
    ("light_blue", 0x3AB3DA),
    ("yellow", 0xFED83D),
    ("lime", 0x80C71F),
    ("pink", 0xF38BAA),
    ("gray", 0x474F52),
    ("light_gray", 0x9D9D97),
    ("cyan", 0x169C9C),
    ("purple", 0x8932B8),
    ("blue", 0x3C44AA),
    ("brown", 0x835432),
    ("green", 0x5E7C16),
    ("red", 0xB02E26),
    ("black", 0x1D1D21),
];

/// `block_entities` are world positions and Bedrock NBT; the column supplies the Java block each sits in.
pub fn convert<'a>(col: &JavaColumn, block_entities: impl IntoIterator<Item = ([i32; 3], &'a Value)>) -> Vec<JavaBlockEntity> {
    let j = mapping::java();
    let mut out = Vec::new();
    for (pos, be) in block_entities {
        let (lx, lz) = (pos[0] - col.x * 16, pos[2] - col.z * 16);
        if !(0..16).contains(&lx) || !(0..16).contains(&lz) || !(col.min_y()..col.min_y() + col.height()).contains(&pos[1]) {
            continue;
        }
        let name = j.block(col.block(lx as usize, pos[1], lz as usize)).name;
        let Some(Value::String(id)) = be.get("id") else { continue };
        let made = match &**id {
            "Sign" | "HangingSign" => sign_kind(name).map(|kind| (kind, sign(be))),
            "Banner" if name.ends_with("_banner") => Some((BlockEntityKind::named("banner"), banner::tag(be))),
            _ => None,
        };
        if let Some((kind, tag)) = made {
            out.push(JavaBlockEntity { pos, kind, tag });
        }
    }
    out
}

/// Java names hanging signs `oak_hanging_sign` and `oak_wall_hanging_sign`; both are `_sign` blocks like the plain ones.
fn sign_kind(block: &str) -> Option<BlockEntityKind> {
    match block {
        b if !b.ends_with("_sign") => None,
        b if b.contains("_hanging_sign") => Some(BlockEntityKind::named("hanging_sign")),
        _ => Some(BlockEntityKind::named("sign")),
    }
}

fn sign(be: &Value) -> Tag {
    compound([
        ("front_text", sign_side(be.get("FrontText"))),
        ("back_text", sign_side(be.get("BackText"))),
        ("is_waxed", flag(be.get("IsWaxed"))),
    ])
}

/// A compound of the entries, in order.
pub(super) fn compound<const N: usize>(entries: [(&str, Tag); N]) -> Tag {
    Tag::Compound(entries.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}

fn sign_side(side: Option<&Value>) -> Tag {
    let text = match side.and_then(|s| s.get("Text")) {
        Some(Value::String(t)) => t.to_string(),
        _ => String::new(),
    };
    let mut lines: Vec<String> = text.split('\n').take(4).map(str::to_owned).collect();
    lines.resize(4, String::new());
    let rgb = match side.and_then(|s| s.get("SignTextColor")) {
        Some(Value::Int(c)) => *c as u32 & 0xFFFFFF,
        _ => 0,
    };
    compound([
        ("messages", Tag::List(lines.into_iter().map(Tag::String).collect())),
        ("color", Tag::String(nearest_dye(rgb).to_owned())),
        ("has_glowing_text", flag(side.and_then(|s| s.get("IgnoreLighting")))),
    ])
}

fn flag(v: Option<&Value>) -> Tag {
    Tag::Byte(matches!(v, Some(Value::Byte(b)) if *b != 0) as i8)
}

fn nearest_dye(rgb: u32) -> &'static str {
    let dist = |c: u32| (0..3).map(|i| ((rgb >> (8 * i) & 255) as i32 - (c >> (8 * i) & 255) as i32).pow(2)).sum::<i32>();
    DYES.iter().min_by_key(|(_, c)| dist(*c)).map_or("black", |(name, _)| name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_blocks_pick_their_entity_kind() {
        let (sign, hanging) = (Some(BlockEntityKind::named("sign")), Some(BlockEntityKind::named("hanging_sign")));
        assert_eq!(sign_kind("minecraft:oak_sign"), sign);
        assert_eq!(sign_kind("minecraft:birch_wall_sign"), sign);
        assert_eq!(sign_kind("minecraft:cherry_hanging_sign"), hanging);
        assert_eq!(sign_kind("minecraft:bamboo_wall_hanging_sign"), hanging);
        assert_eq!(sign_kind("minecraft:stone"), None);
    }

    #[test]
    fn black_and_red_text_colours() {
        assert_eq!(nearest_dye(0), "black");
        assert_eq!(nearest_dye(0xB02E26), "red");
    }

    #[test]
    fn short_text_pads_to_four_lines() {
        let side = Value::Compound(vec![("Text".into(), Value::String("hi\nthere".into()))]);
        let Some(Tag::List(messages)) = sign_side(Some(&side)).get("messages").cloned() else { panic!("no messages") };
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[1], Tag::String("there".into()));
    }
}
