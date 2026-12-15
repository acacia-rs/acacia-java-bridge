use acacia_java_proto::server::play::containers::ContainerClick;

use crate::scripts::{ClickType, Step};

impl Step {
    /// The window click a `Click`, `RightClick` or `Shift` step sends (the bridge ignores the predicted slots and cursor).
    pub fn container_click(&self) -> ContainerClick {
        let (container, slot, input, button) = match self {
            Step::Click(id, slot, click_type) => (*id, *slot, *click_type, if matches!(click_type, ClickType::Swap) { 2 } else { 0 }),
            Step::Shift(id, slot) => (*id, *slot, ClickType::QuickMove, 0),
            Step::RightClick(id, slot) => (*id, *slot, ClickType::Pickup, 1),
            _ => unreachable!("not a window click"),
        };
        ContainerClick { container, state_id: 0, slot, button, input, changed: Vec::new(), carried: None }
    }
}
