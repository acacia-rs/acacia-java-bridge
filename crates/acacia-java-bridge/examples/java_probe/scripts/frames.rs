//! Item frame scenarios. The probe prints `spawn <id> ItemFrame|GlowItemFrame` with the `entity data` (item, rotation)
//! and `map ...` lines for the maps the client is sent; `RUST_LOG=frames=debug` on the bridge prints Bedrock's block entity.

use super::{Script, Step};

/// A wall along z 8. Frames hang on its north face (z 7): one with a diamond turned twice, a glow frame with a sword, an
/// empty one; then a frame on the floor.
pub const FRAMES: Script = &[
    (2, Step::Command("fill 4 -60 8 16 -57 8 stone")),
    (2, Step::Command("tp @s 8 -60 5")),
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 frame 3")),
    (4, Step::UseNorth([6, -59, 8])),
    (5, Step::UseNorth([9, -59, 8])),
    (6, Step::Command("replaceitem entity @s slot.hotbar 0 glow_frame 1")),
    (7, Step::UseNorth([12, -59, 8])),
    (8, Step::Command("replaceitem entity @s slot.hotbar 0 diamond 1")),
    (9, Step::UseNorth([6, -59, 7])),
    (10, Step::UseNorth([6, -59, 7])),
    (11, Step::UseNorth([6, -59, 7])),
    (12, Step::Command("replaceitem entity @s slot.hotbar 0 diamond_sword 1")),
    (13, Step::UseNorth([12, -59, 7])),
    (14, Step::Command("replaceitem entity @s slot.hotbar 0 frame 1")),
    (15, Step::Use([8, -61, 3])),
    (17, Step::Command("kill @e[type=item]")),
];

/// The walker (`SCENE=1 WALKER_MAP=8,-59,7 WALKER_STAY=1`) fills a map and hangs it in a frame the probe's player placed:
/// the player never held the map, so the bridge has to ask for its picture (`maps=debug`: "asking for a map").
pub const MAP_OTHER: Script = &[
    (2, Step::Command("fill 4 -60 8 16 -57 8 stone")),
    (2, Step::Command("tp @s 8 -60 4")),
    (2, Step::Command("tp Walker 8 -60 5")),
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 frame 1")),
    (4, Step::UseNorth([8, -59, 8])),
    (6, Step::Command("replaceitem entity Walker slot.hotbar 0 map 1")),
];

/// As `MAP_OTHER`, 70 blocks away from the probe's player (`WALKER_MAP=70,-59,7`): does BDS still send the picture unasked?
pub const MAP_FAR: Script = &[
    (2, Step::Command("fill 66 -60 8 74 -57 8 stone")),
    (2, Step::Command(r#"setblock 70 -59 7 frame ["facing_direction"=2]"#)),
    (6, Step::Command("tp Walker 70 -60 5")),
    (8, Step::Command("replaceitem entity Walker slot.hotbar 0 map 1")),
];

/// The walker (`SCENE=1 WALKER_MAP=1 WALKER_STAY=1`) holds a filled map: the bridge sees it in the other player's hand.
pub const MAP_HELD: Script = &[
    (6, Step::Command("tp Walker 4 -60 4")),
    (7, Step::Command("replaceitem entity Walker slot.hotbar 0 map 1")),
];

/// A map in a frame, and a frame removed with its item: the client must get the map's picture without holding it.
pub const MAP: Script = &[
    (2, Step::Command("fill 4 -60 8 16 -57 8 stone")),
    (2, Step::Command("tp @s 8 -60 5")),
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 frame 1")),
    (4, Step::UseNorth([8, -59, 8])),
    (5, Step::Command("replaceitem entity @s slot.hotbar 0 map 1")),
    (6, Step::Use([0, -61, 2])),
    (9, Step::UseNorth([8, -59, 7])),
    (10, Step::Command("replaceitem entity @s slot.hotbar 0 air")),
    (14, Step::Command("setblock 8 -59 7 air destroy")),
];
