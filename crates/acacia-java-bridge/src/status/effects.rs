//! Mob effects of the player: acacia's `PlayerState::effects` diffed into `UpdateMobEffect` / `RemoveMobEffect`
//! (HUD icons and timers), plus the effect particle list the Java client reads from entity data.

use std::{collections::HashMap, io::Cursor, str::FromStr, sync::LazyLock};

use acacia_bot::state::Effect;
use azalea_buf::{AzBuf, AzBufVar};
use azalea_core::{color::RgbColor, entity_id::MinecraftEntityId};
use azalea_entity::{EntityDataItem, EntityDataValue, EntityMetadataItems, MobEffectData, particle::{ColorParticle, Particle}};
use azalea_protocol::packets::game::{
    ClientboundGamePacket, c_remove_mob_effect::ClientboundRemoveMobEffect, c_set_entity_data::ClientboundSetEntityData,
    c_update_mob_effect::ClientboundUpdateMobEffect,
};
use azalea_registry::builtin::MobEffect;

use super::marks::Marks;
use crate::entities::PLAYER_ID;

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
    pub fn poll<'a>(&mut self, runtime_id: u64, effects: impl IntoIterator<Item = &'a Effect>, marks: &Marks) -> Vec<ClientboundGamePacket> {
        let now: Vec<(&Effect, u64)> =
            effects.into_iter().filter(|e| java_effect(e.id).is_some()).map(|e| (e, marks.get(runtime_id, e.id))).collect();
        let mut out = Vec::new();
        for (gone, _) in self.sent.iter().filter(|(s, _)| !now.iter().any(|(e, _)| e.id == s.id)) {
            if let Some((effect, _)) = java_effect(gone.id) {
                out.push(ClientboundGamePacket::RemoveMobEffect(ClientboundRemoveMobEffect { entity_id: self.entity, effect }));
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
    fn particle_data(&mut self) -> Option<ClientboundGamePacket> {
        let visible: Vec<u32> = self.sent.iter().map(|(e, _)| e).filter(|e| e.particles).filter_map(|e| java_effect(e.id)).map(|(_, rgb)| rgb).collect();
        let ambient = !self.sent.is_empty() && self.sent.iter().all(|(e, _)| e.ambient);
        let state = Some((visible.clone(), ambient));
        if self.particles.is_none() && self.sent.is_empty() || self.particles == state {
            return None;
        }
        self.particles = state;
        let colours = visible.into_iter().map(|rgb| Particle::EntityEffect(ColorParticle { color: argb(rgb) })).collect();
        let items = vec![
            EntityDataItem { index: EFFECT_PARTICLES, value: EntityDataValue::Particles(colours) },
            EntityDataItem { index: EFFECT_AMBIENCE, value: EntityDataValue::Boolean(ambient) },
        ];
        Some(ClientboundGamePacket::SetEntityData(ClientboundSetEntityData { id: self.entity, packed_items: EntityMetadataItems(items) }))
    }
}

fn update(entity_id: MinecraftEntityId, e: &Effect) -> Option<ClientboundGamePacket> {
    let (mob_effect, _) = java_effect(e.id)?;
    let data = effect_data(e);
    Some(ClientboundGamePacket::UpdateMobEffect(ClientboundUpdateMobEffect { entity_id, mob_effect, data }))
}

/// `MobEffectInstance` flags: ambient 1, visible 2, show icon 4, blend 8. azalea's flags type is private, so the
/// data is read from its wire form.
fn effect_data(e: &Effect) -> MobEffectData {
    let mut wire = Vec::new();
    (e.amplifier as u32).azalea_write_var(&mut wire).expect("a vec");
    (e.duration as u32).azalea_write_var(&mut wire).expect("a vec");
    wire.push(u8::from(e.ambient) | u8::from(e.particles) << 1 | 4);
    MobEffectData::azalea_read(&mut Cursor::new(&wire[..])).expect("amplifier, duration and a flags byte")
}

/// `ColorParticleOption` carries ARGB; `RgbColor::new` has no alpha byte, so it is read from the wire form.
fn argb(rgb: u32) -> RgbColor {
    let [_, r, g, b] = rgb.to_be_bytes();
    RgbColor::azalea_read(&mut Cursor::new(&[0xFF, r, g, b][..])).expect("four bytes")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(p: ClientboundGamePacket) -> Vec<u8> {
        let mut buf = Vec::new();
        match p {
            ClientboundGamePacket::UpdateMobEffect(p) => p.azalea_write(&mut buf).unwrap(),
            ClientboundGamePacket::RemoveMobEffect(p) => p.azalea_write(&mut buf).unwrap(),
            ClientboundGamePacket::SetEntityData(p) => p.azalea_write(&mut buf).unwrap(),
            _ => unreachable!(),
        }
        buf
    }

    fn effects(list: &[(i32, i32, bool)]) -> Vec<Effect> {
        list.iter().map(|&(id, amplifier, ambient)| Effect { id, amplifier, duration: 600, tick: 0, ambient, particles: true }).collect()
    }

    fn poll(sync: &mut EffectSync, list: &[(i32, i32, bool)]) -> Vec<ClientboundGamePacket> {
        sync.poll(0, &effects(list), &Marks::default())
    }

    /// Vanilla 26.3 (javap `ClientboundUpdateMobEffectPacket.write`): entity VarInt, effect registry VarInt,
    /// amplifier VarInt, duration VarInt, flags byte (ambient 1, visible 2, show icon 4, blend 8).
    #[test]
    fn update_layout_is_vanillas() {
        let mut sync = EffectSync::default();
        let out = poll(&mut sync, &[(1, 1, false)]);
        assert_eq!(bytes(out[0].clone()), [1, 0, 1, 0xD8, 0x04, 0b110]);
    }

    #[test]
    fn diff_updates_removes_and_lists_colours() {
        let mut sync = EffectSync::default();
        assert!(poll(&mut sync, &[]).is_empty(), "a fresh entity needs nothing");
        let out = poll(&mut sync, &[(1, 0, false), (22, 0, true)]);
        assert_eq!(out.len(), 3, "two updates and the particle data");
        assert!(poll(&mut sync, &[(1, 0, false), (22, 0, true)]).is_empty());
        let out = poll(&mut sync, &[(22, 0, true)]);
        assert!(matches!(out[0], ClientboundGamePacket::RemoveMobEffect(_)));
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
        assert!(matches!(&out[..], [ClientboundGamePacket::UpdateMobEffect(p)] if p.entity_id.0 == 9));
    }

    #[test]
    fn particle_colour_has_an_opaque_alpha() {
        let colour = argb(0x33EBFF);
        let mut buf = Vec::new();
        colour.azalea_write(&mut buf).unwrap();
        assert_eq!(buf, [0xFF, 0x33, 0xEB, 0xFF]);
    }

    #[test]
    fn every_bedrock_effect_has_a_java_effect() {
        for (id, _) in BEDROCK {
            assert!(java_effect(id).is_some(), "{id}");
        }
    }
}
