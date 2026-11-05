//! Java movement → acacia's Bedrock physics. The Java client's keys and look drive `bot.controls()`; acacia
//! simulates and sends `PlayerAuthInput`. The client predicts on its own and is teleported back only when it
//! drifts from where acacia has the player.

use std::collections::VecDeque;

use acacia_bot::{
    Bot,
    proto::{Packet, RawPacket, packets::SetEntityMotion},
};
use azalea_core::position::Vec3;
use azalea_entity::LookDirection;
use azalea_protocol::{
    common::movements::{PositionMoveRotation, RelativeMovements},
    packets::{
        ProtocolPacket,
        game::{
            ClientboundGamePacket, ServerboundGamePacket, c_player_position::ClientboundPlayerPosition,
            c_set_entity_motion::ClientboundSetEntityMotion, s_player_command::Action,
        },
    },
};

use crate::entities::PLAYER_ID;

/// Blocks between the client and every recent simulated position before it is corrected. Java and Bedrock
/// physics differ in small ways (jump arcs, step-ups); only real disagreement should snap the player.
const DRIFT: f64 = 0.6;
/// Jump arcs and surface bobbing have a different phase in Java and Bedrock (1 block apart is normal), so
/// height counts for less than distance along the ground.
const VERTICAL_WEIGHT: f64 = 0.3;
/// Polls of positions kept on each side (1 s): acacia applies an input after the client predicts it (300 ms
/// seen on a loaded box), so either can be ahead along the same path. A real desync is far from all of them.
const HISTORY: usize = 20;
/// Polls in a row the two must disagree before a correction.
const SUSTAIN: u32 = 3;

pub struct MovementSync {
    next_teleport: u32,
    /// A teleport the client hasn't accepted yet: its moves until then predate it.
    awaiting: Option<u32>,
    client: Option<Vec3>,
    recent_client: VecDeque<Vec3>,
    recent_simulated: VecDeque<Vec3>,
    drifting: u32,
}

impl MovementSync {
    pub fn new() -> Self {
        Self {
            next_teleport: 1,
            awaiting: None,
            client: None,
            recent_client: VecDeque::new(),
            recent_simulated: VecDeque::new(),
            drifting: 0,
        }
    }

    /// Puts the client where acacia has the player, facing its way.
    pub fn teleport(&mut self, bot: &Bot) -> ClientboundGamePacket {
        let me = &bot.state().player;
        let id = self.next_teleport;
        self.next_teleport += 1;
        self.awaiting = Some(id);
        ClientboundGamePacket::PlayerPosition(ClientboundPlayerPosition {
            id,
            change: PositionMoveRotation { pos: simulated(bot), delta: Vec3::ZERO, look_direction: LookDirection::new(me.yaw, me.pitch) },
            relative: RelativeMovements::all_absolute(),
        })
    }

    pub fn inbound(&mut self, packet: &ServerboundGamePacket, bot: &mut Bot) {
        let accepted = match packet {
            ServerboundGamePacket::AcceptTeleportation(p) => {
                if self.awaiting == Some(p.id) {
                    self.awaiting = None;
                }
                return;
            }
            _ => self.awaiting.is_none(),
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

    /// A correction when the client has wandered off acacia's simulation.
    pub fn poll(&mut self, bot: &Bot) -> Option<ClientboundGamePacket> {
        let simulated = simulated(bot);
        push(&mut self.recent_simulated, simulated);
        tracing::trace!(client = ?self.client.map(|c| (c.y, c.z)), simulated = ?(simulated.y, simulated.z), controls = ?bot.movement().map(|m| m.controls), awaiting = self.awaiting, "movement");
        let client = self.client.filter(|_| self.awaiting.is_none())?;
        push(&mut self.recent_client, client);
        let gap = |p: Vec3, recent: &VecDeque<Vec3>| recent.iter().map(|q| separation(*q, p)).fold(f64::MAX, f64::min);
        let err = gap(client, &self.recent_simulated).min(gap(simulated, &self.recent_client));
        tracing::trace!(err, raw = client.distance_to(simulated), "movement error");
        if err <= DRIFT {
            self.drifting = 0;
            return None;
        }
        self.drifting += 1;
        if self.drifting < SUSTAIN {
            return None;
        }
        tracing::debug!(?client, ?simulated, "correcting drift");
        (self.client, self.drifting) = (None, 0);
        self.recent_client.clear();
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
    let p = bot.movement().and_then(|m| m.position());
    let [x, y, z] = p.map_or_else(|| { let p = &bot.state().player.position; [p.x, p.y, p.z] }, |p| [p[0], p[1], p[2]]);
    Vec3 { x: x.into(), y: y.into(), z: z.into() }
}

/// Distance with the vertical part scaled by `VERTICAL_WEIGHT`.
fn separation(a: Vec3, b: Vec3) -> f64 {
    (a.x - b.x).hypot(a.z - b.z).hypot((a.y - b.y) * VERTICAL_WEIGHT)
}

fn push(recent: &mut VecDeque<Vec3>, p: Vec3) {
    if recent.len() == HISTORY {
        recent.pop_front();
    }
    recent.push_back(p);
}

fn axis(positive: bool, negative: bool) -> f32 {
    positive as i8 as f32 - negative as i8 as f32
}

fn look(controls: &mut acacia_bot::movement::Controls, dir: &LookDirection) {
    (controls.yaw, controls.pitch) = (dir.y_rot(), dir.x_rot());
}
