use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use acacia_bot::{Bot, BotEvent, proto::RawPacket};
use anyhow::{Context, anyhow};
use azalea_auth::game_profile::GameProfile;
use azalea_protocol::{
    packets::game::{
        ClientboundGamePacket, ServerboundGamePacket, c_disconnect::ClientboundDisconnect,
        c_keep_alive::ClientboundKeepAlive, s_client_command::Action as ClientCommand,
    },
    read::ReadPacketError,
};

use super::{
    config::GameConn,
    dimension,
    entity_in::Incoming,
    io::{self, Outgoing},
    level::LevelSync,
    loadwatch::LoadWatch,
    recorded::Registries,
    restart::{login, respawn_in_place, restart_level},
};
use crate::{
    blocks, chat, chunks, commands,
    effects::Effects,
    forms,
    entities,
    inventory::{self, Inbound},
    movement::{self, MovementSync},
    players::PlayerListSync,
    skins::SkinHost,
    status::Tracker,
};

const KEEP_ALIVE: Duration = Duration::from_secs(10);
/// One Bedrock tick: entity moves are forwarded no coarser than the server sends them.
const SYNC_POLL: Duration = Duration::from_millis(50);

pub async fn play(conn: GameConn, profile: GameProfile, mut bot: Bot, registries: &Registries, skins: SkinHost, commands: Option<RawPacket>) -> anyhow::Result<()> {
    let (mut inbox, outbox, writing) = io::split(conn);
    let send = |packet: Outgoing| outbox.send(packet).map_err(|_| anyhow!("the Java connection closed"));
    let mut status = Tracker::new(&bot);
    send(login(&bot, registries, &status)?.into())?;
    let mut movement = MovementSync::new();
    send(movement.teleport(&bot).into())?;
    let (mut level, opening) = LevelSync::new(&bot, registries, true)?;
    for packet in opening {
        send(packet)?;
    }

    if let Some(frame) = commands.as_ref().and_then(commands::frame) {
        send(Outgoing::Frame(frame))?;
    }
    for form in bot.state().forms.open() {
        send(forms::open(form).into())?;
    }

    let mut level_dimension = bot.state().player.dimension;
    let mut chunks = chunks::spawn(registries, outbox.clone())?;
    let mut players = PlayerListSync::new(&profile, skins);
    let mut effects = Effects::default();
    let mut sync = tokio::time::interval(SYNC_POLL);
    let mut keep_alive = tokio::time::interval(KEEP_ALIVE);
    let mut backlog = VecDeque::new();
    let mut watch = LoadWatch::default();
    // painting packets of the bot's new dimension that arrive before the client's level is switched to it
    let mut held_paintings = Vec::new();
    // titles that arrive before the switch: the loading screen would hide them, so they follow the Respawn
    let mut held_titles = Vec::new();
    loop {
        tokio::select! {
            packet = next_inbound(&mut backlog, &mut inbox) => {
                let Some(packet) = packet.transpose().context("reading from the Java client")? else {
                    tracing::debug!("the Java client closed the connection");
                    break;
                };
                if let Incoming::Packet(p) = &packet && level.ride_inbound(p, &bot) {
                    if let Err(e) = bot.dismount().await {
                        tracing::debug!(error = %e, "dismount refused");
                    }
                }
                let action = match &packet {
                    Incoming::Packet(p) => blocks::action(p),
                    Incoming::Entity(e) => blocks::frame_action(e, level.entities()),
                    Incoming::Play(_) => None,
                };
                if let Some(action) = action {
                    let ack = blocks::run(&mut bot, action, &mut inbox, &mut backlog).await;
                    // the changed blocks first: on the ack the client drops its prediction for what it was last sent
                    poll_chunks(&mut chunks, &bot, level_dimension);
                    send(ack.into())?;
                } else if let Incoming::Entity(e) = &packet {
                    level.entity_inbound(e, &mut bot);
                } else if matches!(packet, Incoming::Packet(ServerboundGamePacket::PlayerLoaded(_))) {
                    watch.loaded(Instant::now());
                } else if let Incoming::Packet(ServerboundGamePacket::CustomPayload(p)) = &packet {
                    forms::inbound(p, &mut bot);
                } else if let Incoming::Packet(ServerboundGamePacket::ClientCommand(p)) = &packet {
                    if p.action == ClientCommand::PerformRespawn {
                        bot.respawn();
                    }
                } else if let Incoming::Play(p) = &packet {
                    if chat::inbound(p, &bot) {
                        continue;
                    }
                    match level.inventory.inbound(p, &mut bot) {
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
                        Inbound::Handled | Inbound::NotMine => {}
                    }
                } else {
                    let Incoming::Packet(packet) = packet else { continue };
                    if !level.combat_inbound(&packet, &mut bot) {
                        movement.inbound(&packet, &mut bot);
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
                    respawn_in_place(&bot, registries, &outbox, &mut movement, &mut chunks, &mut level, &status, same_dimension)?;
                    watch.started(Instant::now());
                }
                Some(BotEvent::Chat(m)) => send(chat::outbound(&m).into())?,
                Some(BotEvent::Form(form)) => send(forms::open(&form).into())?,
                Some(BotEvent::Packet(p)) if p.id == commands::PACKET => {
                    if let Some(frame) = commands::frame(&p) {
                        send(Outgoing::Frame(frame))?;
                    }
                }
                Some(BotEvent::Packet(p)) if dimension::pending(&bot, level_dimension) => {
                    status.observe(&p, &bot);
                    if entities::is_painting_packet(&p) {
                        held_paintings.push(p);
                    } else {
                        held_titles.extend(level.title(&p));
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
                    let command = chat::command_output(&p).into_iter().map(Outgoing::from);
                    let out = command.chain(movement::knockback(&p, &bot)).chain(animated);
                    for packet in out.chain(closed.into_iter().map(Outgoing::from)).chain(titled).chain(pickup) {
                        send(packet)?;
                    }
                }
                Some(_) => {}
                None => {
                    tracing::debug!("the Bedrock bot ended");
                    break;
                }
            },
            _ = sync.tick() => {
                status.track_life(&bot);
                if dimension::changed(&bot, level_dimension) {
                    level_dimension = bot.state().player.dimension;
                    let (mut fresh, opening) = restart_level(&bot, registries, &outbox, &mut movement, &mut chunks, &status, !watch.skip_wait())?;
                    fresh.adopt_hud(&mut level);
                    level = fresh;
                    for painting in held_paintings.drain(..) {
                        level.observe(&painting);
                    }
                    for out in opening.into_iter().chain(held_titles.drain(..)) {
                        send(out)?;
                    }
                    watch.started(Instant::now());
                } else if !dimension::pending(&bot, level_dimension) && watch.overdue(Instant::now()) {
                    respawn_in_place(&bot, registries, &outbox, &mut movement, &mut chunks, &mut level, &status, true)?;
                }
                // nothing for the bot's new dimension goes out before its Respawn
                if !dimension::pending(&bot, level_dimension) {
                    level.steer(&mut bot);
                    let moved = movement.poll(&bot).into_iter().map(Outgoing::from);
                    let out = moved.chain(players.poll(&bot));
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

/// Columns of a dimension the client has not been switched to would not fit its level's height.
fn poll_chunks(chunks: &mut chunks::ChunkFeed, bot: &Bot, level_dimension: i32) {
    if bot.state().player.dimension == level_dimension {
        chunks.poll(bot);
    }
}

/// Packets held back during a block action come first. `None` once the client is gone.
async fn next_inbound(
    backlog: &mut VecDeque<Incoming>,
    inbox: &mut io::Inbox,
) -> Option<Result<Incoming, Box<ReadPacketError>>> {
    match backlog.pop_front() {
        Some(packet) => Some(Ok(packet)),
        None => inbox.recv().await,
    }
}
