//! Sound and particle scenarios; the bridge prints what it sends (`RUST_LOG=effects=trace` shows what BDS sent).

use super::{Script, Step};

/// A block broken by command, a hurt cow, a named sound, two particles and a TNT blast.
pub const FX: Script = &[
    (4, Step::Command("setblock 0 -61 2 air destroy")),
    (5, Step::Command("summon cow ~ ~ ~4")),
    (6, Step::Command("damage @e[type=cow,c=1] 1")),
    (6, Step::Command("kill @e[type=cow,c=1]")),
    (6, Step::Command("setblock 1 -61 2 stone")),
    (7, Step::Command("setblock 1 -61 2 air destroy")),
    (7, Step::Command("playsound mob.pig.say @a")),
    (8, Step::Command("particle minecraft:heart_particle ~ ~2 ~")),
    (8, Step::Command("particle minecraft:villager_happy ~ ~2 ~")),
    (9, Step::Command("summon tnt ~ ~ ~6")),
];

/// Mobs hurting and dying, a real attack, fall damage, fire, lightning and fireworks: what BDS sends beyond FX.
pub const FX_MORE: Script = &[
    (3, Step::Command("difficulty easy")),
    (3, Step::Command("summon pig ~2 ~ ~3")),
    (3, Step::Command("summon zombie ~-2 ~ ~3")),
    (4, Step::Command("damage @e[type=pig] 1 entity_attack")),
    (5, Step::Command("damage @e[type=pig] 100")),
    (7, Step::Command("effect @s strength 60 5 true")),
    (7, Step::Attack),
    (8, Step::Attack),
    (9, Step::Attack),
    (10, Step::Command("tp @s ~ ~12 ~")),
    (14, Step::Command("setblock ~ -60 ~5 fire")),
    (14, Step::Command("setblock ~ -60 ~6 lava")),
    (15, Step::Command("setblock ~ -60 ~6 water")),
    (15, Step::Command("summon lightning_bolt ~ ~ ~9")),
    (16, Step::Command("summon fireworks_rocket ~ ~ ~4")),
    (17, Step::Command("summon villager ~3 ~ ~3")),
    (18, Step::Command("damage @e[type=villager] 100")),
    (19, Step::Command("setblock ~ -60 ~7 chest")),
    (19, Step::Command("setblock ~1 -60 ~7 noteblock")),
    (20, Step::Command("summon xp_orb ~ ~ ~2")),
    (21, Step::Command("summon splash_potion ~ ~3 ~4")),
    (22, Step::Command("fill ~ -59 ~10 ~2 -59 ~12 glass")),
    (23, Step::Command("fill ~ -59 ~10 ~2 -59 ~12 air destroy")),
];

/// Note blocks over two floors, a falling block, a mob hit by the player and the player hurt: pitch, block chips, hurt sounds.
pub const FX_BLOCKS: Script = &[
    (3, Step::Command("setblock 0 -60 2 noteblock")),
    (3, Step::Command("setblock 3 -61 2 planks")),
    (3, Step::Command("setblock 3 -60 2 noteblock")),
    (3, Step::Command("effect @s strength 60 5 true")),
    (3, Step::Command("summon cow ~ ~ ~-3")),
    (4, Step::Use([0, -60, 2])),
    (5, Step::Use([0, -60, 2])),
    (6, Step::Use([3, -60, 2])),
    (7, Step::Command("setblock 0 -50 4 sand")),
    (8, Step::Command("summon chicken ~ ~ ~2")),
    (9, Step::Attack),
    (10, Step::Attack),
    (11, Step::Command("damage @e[type=pig,c=1] 1")),
    (11, Step::Command("damage @s 2")),
    (12, Step::Command("summon tnt ~ ~ ~5")),
    (14, Step::Command("tp @s ~ ~20 ~")),
];
