//! A mount's maximum health. The heart row over the hunger bar counts containers from the vehicle's max health
//! attribute, which Java defaults per type (a horse's 53 would draw 26 containers). Bedrock's `UpdateAttributes` and
//! `AddEntity` carry the real maximum; acacia keeps only the current value, so the raw packets are read here.

use std::collections::HashMap;

use acacia_bot::{
    Bot,
    proto::{Packet, RawPacket, packets::{AddEntity, UpdateAttributes}, types::MetadataFlags1 as Flag},
};
use azalea_core::entity_id::MinecraftEntityId;
use azalea_registry::builtin::Attribute;

use crate::{
    entities::{EntitySync, is_mount, packets},
    java::io::Outgoing,
};

const HEALTH: &str = "minecraft:health";

#[derive(Default)]
pub struct MountHealth {
    max: HashMap<u64, f32>,
    /// Max sent to the client by Java id (a respawned entity gets a new id and so a new send).
    sent: HashMap<i32, f32>,
}

impl MountHealth {
    pub fn observe(&mut self, packet: &RawPacket) {
        match packet.id {
            UpdateAttributes::ID => {
                if let Ok(p) = packet.decode::<UpdateAttributes>() {
                    if let Some(a) = p.attributes.iter().find(|a| a.name == HEALTH) {
                        self.max.insert(p.runtime_entity_id, a.max);
                    }
                }
            }
            AddEntity::ID => {
                if let Ok(p) = packet.decode::<AddEntity>() {
                    if let Some(a) = p.attributes.iter().find(|a| a.name == HEALTH) {
                        self.max.insert(p.runtime_id, a.max);
                    }
                }
            }
            _ => {}
        }
    }

    pub fn poll(&mut self, bot: &Bot, entities: &EntitySync) -> Vec<Outgoing> {
        let mut out = Vec::new();
        let mut live = Vec::new();
        for (runtime_id, id) in entities.tracked() {
            live.push(id.0);
            let Some(e) = bot.state().entities.get(runtime_id) else { continue };
            let Some(max) = self.max.get(&runtime_id).copied().filter(|m| *m > 0.0 && is_mount(&e.kind)) else { continue };
            if self.sent.insert(id.0, max) != Some(max) {
                let baby = e.metadata.flags().contains(Flag::BABY);
                tracing::debug!(target: "ride", kind = %e.kind, max, baby, "mount max health");
                out.push(max_health(id, max));
            }
        }
        self.sent.retain(|id, _| live.contains(id));
        out
    }
}

fn max_health(entity: MinecraftEntityId, max: f32) -> Outgoing {
    packets::update_attributes(entity, vec![packets::attribute(Attribute::MaxHealth, f64::from(max), Vec::new())])
}
