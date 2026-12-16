//! Bedrock item NBT → Java data components: name, lore, durability, enchantments, leather colour, potions, books,
//! trims and banners, as acacia's typed components.

use std::{collections::HashMap, sync::LazyLock};

use acacia_bot::state::ItemStack as BedrockStack;
use acacia_java_proto::{
    item::typed::{BannerLayer, BannerPatterns, DyedColor, GlintOverride, Lore, MAX_LORE_LINES, StoredEnchantments},
    text::Component,
};

use super::{Stack, books, durability, extras, nested, potions, stew, trims, variants};
use crate::{chunks::banner, java::recorded::Registries, maps, registry::ItemKind};

/// Java enchantment names by Bedrock enchantment id (0-40).
const ENCHANTMENTS: [&str; 41] = [
    "protection", "fire_protection", "feather_falling", "blast_protection", "projectile_protection", "thorns", "respiration",
    "depth_strider", "aqua_affinity", "sharpness", "smite", "bane_of_arthropods", "knockback", "fire_aspect", "looting", "efficiency",
    "silk_touch", "unbreaking", "fortune", "power", "punch", "flame", "infinity", "luck_of_the_sea", "lure", "frost_walker", "mending",
    "binding_curse", "vanishing_curse", "impaling", "riptide", "loyalty", "channeling", "multishot", "piercing", "quick_charge",
    "soul_speed", "swift_sneak", "wind_burst", "density", "breach",
];

/// Bedrock enchantment id → Java registry id, from the recorded `minecraft:enchantment` registry.
static IDS: LazyLock<HashMap<i16, i32>> = LazyLock::new(|| {
    let registries = Registries::load().expect("data/config.bin is embedded");
    let ids: HashMap<&str, u32> = registries.entries("minecraft:enchantment").collect();
    (0i16..).zip(ENCHANTMENTS).filter_map(|(bedrock, name)| Some((bedrock, *ids.get(format!("minecraft:{name}").as_str())? as i32))).collect()
});

/// Java banner pattern name (`cross`) → registry id, from the recorded `minecraft:banner_pattern` registry.
static BANNER_PATTERNS: LazyLock<HashMap<String, i32>> = LazyLock::new(|| {
    let registries = Registries::load().expect("data/config.bin is embedded");
    registries.entries("minecraft:banner_pattern").filter_map(|(name, id)| Some((name.strip_prefix("minecraft:")?.to_owned(), id as i32))).collect()
});

pub fn java_enchantment_id(bedrock: i16) -> Option<u32> {
    IDS.get(&bedrock).map(|&id| id as u32)
}

/// `count` of `kind` with the components its Bedrock item carries.
pub fn apply(kind: ItemKind, count: i32, bedrock: &BedrockStack) -> Stack {
    let mut stack = super::stack(kind, count);
    let c = &mut stack.components;
    if let Some(name) = &bedrock.custom_name {
        c.set_custom_name(&Component::from_legacy(name));
    }
    if !bedrock.lore.is_empty() {
        c.set(&Lore(bedrock.lore.iter().take(MAX_LORE_LINES).map(|l| Component::from_legacy(l)).collect()));
    }
    c.damage = damage(kind, bedrock.damage());
    if let Some([r, g, b]) = bedrock.custom_color().filter(|_| kind.name() != "minecraft:firework_star") {
        c.set(&DyedColor(i32::from_be_bytes([0, r, g, b])));
    }
    c.map_id = bedrock.map_id().filter(|_| kind.name() == "minecraft:filled_map").map(|id| maps::java_id(id));
    let potion = match kind.name() {
        "minecraft:potion" | "minecraft:splash_potion" | "minecraft:lingering_potion" => potions::contents(bedrock.metadata),
        "minecraft:tipped_arrow" => potions::arrow(bedrock.metadata),
        _ => None,
    };
    if let Some(contents) = potion {
        c.set(&contents);
    }
    if let Some(effects) = stew::effects(bedrock.metadata).filter(|_| kind.name() == "minecraft:suspicious_stew") {
        c.set(&effects);
    }
    books::apply(&mut stack, kind, bedrock);
    let c = &mut stack.components;
    if let Some(trim) = trims::component(bedrock) {
        c.set(&trim);
    }
    extras::apply(kind.name(), bedrock, c);
    nested::apply(kind.name(), bedrock, c);
    variants::apply(kind.name(), bedrock, c);
    let layers = banner_layers(bedrock);
    if !layers.is_empty() {
        c.set(&BannerPatterns(layers));
    }
    let levels = enchantments(bedrock);
    if levels.is_empty() {
        return stack;
    }
    if kind.name() == "minecraft:enchanted_book" {
        c.set(&StoredEnchantments(levels));
        c.set(&GlintOverride(true));
    } else {
        c.enchantments = levels;
    }
    stack
}

/// The damage Java shows: only for items Java gives durability, and never the broken value.
fn damage(kind: ItemKind, damage: i32) -> Option<i32> {
    let max = durability::max_damage(kind)?;
    (damage > 0).then(|| damage.min(max - 1))
}

fn banner_layers(bedrock: &BedrockStack) -> Vec<BannerLayer> {
    let Some(nbt) = &bedrock.nbt else { return Vec::new() };
    banner::layers(&nbt.value)
        .into_iter()
        .filter_map(|(pattern, dye)| Some(BannerLayer { pattern: *BANNER_PATTERNS.get(pattern)?, color: dye as i32 }))
        .collect()
}

/// `(Java enchantment id, level)` by id, so equal stacks compare equal.
pub fn enchantments(bedrock: &BedrockStack) -> Vec<(i32, i32)> {
    let mut levels: Vec<_> = bedrock
        .enchantments()
        .into_iter()
        .filter(|&(_, level)| level > 0)
        .filter_map(|(id, level)| Some((*IDS.get(&id)?, i32::from(level))))
        .collect();
    levels.sort_unstable();
    levels
}

#[cfg(test)]
mod tests;
