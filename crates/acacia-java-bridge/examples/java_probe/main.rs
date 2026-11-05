//! Headless Java 26.3 client for bridge smoke tests: logs in, confirms the spawn teleport and prints a
//! summary of the play packets received in the first seconds.
//! Usage: `cargo run --example java_probe -- <host:port> [seconds] [walk|dig|die|blast|inv|chest|dim|fight|fx|form]`
//! plus the item and workstation scenarios `items|anvil|enchant|grind|smith|stonecut|loom|cartography`.
//! Entity scenarios: `boats|stand|painting|fall|skulls|hanging|chips` (scripts/ents.rs). `end` goes to the End and
//! back; `PRE_CONSOLE` on tools/smoke.sh moves the bot before the client joins. `form` answers tools/formtest-pack's
//! forms. `walk` holds forward 3 s, then reports the spawn position (the bridge should correct to acacia's).

use std::{collections::BTreeMap, io::Cursor, net::SocketAddr, time::Duration};

use anyhow::{Context, bail};
use azalea_protocol::{
    connect::Connection,
    packets::{
        ClientIntention, PROTOCOL_VERSION, ProtocolPacket,
        config::{ClientboundConfigPacket, s_finish_configuration::ServerboundFinishConfiguration, s_select_known_packs::ServerboundSelectKnownPacks},
        game::{
            ClientboundGamePacket, c_game_event::EventType, s_accept_teleportation::ServerboundAcceptTeleportation,
            s_attack::ServerboundAttack, s_chat_command::ServerboundChatCommand,
            s_client_command::{Action as ClientCommand, ServerboundClientCommand},
            s_container_button_click::ServerboundContainerButtonClick, s_container_close::ServerboundContainerClose,
            s_custom_payload::ServerboundCustomPayload,
            s_interact::{InteractionHand, ServerboundInteract}, s_keep_alive::ServerboundKeepAlive,
            s_move_player_pos::ServerboundMovePlayerPos, s_move_player_rot::ServerboundMovePlayerRot,
            s_player_action::{Action, ServerboundPlayerAction}, s_player_input::ServerboundPlayerInput,
            s_player_loaded::ServerboundPlayerLoaded, s_rename_item::ServerboundRenameItem,
            s_select_trade::ServerboundSelectTrade, s_set_beacon::ServerboundSetBeacon,
            s_use_item_on::{BlockHit, ServerboundUseItemOn},
        },
        handshake::s_intention::ServerboundIntention,
        login::{ClientboundLoginPacket, s_hello::ServerboundHello, s_login_acknowledged::ServerboundLoginAcknowledged},
    },
};
use azalea_buf::UnsizedByteArray;
use azalea_core::{delta::LpVec3, direction::Direction, position::{BlockPos, Vec3}};
use azalea_entity::LookDirection;
use azalea_protocol::common::movements::MoveFlags;
use uuid::Uuid;

mod loading;
mod report;
mod ride;
mod scripts;
use loading::Loading;
use report::{report_traffic, show};
use scripts::{Script, Step, form_reply, script};

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let addr: SocketAddr = args.next().context("bridge address")?.parse()?;
    let seconds: u64 = args.next().map_or(Ok(5), |s| s.parse())?;
    let scenario = args.next();
    let answer_forms = scenario.as_deref() == Some("form");
    let script: Script = script(scenario.as_deref());

    let mut conn = Connection::new(&addr).await?;
    conn.write(ServerboundIntention {
        protocol_version: PROTOCOL_VERSION,
        hostname: addr.ip().to_string(),
        port: addr.port(),
        intention: ClientIntention::Login,
    })
    .await?;
    let mut conn = conn.login();
    conn.write(ServerboundHello { name: "probe".into(), profile_id: Uuid::nil() }).await?;
    loop {
        match conn.read().await? {
            ClientboundLoginPacket::LoginCompression(p) => conn.set_compression_threshold(p.compression_threshold),
            ClientboundLoginPacket::LoginFinished(_) => break,
            other => bail!("login: {other:?}"),
        }
    }
    conn.write(ServerboundLoginAcknowledged).await?;
    let mut conn = conn.config();
    let mut config = BTreeMap::<&str, u32>::new();
    loop {
        let packet = conn.read().await?;
        *config.entry(packet.name()).or_default() += 1;
        match packet {
            ClientboundConfigPacket::SelectKnownPacks(p) => {
                conn.write(ServerboundSelectKnownPacks { known_packs: p.known_packs }).await?;
            }
            ClientboundConfigPacket::FinishConfiguration(_) => break,
            _ => {}
        }
    }
    conn.write(ServerboundFinishConfiguration).await?;
    println!("config: {config:?}");

    let mut conn = conn.game();
    let mut play = BTreeMap::<String, u32>::new();
    let mut sizes = BTreeMap::<String, usize>::new();
    let mut reported = (play.clone(), sizes.clone());
    let mut chunks = Vec::new();
    let chunk_rules = acacia_java_bridge::wirecheck::java_rules(None);
    let mut loaded = std::collections::HashSet::new();
    let mut spawned = BTreeMap::<String, u32>::new();
    let mut listed = Vec::new();
    let deadline = tokio::time::sleep(Duration::from_secs(seconds));
    tokio::pin!(deadline);
    let mut script = script.iter().peekable();
    let started = tokio::time::Instant::now();
    let mut spawn = None;
    let (mut furnace, mut loading) = (false, Loading::new());
    let mut mobs = Vec::<(azalea_core::entity_id::MinecraftEntityId, Vec3)>::new();
    let mut sneaking = false;
    let mut ride = ride::Ride::new(matches!(scenario.as_deref(), Some("rideboat" | "ridehorse")));
    let mut echo = tokio::time::interval(Duration::from_millis(50));
    loop {
        let next_step = script.peek().map(|(at, _)| started + Duration::from_secs(*at));
        let frame = tokio::select! {
            f = conn.reader.raw.read() => f?,
            _ = echo.tick(), if ride.driving() => {
                if let Some(frame) = ride.frame() {
                    conn.writer.raw.write(&frame).await?;
                }
                continue;
            }
            _ = tokio::time::sleep_until(next_step.unwrap_or(started + Duration::from_secs(seconds))), if next_step.is_some() => {
                let (at, step) = script.next().unwrap();
                println!("t={at}s {step:?}");
                match step {
                    Step::Report => {
                        report_traffic(&play, &sizes, &reported);
                        reported = (play.clone(), sizes.clone());
                        loading.status();
                        ride.status().iter().for_each(|line| println!("{line}"));
                    }
                    Step::Keys(forward) => {
                        let input = ServerboundPlayerInput { forward: *forward, ..Default::default() };
                        conn.write(input).await?;
                        conn.write(ServerboundMovePlayerRot { look_direction: LookDirection::new(0.0, 0.0), flags: MoveFlags::default() }).await?;
                    }
                    Step::ReportSpawn => {
                        let pos = spawn.context("no spawn teleport")?;
                        conn.write(ServerboundMovePlayerPos { pos, flags: MoveFlags::default() }).await?;
                    }
                    Step::Command(command) => conn.write(ServerboundChatCommand { command: (*command).into() }).await?,
                    Step::Break([x, y, z]) => {
                        let pos = BlockPos::new(*x, *y, *z);
                        conn.write(ServerboundPlayerAction { action: Action::StartDestroyBlock, pos, direction: Direction::Up, seq: 1 }).await?
                    }
                    Step::Use([x, y, z]) | Step::UseNorth([x, y, z]) | Step::UseStand([x, y, z]) => {
                        let block_pos = BlockPos::new(*x, *y, *z);
                        let north = matches!(step, Step::UseNorth(_));
                        let (dy, dz) = if north { (0.5, 0.0) } else if matches!(step, Step::UseStand(_)) { (0.875, 0.5) } else { (1.0, 0.5) };
                        let location = Vec3 { x: *x as f64 + 0.5, y: *y as f64 + dy, z: *z as f64 + dz };
                        let direction = if north { Direction::North } else { Direction::Up };
                        let block_hit = BlockHit { block_pos, direction, location, inside: false, world_border: false };
                        conn.write(ServerboundUseItemOn { hand: InteractionHand::MainHand, block_hit, seq: 2 }).await?
                    }
                    Step::Respawn => conn.write(ServerboundClientCommand { action: ClientCommand::PerformRespawn }).await?,
                    Step::Attack | Step::Interact => {
                        let me = spawn.context("no spawn teleport")?;
                        let near = |m: &&(_, Vec3)| ((m.1.x - me.x).hypot(m.1.z - me.z) * 1000.0) as i64;
                        let picked = if matches!(step, Step::Attack) { mobs.last() } else { mobs.iter().min_by_key(near) };
                        let (id, at) = *picked.context("no mob to attack")?;
                        println!("attack {} at {:?}", id.0, at);
                        let (dx, dz, dy) = (at.x - me.x, at.z - me.z, at.y + 0.5 - (me.y + 1.62));
                        let yaw = (-dx.atan2(dz)).to_degrees() as f32;
                        let pitch = (-dy.atan2(dx.hypot(dz))).to_degrees() as f32;
                        conn.write(ServerboundMovePlayerRot { look_direction: LookDirection::new(yaw, pitch), flags: MoveFlags::default() }).await?;
                        match step {
                            Step::Attack => conn.write(ServerboundAttack { entity_id: id }).await?,
                            _ => conn.write(ServerboundInteract { entity_id: id, hand: InteractionHand::MainHand, location: LpVec3::Zero, using_secondary_action: sneaking }).await?,
                        }
                    }
                    Step::Close(container_id) => conn.write(ServerboundContainerClose { container_id: *container_id }).await?,
                    Step::Button(container_id, button_id) => conn.write(ServerboundContainerButtonClick { container_id: *container_id, button_id: *button_id }).await?,
                    Step::Trade(offer) => conn.write(ServerboundSelectTrade { item: *offer }).await?,
                    Step::Beacon(primary, secondary) => conn.write(ServerboundSetBeacon { primary: Some(*primary), secondary: *secondary }).await?,
                    Step::Rename(name) => conn.write(ServerboundRenameItem { name: (*name).into() }).await?,
                    Step::Sneak(shift) => {
                        sneaking = *shift;
                        conn.write(ServerboundPlayerInput { shift: *shift, ..Default::default() }).await?
                    }
                    Step::Click(..) | Step::RightClick(..) | Step::Shift(..) => conn.write(step.container_click()).await?,
                }
                continue;
            }
            _ = &mut deadline => break,
        };
        let mut cursor = Cursor::new(&frame[..]);
        let id: u32 = azalea_buf::AzBufVar::azalea_read_var(&mut cursor)?;
        // azalea misreads some vanilla encodings (light masks), so undecodable frames are counted, not fatal
        if let Some(line) = report::spawn_frame(id, &frame) {
            println!("{line}");
            (loaded.clear(), loading.level());
            *play.entry(format!("spawn frame #{id}")).or_default() += 1;
            continue;
        }
        if let Some(line) = report::map_frame(id, &frame) {
            println!("{line}");
            *play.entry("map_item_data".into()).or_default() += 1;
            continue;
        }
        if let Some(line) = report::particle_frame(id, &frame) {
            println!("{line}");
            *play.entry("level_particles".into()).or_default() += 1;
            continue;
        }
        let Ok(packet) = ClientboundGamePacket::read(id, &mut cursor) else {
            if !play.contains_key(&format!("undecoded #{id}")) {
                println!("UNDECODED #{id} ({} B)", frame.len());
            }
            *play.entry(format!("undecoded #{id}")).or_default() += 1;
            continue;
        };
        ride.observe(&packet).iter().for_each(|line| println!("{line}"));
        *play.entry(packet.name().to_owned()).or_default() += 1;
        *sizes.entry(packet.name().to_owned()).or_default() += frame.len();
        match packet {
            ClientboundGamePacket::PlayerPosition(p) => {
                println!("teleport {} to {:?}", p.id, p.change.pos);
                spawn.get_or_insert(p.change.pos);
                loading.position(p.change.pos.x, p.change.pos.z);
                let direction = p.change.look_direction;
                conn.write(ServerboundAcceptTeleportation { id: p.id, position: p.change.pos, direction }).await?;
            }
            ClientboundGamePacket::KeepAlive(p) => conn.write(ServerboundKeepAlive { id: p.id }).await?,
            ClientboundGamePacket::LevelChunkWithLight(p) => {
                if let Err(e) = report::chunk_check(&chunk_rules, &frame) {
                    println!("BAD chunk ({}, {}): {e}", p.x, p.z);
                    *play.entry("BAD chunk frame".into()).or_default() += 1;
                }
                chunks.push((p.x, p.z));
                if !p.chunk_data.block_entities.is_empty() || (p.x, p.z) == (0, 0) {
                    let kinds: Vec<_> = p.chunk_data.block_entities.iter().map(|b| b.kind).collect();
                    let maps: Vec<_> = p.chunk_data.heightmaps.iter().map(|(k, v)| (*k, v.len())).collect();
                    println!("chunk ({}, {}): heightmaps {maps:?}, block entities {kinds:?}", p.x, p.z);
                }
                loaded.insert((p.x, p.z));
                loading.chunk((p.x, p.z));
                if (p.x, p.z) == (0, 0) || (p.x, p.z) == (1, 1) {
                    let l = &p.light_data;
                    let lit = l.sky_updates.iter().map(|s| s.iter().filter(|&&b| b != 0).count()).sum::<usize>();
                    println!("chunk (0,0): sky mask {:?}, {} sky sections, {lit} lit bytes", l.sky_y_mask, l.sky_updates.len());
                }
            }
            ClientboundGamePacket::ForgetLevelChunk(p) => {
                // azalea reads the packed long correctly, so this catches a bridge that packed it wrongly
                if !loaded.remove(&(p.pos.x, p.pos.z)) {
                    println!("BAD forget_level_chunk of a chunk never sent: ({}, {})", p.pos.x, p.pos.z);
                }
                loading.forget((p.pos.x, p.pos.z));
            }
            ClientboundGamePacket::GameEvent(p) if p.event == EventType::WaitForLevelChunks => loading.wait_event(),
            ClientboundGamePacket::AddEntity(p) => {
                if !matches!(p.entity_type, azalea_registry::builtin::EntityKind::Player) {
                    mobs.push((p.id, p.position));
                    println!("{}", report::added(&p));
                }
                *spawned.entry(format!("{:?}", p.entity_type)).or_default() += 1
            }
            ClientboundGamePacket::PlayerInfoUpdate(p) => listed.extend(p.entries.iter().map(|e| e.profile.name.clone())),
            ClientboundGamePacket::SystemChat(p) => println!("chat: {} {:?}", p.content, p.content),
            ClientboundGamePacket::SectionBlocksUpdate(p) => println!("section blocks {:?} x{}", p.section_pos, p.states.len()),
            ClientboundGamePacket::BlockEntityData(p) => println!("block entity {:?} {:?} {:?}", p.pos, p.block_entity_type, p.tag),
            ClientboundGamePacket::BlockUpdate(p) => println!("block {:?} = {:?}", p.pos, p.block_state),
            ClientboundGamePacket::BlockChangedAck(p) => println!("ack {}", p.seq),
            ClientboundGamePacket::UpdateMobEffect(p) => {
                println!("effect + {:?} amplifier {} duration {} flags {:?}", p.mob_effect, p.data.amplifier, p.data.duration, p.data.flags)
            }
            ClientboundGamePacket::RemoveMobEffect(p) => println!("effect - {:?}", p.effect),
            ClientboundGamePacket::UpdateAttributes(p) => {
                let values: Vec<_> = p.values.iter().map(|v| format!("{:?} base {} modifiers {:?}", v.attribute, v.base, v.modifiers.iter().map(|m| (m.id.to_string(), m.amount)).collect::<Vec<_>>())).collect();
                println!("attributes {values:?}")
            }
            ClientboundGamePacket::SetDefaultSpawnPosition(p) => println!("spawn point {:?}", p.global_pos),
            ClientboundGamePacket::TakeItemEntity(p) => println!("take item {} by {} x{}", p.item_id, p.player_id.0, p.amount),
            ClientboundGamePacket::SetHealth(p) => println!("health {} food {}", p.health, p.food),
            ClientboundGamePacket::ContainerSetContent(p) => {
                let held: Vec<_> = p.items.iter().enumerate().filter(|(_, s)| !s.is_empty()).map(|(i, s)| format!("{i}={}", show(s))).collect();
                println!("window {} {held:?} cursor {}", p.container_id, show(&p.carried_item));
            }
            ClientboundGamePacket::ContainerSetSlot(p) => println!("window {} slot {} = {}", p.container_id, p.slot, show(&p.item_stack)),
            ClientboundGamePacket::OpenScreen(p) => {
                furnace = format!("{:?}", p.menu_type).contains("Furnace") || format!("{:?}", p.menu_type).contains("Smoker");
                println!("open screen {} {:?} {}", p.container_id, p.menu_type, p.title)
            }
            ClientboundGamePacket::UpdateRecipes(p) => {
                let sets: Vec<_> = p.item_sets.iter().map(|(k, v)| format!("{k}={}", v.items.len())).collect();
                println!("recipes: {} stonecutter, sets {sets:?}", p.stonecutter_recipes.len())
            }
            ClientboundGamePacket::MerchantOffers(p) => report::offers(&p).iter().for_each(|l| println!("{l}")),
            ClientboundGamePacket::ContainerClose(p) => println!("close screen {}", p.container_id),
            ClientboundGamePacket::ContainerSetData(p) if p.id != 2 || !furnace => println!("window {} property {} = {}", p.container_id, p.id, p.value),
            ClientboundGamePacket::SetCursorItem(p) => println!("cursor = {}", show(&p.contents)),
            ClientboundGamePacket::SetEntityMotion(p) if p.id.0 == 1 => println!("pushed {:?}", p.delta.to_vec3()),
            ClientboundGamePacket::SetTime(p) => println!("{}", report::time_line(&p)),
            p if report::effect(&p).is_some() => println!("{}", report::effect(&p).unwrap_or_default()),
            ClientboundGamePacket::CustomPayload(p) if answer_forms && p.identifier.to_string() == "acacia_bridge:form" => {
                let form: serde_json::Value = serde_json::from_slice(&p.data)?;
                println!("form payload: {form}");
                if let Some(reply) = form_reply(&form) {
                    println!("form reply: {reply}");
                    let identifier = p.identifier.clone();
                    conn.write(ServerboundCustomPayload { identifier, data: UnsizedByteArray(reply.to_string().into_bytes()) }).await?;
                }
            }
            ClientboundGamePacket::Disconnect(p) => bail!("disconnected: {}", p.reason),
            _ => {}
        }
        if loading.poll() {
            conn.write(ServerboundPlayerLoaded).await?;
        }
    }
    println!("play: {play:?}");
    println!("listed: {listed:?}");
    println!("spawned: {spawned:?}");
    report::chunk_summary(&mut chunks, &loaded);
    loading.summary();
    Ok(())
}
