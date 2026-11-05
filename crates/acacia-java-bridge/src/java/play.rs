use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use acacia_bot::{Bot, BotEvent, proto::types::GameMode as BedrockGameMode};
use anyhow::{Context, anyhow};
use azalea_auth::game_profile::GameProfile;
use azalea_core::game_type::GameMode;
use azalea_protocol::{
    packets::game::{
        ClientboundGamePacket, ServerboundGamePacket, c_disconnect::ClientboundDisconnect,
        c_keep_alive::ClientboundKeepAlive, s_client_command::Action as ClientCommand,
    },
    read::ReadPacketError,
};
use azalea_registry::identifier::Identifier;

use super::{
    config::GameConn,
    dimension,
    io::{self, Outgoing},
    level::LevelSync,
    loadwatch::LoadWatch,
    packets::{Login, OptionalGameMode, Respawn, SpawnInfo},
    recorded::Registries,
};
use crate::{
    bedrock::CHUNK_RADIUS,
    blocks, chat, chunks,
    effects::Effects,
    forms,
    entities::{self, PLAYER_ID},
    inventory::{self, Inbound},
    movement::{self, MovementSync},
    players::PlayerListSync,
    skins::SkinHost,
    status::Tracker,
};

const KEEP_ALIVE: Duration = Duration::from_secs(10);
/// One Bedrock tick: entity moves are forwarded no coarser than the server sends them.
const SYNC_POLL: Duration = Duration::from_millis(50);

pub async fn play(conn: GameConn, profile: GameProfile, mut bot: Bot, registries: &Registries) -> anyhow::Result<()> {
    let (mut inbox, outbox, writing) = io::split(conn);
    let send = |packet: Outgoing| outbox.send(packet).map_err(|_| anyhow!("the Java connection closed"));
    send(Outgoing::Frame(login(&bot, registries)?.frame()?))?;
    let mut movement = MovementSync::new();
    send(movement.teleport(&bot).into())?;
    let (mut level, opening) = LevelSync::new(&bot, registries, true)?;
    for packet in opening {
        send(packet.into())?;
    }

    for form in bot.state().forms.open() {
        send(forms::open(form).into())?;
    }

    let mut level_dimension = bot.state().player.dimension;
    let mut chunks = chunks::spawn(registries, outbox.clone())?;
    let mut players = PlayerListSync::new(&profile, SkinHost::start().await.context("starting the skin server")?);
    let mut effects = Effects::default();
    let mut status = Tracker::new(&bot);
    let mut sync = tokio::time::interval(SYNC_POLL);
    let mut keep_alive = tokio::time::interval(KEEP_ALIVE);
    let mut backlog = VecDeque::new();
    let mut watch = LoadWatch::default();
    // painting packets of the bot's new dimension that arrive before the client's level is switched to it
    let mut held_paintings = Vec::new();
    loop {
        tokio::select! {
            packet = next_inbound(&mut backlog, &mut inbox) => {
                let Some(packet) = packet.transpose().context("reading from the Java client")? else { break };
                if level.ride_inbound(&packet, &bot) {
                    if let Err(e) = bot.dismount().await {
                        tracing::debug!(error = %e, "dismount refused");
                    }
                }
                if let Some(action) = blocks::action(&packet) {
                    let ack = blocks::run(&mut bot, action, &mut inbox, &mut backlog).await;
                    // the changed blocks first: on the ack the client drops its prediction for what it was last sent
                    poll_chunks(&mut chunks, &bot, level_dimension);
                    send(ack.into())?;
                } else if matches!(packet, ServerboundGamePacket::PlayerLoaded(_)) {
                    watch.loaded(Instant::now());
                } else if let ServerboundGamePacket::CustomPayload(p) = &packet {
                    forms::inbound(p, &mut bot);
                } else if let ServerboundGamePacket::ClientCommand(p) = &packet {
                    if p.action == ClientCommand::PerformRespawn {
                        bot.respawn();
                    }
                } else {
                    match level.inventory.inbound(&packet, &mut bot) {
                        Inbound::Move(m) => {
                            if let Err(e) = inventory::run(&mut bot, m).await {
                                tracing::debug!(error = %e, "inventory click refused");
                            }
                        }
                        Inbound::Close { tidy } => {
                            if tidy && let Err(e) = bot.take_back_ui().await {
                                tracing::debug!(error = %e, "returning the screen's items");
                            }
                            if let Err(e) = bot.close_container().await {
                                tracing::debug!(error = %e, "container close");
                            }
                        }
                        Inbound::Handled => {}
                        Inbound::NotMine => {
                            if !chat::inbound(&packet, &bot) && !level.combat_inbound(&packet, &mut bot) {
                                movement.inbound(&packet, &mut bot);
                            }
                        }
                    }
                }
            }
            event = bot.next() => match event {
                Some(BotEvent::Disconnected(reason)) => {
                    let reason = format!("Bedrock server closed the connection: {reason:?}");
                    send(ClientboundGamePacket::Disconnect(ClientboundDisconnect { reason: reason.as_str().into() }).into())?;
                    break;
                }
                Some(BotEvent::Respawned) => {
                    let same_dimension = bot.state().player.dimension == level_dimension;
                    level_dimension = bot.state().player.dimension;
                    respawn_in_place(&bot, registries, &outbox, &mut movement, &mut chunks, &mut level, same_dimension)?;
                    watch.started(Instant::now());
                }
                Some(BotEvent::Chat(m)) => send(chat::outbound(&m).into())?,
                Some(BotEvent::Form(form)) => send(forms::open(&form).into())?,
                Some(BotEvent::Packet(p)) if dimension::pending(&bot, level_dimension) => {
                    status.observe(&p, &bot);
                    if entities::is_painting_packet(&p) {
                        held_paintings.push(p);
                    }
                }
                Some(BotEvent::Packet(p)) => {
                    level.observe(&p);
                    status.observe(&p, &bot);
                    if let Some(packet) = effects.translate(&p, &bot, level.entities()) {
                        send(packet.into())?;
                    }
                    let closed = forms::closed_by(&p);
                    let animated = level.animation(&p, &bot);
                    let titled = level.title(&p);
                    let pickup = level.pickup(&p, &bot);
                    for packet in chat::command_output(&p).into_iter().chain(movement::knockback(&p, &bot)).chain(animated).chain(closed).chain(titled).chain(pickup) {
                        send(packet.into())?;
                    }
                }
                Some(_) => {}
                None => break,
            },
            _ = sync.tick() => {
                if dimension::changed(&bot, level_dimension) {
                    level_dimension = bot.state().player.dimension;
                    let opening;
                    (level, opening) = restart_level(&bot, registries, &outbox, &mut movement, &mut chunks, !watch.skip_wait())?;
                    for painting in held_paintings.drain(..) {
                        level.observe(&painting);
                    }
                    for out in opening {
                        send(out)?;
                    }
                    watch.started(Instant::now());
                } else if !dimension::pending(&bot, level_dimension) && watch.overdue(Instant::now()) {
                    respawn_in_place(&bot, registries, &outbox, &mut movement, &mut chunks, &mut level, true)?;
                }
                // nothing for the bot's new dimension goes out before its Respawn
                if !dimension::pending(&bot, level_dimension) {
                    level.steer(&mut bot);
                    let out = movement.poll(&bot).into_iter().chain(players.poll(&bot)).map(Outgoing::from);
                    for packet in out.chain(level.poll(&bot, &players, &status)) {
                        send(packet)?;
                    }
                }
                poll_chunks(&mut chunks, &bot, level_dimension);
            }
            _ = keep_alive.tick() => {
                let id = std::time::UNIX_EPOCH.elapsed()?.as_millis() as u64;
                send(ClientboundGamePacket::KeepAlive(ClientboundKeepAlive { id }).into())?;
            }
        }
    }
    // the chunk worker holds the last outbox; the writer drains what is queued (a disconnect) before closing
    drop((outbox, chunks));
    bot.disconnect().await;
    writing.await?
}

/// A fresh level over the one the client has (a death, or a level that would not finish loading): the entities it
/// holds go first, since a Respawn into the same dimension keeps them. `same_dimension`: the level's paintings carry over.
fn respawn_in_place(
    bot: &Bot,
    registries: &Registries,
    outbox: &io::Outbox,
    movement: &mut MovementSync,
    chunks: &mut chunks::ChunkFeed,
    level: &mut LevelSync,
    same_dimension: bool,
) -> anyhow::Result<()> {
    let stale = level.entities().remove_all();
    let (mut fresh, opening) = restart_level(bot, registries, outbox, movement, chunks, true)?;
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
fn restart_level(
    bot: &Bot,
    registries: &Registries,
    outbox: &io::Outbox,
    movement: &mut MovementSync,
    chunks: &mut chunks::ChunkFeed,
    wait: bool,
) -> anyhow::Result<(LevelSync, Vec<Outgoing>)> {
    let respawn = Outgoing::Frame(Respawn { spawn: spawn_info(bot, registries)?, data_to_keep: 0 }.frame()?);
    chunks.resend(|| {
        // a closed connection ends the play loop on its next send
        let _ = outbox.send(respawn);
    });
    let mut out = vec![movement.teleport(bot).into()];
    let (level, opening) = LevelSync::new(bot, registries, wait)?;
    out.extend(opening.into_iter().map(Outgoing::from));
    Ok((level, out))
}

/// Columns of a dimension the client has not been switched to would not fit its level's height.
fn poll_chunks(chunks: &mut chunks::ChunkFeed, bot: &Bot, level_dimension: i32) {
    if bot.state().player.dimension == level_dimension {
        chunks.poll(bot);
    }
}

/// Packets held back during a block action come first. `None` once the client is gone.
async fn next_inbound(
    backlog: &mut VecDeque<ServerboundGamePacket>,
    inbox: &mut io::Inbox,
) -> Option<Result<ServerboundGamePacket, Box<ReadPacketError>>> {
    match backlog.pop_front() {
        Some(packet) => Some(Ok(packet)),
        None => inbox.recv().await,
    }
}

fn login(bot: &Bot, registries: &Registries) -> anyhow::Result<Login> {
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
        spawn: spawn_info(bot, registries)?,
        online_mode: false,
        // see docs/DESIGN.md, Secure chat; the env var is the test hook that shows the toast
        enforces_secure_chat: std::env::var_os("JAVA_BRIDGE_TEST_INSECURE_CHAT").is_none(),
    })
}

fn spawn_info(bot: &Bot, registries: &Registries) -> anyhow::Result<SpawnInfo> {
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
        last_death_location: None,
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
