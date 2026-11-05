//! Player status the Java HUD shows: mob effects, attributes (hearts, speed, absorption) and the world spawn
//! the compass points at. `Tracker` keeps what only raw Bedrock packets say and outlives Java levels;
//! `StatusSync` is per level and resends everything after a `Respawn`.

mod attributes;
mod effects;

use acacia_bot::{
    Bot,
    proto::{
        Packet, RawPacket,
        packets::{SetSpawnPosition, SetSpawnPositionSpawnType, UpdateAttributes},
    },
};
use azalea_core::position::{BlockPos, GlobalPos};
use azalea_protocol::packets::game::{ClientboundGamePacket, c_set_default_spawn_position::ClientboundSetDefaultSpawnPosition};
use azalea_registry::identifier::Identifier;

use self::{attributes::AttributeSync, effects::EffectSync};

const ABSORPTION: &str = "minecraft:absorption";
/// What BDS puts in every coordinate of a spawn it has not set (live, 1.26.52): the Java client keeps its default.
const UNSET: i32 = i32::MIN;

/// The Bedrock packets `Tracker` reads, for the bot's subscription.
pub const PACKETS: [u32; 2] = [SetSpawnPosition::ID, UpdateAttributes::ID];

pub struct Tracker {
    world_spawn: Option<BlockPos>,
    absorption: f32,
}

impl Tracker {
    /// `StartGame` names the world spawn, which acacia keeps in `spawn_position` until a bed overrides it.
    pub fn new(bot: &Bot) -> Self {
        let spawn = bot.state().player.spawn_position.as_ref().filter(|s| s.x != UNSET);
        Self { world_spawn: spawn.map(|s| BlockPos::new(s.x, s.y, s.z)), absorption: 0.0 }
    }

    pub fn observe(&mut self, packet: &RawPacket, bot: &Bot) {
        match packet.id {
            SetSpawnPosition::ID => {
                let Ok(p) = packet.decode::<SetSpawnPosition>() else { return };
                if p.spawn_type == SetSpawnPositionSpawnType::World {
                    let at = p.player_position;
                    self.world_spawn = Some(BlockPos::new(at.x, at.y, at.z));
                }
            }
            UpdateAttributes::ID => {
                let Ok(p) = packet.decode::<UpdateAttributes>() else { return };
                if p.runtime_entity_id == bot.state().player.runtime_entity_id {
                    if let Some(a) = p.attributes.iter().find(|a| a.name == ABSORPTION) {
                        self.absorption = a.current;
                    }
                }
            }
            _ => {}
        }
    }
}

#[derive(Default)]
pub struct StatusSync {
    effects: EffectSync,
    attributes: AttributeSync,
    spawn: Option<BlockPos>,
}

impl StatusSync {
    pub fn poll(&mut self, bot: &Bot, tracker: &Tracker) -> Vec<ClientboundGamePacket> {
        let mut out = self.effects.poll(bot.state().player.effects.iter());
        out.extend(self.attributes.poll(bot, tracker.absorption));
        if let Some(pos) = tracker.world_spawn.filter(|p| self.spawn != Some(*p)) {
            self.spawn = Some(pos);
            out.push(spawn_packet(pos));
        }
        out
    }
}

/// Bedrock's compass only points in the overworld, which is also where Java's does: the position is named there.
fn spawn_packet(pos: BlockPos) -> ClientboundGamePacket {
    let global_pos = GlobalPos { dimension: Identifier::new("minecraft:overworld"), pos };
    ClientboundGamePacket::SetDefaultSpawnPosition(ClientboundSetDefaultSpawnPosition { global_pos, yaw: 0.0, pitch: 0.0 })
}
