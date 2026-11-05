//! Brewing stand, trading and beacon scenarios. Java window ids start at 1; a screen's inventory slots follow its
//! own (brewing 5, trade 3, beacon 1), main inventory first, so hotbar slot n is `own + 27 + n`.

use azalea_inventory::operations::ClickType;

use super::{Script, Step};

/// A stand two blocks south loaded by command (awkward and water potions, golden carrot, blaze powder): the brew
/// starts, so the screen's brew time and fuel properties count. Needs a 25 s probe.
pub const BREW: Script = &[
    (3, Step::Command("setblock 0 -60 2 brewing_stand")),
    (3, Step::Command("replaceitem block 0 -60 2 slot.container 1 potion 1 4")),
    (3, Step::Command("replaceitem block 0 -60 2 slot.container 2 potion 1 0")),
    (3, Step::Command("replaceitem block 0 -60 2 slot.container 3 potion 1 14")),
    (3, Step::Command("replaceitem block 0 -60 2 slot.container 0 golden_carrot 1")),
    (3, Step::Command("replaceitem block 0 -60 2 slot.container 4 blaze_powder 2")),
    (5, Step::UseStand([0, -60, 2])),
];

/// An empty stand filled by shift-clicks: awkward potion (hotbar 1, Java 33) to a bottle slot, blaze powder (34) to
/// the fuel slot, golden carrot (35) to the ingredient slot; the brew then runs. Needs a 25 s probe.
pub const BREWSHIFT: Script = &[
    (3, Step::Command("setblock 0 -60 2 brewing_stand")),
    (3, Step::Command("give @s potion 1 4")),
    (3, Step::Command("give @s blaze_powder 2")),
    (3, Step::Command("give @s golden_carrot 1")),
    (5, Step::UseStand([0, -60, 2])),
    (7, Step::Shift(1, 33)),
    (8, Step::Shift(1, 34)),
    (9, Step::Shift(1, 35)),
];

/// A wandering trader two blocks south: its offers arrive as MerchantOffers, the first offer is clicked (emeralds
/// are hotbar 1, Java 31) and its result taken.
pub const TRADE: Script = &[
    (3, Step::Command("give @s emerald 64")),
    (3, Step::Command("summon wandering_trader ~ ~ ~2")),
    (4, Step::Interact),
    (8, Step::Trade(0)),
    (10, Step::Click(1, 2, ClickType::Pickup)),
    (12, Step::Close(1)),
];

/// A librarian: enchanted-book offers carry their enchantments; level and experience come with the offers.
pub const LIBRARIAN: Script = &[
    (3, Step::Command("give @s emerald 64")),
    (3, Step::Command("give @s book 8")),
    (3, Step::Command("summon villager ~ ~ ~2 0 0 minecraft:become_librarian")),
    (6, Step::Interact),
    (9, Step::Trade(1)),
    (11, Step::Shift(1, 2)),
    (13, Step::Close(1)),
];

/// A beacon on an iron pyramid of one layer: an iron ingot (hotbar 1, Java 29) into the payment slot, then speed
/// confirmed (Java effect id 0).
pub const BEACON: Script = &[
    (3, Step::Command("fill -1 -61 1 1 -61 3 iron_block")),
    (3, Step::Command("setblock 0 -60 2 beacon")),
    (3, Step::Command("give @s iron_ingot 3")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 29)),
    (9, Step::Beacon(0, None)),
    (10, Step::Close(1)),
];
