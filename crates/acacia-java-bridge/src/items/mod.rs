//! Bedrock item → Java item, from `data/items.tsv` (see `tools/gen-items.py`).

use std::{collections::HashMap, sync::LazyLock};

use acacia_java_proto::item::ItemStack;

use crate::registry::ItemKind;

mod books;
pub mod components;
#[cfg(test)]
mod contents_tests;
mod durability;
mod extras;
mod nested;
pub mod potions;
mod stew;
pub mod trims;
mod variants;
#[cfg(test)]
mod wire_tests;

pub use extras::unread_keys;

/// A non-empty Java stack; a slot is `Option<Stack>`, `None` being empty.
pub type Stack = ItemStack;

pub fn stack(kind: ItemKind, count: i32) -> Stack {
    ItemStack::new(kind.0, count)
}

static TABLE: LazyLock<Table> = LazyLock::new(|| Table::parse(include_str!("../../data/items.tsv")));

struct Table {
    exact: HashMap<(&'static str, u32), ItemKind>,
    by_name: HashMap<&'static str, ItemKind>,
}

impl Table {
    fn parse(tsv: &'static str) -> Self {
        let mut table = Table { exact: HashMap::new(), by_name: HashMap::new() };
        for line in tsv.lines() {
            let mut fields = line.split('\t');
            let (Some(bedrock), Some(data), Some(java)) = (fields.next(), fields.next(), fields.next()) else { continue };
            let (Ok(data), Some(java)) = (data.parse(), ItemKind::from_name(java)) else { continue };
            table.exact.insert((bedrock, data), java);
            table.by_name.entry(bedrock).or_insert(java);
        }
        table
    }
}

/// Every Bedrock item name with the Java item it maps to (metadata 0 or the first row).
pub fn all() -> impl Iterator<Item = (&'static str, ItemKind)> {
    TABLE.by_name.iter().map(|(&name, &kind)| (name, kind))
}

/// The Java item for a Bedrock item name and metadata. Some of Geyser's metadata are legacy (planks, stone
/// variants) while current Bedrock sends 0, so a metadata miss falls back to the name alone.
pub fn java(bedrock: &str, metadata: u32) -> Option<ItemKind> {
    if bedrock == "minecraft:arrow" && potions::arrow(metadata).is_some() {
        return Some(ItemKind::named("tipped_arrow"));
    }
    // Java's is a plain compass with a `lodestone_tracker`
    if bedrock == "minecraft:lodestone_compass" {
        return Some(ItemKind::named("compass"));
    }
    TABLE.exact.get(&(bedrock, metadata)).or_else(|| TABLE.by_name.get(bedrock)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_java_name_parses() {
        let tsv = include_str!("../../data/items.tsv");
        let unknown: Vec<_> = tsv.lines().filter_map(|l| l.split('\t').nth(2)).filter(|j| ItemKind::from_name(j).is_none()).collect();
        assert!(unknown.is_empty(), "not in the 26.3 item registry: {unknown:?}");
    }

    #[test]
    fn legacy_metadata_falls_back_to_the_name() {
        assert_eq!(java("minecraft:acacia_planks", 0), Some(ItemKind::named("acacia_planks")));
        assert_eq!(java("minecraft:filled_map", 0), Some(ItemKind::named("filled_map")));
        assert_eq!(java("minecraft:lodestone_compass", 0), Some(ItemKind::named("compass")));
        assert_eq!(java("minecraft:not_an_item", 0), None);
    }
}
