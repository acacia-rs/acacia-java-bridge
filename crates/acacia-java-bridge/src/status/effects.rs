//! Mob effects of the player: acacia's `PlayerState::effects` diffed into `UpdateMobEffect` / `RemoveMobEffect`
//! (HUD icons and timers), plus the effect particle list the Java client reads from entity data.

use std::{collections::HashMap, str::FromStr, sync::LazyLock};

use acacia_bot::state::Effect;
use acacia_java_proto::{
    VarInt,
    server::play::entities::{
        data::{DataItem, DataValue},
        effects::{EFFECT_AMBIENT, EFFECT_SHOW_ICON, EFFECT_VISIBLE, RemoveMobEffect, UpdateMobEffect},
        particle::{Particle, ParticleOptions},
    },
};
use azalea_core::entity_id::MinecraftEntityId;
use azalea_registry::{Registry, builtin::MobEffect};

use super::marks::Marks;
use crate::{
    entities::{PLAYER_ID, packets},
    java::io::Outgoing,
};

/// `LivingEntity` entity data: the particle list (effect colours) and whether every effect is ambient.
const EFFECT_PARTICLES: u8 = 10;
const EFFECT_AMBIENCE: u8 = 11;

/// Bedrock effect id → Java effect name. Bedrock has no glowing, luck, unluck or dolphin's grace; its fatal poison
/// is shown as poison.
const BEDROCK: [(i32, &str); 37] = [
    (1, "speed"), (2, "slowness"), (3, "haste"), (4, "mining_fatigue"), (5, "strength"), (6, "instant_health"),
    (7, "instant_damage"), (8, "jump_boost"), (9, "nausea"), (10, "regeneration"), (11, "resistance"),
    (12, "fire_resistance"), (13, "water_breathing"), (14, "invisibility"), (15, "blindness"), (16, "night_vision"),
    (17, "hunger"), (18, "weakness"), (19, "poison"), (20, "wither"), (21, "health_boost"), (22, "absorption"),
    (23, "saturation"), (24, "levitation"), (25, "poison"), (26, "conduit_power"), (27, "slow_falling"),
    (28, "bad_omen"), (29, "hero_of_the_village"), (30, "darkness"), (31, "trial_omen"), (32, "wind_charged"),
    (33, "weaving"), (34, "oozing"), (35, "infested"), (36, "raid_omen"), (37, "breath_of_the_nautilus"),
];

/// Java effect name → particle colour, from `tools/gen-status.py`.
static COLORS: LazyLock<HashMap<&'static str, u32>> = LazyLock::new(|| {
    include_str!("../../data/effect_colors.tsv")
        .lines()
        .filter_map(|l| {
            let (name, rgb) = l.split_once('\t')?;
            Some((name, rgb.parse().ok()?))
        })
        .collect()
});

fn java_effect(bedrock: i32) -> Option<(MobEffect, u32)> {
    let name = BEDROCK.iter().find(|(id, _)| *id == bedrock)?.1;
    Some((MobEffect::from_str(&format!("minecraft:{name}")).ok()?, COLORS.get(name).copied().unwrap_or(0xFF_FFFF)))
}

/// What the client was last told about one Java entity, to diff against. Each effect is kept with its `Marks` count.
pub struct EffectSync {
    entity: MinecraftEntityId,
    sent: Vec<(Effect, u64)>,
    particles: Option<(Vec<u32>, bool)>,
}

impl Default for EffectSync {
    fn default() -> Self {
        Self::new(PLAYER_ID)
    }
}

impl EffectSync {
    pub fn new(entity: MinecraftEntityId) -> Self {
        Self { entity, sent: Vec::new(), particles: None }
    }

    /// `effects` are those of the Bedrock entity `runtime_id`.
    pub fn poll<'a>(&mut self, runtime_id: u64, effects: impl IntoIterator<Item = &'a Effect>, marks: &Marks) -> Vec<Outgoing> {
        let now: Vec<(&Effect, u64)> =
            effects.into_iter().filter(|e| java_effect(e.id).is_some()).map(|e| (e, marks.get(runtime_id, e.id))).collect();
        let mut out = Vec::new();
        for (gone, _) in self.sent.iter().filter(|(s, _)| !now.iter().any(|(e, _)| e.id == s.id)) {
            if let Some((effect, _)) = java_effect(gone.id) {
                out.push(RemoveMobEffect { entity: VarInt(self.entity.0), effect: VarInt(effect.to_u32() as i32) }.into());
            }
        }
        for (effect, mark) in now.iter().filter(|(e, m)| !self.sent.iter().any(|(s, sm)| s == *e && sm == m)) {
            tracing::debug!(target: "status", entity = self.entity.0, effect = effect.id, mark, "effect update");
            out.extend(update(self.entity, effect));
        }
        self.sent = now.into_iter().map(|(e, m)| (e.clone(), m)).collect();
        out.extend(self.particle_data());
        out
    }

    /// The colours of the visible effects (Java spawns them around the player) and the ambient flag. Nothing
    /// is sent until an effect exists: a fresh Java entity starts with an empty list.
    fn particle_data(&mut self) -> Vec<Outgoing> {
        let visible: Vec<u32> = self.sent.iter().map(|(e, _)| e).filter(|e| e.particles).filter_map(|e| java_effect(e.id)).map(|(_, rgb)| rgb).collect();
        let ambient = !self.sent.is_empty() && self.sent.iter().all(|(e, _)| e.ambient);
        let state = Some((visible.clone(), ambient));
        if self.particles.is_none() && self.sent.is_empty() || self.particles == state {
            return Vec::new();
        }
        self.particles = state;
        let colours = visible.into_iter().map(entity_effect).collect();
        let items = vec![
            DataItem::new(EFFECT_PARTICLES, DataValue::Particles(colours)),
            DataItem::new(EFFECT_AMBIENCE, DataValue::Boolean(ambient)),
        ];
        packets::data(self.entity, items)
    }
}

fn update(entity: MinecraftEntityId, e: &Effect) -> Option<Outgoing> {
    let (effect, _) = java_effect(e.id)?;
    let flags = if e.ambient { EFFECT_AMBIENT } else { 0 } | if e.particles { EFFECT_VISIBLE } else { 0 } | EFFECT_SHOW_ICON;
    Some(
        UpdateMobEffect {
            entity: VarInt(entity.0),
            effect: VarInt(effect.to_u32() as i32),
            amplifier: VarInt(e.amplifier),
            duration: VarInt(e.duration),
            flags,
        }
        .into(),
    )
}

/// `ColorParticleOption` carries ARGB, opaque here.
fn entity_effect(rgb: u32) -> Particle {
    Particle::of("entity_effect", ParticleOptions::Int((0xFF00_0000 | rgb) as i32)).expect("entity_effect is a particle type")
}

#[cfg(test)]
mod tests {
    use acacia_java_proto::{ids::play::clientbound as id, read_varint};

    use super::*;

    fn frame(out: &Outgoing) -> &[u8] {
        match out {
            Outgoing::Frame(frame) => frame,
            Outgoing::Packet(_) => panic!("not a frame"),
        }
    }

    fn packet_id(out: &Outgoing) -> i32 {
        read_varint(&mut frame(out)).unwrap()
    }

    fn effects(list: &[(i32, i32, bool)]) -> Vec<Effect> {
        list.iter().map(|&(id, amplifier, ambient)| Effect { id, amplifier, duration: 600, tick: 0, ambient, particles: true }).collect()
    }

    fn poll(sync: &mut EffectSync, list: &[(i32, i32, bool)]) -> Vec<Outgoing> {
        sync.poll(0, &effects(list), &Marks::default())
    }

    /// Vanilla 26.3 (javap `ClientboundUpdateMobEffectPacket.write`): entity VarInt, effect registry VarInt,
    /// amplifier VarInt, duration VarInt, flags byte (ambient 1, visible 2, show icon 4, blend 8).
    #[test]
    fn update_layout_is_vanillas() {
        let mut sync = EffectSync::default();
        let out = poll(&mut sync, &[(1, 1, false)]);
        assert_eq!(frame(&out[0]), [0x87, 0x01, 1, 0, 1, 0xD8, 0x04, 0b110]);
    }

    #[test]
    fn diff_updates_removes_and_lists_colours() {
        let mut sync = EffectSync::default();
        assert!(poll(&mut sync, &[]).is_empty(), "a fresh entity needs nothing");
        let out = poll(&mut sync, &[(1, 0, false), (22, 0, true)]);
        assert_eq!(out.len(), 3, "two updates and the particle data");
        assert!(poll(&mut sync, &[(1, 0, false), (22, 0, true)]).is_empty());
        let out = poll(&mut sync, &[(22, 0, true)]);
        assert_eq!(packet_id(&out[0]), id::REMOVE_MOB_EFFECT);
        let out = poll(&mut sync, &[]);
        assert_eq!(out.len(), 2, "removal and the emptied particle list");
    }

    #[test]
    fn a_refresh_to_identical_values_is_resent_once_the_server_sets_it_again() {
        let mut sync = EffectSync::new(MinecraftEntityId(9));
        let mut marks = Marks::default();
        let list = effects(&[(1, 0, false)]);
        assert_eq!(sync.poll(0, &list, &marks).len(), 2, "update and particle data");
        assert!(sync.poll(0, &list, &marks).is_empty());
        marks.bump(0, 1);
        let out = sync.poll(0, &list, &marks);
        assert_eq!(out.len(), 1);
        assert_eq!((packet_id(&out[0]), frame(&out[0])[2]), (id::UPDATE_MOB_EFFECT, 9));
    }

    /// Against the azalea packets this module sent before: the whole frame, id included.
    #[test]
    fn frames_are_unchanged_from_azalea() {
        use azalea_buf::{AzBuf, AzBufVar};
        use azalea_protocol::packets::{
            ProtocolPacket,
            game::{
                ClientboundGamePacket, c_remove_mob_effect::ClientboundRemoveMobEffect, c_update_mob_effect::ClientboundUpdateMobEffect,
            },
        };

        let azalea = |packet: ClientboundGamePacket| {
            let mut out = Vec::new();
            packet.id().azalea_write_var(&mut out).unwrap();
            packet.write(&mut out).unwrap();
            out
        };
        let mut sync = EffectSync::default();
        let out = poll(&mut sync, &[(1, 1, false), (22, 0, true), (11, 300, false)]);
        for (i, (java, amplifier, ambient)) in [(MobEffect::Speed, 1u32, false), (MobEffect::Absorption, 0, true), (MobEffect::Resistance, 300, false)].into_iter().enumerate() {
            let mut wire = Vec::new();
            amplifier.azalea_write_var(&mut wire).unwrap();
            600u32.azalea_write_var(&mut wire).unwrap();
            wire.push(u8::from(ambient) | 2 | 4);
            let data = azalea_entity::MobEffectData::azalea_read(&mut std::io::Cursor::new(&wire[..])).unwrap();
            let old = azalea(ClientboundGamePacket::UpdateMobEffect(ClientboundUpdateMobEffect { entity_id: PLAYER_ID, mob_effect: java, data }));
            assert_eq!(frame(&out[i]), old, "{java:?}");
        }
        let gone = poll(&mut sync, &[]);
        let old = azalea(ClientboundGamePacket::RemoveMobEffect(ClientboundRemoveMobEffect { entity_id: PLAYER_ID, effect: MobEffect::Speed }));
        assert_eq!(frame(&gone[0]), old);
    }

    #[test]
    fn particle_colour_has_an_opaque_alpha() {
        assert_eq!(entity_effect(0x33EBFF).options, ParticleOptions::Int(0xFF33_EBFFu32 as i32));
    }

    #[test]
    fn every_bedrock_effect_has_a_java_effect() {
        for (id, _) in BEDROCK {
            assert!(java_effect(id).is_some(), "{id}");
        }
    }
}
