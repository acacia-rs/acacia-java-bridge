//! The probe as a rider: follows `SetPassengers`, the vehicle's position and its corrections. With `drive` it
//! answers each 50 ms like a client that drives its vehicle (boat, saddled horse) but never predicts it:
//! `MoveVehicle` at the position it was last told. The frame is written by hand from the vanilla layout (javap
//! `ServerboundMoveVehiclePacket`), not by azalea.

use std::collections::HashMap;

use azalea_core::position::Vec3;
use azalea_protocol::packets::game::{ClientboundGamePacket as P, c_entity_position_sync::PositionPath};

/// The player's Java entity id.
const SELF: i32 = 1;
/// `play/serverbound` id of `move_vehicle`.
const MOVE_VEHICLE: u8 = 34;

#[derive(Default)]
pub struct Ride {
    seen: HashMap<i32, (Vec3, f32)>,
    vehicle: Option<i32>,
    drive: bool,
}

impl Ride {
    pub fn new(drive: bool) -> Self {
        Self { drive, ..Self::default() }
    }

    pub fn driving(&self) -> bool {
        self.vehicle.is_some() && self.drive
    }

    pub fn status(&self) -> Option<String> {
        let id = self.vehicle?;
        Some(format!("riding {id} at {:?}", self.seen.get(&id)?))
    }

    /// The line to print for `packet`, if it concerns riding.
    pub fn observe(&mut self, packet: &P) -> Option<String> {
        match packet {
            P::AddEntity(p) => {
                self.seen.insert(p.id.0, (p.position, 0.0));
                None
            }
            P::EntityPositionSync(p) => {
                if let PositionPath::Linear(pos) = &p.position {
                    self.seen.insert(p.id.0, (*pos, p.look_direction.y_rot()));
                }
                (Some(p.id.0) == self.vehicle).then(|| format!("vehicle sync {:?}", self.seen[&p.id.0]))
            }
            P::SetPassengers(p) => {
                let ids: Vec<i32> = p.passengers.iter().map(|id| id.0).collect();
                if ids.contains(&SELF) {
                    self.vehicle = Some(p.vehicle.0);
                } else if self.vehicle == Some(p.vehicle.0) {
                    self.vehicle = None;
                }
                Some(format!("passengers of {} = {ids:?}", p.vehicle.0))
            }
            P::MoveVehicle(p) => {
                if let Some(id) = self.vehicle {
                    self.seen.insert(id, (p.pos, p.look_direction.y_rot()));
                }
                Some(format!("move vehicle to {:?} yaw {}", p.pos, p.look_direction.y_rot()))
            }
            P::SetEquipment(p) if p.slots.slots.iter().any(|(slot, _)| format!("{slot:?}") == "Saddle") => {
                Some(format!("equipment of {}: {:?}", p.entity_id.0, p.slots.slots.iter().map(|(s, i)| (s, i.kind())).collect::<Vec<_>>()))
            }
            _ => None,
        }
    }

    /// The `MoveVehicle` frame for the ridden vehicle, or `None` when not riding.
    pub fn frame(&self) -> Option<Vec<u8>> {
        let (pos, yaw) = self.seen.get(&self.vehicle?)?;
        let mut frame = vec![MOVE_VEHICLE];
        for d in [pos.x, pos.y, pos.z] {
            frame.extend(d.to_be_bytes());
        }
        for f in [*yaw, 0.0] {
            frame.extend(f.to_be_bytes());
        }
        frame.push(1);
        Some(frame)
    }
}
