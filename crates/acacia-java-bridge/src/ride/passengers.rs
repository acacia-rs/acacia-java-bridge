//! Who sits on what: Bedrock's `SetEntityLink` state (kept by acacia) as Java's `SetPassengers` lists.

use std::collections::{HashMap, HashSet};

use acacia_bot::{Bot, proto::{Packet, RawPacket, packets::SetEntityLink}};
use azalea_core::entity_id::MinecraftEntityId;
use azalea_protocol::packets::game::{ClientboundGamePacket, c_set_passengers::ClientboundSetPassengers};

use crate::entities::{EntitySync, PLAYER_ID};

/// Java id of a vehicle → Java ids of its riders, the driver first.
pub type Lists = HashMap<i32, Vec<i32>>;

/// Bedrock's `SetEntityLink` type for the controlling seat.
const LINK_RIDER: u8 = 1;

/// Who boarded each vehicle and in which seat kind, by unique ids: acacia keeps only the links, not their order,
/// and Java's first passenger is the one that steers.
#[derive(Default)]
pub struct Seats(HashMap<i64, Vec<(i64, bool)>>);

impl Seats {
    pub fn observe(&mut self, packet: &RawPacket) {
        if packet.id != SetEntityLink::ID {
            return;
        }
        let Ok(p) = packet.decode::<SetEntityLink>() else { return };
        let link = p.link;
        let riders = self.0.entry(link.ridden_entity_id).or_default();
        riders.retain(|(rider, _)| *rider != link.rider_entity_id);
        if link.r#type != 0 {
            riders.push((link.rider_entity_id, link.r#type == LINK_RIDER));
        }
    }

    /// Sort key of a rider: the driver seat, then the order of boarding; riders never seen boarding come last.
    fn rank(&self, vehicle: i64, rider: i64) -> (bool, usize) {
        let seats = self.0.get(&vehicle).map(Vec::as_slice).unwrap_or_default();
        seats.iter().position(|(r, _)| *r == rider).map_or((true, usize::MAX), |i| (!seats[i].1, i))
    }
}

/// The riders of every tracked vehicle in seat order, the local player's seat included. A rider or vehicle the
/// client has not been sent yet is left out until it is.
pub fn current(bot: &Bot, entities: &EntitySync, seats: &Seats) -> Lists {
    let state = bot.state();
    let java = |unique: i64| state.entities.by_unique(unique).and_then(|e| entities.java_id(e.runtime_id)).map(|id| id.0);
    let mut boarded: HashMap<i32, Vec<((bool, usize), i32)>> = HashMap::new();
    for (runtime_id, id) in entities.tracked() {
        let Some(e) = state.entities.get(runtime_id) else { continue };
        let Some(vehicle) = state.riding.vehicle_of(e.unique_id) else { continue };
        if let Some(vehicle_id) = java(vehicle) {
            boarded.entry(vehicle_id).or_default().push((seats.rank(vehicle, e.unique_id), id.0));
        }
    }
    if let Some(ours) = bot.vehicle() {
        if let Some(vehicle_id) = java(ours.unique_id) {
            let me = state.player.unique_entity_id;
            let rank = if ours.driver { (false, 0) } else { seats.rank(ours.unique_id, me) };
            boarded.entry(vehicle_id).or_default().push((rank, PLAYER_ID.0));
        }
    }
    boarded
        .into_iter()
        .map(|(vehicle, mut riders)| {
            riders.sort_unstable();
            (vehicle, riders.into_iter().map(|(_, id)| id).collect())
        })
        .collect()
}

/// Packets for the vehicles whose riders changed since `sent`, which becomes `now`. A vehicle the client no longer
/// has needs none: it drops its riders when the entity goes.
pub fn changes(sent: &mut Lists, now: Lists, entities: &EntitySync) -> Vec<ClientboundGamePacket> {
    let packet = |vehicle: i32, riders: &[i32]| {
        ClientboundGamePacket::SetPassengers(ClientboundSetPassengers {
            vehicle: MinecraftEntityId(vehicle),
            passengers: riders.iter().map(|id| MinecraftEntityId(*id)).collect(),
        })
    };
    let changed = now.iter().filter(|(vehicle, riders)| sent.get(vehicle) != Some(riders)).map(|(vehicle, riders)| packet(*vehicle, riders));
    let emptied = sent.keys().filter(|vehicle| !now.contains_key(vehicle) && entities.contains(MinecraftEntityId(**vehicle))).map(|vehicle| packet(*vehicle, &[]));
    let out: Vec<_> = changed.chain(emptied).collect();
    for packet in &out {
        if let ClientboundGamePacket::SetPassengers(p) = packet {
            let riders: Vec<i32> = p.passengers.iter().map(|id| id.0).collect();
            tracing::debug!(target: "ride", vehicle = p.vehicle.0, ?riders, "passengers");
        }
    }
    *sent = now;
    out
}

/// Runtime ids of every entity that rides something: the client positions them from the vehicle.
pub fn riders(bot: &Bot, entities: &EntitySync) -> HashSet<u64> {
    let state = bot.state();
    entities.tracked().map(|(runtime_id, _)| runtime_id).filter(|id| state.entities.get(*id).is_some_and(|e| state.riding.vehicle_of(e.unique_id).is_some())).collect()
}

#[cfg(test)]
mod tests {
    use acacia_bot::proto::types::Link;

    use super::*;

    fn link(vehicle: i64, rider: i64, kind: u8) -> RawPacket {
        let mut body = bytes::BytesMut::new();
        SetEntityLink { link: Link { ridden_entity_id: vehicle, rider_entity_id: rider, r#type: kind, immediate: true, rider_initiated: false, angular_velocity: 0.0 } }.encode(&mut body);
        RawPacket { id: SetEntityLink::ID, sender_subclient: 0, target_subclient: 0, body: body.freeze() }
    }

    #[test]
    fn the_driver_seat_comes_first_then_the_order_of_boarding() {
        let mut seats = Seats::default();
        for packet in [link(9, 30, 2), link(9, 20, 1), link(9, 10, 2)] {
            seats.observe(&packet);
        }
        let mut order = [10, 20, 30];
        order.sort_by_key(|rider| seats.rank(9, *rider));
        assert_eq!(order, [20, 30, 10]);
    }

    #[test]
    fn a_rider_who_left_is_forgotten_and_a_stranger_ranks_last() {
        let mut seats = Seats::default();
        seats.observe(&link(9, 20, 1));
        seats.observe(&link(9, 20, 0));
        assert_eq!(seats.rank(9, 20), (true, usize::MAX));
    }
}
