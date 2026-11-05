//! The Java level the client holds: its opening packets (`Login`) and every replacement of it (`Respawn`).

use acacia_bot::{Bot, proto::types::GameMode as BedrockGameMode};
use anyhow::anyhow;
use azalea_core::game_type::GameMode;
use azalea_registry::identifier::Identifier;

use super::{
    dimension, io,
    level::LevelSync,
    io::Outgoing,
    packets::{Login, OptionalGameMode, Respawn, SpawnInfo},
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
    let respawn = Outgoing::Frame(Respawn { spawn: spawn_info(bot, registries, status)?, data_to_keep: 0 }.frame()?);
    chunks.resend(|| {
        // a closed connection ends the play loop on its next send
        let _ = outbox.send(respawn);
    });
    let mut out = vec![movement.teleport(bot).into()];
    let (level, opening) = LevelSync::new(bot, registries, wait)?;
    out.extend(opening.into_iter().map(Outgoing::from));
    Ok((level, out))
}

pub fn login(bot: &Bot, registries: &Registries, status: &Tracker) -> anyhow::Result<Login> {
    Ok(Login {
        player_id: PLAYER_ID,
        hardcore: false,
        levels: dimension::LEVELS.map(Identifier::new).to_vec(),
        max_players: 1,
        chunk_radius: CHUNK_RADIUS as u32,
        simulation_distance: CHUNK_RADIUS as u32,
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        spawn: spawn_info(bot, registries, status)?,
        online_mode: false,
        // see docs/DESIGN.md, Secure chat; the env var is the test hook that shows the toast
        enforces_secure_chat: std::env::var_os("JAVA_BRIDGE_TEST_INSECURE_CHAT").is_none(),
    })
}

/// `last_death_location` is what the recovery compass points at.
pub fn spawn_info(bot: &Bot, registries: &Registries, status: &Tracker) -> anyhow::Result<SpawnInfo> {
    let dim = dimension::current(bot);
    Ok(SpawnInfo {
        dimension_type: dimension::kind(&dim, registries)?,
        dimension: dimension::identifier(&dim),
        seed: 0,
        game_type: game_mode(&bot.state().player.game_mode),
        previous_game_type: OptionalGameMode(None),
        is_debug: false,
        // Java darkens the sky below the horizon (sea level, or the floor when flat); Bedrock never does
        is_flat: true,
        last_death_location: status.last_death().cloned(),
        portal_cooldown: 0,
        sea_level: dimension::sea_level(&dim),
    })
}

fn game_mode(mode: &BedrockGameMode) -> GameMode {
    match mode {
        BedrockGameMode::Creative => GameMode::Creative,
        BedrockGameMode::Adventure => GameMode::Adventure,
        BedrockGameMode::Spectator | BedrockGameMode::SurvivalSpectator | BedrockGameMode::CreativeSpectator => {
            GameMode::Spectator
        }
        _ => GameMode::Survival,
    }
}
