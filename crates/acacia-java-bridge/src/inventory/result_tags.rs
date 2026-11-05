//! A result can carry NBT that BDS never sends back: a trade's enchanted book, a trimmed armor piece. acacia predicts
//! the stack without it, so the bridge keeps the NBT it computed for the result slot and attaches it to the stacks the
//! click created, by their server stack id (`Stacks::remember_tag`).

use std::collections::HashSet;

use acacia_bot::{Bot, items::SlotRef, proto::nbt::Nbt};

use super::{
    merchant::TradeBook,
    stacks::Stacks,
    station::{Picks, Station},
};

/// A click on a tagged result that was just made: the stacks that exist before it are not its goods.
pub struct Claim {
    network_id: i32,
    nbt: Nbt,
    known: HashSet<i32>,
}

/// Every slot a result stack can land in.
fn slots() -> impl Iterator<Item = SlotRef> {
    (0..36u8).map(SlotRef::Main).chain([SlotRef::Cursor, SlotRef::Offhand])
}

fn stack_ids(bot: &Bot, network_id: Option<i32>) -> HashSet<i32> {
    slots()
        .filter_map(|slot| slot.stack(bot.state()).filter(|s| !s.is_empty() && network_id.is_none_or(|id| s.network_id == id)))
        .filter_map(|s| s.stack_network_id)
        .collect()
}

impl Claim {
    /// The claim for a click on `station`'s result, if that result carries NBT acacia's prediction lacks.
    pub fn of(bot: &Bot, station: Station, picks: &Picks, trade: &TradeBook) -> Option<Self> {
        let (item, nbt) = match station {
            Station::Trade => trade.sell_tag(picks.selected?).map(|(item, nbt)| (item.to_owned(), nbt))?,
            Station::Smithing => {
                let result = station.result_stack(bot, picks)?;
                let nbt = result.nbt.filter(|n| n.value.get("Trim").is_some())?;
                (bot.state().items.name(result.network_id)?.to_owned(), nbt)
            }
            _ => return None,
        };
        Some(Self { network_id: bot.state().items.id(&item)?, nbt, known: stack_ids(bot, None) })
    }

    /// Gives the new stacks of the result's item its NBT.
    pub fn settle(self, bot: &Bot, stacks: &mut Stacks) {
        for id in stack_ids(bot, Some(self.network_id)).difference(&self.known) {
            stacks.remember_tag(*id, self.nbt.clone());
        }
    }
}
