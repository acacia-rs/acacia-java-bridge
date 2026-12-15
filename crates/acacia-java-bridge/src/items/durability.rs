//! Maximum damage of the Java items that have durability, from `data/max_damage.tsv` (the 26.3 item defaults;
//! tool and armour tiers spot-checked against `ArmorMaterials`/`ToolMaterial`, docs/PROTOCOL_AUDIT.md).

use std::{collections::HashMap, sync::LazyLock};

use crate::registry::ItemKind;

static TABLE: LazyLock<HashMap<&'static str, i32>> = LazyLock::new(|| {
    include_str!("../../data/max_damage.tsv").lines().filter_map(|l| l.split_once('\t')).filter_map(|(n, d)| Some((n, d.parse().ok()?))).collect()
});

pub fn max_damage(kind: ItemKind) -> Option<i32> {
    TABLE.get(kind.name()).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_durabilities() {
        assert_eq!(max_damage(ItemKind::named("diamond_sword")), Some(1561));
        assert_eq!(max_damage(ItemKind::named("elytra")), Some(432));
        assert_eq!(max_damage(ItemKind::named("netherite_chestplate")), Some(592));
        assert_eq!(max_damage(ItemKind::named("stone")), None);
    }

    #[test]
    fn every_row_is_a_java_item() {
        assert!(TABLE.keys().all(|n| ItemKind::from_name(n).is_some()));
    }
}
