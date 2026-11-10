//! Bedrock entities and other players → Java entities: spawns, moves and removals by diffing the bot's state.

mod armor_stand;
mod equipment;
mod falling;
mod frame_sync;
mod frames;
mod kinds;
mod metadata;
mod painting_sizes;
mod paintings;
mod pickup;
mod variants;
mod vehicle;
mod villagers;
#[cfg(test)]
mod wire_tests;

use std::collections::{HashMap, HashSet};

use acacia_bot::{
    Bot,
    proto::types::{MetadataDictionaryItemKey as Key, Vec3f},
    state::Entity,
};
use azalea_core::{delta::LpVec3, direction::Direction, entity_id::MinecraftEntityId, position::Vec3};
use azalea_entity::{EntityDataItem, EntityMetadataItems, LookDirection};
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_add_entity::ClientboundAddEntity,
    c_entity_position_sync::{ClientboundEntityPositionSync, PositionPath},
    c_remove_entities::ClientboundRemoveEntities,
    c_set_entity_data::ClientboundSetEntityData,
    c_rotate_head::ClientboundRotateHead,
};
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
use crate::{
    java::recorded::Registries,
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
    data: Vec<EntityDataItem>,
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
    pub fn remove_all(&self) -> Option<ClientboundGamePacket> {
        let entity_ids: Vec<_> = self.sent.values().map(|s| s.id).chain(self.painted.values().copied()).chain(self.frames.entity_ids()).collect();
        (!entity_ids.is_empty()).then(|| ClientboundGamePacket::RemoveEntities(ClientboundRemoveEntities { entity_ids }))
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
    pub fn poll(&mut self, bot: &Bot, players: &PlayerListSync) -> Vec<ClientboundGamePacket> {
        let entities = &bot.state().entities;
        let mut out = Vec::new();
        let gone: Vec<u64> = self.sent.keys().filter(|id| entities.get(**id).is_none()).copied().collect();
        if !gone.is_empty() {
            let entity_ids = gone.iter().filter_map(|id| self.sent.remove(id)).map(|s| s.id).collect();
            out.push(ClientboundGamePacket::RemoveEntities(ClientboundRemoveEntities { entity_ids }));
        }
        for e in entities.iter() {
            match self.sent.get_mut(&e.runtime_id) {
                Some(sent) => {
                    moved(sent, e, self.held.contains(&e.runtime_id), &mut out);
                    let data = metadata::of(e, bot, &self.variants);
                    let update = metadata::changed(&sent.data, &data);
                    sent.data = data;
                    out.extend(data_packet(sent.id, update));
                    sync_equipment(sent, e, bot, &mut out);
                }
                None => {
                    if let Some(add) = self.spawn(e, bot, players) {
                        let id = add.id;
                        out.push(ClientboundGamePacket::AddEntity(add));
                        let data = metadata::of(e, bot, &self.variants);
                        out.extend(data_packet(id, data.clone()));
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
    fn poll_paintings(&mut self) -> Vec<ClientboundGamePacket> {
        let mut out = Vec::new();
        let gone: Vec<i64> = self.painted.keys().filter(|id| !self.paintings.contains(**id)).copied().collect();
        if !gone.is_empty() {
            let entity_ids = gone.iter().filter_map(|id| self.painted.remove(id)).collect();
            out.push(ClientboundGamePacket::RemoveEntities(ClientboundRemoveEntities { entity_ids }));
        }
        let fresh: Vec<_> = self.paintings.iter().filter(|(id, _)| !self.painted.contains_key(id)).collect();
        for (unique_id, painting) in fresh {
            let id = MinecraftEntityId(self.next_id);
            self.next_id += 1;
            self.painted.insert(unique_id, id);
            out.push(ClientboundGamePacket::AddEntity(ClientboundAddEntity {
                id,
                uuid: Uuid::from_u64_pair(UUID_PREFIX, unique_id as u64),
                entity_type: EntityKind::Painting,
                position: painting.position,
                movement: LpVec3::Zero,
                x_rot: 0,
                y_rot: 0,
                y_head_rot: 0,
                data: paintings::data_3d(painting.direction),
            }));
            out.extend(data_packet(id, painting.data.clone()));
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

    fn spawn(&mut self, e: &Entity, bot: &Bot, players: &PlayerListSync) -> Option<ClientboundAddEntity> {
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
        Some(ClientboundAddEntity {
            id,
            uuid,
            entity_type,
            position: java_vec(&pos),
            movement: LpVec3::Zero,
            x_rot: angle(e.pitch),
            y_rot: angle(java_yaw(e)),
            y_head_rot: angle(e.head_yaw),
            data,
        })
    }
}

fn moved(sent: &mut Sent, e: &Entity, held: bool, out: &mut Vec<ClientboundGamePacket>) {
    let pos = java_feet(e);
    if !held && (pos != sent.pos || e.yaw != sent.yaw || e.pitch != sent.pitch) {
        if e.kind.ends_with("minecart") {
            tracing::trace!(target: "cartpose", pitch = e.pitch, yaw = e.yaw, x = pos.x, y = pos.y, "minecart pose");
        }
        out.push(ClientboundGamePacket::EntityPositionSync(ClientboundEntityPositionSync {
            id: sent.id,
            position: PositionPath::Linear(java_vec(&pos)),
            look_direction: LookDirection::new(java_yaw(e), e.pitch),
            on_ground: e.on_ground,
        }));
        (sent.pos, sent.yaw, sent.pitch) = (pos, e.yaw, e.pitch);
    }
    if e.head_yaw != sent.head_yaw {
        out.push(ClientboundGamePacket::RotateHead(ClientboundRotateHead { entity_id: sent.id, y_head_rot: angle(e.head_yaw) }));
        sent.head_yaw = e.head_yaw;
    }
}

fn sync_equipment(sent: &mut Sent, e: &Entity, bot: &Bot, out: &mut Vec<ClientboundGamePacket>) {
    let now = equipment::of(e, bot);
    out.extend(equipment::changed(sent.id, &sent.equipment, &now));
    sent.equipment = now;
}

fn data_packet(id: MinecraftEntityId, items: Vec<EntityDataItem>) -> Option<ClientboundGamePacket> {
    let packed_items = EntityMetadataItems(items);
    (!packed_items.is_empty()).then(|| ClientboundGamePacket::SetEntityData(ClientboundSetEntityData { id, packed_items }))
}

fn java_vec(v: &Vec3f) -> Vec3 {
    Vec3 { x: v.x.into(), y: v.y.into(), z: v.z.into() }
}

/// Degrees → the protocol's 1/256-turn byte.
fn angle(degrees: f32) -> i8 {
    (degrees * 256.0 / 360.0).round() as i32 as i8
}
