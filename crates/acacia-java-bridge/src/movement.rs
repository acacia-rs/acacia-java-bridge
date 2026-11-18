//! Java movement → acacia's Bedrock physics. The Java client's keys and look drive `bot.controls()`; acacia
//! simulates and sends `PlayerAuthInput`. The client predicts on its own and is teleported back only when it
//! drifts from where acacia has the player.

use acacia_bot::{
    Bot,
    proto::{Packet, RawPacket, packets::SetEntityMotion},
};
use acacia_java_proto::{VarInt, server::play::chunks::world::{PlayerPosition, PositionMoveRotation}};
use azalea_core::position::Vec3;
use azalea_entity::LookDirection;
use azalea_protocol::packets::{
    ProtocolPacket,
    game::{
        ClientboundGamePacket, ServerboundGamePacket, c_set_entity_motion::ClientboundSetEntityMotion,
        s_player_command::Action,
    },
};

use crate::{
    drift::{DRIFT, Drift},
    entities::PLAYER_ID,
};

pub struct MovementSync {
    next_teleport: u32,
    /// A teleport the client hasn't accepted yet: its moves until then predate it.
    awaiting: Option<u32>,
    client: Option<Vec3>,
    drift: Drift,
}

impl MovementSync {
    pub fn new() -> Self {
        Self { next_teleport: 1, awaiting: None, client: None, drift: Drift::default() }
    }

    /// Puts the client where acacia has the player, facing its way.
    pub fn teleport(&mut self, bot: &Bot) -> PlayerPosition {
        let me = &bot.state().player;
        let id = self.next_teleport;
        self.next_teleport += 1;
        self.awaiting = Some(id);
        let (pos, look) = (simulated(bot), LookDirection::new(me.yaw, me.pitch));
        // a client teleported at rest in the air starts its fall or glide over and lags acacia from then on
        let delta = if airborne(bot) { self.drift.velocity() } else { Vec3::ZERO };
        PlayerPosition {
            id: VarInt(id as i32),
            change: PositionMoveRotation {
                x: pos.x,
                y: pos.y,
                z: pos.z,
                delta_x: delta.x,
                delta_y: delta.y,
                delta_z: delta.z,
                y_rot: look.y_rot(),
                x_rot: look.x_rot(),
            },
            relatives: 0,
        }
    }

    pub fn inbound(&mut self, packet: &ServerboundGamePacket, bot: &mut Bot) {
        // a seated client sends rotation only; its position is the vehicle's (`ride`)
        let accepted = match packet {
            ServerboundGamePacket::AcceptTeleportation(p) => {
                if self.awaiting == Some(p.id) {
                    self.awaiting = None;
                }
                return;
            }
            _ => self.awaiting.is_none() && bot.vehicle().is_none(),
        };
        let Some(controls) = bot.controls() else {
            tracing::debug!(packet = packet.name(), "no physics yet: input dropped");
            return;
        };
        match packet {
            ServerboundGamePacket::PlayerInput(p) => {
                controls.forward = axis(p.forward, p.backward);
                controls.strafe = axis(p.left, p.right);
                controls.jump = p.jump;
                controls.sneak = p.shift;
            }
            ServerboundGamePacket::PlayerCommand(p) => match p.action {
                Action::StartSprinting => controls.sprint = true,
                Action::StopSprinting => controls.sprint = false,
                // acacia opens the elytra only airborne with one worn, and clears the flag itself when it does not
                Action::StartFallFlying => {
                    controls.glide = true;
                    tracing::debug!(client = ?self.client.map(|c| c.y), "client starts gliding");
                }
                _ => {}
            },
            ServerboundGamePacket::PlayerAbilities(p) => controls.fly = p.is_flying,
            ServerboundGamePacket::MovePlayerRot(p) => look(controls, &p.look_direction),
            ServerboundGamePacket::MovePlayerPosRot(p) => {
                look(controls, &p.look_direction);
                self.client = Some(p.pos).filter(|_| accepted);
            }
            ServerboundGamePacket::MovePlayerPos(p) => self.client = Some(p.pos).filter(|_| accepted),
            _ => {}
        }
    }

    /// A correction when the client has wandered off acacia's simulation. Nothing while seated: the vehicle's
    /// position is `ride`'s to compare, and the player's own is not sent.
    pub fn poll(&mut self, bot: &Bot) -> Option<PlayerPosition> {
        let simulated = simulated(bot);
        self.drift.simulated(simulated);
        if bot.vehicle().is_some() {
            (self.client, self.awaiting) = (None, None);
            self.drift.forget_client();
            return None;
        }
        tracing::trace!(client = ?self.client.map(|c| (c.y, c.z)), simulated = ?(simulated.y, simulated.z), controls = ?bot.bedrock().and_then(|b| b.movement()).map(|m| m.controls), awaiting = self.awaiting, "movement");
        let client = self.client.filter(|_| self.awaiting.is_none())?;
        let limit = if bot.is_gliding() { self.drift.limit() } else { DRIFT };
        let (err, correct) = self.drift.check_within(client, simulated, limit);
        tracing::trace!(err, raw = client.distance_to(simulated), "movement error");
        if !correct {
            return None;
        }
        tracing::debug!(?client, ?simulated, "correcting drift");
        self.client = None;
        Some(self.teleport(bot))
    }
}

/// The server pushing the player (hits, explosions, wind charges): acacia applies it to its own physics; the
/// Java client predicts the same push instead of waiting for a drift correction.
pub fn knockback(packet: &RawPacket, bot: &Bot) -> Option<ClientboundGamePacket> {
    if packet.id != SetEntityMotion::ID {
        return None;
    }
    let m = packet.decode::<SetEntityMotion>().ok()?;
    if m.runtime_entity_id != bot.state().player.runtime_entity_id {
        return None;
    }
    let delta = Vec3 { x: m.velocity.x.into(), y: m.velocity.y.into(), z: m.velocity.z.into() };
    Some(ClientboundGamePacket::SetEntityMotion(ClientboundSetEntityMotion { id: PLAYER_ID, delta: delta.into() }))
}

fn simulated(bot: &Bot) -> Vec3 {
    let p = bot.bedrock().and_then(|b| b.movement()).and_then(|m| m.position());
    let [x, y, z] = p.map_or_else(|| { let p = &bot.state().player.position; [p.x, p.y, p.z] }, |p| [p[0], p[1], p[2]]);
    Vec3 { x: x.into(), y: y.into(), z: z.into() }
}

fn airborne(bot: &Bot) -> bool {
    bot.is_gliding() || bot.bedrock().and_then(|b| b.movement()).is_some_and(|m| !m.on_ground())
}

fn axis(positive: bool, negative: bool) -> f32 {
    positive as i8 as f32 - negative as i8 as f32
}

fn look(controls: &mut acacia_bot::movement::Controls, dir: &LookDirection) {
    (controls.yaw, controls.pitch) = (dir.y_rot(), dir.x_rot());
}
