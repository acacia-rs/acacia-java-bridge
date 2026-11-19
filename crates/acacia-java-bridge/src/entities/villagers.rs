//! Villager and zombie villager data. Bedrock's `villager_v2` keeps the profession in `Variant` and the biome
//! type in `MarkVariant` (the pack's `minecraft:variant` / `minecraft:mark_variant` groups); `TradeTier` is level - 1.

use acacia_bot::{proto::types::MetadataDictionaryItemKey as Key, state::Entity};
use acacia_java_proto::{
    VarInt,
    registry::{VILLAGER_PROFESSION, VILLAGER_TYPE},
    server::play::entities::data_types::VillagerData,
};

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
        villager_type: VarInt(VILLAGER_TYPE.require(kind).ok()?),
        profession: VarInt(VILLAGER_PROFESSION.require(profession).ok()?),
        level: VarInt(m.int(Key::TradeTier).clamp(0, 4) + 1),
    })
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use azalea_registry::{
        Registry,
        builtin::{VillagerKind, VillagerProfession},
    };

    use super::*;

    #[test]
    fn every_name_is_a_java_registry_entry_with_the_id_azalea_has() {
        for p in PROFESSIONS {
            assert_eq!(VILLAGER_PROFESSION.require(p).ok(), Some(VillagerProfession::from_str(p).unwrap().to_u32() as i32), "{p}");
        }
        for k in KINDS {
            assert_eq!(VILLAGER_TYPE.require(k).ok(), Some(VillagerKind::from_str(k).unwrap().to_u32() as i32), "{k}");
        }
    }
}
