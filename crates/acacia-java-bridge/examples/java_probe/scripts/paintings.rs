//! Painting scenarios. The probe prints `spawn <id> Painting` and the `entity data` (direction, variant) for each;
//! `RUST_LOG=entities=debug` on the bridge prints Bedrock's `AddPainting` (title, centre, direction).

use super::{Script, Step};

/// Sixteen 4x4 patches of wall along z 8, 6 blocks apart, each clicked on its lower-left block. Bedrock picks any
/// variant that fits (not the largest), so the sizes come out mixed.
pub const SIZES: Script = &[
    (2, Step::Command("fill 0 -59 8 99 -56 8 air")),
    (2, Step::Command("fill 0 -59 8 3 -56 8 stone")),
    (2, Step::Command("fill 6 -59 8 9 -56 8 stone")),
    (2, Step::Command("fill 12 -59 8 15 -56 8 stone")),
    (2, Step::Command("fill 18 -59 8 21 -56 8 stone")),
    (2, Step::Command("fill 24 -59 8 27 -56 8 stone")),
    (2, Step::Command("fill 30 -59 8 33 -56 8 stone")),
    (2, Step::Command("fill 36 -59 8 39 -56 8 stone")),
    (2, Step::Command("fill 42 -59 8 45 -56 8 stone")),
    (2, Step::Command("fill 48 -59 8 51 -56 8 stone")),
    (2, Step::Command("fill 54 -59 8 57 -56 8 stone")),
    (2, Step::Command("fill 60 -59 8 63 -56 8 stone")),
    (2, Step::Command("fill 66 -59 8 69 -56 8 stone")),
    (2, Step::Command("fill 72 -59 8 75 -56 8 stone")),
    (2, Step::Command("fill 78 -59 8 81 -56 8 stone")),
    (2, Step::Command("fill 84 -59 8 87 -56 8 stone")),
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 painting 64")),
    (4, Step::Command("tp @s 2 -60 5")),
    (5, Step::UseNorth([0, -59, 8])),
    (6, Step::Command("tp @s 8 -60 5")),
    (7, Step::UseNorth([6, -59, 8])),
    (8, Step::Command("tp @s 14 -60 5")),
    (9, Step::UseNorth([12, -59, 8])),
    (10, Step::Command("tp @s 20 -60 5")),
    (11, Step::UseNorth([18, -59, 8])),
    (12, Step::Command("tp @s 26 -60 5")),
    (13, Step::UseNorth([24, -59, 8])),
    (14, Step::Command("tp @s 32 -60 5")),
    (15, Step::UseNorth([30, -59, 8])),
    (16, Step::Command("tp @s 38 -60 5")),
    (17, Step::UseNorth([36, -59, 8])),
    (18, Step::Command("tp @s 44 -60 5")),
    (19, Step::UseNorth([42, -59, 8])),
    (20, Step::Command("tp @s 50 -60 5")),
    (21, Step::UseNorth([48, -59, 8])),
    (22, Step::Command("tp @s 56 -60 5")),
    (23, Step::UseNorth([54, -59, 8])),
    (24, Step::Command("tp @s 62 -60 5")),
    (25, Step::UseNorth([60, -59, 8])),
    (26, Step::Command("tp @s 68 -60 5")),
    (27, Step::UseNorth([66, -59, 8])),
    (28, Step::Command("tp @s 74 -60 5")),
    (29, Step::UseNorth([72, -59, 8])),
    (30, Step::Command("tp @s 80 -60 5")),
    (31, Step::UseNorth([78, -59, 8])),
    (32, Step::Command("tp @s 86 -60 5")),
    (33, Step::UseNorth([84, -59, 8])),
];

/// A painting, then the Nether and back: Bedrock announces the painting again on return, in the window before the
/// client's level is switched back (it must still be spawned: two `spawn` lines), and a death keeps it too (a third).
pub const DIM: Script = &[
    (3, Step::Command("fill 6 -60 8 10 -57 8 stone")),
    (3, Step::Command("tp @s 8 -60 5")),
    (4, Step::Command("replaceitem entity @s slot.hotbar 0 painting 1")),
    (5, Step::UseNorth([8, -59, 8])),
    (8, Step::Command("execute in nether run tp @s 30 70 30")),
    (16, Step::Command("execute in overworld run tp @s 8 -60 5")),
    (28, Step::Command("kill @s")),
    (31, Step::Respawn),
];
