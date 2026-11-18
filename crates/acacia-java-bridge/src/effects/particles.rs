//! Bedrock particles → Java `LevelParticles`: named ones (`/particle`), `AddParticle*` level events, the level
//! events that are one particle and the block-state ones (chips). A block break is Java's own level event 2001
//! (particles and sound).

use acacia_anvil::mapping;
use acacia_bot::{
    Bot,
    proto::{
        packets::{LevelEvent, LevelEventEvent, SpawnParticleEffect},
        types::Vec3f,
    },
};
use acacia_java_proto::{
    VarInt,
    actions::BlockPos,
    server::play::chunks::{effects::LevelEvent as WireLevelEvent, particles::{LevelParticles, RANDOMIZATION_DEFAULT}},
};
use azalea_block::BlockState;
use azalea_entity::particle::{BlockParticle, Particle};

use super::{
    java_particle,
    sounds::{Miss, block_name},
    table::{TABLES, norm},
};
use crate::java::io::Outgoing;

/// Java's `LevelEvent` for a block breaking: the block state's particles and break sound.
const BLOCK_BREAK: i32 = 2001;
const POTION_SPLASH: i32 = 2002;
/// Chips of a block being punched: how many, and how far they scatter.
const PUNCH_CHIPS: (u32, f32) = (4, 0.25);
const NO_SOUND_BREAK_CHIPS: (u32, f32) = (12, 0.3);

/// How a particle is emitted: `count` of them within `spread` blocks of the position.
#[derive(Clone, Copy)]
pub struct Burst {
    pub count: u32,
    pub spread: f32,
}

impl Burst {
    pub const ONE: Burst = Burst { count: 1, spread: 0.0 };
}

pub fn named(p: &SpawnParticleEffect) -> Result<Outgoing, Miss> {
    let kind = *TABLES.pid.get(p.particle_name.as_str()).ok_or_else(|| format!("particle {}", p.particle_name))?;
    particle(Particle::from(kind), &p.position, Burst::ONE)
}

/// `None` for level events that are not particles or block breaks.
pub fn level_event(bot: &Bot, p: &LevelEvent) -> Option<Result<Outgoing, Miss>> {
    if p.event == LevelEventEvent::ParticleDestroy {
        return Some(block_break(bot, p));
    }
    if p.event == LevelEventEvent::ParticleSplash && p.data != 0 {
        return Some(Ok(potion_splash(p)));
    }
    let name = format!("{:?}", p.event);
    if let Some(burst) = chips(&name) {
        return Some(block_chips(bot, p, burst));
    }
    let (kind, wanted) = match name.strip_prefix("AddParticle") {
        Some(rest) => (TABLES.pevent.get(norm(rest).as_str()), true),
        None => (TABLES.lparticle.get(name.as_str()), false),
    };
    match kind {
        Some(kind) => Some(particle(Particle::from(*kind), &p.position, Burst::ONE)),
        None => wanted.then(|| Err(format!("level event {name}"))),
    }
}

/// The events whose particles are the block's own.
fn chips(event: &str) -> Option<Burst> {
    let (count, spread) = match event {
        "AddParticleTerrain" => return Some(Burst::ONE),
        "ParticleDestroyBlockNoSound" => NO_SOUND_BREAK_CHIPS,
        e if e.starts_with("ParticlePunchBlock") => PUNCH_CHIPS,
        _ => return None,
    };
    Some(Burst { count, spread })
}

/// The Java state of the block the server's id names.
fn java_state(bot: &Bot, wire: i32) -> Result<BlockState, Miss> {
    let name = block_name(bot, wire).ok_or("block event: unknown block")?;
    let state = mapping::java().state(&name, &[]).and_then(|s| BlockState::try_from(u32::from(s)).ok());
    state.ok_or_else(|| format!("block event {name}"))
}

fn block_chips(bot: &Bot, p: &LevelEvent, burst: Burst) -> Result<Outgoing, Miss> {
    let block_state = java_state(bot, p.data)?;
    particle(Particle::Block(BlockParticle { block_state }), &p.position, burst)
}

fn block_of(at: &Vec3f) -> BlockPos {
    BlockPos([at.x.floor() as i32, at.y.floor() as i32, at.z.floor() as i32])
}

fn level_event_packet(event: i32, at: &Vec3f, data: i32) -> Outgoing {
    WireLevelEvent { event, pos: block_of(at), data, global: false }.into()
}

/// Bedrock's data is the potion colour as ARGB; Java's event of the same number takes RGB and adds the glass sound.
fn potion_splash(p: &LevelEvent) -> Outgoing {
    level_event_packet(POTION_SPLASH, &p.position, p.data & 0x00FF_FFFF)
}

fn block_break(bot: &Bot, p: &LevelEvent) -> Result<Outgoing, Miss> {
    Ok(level_event_packet(BLOCK_BREAK, &p.position, i32::from(java_state(bot, p.data)?.id())))
}

pub fn particle(particle: Particle, at: &Vec3f, burst: Burst) -> Result<Outgoing, Miss> {
    let max_speed = if burst.count > 1 { 0.05 } else { 0.0 };
    Ok(LevelParticles {
        particle: java_particle::convert(&particle)?,
        override_limiter: false,
        always_show: false,
        x: at.x.into(),
        y: at.y.into(),
        z: at.z.into(),
        x_dist: burst.spread,
        y_dist: burst.spread,
        z_dist: burst.spread,
        x_max_speed: max_speed,
        y_max_speed: max_speed,
        z_max_speed: max_speed,
        count: VarInt(burst.count as i32),
        randomization: VarInt(RANDOMIZATION_DEFAULT),
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_chip_events() {
        assert_eq!(chips("AddParticleTerrain").map(|b| b.count), Some(1));
        assert_eq!(chips("ParticlePunchBlockNorth").map(|b| b.count), Some(PUNCH_CHIPS.0));
        assert_eq!(chips("ParticleDestroyBlockNoSound").map(|b| b.count), Some(NO_SOUND_BREAK_CHIPS.0));
        assert!(chips("ParticleDestroy").is_none());
    }
}
