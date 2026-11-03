use std::{collections::VecDeque, time::Duration};

use acacia_bot::{Bot, BotEvent, proto::types::GameMode as BedrockGameMode};
use anyhow::{Context, anyhow};
use azalea_auth::game_profile::GameProfile;
use azalea_core::{entity_id::MinecraftEntityId, game_type::GameMode};
use azalea_protocol::{
    packets::game::{
        ClientboundGamePacket, ServerboundGamePacket, c_disconnect::ClientboundDisconnect,
        c_game_event::{ClientboundGameEvent, EventType}, c_keep_alive::ClientboundKeepAlive,
        c_set_chunk_cache_center::ClientboundSetChunkCacheCenter,
    },
    read::ReadPacketError,
};
use azalea_registry::{DataRegistry, data::DimensionKind, identifier::Identifier};

use super::{
    config::GameConn,
    io,
    packets::{Login, OptionalGameMode},
    recorded::Registries,
};
use crate::{
    bedrock::CHUNK_RADIUS, blocks, chat, chunks, entities::EntitySync, movement::MovementSync, players::PlayerListSync,
    time::TimeSync,
};

const KEEP_ALIVE: Duration = Duration::from_secs(10);
/// One Bedrock tick: entity moves are forwarded no coarser than the server sends them.
const SYNC_POLL: Duration = Duration::from_millis(50);

pub async fn play(conn: GameConn, profile: GameProfile, mut bot: Bot, registries: &Registries) -> anyhow::Result<()> {
    let (mut inbox, outbox, writing) = io::split(conn, vec![login(&bot, registries)?.frame()?]);
    let send = |packet| outbox.send(packet).map_err(|_| anyhow!("the Java connection closed"));
    let mut movement = MovementSync::new();
    let mut center = chunk_of(&bot);
    send(movement.teleport(&bot))?;
    send(ClientboundGamePacket::GameEvent(ClientboundGameEvent { event: EventType::WaitForLevelChunks, param: 0.0 }))?;
    send(center_packet(center))?;

    let mut chunks = chunks::spawn(registries, outbox.clone())?;
    let mut time = TimeSync::new(registries)?;
    let mut players = PlayerListSync::new(&profile);
    let mut entities = EntitySync::new();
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
                    send(ack)?;
                } else if let ServerboundGamePacket::SetCarriedItem(p) = &packet {
                    // TODO: the Java inventory itself (items mapping); until then the hotbar shows empty
                    if let Err(e) = bot.select_hotbar(p.slot as u8) {
                        tracing::debug!(error = %e, "hotbar selection");
                    }
                } else if !chat::inbound(&packet, &bot) {
                    movement.inbound(&packet, &mut bot);
                }
            }
            event = bot.next() => match event {
                Some(BotEvent::Disconnected(reason)) => {
                    let reason = format!("Bedrock server closed the connection: {reason:?}");
                    send(ClientboundGamePacket::Disconnect(ClientboundDisconnect { reason: reason.as_str().into() }))?;
                    break;
                }
                Some(BotEvent::Chat(m)) => send(chat::outbound(&m))?,
                Some(BotEvent::Packet(p)) => {
                    for packet in chat::command_output(&p) {
                        send(packet)?;
                    }
                }
                Some(_) => {}
                None => break,
            },
            _ = sync.tick() => {
                if chunk_of(&bot) != center {
                    center = chunk_of(&bot);
                    send(center_packet(center))?;
                }
                let mut out: Vec<_> = movement.poll(&bot).into_iter().chain(time.poll(&bot)).collect();
                out.extend(players.poll(&bot));
                out.extend(entities.poll(&bot, &players));
                for packet in out {
                    send(packet)?;
                }
                chunks.poll(&bot);
            }
            _ = keep_alive.tick() => {
                let id = std::time::UNIX_EPOCH.elapsed()?.as_millis() as u64;
                send(ClientboundGamePacket::KeepAlive(ClientboundKeepAlive { id }))?;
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
    let overworld = Identifier::new("minecraft:overworld");
    Ok(Login {
        player_id: MinecraftEntityId(1),
        hardcore: false,
        levels: vec![overworld.clone()],
        max_players: 1,
        chunk_radius: CHUNK_RADIUS as u32,
        simulation_distance: CHUNK_RADIUS as u32,
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        dimension_type: DimensionKind::new_raw(registries.id("minecraft:dimension_type", "minecraft:overworld")?),
        dimension: overworld,
        seed: 0,
        game_type: game_mode(&bot.state().player.game_mode),
        previous_game_type: OptionalGameMode(None),
        is_debug: false,
        // Java darkens the sky below the horizon (sea level, or the floor when flat); Bedrock never does
        is_flat: true,
        last_death_location: None,
        portal_cooldown: 0,
        sea_level: 63,
        online_mode: false,
        enforces_secure_chat: false,
    })
}

fn chunk_of(bot: &Bot) -> (i32, i32) {
    let p = &bot.state().player.position;
    ((p.x.floor() as i32) >> 4, (p.z.floor() as i32) >> 4)
}

fn center_packet((x, z): (i32, i32)) -> ClientboundGamePacket {
    ClientboundGamePacket::SetChunkCacheCenter(ClientboundSetChunkCacheCenter { x, z })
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
