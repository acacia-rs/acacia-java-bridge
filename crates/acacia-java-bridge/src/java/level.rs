//! Everything the client keeps per level. A `Respawn` gives the client a new, empty level, so the bridge
//! rebuilds this and resends it all; the tab list and movement outlive it.

use acacia_bot::Bot;
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_game_event::{ClientboundGameEvent, EventType},
    c_set_chunk_cache_center::ClientboundSetChunkCacheCenter,
};

use super::recorded::Registries;
use crate::{
    entities::EntitySync, inventory::InventorySync, players::PlayerListSync, time::TimeSync, vitals::VitalsSync,
};

pub struct LevelSync {
    center: (i32, i32),
    time: TimeSync,
    entities: EntitySync,
    pub inventory: InventorySync,
    vitals: VitalsSync,
}

impl LevelSync {
    /// With the packets that open the level: the chunk centre and the wait for its chunks.
    pub fn new(bot: &Bot, registries: &Registries) -> anyhow::Result<(Self, [ClientboundGamePacket; 2])> {
        let center = chunk_of(bot);
        let wait = ClientboundGamePacket::GameEvent(ClientboundGameEvent { event: EventType::WaitForLevelChunks, param: 0.0 });
        let level = Self {
            center,
            time: TimeSync::new(registries)?,
            entities: EntitySync::new(),
            inventory: InventorySync::new(),
            vitals: VitalsSync::default(),
        };
        Ok((level, [wait, center_packet(center)]))
    }

    pub fn poll(&mut self, bot: &Bot, players: &PlayerListSync) -> Vec<ClientboundGamePacket> {
        let mut out = Vec::new();
        if chunk_of(bot) != self.center {
            self.center = chunk_of(bot);
            out.push(center_packet(self.center));
        }
        out.extend(self.time.poll(bot));
        out.extend(self.entities.poll(bot, players));
        out.extend(self.inventory.poll(bot));
        out.extend(self.vitals.poll(bot));
        out
    }
}

fn chunk_of(bot: &Bot) -> (i32, i32) {
    let p = &bot.state().player.position;
    ((p.x.floor() as i32) >> 4, (p.z.floor() as i32) >> 4)
}

fn center_packet((x, z): (i32, i32)) -> ClientboundGamePacket {
    ClientboundGamePacket::SetChunkCacheCenter(ClientboundSetChunkCacheCenter { x, z })
}
