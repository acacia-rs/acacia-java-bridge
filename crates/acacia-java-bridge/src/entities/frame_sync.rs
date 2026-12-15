//! The Java `item_frame` entities the client holds, diffed against the frames `frames::scan` finds.

use std::collections::BTreeMap;

use acacia_bot::Bot;
use acacia_java_proto::actions::Direction;
use uuid::Uuid;

use crate::{
    jtypes::MinecraftEntityId,
    registry::{EntityKind, ItemKind},
};

use super::{
    UUID_PREFIX,
    frames::{Frame, scan},
    metadata,
    packets::{self, add_entity, data_3d},
};
use crate::java::io::Outgoing;

#[derive(Default)]
pub struct FrameSync {
    sent: BTreeMap<[i32; 3], (MinecraftEntityId, Frame)>,
}

impl FrameSync {
    /// Spawns, updates and removes entities to match the frames in the bot's block entities. `next_id` hands out Java ids.
    pub fn poll(&mut self, bot: &Bot, next_id: &mut i32) -> Vec<Outgoing> {
        let now = scan(bot);
        let mut out = Vec::new();
        let gone: Vec<[i32; 3]> = self
            .sent
            .iter()
            .filter(|(pos, (_, sent))| now.get(*pos).is_none_or(|f| (f.direction, f.glow) != (sent.direction, sent.glow)))
            .map(|(pos, _)| *pos)
            .collect();
        if !gone.is_empty() {
            out.push(packets::remove(gone.iter().filter_map(|pos| self.sent.remove(pos)).map(|(id, _)| id)));
        }
        for (pos, frame) in now {
            match self.sent.get_mut(&pos) {
                Some((id, sent)) => {
                    let update = metadata::changed(&sent.data(), &frame.data());
                    if !update.is_empty() {
                        let item = frame.item.as_ref().and_then(|s| ItemKind::from_id(s.item)).map(ItemKind::name);
                        tracing::debug!(target: "frames", ?pos, ?item, ?frame, "frame changed");
                    }
                    out.extend(packets::data(*id, update));
                    *sent = frame;
                }
                None => {
                    let id = MinecraftEntityId(*next_id);
                    *next_id += 1;
                    tracing::debug!(target: "frames", ?pos, ?frame, "frame");
                    out.push(spawn(id, pos, &frame).into());
                    out.extend(packets::data(id, frame.data()));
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

fn spawn(id: MinecraftEntityId, pos: [i32; 3], frame: &Frame) -> acacia_java_proto::server::play::entities::spawn::AddEntity {
    let packed = (pos[0] as u64 & 0x3FF_FFFF) << 38 | (pos[2] as u64 & 0x3FF_FFFF) << 12 | (pos[1] as u64 & 0xFFF);
    let kind = EntityKind::named(if frame.glow { "glow_item_frame" } else { "item_frame" });
    add_entity(id, Uuid::from_u64_pair(UUID_PREFIX | 1, packed), kind, &frame.position, [0; 3], data_3d(frame.direction))
}
