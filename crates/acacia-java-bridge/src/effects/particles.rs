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
use azalea_block::BlockState;
use azalea_core::position::{BlockPos, Vec3};
use azalea_entity::particle::{BlockParticle, Particle};
use azalea_protocol::packets::game::{
    ClientboundGamePacket, c_level_event::ClientboundLevelEvent, c_level_particles::ClientboundLevelParticles,
};

use super::{
    sounds::{Miss, block_name},
    table::{TABLES, norm},
};

/// Java's `LevelEvent` for a block breaking: the block state's particles and break sound.
const BLOCK_BREAK: u32 = 2001;
const POTION_SPLASH: u32 = 2002;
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

pub fn named(p: &SpawnParticleEffect) -> Result<ClientboundGamePacket, Miss> {
    let kind = *TABLES.pid.get(p.particle_name.as_str()).ok_or_else(|| format!("particle {}", p.particle_name))?;
    Ok(particle(Particle::from(kind), &p.position, Burst::ONE))
}

/// `None` for level events that are not particles or block breaks.
pub fn level_event(bot: &Bot, p: &LevelEvent) -> Option<Result<ClientboundGamePacket, Miss>> {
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
        Some(kind) => Some(Ok(particle(Particle::from(*kind), &p.position, Burst::ONE))),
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

fn block_chips(bot: &Bot, p: &LevelEvent, burst: Burst) -> Result<ClientboundGamePacket, Miss> {
    let block_state = java_state(bot, p.data)?;
    Ok(particle(Particle::Block(BlockParticle { block_state }), &p.position, burst))
}

/// Bedrock's data is the potion colour as ARGB; Java's event of the same number takes RGB and adds the glass sound.
fn potion_splash(p: &LevelEvent) -> ClientboundGamePacket {
    let pos = BlockPos::new(p.position.x.floor() as i32, p.position.y.floor() as i32, p.position.z.floor() as i32);
    let data = p.data as u32 & 0x00FF_FFFF;
    ClientboundGamePacket::LevelEvent(ClientboundLevelEvent { event_type: POTION_SPLASH, pos, data, global_event: false })
}

fn block_break(bot: &Bot, p: &LevelEvent) -> Result<ClientboundGamePacket, Miss> {
    let data = u32::from(java_state(bot, p.data)?.id());
    let pos = BlockPos::new(p.position.x.floor() as i32, p.position.y.floor() as i32, p.position.z.floor() as i32);
    Ok(ClientboundGamePacket::LevelEvent(ClientboundLevelEvent { event_type: BLOCK_BREAK, pos, data, global_event: false }))
}

pub fn particle(particle: Particle, at: &Vec3f, burst: Burst) -> ClientboundGamePacket {
    ClientboundGamePacket::LevelParticles(ClientboundLevelParticles {
        override_limiter: false,
        always_show: false,
        pos: Vec3 { x: at.x.into(), y: at.y.into(), z: at.z.into() },
        x_dist: burst.spread,
        y_dist: burst.spread,
        z_dist: burst.spread,
        max_speed: if burst.count > 1 { 0.05 } else { 0.0 },
        count: burst.count,
        particle,
    })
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
