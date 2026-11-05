//! Raw `MobEffect` packets counted per entity and effect. A refresh to identical values leaves acacia's `Effect`
//! unchanged, but the Java client restarts the countdown only when the effect is sent again.

use std::collections::HashMap;

use acacia_bot::proto::{
    Packet, RawPacket,
    packets::{MobEffect, MobEffectEventId},
};

#[derive(Default)]
pub struct Marks(HashMap<(u64, i32), u64>);

impl Marks {
    pub fn observe(&mut self, packet: &RawPacket) {
        if packet.id != MobEffect::ID {
            return;
        }
        let Ok(p) = packet.decode::<MobEffect>() else { return };
        if p.event_id == MobEffectEventId::Remove {
            self.0.remove(&(p.runtime_entity_id, p.effect_id));
        } else {
            *self.0.entry((p.runtime_entity_id, p.effect_id)).or_default() += 1;
        }
    }

    #[cfg(test)]
    pub fn bump(&mut self, runtime_id: u64, effect: i32) {
        *self.0.entry((runtime_id, effect)).or_default() += 1;
    }

    /// How many times the server has set the effect on the entity since it was last absent.
    pub fn get(&self, runtime_id: u64, effect: i32) -> u64 {
        self.0.get(&(runtime_id, effect)).copied().unwrap_or(0)
    }
}
