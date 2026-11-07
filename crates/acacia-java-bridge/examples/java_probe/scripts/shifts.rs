//! Shift-clicks on a station's result slot (the bridge's `all`): what lands in the inventory and what the inputs
//! keep. A screen's hotbar slot n is its own slot count + 27 + n.

use azalea_inventory::operations::ClickType;

use super::{Script, Step};

/// The scenario for a `shift...` probe name.
pub fn named(name: &str) -> Script {
    match name {
        "shiftanvil" => ANVIL,
        "shiftrename" => ANVIL_RENAME,
        "shiftgrind" => GRIND,
        "shiftsmith" => SMITH,
        "shiftstonecut" => STONECUT,
        "shiftloom" => LOOM,
        "shiftcarto" => CARTOGRAPHY,
        "shiftcraft" => CRAFT,
        "shiftfurnace" => FURNACE,
        _ => &[],
    }
}

/// A damaged sword and two diamonds (Java 31, 32) repaired and shift-clicked out of the anvil.
pub const ANVIL: Script = &[
    (3, Step::Command("xp 30L @s")),
    (3, Step::Command("setblock 0 -60 2 anvil")),
    (3, Step::Command("give @s diamond_sword 1 900")),
    (3, Step::Command("give @s diamond 2")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 31)),
    (8, Step::Shift(1, 32)),
    (10, Step::Shift(1, 2)),
];

/// A stack of 5 sticks renamed: the whole stack is the result, shift-clicked into the inventory.
pub const ANVIL_RENAME: Script = &[
    (3, Step::Command("xp 30L @s")),
    (3, Step::Command("setblock 0 -60 2 anvil")),
    (3, Step::Command("give @s stick 5")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 31)),
    (8, Step::Rename("Staff")),
    (10, Step::Shift(1, 2)),
];

pub const GRIND: Script = &[
    (3, Step::Command("setblock 0 -60 2 grindstone")),
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 diamond_sword 1 100")),
    (4, Step::Command("enchant @s sharpness 3")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 30)),
    (9, Step::Shift(1, 2)),
];

pub const SMITH: Script = &[
    (3, Step::Command("setblock 0 -60 2 smithing_table")),
    (3, Step::Command("give @s netherite_upgrade_smithing_template")),
    (3, Step::Command("give @s diamond_sword")),
    (3, Step::Command("give @s netherite_ingot")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 32)),
    (8, Step::Shift(1, 33)),
    (9, Step::Shift(1, 34)),
    (11, Step::Shift(1, 3)),
];

/// 64 cobblestone and the second recipe: the most one inventory stack of results holds.
pub const STONECUT: Script = &[
    (3, Step::Command("setblock 0 -60 2 stonecutter_block")),
    (3, Step::Command("give @s cobblestone 64")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 30)),
    (9, Step::Button(1, 1)),
    (11, Step::Shift(1, 1)),
];

/// Two banners of one stack and dye: shift-click takes one craft.
pub const LOOM: Script = &[
    (3, Step::Command("setblock 0 -60 2 loom")),
    (3, Step::Command("give @s banner 4 15")),
    (3, Step::Command("give @s red_dye 4")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 32)),
    (8, Step::Shift(1, 33)),
    (10, Step::Button(1, 0)),
    (12, Step::Shift(1, 3)),
];

pub const CARTOGRAPHY: Script = &[
    (3, Step::Command("setblock 0 -60 2 cartography_table")),
    (3, Step::Command("give @s map")),
    (3, Step::Command("give @s paper")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 31)),
    (8, Step::Shift(1, 32)),
    (10, Step::Shift(1, 2)),
];

/// 16 planks, four into each of the grid's left cells: shift-clicking the result crafts all four times.
pub const CRAFT: Script = &[
    (3, Step::Command("give @s oak_planks 16")),
    (4, Step::Click(0, 37, ClickType::Pickup)),
    (5, Step::RightClick(0, 1)),
    (5, Step::RightClick(0, 1)),
    (5, Step::RightClick(0, 1)),
    (5, Step::RightClick(0, 1)),
    (5, Step::RightClick(0, 3)),
    (5, Step::RightClick(0, 3)),
    (5, Step::RightClick(0, 3)),
    (5, Step::RightClick(0, 3)),
    (7, Step::Shift(0, 0)),
];

/// A furnace holding a finished stack of iron ingots: shift-click takes the stack.
pub const FURNACE: Script = &[
    (3, Step::Command("setblock 0 -60 2 furnace")),
    (4, Step::Command("replaceitem block 0 -60 2 slot.container 2 iron_ingot 5")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 2)),
];
