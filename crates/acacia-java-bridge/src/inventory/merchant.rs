//! Villager and wandering-trader trading: Bedrock's `UpdateTrade` offers as Java's `MerchantOffers` and the result
//! slot's stack. The clicks are in `trade_take.rs`, the price components in `trade_cost.rs`.

use acacia_bot::{
    Bot,
    items::{SlotRef, ui},
    proto::{
        Packet, RawPacket,
        nbt::{Nbt, Value},
        packets::UpdateTrade,
        types::MetadataDictionaryItemKey as Key,
    },
    state::ItemStack as BedrockStack,
};
use azalea_chat::{FormattedText, translatable_component::TranslatableComponent};
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_merchant_offers::{ClientboundMerchantOffers, MerchantOffer},
};

use super::{stacks::Stacks, trade_cost};

/// Experience a villager needs for each level: the first value of Java's level thresholds.
const LEVEL_XP: [u32; 5] = [0, 10, 70, 150, 250];

/// One item of an offer as Bedrock sends it, NBT kept (the bot's own offer list drops it).
pub struct Item {
    pub name: String,
    pub count: u16,
    pub damage: i16,
    pub tag: Option<Value>,
}

struct Offer {
    buy_a: Item,
    buy_b: Option<Item>,
    sell: Item,
    uses: i32,
    max_uses: i32,
    tier: i32,
    xp: i32,
}

/// The open trader's offers, from the raw `UpdateTrade`; `version` counts the packets seen.
#[derive(Default)]
pub struct TradeBook {
    offers: Vec<Offer>,
    /// Bedrock offer index of each offer sent to Java, in order.
    shown: Vec<usize>,
    pub version: u64,
}

impl TradeBook {
    pub fn observe(&mut self, packet: &RawPacket) {
        if packet.id != UpdateTrade::ID {
            return;
        }
        let Ok(p) = packet.decode::<UpdateTrade>() else { return };
        let Ok(nbt) = p.offers.decode() else { return };
        self.offers = match nbt.value.get("Recipes") {
            Some(Value::List(list)) => list.items.iter().filter_map(offer).collect(),
            _ => Vec::new(),
        };
        self.version += 1;
    }

    /// The Bedrock offer behind Java's offer number.
    pub fn bedrock_index(&self, java: u32) -> Option<usize> {
        self.shown.get(java as usize).copied()
    }

    /// The offer's goods and the NBT they carry (an enchanted book's enchantments), which no stack acacia predicts has.
    pub fn sell_tag(&self, offer: usize) -> Option<(&str, Nbt)> {
        let sell = &self.offers.get(offer)?.sell;
        Some((&sell.name, Nbt { name: String::new(), value: sell.tag.clone()? }))
    }

    /// Java's `MerchantOffers` for the open trade screen: the offers up to the trader's level, with its level and
    /// experience.
    pub fn packet(&mut self, bot: &Bot, stacks: &mut Stacks, container_id: i32) -> Option<ClientboundGamePacket> {
        let window = bot.state().stations.trade.as_ref()?;
        let trader = window.ids.iter().find_map(|&id| bot.state().entities.by_unique(id));
        let level = window.tier.clamp(0, 4) as usize;
        self.shown.clear();
        let mut offers = Vec::new();
        for (i, o) in self.offers.iter().enumerate().filter(|(_, o)| o.tier <= window.tier) {
            let Some(java) = java_offer(bot, stacks, o) else { continue };
            self.shown.push(i);
            offers.push(java);
        }
        let villager = trader.is_some_and(|e| e.kind.contains("villager"));
        let xp = trader.map_or(0, |e| e.metadata.int(Key::TradeExperience)).max(0) as u32;
        Some(ClientboundGamePacket::MerchantOffers(ClientboundMerchantOffers {
            container_id,
            offers,
            villager_level: level as u32 + 1,
            villager_xp: xp.max(LEVEL_XP[level]),
            show_progress: villager,
            can_restock: true,
        }))
    }

    /// What the result slot holds: the selected offer's goods once the trade slots hold its price.
    pub fn result(&self, bot: &Bot, selected: Option<usize>) -> Option<BedrockStack> {
        let offer = self.offers.get(selected?)?;
        if offer.max_uses >= 0 && offer.uses >= offer.max_uses {
            return None;
        }
        let paid = |item: &Item, slot| {
            SlotRef::Ui(slot).stack(bot.state()).is_some_and(|s| bot.state().items.name(s.network_id) == Some(&item.name) && s.count >= item.count)
        };
        let both = paid(&offer.buy_a, ui::TRADE_INGREDIENT_1) && offer.buy_b.as_ref().is_none_or(|b| paid(b, ui::TRADE_INGREDIENT_2));
        both.then(|| bedrock_stack(bot, &offer.sell)).flatten()
    }
}

/// The screen title: Bedrock names the trader by its own translation key, which Java's lang files lack.
pub fn title(bedrock: &str) -> FormattedText {
    let key = match bedrock {
        "entity.villager.name" => "entity.minecraft.villager".to_owned(),
        "entity.wandering_trader.name" => "entity.minecraft.wandering_trader".to_owned(),
        _ => match bedrock.strip_prefix("entity.villager.") {
            Some(job) => format!("entity.minecraft.villager.{job}"),
            None => return FormattedText::from(bedrock),
        },
    };
    TranslatableComponent::new(key, Vec::new()).into()
}

fn offer(v: &Value) -> Option<Offer> {
    let int = |key: &str| match v.get(key) {
        Some(Value::Int(n)) => *n,
        Some(Value::Byte(n)) => i32::from(*n),
        Some(Value::Short(n)) => i32::from(*n),
        _ => 0,
    };
    // buyCountA/B carry the price after demand and discounts; the item counts are the base price
    let priced = |item: &str, count: &str| {
        let mut item = v.get(item).and_then(item_of)?;
        if int(count) > 0 {
            item.count = int(count) as u16;
        }
        Some(item)
    };
    Some(Offer {
        buy_a: priced("buyA", "buyCountA")?,
        buy_b: priced("buyB", "buyCountB"),
        sell: v.get("sell").and_then(item_of)?,
        uses: int("uses"),
        max_uses: int("maxUses"),
        tier: int("tier"),
        xp: int("traderExp"),
    })
}

fn item_of(v: &Value) -> Option<Item> {
    let Some(Value::String(name)) = v.get("Name") else { return None };
    let count = match v.get("Count") {
        Some(Value::Byte(c)) => u16::from(*c as u8),
        Some(Value::Short(c)) => *c as u16,
        Some(Value::Int(c)) => *c as u16,
        _ => 0,
    };
    let damage = match v.get("Damage") {
        Some(Value::Short(d)) => *d,
        _ => 0,
    };
    (!name.is_empty() && &**name != "minecraft:air" && count > 0).then(|| Item { name: name.to_string(), count, damage, tag: v.get("tag").cloned() })
}

fn bedrock_stack(bot: &Bot, item: &Item) -> Option<BedrockStack> {
    let network_id = bot.state().items.id(&item.name)?;
    let nbt = item.tag.clone().map(|value| Nbt { name: String::new(), value });
    Some(BedrockStack { network_id, count: item.count, metadata: item.damage as u32, nbt, ..BedrockStack::default() })
}

fn java_offer(bot: &Bot, stacks: &mut Stacks, o: &Offer) -> Option<MerchantOffer> {
    let cost = |item: &Item| trade_cost::cost(item, &bedrock_stack(bot, item)?);
    Some(MerchantOffer {
        base_cost_a: cost(&o.buy_a)?,
        result: stacks.java(bot, &bedrock_stack(bot, &o.sell)?),
        cost_b: o.buy_b.as_ref().and_then(cost),
        out_of_stock: o.max_uses >= 0 && o.uses >= o.max_uses,
        uses: o.uses,
        max_uses: o.max_uses,
        xp: o.xp,
        special_price_diff: 0,
        price_multiplier: 0.0,
        demand: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compound(fields: Vec<(&str, Value)>) -> Value {
        Value::Compound(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    fn stack(name: &str, count: i8) -> Value {
        compound(vec![("Name", Value::String(name.into())), ("Count", Value::Byte(count)), ("Damage", Value::Short(0))])
    }

    #[test]
    fn offer_prices_follow_the_buy_counts() {
        let v = compound(vec![
            ("buyA", stack("minecraft:emerald", 1)),
            ("buyCountA", Value::Int(3)),
            ("sell", stack("minecraft:bread", 4)),
            ("maxUses", Value::Int(12)),
            ("tier", Value::Int(1)),
        ]);
        let o = offer(&v).unwrap();
        assert_eq!((o.buy_a.count, o.sell.count, o.max_uses, o.tier), (3, 4, 12, 1));
        assert!(o.buy_b.is_none());
    }
}
