//! Bedrock particles → Java `LevelParticles`: named ones (`/particle`), `AddParticle*` level events and the
//! level events that are one particle. A block break is Java's own level event 2001 (particles and sound).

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
use azalea_entity::particle::Particle;
use azalea_protocol::packets::game::{
    ClientboundGamePacket, c_level_event::ClientboundLevelEvent, c_level_particles::ClientboundLevelParticles,
};
use azalea_registry::builtin::ParticleKind;

use super::{
    sounds::{Miss, block_name},
    table::{TABLES, norm},
};

/// Java's `LevelEvent` for a block breaking: the block state's particles and break sound.
const BLOCK_BREAK: u32 = 2001;

pub fn named(p: &SpawnParticleEffect) -> Result<ClientboundGamePacket, Miss> {
    let kind = *TABLES.pid.get(p.particle_name.as_str()).ok_or_else(|| format!("particle {}", p.particle_name))?;
    Ok(particle(kind, &p.position))
}

/// `None` for level events that are not particles or block breaks.
pub fn level_event(bot: &Bot, p: &LevelEvent) -> Option<Result<ClientboundGamePacket, Miss>> {
    if p.event == LevelEventEvent::ParticleDestroy {
        return Some(block_break(bot, p));
    }
    let name = format!("{:?}", p.event);
    let (kind, wanted) = match name.strip_prefix("AddParticle") {
        Some(rest) => (TABLES.pevent.get(norm(rest).as_str()), true),
        None => (TABLES.lparticle.get(name.as_str()), false),
    };
    match kind {
        Some(kind) => Some(Ok(particle(*kind, &p.position))),
        None => wanted.then(|| Err(format!("level event {name}"))),
    }
}

fn block_break(bot: &Bot, p: &LevelEvent) -> Result<ClientboundGamePacket, Miss> {
    let name = block_name(bot, p.data).ok_or("block break: unknown block")?;
    let state = mapping::java().state(&name, &[]).and_then(|s| BlockState::try_from(u32::from(s)).ok());
    let state = state.ok_or_else(|| format!("block break {name}"))?;
    let pos = BlockPos::new(p.position.x.floor() as i32, p.position.y.floor() as i32, p.position.z.floor() as i32);
    let data = u32::from(state.id());
    Ok(ClientboundGamePacket::LevelEvent(ClientboundLevelEvent { event_type: BLOCK_BREAK, pos, data, global_event: false }))
}

fn particle(kind: ParticleKind, at: &Vec3f) -> ClientboundGamePacket {
    ClientboundGamePacket::LevelParticles(ClientboundLevelParticles {
        override_limiter: false,
        always_show: false,
        pos: Vec3 { x: at.x.into(), y: at.y.into(), z: at.z.into() },
        x_dist: 0.0,
        y_dist: 0.0,
        z_dist: 0.0,
        max_speed: 0.0,
        count: 1,
        particle: Particle::from(kind),
    })
}
