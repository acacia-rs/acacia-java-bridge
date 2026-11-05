//! Who sits on what: Bedrock's `SetEntityLink` state (kept by acacia) as Java's `SetPassengers` lists.

use std::collections::{HashMap, HashSet};

use acacia_bot::Bot;
use azalea_core::entity_id::MinecraftEntityId;
use azalea_protocol::packets::game::{ClientboundGamePacket, c_set_passengers::ClientboundSetPassengers};

use crate::entities::{EntitySync, PLAYER_ID};

/// Java id of a vehicle → Java ids of its riders, the driver first.
pub type Lists = HashMap<i32, Vec<i32>>;

/// The riders of every tracked vehicle, the local player's seat included. A rider or vehicle the client has not
/// been sent yet is left out until it is.
pub fn current(bot: &Bot, entities: &EntitySync) -> Lists {
    let state = bot.state();
    let java = |unique: i64| state.entities.by_unique(unique).and_then(|e| entities.java_id(e.runtime_id)).map(|id| id.0);
    let mut lists = Lists::new();
    for (runtime_id, id) in entities.tracked() {
        let Some(e) = state.entities.get(runtime_id) else { continue };
        if let Some(vehicle) = state.riding.vehicle_of(e.unique_id).and_then(java) {
            lists.entry(vehicle).or_default().push(id.0);
        }
    }
    lists.values_mut().for_each(|riders| riders.sort_unstable());
    if let Some(ours) = bot.vehicle() {
        if let Some(vehicle) = java(ours.unique_id) {
            let riders = lists.entry(vehicle).or_default();
            riders.insert(if ours.driver { 0 } else { riders.len() }, PLAYER_ID.0);
        }
    }
    lists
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
