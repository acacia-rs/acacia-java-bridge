//! Bedrock entity identifiers → Java entity types.

use std::str::FromStr;

use azalea_registry::builtin::EntityKind;

/// `None` for Bedrock-only entities (agent, NPC, camera) and anything this table doesn't know yet. `variant` is
/// Bedrock's `Variant` metadata, which picks the boat's wood.
pub fn java(bedrock: &str, variant: i32) -> Option<EntityKind> {
    let name = bedrock.strip_prefix("minecraft:").unwrap_or(bedrock);
    if let Some(boat) = boat(name, variant) {
        return EntityKind::from_str(&boat).ok();
    }
    let name = RENAMED.iter().find(|(b, _)| *b == name).map_or(name, |(_, j)| j);
    EntityKind::from_str(name).ok()
}

/// Bedrock boat variants 0-6 are the woods in this order and 7 is the bamboo raft (the pack's `is_variant 7`
/// rule); newer woods are unverified and draw as oak.
const WOODS: [&str; 7] = ["oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove"];

fn boat(name: &str, variant: i32) -> Option<String> {
    let chest = match name {
        "boat" => "",
        "chest_boat" => "chest_",
        _ => return None,
    };
    Some(match usize::try_from(variant).ok().and_then(|v| WOODS.get(v)) {
        _ if variant == 7 && chest.is_empty() => "bamboo_raft".to_owned(),
        _ if variant == 7 => "bamboo_chest_raft".to_owned(),
        Some(wood) => format!("{wood}_{chest}boat"),
        None => format!("oak_{chest}boat"),
    })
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
    ("villager_v2", "villager"),
    ("wind_charge_projectile", "wind_charge"),
    ("wither_skull_dangerous", "wither_skull"),
    ("xp_bottle", "experience_bottle"),
    ("xp_orb", "experience_orb"),
    ("zombie_pigman", "zombified_piglin"),
    ("zombie_villager_v2", "zombie_villager"),
];
