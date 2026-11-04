//! Java window clicks → acacia's slot moves (its `click_slot` is vanilla's click logic).
//! The client predicts each click itself; the bridge then resends what the server made of it.

use acacia_bot::{
    ActionError, Bot,
    items::{Click, SlotRef},
};
use azalea_inventory::operations::ClickType;
use azalea_protocol::packets::game::s_container_click::ServerboundContainerClick;

use super::{
    layout::Layout,
    station::{Picks, Station},
};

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
    /// A click on a workstation's result: once onto the cursor, or (`all`) the most the inputs allow into the inventory.
    Take { station: Station, picks: Picks, all: bool },
    /// A click on one of the enchanting table's options.
    Enchant(usize),
    /// A number key on a result: the result onto the cursor, then into that hotbar slot if it is empty.
    ResultTo(Box<Move>, SlotRef),
    /// A shift-click on an inventory stack: into the station's input slot it fits.
    Fill { station: Station, from: SlotRef },
}

/// A drag in progress: Java sends its start, each slot, then its end as separate clicks.
#[derive(Default)]
pub struct Drag {
    slots: Vec<SlotRef>,
    one_each: bool,
}

/// The move a click asks for; `None` when there is none to make (a drag's start, an unsupported click).
pub fn parse(click: &ServerboundContainerClick, layout: Layout, drag: &mut Drag, picks: Picks) -> Option<Move> {
    let target = layout.slot(click.slot_num);
    if layout.result() == Some(click.slot_num) {
        let (times, to_cursor, key) = match (click.click_type, click.button_num) {
            (ClickType::Pickup, _) => (1, true, None),
            (ClickType::QuickMove, _) => (u8::MAX, false, None),
            (ClickType::Swap, n @ 0..=8) => (1, true, Some(SlotRef::Main(n))),
            // TODO: drops and drags on the result
            _ => return None,
        };
        let take = match layout {
            Layout::Station(station) => Move::Take { station, picks, all: !to_cursor },
            _ => Move::Craft { times, to_cursor },
        };
        return Some(match key {
            Some(key) => Move::ResultTo(Box::new(take), key),
            None => take,
        });
    }
    match click.click_type {
        ClickType::Pickup if click.slot_num == OUTSIDE => Some(Move::DropCursor { one: click.button_num == 1 }),
        ClickType::Pickup => Some(Move::Click(target?, if click.button_num == 1 { Click::Right } else { Click::Left })),
        ClickType::QuickMove => match (layout, target?) {
            (Layout::Station(station), from @ (SlotRef::Main(_) | SlotRef::Armor(_) | SlotRef::Offhand)) => Some(Move::Fill { station, from }),
            (_, slot) => Some(Move::Click(slot, Click::Shift)),
        },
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

async fn take(bot: &mut Bot, station: Station, picks: &Picks, all: bool) -> Result<(), ActionError> {
    let gone = || ActionError::NotPossible("the choice is gone".into());
    match station {
        Station::Stonecutter => {
            let (recipe, _) = picks.selected.and_then(|i| bot.stonecutter_choices().into_iter().nth(i)).ok_or_else(gone)?;
            bot.take_stonecut(recipe, all).await
        }
        Station::Loom => {
            let pattern = picks.selected.and_then(|i| bot.loom_choices().get(i).copied()).ok_or_else(gone)?;
            bot.take_loom(pattern).await
        }
        _ => bot.take_station_result(all, picks.rename.as_deref()).await,
    }
}

pub async fn run(bot: &mut Bot, m: Move) -> Result<(), ActionError> {
    match m {
        Move::ResultTo(take, key) => {
            let free = key.stack(bot.state()).is_none_or(|s| s.is_empty());
            let cursor_free = SlotRef::Cursor.stack(bot.state()).is_none_or(|s| s.is_empty());
            if !(free && cursor_free) {
                return Ok(());
            }
            Box::pin(run(bot, *take)).await?;
            let held = SlotRef::Cursor.stack(bot.state()).map_or(0, |s| s.count);
            bot.move_item(SlotRef::Cursor, key, u8::try_from(held).unwrap_or(u8::MAX)).await
        }
        Move::Click(slot, click) => bot.click_slot(slot, click).await,
        Move::Craft { times, to_cursor } => bot.craft_grid(times, to_cursor).await.map(|_| ()),
        Move::Take { station, picks, all } => take(bot, station, &picks, all).await,
        Move::Enchant(option) => bot.take_enchant(option).await,
        Move::Fill { station, from } => {
            let Some(stack) = from.stack(bot.state()).filter(|s| !s.is_empty()) else { return Ok(()) };
            let Some(to) = station.quick_target(bot, stack) else { return Ok(()) };
            let count = u8::try_from(stack.count).unwrap_or(u8::MAX);
            bot.move_item(from, to, count).await
        }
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
