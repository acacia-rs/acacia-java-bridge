//! The seam between the bridge's packet values and acacia-java-proto's: each kind is built as acacia's type and
//! written as a raw frame. A packet type joins the seam with one line below.

use acacia_java_proto::{
    Wire,
    ids::play::clientbound as id,
    packets::{ClientboundAbilities, KeepAlive, SetPassengers, VehiclePose},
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
        config::{CustomPayload, Disconnect},
        play::session::{SwingAnimation, UpdateRecipes},
        play::containers::{
            BossEvent, ClearTitles, Commands, ContainerClose, ContainerSetContent, ContainerSetData, ContainerSetSlot, DeleteChat, DisguisedChat,
            MerchantOffers, OpenScreen, PlayerChat, ResetScore, SetActionBarText, SetCursorItem, SetDisplayObjective, SetExperience, SetHeldSlot,
            SetHealth, SetObjective, SetPlayerInventory, SetPlayerTeam, SetScore, SetSubtitleText, SetTitleText, SetTitlesAnimation, SystemChat, TabList,
        },
        play::entities::{
            data::SetEntityData,
            effects::{RemoveMobEffect, UpdateAttributes, UpdateMobEffect},
            movement::{EntityPositionSync, MoveEntityPos, MoveEntityPosRot, MoveEntityRot, RotateHead, SetEntityMotion, TeleportEntity},
            player_info::{PlayerInfoRemove, PlayerInfoUpdate},
            spawn::{AddEntity, RemoveEntities},
            status::{Animate, DamageEvent, EntityEvent, HurtAnimation, SetEquipment, TakeItemEntity},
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
    Disconnect => DISCONNECT,
    CustomPayload => CUSTOM_PAYLOAD,
    KeepAlive => KEEP_ALIVE,
    ClientboundAbilities => PLAYER_ABILITIES,
    SetPassengers => SET_PASSENGERS,
    VehiclePose => MOVE_VEHICLE,
    SwingAnimation => SWING_ANIMATION,
    UpdateRecipes => UPDATE_RECIPES,
    SetEntityData => SET_ENTITY_DATA,
    SetEquipment => SET_EQUIPMENT,
    OpenScreen => OPEN_SCREEN,
    ContainerSetContent => CONTAINER_SET_CONTENT,
    ContainerSetSlot => CONTAINER_SET_SLOT,
    SetCursorItem => SET_CURSOR_ITEM,
    SetPlayerInventory => SET_PLAYER_INVENTORY,
    MerchantOffers => MERCHANT_OFFERS,
    BossEvent => BOSS_EVENT,
    SetTitleText => SET_TITLE_TEXT,
    SetSubtitleText => SET_SUBTITLE_TEXT,
    SetActionBarText => SET_ACTION_BAR_TEXT,
    SystemChat => SYSTEM_CHAT,
    PlayerChat => PLAYER_CHAT,
    DisguisedChat => DISGUISED_CHAT,
    TabList => TAB_LIST,
    SetObjective => SET_OBJECTIVE,
    SetScore => SET_SCORE,
    SetPlayerTeam => SET_PLAYER_TEAM,
    ContainerSetData => CONTAINER_SET_DATA,
    ContainerClose => CONTAINER_CLOSE,
    SetHeldSlot => SET_HELD_SLOT,
    SetHealth => SET_HEALTH,
    SetExperience => SET_EXPERIENCE,
    SetTitlesAnimation => SET_TITLES_ANIMATION,
    ClearTitles => CLEAR_TITLES,
    DeleteChat => DELETE_CHAT,
    Commands => COMMANDS,
    ResetScore => RESET_SCORE,
    SetDisplayObjective => SET_DISPLAY_OBJECTIVE,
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
    AddEntity => ADD_ENTITY,
    RemoveEntities => REMOVE_ENTITIES,
    MoveEntityPos => MOVE_ENTITY_POS,
    MoveEntityPosRot => MOVE_ENTITY_POS_ROT,
    MoveEntityRot => MOVE_ENTITY_ROT,
    EntityPositionSync => ENTITY_POSITION_SYNC,
    TeleportEntity => TELEPORT_ENTITY,
    SetEntityMotion => SET_ENTITY_MOTION,
    RotateHead => ROTATE_HEAD,
    EntityEvent => ENTITY_EVENT,
    Animate => ANIMATE,
    HurtAnimation => HURT_ANIMATION,
    TakeItemEntity => TAKE_ITEM_ENTITY,
    DamageEvent => DAMAGE_EVENT,
    UpdateMobEffect => UPDATE_MOB_EFFECT,
    RemoveMobEffect => REMOVE_MOB_EFFECT,
    UpdateAttributes => UPDATE_ATTRIBUTES,
    PlayerInfoUpdate => PLAYER_INFO_UPDATE,
    PlayerInfoRemove => PLAYER_INFO_REMOVE,
}

impl<P: Clientbound> From<P> for Outgoing {
    fn from(packet: P) -> Self {
        Outgoing::acacia(P::ID, &packet)
    }
}

impl Outgoing {
    pub fn acacia(id: i32, body: &impl Wire) -> Self {
        let frame = encode_packet(id, body);
        #[cfg(test)]
        super::tap::record(&frame);
        Self::Frame(frame)
    }

    pub fn chunk_batch_start() -> Self {
        Self::acacia(id::CHUNK_BATCH_START, &Empty {})
    }
}
