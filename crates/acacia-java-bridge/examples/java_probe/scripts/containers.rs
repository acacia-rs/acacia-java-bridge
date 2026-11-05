//! Container and workstation scenarios.

use azalea_inventory::operations::ClickType;

use super::{Script, Step};

/// A damaged, enchanted sword in hotbar 0: the window dump shows Damage and Enchantments components.
pub const ITEMS: Script = &[
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 diamond_sword 1 120")),
    (4, Step::Command("enchant @s sharpness 3")),
    (5, Step::Command("enchant @s unbreaking 2")),
    (6, Step::Click(0, 36, ClickType::Pickup)),
    (7, Step::Click(0, 36, ClickType::Pickup)),
];

/// A damaged sword and two diamonds in an anvil two blocks south: repair (hotbar 1 and 2 are Java 31 and 32), then
/// rename and take the result.
pub const ANVIL: Script = &[
    (3, Step::Command("xp 30L @s")),
    (3, Step::Command("setblock 0 -60 2 anvil")),
    (3, Step::Command("give @s diamond_sword 1 900")),
    (3, Step::Command("give @s diamond 2")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 31)),
    (8, Step::Shift(1, 32)),
    (10, Step::Click(1, 2, ClickType::Pickup)),
    (11, Step::Click(1, 3, ClickType::Pickup)),
    (12, Step::Rename("Excalibur")),
];

/// A sword alone in an anvil (hotbar 1 is Java 31), renamed, the result taken with number key 3 (a Swap click is sent with button 2): its name should show in the result
/// slot and on the stack that lands in the inventory.
pub const RENAME: Script = &[
    (3, Step::Command("xp 30L @s")),
    (3, Step::Command("setblock 0 -60 2 anvil")),
    (3, Step::Command("give @s diamond_sword")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 31)),
    (8, Step::Rename("Excalibur")),
    (10, Step::Click(1, 2, ClickType::Swap)),
];

/// A sword and lapis in an enchanting table ringed by bookshelves (hotbar 1 and 2 are Java 30 and 31), option 0 clicked.
/// Shift-clicks: sword 30, lapis 31.
pub const ENCHANT: Script = &[
    (3, Step::Command("xp 30L @s")),
    (2, Step::Command("fill -2 -60 1 2 -59 3 bookshelf")),
    (2, Step::Command("fill -1 -60 4 1 -59 4 bookshelf")),
    (3, Step::Command("fill -1 -60 1 1 -59 3 air")),
    (3, Step::Command("setblock 0 -60 2 enchanting_table")),
    (3, Step::Command("give @s diamond_sword")),
    (3, Step::Command("give @s lapis_lazuli 3")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 30)),
    (8, Step::Shift(1, 31)),
    (10, Step::Button(1, 0)),
];

/// An enchanted sword in a grindstone (hotbar 0 is Java 30): disenchant, take.
pub const GRIND: Script = &[
    (3, Step::Command("setblock 0 -60 2 grindstone")),
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 diamond_sword 1 100")),
    (4, Step::Command("enchant @s sharpness 3")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 30)),
    (9, Step::Click(1, 2, ClickType::Pickup)),
];

/// A smithing table with a netherite upgrade (template, sword, ingot are hotbar 1-3, Java 32-34), result taken.
pub const SMITH: Script = &[
    (3, Step::Command("setblock 0 -60 2 smithing_table")),
    (3, Step::Command("give @s netherite_upgrade_smithing_template")),
    (3, Step::Command("give @s diamond_sword")),
    (3, Step::Command("give @s netherite_ingot")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 32)),
    (8, Step::Shift(1, 33)),
    (9, Step::Shift(1, 34)),
    (11, Step::Click(1, 3, ClickType::Pickup)),
];

/// Stone in a stonecutter (hotbar 1 is Java 30), the second recipe picked and taken.
pub const STONECUT: Script = &[
    (3, Step::Command("setblock 0 -60 2 stonecutter_block")),
    (3, Step::Command("give @s cobblestone 4")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 30)),
    (9, Step::Button(1, 1)),
    (11, Step::Click(1, 1, ClickType::Pickup)),
];

/// A white banner and a red dye in a loom (hotbar 1 and 2 are Java 32 and 33), a pattern picked and taken.
/// Shift-clicks: banner 32, dye 33.
pub const LOOM: Script = &[
    (3, Step::Command("setblock 0 -60 2 loom")),
    (3, Step::Command("give @s banner 1 15")),
    (3, Step::Command("give @s red_dye")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 32)),
    (8, Step::Shift(1, 33)),
    (10, Step::Button(1, 0)),
    (12, Step::Click(1, 3, ClickType::Pickup)),
];

/// A map in a cartography table (hotbar 1 and 2 are Java 31 and 32): the table's copy of it.
pub const CARTOGRAPHY: Script = &[
    (3, Step::Command("setblock 0 -60 2 cartography_table")),
    (3, Step::Command("give @s map")),
    (3, Step::Command("give @s paper")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 31)),
    (8, Step::Shift(1, 32)),
];
