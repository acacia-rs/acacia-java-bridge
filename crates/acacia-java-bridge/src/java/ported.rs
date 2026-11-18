//! The seam between azalea's play packets and acacia-java-proto's. Kinds acacia covers are built as its types and
//! written as raw frames; everything else is still an azalea packet. A packet type joins the seam with one line below.

use acacia_java_proto::{
    Wire,
    ids::play::clientbound as id,
    server::{
        Empty,
        frame::encode_packet,
        play::chunks::{
            batch::{ChunkBatchFinished, SetChunkCacheCenter, SetChunkCacheRadius},
            blocks::{BlockDestruction, BlockEntityData, BlockEvent, BlockUpdate, SectionBlocksUpdate},
            chunk_packet::{ForgetLevelChunk, LevelChunkWithLight, LightUpdate},
            effects::{LevelEvent, Sound, SoundEntity, StopSound},
            particles::LevelParticles,
            world::{GameEvent, Login, PlayerPosition, Respawn, SetDefaultSpawnPosition, SetTime},
            world_border::{InitializeBorder, SetBorderCenter, SetBorderLerpSize, SetBorderSize, SetBorderWarningDelay, SetBorderWarningDistance},
        },
    },
};

use super::io::Outgoing;

/// A body with its own `play/clientbound` id. Types shared by several packets (`Empty`) have none: see [`Outgoing::acacia`].
pub trait Clientbound: Wire {
    const ID: i32;
}

macro_rules! clientbound {
    ($($ty:ty => $id:ident),* $(,)?) => {
        $(impl Clientbound for $ty {
            const ID: i32 = id::$id;
        })*
    };
}

clientbound! {
    LevelChunkWithLight => LEVEL_CHUNK_WITH_LIGHT,
    ForgetLevelChunk => FORGET_LEVEL_CHUNK,
    LightUpdate => LIGHT_UPDATE,
    BlockUpdate => BLOCK_UPDATE,
    SectionBlocksUpdate => SECTION_BLOCKS_UPDATE,
    BlockEntityData => BLOCK_ENTITY_DATA,
    BlockEvent => BLOCK_EVENT,
    BlockDestruction => BLOCK_DESTRUCTION,
    ChunkBatchFinished => CHUNK_BATCH_FINISHED,
    SetChunkCacheCenter => SET_CHUNK_CACHE_CENTER,
    SetChunkCacheRadius => SET_CHUNK_CACHE_RADIUS,
    Login => LOGIN,
    Respawn => RESPAWN,
    PlayerPosition => PLAYER_POSITION,
    GameEvent => GAME_EVENT,
    SetTime => SET_TIME,
    SetDefaultSpawnPosition => SET_DEFAULT_SPAWN_POSITION,
    InitializeBorder => INITIALIZE_BORDER,
    SetBorderCenter => SET_BORDER_CENTER,
    SetBorderLerpSize => SET_BORDER_LERP_SIZE,
    SetBorderSize => SET_BORDER_SIZE,
    SetBorderWarningDelay => SET_BORDER_WARNING_DELAY,
    SetBorderWarningDistance => SET_BORDER_WARNING_DISTANCE,
    LevelEvent => LEVEL_EVENT,
    LevelParticles => LEVEL_PARTICLES,
    Sound => SOUND,
    SoundEntity => SOUND_ENTITY,
    StopSound => STOP_SOUND,
}

impl<P: Clientbound> From<P> for Outgoing {
    fn from(packet: P) -> Self {
        Outgoing::acacia(P::ID, &packet)
    }
}

impl Outgoing {
    pub fn acacia(id: i32, body: &impl Wire) -> Self {
        Self::Frame(encode_packet(id, body))
    }

    pub fn chunk_batch_start() -> Self {
        Self::acacia(id::CHUNK_BATCH_START, &Empty {})
    }
}
