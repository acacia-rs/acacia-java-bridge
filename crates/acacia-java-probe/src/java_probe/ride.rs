//! The probe as a rider: follows `SetPassengers`, the vehicle's position and its corrections. With `drive` it
//! answers each 50 ms like a client that drives its vehicle (boat, saddled horse) but never predicts it:
//! `MoveVehicle` at the position it was last told. The body is written by hand from the vanilla layout (javap
//! `ServerboundMoveVehiclePacket`).

use std::collections::HashMap;

use acacia_java_proto::entity::PositionPath;
use acacia_java_proto::packets::{MoveVehicle, SetPassengers};
use acacia_java_proto::server::play::entities::{movement::EntityPositionSync, spawn::AddEntity, status::{EquipmentSlot, SetEquipment}};
use acacia_java_proto::{Wire, ids::play::clientbound as from};

use crate::report::vec3;
use crate::wire::Raw;

/// The player's Java entity id.
const SELF: i32 = 1;

#[derive(Default)]
pub struct Ride {
    seen: HashMap<i32, ([f64; 3], f32)>,
    vehicle: Option<i32>,
    drive: bool,
}

fn seen_line((pos, yaw): &([f64; 3], f32)) -> String {
    format!("({}, {yaw:?})", vec3(*pos))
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
        Some(format!("riding {id} at {}", seen_line(self.seen.get(&id)?)))
    }

    /// The line to print for a packet, if it concerns riding.
    pub fn observe(&mut self, id: i32, body: &[u8]) -> Option<String> {
        let input = &mut &body[..];
        match id {
            from::ADD_ENTITY => {
                let p = AddEntity::read(input).ok()?;
                self.seen.insert(p.id.0, ([p.x, p.y, p.z], 0.0));
                None
            }
            from::ENTITY_POSITION_SYNC => {
                let p = EntityPositionSync::read(input).ok()?;
                if let PositionPath::Linear(pos) = &p.path {
                    self.seen.insert(p.entity.0, (*pos, p.y_rot));
                }
                (Some(p.entity.0) == self.vehicle).then(|| format!("vehicle sync {}", seen_line(&self.seen[&p.entity.0])))
            }
            from::SET_PASSENGERS => {
                let p = SetPassengers::read(input).ok()?;
                let ids: Vec<i32> = p.passengers.iter().map(|id| id.0).collect();
                if ids.contains(&SELF) {
                    self.vehicle = Some(p.vehicle.0);
                } else if self.vehicle == Some(p.vehicle.0) {
                    self.vehicle = None;
                }
                Some(format!("passengers of {} = {ids:?}", p.vehicle.0))
            }
            from::MOVE_VEHICLE => {
                let p = MoveVehicle::read(input).ok()?;
                let pos = [p.pose.x, p.pose.y, p.pose.z];
                if let Some(id) = self.vehicle {
                    self.seen.insert(id, (pos, p.pose.y_rot));
                }
                Some(format!("move vehicle to {} yaw {}", vec3(pos), p.pose.y_rot))
            }
            from::SET_EQUIPMENT => {
                let p = SetEquipment::read(input).ok()?;
                let saddled = p.slots.iter().any(|(slot, _)| *slot == EquipmentSlot::Saddle);
                saddled.then(|| format!("equipment of {}: {:?}", p.entity.0, p.slots.iter().map(|(s, i)| (s, i.as_ref().map(|i| crate::report::item_name(i.item)))).collect::<Vec<_>>()))
            }
            _ => None,
        }
    }

    /// The `MoveVehicle` body for the ridden vehicle, or `None` when not riding.
    pub fn body(&self) -> Option<Raw> {
        let ([x, y, z], yaw) = self.seen.get(&self.vehicle?)?;
        let mut body = Vec::new();
        [x, y, z].iter().for_each(|d| body.extend(d.to_be_bytes()));
        [*yaw, 0.0].iter().for_each(|f| body.extend(f.to_be_bytes()));
        body.push(1);
        Some(Raw(body))
    }
}
