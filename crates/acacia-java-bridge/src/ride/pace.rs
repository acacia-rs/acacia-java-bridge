//! Matching a client-steered vehicle's speed to BDS's. A pig or strider the Java client drives goes at its movement
//! speed attribute times a fixed factor; BDS runs the same animal faster (a strider about 5 b/s against 1.8 b/s), so
//! the client fell behind and was corrected every two seconds. The path each side covered over a window gives the ratio,
//! and the attribute is scaled by it (Java's ridden speed is linear in the attribute).

use std::{collections::HashMap, time::{Duration, Instant}};

use azalea_core::{entity_id::MinecraftEntityId, position::Vec3};
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_update_attributes::{AttributeSnapshot, ClientboundUpdateAttributes},
};
use azalea_registry::builtin::Attribute;

const WINDOW: Duration = Duration::from_millis(1200);
/// Blocks both sides must have covered in a window before the ratio means anything.
const MIN_PATH: f64 = 1.5;
/// Ratios inside this band are left alone.
const TOLERANCE: f64 = 0.08;
const LIMITS: (f64, f64) = (0.2, 6.0);
/// A client step this long is a teleport (a correction), not travel.
const JUMP: f64 = 3.0;

/// Java's `movement_speed` attribute default for the steered types.
fn default_speed(kind: &str) -> Option<f64> {
    match kind {
        "minecraft:pig" => Some(0.25),
        "minecraft:strider" => Some(0.175),
        _ => None,
    }
}

/// Whether the client steers this type by a stick item (so it turns it at once).
pub fn is_steered(kind: &str) -> bool {
    default_speed(kind).is_some()
}

#[derive(Default)]
pub struct Pace {
    client: Option<Vec3>,
    simulated: Option<Vec3>,
    client_path: f64,
    sim_path: f64,
    since: Option<Instant>,
    /// Speed attribute last sent per vehicle (Java id), starting from the type's default.
    sent: HashMap<i32, f64>,
}

impl Pace {
    /// The client's `MoveVehicle` position.
    pub fn client(&mut self, p: Vec3) {
        if let Some(last) = self.client.replace(p) {
            let step = flat(last, p);
            if step < JUMP {
                self.client_path += step;
            }
        }
    }

    /// acacia's vehicle position this poll.
    pub fn simulated(&mut self, p: Vec3) {
        if let Some(last) = self.simulated.replace(p) {
            let step = flat(last, p);
            if step < JUMP {
                self.sim_path += step;
            }
        }
        self.since.get_or_insert_with(Instant::now);
    }

    /// Forgets the window (the vehicle changed or the client was just corrected).
    pub fn restart(&mut self) {
        *self = Self { sent: std::mem::take(&mut self.sent), ..Self::default() };
    }

    /// An `UpdateAttributes` for the vehicle once a window shows the two speeds apart.
    pub fn poll(&mut self, kind: &str, id: MinecraftEntityId) -> Option<ClientboundGamePacket> {
        let default = default_speed(kind)?;
        if self.since?.elapsed() < WINDOW {
            return None;
        }
        let (client, sim) = (self.client_path, self.sim_path);
        (self.since, self.client_path, self.sim_path) = (Some(Instant::now()), 0.0, 0.0);
        if client < MIN_PATH || sim < MIN_PATH {
            return None;
        }
        let ratio = sim / client;
        if (ratio - 1.0).abs() < TOLERANCE {
            return None;
        }
        let was = self.sent.get(&id.0).copied().unwrap_or(default);
        let speed = (was * ratio).clamp(default * LIMITS.0, default * LIMITS.1);
        tracing::debug!(target: "ride", client, sim, ratio, speed, "matching the vehicle speed");
        self.sent.insert(id.0, speed);
        let values = vec![AttributeSnapshot { attribute: Attribute::MovementSpeed, base: speed, modifiers: Vec::new() }];
        Some(ClientboundGamePacket::UpdateAttributes(ClientboundUpdateAttributes { entity_id: id, values }))
    }
}

fn flat(a: Vec3, b: Vec3) -> f64 {
    (a.x - b.x).hypot(a.z - b.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64) -> Vec3 {
        Vec3 { x, y: 0.0, z: 0.0 }
    }

    fn fed(client_step: f64, sim_step: f64) -> Pace {
        let mut p = Pace::default();
        for i in 0..40 {
            p.client(at(f64::from(i) * client_step));
            p.simulated(at(f64::from(i) * sim_step));
        }
        p.since = Some(Instant::now() - WINDOW);
        p
    }

    fn speed(p: Option<ClientboundGamePacket>) -> f64 {
        let Some(ClientboundGamePacket::UpdateAttributes(p)) = p else { panic!("no packet") };
        p.values[0].base
    }

    #[test]
    fn a_slow_client_gets_a_faster_attribute() {
        let mut p = fed(0.1, 0.25);
        assert!((speed(p.poll("minecraft:strider", MinecraftEntityId(5))) - 0.175 * 2.5).abs() < 1e-9);
    }

    #[test]
    fn matching_speeds_send_nothing() {
        assert!(fed(0.1, 0.103).poll("minecraft:pig", MinecraftEntityId(5)).is_none());
    }

    #[test]
    fn other_vehicles_are_left_alone() {
        assert!(fed(0.1, 0.25).poll("minecraft:horse", MinecraftEntityId(5)).is_none());
    }
}
