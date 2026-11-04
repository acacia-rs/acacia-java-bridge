//! Packets whose azalea encoding (rev 8041a14) disagrees with vanilla 26.3, written as raw frames.

use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, AzBufVar, BufReadError};
use azalea_core::{entity_id::MinecraftEntityId, game_type::GameMode, position::GlobalPos};
use azalea_entity::particle::Particle;
use azalea_protocol::packets::{ProtocolPacket, game::{ClientboundGamePacket, c_level_particles::ClientboundLevelParticles}};
use azalea_registry::{data::DimensionKind, identifier::Identifier};

/// `play/clientbound` ids in the 26.3 server's reports/packets.json.
const LOGIN_ID: u32 = 50;
const RESPAWN_ID: u32 = 84;

/// azalea's `ClientboundLogin`, except for the spawn info's [`OptionalGameMode`].
#[derive(AzBuf, Clone, Debug)]
pub struct Login {
    pub player_id: MinecraftEntityId,
    pub hardcore: bool,
    pub levels: Vec<Identifier>,
    #[var]
    pub max_players: i32,
    #[var]
    pub chunk_radius: u32,
    #[var]
    pub simulation_distance: u32,
    pub reduced_debug_info: bool,
    pub show_death_screen: bool,
    pub do_limited_crafting: bool,
    pub spawn: SpawnInfo,
    pub online_mode: bool,
    pub enforces_secure_chat: bool,
}

/// azalea's `ClientboundRespawn`, likewise. The client starts a new, empty level on it.
#[derive(AzBuf, Clone, Debug)]
pub struct Respawn {
    pub spawn: SpawnInfo,
    /// Bit 1 keeps attributes, bit 2 entity data.
    pub data_to_keep: u8,
}

/// Vanilla's `CommonPlayerSpawnInfo`.
#[derive(AzBuf, Clone, Debug)]
pub struct SpawnInfo {
    pub dimension_type: DimensionKind,
    pub dimension: Identifier,
    pub seed: i64,
    pub game_type: GameMode,
    pub previous_game_type: OptionalGameMode,
    pub is_debug: bool,
    pub is_flat: bool,
    pub last_death_location: Option<GlobalPos>,
    #[var]
    pub portal_cooldown: u32,
    #[var]
    pub sea_level: i32,
}

impl Login {
    pub fn frame(&self) -> io::Result<Vec<u8>> {
        frame(LOGIN_ID, self)
    }
}

impl Respawn {
    pub fn frame(&self) -> io::Result<Vec<u8>> {
        frame(RESPAWN_ID, self)
    }
}

/// Vanilla's `ClientboundLevelParticlesPacket`: the particle comes first, then three max speeds and a
/// randomization type. azalea's layout is the older one (particle last, one max speed, `count` fixed-width).
#[derive(AzBuf)]
struct LevelParticles {
    particle: Particle,
    override_limiter: bool,
    always_show: bool,
    x: f64,
    y: f64,
    z: f64,
    x_dist: f32,
    y_dist: f32,
    z_dist: f32,
    x_max_speed: f32,
    y_max_speed: f32,
    z_max_speed: f32,
    #[var]
    count: u32,
    /// 0 is `DEFAULT`, which vanilla's short constructor uses.
    #[var]
    randomization: u32,
}

/// The frame for azalea's packet; the id is azalea's, which agrees with 26.3.
pub fn level_particles_frame(p: &ClientboundLevelParticles) -> io::Result<Vec<u8>> {
    let id = ClientboundGamePacket::LevelParticles(p.clone()).id();
    let wire = LevelParticles {
        particle: p.particle.clone(),
        override_limiter: p.override_limiter,
        always_show: p.always_show,
        x: p.pos.x,
        y: p.pos.y,
        z: p.pos.z,
        x_dist: p.x_dist,
        y_dist: p.y_dist,
        z_dist: p.z_dist,
        x_max_speed: p.max_speed,
        y_max_speed: p.max_speed,
        z_max_speed: p.max_speed,
        count: p.count,
        randomization: 0,
    };
    frame(id, &wire)
}

fn frame(id: u32, packet: &impl AzBuf) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    id.azalea_write_var(&mut buf)?;
    packet.azalea_write(&mut buf)?;
    Ok(buf)
}

/// Vanilla's `GameType.OPTIONAL_STREAM_CODEC`: VarInt, 0 = none, else id + 1. azalea writes an i8 (-1 = none).
#[derive(Clone, Copy, Debug)]
pub struct OptionalGameMode(pub Option<GameMode>);

impl AzBuf for OptionalGameMode {
    fn azalea_read(buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let id = u32::azalea_read_var(buf)?;
        Ok(Self(id.checked_sub(1).and_then(|id| GameMode::from_id(id as u8))))
    }

    fn azalea_write(&self, buf: &mut impl Write) -> io::Result<()> {
        self.0.map_or(0, |mode| mode.to_id() as u32 + 1).azalea_write_var(buf)
    }
}

#[cfg(test)]
mod tests {
    use azalea_core::position::Vec3;

    use super::*;

    /// Field order of vanilla's `ClientboundLevelParticlesPacket.STREAM_CODEC` (javap, 26.3), read back by hand.
    #[test]
    fn level_particles_is_the_vanilla_layout() {
        let p = ClientboundLevelParticles {
            override_limiter: false,
            always_show: true,
            pos: Vec3 { x: 1.0, y: 2.0, z: 3.0 },
            x_dist: 0.5,
            y_dist: 0.25,
            z_dist: 0.125,
            max_speed: 0.05,
            count: 300,
            particle: Particle::Heart,
        };
        let frame = level_particles_frame(&p).unwrap();
        let mut c = Cursor::new(&frame[..]);
        assert_eq!(u32::azalea_read_var(&mut c).unwrap(), ClientboundGamePacket::LevelParticles(p).id());
        assert_eq!(Particle::azalea_read(&mut c).unwrap(), Particle::Heart);
        assert_eq!((bool::azalea_read(&mut c).unwrap(), bool::azalea_read(&mut c).unwrap()), (false, true));
        assert_eq!([f64::azalea_read(&mut c).unwrap(), f64::azalea_read(&mut c).unwrap(), f64::azalea_read(&mut c).unwrap()], [1.0, 2.0, 3.0]);
        let floats: Vec<f32> = (0..6).map(|_| f32::azalea_read(&mut c).unwrap()).collect();
        assert_eq!(floats, [0.5, 0.25, 0.125, 0.05, 0.05, 0.05]);
        assert_eq!(u32::azalea_read_var(&mut c).unwrap(), 300);
        assert_eq!(u32::azalea_read_var(&mut c).unwrap(), 0);
        assert_eq!(c.position() as usize, frame.len());
    }
}
