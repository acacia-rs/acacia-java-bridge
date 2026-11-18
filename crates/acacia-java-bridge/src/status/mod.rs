//! Player status the Java HUD shows: mob effects, attributes (hearts, speed, absorption) and the world spawn
//! the compass points at. `Tracker` keeps what only raw Bedrock packets say and outlives Java levels;
//! `StatusSync` is per level and resends everything after a `Respawn`.

mod attributes;
mod effects;
mod entity_effects;
mod marks;

use acacia_bot::{
    Bot,
    proto::{
        Packet, RawPacket,
        packets::{MobEffect, SetSpawnPosition, SetSpawnPositionSpawnType, UpdateAttributes},
    },
};
use acacia_java_proto::{
    actions::BlockPos as WireBlockPos, server::play::chunks::world::SetDefaultSpawnPosition, types::GlobalPos as WireGlobalPos,
};
use azalea_core::position::{BlockPos, GlobalPos};
use azalea_registry::identifier::Identifier;

use crate::{java::io::Outgoing, maps::{self, Details}};
pub use self::entity_effects::EntityEffects;
use self::{attributes::AttributeSync, effects::EffectSync, marks::Marks};

const ABSORPTION: &str = "minecraft:absorption";
/// What BDS puts in every coordinate of a spawn it has not set (live, 1.26.52): the Java client keeps its default.
const UNSET: i32 = i32::MIN;

/// The Bedrock packets `Tracker` reads, for the bot's subscription.
pub const PACKETS: [u32; 4] = [SetSpawnPosition::ID, UpdateAttributes::ID, MobEffect::ID, maps::DETAIL_PACKET];

pub struct Tracker {
    world_spawn: Option<BlockPos>,
    absorption: f32,
    marks: Marks,
    map_details: Details,
    alive: bool,
    death: Option<GlobalPos>,
}

impl Tracker {
    /// `StartGame` names the world spawn, which acacia keeps in `spawn_position` until a bed overrides it.
    pub fn new(bot: &Bot) -> Self {
        let spawn = bot.state().player.spawn_position.as_ref().filter(|s| s.x != UNSET);
        Self { world_spawn: spawn.map(|s| BlockPos::new(s.x, s.y, s.z)), absorption: 0.0,
            marks: Marks::default(),
            map_details: Details::default(),
            alive: true,
            death: None,
        }
    }

    pub fn marks(&self) -> &Marks {
        &self.marks
    }

    pub fn map_details(&self) -> &Details {
        &self.map_details
    }

    /// Where the player last died, for the recovery compass (Java reads it from `Login` and `Respawn`).
    pub fn last_death(&self) -> Option<&GlobalPos> {
        self.death.as_ref()
    }

    /// Notes the place of a death; call every tick, the player stands still on the death screen.
    pub fn track_life(&mut self, bot: &Bot) {
        let player = &bot.state().player;
        if self.alive && !player.alive {
            let at = &player.position;
            let dimension = dimension_id(bot);
            self.death = Some(GlobalPos { dimension, pos: BlockPos::new(at.x.floor() as i32, at.y.floor() as i32, at.z.floor() as i32) });
            tracing::debug!(target: "status", death = ?self.death, "died");
        }
        self.alive = player.alive;
    }

    pub fn observe(&mut self, packet: &RawPacket, bot: &Bot) {
        self.marks.observe(packet);
        self.map_details.observe(packet);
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
    pub fn poll(&mut self, bot: &Bot, tracker: &Tracker) -> Vec<Outgoing> {
        let effects = self.effects.poll(bot.state().player.runtime_entity_id, bot.state().player.effects.iter(), tracker.marks());
        let mut out: Vec<Outgoing> = effects.into_iter().map(Outgoing::from).collect();
        out.extend(self.attributes.poll(bot, tracker.absorption).into_iter().map(Outgoing::from));
        if let Some(pos) = tracker.world_spawn.filter(|p| self.spawn != Some(*p)) {
            self.spawn = Some(pos);
            out.push(spawn_packet(pos));
        }
        out
    }
}

fn dimension_id(bot: &Bot) -> Identifier {
    crate::java::dimension_identifier(bot)
}

/// Bedrock's compass only points in the overworld, which is also where Java's does: the position is named there.
fn spawn_packet(pos: BlockPos) -> Outgoing {
    let pos = WireBlockPos([pos.x, pos.y, pos.z]);
    SetDefaultSpawnPosition { pos: WireGlobalPos { dimension: "minecraft:overworld".into(), pos }, yaw: 0.0, pitch: 0.0 }.into()
}
