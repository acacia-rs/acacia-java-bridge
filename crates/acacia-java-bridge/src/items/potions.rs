//! Bedrock potion types (the potion item's metadata) → Java `potion_contents`.

use std::{collections::HashMap, str::FromStr, sync::LazyLock};

use acacia_java_proto::item::typed::PotionContents;
use azalea_registry::{Registry, builtin::Potion};

/// Bedrock potion type → Java potion name. Bedrock's "decay" (36) and the unobtainable 2 and 47+ have no Java potion.
const TYPES: [(u32, &str); 44] = [
    (0, "water"), (1, "mundane"), (3, "thick"), (4, "awkward"), (5, "night_vision"), (6, "long_night_vision"),
    (7, "invisibility"), (8, "long_invisibility"), (9, "leaping"), (10, "long_leaping"), (11, "strong_leaping"),
    (12, "fire_resistance"), (13, "long_fire_resistance"), (14, "swiftness"), (15, "long_swiftness"),
    (16, "strong_swiftness"), (17, "slowness"), (18, "long_slowness"), (19, "water_breathing"),
    (20, "long_water_breathing"), (21, "healing"), (22, "strong_healing"), (23, "harming"), (24, "strong_harming"),
    (25, "poison"), (26, "long_poison"), (27, "strong_poison"), (28, "regeneration"), (29, "long_regeneration"),
    (30, "strong_regeneration"), (31, "strength"), (32, "long_strength"), (33, "strong_strength"), (34, "weakness"),
    (35, "long_weakness"), (37, "turtle_master"), (38, "long_turtle_master"), (39, "strong_turtle_master"),
    (40, "slow_falling"), (41, "long_slow_falling"), (42, "strong_slowness"), (43, "wind_charged"), (44, "weaving"),
    (45, "oozing"),
];
const INFESTED: (u32, &str) = (46, "infested");

static POTIONS: LazyLock<HashMap<u32, Potion>> = LazyLock::new(|| {
    TYPES.iter().chain([&INFESTED]).filter_map(|&(id, name)| Some((id, Potion::from_str(&format!("minecraft:{name}")).ok()?))).collect()
});

pub fn contents(bedrock_type: u32) -> Option<PotionContents> {
    Some(PotionContents { potion: Some(POTIONS.get(&bedrock_type)?.to_u32() as i32), ..PotionContents::default() })
}

/// A Bedrock arrow's aux value is its potion type plus one (BDS 1.26: arrow 6 is night vision, 15 swiftness); 0 is a
/// plain arrow, and the water-like types have no tipped arrow.
pub fn arrow(aux: u32) -> Option<PotionContents> {
    const FIRST_TIPPED: u32 = 6;
    contents(aux.checked_sub(1).filter(|_| aux >= FIRST_TIPPED)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_type_is_a_java_potion() {
        assert_eq!(POTIONS.len(), TYPES.len() + 1);
    }

    #[test]
    fn azalea_and_acacia_number_the_potions_alike() {
        for &(_, name) in TYPES.iter().chain([&INFESTED]) {
            let azalea = Potion::from_str(&format!("minecraft:{name}")).unwrap().to_u32() as i32;
            assert_eq!(acacia_java_proto::registry::POTION.id_lenient(name), Some(azalea), "{name}");
        }
    }

    fn id(potion: Potion) -> Option<i32> {
        Some(potion.to_u32() as i32)
    }

    #[test]
    fn arrows_carry_their_potion_plus_one() {
        assert_eq!(arrow(6).unwrap().potion, id(Potion::NightVision));
        assert_eq!(arrow(15).unwrap().potion, id(Potion::Swiftness));
        assert!(arrow(0).is_none());
    }

    #[test]
    fn awkward_and_long_night_vision() {
        assert_eq!(contents(4).unwrap().potion, id(Potion::Awkward));
        assert_eq!(contents(6).unwrap().potion, id(Potion::LongNightVision));
        assert!(contents(36).is_none());
    }
}
