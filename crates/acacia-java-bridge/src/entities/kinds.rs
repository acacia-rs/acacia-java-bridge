//! Bedrock entity identifiers → Java entity types.

use crate::registry::EntityKind;

/// `None` for Bedrock-only entities (agent, NPC, camera) and anything this table doesn't know yet. `variant` is
/// Bedrock's `Variant` metadata, which picks the boat's wood.
pub fn java(bedrock: &str, variant: i32) -> Option<EntityKind> {
    let name = bedrock.strip_prefix("minecraft:").unwrap_or(bedrock);
    if let Some(boat) = boat(name, variant) {
        return EntityKind::from_name(&boat);
    }
    let name = RENAMED.iter().find(|(b, _)| *b == name).map_or(name, |(_, j)| j);
    EntityKind::from_name(name)
}

/// Bedrock boat variants in order; 7 is the bamboo raft (the pack's `is_variant 7` rule). 8 and 9 were read off
/// BDS 1.26.52 dispensers (`PROBE_ARGS=boats`); a variant past the table draws as oak.
const WOODS: [&str; 10] = ["oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove", "bamboo", "cherry", "pale_oak"];

fn boat(name: &str, variant: i32) -> Option<String> {
    let chest = match name {
        "boat" => "",
        "chest_boat" => "chest_",
        _ => return None,
    };
    let wood = usize::try_from(variant).ok().and_then(|v| WOODS.get(v)).unwrap_or(&WOODS[0]);
    Some(match *wood {
        "bamboo" => format!("bamboo_{chest}raft"),
        wood => format!("{wood}_{chest}boat"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_boat_variant_is_a_java_entity() {
        for variant in 0..WOODS.len() as i32 {
            assert!(java("minecraft:boat", variant).is_some(), "boat {variant}");
            assert!(java("minecraft:chest_boat", variant).is_some(), "chest boat {variant}");
        }
    }

    #[test]
    fn newer_woods_keep_their_type() {
        let kind = |name| Some(EntityKind::named(name));
        assert_eq!(java("minecraft:boat", 8), kind("cherry_boat"));
        assert_eq!(java("minecraft:boat", 9), kind("pale_oak_boat"));
        assert_eq!(java("minecraft:chest_boat", 9), kind("pale_oak_chest_boat"));
        assert_eq!(java("minecraft:boat", 7), kind("bamboo_raft"));
        assert_eq!(java("minecraft:chest_boat", 7), kind("bamboo_chest_raft"));
        assert_eq!(java("minecraft:boat", 6), kind("mangrove_boat"));
    }

    #[test]
    fn unknown_variants_are_oak() {
        assert_eq!(java("minecraft:boat", 42), Some(EntityKind::named("oak_boat")));
        assert_eq!(java("minecraft:chest_boat", -1), Some(EntityKind::named("oak_chest_boat")));
    }
}

/// Identifiers that differ between the editions; the rest share their name.
const RENAMED: &[(&str, &str)] = &[
    ("breeze_wind_charge_projectile", "breeze_wind_charge"),
    ("ender_crystal", "end_crystal"),
    ("evocation_fang", "evoker_fangs"),
    ("evocation_illager", "evoker"),
    ("eye_of_ender_signal", "eye_of_ender"),
    ("fireworks_rocket", "firework_rocket"),
    ("fishing_hook", "fishing_bobber"),
    ("thrown_trident", "trident"),
    ("tropicalfish", "tropical_fish"),
    ("villager_v2", "villager"),
    ("wind_charge_projectile", "wind_charge"),
    ("wither_skull_dangerous", "wither_skull"),
    ("xp_bottle", "experience_bottle"),
    ("xp_orb", "experience_orb"),
    ("zombie_pigman", "zombified_piglin"),
    ("zombie_villager_v2", "zombie_villager"),
];
