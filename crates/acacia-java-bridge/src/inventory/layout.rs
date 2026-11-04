//! Java window slot numbers ↔ acacia slots, and which Bedrock windows Java can show.

use std::collections::HashMap;

use acacia_bot::{
    items::{SlotRef, ui},
    proto::types::WindowType,
    state::Container,
};
use azalea_registry::builtin::MenuKind;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    /// Java's player container: crafting result and grid, armor, main, hotbar, offhand.
    Player,
    /// A container's own slots, then the player's main inventory and hotbar.
    Container { size: u8 },
}

impl Layout {
    pub fn len(self) -> i16 {
        match self {
            Layout::Player => 46,
            Layout::Container { size } => i16::from(size) + 36,
        }
    }

    /// `None` for slots acacia has no counterpart for (the craft result, 0 in the player container).
    // TODO: the craft result (acacia's Craft) and the 3x3 table
    pub fn slot(self, java: i16) -> Option<SlotRef> {
        let i = u8::try_from(java).ok()?;
        Some(match self {
            Layout::Player => match i {
                1..=4 => SlotRef::Ui(ui::CRAFTING_2X2 + i - 1),
                5..=8 => SlotRef::Armor(i - 5),
                9..=35 => SlotRef::Main(i),
                36..=44 => SlotRef::Main(i - 36),
                45 => SlotRef::Offhand,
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

/// The Java menu showing a Bedrock window, its slot count and default title; `None` for windows not shown yet.
// TODO: furnace progress (ContainerSetData), crafting table, anvil, enchanting, brewing, villager trades
pub fn menu(container: &Container) -> Option<(MenuKind, u8, &'static str)> {
    Some(match container.window_type {
        WindowType::Container | WindowType::MinecartChest | WindowType::ChestBoat => match container.slots.len() {
            54 => (MenuKind::Generic9x6, 54, "container.chestDouble"),
            27 => (MenuKind::Generic9x3, 27, "container.chest"),
            _ => return None,
        },
        WindowType::Hopper | WindowType::MinecartHopper => (MenuKind::Hopper, 5, "container.hopper"),
        WindowType::Dispenser => (MenuKind::Generic3x3, 9, "container.dispenser"),
        WindowType::Dropper => (MenuKind::Generic3x3, 9, "container.dropper"),
        WindowType::Furnace => (MenuKind::Furnace, 3, "container.furnace"),
        WindowType::BlastFurnace => (MenuKind::BlastFurnace, 3, "container.blast_furnace"),
        WindowType::Smoker => (MenuKind::Smoker, 3, "container.smoker"),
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
        assert_eq!(Layout::Player.slot(0), None);
    }
}
