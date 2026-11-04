//! Fighting. Java attack, interact and swing packets become acacia's entity clicks; the hurt and death
//! animations, mob health and other players' swings come back from the bot's state and `Animate` packets.
//! Bedrock has no attack cooldown and sends no sweep; crits arrive as `Animate` actions where the server
//! reports them.

use std::time::{Duration, Instant};

use acacia_bot::{
    Bot,
    proto::{Packet, RawPacket, packets::Animate, packets::AnimateActionId},
};
use azalea_core::entity_id::MinecraftEntityId;
use azalea_entity::{EntityDataItem, EntityDataValue, EntityMetadataItems};
use azalea_protocol::packets::game::{
    ClientboundGamePacket, ServerboundGamePacket,
    c_animate::{AnimationAction, ClientboundAnimate},
    c_entity_event::ClientboundEntityEvent,
    c_hurt_animation::ClientboundHurtAnimation,
    c_set_entity_data::ClientboundSetEntityData,
    s_interact::InteractionHand,
};
use std::collections::HashMap;

use crate::entities::{EntitySync, PLAYER_ID};

/// The entity event that plays the death animation.
const DEATH_EVENT: u8 = 3;
/// Index of the health field shared by all living entities.
const HEALTH_FIELD: u8 = 9;
/// Java sends a swing with every attack; the click already swung on Bedrock.
const SWING_ECHO: Duration = Duration::from_millis(150);

#[derive(Default)]
struct Seen {
    hurts: u32,
    dying: bool,
    health: Option<f32>,
}

#[derive(Default)]
pub struct CombatSync {
    seen: HashMap<u64, Seen>,
    own_hurts: Option<u32>,
    last_click: Option<Instant>,
}

impl CombatSync {
    /// Whether `packet` was a combat packet, acted on.
    pub fn inbound(&mut self, packet: &ServerboundGamePacket, bot: &mut Bot, entities: &EntitySync) -> bool {
        match packet {
            ServerboundGamePacket::Attack(p) => self.click(bot, entities, p.entity_id, true),
            ServerboundGamePacket::Interact(p) => {
                if p.hand == InteractionHand::MainHand {
                    self.click(bot, entities, p.entity_id, false);
                }
            }
            ServerboundGamePacket::Punch(_) => {
                if !self.last_click.is_some_and(|t| t.elapsed() < SWING_ECHO) {
                    bot.swing();
                }
            }
            _ => return false,
        }
        true
    }

    fn click(&mut self, bot: &mut Bot, entities: &EntitySync, id: MinecraftEntityId, attack: bool) {
        let Some(runtime_id) = entities.runtime_id(id) else { return };
        self.last_click = Some(Instant::now());
        if let Err(e) = bot.click_entity_aimed(runtime_id, attack) {
            tracing::debug!(error = %e, attack, "entity click refused");
        }
    }

    /// Hurt and death animations and mob health, as counts and values that changed since the last poll.
    pub fn poll(&mut self, bot: &Bot, entities: &EntitySync) -> Vec<ClientboundGamePacket> {
        let state = bot.state();
        let mut out = Vec::new();
        let own = state.hurts.count(state.player.runtime_entity_id);
        if self.own_hurts.is_some_and(|before| own > before) {
            out.push(hurt(PLAYER_ID));
        }
        self.own_hurts = Some(own);
        for (runtime_id, id) in entities.tracked() {
            let first = !self.seen.contains_key(&runtime_id);
            let seen = self.seen.entry(runtime_id).or_default();
            let hurts = state.hurts.count(runtime_id);
            if first {
                seen.hurts = hurts;
            }
            if hurts > seen.hurts {
                seen.hurts = hurts;
                out.push(hurt(id));
            }
            if let Some(health) = state.entities.get(runtime_id).and_then(|e| e.health()) {
                if seen.health != Some(health) {
                    seen.health = Some(health);
                    out.push(health_field(id, health));
                }
            }
            let dying = state.hurts.dying(runtime_id);
            if dying && !seen.dying {
                out.push(ClientboundGamePacket::EntityEvent(ClientboundEntityEvent { entity_id: id, event_id: DEATH_EVENT }));
            }
            seen.dying = dying;
        }
        self.seen.retain(|runtime_id, _| entities.java_id(*runtime_id).is_some());
        out
    }
}

/// Another player's swing or crit.
pub fn animate(packet: &RawPacket, bot: &Bot, entities: &EntitySync) -> Option<ClientboundGamePacket> {
    if packet.id != Animate::ID {
        return None;
    }
    let a = packet.decode::<Animate>().ok()?;
    if a.runtime_entity_id == bot.state().player.runtime_entity_id {
        return None;
    }
    let action = match a.action_id {
        AnimateActionId::SwingArm => AnimationAction::SwingMainHand,
        AnimateActionId::CriticalHit => AnimationAction::CriticalHit,
        AnimateActionId::MagicCriticalHit => AnimationAction::MagicCriticalHit,
        AnimateActionId::WakeUp => AnimationAction::WakeUp,
        _ => return None,
    };
    let id = entities.java_id(a.runtime_entity_id)?;
    Some(ClientboundGamePacket::Animate(ClientboundAnimate { id, action }))
}

fn hurt(id: MinecraftEntityId) -> ClientboundGamePacket {
    ClientboundGamePacket::HurtAnimation(ClientboundHurtAnimation { id, yaw: 0.0 })
}

fn health_field(id: MinecraftEntityId, health: f32) -> ClientboundGamePacket {
    let item = EntityDataItem { index: HEALTH_FIELD, value: EntityDataValue::Float(health) };
    ClientboundGamePacket::SetEntityData(ClientboundSetEntityData { id, packed_items: EntityMetadataItems(vec![item]) })
}
