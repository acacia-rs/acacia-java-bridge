//! The Java `item_frame` entities the client holds, diffed against the frames `frames::scan` finds.

use std::collections::BTreeMap;

use acacia_bot::Bot;
use azalea_core::{delta::LpVec3, direction::Direction, entity_id::MinecraftEntityId};
use azalea_protocol::packets::game::{
    ClientboundGamePacket, c_add_entity::ClientboundAddEntity, c_remove_entities::ClientboundRemoveEntities,
};
use azalea_registry::builtin::EntityKind;
use uuid::Uuid;

use super::{
    UUID_PREFIX, data_packet,
    frames::{Frame, scan},
    metadata, paintings,
};

#[derive(Default)]
pub struct FrameSync {
    sent: BTreeMap<[i32; 3], (MinecraftEntityId, Frame)>,
}

impl FrameSync {
    /// Spawns, updates and removes entities to match the frames in the bot's block entities. `next_id` hands out Java ids.
    pub fn poll(&mut self, bot: &Bot, next_id: &mut i32) -> Vec<ClientboundGamePacket> {
        let now = scan(bot);
        let mut out = Vec::new();
        let gone: Vec<[i32; 3]> = self
            .sent
            .iter()
            .filter(|(pos, (_, sent))| now.get(*pos).is_none_or(|f| (f.direction, f.glow) != (sent.direction, sent.glow)))
            .map(|(pos, _)| *pos)
            .collect();
        if !gone.is_empty() {
            let entity_ids = gone.iter().filter_map(|pos| self.sent.remove(pos)).map(|(id, _)| id).collect();
            out.push(ClientboundGamePacket::RemoveEntities(ClientboundRemoveEntities { entity_ids }));
        }
        for (pos, frame) in now {
            match self.sent.get_mut(&pos) {
                Some((id, sent)) => {
                    let update = metadata::changed(&sent.data(), &frame.data());
                    if !update.is_empty() {
                        tracing::debug!(target: "frames", ?pos, ?frame, "frame changed");
                    }
                    out.extend(data_packet(*id, update));
                    *sent = frame;
                }
                None => {
                    let id = MinecraftEntityId(*next_id);
                    *next_id += 1;
                    tracing::debug!(target: "frames", ?pos, ?frame, "frame");
                    out.push(ClientboundGamePacket::AddEntity(spawn(id, pos, &frame)));
                    out.extend(data_packet(id, frame.data()));
                    self.sent.insert(pos, (id, frame));
                }
            }
        }
        out
    }

    pub fn entity_ids(&self) -> impl Iterator<Item = MinecraftEntityId> + '_ {
        self.sent.values().map(|(id, _)| *id)
    }

    /// The Bedrock maps in the frames sent.
    pub fn maps(&self) -> impl Iterator<Item = i64> + '_ {
        self.sent.values().filter_map(|(_, f)| f.map)
    }

    /// The block a frame entity hangs in, and the way it faces.
    pub fn block_of(&self, id: MinecraftEntityId) -> Option<([i32; 3], Direction)> {
        self.sent.iter().find(|(_, (sent, _))| *sent == id).map(|(pos, (_, f))| (*pos, f.direction))
    }
}

fn spawn(id: MinecraftEntityId, pos: [i32; 3], frame: &Frame) -> ClientboundAddEntity {
    let packed = (pos[0] as u64 & 0x3FF_FFFF) << 38 | (pos[2] as u64 & 0x3FF_FFFF) << 12 | (pos[1] as u64 & 0xFFF);
    ClientboundAddEntity {
        id,
        uuid: Uuid::from_u64_pair(UUID_PREFIX | 1, packed),
        entity_type: if frame.glow { EntityKind::GlowItemFrame } else { EntityKind::ItemFrame },
        position: frame.position.clone(),
        movement: LpVec3::Zero,
        x_rot: 0,
        y_rot: 0,
        y_head_rot: 0,
        data: paintings::data_3d(frame.direction),
    }
}
