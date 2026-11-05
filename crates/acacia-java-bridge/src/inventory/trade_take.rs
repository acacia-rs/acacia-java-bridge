//! Making a trade from the Java screen: an offer clicked (its price moves into the trade slots), and a click on the
//! result (onto the cursor, or with shift as often as the inventory can pay).

use acacia_bot::{
    ActionError, Bot,
    items::{SlotRef, ui},
    state::TradeItem,
};

/// Bedrock's "any aux value" in a trade payment.
const ANY_METADATA: i16 = i16::MAX;
/// Trades one shift-click on the result makes at most.
const MAX_REPEATS: u32 = 64;
/// Assumed stack size of a result (acacia's item registry has none).
const MAX_STACK: u16 = 64;

fn pays(item: &TradeItem, name: &str, metadata: u32) -> bool {
    name == item.name && (item.metadata == ANY_METADATA || metadata == item.metadata as u32)
}

/// A selected offer: the previous payment goes back, then whole stacks of the new price move into the trade slots.
pub async fn select(bot: &mut Bot, offer: usize) -> Result<(), ActionError> {
    let Some(window) = bot.state().stations.trade.as_ref() else { return Ok(()) };
    let Some(chosen) = window.offers.get(offer) else { return Ok(()) };
    let prices = [(Some(chosen.buy_a.clone()), ui::TRADE_INGREDIENT_1), (chosen.buy_b.clone(), ui::TRADE_INGREDIENT_2)];
    bot.take_back_ui().await?;
    for (price, slot) in prices {
        let Some(price) = price else { continue };
        let mut need = price.count;
        for (from, available) in holders(bot, &price) {
            if need == 0 {
                break;
            }
            let n = need.min(available);
            bot.move_item(from, SlotRef::Ui(slot), n as u8).await?;
            need -= n;
        }
    }
    Ok(())
}

/// Inventory slots holding the price's item, with their counts.
fn holders(bot: &Bot, price: &TradeItem) -> Vec<(SlotRef, u16)> {
    let state = bot.state();
    (0..36u8)
        .map(SlotRef::Main)
        .filter_map(|slot| {
            let stack = slot.stack(state).filter(|s| !s.is_empty())?;
            pays(price, state.items.name(stack.network_id)?, stack.metadata).then_some((slot, stack.count))
        })
        .collect()
}

/// A click on the result: one trade onto the cursor, or (shift) repeats while the inventory can pay, the goods
/// landing in the inventory.
pub async fn take(bot: &mut Bot, offer: usize, all: bool, tagged: bool) -> Result<(), ActionError> {
    if !all {
        return take_to_cursor(bot, offer, tagged).await;
    }
    for round in 0..MAX_REPEATS {
        match bot.trade_once(offer).await {
            Err(e) if round == 0 => return Err(e),
            Err(_) => break,
            Ok(()) => {}
        }
    }
    Ok(())
}

/// Main inventory slots holding `network_id`, with their counts.
fn counts(bot: &Bot, network_id: i32) -> Vec<(SlotRef, u16)> {
    (0..36u8)
        .map(SlotRef::Main)
        .map(|slot| (slot, slot.stack(bot.state()).filter(|s| s.network_id == network_id).map_or(0, |s| s.count)))
        .collect()
}

/// Whether the cursor can take the result as vanilla's pickup does: empty, or the same plain item with room.
fn cursor_takes(bot: &Bot, sold: &TradeItem, network_id: i32, tagged: bool) -> bool {
    match SlotRef::Cursor.stack(bot.state()).filter(|s| !s.is_empty()) {
        None => true,
        Some(held) => held.network_id == network_id && held.metadata == sold.metadata as u32 && !tagged && held.count + sold.count <= MAX_STACK,
    }
}

/// One trade with the result on the cursor. acacia's `trade_once` puts the goods in the inventory, so they are
/// picked up from where they landed (a cursor stack of the same item is put away first and picked up with them).
async fn take_to_cursor(bot: &mut Bot, offer: usize, tagged: bool) -> Result<(), ActionError> {
    let Some(sold) = bot.state().stations.trade.as_ref().and_then(|t| t.offers.get(offer)).map(|o| o.sell.clone()) else { return Ok(()) };
    let Some(network_id) = bot.state().items.id(&sold.name) else { return Ok(()) };
    if !cursor_takes(bot, &sold, network_id, tagged) {
        return Ok(());
    }
    let before = counts(bot, network_id);
    bot.trade_once(offer).await?;
    let landed: Vec<_> = before.into_iter().zip(counts(bot, network_id)).filter(|((_, was), (_, now))| now > was).map(|((slot, was), (_, now))| (slot, now - was)).collect();
    for (slot, n) in landed {
        bot.move_item(slot, SlotRef::Cursor, u8::try_from(n).unwrap_or(u8::MAX)).await?;
    }
    Ok(())
}
