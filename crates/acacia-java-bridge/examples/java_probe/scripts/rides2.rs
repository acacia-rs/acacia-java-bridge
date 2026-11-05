//! More riding scenarios (see `rides.rs`): steered pigs and striders, camel, donkey, mule, llama, two riders, a
//! chest boat, minecart slopes and curves, and a dimension change while seated. `PROBE_ARGS` names are in `scripts.rs`.

use super::{Script, Step};

/// A pig saddled by hand, then ridden holding a carrot on a stick: the Java client steers it and sends `MoveVehicle`.
pub const PIG_CARROT: Script = &[
    (3, Step::Command("summon pig 0.5 -60 2.0")),
    (4, Step::Command("replaceitem entity @s slot.hotbar 0 saddle")),
    (6, Step::Interact),
    (7, Step::Command("replaceitem entity @s slot.hotbar 0 carrot_on_a_stick")),
    (8, Step::Interact),
    (9, Step::Report),
    (10, Step::Keys(true)),
    (12, Step::Report),
    (14, Step::Report),
    (15, Step::Keys(false)),
    (16, Step::Sneak(true)),
    (17, Step::Report),
    (18, Step::Sneak(false)),
];

/// A strider in the overworld, saddled and steered with a warped fungus on a stick.
pub const STRIDER: Script = &[
    (3, Step::Command("summon strider 0.5 -60 2.0")),
    (4, Step::Command("event entity @e[type=strider] minecraft:on_saddled")),
    (7, Step::Command("replaceitem entity @s slot.hotbar 0 warped_fungus_on_a_stick")),
    (8, Step::Interact),
    (9, Step::Report),
    (10, Step::Keys(true)),
    (12, Step::Report),
    (14, Step::Report),
    (15, Step::Keys(false)),
    (16, Step::Sneak(true)),
    (17, Step::Report),
    (18, Step::Sneak(false)),
];

/// A camel: saddled, mounted, walked, then a dash (sprint plus jump held, released).
pub const CAMEL: Script = &[
    (3, Step::Command("summon camel 0.5 -60 2.5")),
    (4, Step::Command("replaceitem entity @s slot.hotbar 0 saddle")),
    (6, Step::Interact),
    (7, Step::Command("replaceitem entity @s slot.hotbar 0 air")),
    (8, Step::Interact),
    (9, Step::Report),
    (10, Step::Keys(true)),
    (12, Step::Report),
    (13, Step::Dash(true)),
    (15, Step::Dash(false)),
    (16, Step::Report),
    (18, Step::Report),
    (19, Step::Keys(false)),
    (20, Step::Sneak(true)),
    (21, Step::Report),
    (22, Step::Sneak(false)),
];

/// A tamed donkey (or mule or llama, see the `Command`s' type), saddled by right-click, ridden forward.
macro_rules! tamed {
    ($summon:literal, $tame:literal) => {
        &[
            (3, Step::Command($summon)),
            (3, Step::Command($tame)),
            (4, Step::Command("replaceitem entity @s slot.hotbar 0 saddle")),
            (6, Step::Interact),
            (7, Step::Command("replaceitem entity @s slot.hotbar 0 air")),
            (8, Step::Interact),
            (9, Step::Report),
            (10, Step::Keys(true)),
            (12, Step::Report),
            (13, Step::Keys(false)),
            (14, Step::Sneak(true)),
            (15, Step::Report),
            (16, Step::Sneak(false)),
        ]
    };
}
pub const DONKEY: Script = tamed!("summon donkey 0.5 -60 2.2", "event entity @e[type=donkey] minecraft:on_tame");
pub const MULE: Script = tamed!("summon mule 0.5 -60 2.2", "event entity @e[type=mule] minecraft:on_tame");
pub const LLAMA: Script = tamed!("summon llama 0.5 -60 2.2", "event entity @e[type=llama] minecraft:on_tame");

/// Two seats: a villager is put on the boat first, then the player boards (second seat); the player drives
/// only when the villager leaves. Seat order is the order of the `SetPassengers` list.
pub const BOAT_TWO: Script = &[
    (2, Step::Command("fill 0 -61 2 6 -61 8 water")),
    (3, Step::Command("summon boat 0.5 -60 2.8")),
    (3, Step::Command("summon villager 10 -60 10")),
    (4, Step::Command("ride @e[type=villager] start_riding @e[type=boat] teleport_rider")),
    (6, Step::Interact),
    (7, Step::Report),
    (8, Step::Keys(true)),
    (10, Step::Report),
    (11, Step::Keys(false)),
    (12, Step::Sneak(true)),
    (13, Step::Report),
    (14, Step::Sneak(false)),
];

/// The player first (driver), the villager boards after.
pub const BOAT_TWO_LATE: Script = &[
    (2, Step::Command("fill 0 -61 2 6 -61 8 water")),
    (3, Step::Command("summon boat 0.5 -60 2.8")),
    (3, Step::Command("summon villager 10 -60 10")),
    (5, Step::Interact),
    (6, Step::Command("ride @e[type=villager] start_riding @e[type=boat] teleport_rider")),
    (7, Step::Report),
    (8, Step::Keys(true)),
    (10, Step::Report),
    (11, Step::Keys(false)),
    (12, Step::Sneak(true)),
    (13, Step::Report),
    (14, Step::Sneak(false)),
];

/// A chest boat: one rider and a chest in the second seat's place.
pub const CHEST_BOAT: Script = &[
    (2, Step::Command("fill 0 -61 2 6 -61 8 water")),
    (3, Step::Command("summon chest_boat 0.5 -60 2.8")),
    (5, Step::Interact),
    (6, Step::Report),
    (7, Step::Keys(true)),
    (9, Step::Report),
    (11, Step::Report),
    (12, Step::Keys(false)),
    (13, Step::Sneak(true)),
    (14, Step::Report),
    (15, Step::Sneak(false)),
];

/// A powered rail run that climbs a slope, then bends: east along z 1, up at x 7, a curve at x 10 and south.
pub const CART_SLOPE: Script = &[
    (2, Step::Command("fill 8 -60 1 10 -60 6 stone")),
    (2, Step::Command("fill 1 -60 1 6 -60 1 golden_rail [\"rail_direction\"=1]")),
    (2, Step::Command("setblock 7 -60 1 golden_rail [\"rail_direction\"=2]")),
    (2, Step::Command("fill 8 -59 1 9 -59 1 golden_rail [\"rail_direction\"=1]")),
    (2, Step::Command("setblock 10 -59 1 rail [\"rail_direction\"=7]")),
    (2, Step::Command("fill 10 -59 2 10 -59 6 rail [\"rail_direction\"=0]")),
    (2, Step::Command("setblock 0 -60 1 stone")),
    (3, Step::Command("summon minecart 1.5 -60 1.8")),
    (5, Step::Interact),
    (6, Step::Report),
    (7, Step::Command("setblock 2 -61 1 redstone_block")),
    (8, Step::Command("setblock 8 -60 0 redstone_block")),
    (9, Step::Report),
    (10, Step::Report),
    (11, Step::Report),
    (12, Step::Report),
    (13, Step::Report),
    (15, Step::Report),
    (16, Step::Sneak(true)),
    (17, Step::Report),
    (18, Step::Sneak(false)),
];

/// A boat ridden into the Nether by teleport: the new level must come up without the old seat.
pub const BOAT_DIM: Script = &[
    (2, Step::Command("fill 0 -61 2 6 -61 8 water")),
    (3, Step::Command("summon boat 0.5 -60 2.8")),
    (5, Step::Interact),
    (6, Step::Report),
    (8, Step::Command("execute in nether run tp @s 30 70 30")),
    (16, Step::Report),
    (17, Step::Keys(true)),
    (19, Step::Report),
    (20, Step::Keys(false)),
    (21, Step::Command("execute in overworld run tp @s 0 -60 0")),
    (30, Step::Report),
];

/// A saddled horse; teleport to the Nether and back while seated.
pub const HORSE_DIM: Script = &[
    (3, Step::Command("summon horse 0.5 -60 2.2")),
    (3, Step::Command("event entity @e[type=horse] minecraft:on_tame")),
    (4, Step::Command("replaceitem entity @s slot.hotbar 0 saddle")),
    (6, Step::Interact),
    (7, Step::Command("replaceitem entity @s slot.hotbar 0 air")),
    (8, Step::Interact),
    (9, Step::Report),
    (10, Step::Command("execute in nether run tp @s 30 70 30")),
    (18, Step::Report),
    (19, Step::Command("execute in overworld run tp @s 0 -60 0")),
    (28, Step::Report),
];

/// Dies while seated: the respawn is a new level in the same dimension, and the seat must not come back.
pub const BOAT_DEATH: Script = &[
    (2, Step::Command("fill 0 -61 2 6 -61 8 water")),
    (3, Step::Command("summon boat 0.5 -60 2.8")),
    (5, Step::Interact),
    (6, Step::Report),
    (7, Step::Command("kill @s")),
    (10, Step::Respawn),
    (13, Step::Keys(true)),
    (15, Step::Report),
    (16, Step::Keys(false)),
];
