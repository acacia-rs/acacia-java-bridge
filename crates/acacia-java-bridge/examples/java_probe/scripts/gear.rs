//! Book text, armor trims, tipped arrows, the trade result on the cursor and the beacon's active powers.

use azalea_inventory::operations::ClickType;

use super::{Script, Step};

/// A book and quill in the dirt's hotbar slot (Java 36, selected): two pages written, then signed.
pub const BOOK: Script = &[
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 writable_book")),
    (5, Step::EditBook(&["first page", "second"], None)),
    (7, Step::EditBook(&["first page", "second", "third"], None)),
    (9, Step::EditBook(&["first page", "second", "third"], Some("Saga"))),
    (11, Step::Click(0, 36, ClickType::Pickup)),
    (12, Step::Click(0, 36, ClickType::Pickup)),
];

/// A sentry trim with copper on an iron chestplate (hotbar 1-3, Java 32-34 at the smithing table), taken.
pub const TRIM: Script = &[
    (3, Step::Command("setblock 0 -60 2 smithing_table")),
    (3, Step::Command("give @s sentry_armor_trim_smithing_template")),
    (3, Step::Command("give @s iron_chestplate")),
    (3, Step::Command("give @s copper_ingot")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 32)),
    (8, Step::Shift(1, 33)),
    (9, Step::Shift(1, 34)),
    (11, Step::Click(1, 3, ClickType::Pickup)),
    (12, Step::Click(1, 30, ClickType::Pickup)),
];

/// Offhand use: a golden apple in the offhand (Java slot 45) is not eaten by `UseItem(OffHand)` (BDS uses only the held
/// slot, see DESIGN.md, Offhand use); the same apple in the selected hotbar slot (Java 36) is eaten by `UseItem(MainHand)`.
pub const OFFHAND: Script = &[
    (3, Step::Command("replaceitem entity @s slot.weapon.offhand 0 golden_apple 3")),
    (5, Step::UseItem(true)),
    (9, Step::Command("replaceitem entity @s slot.hotbar 0 golden_apple 3")),
    (11, Step::UseItem(false)),
];

/// Arrows with potion aux values: how the window shows them.
pub const ARROWS: Script = &[
    (3, Step::Command("give @s arrow 1 0")),
    (3, Step::Command("give @s arrow 1 6")),
    (3, Step::Command("give @s arrow 1 7")),
    (3, Step::Command("give @s arrow 1 15")),
    (3, Step::Command("give @s arrow 1 21")),
    (3, Step::Command("give @s arrow 1 44")),
    (3, Step::Command("give @s suspicious_stew 1 4")),
    (5, Step::Click(0, 36, ClickType::Pickup)),
];

/// A librarian: the second offer clicked and its result picked up onto the cursor, then put in the inventory.
pub const LIBRARIAN_CURSOR: Script = &[
    (3, Step::Command("give @s emerald 64")),
    (3, Step::Command("give @s book 8")),
    (3, Step::Command("summon villager ~ ~ ~2 0 0 minecraft:become_librarian")),
    (6, Step::Interact),
    (9, Step::Trade(1)),
    (11, Step::Click(1, 2, ClickType::Pickup)),
    (13, Step::Click(1, 30, ClickType::Pickup)),
    (15, Step::Close(1)),
];

/// The game mode changed mid-session: Java's game event with the new mode.
pub const GAMEMODE: Script = &[
    (4, Step::Command("gamemode creative")),
    (6, Step::Command("gamemode survival")),
    (8, Step::Command("gamemode adventure")),
];

/// A beacon set to speed, closed and opened again: the screen should show speed chosen.
pub const BEACON_AGAIN: Script = &[
    (3, Step::Command("fill -1 -61 1 1 -61 3 iron_block")),
    (3, Step::Command("setblock 0 -60 2 beacon")),
    (3, Step::Command("give @s iron_ingot 3")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 29)),
    (9, Step::Beacon(0, None)),
    (10, Step::Close(1)),
    (13, Step::Use([0, -60, 2])),
    (16, Step::Close(2)),
];
