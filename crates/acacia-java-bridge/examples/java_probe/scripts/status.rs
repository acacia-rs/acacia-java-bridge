//! Status scenarios: what BDS sends for effects, attributes, the world spawn and pickups, and what the bridge makes of it.
//! The probe prints `effect +/-`, `attributes`, `spawn point`, `take item` and the player's `entity data` lines.

use super::{Script, Step};

/// Three effects (one ambient), absorption and health boost (max health), a changed world spawn, then removal.
pub const STATUS: Script = &[
    (3, Step::Command("effect @s speed 30 1 false")),
    (3, Step::Command("effect @s absorption 30 1 false")),
    (3, Step::Command("effect @s health_boost 30 2 true")),
    (3, Step::Command("effect @s night_vision 30 0 false")),
    (5, Step::Command("setworldspawn 10 -60 12")),
    (7, Step::Command("effect @s speed 5 3 false")),
    (9, Step::Command("effect @s clear")),
];

/// Effects of other entities, and a refresh of the player's own effect to identical values (a second `effect + Speed
/// on 1` is expected). The cow's speed, invisibility and jump boost arrive as `effect + ... on <cow>`.
pub const EFFECTS: Script = &[
    (3, Step::Command("summon cow ~ ~ ~3")),
    (4, Step::Command("effect @s speed 120 2 false")),
    (6, Step::Command("effect @s speed 120 2 false")),
    (8, Step::Command("effect @e[type=cow] speed 60 1 false")),
    (9, Step::Command("effect @e[type=cow] invisibility 60 0 false")),
    (10, Step::Command("effect @e[type=cow] jump_boost 60 1 false")),
    (12, Step::Command("effect @e[type=cow] clear")),
];

/// A map filled on the ground, then used on a banner: `map ... decorations` lines show what BDS added (type and name).
pub const MAP_BANNER: Script = &[
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 map 1")),
    (5, Step::Use([0, -61, 2])),
    (8, Step::Command("setblock 3 -60 3 standing_banner")),
    (9, Step::Command("tp @s 3 -60 1")),
    (11, Step::Use([3, -60, 3])),
    (14, Step::Use([3, -60, 3])),
];

/// A death: the next Login/Respawn names the death place (`last death` in the `respawn:` line), which the recovery
/// compass reads.
pub const DEATH_PLACE: Script = &[
    (3, Step::Command("tp @s 12 -60 9")),
    (5, Step::Command("kill")),
    (8, Step::Respawn),
];

/// A chicken killed beside the player: its feather drops and is picked up.
pub const PICKUP: Script = &[
    (3, Step::Command("summon chicken ~ ~ ~1")),
    (5, Step::Command("kill @e[type=chicken]")),
];
