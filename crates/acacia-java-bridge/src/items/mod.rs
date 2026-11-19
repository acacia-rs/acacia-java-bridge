//! Bedrock item → Java item, from `data/items.tsv` (see `tools/gen-items.py`).

use std::{collections::HashMap, str::FromStr, sync::LazyLock};

use acacia_java_proto::item::ItemStack;
use azalea_registry::{Registry, builtin::ItemKind};

#[cfg(test)]
pub(crate) mod azalea_tests;
mod books;
pub mod components;
pub mod potions;
mod stew;
pub mod trims;
#[cfg(test)]
mod wire_tests;

/// A non-empty Java stack; a slot is `Option<Stack>`, `None` being empty.
pub type Stack = ItemStack;

pub fn stack(kind: ItemKind, count: i32) -> Stack {
    ItemStack::new(kind.to_u32() as i32, count)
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
            let (Ok(data), Ok(java)) = (data.parse(), ItemKind::from_str(java)) else { continue };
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
        return Some(ItemKind::TippedArrow);
    }
    TABLE.exact.get(&(bedrock, metadata)).or_else(|| TABLE.by_name.get(bedrock)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_java_name_parses() {
        let tsv = include_str!("../../data/items.tsv");
        let unknown: Vec<_> = tsv.lines().filter_map(|l| l.split('\t').nth(2)).filter(|j| ItemKind::from_str(j).is_err()).collect();
        assert!(unknown.is_empty(), "not in azalea's 26.3 items: {unknown:?}");
    }

    #[test]
    fn legacy_metadata_falls_back_to_the_name() {
        assert_eq!(java("minecraft:acacia_planks", 0), Some(ItemKind::AcaciaPlanks));
        assert_eq!(java("minecraft:filled_map", 0), Some(ItemKind::FilledMap));
        assert_eq!(java("minecraft:not_an_item", 0), None);
    }
}
