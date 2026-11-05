//! Mob effects of the entities and players other than the Java client's own: the same `UpdateMobEffect` and particle
//! data as the player's, per Java entity the level has sent.

use std::collections::HashMap;

use acacia_bot::Bot;
use azalea_core::entity_id::MinecraftEntityId;
use azalea_protocol::packets::game::ClientboundGamePacket;

use super::{effects::EffectSync, marks::Marks};
use crate::entities::EntitySync;

#[derive(Default)]
pub struct EntityEffects {
    by_entity: HashMap<MinecraftEntityId, EffectSync>,
}

impl EntityEffects {
    pub fn poll(&mut self, bot: &Bot, entities: &EntitySync, marks: &Marks) -> Vec<ClientboundGamePacket> {
        self.by_entity.retain(|id, _| entities.contains(*id));
        let mut out = Vec::new();
        for (runtime_id, id) in entities.tracked() {
            let Some(entity) = bot.state().entities.get(runtime_id) else { continue };
            if entity.effects.is_empty() && !self.by_entity.contains_key(&id) {
                continue;
            }
            out.extend(self.by_entity.entry(id).or_insert_with(|| EffectSync::new(id)).poll(runtime_id, entity.effects.iter(), marks));
        }
        out
    }
}
