//! Entity and block-entity scenarios: boats by wood, armor stand poses, paintings, skulls and hanging signs.

use super::{Script, Step};

/// Dispensers put boats on a strip of water, one every two seconds. The probe prints `spawn <id> <java type>` for
/// each, in dispense order: cherry, pale oak, bamboo raft, mangrove, bamboo chest raft, cherry chest, pale oak chest, birch.
pub const BOATS: Script = &[
    (2, Step::Command("fill 1 -61 6 17 -61 6 water")),
    (2, Step::Command("fill 1 -60 5 17 -60 5 air")),
    (2, Step::Command("setblock 2 -60 5 dispenser [\"facing_direction\"=3]")),
    (2, Step::Command("setblock 4 -60 5 dispenser [\"facing_direction\"=3]")),
    (2, Step::Command("setblock 6 -60 5 dispenser [\"facing_direction\"=3]")),
    (2, Step::Command("setblock 8 -60 5 dispenser [\"facing_direction\"=3]")),
    (3, Step::Command("setblock 10 -60 5 dispenser [\"facing_direction\"=3]")),
    (3, Step::Command("setblock 12 -60 5 dispenser [\"facing_direction\"=3]")),
    (3, Step::Command("setblock 14 -60 5 dispenser [\"facing_direction\"=3]")),
    (3, Step::Command("setblock 16 -60 5 dispenser [\"facing_direction\"=3]")),
    (4, Step::Command("replaceitem block 2 -60 5 slot.container 0 cherry_boat")),
    (4, Step::Command("replaceitem block 4 -60 5 slot.container 0 pale_oak_boat")),
    (4, Step::Command("replaceitem block 6 -60 5 slot.container 0 bamboo_raft")),
    (4, Step::Command("replaceitem block 8 -60 5 slot.container 0 mangrove_boat")),
    (5, Step::Command("replaceitem block 10 -60 5 slot.container 0 bamboo_chest_raft")),
    (5, Step::Command("replaceitem block 12 -60 5 slot.container 0 cherry_chest_boat")),
    (5, Step::Command("replaceitem block 14 -60 5 slot.container 0 pale_oak_chest_boat")),
    (5, Step::Command("replaceitem block 16 -60 5 slot.container 0 birch_boat")),
    (7, Step::Command("setblock 2 -60 4 redstone_block")),
    (9, Step::Command("setblock 4 -60 4 redstone_block")),
    (11, Step::Command("setblock 6 -60 4 redstone_block")),
    (13, Step::Command("setblock 8 -60 4 redstone_block")),
    (15, Step::Command("setblock 10 -60 4 redstone_block")),
    (17, Step::Command("setblock 12 -60 4 redstone_block")),
    (19, Step::Command("setblock 14 -60 4 redstone_block")),
    (21, Step::Command("setblock 16 -60 4 redstone_block")),
];

/// An armor stand two blocks south, right-clicked to cycle its pose: the probe prints the `entity data` for each
/// (flags 15, poses 16-21) and the stand's equipment.
pub const STAND: Script = &[
    (2, Step::Command("replaceitem entity @s slot.hotbar 0 air")),
    (3, Step::Command("summon armor_stand ~ ~ ~3")),
    (5, Step::Interact),
    (6, Step::Interact),
    (7, Step::Interact),
    (8, Step::Interact),
];

/// The same stand right-clicked sneaking, empty-handed: Bedrock cycles the pose on a sneaking interact.
pub const STAND_SNEAK: Script = &[
    (2, Step::Command("replaceitem entity @s slot.hotbar 0 air")),
    (3, Step::Command("summon armor_stand ~ ~ ~3")),
    (5, Step::Sneak(true)),
    (6, Step::Interact),
    (7, Step::Interact),
    (8, Step::Interact),
    (9, Step::Interact),
    (10, Step::Sneak(false)),
];

/// A stone wall with a painting on its north face (the painting's block is the one in front of the wall).
pub const PAINTING: Script = &[
    (3, Step::Command("fill 6 -60 8 10 -57 8 stone")),
    (3, Step::Command("tp @s 8 -60 5")),
    (4, Step::Command("replaceitem entity @s slot.hotbar 0 painting 2")),
    (5, Step::UseNorth([8, -59, 8])),
    (7, Step::UseNorth([6, -58, 8])),
];

/// Sand and gravel in mid-air: each lands as a falling block, spawned with its Java state as data.
pub const FALL: Script = &[
    (3, Step::Command("setblock 3 -52 8 sand")),
    (3, Step::Command("setblock 5 -52 8 gravel")),
    (3, Step::Command("setblock 7 -52 8 red_sand")),
];

/// Skulls placed from items: floor and wall, one of each kind. Hotbar 0 is the held slot.
pub const SKULLS: Script = &[
    (2, Step::Command("tp @s 7 -60 5")),
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 skull 1 0")),
    (4, Step::Use([4, -61, 3])),
    (5, Step::Command("replaceitem entity @s slot.hotbar 0 skull 1 1")),
    (6, Step::Use([5, -61, 3])),
    (7, Step::Command("replaceitem entity @s slot.hotbar 0 skull 1 2")),
    (8, Step::Use([6, -61, 3])),
    (9, Step::Command("replaceitem entity @s slot.hotbar 0 skull 1 3")),
    (10, Step::Use([7, -61, 3])),
    (11, Step::Command("replaceitem entity @s slot.hotbar 0 skull 1 4")),
    (12, Step::Use([8, -61, 3])),
    (13, Step::Command("replaceitem entity @s slot.hotbar 0 skull 1 5")),
    (14, Step::Use([9, -61, 3])),
    (15, Step::Command("replaceitem entity @s slot.hotbar 0 skull 1 6")),
    (16, Step::Use([10, -61, 3])),
];

/// Hanging signs by command: the chunk update should carry `HangingSign` block entities (a plain sign for contrast).
pub const HANGING: Script = &[
    (4, Step::Command("setblock 3 -58 3 oak_hanging_sign")),
    (4, Step::Command("setblock 5 -58 3 cherry_hanging_sign")),
    (4, Step::Command("setblock 7 -60 3 standing_sign")),
    (7, Step::Report),
];

/// A second player (`SCENE=1 WALKER_DIG=1,-61,0`) breaks a block: the dig particles and the break event come back.
pub const CHIPS: Script = &[(12, Step::Report), (25, Step::Report)];
