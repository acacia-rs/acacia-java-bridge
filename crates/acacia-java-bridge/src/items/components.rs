//! Bedrock item NBT → Java data components: name, lore, durability, enchantments, leather colour.

use std::{collections::HashMap, sync::LazyLock};

use acacia_bot::state::ItemStack as BedrockStack;
use azalea_chat::FormattedText;
use azalea_inventory::{
    ItemStack,
    components::{
        BannerPatternLayer, BannerPatterns, CustomName, Damage, DyedColor, EnchantmentGlintOverride, Enchantments, Lore, MapId,
        MaxDamage, StoredEnchantments,
    },
    default_components::get_default_component,
};
use azalea_registry::{DataRegistry, builtin::ItemKind, data::Enchantment};

use super::{books, potions, stew, trims};
use crate::{chunks::banner, java::recorded::Registries, maps};

/// `ItemLore.STREAM_CODEC` is `list(256)`: more lines fail the client's decode.
const MAX_LORE_LINES: usize = 256;

/// Java enchantment names by Bedrock enchantment id (0-40).
const ENCHANTMENTS: [&str; 41] = [
    "protection", "fire_protection", "feather_falling", "blast_protection", "projectile_protection", "thorns", "respiration",
    "depth_strider", "aqua_affinity", "sharpness", "smite", "bane_of_arthropods", "knockback", "fire_aspect", "looting", "efficiency",
    "silk_touch", "unbreaking", "fortune", "power", "punch", "flame", "infinity", "luck_of_the_sea", "lure", "frost_walker", "mending",
    "binding_curse", "vanishing_curse", "impaling", "riptide", "loyalty", "channeling", "multishot", "piercing", "quick_charge",
    "soul_speed", "swift_sneak", "wind_burst", "density", "breach",
];

/// Bedrock enchantment id → Java registry id, from the recorded `minecraft:enchantment` registry.
static IDS: LazyLock<HashMap<i16, u32>> = LazyLock::new(|| {
    let registries = Registries::load().expect("data/config.bin is embedded");
    let ids: HashMap<&str, u32> = registries.entries("minecraft:enchantment").collect();
    (0i16..).zip(ENCHANTMENTS).filter_map(|(bedrock, name)| Some((bedrock, *ids.get(format!("minecraft:{name}").as_str())?))).collect()
});

/// Java banner pattern name (`cross`) → registry id, from the recorded `minecraft:banner_pattern` registry.
static BANNER_PATTERNS: LazyLock<HashMap<String, u32>> = LazyLock::new(|| {
    let registries = Registries::load().expect("data/config.bin is embedded");
    registries.entries("minecraft:banner_pattern").filter_map(|(name, id)| Some((name.strip_prefix("minecraft:")?.to_owned(), id))).collect()
});

pub fn java_enchantment_id(bedrock: i16) -> Option<u32> {
    IDS.get(&bedrock).copied()
}

/// `stack` with the components its Bedrock item carries.
pub fn apply(stack: ItemStack, bedrock: &BedrockStack) -> ItemStack {
    let kind = stack.kind();
    let mut stack = stack;
    if let Some(name) = &bedrock.custom_name {
        stack = stack.with_component(CustomName { name: FormattedText::from(name.as_str()) });
    }
    if !bedrock.lore.is_empty() {
        let lines = bedrock.lore.iter().take(MAX_LORE_LINES).map(|l| FormattedText::from(l.as_str())).collect();
        stack = stack.with_component(Lore { lines });
    }
    if let Some(amount) = damage(kind, bedrock.damage()) {
        stack = stack.with_component(Damage { amount });
    }
    if let Some([r, g, b]) = bedrock.custom_color() {
        stack = stack.with_component(DyedColor { rgb: i32::from_be_bytes([0, r, g, b]) });
    }
    if let Some(id) = bedrock.map_id().filter(|_| kind == ItemKind::FilledMap) {
        stack = stack.with_component(MapId { id: maps::java_id(id) });
    }
    let potion = match kind {
        ItemKind::Potion | ItemKind::SplashPotion | ItemKind::LingeringPotion => potions::contents(bedrock.metadata),
        ItemKind::TippedArrow => potions::arrow(bedrock.metadata),
        _ => None,
    };
    if let Some(contents) = potion {
        stack = stack.with_component(contents);
    }
    if let Some(effects) = stew::effects(bedrock.metadata).filter(|_| kind == ItemKind::SuspiciousStew) {
        stack = stack.with_component(effects);
    }
    let mut stack = books::apply(stack, bedrock);
    if let Some(trim) = trims::component(bedrock) {
        stack = stack.with_component(trim);
    }
    let patterns = banner_layers(bedrock);
    if !patterns.is_empty() {
        stack = stack.with_component(BannerPatterns { patterns });
    }
    let levels = enchantments(bedrock);
    if levels.is_empty() {
        return stack;
    }
    if kind == ItemKind::EnchantedBook {
        stack.with_component(StoredEnchantments { enchantments: levels }).with_component(EnchantmentGlintOverride { show_glint: true })
    } else {
        stack.with_component(Enchantments { levels })
    }
}

/// The damage Java shows: only for items Java gives durability, and never the broken value.
fn damage(kind: ItemKind, damage: i32) -> Option<i32> {
    let max = get_default_component::<MaxDamage>(kind)?.amount;
    (damage > 0).then(|| damage.min(max - 1))
}

/// Java's registry holder is the entry id plus one on the wire (0 means an inline value).
fn banner_layers(bedrock: &BedrockStack) -> Vec<BannerPatternLayer> {
    let Some(nbt) = &bedrock.nbt else { return Vec::new() };
    banner::layers(&nbt.value)
        .into_iter()
        .filter_map(|(pattern, dye)| {
            let id = BANNER_PATTERNS.get(pattern)?;
            Some(BannerPatternLayer { pattern: *id as i32 + 1, color: dye as i32 })
        })
        .collect()
}

pub fn enchantments(bedrock: &BedrockStack) -> HashMap<Enchantment, i32> {
    bedrock
        .enchantments()
        .into_iter()
        .filter(|&(_, level)| level > 0)
        .filter_map(|(id, level)| Some((Enchantment::new_raw(*IDS.get(&id)?), i32::from(level))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bedrock_enchantment_has_a_java_id() {
        assert_eq!(IDS.len(), ENCHANTMENTS.len());
    }

    #[test]
    fn every_banner_pattern_has_a_java_id() {
        for (_, java) in banner::PATTERNS {
            assert!(BANNER_PATTERNS.contains_key(java), "{java}");
        }
    }

    #[test]
    fn loom_result_layers_become_a_component() {
        use acacia_bot::proto::nbt::{List, Nbt, Value};
        let layer = Value::Compound(vec![("Color".into(), Value::Int(1)), ("Pattern".into(), Value::String("cr".into()))]);
        let nbt = Nbt {
            name: String::new(),
            value: Value::Compound(vec![("Patterns".into(), Value::List(List { tag: 10, items: vec![layer] }))]),
        };
        let stack = BedrockStack { network_id: 1, count: 1, nbt: Some(nbt), ..Default::default() };
        let layers = banner_layers(&stack);
        assert_eq!(layers, vec![BannerPatternLayer { pattern: BANNER_PATTERNS["cross"] as i32 + 1, color: 14 }]);
    }

    #[test]
    fn damage_needs_durability_and_stays_below_max() {
        assert_eq!(damage(ItemKind::DiamondSword, 10), Some(10));
        assert_eq!(damage(ItemKind::DiamondSword, 5000), Some(1560));
        assert_eq!(damage(ItemKind::DiamondSword, 0), None);
        assert_eq!(damage(ItemKind::Dirt, 3), None);
    }
}
