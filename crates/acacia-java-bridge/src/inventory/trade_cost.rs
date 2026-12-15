//! A trade's price as Java's `ItemCost`: the item, the count and the components its payment must carry.

use acacia_bot::state::ItemStack as BedrockStack;
use acacia_java_proto::{
    item::{Components, typed::StoredEnchantments},
    server::play::containers::ItemCost,
};
use super::merchant::Item;
use crate::{items::{self, components}, registry::ItemKind};

/// What a payment of `kind` must carry: its potion, its enchantments. Bedrock's "any aux value" (not a potion) and
/// plain items carry nothing.
fn expected(kind: ItemKind, bedrock: &BedrockStack) -> Components {
    let mut components = Components::default();
    if matches!(kind.name(), "minecraft:potion" | "minecraft:splash_potion" | "minecraft:lingering_potion")
        && let Some(potion) = items::potions::contents(bedrock.metadata)
    {
        components.set(&potion);
    }
    let levels = components::enchantments(bedrock);
    if !levels.is_empty() {
        if kind.name() == "minecraft:enchanted_book" {
            components.set(&StoredEnchantments(levels));
        } else {
            components.enchantments = levels;
        }
    }
    components
}

pub fn cost(item: &Item, bedrock: &BedrockStack) -> Option<ItemCost> {
    let kind = items::java(&item.name, item.damage as u32)?;
    Some(ItemCost { item: kind.0, count: i32::from(item.count), components: expected(kind, bedrock) })
}

#[cfg(test)]
mod tests;
