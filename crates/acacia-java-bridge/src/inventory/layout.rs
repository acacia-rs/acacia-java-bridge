//! Java window slot numbers ↔ acacia slots, and which Bedrock windows Java can show.

use std::collections::HashMap;

use acacia_bot::{
    items::{SlotRef, ui},
    proto::types::WindowType,
    state::Container,
};
use azalea_registry::builtin::MenuKind;

use super::station::Station;

/// The craft result's slot in both crafting layouts.
pub const RESULT: i16 = 0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    /// Java's player container: crafting result and 2x2 grid, armor, main, hotbar, offhand.
    Player,
    /// The crafting table: result, 3x3 grid, main, hotbar.
    Table,
    /// A container's own slots, then the player's main inventory and hotbar.
    Container { size: u8 },
    /// An anvil, enchanting table or other workstation: inputs, result, then the player's inventory.
    Station(Station),
}

impl Layout {
    pub fn len(self) -> i16 {
        match self {
            Layout::Player | Layout::Table => 46,
            Layout::Container { size } => i16::from(size) + 36,
            Layout::Station(station) => station.len(),
        }
    }

    /// The Java slot of the result, which acacia has no slot for.
    pub fn result(self) -> Option<i16> {
        match self {
            Layout::Player | Layout::Table => Some(RESULT),
            Layout::Container { .. } => None,
            Layout::Station(station) => station.result(),
        }
    }

    /// `None` for slots acacia has no counterpart for: the result (see `result`).
    pub fn slot(self, java: i16) -> Option<SlotRef> {
        if let Layout::Station(station) = self {
            return station.slot(java);
        }
        let i = u8::try_from(java).ok()?;
        Some(match self {
            Layout::Station(_) => return None,
            Layout::Player => match i {
                1..=4 => SlotRef::Ui(ui::CRAFTING_2X2 + i - 1),
                5..=8 => SlotRef::Armor(i - 5),
                9..=35 => SlotRef::Main(i),
                36..=44 => SlotRef::Main(i - 36),
                45 => SlotRef::Offhand,
                _ => return None,
            },
            Layout::Table => match i {
                1..=9 => SlotRef::Ui(ui::CRAFTING_3X3 + i - 1),
                10..=36 => SlotRef::Main(i - 1),
                37..=45 => SlotRef::Main(i - 37),
                _ => return None,
            },
            Layout::Container { size } => match i.checked_sub(size) {
                None => SlotRef::Container(i),
                Some(p @ 0..=26) => SlotRef::Main(9 + p),
                Some(p @ 27..=35) => SlotRef::Main(p - 27),
                Some(_) => return None,
            },
        })
    }
}

/// The Java menu showing a Bedrock window, its layout and default title; `None` for windows not shown (yet: a
/// chest's slot count is only known once its contents arrived).
pub fn menu(container: &Container) -> Option<(MenuKind, Layout, &'static str)> {
    if let Some(station) = Station::of(container.window_type) {
        let (kind, title) = station.menu();
        return Some((kind, Layout::Station(station), title));
    }
    let container_of = |size| Layout::Container { size };
    Some(match container.window_type {
        WindowType::Container | WindowType::MinecartChest | WindowType::ChestBoat => match container.slots.len() {
            54 => (MenuKind::Generic9x6, container_of(54), "container.chestDouble"),
            27 => (MenuKind::Generic9x3, container_of(27), "container.chest"),
            _ => return None,
        },
        WindowType::Workbench => (MenuKind::Crafting, Layout::Table, "container.crafting"),
        WindowType::Hopper | WindowType::MinecartHopper => (MenuKind::Hopper, container_of(5), "container.hopper"),
        WindowType::Dispenser => (MenuKind::Generic3x3, container_of(9), "container.dispenser"),
        WindowType::Dropper => (MenuKind::Generic3x3, container_of(9), "container.dropper"),
        WindowType::Furnace => (MenuKind::Furnace, container_of(3), "container.furnace"),
        WindowType::BlastFurnace => (MenuKind::BlastFurnace, container_of(3), "container.blast_furnace"),
        WindowType::Smoker => (MenuKind::Smoker, container_of(3), "container.smoker"),
        _ => return None,
    })
}

/// Java's furnace properties (fuel left, fuel total, cook progress, cook total) from Bedrock's, which a BDS
/// sends as 0 cook progress, 1 fuel left, 2 fuel total; empty for other windows.
// TODO: blast furnace and smoker cook totals are assumed to be Java's 100, not measured
pub fn properties(container: &Container, data: &HashMap<i32, i32>) -> Vec<(u16, u16)> {
    let cook_total = match container.window_type {
        WindowType::Furnace => 200,
        WindowType::BlastFurnace | WindowType::Smoker => 100,
        _ => return Vec::new(),
    };
    let get = |key| data.get(&key).map_or(0, |&v| v.clamp(0, i32::from(u16::MAX)) as u16);
    vec![(0, get(1)), (1, get(2)), (2, get(0)), (3, cook_total)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn azalea_and_acacia_number_the_menus_alike() {
        use azalea_registry::Registry;
        for (kind, name) in [
            (MenuKind::Generic9x6, "generic_9x6"), (MenuKind::Generic9x3, "generic_9x3"), (MenuKind::Crafting, "crafting"), (MenuKind::Hopper, "hopper"),
            (MenuKind::Generic3x3, "generic_3x3"), (MenuKind::Furnace, "furnace"), (MenuKind::BlastFurnace, "blast_furnace"), (MenuKind::Smoker, "smoker"),
            (MenuKind::Anvil, "anvil"), (MenuKind::Enchantment, "enchantment"), (MenuKind::Smithing, "smithing"), (MenuKind::Grindstone, "grindstone"),
            (MenuKind::Stonecutter, "stonecutter"), (MenuKind::Loom, "loom"), (MenuKind::CartographyTable, "cartography_table"),
            (MenuKind::BrewingStand, "brewing_stand"), (MenuKind::Beacon, "beacon"), (MenuKind::Merchant, "merchant"),
        ] {
            assert_eq!(acacia_java_proto::registry::MENU.id_lenient(name), Some(kind.to_u32() as i32), "{name}");
        }
    }

    #[test]
    fn container_slots_then_main_then_hotbar() {
        let chest = Layout::Container { size: 27 };
        assert_eq!(chest.slot(26), Some(SlotRef::Container(26)));
        assert_eq!(chest.slot(27), Some(SlotRef::Main(9)));
        assert_eq!(chest.slot(53), Some(SlotRef::Main(35)));
        assert_eq!(chest.slot(54), Some(SlotRef::Main(0)));
        assert_eq!(chest.slot(62), Some(SlotRef::Main(8)));
        assert_eq!(chest.slot(63), None);
        assert_eq!(chest.len(), 63);
    }

    #[test]
    fn player_hotbar_is_main_zero() {
        assert_eq!(Layout::Player.slot(36), Some(SlotRef::Main(0)));
        assert_eq!(Layout::Player.slot(RESULT), None);
    }

    #[test]
    fn table_grid_then_main_then_hotbar() {
        assert_eq!(Layout::Table.slot(9), Some(SlotRef::Ui(ui::CRAFTING_3X3_LAST)));
        assert_eq!(Layout::Table.slot(10), Some(SlotRef::Main(9)));
        assert_eq!(Layout::Table.slot(36), Some(SlotRef::Main(35)));
        assert_eq!(Layout::Table.slot(37), Some(SlotRef::Main(0)));
        assert_eq!(Layout::Table.slot(45), Some(SlotRef::Main(8)));
    }
}
