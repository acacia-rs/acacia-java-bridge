//! Java window clicks → acacia's slot moves (its `click_slot` is vanilla's click logic).
//! The client predicts each click itself; the bridge then resends what the server made of it.

use acacia_bot::{
    ActionError, Bot,
    items::{Click, SlotRef},
    workstation::BeaconEffect,
};
use azalea_inventory::operations::ClickType;
use azalea_protocol::packets::game::s_container_click::ServerboundContainerClick;

use super::{
    layout::Layout,
    station::{Picks, Station},
    trade_take,
};

/// Java's slot number for a click outside the window.
const OUTSIDE: i16 = -999;
/// Java's Swap button for the offhand key; 0-8 are the hotbar keys.
const OFFHAND_KEY: u8 = 40;

/// Crafts one ctrl-drop on a result slot makes at most (a stack of the ingredient).
const MAX_DROPS: u8 = 64;

#[derive(Clone)]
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
    /// The drop key on a result: the result onto the cursor and out of the inventory; `all` (ctrl) repeats while it
    /// can.
    ResultDrop { take: Box<Move>, all: bool },
    /// A shift-click on an inventory stack: into the station's input slot it fits.
    Fill { station: Station, from: SlotRef },
    /// A click on a trade offer (a Bedrock offer index): its price moves into the trade slots.
    SelectTrade(usize),
    /// The beacon's confirm button.
    Beacon { primary: BeaconEffect, secondary: Option<BeaconEffect> },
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
        return result_move(click, layout, picks);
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

/// A click on a result slot. Nothing can be put or dragged into it and a double-click does not gather from it, so
/// those (and the middle click) make no move.
fn result_move(click: &ServerboundContainerClick, layout: Layout, picks: Picks) -> Option<Move> {
    let once = |to_cursor: bool| match layout {
        Layout::Station(station) => Move::Take { station, picks: picks.clone(), all: !to_cursor },
        _ => Move::Craft { times: if to_cursor { 1 } else { u8::MAX }, to_cursor },
    };
    let to = |key| Some(Move::ResultTo(Box::new(once(true)), key));
    match (click.click_type, click.button_num) {
        (ClickType::Pickup, _) => Some(once(true)),
        (ClickType::QuickMove, _) => Some(once(false)),
        (ClickType::Swap, n @ 0..=8) => to(SlotRef::Main(n)),
        (ClickType::Swap, OFFHAND_KEY) => to(SlotRef::Offhand),
        (ClickType::Throw, button) => Some(Move::ResultDrop { take: Box::new(once(true)), all: button == 1 }),
        _ => None,
    }
}

fn cursor_free(bot: &Bot) -> bool {
    SlotRef::Cursor.stack(bot.state()).is_none_or(|s| s.is_empty())
}

/// The cursor stack into the first empty main slot (hotbar first), where a shift-clicked result lands.
async fn cursor_to_inventory(bot: &mut Bot) -> Result<(), ActionError> {
    let Some(held) = SlotRef::Cursor.stack(bot.state()).filter(|s| !s.is_empty()).map(|s| s.count) else { return Ok(()) };
    let free = (0..36u8).map(SlotRef::Main).find(|slot| slot.stack(bot.state()).is_none_or(|s| s.is_empty()));
    let slot = free.ok_or_else(|| ActionError::NotPossible("no free inventory slot".into()))?;
    bot.move_item(SlotRef::Cursor, slot, u8::try_from(held).unwrap_or(u8::MAX)).await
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
            bot.take_loom(pattern).await?;
            // acacia's loom take always lands on the cursor; a shift-click wants the inventory
            if all { cursor_to_inventory(bot).await } else { Ok(()) }
        }
        Station::Trade => trade_take::take(bot, picks.selected.ok_or_else(gone)?, all, picks.tagged).await,
        _ => bot.take_station_result(all, picks.rename.as_deref()).await,
    }
}

pub async fn run(bot: &mut Bot, m: Move) -> Result<(), ActionError> {
    match m {
        Move::ResultTo(take, key) => {
            let free = key.stack(bot.state()).is_none_or(|s| s.is_empty());
            if !(free && cursor_free(bot)) {
                return Ok(());
            }
            Box::pin(run(bot, *take)).await?;
            let held = SlotRef::Cursor.stack(bot.state()).map_or(0, |s| s.count);
            bot.move_item(SlotRef::Cursor, key, u8::try_from(held).unwrap_or(u8::MAX)).await
        }
        Move::ResultDrop { take, all } => {
            if !cursor_free(bot) {
                return Ok(());
            }
            for round in 0..if all { MAX_DROPS } else { 1 } {
                let taken = Box::pin(run(bot, (*take).clone())).await;
                if round == 0 {
                    taken?;
                } else if taken.is_err() {
                    break;
                }
                if cursor_free(bot) {
                    break;
                }
                bot.drop_cursor(false).await?;
            }
            Ok(())
        }
        Move::Click(slot, click) => bot.click_slot(slot, click).await,
        Move::Craft { times, to_cursor } => bot.craft_grid(times, to_cursor).await.map(|_| ()),
        Move::Take { station, picks, all } => take(bot, station, &picks, all).await,
        Move::Enchant(option) => bot.take_enchant(option).await,
        Move::SelectTrade(offer) => trade_take::select(bot, offer).await,
        Move::Beacon { primary, secondary } => bot.take_beacon(primary, secondary).await,
        Move::Fill { station, from } => {
            let Some(stack) = from.stack(bot.state()).filter(|s| !s.is_empty()) else { return Ok(()) };
            let Some(to) = station.quick_target(bot, stack) else { return Ok(()) };
            let count = u8::try_from(stack.count).unwrap_or(u8::MAX);
            // the beacon's payment slot holds one item
            let count = if station == Station::Beacon { count.min(1) } else { count };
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

#[cfg(test)]
mod tests {
    use azalea_protocol::packets::game::s_container_click::HashedStack;

    use super::*;

    fn on_result(click_type: ClickType, button_num: u8) -> Option<Move> {
        let click = ServerboundContainerClick {
            container_id: 0,
            state_id: 0,
            slot_num: 0,
            button_num,
            click_type,
            changed_slots: Default::default(),
            carried_item: HashedStack(None),
        };
        parse(&click, Layout::Player, &mut Drag::default(), Picks::default())
    }

    #[test]
    fn drop_key_on_a_result_drops_the_craft() {
        assert!(matches!(on_result(ClickType::Throw, 0), Some(Move::ResultDrop { all: false, .. })));
        assert!(matches!(on_result(ClickType::Throw, 1), Some(Move::ResultDrop { all: true, .. })));
    }

    #[test]
    fn offhand_key_takes_the_result_into_the_offhand() {
        assert!(matches!(on_result(ClickType::Swap, OFFHAND_KEY), Some(Move::ResultTo(_, SlotRef::Offhand))));
    }

    #[test]
    fn nothing_is_placed_or_gathered_on_a_result() {
        assert!(on_result(ClickType::PickupAll, 0).is_none());
        assert!(on_result(ClickType::QuickCraft, 1).is_none());
        assert!(on_result(ClickType::Clone, 2).is_none());
    }
}
