//! Bedrock entities and other players → Java entities: spawns, moves and removals by diffing the bot's state.

mod kinds;
mod metadata;
mod variants;

use std::collections::HashMap;

use acacia_bot::{Bot, proto::types::Vec3f, state::Entity};
use azalea_core::{delta::LpVec3, entity_id::MinecraftEntityId, position::Vec3};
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

use self::variants::Variants;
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
}

pub struct EntitySync {
    sent: HashMap<u64, Sent>,
    next_id: i32,
    variants: Variants,
}

impl EntitySync {
    pub fn new(registries: &Registries) -> Self {
        Self { sent: HashMap::new(), next_id: FIRST_ID, variants: Variants::new(registries) }
    }

    pub fn tracked(&self) -> impl Iterator<Item = (u64, MinecraftEntityId)> + '_ {
        self.sent.iter().map(|(runtime_id, s)| (*runtime_id, s.id))
    }

    pub fn runtime_id(&self, id: MinecraftEntityId) -> Option<u64> {
        self.sent.iter().find(|(_, s)| s.id == id).map(|(runtime_id, _)| *runtime_id)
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
                    moved(sent, e, &mut out);
                    let data = metadata::of(e, bot, &self.variants);
                    let update = metadata::changed(&sent.data, &data);
                    sent.data = data;
                    out.extend(data_packet(sent.id, update));
                }
                None => {
                    if let Some(add) = self.spawn(e, players) {
                        let id = add.id;
                        out.push(ClientboundGamePacket::AddEntity(add));
                        let data = metadata::of(e, bot, &self.variants);
                        out.extend(data_packet(id, data.clone()));
                        if let Some(sent) = self.sent.get_mut(&e.runtime_id) {
                            sent.data = data;
                        }
                    }
                }
            }
        }
        out
    }

    fn spawn(&mut self, e: &Entity, players: &PlayerListSync) -> Option<ClientboundAddEntity> {
        let entity_type = kinds::java(&e.kind)?;
        let uuid = match &e.uuid {
            Some(u) if e.is_player() => Some(java_uuid(u)).filter(|u| players.is_listed(u))?,
            _ => Uuid::from_u64_pair(UUID_PREFIX, e.unique_id as u64),
        };
        let id = MinecraftEntityId(self.next_id);
        self.next_id += 1;
        let pos = e.feet();
        self.sent.insert(e.runtime_id, Sent { id, pos: pos.clone(), yaw: e.yaw, pitch: e.pitch, head_yaw: e.head_yaw, data: Vec::new() });
        // TODO: falling block states, boat woods, villager professions and equipment
        Some(ClientboundAddEntity {
            id,
            uuid,
            entity_type,
            position: java_vec(&pos),
            movement: LpVec3::Zero,
            x_rot: angle(e.pitch),
            y_rot: angle(e.yaw),
            y_head_rot: angle(e.head_yaw),
            data: 0,
        })
    }
}

fn moved(sent: &mut Sent, e: &Entity, out: &mut Vec<ClientboundGamePacket>) {
    let pos = e.feet();
    if pos != sent.pos || e.yaw != sent.yaw || e.pitch != sent.pitch {
        out.push(ClientboundGamePacket::EntityPositionSync(ClientboundEntityPositionSync {
            id: sent.id,
            position: PositionPath::Linear(java_vec(&pos)),
            look_direction: LookDirection::new(e.yaw, e.pitch),
            on_ground: e.on_ground,
        }));
        (sent.pos, sent.yaw, sent.pitch) = (pos, e.yaw, e.pitch);
    }
    if e.head_yaw != sent.head_yaw {
        out.push(ClientboundGamePacket::RotateHead(ClientboundRotateHead { entity_id: sent.id, y_head_rot: angle(e.head_yaw) }));
        sent.head_yaw = e.head_yaw;
    }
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
