use std::time::Duration;

use acacia_bot::{Bot, BotEvent, proto::types::GameMode as BedrockGameMode};
use anyhow::Context;
use azalea_auth::game_profile::GameProfile;
use azalea_core::{entity_id::MinecraftEntityId, game_type::GameMode, position::Vec3};
use azalea_entity::LookDirection;
use azalea_protocol::{
    common::movements::{PositionMoveRotation, RelativeMovements},
    packets::game::{
        ClientboundGamePacket, ServerboundGamePacket, c_chunk_batch_finished::ClientboundChunkBatchFinished,
        c_chunk_batch_start::ClientboundChunkBatchStart, c_disconnect::ClientboundDisconnect,
        c_game_event::{ClientboundGameEvent, EventType}, c_keep_alive::ClientboundKeepAlive,
        c_player_position::ClientboundPlayerPosition, c_set_chunk_cache_center::ClientboundSetChunkCacheCenter,
    },
    read::ReadPacketError,
};
use azalea_registry::{DataRegistry, data::DimensionKind, identifier::Identifier};
use tokio::sync::mpsc;

use super::{
    chunk,
    config::GameConn,
    packets::{Login, OptionalGameMode},
    recorded::Registries,
};

const VIEW_DISTANCE: i32 = 4;
const KEEP_ALIVE: Duration = Duration::from_secs(10);

pub async fn play(conn: GameConn, _profile: GameProfile, mut bot: Bot, registries: &Registries) -> anyhow::Result<()> {
    let (mut reader, mut writer) = conn.into_split();
    let (packets, mut inbound) = mpsc::channel(256);
    tokio::spawn(async move {
        loop {
            let packet = reader.read().await;
            let closed = matches!(&packet, Err(e) if matches!(**e, ReadPacketError::ConnectionClosed));
            if closed || packets.send(packet).await.is_err() {
                return;
            }
        }
    });

    writer.raw.write(&login(&bot, registries)?.frame()?).await?;
    for packet in spawn_packets(&bot, registries)? {
        writer.write(packet).await?;
    }

    let mut keep_alive = tokio::time::interval(KEEP_ALIVE);
    loop {
        tokio::select! {
            packet = inbound.recv() => {
                let Some(packet) = packet else { break };
                handle(packet.context("reading from the Java client")?);
            }
            event = bot.next() => match event {
                Some(BotEvent::Disconnected(reason)) => {
                    let reason = format!("Bedrock server closed the connection: {reason:?}");
                    writer.write(ClientboundGamePacket::Disconnect(ClientboundDisconnect { reason: reason.as_str().into() })).await?;
                    break;
                }
                Some(_) => {}
                None => break,
            },
            _ = keep_alive.tick() => {
                let id = std::time::UNIX_EPOCH.elapsed()?.as_millis() as u64;
                writer.write(ClientboundGamePacket::KeepAlive(ClientboundKeepAlive { id })).await?;
            }
        }
    }
    bot.disconnect().await;
    Ok(())
}

// TODO: translate inputs, chat and block actions (M2)
fn handle(_packet: ServerboundGamePacket) {}

fn login(bot: &Bot, registries: &Registries) -> anyhow::Result<Login> {
    let overworld = Identifier::new("minecraft:overworld");
    Ok(Login {
        player_id: MinecraftEntityId(1),
        hardcore: false,
        levels: vec![overworld.clone()],
        max_players: 1,
        chunk_radius: VIEW_DISTANCE as u32,
        simulation_distance: VIEW_DISTANCE as u32,
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        dimension_type: DimensionKind::new_raw(registries.id("minecraft:dimension_type", "minecraft:overworld")?),
        dimension: overworld,
        seed: 0,
        game_type: game_mode(&bot.state().player.game_mode),
        previous_game_type: OptionalGameMode(None),
        is_debug: false,
        is_flat: false,
        last_death_location: None,
        portal_cooldown: 0,
        sea_level: 63,
        online_mode: false,
        enforces_secure_chat: false,
    })
}

/// Spawn position and an empty view around it: M0's void world at the Bedrock spawn.
fn spawn_packets(bot: &Bot, registries: &Registries) -> anyhow::Result<Vec<ClientboundGamePacket>> {
    let me = &bot.state().player;
    let plains = registries.id("minecraft:worldgen/biome", "minecraft:plains")?;
    let pos = Vec3 { x: me.position.x.into(), y: me.position.y.into(), z: me.position.z.into() };
    let (cx, cz) = ((pos.x.floor() as i32) >> 4, (pos.z.floor() as i32) >> 4);

    let mut out = vec![
        ClientboundGamePacket::PlayerPosition(ClientboundPlayerPosition {
            id: 1,
            change: PositionMoveRotation { pos, delta: Vec3::ZERO, look_direction: LookDirection::new(me.yaw, me.pitch) },
            relative: RelativeMovements::all_absolute(),
        }),
        ClientboundGamePacket::GameEvent(ClientboundGameEvent { event: EventType::WaitForLevelChunks, param: 0.0 }),
        ClientboundGamePacket::SetChunkCacheCenter(ClientboundSetChunkCacheCenter { x: cx, z: cz }),
        ClientboundGamePacket::ChunkBatchStart(ClientboundChunkBatchStart),
    ];
    let mut batch = 0;
    for x in cx - VIEW_DISTANCE..=cx + VIEW_DISTANCE {
        for z in cz - VIEW_DISTANCE..=cz + VIEW_DISTANCE {
            out.push(ClientboundGamePacket::LevelChunkWithLight(chunk::empty(x, z, plains)));
            batch += 1;
        }
    }
    out.push(ClientboundGamePacket::ChunkBatchFinished(ClientboundChunkBatchFinished { batch_size: batch }));
    Ok(out)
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
