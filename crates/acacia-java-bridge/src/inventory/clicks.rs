//! Java window clicks → acacia's slot moves (its `click_slot` is vanilla's click logic).
//! The client predicts each click itself; the bridge then resends what the server made of it.

use acacia_bot::{
    ActionError, Bot,
    items::{Click, SlotRef},
};
use azalea_inventory::operations::ClickType;
use azalea_protocol::packets::game::s_container_click::ServerboundContainerClick;

use super::layout::{Layout, RESULT};

/// Java's slot number for a click outside the window.
const OUTSIDE: i16 = -999;
/// Java's Swap button for the offhand key; 0-8 are the hotbar keys.
const OFFHAND_KEY: u8 = 40;

pub enum Move {
    Click(SlotRef, Click),
    DropCursor { one: bool },
    Swap(SlotRef, SlotRef),
    Throw { slot: SlotRef, all: bool },
    /// The end of a drag: the cursor's stack split over the slots (one each for a right drag).
    Spread { slots: Vec<SlotRef>, one_each: bool },
    /// A click on the craft result: once onto the cursor, or as often as the grid allows into the inventory.
    Craft { times: u8, to_cursor: bool },
}

/// A drag in progress: Java sends its start, each slot, then its end as separate clicks.
#[derive(Default)]
pub struct Drag {
    slots: Vec<SlotRef>,
    one_each: bool,
}

/// The move a click asks for; `None` when there is none to make (a drag's start, an unsupported click).
pub fn parse(click: &ServerboundContainerClick, layout: Layout, drag: &mut Drag) -> Option<Move> {
    let target = layout.slot(click.slot_num);
    if layout.crafts() && click.slot_num == RESULT {
        return match click.click_type {
            ClickType::Pickup => Some(Move::Craft { times: 1, to_cursor: true }),
            ClickType::QuickMove => Some(Move::Craft { times: u8::MAX, to_cursor: false }),
            // TODO: number keys, drops and drags on the result
            _ => None,
        };
    }
    match click.click_type {
        ClickType::Pickup if click.slot_num == OUTSIDE => Some(Move::DropCursor { one: click.button_num == 1 }),
        ClickType::Pickup => Some(Move::Click(target?, if click.button_num == 1 { Click::Right } else { Click::Left })),
        ClickType::QuickMove => Some(Move::Click(target?, Click::Shift)),
        ClickType::Swap => {
            let key = match click.button_num {
                n @ 0..=8 => SlotRef::Main(n),
                OFFHAND_KEY => SlotRef::Offhand,
                _ => return None,
            };
            Some(Move::Swap(target?, key))
        }
        ClickType::Throw => Some(Move::Throw { slot: target?, all: click.button_num == 1 }),
        // button: stage in the low two bits (0 start, 1 slot, 2 end), then 0 left, 1 right, 2 middle (creative)
        ClickType::QuickCraft => match click.button_num & 3 {
            0 => {
                *drag = Drag { slots: Vec::new(), one_each: click.button_num >> 2 == 1 };
                None
            }
            1 => {
                drag.slots.extend(target.filter(|s| !drag.slots.contains(s)));
                None
            }
            _ => {
                let Drag { slots, one_each } = std::mem::take(drag);
                Some(Move::Spread { slots, one_each })
            }
        },
        // TODO: double-click gather (PickupAll), creative middle-click (Clone)
        ClickType::PickupAll | ClickType::Clone => None,
    }
}

pub async fn run(bot: &mut Bot, m: Move) -> Result<(), ActionError> {
    match m {
        Move::Click(slot, click) => bot.click_slot(slot, click).await,
        Move::Craft { times, to_cursor } => bot.craft_grid(times, to_cursor).await.map(|_| ()),
        Move::DropCursor { one } => bot.drop_cursor(one).await,
        Move::Swap(a, b) => bot.swap_items(a, b).await,
        Move::Throw { slot, all } => {
            let held = slot.stack(bot.state()).map_or(0, |s| s.count);
            let count = if all { held } else { held.min(1) };
            if count == 0 {
                return Ok(());
            }
            bot.drop_item(slot, u8::try_from(count).unwrap_or(u8::MAX)).await
        }
        Move::Spread { slots, one_each } => {
            let held = SlotRef::Cursor.stack(bot.state()).map_or(0, |s| s.count);
            let each = if one_each { 1 } else { held / slots.len().max(1) as u16 };
            let reach = if one_each { usize::from(held) } else if each == 0 { 0 } else { slots.len() };
            for slot in slots.into_iter().take(reach) {
                bot.move_item(SlotRef::Cursor, slot, u8::try_from(each).unwrap_or(u8::MAX)).await?;
            }
            Ok(())
        }
    }
}
