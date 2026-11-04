//! Bedrock item NBT → Java data components: name, lore, durability, enchantments, leather colour.

use std::{collections::HashMap, sync::LazyLock};

use acacia_bot::state::ItemStack as BedrockStack;
use azalea_chat::FormattedText;
use azalea_inventory::{
    ItemStack,
    components::{CustomName, Damage, DyedColor, EnchantmentGlintOverride, Enchantments, Lore, MaxDamage, StoredEnchantments},
    default_components::get_default_component,
};
use azalea_registry::{DataRegistry, builtin::ItemKind, data::Enchantment};

use crate::java::recorded::Registries;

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
        stack = stack.with_component(Lore { lines: bedrock.lore.iter().map(|l| FormattedText::from(l.as_str())).collect() });
    }
    if let Some(amount) = damage(kind, bedrock.damage()) {
        stack = stack.with_component(Damage { amount });
    }
    if let Some([r, g, b]) = bedrock.custom_color() {
        stack = stack.with_component(DyedColor { rgb: i32::from_be_bytes([0, r, g, b]) });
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

fn enchantments(bedrock: &BedrockStack) -> HashMap<Enchantment, i32> {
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
    fn damage_needs_durability_and_stays_below_max() {
        assert_eq!(damage(ItemKind::DiamondSword, 10), Some(10));
        assert_eq!(damage(ItemKind::DiamondSword, 5000), Some(1560));
        assert_eq!(damage(ItemKind::DiamondSword, 0), None);
        assert_eq!(damage(ItemKind::Dirt, 3), None);
    }
}
