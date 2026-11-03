//! Bedrock entity identifiers → Java entity types.

use std::str::FromStr;

use azalea_registry::builtin::EntityKind;

/// `None` for Bedrock-only entities (agent, NPC, camera) and anything this table doesn't know yet.
pub fn java(bedrock: &str) -> Option<EntityKind> {
    let name = bedrock.strip_prefix("minecraft:").unwrap_or(bedrock);
    let name = RENAMED.iter().find(|(b, _)| *b == name).map_or(name, |(_, j)| j);
    EntityKind::from_str(name).ok()
}

/// Identifiers that differ between the editions; the rest share their name.
const RENAMED: &[(&str, &str)] = &[
    ("boat", "oak_boat"),
    ("breeze_wind_charge_projectile", "breeze_wind_charge"),
    ("chest_boat", "oak_chest_boat"),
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
