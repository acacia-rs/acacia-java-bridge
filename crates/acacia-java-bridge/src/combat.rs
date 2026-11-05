//! Fighting. Java attack, interact and swing packets become acacia's entity clicks; the hurt and death
//! animations, mob health and other players' swings come back from the bot's state and `Animate` packets.
//! Bedrock has no attack cooldown and sends no sweep; crits arrive as `Animate` actions where the server
//! reports them.

use std::time::{Duration, Instant};

use acacia_bot::{
    Bot,
    proto::{Packet, RawPacket, packets::Animate, packets::AnimateActionId},
    state::{GameState, ITEM_KIND},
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
    s_player_action::Action as PlayerAction,
};
use std::collections::HashMap;

use crate::entities::{EntitySync, PLAYER_ID};

/// The entity event that plays the death animation.
const DEATH_EVENT: u8 = 3;
/// Index of the health field shared by all living entities.
const HEALTH_FIELD: u8 = 9;
/// Java sends a swing with every attack; the click already swung on Bedrock.
const SWING_ECHO: Duration = Duration::from_millis(150);

/// How long after the player's click a hurt counts as the player's hit.
const OWN_HIT_WINDOW: Duration = Duration::from_millis(1000);
/// A hurt with no click is blamed on the nearest entity within this many blocks.
const ATTACKER_RANGE: f32 = 8.0;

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
    last_target: Option<u64>,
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
            // Bedrock uses only the held slot: the client's offhand attempt, made when the main hand passes, is dropped
            ServerboundGamePacket::UseItem(p) => {
                if p.hand == InteractionHand::MainHand {
                    bot.use_item();
                }
            }
            ServerboundGamePacket::PlayerAction(p) if p.action == PlayerAction::ReleaseUseItem => bot.release_item(),
            _ => return false,
        }
        true
    }

    fn click(&mut self, bot: &mut Bot, entities: &EntitySync, id: MinecraftEntityId, attack: bool) {
        let Some(runtime_id) = entities.runtime_id(id) else {
            tracing::debug!(id = id.0, attack, "click on an entity the client was never sent");
            return;
        };
        tracing::debug!(id = id.0, runtime_id, attack, "click from the client");
        self.last_click = Some(Instant::now());
        self.last_target = Some(runtime_id);
        if let Err(e) = bot.click_entity_aimed(runtime_id, attack) {
            tracing::debug!(error = %e, attack, "entity click refused");
        }
    }

    /// Hurt and death animations and mob health, as counts and values that changed since the last poll.
    pub fn poll(&mut self, bot: &Bot, entities: &EntitySync) -> Vec<ClientboundGamePacket> {
        let state = bot.state();
        let mut out = Vec::new();
        let clicked = self.last_target.filter(|_| self.last_click.is_some_and(|t| t.elapsed() < OWN_HIT_WINDOW));
        let own = state.hurts.count(state.player.runtime_entity_id);
        if self.own_hurts.is_some_and(|before| own > before) {
            let yaw = hurt_dir(state, state.player.runtime_entity_id, entities, clicked);
            out.push(hurt(PLAYER_ID, yaw));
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
                out.push(hurt(id, hurt_dir(state, runtime_id, entities, clicked)));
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

/// Java's hurt direction: where the attacker is, relative to the victim's facing. Bedrock names no attacker, so it
/// is the player when the victim was just clicked (`clicked`), else the nearest other entity; 0 if none is near.
fn hurt_dir(state: &GameState, victim: u64, entities: &EntitySync, clicked: Option<u64>) -> f32 {
    let me = state.player.runtime_entity_id;
    let (pos, yaw) = if victim == me {
        (state.player.position.clone(), state.player.yaw)
    } else {
        let Some(e) = state.entities.get(victim) else { return 0.0 };
        (e.feet(), e.yaw)
    };
    let attacker = if clicked == Some(victim) {
        Some(state.player.position.clone())
    } else {
        entities
            .tracked()
            .filter(|(id, _)| *id != victim)
            .filter_map(|(id, _)| state.entities.get(id))
            .filter(|e| e.kind != ITEM_KIND)
            .map(|e| e.feet())
            .chain((victim != me).then(|| state.player.position.clone()))
            .map(|p| ((p.x - pos.x).powi(2) + (p.z - pos.z).powi(2), p))
            .filter(|(d, _)| *d <= ATTACKER_RANGE * ATTACKER_RANGE)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)
    };
    attacker.map_or(0.0, |a| hurt_yaw(a.x - pos.x, a.z - pos.z, yaw))
}

/// Degrees from the victim's facing to the attacker; the entity's yaw 0 faces +z.
fn hurt_yaw(dx: f32, dz: f32, victim_yaw: f32) -> f32 {
    dz.atan2(dx).to_degrees() - victim_yaw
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

fn hurt(id: MinecraftEntityId, yaw: f32) -> ClientboundGamePacket {
    ClientboundGamePacket::HurtAnimation(ClientboundHurtAnimation { id, yaw })
}

fn health_field(id: MinecraftEntityId, health: f32) -> ClientboundGamePacket {
    let item = EntityDataItem { index: HEALTH_FIELD, value: EntityDataValue::Float(health) };
    ClientboundGamePacket::SetEntityData(ClientboundSetEntityData { id, packed_items: EntityMetadataItems(vec![item]) })
}

#[cfg(test)]
mod tests {
    use super::hurt_yaw;

    #[test]
    fn direction_is_relative_to_facing() {
        assert_eq!(hurt_yaw(1.0, 0.0, 0.0), 0.0);
        assert_eq!(hurt_yaw(0.0, 1.0, 0.0), 90.0);
        assert_eq!(hurt_yaw(0.0, 1.0, 90.0), 0.0);
    }
}
