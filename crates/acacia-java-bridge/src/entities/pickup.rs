//! Item pickups: Bedrock's `TakeItemEntity` becomes Java's `TakeItemEntity`, which flies the item to its taker.
//! It must go out before the item's removal; entities leave `sent` only on the next poll, so it does.

use acacia_bot::{
    Bot,
    proto::{Packet, RawPacket, packets::TakeItemEntity},
};
use azalea_protocol::packets::game::{ClientboundGamePacket, c_take_item_entity::ClientboundTakeItemEntity};

use super::{EntitySync, PLAYER_ID};

/// The Bedrock packet this module reads, for the bot's subscription.
pub const PACKET: u32 = TakeItemEntity::ID;

impl EntitySync {
    /// The pickup animation, when the packet is one and the client knows the item. A taker the client has not
    /// been sent is skipped (the item then just disappears).
    pub fn pickup(&self, packet: &RawPacket, bot: &Bot) -> Option<ClientboundGamePacket> {
        if packet.id != PACKET {
            return None;
        }
        let p: TakeItemEntity = packet.decode().ok()?;
        let item = self.java_id(p.runtime_entity_id)?;
        let taker = u64::from(p.target);
        let player_id = if taker == bot.state().player.runtime_entity_id { PLAYER_ID } else { self.java_id(taker)? };
        let amount = bot.state().entities.get(p.runtime_entity_id).and_then(|e| e.item.as_ref()).map_or(1, |s| u32::from(s.count).max(1));
        tracing::debug!(target: "entities", item = item.0, taker = player_id.0, amount, "pickup");
        Some(ClientboundGamePacket::TakeItemEntity(ClientboundTakeItemEntity { item_id: item.0 as u32, player_id, amount }))
    }
}
