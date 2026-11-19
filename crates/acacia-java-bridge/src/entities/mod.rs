//! Bedrock entities and other players → Java entities: spawns, moves and removals by diffing the bot's state.

mod armor_stand;
mod equipment;
mod falling;
mod frame_sync;
mod frames;
mod kinds;
mod metadata;
pub mod packets;
mod painting_sizes;
mod paintings;
mod pickup;
#[cfg(test)]
pub mod stack_tests;
mod variants;
mod vehicle;
mod villagers;

use std::collections::{HashMap, HashSet};

use acacia_bot::{
    Bot,
    proto::types::{MetadataDictionaryItemKey as Key, Vec3f},
    state::Entity,
};
use acacia_java_proto::server::play::entities::{data::DataItem, spawn::AddEntity};
use azalea_core::{direction::Direction, entity_id::MinecraftEntityId, position::Vec3};
use uuid::Uuid;

pub use self::{
    metadata::is_mount,
    paintings::{PACKETS as PAINTING_PACKETS, is_painting_packet},
    pickup::PACKET as PICKUP_PACKET,
    vehicle::{java_feet, java_yaw},
};
use self::{falling::FallingBlocks, frame_sync::FrameSync, paintings::Paintings, variants::Variants};
use acacia_bot::proto::RawPacket;
use azalea_registry::builtin::EntityKind;
use self::packets::{add_entity, angle};
use crate::{
    java::{io::Outgoing, recorded::Registries},
    players::{PlayerListSync, java_uuid},
};

/// The Java player's own entity id; the others are handed out from `FIRST_ID`.
pub const PLAYER_ID: MinecraftEntityId = MinecraftEntityId(1);
const FIRST_ID: i32 = PLAYER_ID.0 + 1;
/// High half of the UUIDs made up for non-player entities, which Bedrock gives none.
const UUID_PREFIX: u64 = 0xacac_1a00_0000_0000;

struct Sent {
    id: MinecraftEntityId,
    pos: Vec3f,
    yaw: f32,
    pitch: f32,
    head_yaw: f32,
    data: Vec<DataItem>,
    equipment: equipment::Slots,
}

pub struct EntitySync {
    sent: HashMap<u64, Sent>,
    next_id: i32,
    variants: Variants,
    falling: FallingBlocks,
    paintings: Paintings,
    /// Java id by Bedrock unique id of the paintings sent.
    painted: HashMap<i64, MinecraftEntityId>,
    frames: FrameSync,
    /// Entities whose position the client works out itself (a vehicle it drives, riders): no position syncs.
    held: HashSet<u64>,
}

impl EntitySync {
    pub fn new(registries: &Registries) -> Self {
        Self {
            sent: HashMap::new(),
            next_id: FIRST_ID,
            variants: Variants::new(registries),
            falling: FallingBlocks::default(),
            paintings: Paintings::new(registries),
            painted: HashMap::new(),
            frames: FrameSync::default(),
            held: HashSet::new(),
        }
    }

    pub fn hold_positions(&mut self, held: HashSet<u64>) {
        self.held = held;
    }

    /// Removes everything the client holds: a Respawn into the same dimension keeps the client's entities.
    pub fn remove_all(&self) -> Option<Outgoing> {
        let ids: Vec<_> = self.sent.values().map(|s| s.id).chain(self.painted.values().copied()).chain(self.frames.entity_ids()).collect();
        (!ids.is_empty()).then(|| packets::remove(ids))
    }

    pub fn tracked(&self) -> impl Iterator<Item = (u64, MinecraftEntityId)> + '_ {
        self.sent.iter().map(|(runtime_id, s)| (*runtime_id, s.id))
    }

    pub fn runtime_id(&self, id: MinecraftEntityId) -> Option<u64> {
        self.sent.iter().find(|(_, s)| s.id == id).map(|(runtime_id, _)| *runtime_id)
    }

    /// Whether the client has been sent an entity with this Java id.
    pub fn contains(&self, id: MinecraftEntityId) -> bool {
        self.sent.values().any(|s| s.id == id)
    }

    pub fn java_id(&self, runtime_id: u64) -> Option<MinecraftEntityId> {
        self.sent.get(&runtime_id).map(|s| s.id)
    }

    /// Players spawn only once listed (the Java client drops a player entity it has no profile for), so poll
    /// `players` first.
    pub fn poll(&mut self, bot: &Bot, players: &PlayerListSync) -> Vec<Outgoing> {
        let entities = &bot.state().entities;
        let mut out = Vec::new();
        let gone: Vec<u64> = self.sent.keys().filter(|id| entities.get(**id).is_none()).copied().collect();
        if !gone.is_empty() {
            out.push(packets::remove(gone.iter().filter_map(|id| self.sent.remove(id)).map(|s| s.id)));
        }
        for e in entities.iter() {
            match self.sent.get_mut(&e.runtime_id) {
                Some(sent) => {
                    moved(sent, e, self.held.contains(&e.runtime_id), &mut out);
                    let data = metadata::of(e, bot, &self.variants);
                    let update = metadata::changed(&sent.data, &data);
                    sent.data = data;
                    out.extend(packets::data(sent.id, update));
                    sync_equipment(sent, e, bot, &mut out);
                }
                None => {
                    if let Some(add) = self.spawn(e, bot, players) {
                        let id = MinecraftEntityId(add.id.0);
                        out.push(add.into());
                        let data = metadata::of(e, bot, &self.variants);
                        out.extend(packets::data(id, data.clone()));
                        if let Some(sent) = self.sent.get_mut(&e.runtime_id) {
                            sent.data = data;
                            sync_equipment(sent, e, bot, &mut out);
                        }
                    }
                }
            }
        }
        out.extend(self.poll_paintings());
        out.extend(self.frames.poll(bot, &mut self.next_id));
        out
    }

    /// Spawns and removes the painting entities `paintings` tracks (they are not in the bot's entity list).
    fn poll_paintings(&mut self) -> Vec<Outgoing> {
        let mut out = Vec::new();
        let gone: Vec<i64> = self.painted.keys().filter(|id| !self.paintings.contains(**id)).copied().collect();
        if !gone.is_empty() {
            out.push(packets::remove(gone.iter().filter_map(|id| self.painted.remove(id))));
        }
        let fresh: Vec<_> = self.paintings.iter().filter(|(id, _)| !self.painted.contains_key(id)).collect();
        for (unique_id, painting) in fresh {
            let id = MinecraftEntityId(self.next_id);
            self.next_id += 1;
            self.painted.insert(unique_id, id);
            let uuid = Uuid::from_u64_pair(UUID_PREFIX, unique_id as u64);
            out.push(add_entity(id, uuid, EntityKind::Painting, &painting.position, [0; 3], packets::data_3d(painting.direction)).into());
            out.extend(packets::data(id, painting.data.clone()));
        }
        out
    }

    /// The block and facing of the item frame with this Java id.
    pub fn frame_block(&self, id: MinecraftEntityId) -> Option<([i32; 3], Direction)> {
        self.frames.block_of(id)
    }

    /// The Bedrock maps the client sees outside the player's inventory: in frames, in other entities' hands, on the ground.
    pub fn shown_maps(&self, bot: &Bot) -> Vec<i64> {
        let mut maps: Vec<i64> = self.frames.maps().collect();
        for e in bot.state().entities.iter().filter(|e| self.sent.contains_key(&e.runtime_id)) {
            maps.extend(e.item.iter().filter_map(|s| s.map_id()));
            if let Some(eq) = e.equipment.as_deref() {
                maps.extend([&eq.main_hand, &eq.off_hand].into_iter().filter_map(|s| s.map_id()));
            }
        }
        maps
    }

    /// Keeps the paintings `old` knew about (same dimension, new Java level).
    pub fn adopt_paintings(&mut self, old: &EntitySync) {
        self.paintings.adopt(&old.paintings);
    }

    /// Tracks the raw Bedrock packets that add and remove paintings.
    pub fn observe(&mut self, packet: &RawPacket) {
        self.paintings.observe(packet);
    }

    fn spawn(&mut self, e: &Entity, bot: &Bot, players: &PlayerListSync) -> Option<AddEntity> {
        let entity_type = kinds::java(&e.kind, e.metadata.int(Key::Variant));
        tracing::debug!(target: "entities", kind = %e.kind, variant = e.metadata.int(Key::Variant), java = ?entity_type, "spawn");
        let entity_type = entity_type?;
        let uuid = match &e.uuid {
            Some(u) if e.is_player() => Some(java_uuid(u)).filter(|u| players.is_listed(u))?,
            _ => Uuid::from_u64_pair(UUID_PREFIX, e.unique_id as u64),
        };
        let id = MinecraftEntityId(self.next_id);
        self.next_id += 1;
        let pos = java_feet(e);
        self.sent.insert(e.runtime_id, Sent { id, pos: pos.clone(), yaw: e.yaw, pitch: e.pitch, head_yaw: e.head_yaw, data: Vec::new(), equipment: Vec::new() });
        let data = if e.kind == "minecraft:falling_block" { self.falling.state(bot, e) } else { 0 };
        Some(add_entity(id, uuid, entity_type, &java_vec(&pos), [angle(e.pitch), angle(java_yaw(e)), angle(e.head_yaw)], data))
    }
}

fn moved(sent: &mut Sent, e: &Entity, held: bool, out: &mut Vec<Outgoing>) {
    let pos = java_feet(e);
    if !held && (pos != sent.pos || e.yaw != sent.yaw || e.pitch != sent.pitch) {
        if e.kind.ends_with("minecart") {
            tracing::trace!(target: "cartpose", pitch = e.pitch, yaw = e.yaw, x = pos.x, y = pos.y, "minecart pose");
        }
        out.push(packets::position_sync(sent.id, &java_vec(&pos), java_yaw(e), e.pitch, e.on_ground));
        (sent.pos, sent.yaw, sent.pitch) = (pos, e.yaw, e.pitch);
    }
    if e.head_yaw != sent.head_yaw {
        out.push(packets::rotate_head(sent.id, e.head_yaw));
        sent.head_yaw = e.head_yaw;
    }
}

fn sync_equipment(sent: &mut Sent, e: &Entity, bot: &Bot, out: &mut Vec<Outgoing>) {
    let now = equipment::of(e, bot);
    out.extend(equipment::changed(sent.id, &sent.equipment, &now));
    sent.equipment = now;
}

fn java_vec(v: &Vec3f) -> Vec3 {
    Vec3 { x: v.x.into(), y: v.y.into(), z: v.z.into() }
}
