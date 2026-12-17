//! Components from data that picks a kind of the item: the ominous banner, a mob bucket's variant, and the blocks an
//! adventure-mode tool may break or a block be placed on.

use acacia_bot::{proto::nbt::Value, state::ItemStack as BedrockStack};
use acacia_java_proto::{
    item::{
        Components,
        typed::{
            AxolotlVariant, BANNER_PATTERNS, CanBreak, CanPlaceOn, ItemName, Rarity, TooltipDisplay, TropicalFishBaseColor,
            TropicalFishPattern, TropicalFishPatternColor,
        },
    },
    text::Component,
};

use crate::{chunks::banner, registry::BlockKind};

/// `Rarity.UNCOMMON`.
const UNCOMMON: i32 = 1;

/// Bedrock's `ColorID` of an axolotl bucket, in Java's variant order.
const AXOLOTLS: [&str; 5] = ["Lucy", "Wild", "Gold", "Cyan", "Blue"];

pub fn apply(item: &str, bedrock: &BedrockStack, c: &mut Components) {
    if !bedrock.can_place_on.is_empty() {
        c.set(&CanPlaceOn(blocks(&bedrock.can_place_on)));
    }
    if !bedrock.can_destroy.is_empty() {
        c.set(&CanBreak(blocks(&bedrock.can_destroy)));
    }
    let Some(nbt) = bedrock.nbt.as_ref().map(|n| &n.value) else { return };
    match item {
        // the layers themselves come from `banner::layers`; this is the rest of `Raid.getOminousBannerTemplate`
        _ if item.ends_with("_banner") && banner::is_ominous(nbt) => {
            c.set(&ItemName(Component::translate("block.minecraft.ominous_banner", Vec::new())));
            c.set(&Rarity(UNCOMMON));
            c.set(&TooltipDisplay { hide_tooltip: false, hidden: vec![BANNER_PATTERNS] });
        }
        "minecraft:tropical_fish_bucket" => tropical_fish(nbt, c),
        "minecraft:axolotl_bucket" => {
            let Some(Value::String(colour)) = nbt.get("ColorID") else { return };
            let named = |name: &&str| colour.strip_prefix("item.axolotlColor").and_then(|c| c.strip_suffix(".name")) == Some(*name);
            if let Some(variant) = AXOLOTLS.iter().position(named) {
                c.set(&AxolotlVariant(variant as i32));
            }
        }
        _ => {}
    }
}

/// `Variant` is the body size, `MarkVariant` the pattern, `Color` and `Color2` dye ids numbered as Java's.
fn tropical_fish(nbt: &Value, c: &mut Components) {
    let int = |key, max| match nbt.get(key) {
        Some(Value::Int(v)) if (0..=max).contains(v) => Some(*v),
        Some(Value::Byte(v)) if (0..=max).contains(&i32::from(*v)) => Some(i32::from(*v)),
        _ => None,
    };
    if let (Some(size), Some(pattern)) = (int("Variant", 1), int("MarkVariant", 5)) {
        c.set(&TropicalFishPattern(size | pattern << 8));
    }
    if let Some(colour) = int("Color", 15) {
        c.set(&TropicalFishBaseColor(colour));
    }
    if let Some(colour) = int("Color2", 15) {
        c.set(&TropicalFishPatternColor(colour));
    }
}

/// Java block ids for Bedrock block names; names Java lacks are dropped, so an empty list still restricts.
fn blocks(names: &[String]) -> Vec<i32> {
    let block = |name: &str| BlockKind::from_name(name).or_else(|| BlockKind::from_name(super::java(name, 0)?.name()));
    let mut ids: Vec<i32> = names.iter().filter_map(|name| block(name)).map(|kind| kind.0).collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}
