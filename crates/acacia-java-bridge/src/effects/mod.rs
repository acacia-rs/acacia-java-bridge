//! Sounds and particles: Bedrock `LevelSoundEvent`, `PlaySound`, `LevelEvent`, `LevelEventGeneric` and
//! `SpawnParticleEffect` → Java `Sound`, `LevelEvent` and `LevelParticles`. What has no mapping is dropped and
//! counted; the counts are logged at debug level (target `effects`) when the connection ends.

mod blocks;
mod generic;
mod particles;
mod sounds;
mod table;

use std::collections::BTreeMap;

use acacia_bot::{
    Bot,
    client::PacketFilter,
    proto::{
        Packet, RawPacket,
        packets::{EntityEvent, LevelEvent, LevelEventGeneric, LevelSoundEvent, PlaySound, SpawnParticleEffect},
    },
};
use azalea_protocol::packets::game::ClientboundGamePacket;

use crate::entities::EntitySync;
use sounds::Miss;

/// The Bedrock packets this module translates, for the bot's subscription.
pub fn packets() -> PacketFilter {
    [LevelSoundEvent::ID, PlaySound::ID, LevelEvent::ID, LevelEventGeneric::ID, SpawnParticleEffect::ID, EntityEvent::ID]
        .into_iter()
        .fold(PacketFilter::none(), PacketFilter::with)
}

#[derive(Default)]
pub struct Effects {
    sent: u64,
    dropped: BTreeMap<Miss, u32>,
}

impl Effects {
    pub fn translate(&mut self, packet: &RawPacket, bot: &Bot, entities: &EntitySync) -> Option<ClientboundGamePacket> {
        let result = match packet.id {
            LevelSoundEvent::ID => {
                let p: LevelSoundEvent = packet.decode().ok()?;
                tracing::trace!(target: "effects", ?p, "level sound");
                sounds::level_sound(bot, entities, &p)
            }
            PlaySound::ID => sounds::named(&packet.decode().ok()?),
            SpawnParticleEffect::ID => particles::named(&packet.decode().ok()?),
            LevelEvent::ID => {
                let p: LevelEvent = packet.decode().ok()?;
                tracing::trace!(target: "effects", ?p, "level event");
                particles::level_event(bot, &p).or_else(|| sounds::level_event(&p))?
            }
            LevelEventGeneric::ID => {
                let p: LevelEventGeneric = packet.decode().ok()?;
                tracing::trace!(target: "effects", ?p, "generic event");
                generic::translate(&p)
            }
            EntityEvent::ID => sounds::hurt(bot, entities, &packet.decode().ok()?)?,
            _ => return None,
        };
        match result {
            Ok(out) => {
                self.sent += 1;
                Some(out)
            }
            Err(miss) => {
                *self.dropped.entry(miss).or_default() += 1;
                None
            }
        }
    }
}

impl Drop for Effects {
    fn drop(&mut self) {
        let dropped: u32 = self.dropped.values().sum();
        tracing::debug!(target: "effects", sent = self.sent, dropped, "effects translated");
        for (miss, count) in &self.dropped {
            tracing::debug!(target: "effects", count, "unmapped: {miss}");
        }
    }
}
