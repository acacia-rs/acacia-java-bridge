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

/// A chicken killed beside the player: its feather drops and is picked up.
pub const PICKUP: Script = &[
    (3, Step::Command("summon chicken ~ ~ ~1")),
    (5, Step::Command("kill @e[type=chicken]")),
];
