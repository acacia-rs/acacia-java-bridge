//! Riding. Bedrock links riders to vehicles (`SetEntityLink`, kept by acacia); Java wants `SetPassengers`.
//! Mounting is the ordinary entity click (`combat.rs`), dismounting is the client's shift key. While the player
//! drives a vehicle the Java client predicts it and reports `MoveVehicle`; acacia simulates boats and horses
//! from the same keys (`Bot::drive_boat`, `drive_horse`), so the two are compared like the player's own
//! position and the client corrected with `MoveVehicle` when they part. A vehicle the client does not drive
//! (minecarts, pigs) is streamed as any entity. See docs/DESIGN.md, Riding.

mod dash;
mod mounts;
mod pace;
mod passengers;

use std::time::{Duration, Instant};

use acacia_bot::{Bot, proto::{RawPacket, types::Vec3f}};
use acacia_java_proto::{
    ids::play::clientbound as id,
    packets::{COMMAND_START_RIDING_JUMP, VehiclePose},
};
use azalea_core::position::Vec3;
use azalea_entity::LookDirection;

use crate::{
    drift::{DRIFT, Drift},
    entities::{EntitySync, java_feet, java_yaw},
    java::{
        control_in::{Control, Keys},
        io::Outgoing,
    },
};

/// A `MoveVehicle` this recent means the client is driving the vehicle (it sends one every tick).
const DRIVING: Duration = Duration::from_millis(400);

/// Java turns a pig or strider to its rider's yaw at once while BDS turns it slowly, so on boarding the two paths part
/// by a few blocks before BDS catches up; only a larger gap is corrected (the speed match keeps it from growing).
const STEERED_DRIFT: f64 = 3.5;

#[derive(Default)]
pub struct RideSync {
    sent: passengers::Lists,
    seats: passengers::Seats,
    /// The client's latest `MoveVehicle` position and when it arrived.
    client: Option<(Instant, Vec3)>,
    driving: Option<u64>,
    drift: Drift,
    pace: pace::Pace,
    dash: dash::Dash,
    health: mounts::MountHealth,
    shift: bool,
    was_driven: bool,
    /// The forward key is held for the Java client (see `steer`).
    forced: bool,
}

impl RideSync {
    /// Whether `packet` asks to leave the vehicle (shift pressed while seated). Also notes `MoveVehicle`.
    pub fn inbound(&mut self, packet: &Control, bot: &Bot) -> bool {
        match packet {
            Control::Vehicle(p) => {
                let pos = Vec3 { x: p.pose.x, y: p.pose.y, z: p.pose.z };
                self.client = Some((Instant::now(), pos));
                self.pace.client(pos);
            }
            Control::Command(p) if p.action.0 == COMMAND_START_RIDING_JUMP && bot.vehicle().is_some() => {
                self.dash.started(p.data.0 as u32);
            }
            Control::Input(p) => {
                let shift = Keys::new(p).shift();
                let pressed = shift && !self.shift;
                self.shift = shift;
                return pressed && bot.vehicle().is_some();
            }
            _ => {}
        }
        false
    }

    /// Keeps the order riders boarded in.
    pub fn observe(&mut self, packet: &RawPacket) {
        self.seats.observe(packet);
        self.health.observe(packet);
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
    pub fn poll(&mut self, bot: &Bot, entities: &mut EntitySync) -> Vec<Outgoing> {
        let seated = passengers::changes(&mut self.sent, passengers::current(bot, entities, &self.seats), entities);
        let mut out: Vec<Outgoing> = seated.into_iter().map(Outgoing::from).collect();
        let driving = bot.vehicle().filter(|v| v.driver).and_then(|v| v.runtime_id);
        if driving != self.driving {
            (self.driving, self.client) = (driving, None);
            self.drift = Drift::default();
            self.pace.restart();
        }
        let mut held = passengers::riders(bot, entities);
        if let Some(correction) = driving.and_then(|id| self.compare(bot, id)) {
            out.push(correction.into());
        }
        let driven = self.driven();
        if driven != self.was_driven {
            tracing::debug!(target: "ride", driven, "the client's vehicle steering changed");
            self.was_driven = driven;
        }
        if driven {
            held.extend(driving);
            out.extend(driving.and_then(|id| self.match_speed(bot, entities, id)));
        }
        out.extend(self.health.poll(bot, entities));
        entities.hold_positions(held);
        out
    }

    fn match_speed(&mut self, bot: &Bot, entities: &EntitySync, runtime_id: u64) -> Option<Outgoing> {
        let kind = &bot.state().entities.get(runtime_id)?.kind;
        self.pace.poll(kind, entities.java_id(runtime_id)?)
    }

    fn driven(&self) -> bool {
        self.client.is_some_and(|(at, _)| at.elapsed() < DRIVING)
    }

    fn compare(&mut self, bot: &Bot, runtime_id: u64) -> Option<Outgoing> {
        let e = bot.state().entities.get(runtime_id)?;
        let simulated = java_vec(&java_feet(e));
        self.drift.simulated(simulated);
        self.pace.simulated(simulated);
        let (_, client) = self.client.filter(|(at, _)| at.elapsed() < DRIVING)?;
        let limit = self.dash.limit(if pace::is_steered(&e.kind) { STEERED_DRIFT } else { DRIFT });
        let (err, correct) = self.drift.check_within(client, simulated, limit);
        tracing::trace!(err, ?client, ?simulated, yaw = e.yaw, "vehicle error");
        if !correct {
            return None;
        }
        tracing::debug!(?client, ?simulated, "correcting the vehicle");
        self.client = None;
        self.pace.restart();
        let look = LookDirection::new(java_yaw(e), e.pitch);
        let pose = VehiclePose { x: simulated.x, y: simulated.y, z: simulated.z, y_rot: look.y_rot(), x_rot: look.x_rot() };
        Some(Outgoing::acacia(id::MOVE_VEHICLE, &pose))
    }
}

/// Where the player is: the seat while riding (acacia's own position stays where the ride began), else the player.
pub fn position(bot: &Bot) -> Vec3f {
    bot.seat_eye().map_or_else(|| bot.state().player.position.clone(), |[x, y, z]| Vec3f { x, y, z })
}

fn java_vec(v: &Vec3f) -> Vec3 {
    Vec3 { x: v.x.into(), y: v.y.into(), z: v.z.into() }
}
