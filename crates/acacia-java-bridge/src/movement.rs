//! Java movement → acacia's Bedrock physics. The Java client's keys and look drive `bot.controls()`; acacia
//! simulates and sends `PlayerAuthInput`. The client predicts on its own and is teleported back only when it
//! drifts from where acacia has the player.

use acacia_bot::{
    Bot,
    proto::{Packet, RawPacket, packets::SetEntityMotion as BedrockMotion},
};
use acacia_java_proto::{
    VarInt,
    entity::LpVec3,
    packets::{COMMAND_START_FALL_FLYING, COMMAND_START_SPRINTING, COMMAND_STOP_SPRINTING},
    server::play::{
        chunks::world::{PlayerPosition, PositionMoveRotation},
        entities::movement::SetEntityMotion,
    },
};
use azalea_core::position::Vec3;
use azalea_entity::LookDirection;

use crate::{
    drift::{DRIFT, Drift},
    entities::PLAYER_ID,
    java::{
        control_in::{Control, Keys, flying},
        io::Outgoing,
    },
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

    pub fn inbound(&mut self, packet: &Control, bot: &mut Bot) {
        // a seated client sends rotation only; its position is the vehicle's (`ride`)
        let accepted = match packet {
            Control::Teleported(p) => {
                if self.awaiting == Some(p.id.0 as u32) {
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
            Control::Input(p) => {
                let keys = Keys::new(p);
                controls.forward = axis(keys.forward(), keys.backward());
                controls.strafe = axis(keys.left(), keys.right());
                controls.jump = keys.jump();
                controls.sneak = keys.shift();
            }
            Control::Command(p) => match p.action.0 {
                COMMAND_START_SPRINTING => controls.sprint = true,
                COMMAND_STOP_SPRINTING => controls.sprint = false,
                // acacia opens the elytra only airborne with one worn, and clears the flag itself when it does not
                COMMAND_START_FALL_FLYING => {
                    controls.glide = true;
                    tracing::debug!(client = ?self.client.map(|c| c.y), "client starts gliding");
                }
                _ => {}
            },
            Control::Abilities(p) => controls.fly = flying(p),
            Control::Rot(p) => look(controls, p.y_rot, p.x_rot),
            Control::PosRot(p) => {
                look(controls, p.y_rot, p.x_rot);
                self.client = Some(Vec3 { x: p.x, y: p.y, z: p.z }).filter(|_| accepted);
            }
            Control::Pos(p) => self.client = Some(Vec3 { x: p.x, y: p.y, z: p.z }).filter(|_| accepted),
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
pub fn knockback(packet: &RawPacket, bot: &Bot) -> Option<Outgoing> {
    if packet.id != BedrockMotion::ID {
        return None;
    }
    let m = packet.decode::<BedrockMotion>().ok()?;
    if m.runtime_entity_id != bot.state().player.runtime_entity_id {
        return None;
    }
    let [x, y, z] = [m.velocity.x, m.velocity.y, m.velocity.z].map(f64::from);
    Some(SetEntityMotion { entity: VarInt(PLAYER_ID.0), movement: LpVec3([x, y, z]) }.into())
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

fn look(controls: &mut acacia_bot::movement::Controls, y_rot: f32, x_rot: f32) {
    let dir = LookDirection::new(y_rot, x_rot);
    (controls.yaw, controls.pitch) = (dir.y_rot(), dir.x_rot());
}
