//! Riding scenarios (`PROBE_ARGS=rideboat|ridecart|ridehorse|ridepig`, 20 s): mount by right-click, push the
//! forward key, report the vehicle's position, dismount with shift. The probe drives boats and horses
//! (answers `MoveVehicle`) and only follows the others, as the real client does.

use super::{Script, Step};

/// A boat on a small pool two blocks south.
pub const BOAT: Script = &[
    (2, Step::Command("fill 0 -61 2 6 -61 8 water")),
    (3, Step::Command("summon boat 0.5 -60 2.8")),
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

/// A minecart on an unpowered rail with a stone stop behind it; mounted, then a redstone block powers the rail.
pub const CART: Script = &[
    (2, Step::Command("fill 1 -60 1 14 -60 1 golden_rail [\"rail_direction\"=1]")),
    (2, Step::Command("setblock 0 -60 1 stone")),
    (3, Step::Command("summon minecart 1.5 -60 1.8")),
    (5, Step::Interact),
    (6, Step::Report),
    (7, Step::Command("setblock 1 -61 1 redstone_block")),
    (9, Step::Report),
    (11, Step::Report),
    (13, Step::Sneak(true)),
    (14, Step::Report),
    (15, Step::Sneak(false)),
];

/// A horse tamed by event, saddled by a right-click with a saddle held, then ridden and steered forward.
pub const HORSE: Script = &[
    (3, Step::Command("summon horse 0.5 -60 2.2")),
    (3, Step::Command("event entity @e[type=horse] minecraft:on_tame")),
    (4, Step::Command("replaceitem entity @s slot.hotbar 0 saddle")),
    (6, Step::Interact),
    (7, Step::Command("replaceitem entity @s slot.hotbar 0 air")),
    (8, Step::Interact),
    (9, Step::Report),
    (10, Step::Keys(true)),
    (11, Step::Report),
    (12, Step::Keys(false)),
    (13, Step::Sneak(true)),
    (14, Step::Report),
    (15, Step::Sneak(false)),
];

/// A pig saddled the same way: a seat, but nothing to steer it with.
pub const PIG: Script = &[
    (3, Step::Command("summon pig 0.5 -60 2.0")),
    (4, Step::Command("replaceitem entity @s slot.hotbar 0 saddle")),
    (4, Step::Command("effect @e[type=pig] slowness 60 255 true")),
    (6, Step::Interact),
    (7, Step::Command("replaceitem entity @s slot.hotbar 0 air")),
    (8, Step::Interact),
    (9, Step::Report),
    (10, Step::Report),
    (11, Step::Sneak(true)),
    (12, Step::Report),
    (13, Step::Sneak(false)),
];
