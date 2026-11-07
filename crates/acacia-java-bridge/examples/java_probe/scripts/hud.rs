//! HUD scenarios: boss bar, scoreboard slots and titles across a dimension switch and a death, and title fade times.
//! The probe prints `boss`, `objective`, `score`, `display slot`, `title ...` and the `respawn:` line of each level.

use super::{Script, Step};

/// A wither's boss bar, a scoreboard in all three slots and a title, then the Nether (with a title sent in the same
/// tick as the switch: it must follow the Respawn), back, and a death. Nothing but the held title may be resent.
pub const HUD: Script = &[
    (3, Step::Command("difficulty easy")),
    (3, Step::Command("gamemode creative @s")),
    (3, Step::Command("scoreboard objectives add kills dummy Kills")),
    (3, Step::Command("scoreboard objectives setdisplay sidebar kills")),
    (3, Step::Command("scoreboard objectives setdisplay list kills")),
    (3, Step::Command("scoreboard objectives setdisplay belowname kills")),
    (3, Step::Command("scoreboard players set @s kills 7")),
    (4, Step::Command("summon wither 0 -55 14")),
    (5, Step::Command("title @s title Before")),
    (7, Step::Command("execute in nether run tp @s 30 70 30")),
    (7, Step::Command("title @s title DuringSwitch")),
    (17, Step::Command("execute in overworld run tp @s 0 -60 0")),
    (26, Step::Command("gamemode survival @s")),
    (27, Step::Command("kill")),
    (30, Step::Respawn),
    (36, Step::Command("kill @e[type=wither]")),
];

/// The below-name and tab list slots one at a time, each set after the scores: each must reach the client when set.
pub const SLOTS: Script = &[
    (3, Step::Command("scoreboard objectives add kills dummy Kills")),
    (3, Step::Command("scoreboard players set @s kills 5")),
    (5, Step::Command("scoreboard objectives setdisplay belowname kills")),
    (9, Step::Command("scoreboard objectives setdisplay list kills")),
    (13, Step::Command("scoreboard objectives setdisplay sidebar kills")),
];

/// An ascending sidebar (Bedrock's `ascending`), then descending again: the `score` lines show the scores sent (negated
/// while ascending, with a number format) and a resend when only the order changes.
pub const SORT: Script = &[
    (3, Step::Command("scoreboard objectives add ranks dummy Ranks")),
    (3, Step::Command("scoreboard players set Alice ranks 3")),
    (3, Step::Command("scoreboard players set Bob ranks 10")),
    (3, Step::Command("scoreboard players set Carol ranks 1")),
    (4, Step::Command("scoreboard objectives setdisplay sidebar ranks ascending")),
    (8, Step::Command("scoreboard objectives setdisplay sidebar ranks descending")),
];

/// Fade times: `times` first (SetDurations), then titles with the other times, and a reset.
pub const TITLE_TIMES: Script = &[
    (3, Step::Command("title @s times 5 400 20")),
    (4, Step::Command("title @s title One")),
    (5, Step::Command("title @s times 1 2 3")),
    (6, Step::Command("title @s subtitle Two")),
    (7, Step::Command("title @s actionbar Three")),
    (8, Step::Command("title @s reset")),
    (9, Step::Command("title @s title Four")),
];
