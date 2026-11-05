//! Riding. Bedrock links riders to vehicles (`SetEntityLink`, kept by acacia); Java wants `SetPassengers`.
//! Mounting is the ordinary entity click (`combat.rs`), dismounting is the client's shift key. While the player
//! drives a vehicle the Java client predicts it and reports `MoveVehicle`; acacia simulates boats and horses
//! from the same keys (`Bot::drive_boat`, `drive_horse`), so the two are compared like the player's own
//! position and the client corrected with `MoveVehicle` when they part. A vehicle the client does not drive
//! (minecarts, pigs) is streamed as any entity. See docs/DESIGN.md, Riding.

mod passengers;

use std::time::{Duration, Instant};

use acacia_bot::{Bot, proto::{RawPacket, types::Vec3f}};
use azalea_core::position::Vec3;
use azalea_entity::LookDirection;
use azalea_protocol::packets::game::{
    ClientboundGamePacket, ServerboundGamePacket, c_move_vehicle::ClientboundMoveVehicle,
};

use crate::{
    drift::Drift,
    entities::{EntitySync, java_feet, java_yaw},
};

/// A `MoveVehicle` this recent means the client is driving the vehicle (it sends one every tick).
const DRIVING: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct RideSync {
    sent: passengers::Lists,
    seats: passengers::Seats,
    /// The client's latest `MoveVehicle` position and when it arrived.
    client: Option<(Instant, Vec3)>,
    driving: Option<u64>,
    drift: Drift,
    shift: bool,
    /// The forward key is held for the Java client (see `steer`).
    forced: bool,
}

impl RideSync {
    /// Whether `packet` asks to leave the vehicle (shift pressed while seated). Also notes `MoveVehicle`.
    pub fn inbound(&mut self, packet: &ServerboundGamePacket, bot: &Bot) -> bool {
        match packet {
            ServerboundGamePacket::MoveVehicle(p) => self.client = Some((Instant::now(), p.pos)),
            ServerboundGamePacket::PlayerInput(p) => {
                let pressed = p.shift && !self.shift;
                self.shift = p.shift;
                return pressed && bot.vehicle().is_some();
            }
            _ => {}
        }
        false
    }

    /// Keeps the order riders boarded in.
    pub fn observe(&mut self, packet: &RawPacket) {
        self.seats.observe(packet);
    }

    /// Java moves a pig or strider that its rider steers (carrot or fungus held, so the client sends `MoveVehicle`)
    /// forward all the time (`getRiddenInput`); Bedrock only on the forward key. Holds the key for the client, or the
    /// vehicle would be corrected back until the rider pressed it.
    pub fn steer(&mut self, bot: &mut Bot) {
        let steered = bot.vehicle().is_some_and(|v| v.driver && matches!(v.kind.as_deref(), Some("minecraft:pig" | "minecraft:strider")));
        let forced = steered && self.driven();
        if let Some(controls) = bot.controls().filter(|_| forced || self.forced) {
            controls.forward = f32::from(forced);
        }
        self.forced = forced;
    }

    /// `SetPassengers` for changed seats, then a `MoveVehicle` if the client's driven vehicle drifted. Run after
    /// the entity poll, so the entities exist on the client. Tells `entities` which positions the client owns.
    pub fn poll(&mut self, bot: &Bot, entities: &mut EntitySync) -> Vec<ClientboundGamePacket> {
        let mut out = passengers::changes(&mut self.sent, passengers::current(bot, entities, &self.seats), entities);
        let driving = bot.vehicle().filter(|v| v.driver).and_then(|v| v.runtime_id);
        if driving != self.driving {
            (self.driving, self.client) = (driving, None);
            self.drift = Drift::default();
        }
        let mut held = passengers::riders(bot, entities);
        if let Some(correction) = driving.and_then(|id| self.compare(bot, id)) {
            out.push(correction);
        }
        if self.driven() {
            held.extend(driving);
        }
        entities.hold_positions(held);
        out
    }

    fn driven(&self) -> bool {
        self.client.is_some_and(|(at, _)| at.elapsed() < DRIVING)
    }

    fn compare(&mut self, bot: &Bot, runtime_id: u64) -> Option<ClientboundGamePacket> {
        let e = bot.state().entities.get(runtime_id)?;
        let simulated = java_vec(&java_feet(e));
        self.drift.simulated(simulated);
        let (_, client) = self.client.filter(|(at, _)| at.elapsed() < DRIVING)?;
        let (err, correct) = self.drift.check(client, simulated);
        tracing::trace!(err, ?client, ?simulated, yaw = e.yaw, "vehicle error");
        if !correct {
            return None;
        }
        tracing::debug!(?client, ?simulated, "correcting the vehicle");
        self.client = None;
        Some(ClientboundGamePacket::MoveVehicle(ClientboundMoveVehicle { pos: simulated, look_direction: LookDirection::new(java_yaw(e), e.pitch) }))
    }
}

/// Where the player is: the seat while riding (acacia's own position stays where the ride began), else the player.
pub fn position(bot: &Bot) -> Vec3f {
    bot.seat_eye().map_or_else(|| bot.state().player.position.clone(), |[x, y, z]| Vec3f { x, y, z })
}

fn java_vec(v: &Vec3f) -> Vec3 {
    Vec3 { x: v.x.into(), y: v.y.into(), z: v.z.into() }
}
