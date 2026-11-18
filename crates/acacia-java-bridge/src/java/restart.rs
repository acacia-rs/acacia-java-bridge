//! The Java level the client holds: its opening packets (`Login`) and every replacement of it (`Respawn`).

use acacia_bot::Bot;
use acacia_java_proto::{
    VarInt,
    actions::BlockPos,
    server::play::chunks::world::{Login, Respawn, SpawnInfo},
    types::{GameMode, GlobalPos, OptionalGameMode},
};
use anyhow::anyhow;

use super::{
    dimension, io,
    level::LevelSync,
    io::Outgoing,
    recorded::Registries,
};
use crate::{
    bedrock::CHUNK_RADIUS, chunks, entities::PLAYER_ID, movement::MovementSync, status::Tracker,
};

/// A fresh level over the one the client has (a death, or a level that would not finish loading): the entities it
/// holds go first, since a Respawn into the same dimension keeps them. `same_dimension`: the level's paintings carry over.
#[allow(clippy::too_many_arguments)]
pub fn respawn_in_place(
    bot: &Bot,
    registries: &Registries,
    outbox: &io::Outbox,
    movement: &mut MovementSync,
    chunks: &mut chunks::ChunkFeed,
    level: &mut LevelSync,
    status: &Tracker,
    same_dimension: bool,
) -> anyhow::Result<()> {
    let stale = level.entities().remove_all();
    let (mut fresh, opening) = restart_level(bot, registries, outbox, movement, chunks, status, true)?;
    fresh.adopt_hud(level);
    if same_dimension {
        fresh.adopt_paintings(level);
    }
    *level = fresh;
    for out in stale.map(Outgoing::from).into_iter().chain(opening) {
        outbox.send(out).map_err(|_| anyhow!("the Java connection closed"))?;
    }
    Ok(())
}

/// A new Java level for the bot's current dimension or life: the respawn, the client's position, the level's
/// opening packets (`wait`: see `LevelSync::new`); every chunk is sent again.
pub fn restart_level(
    bot: &Bot,
    registries: &Registries,
    outbox: &io::Outbox,
    movement: &mut MovementSync,
    chunks: &mut chunks::ChunkFeed,
    status: &Tracker,
    wait: bool,
) -> anyhow::Result<(LevelSync, Vec<Outgoing>)> {
    let respawn = Outgoing::from(Respawn { spawn: spawn_info(bot, registries, status)?, data_to_keep: 0 });
    chunks.resend(|| {
        // a closed connection ends the play loop on its next send
        let _ = outbox.send(respawn);
    });
    let mut out = vec![movement.teleport(bot).into()];
    let (level, opening) = LevelSync::new(bot, registries, wait)?;
    out.extend(opening);
    Ok((level, out))
}

pub fn login(bot: &Bot, registries: &Registries, status: &Tracker) -> anyhow::Result<Login> {
    Ok(Login {
        player_id: PLAYER_ID.0,
        hardcore: false,
        levels: dimension::LEVELS.map(String::from).to_vec(),
        max_players: VarInt(1),
        chunk_radius: VarInt(CHUNK_RADIUS),
        simulation_distance: VarInt(CHUNK_RADIUS),
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        spawn: spawn_info(bot, registries, status)?,
        // vanilla only fetches profile keys and signs chat when this is set; the env var is a test hook, see docs/DESIGN.md, Secure chat
        online_mode: std::env::var_os("JAVA_BRIDGE_TEST_ONLINE_MODE").is_some(),
        // see docs/DESIGN.md, Secure chat; the env var is the test hook that shows the toast
        enforces_secure_chat: std::env::var_os("JAVA_BRIDGE_TEST_INSECURE_CHAT").is_none(),
    })
}

/// `last_death_location` is what the recovery compass points at.
pub fn spawn_info(bot: &Bot, registries: &Registries, status: &Tracker) -> anyhow::Result<SpawnInfo> {
    let dim = dimension::current(bot);
    Ok(SpawnInfo {
        dimension_type: VarInt(dimension::kind(&dim, registries)? as i32),
        dimension: dimension::identifier(&dim).to_string(),
        seed: 0,
        game_type: GameMode::from_id(i32::from(crate::vitals::game_mode(&bot.state().player.game_mode).to_id()))?,
        previous_game_type: OptionalGameMode(None),
        is_debug: false,
        // Java darkens the sky below the horizon (sea level, or the floor when flat); Bedrock never does
        is_flat: true,
        last_death: status.last_death().map(|d| GlobalPos { dimension: d.dimension.to_string(), pos: BlockPos([d.pos.x, d.pos.y, d.pos.z]) }),
        portal_cooldown: VarInt(0),
        sea_level: VarInt(dimension::sea_level(&dim)),
    })
}
