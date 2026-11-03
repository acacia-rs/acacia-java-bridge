//! Packets whose azalea encoding (rev 8041a14) disagrees with vanilla 26.3, written as raw frames.

use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, AzBufVar, BufReadError};
use azalea_core::{entity_id::MinecraftEntityId, game_type::GameMode, position::GlobalPos};
use azalea_registry::{data::DimensionKind, identifier::Identifier};

/// `play/clientbound/minecraft:login` in the 26.3 server's reports/packets.json.
const LOGIN_ID: u32 = 50;

/// azalea's `ClientboundLogin`, except for [`OptionalGameMode`].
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
    pub online_mode: bool,
    pub enforces_secure_chat: bool,
}

impl Login {
    pub fn frame(&self) -> io::Result<Vec<u8>> {
        let mut buf = Vec::new();
        LOGIN_ID.azalea_write_var(&mut buf)?;
        self.azalea_write(&mut buf)?;
        Ok(buf)
    }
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
