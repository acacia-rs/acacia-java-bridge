use std::{collections::VecDeque, time::Duration};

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
use azalea_registry::{DataRegistry, data::DimensionKind, identifier::Identifier};

use super::{
    config::GameConn,
    io::{self, Outgoing},
    level::LevelSync,
    packets::{Login, OptionalGameMode, Respawn, SpawnInfo},
    recorded::Registries,
};
use crate::{
    bedrock::CHUNK_RADIUS,
    blocks, chat, chunks, forms,
    entities::PLAYER_ID,
    inventory::{self, Inbound},
    movement::{self, MovementSync},
    players::PlayerListSync,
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
    let (mut level, opening) = LevelSync::new(&bot, registries)?;
    for packet in opening {
        send(packet.into())?;
    }

    for form in bot.state().forms.open() {
        send(forms::open(form).into())?;
    }

    let mut chunks = chunks::spawn(registries, outbox.clone())?;
    let mut players = PlayerListSync::new(&profile);
    let mut sync = tokio::time::interval(SYNC_POLL);
    let mut keep_alive = tokio::time::interval(KEEP_ALIVE);
    let mut backlog = VecDeque::new();
    loop {
        tokio::select! {
            packet = next_inbound(&mut backlog, &mut inbox) => {
                let Some(packet) = packet.transpose().context("reading from the Java client")? else { break };
                if let Some(action) = blocks::action(&packet) {
                    let ack = blocks::run(&mut bot, action, &mut inbox, &mut backlog).await;
                    // the changed blocks first: on the ack the client drops its prediction for what it was last sent
                    chunks.poll(&bot);
                    send(ack.into())?;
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
                        Inbound::Close => {
                            if let Err(e) = bot.close_container().await {
                                tracing::debug!(error = %e, "container close");
                            }
                        }
                        Inbound::Handled => {}
                        Inbound::NotMine => {
                            if !chat::inbound(&packet, &bot) {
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
                    send(Outgoing::Frame(Respawn { spawn: spawn_info(&bot, registries)?, data_to_keep: 0 }.frame()?))?;
                    send(movement.teleport(&bot).into())?;
                    let opening;
                    (level, opening) = LevelSync::new(&bot, registries)?;
                    for packet in opening {
                        send(packet.into())?;
                    }
                    chunks.resend();
                }
                Some(BotEvent::Chat(m)) => send(chat::outbound(&m).into())?,
                Some(BotEvent::Form(form)) => send(forms::open(&form).into())?,
                Some(BotEvent::Packet(p)) => {
                    let closed = forms::closed_by(&p);
                    for packet in chat::command_output(&p).into_iter().chain(movement::knockback(&p, &bot)).chain(closed) {
                        send(packet.into())?;
                    }
                }
                Some(_) => {}
                None => break,
            },
            _ = sync.tick() => {
                let out = movement.poll(&bot).into_iter().chain(players.poll(&bot)).chain(level.poll(&bot, &players));
                for packet in out {
                    send(packet.into())?;
                }
                chunks.poll(&bot);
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
        levels: vec![Identifier::new("minecraft:overworld")],
        max_players: 1,
        chunk_radius: CHUNK_RADIUS as u32,
        simulation_distance: CHUNK_RADIUS as u32,
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        spawn: spawn_info(bot, registries)?,
        online_mode: false,
        enforces_secure_chat: false,
    })
}

// TODO: the Nether and the End (dimension changes)
fn spawn_info(bot: &Bot, registries: &Registries) -> anyhow::Result<SpawnInfo> {
    Ok(SpawnInfo {
        dimension_type: DimensionKind::new_raw(registries.id("minecraft:dimension_type", "minecraft:overworld")?),
        dimension: Identifier::new("minecraft:overworld"),
        seed: 0,
        game_type: game_mode(&bot.state().player.game_mode),
        previous_game_type: OptionalGameMode(None),
        is_debug: false,
        // Java darkens the sky below the horizon (sea level, or the floor when flat); Bedrock never does
        is_flat: true,
        last_death_location: None,
        portal_cooldown: 0,
        sea_level: 63,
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
