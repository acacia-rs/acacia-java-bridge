//! Packets whose azalea encoding (rev 8041a14) disagrees with vanilla 26.3, written as raw frames.
//! The audit table is docs/PROTOCOL_AUDIT.md; particles are in `particles.rs`.

use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, AzBufVar, BufReadError};
use azalea_core::{entity_id::MinecraftEntityId, game_type::GameMode, position::GlobalPos};
use azalea_registry::{data::DimensionKind, identifier::Identifier};

/// `play/clientbound` ids in the 26.3 server's reports/packets.json.
const LOGIN_ID: u32 = 50;
const RESPAWN_ID: u32 = 84;
const FORGET_LEVEL_CHUNK_ID: u32 = 38;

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

/// Vanilla's `ClientboundForgetLevelChunkPacket`: `ChunkPos.pack`, x in the low 32 bits and z in the high ones.
/// azalea sign-extends x, so a negative x overwrites z with all ones.
pub fn forget_level_chunk_frame(x: i32, z: i32) -> io::Result<Vec<u8>> {
    frame(FORGET_LEVEL_CHUNK_ID, &(u64::from(x as u32) | (u64::from(z as u32) << 32)))
}

pub(super) fn frame(id: u32, packet: &impl AzBuf) -> io::Result<Vec<u8>> {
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
    use azalea_core::position::ChunkPos;
    use azalea_protocol::packets::{ProtocolPacket, game::{ClientboundGamePacket, c_forget_level_chunk::ClientboundForgetLevelChunk}};

    use super::*;

    /// Vanilla 26.3: `writeChunkPos` is one long, `(x & 0xFFFFFFFF) | (z & 0xFFFFFFFF) << 32` (javap, `ChunkPos.pack`).
    #[test]
    fn forget_level_chunk_packs_like_vanilla() {
        for (x, z) in [(3, 5), (-1, 5), (7, -2), (-300, -9)] {
            let frame = forget_level_chunk_frame(x, z).unwrap();
            let mut c = Cursor::new(&frame[..]);
            let azalea_id = ClientboundGamePacket::ForgetLevelChunk(ClientboundForgetLevelChunk { pos: ChunkPos::new(x, z) }).id();
            assert_eq!(u32::azalea_read_var(&mut c).unwrap(), azalea_id);
            let long = u64::azalea_read(&mut c).unwrap();
            assert_eq!(((long & 0xFFFF_FFFF) as u32 as i32, (long >> 32) as u32 as i32), (x, z));
            assert_eq!(c.position() as usize, frame.len());
        }
    }

    /// The bug the hand-written frame avoids: azalea's own encoding of a negative x loses z.
    #[test]
    fn azalea_forget_level_chunk_mangles_negative_x() {
        let mut buf = Vec::new();
        ClientboundForgetLevelChunk { pos: ChunkPos::new(-1, 5) }.azalea_write(&mut buf).unwrap();
        let long = u64::from_be_bytes(buf[..8].try_into().unwrap());
        assert_ne!((long >> 32) as u32, 5);
    }
}
