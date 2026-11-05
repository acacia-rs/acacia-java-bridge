//! Respawn and dimension scenarios.

use super::{Script, Step};

/// Dies, then respawns: the bridge should answer with a Java respawn (undecodable #84 for azalea), a teleport
/// and the chunks again.
pub const DIE: Script = &[(4, Step::Command("kill")), (7, Step::Respawn)];

/// To the Nether and back: a Java respawn into the nether (type, short column), then the overworld again.
pub const DIM: Script = &[
    (4, Step::Command("execute in nether run tp @s 30 70 30")),
    (14, Step::Command("execute in overworld run tp @s 0 -60 0")),
];

/// Round trips to the Nether and the End, 12 s apart (a level takes about 5 s to load): the loading model must see
/// every level become ready. Needs 72 s.
pub const DIM_LOOP: Script = &[
    (4, Step::Command("execute in nether run tp @s 30 70 30")),
    (16, Step::Command("execute in overworld run tp @s 0 -60 0")),
    (28, Step::Command("execute in nether run tp @s 30 70 30")),
    (40, Step::Command("execute in overworld run tp @s 0 -60 0")),
    (52, Step::Command("execute in the_end run tp @s 100 50 0")),
    (64, Step::Command("execute in overworld run tp @s 0 -60 0")),
];

/// One Nether visit with chunk traffic reports, to see when its columns arrive.
pub const NETHER_SLOW: Script = &[
    (4, Step::Command("execute in nether run tp @s 30 70 30")),
    (8, Step::Report),
    (12, Step::Report),
    (16, Step::Report),
    (20, Step::Report),
    (30, Step::Report),
];

/// To the End and back. The overworld teleport follows the End exit's placeholder position (y 32767).
pub const END: Script = &[
    (4, Step::Command("execute in the_end run tp @s 100 50 0")),
    (14, Step::Command("execute in overworld run tp @s 0 -60 0")),
    (24, Step::Command("execute in the_end run tp @s 100 50 0")),
];

/// Falls through an end portal: the real End exit, which names y 32767 before the credits and the overworld spawn.
pub const END_EXIT: Script = &[
    (4, Step::Command("execute in the_end run tp @s 0 140 0")),
    (6, Step::Command("execute in the_end run fill -1 70 -1 1 70 1 end_portal")),
];
