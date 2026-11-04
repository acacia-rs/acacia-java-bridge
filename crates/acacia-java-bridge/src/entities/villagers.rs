//! Villager and zombie villager data. Bedrock's `villager_v2` keeps the profession in `Variant` and the biome
//! type in `MarkVariant` (the pack's `minecraft:variant` / `minecraft:mark_variant` groups); `TradeTier` is level - 1.

use std::str::FromStr;

use acacia_bot::{proto::types::MetadataDictionaryItemKey as Key, state::Entity};
use azalea_entity::VillagerData;
use azalea_registry::builtin::{VillagerKind, VillagerProfession};

const PROFESSIONS: [&str; 15] = [
    "none", "farmer", "fisherman", "shepherd", "fletcher", "librarian", "cartographer", "cleric", "armorer", "weaponsmith", "toolsmith",
    "butcher", "leatherworker", "mason", "nitwit",
];
const KINDS: [&str; 7] = ["plains", "desert", "jungle", "savanna", "snow", "swamp", "taiga"];

pub fn data(e: &Entity) -> Option<VillagerData> {
    let m = &e.metadata;
    let profession = PROFESSIONS.get(usize::try_from(m.int(Key::Variant)).ok()?)?;
    let kind = KINDS.get(usize::try_from(m.int(Key::MarkVariant)).ok()?)?;
    Some(VillagerData {
        kind: VillagerKind::from_str(kind).ok()?,
        profession: VillagerProfession::from_str(profession).ok()?,
        level: m.int(Key::TradeTier).clamp(0, 4) as u32 + 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_a_java_registry_entry() {
        assert!(PROFESSIONS.iter().all(|p| VillagerProfession::from_str(p).is_ok()));
        assert!(KINDS.iter().all(|k| VillagerKind::from_str(k).is_ok()));
    }
}
