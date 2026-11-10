use azalea_inventory::operations::ClickType;
use azalea_protocol::packets::game::s_container_click::{HashedStack, ServerboundContainerClick};

use crate::scripts::Step;

impl Step {
    /// The window click a `Click`, `RightClick` or `Shift` step sends (the bridge ignores the predicted slots and cursor).
    pub fn container_click(&self) -> ServerboundContainerClick {
        let (container_id, slot_num, click_type, button_num) = match self {
            Step::Click(id, slot, click_type) => (*id, *slot, click_type.clone(), if matches!(click_type, ClickType::Swap) { 2 } else { 0 }),
            Step::Shift(id, slot) => (*id, *slot, ClickType::QuickMove, 0),
            Step::RightClick(id, slot) => (*id, *slot, ClickType::Pickup, 1),
            _ => unreachable!("not a window click"),
        };
        ServerboundContainerClick {
            container_id,
            state_id: 0,
            slot_num,
            button_num,
            click_type,
            changed_slots: Default::default(),
            carried_item: HashedStack(None),
        }
    }
}
