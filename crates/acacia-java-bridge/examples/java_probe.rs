//! Headless Java 26.3 client for bridge smoke tests: logs in, confirms the spawn teleport and prints a
//! summary of the play packets received in the first seconds.
//! Usage: `cargo run --example java_probe -- <host:port> [seconds] [walk|dig|die|blast|inv|chest|form]`
//! `form` answers the forms of a BDS running tools/formtest-pack (see docs/DESIGN.md, Forms).
//! `walk` holds forward facing +Z for 3 s, then reports the spawn position: the bridge should answer with a
//! correction teleport to where acacia walked the player.

use std::{collections::BTreeMap, io::Cursor, net::SocketAddr, time::Duration};

use anyhow::{Context, bail};
use azalea_protocol::{
    connect::Connection,
    packets::{
        ClientIntention, PROTOCOL_VERSION, ProtocolPacket,
        config::{
            ClientboundConfigPacket, s_finish_configuration::ServerboundFinishConfiguration,
            s_select_known_packs::ServerboundSelectKnownPacks,
        },
        game::{
            ClientboundGamePacket, s_accept_teleportation::ServerboundAcceptTeleportation,
            s_keep_alive::ServerboundKeepAlive, s_move_player_pos::ServerboundMovePlayerPos,
            s_chat_command::ServerboundChatCommand, s_move_player_rot::ServerboundMovePlayerRot,
            s_client_command::{Action as ClientCommand, ServerboundClientCommand},
            s_container_click::{HashedStack, ServerboundContainerClick},
            s_container_close::ServerboundContainerClose,
            s_attack::ServerboundAttack, s_custom_payload::ServerboundCustomPayload,
            s_interact::InteractionHand,
            s_player_action::{Action, ServerboundPlayerAction},
            s_use_item_on::{BlockHit, ServerboundUseItemOn},
            s_player_input::ServerboundPlayerInput,
        },
        handshake::s_intention::ServerboundIntention,
        login::{ClientboundLoginPacket, s_hello::ServerboundHello, s_login_acknowledged::ServerboundLoginAcknowledged},
    },
};
use azalea_buf::UnsizedByteArray;
use azalea_core::{
    direction::Direction,
    position::{BlockPos, Vec3},
};
use azalea_entity::LookDirection;
use azalea_inventory::operations::ClickType;
use azalea_buf::{AzBuf, AzBufVar};
use azalea_protocol::common::movements::MoveFlags;
use uuid::Uuid;

#[derive(Debug)]
enum Step {
    Keys(bool),
    ReportSpawn,
    Command(&'static str),
    Break([i32; 3]),
    /// Right-click the centre of the top face.
    Use([i32; 3]),
    /// The death screen's button.
    Respawn,
    /// A left click in a window (0 is the player's inventory): window id, slot.
    Click(i32, i16, ClickType),
    Close(i32),
    /// Face the newest mob and hit it.
    Attack,
}

/// Dies, then respawns: the bridge should answer with a Java respawn (undecodable #84 for azalea), a teleport
/// and the chunks again.
const DIE: &[(u64, Step)] = &[(4, Step::Command("kill")), (7, Step::Respawn)];

/// To the Nether and back: a Java respawn into the nether (type, short column), then the overworld again.
const DIM: &[(u64, Step)] = &[
    (4, Step::Command("execute in nether run tp @s 30 70 30")),
    (14, Step::Command("execute in overworld run tp @s 0 -60 0")),
];

/// Moves the scene's dirt from hotbar slot 0 (Java 36) into the main inventory (Java 9), then shift-clicks it back.
const INV: &[(u64, Step)] = &[
    (4, Step::Click(0, 36, ClickType::Pickup)),
    (5, Step::Click(0, 9, ClickType::Pickup)),
    (7, Step::Click(0, 9, ClickType::QuickMove)),
];

/// A chest with cobblestone two blocks south, opened; its first stack shift-clicked out, then closed.
const CHEST: &[(u64, Step)] = &[
    (3, Step::Command("setblock 0 -60 2 chest")),
    (4, Step::Command("replaceitem block 0 -60 2 slot.container 0 cobblestone 5")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Click(1, 0, ClickType::QuickMove)),
    (9, Step::Close(1)),
];

/// A chicken two blocks south, hit with strength: hurt animation, health, death event, then its removal.
const FIGHT: &[(u64, Step)] = &[
    (3, Step::Command("effect @s strength 60 5 true")),
    (3, Step::Command("summon chicken ~ ~ ~2")),
    (5, Step::Attack),
    (6, Step::Attack),
    (7, Step::Attack),
    (9, Step::Command("damage @s 2")),
];

/// Primed TNT two blocks south: the blast should push the player (a motion packet for entity 1).
const BLAST: &[(u64, Step)] = &[(4, Step::Command("summon tnt ~ ~ ~2"))];

/// Breaks the grass two blocks south of spawn, then places the held block on the grass beside the hole (the
/// hole's floor is barely in sight from spawn).
const DIG: &[(u64, Step)] = &[(4, Step::Break([0, -61, 2])), (7, Step::Use([1, -61, 2]))];

/// Seconds after play starts → action.
const WALK: &[(u64, Step)] =
    &[(4, Step::Keys(true)), (7, Step::Keys(false)), (8, Step::ReportSpawn), (9, Step::Command("say hello from java"))];
// TODO: a plain chat line too (ServerboundChat needs the last-seen bookkeeping)

/// Scripted answers for tools/formtest-pack: pick the second button, say yes, fill in the custom form, close the last.
fn form_reply(form: &serde_json::Value) -> Option<serde_json::Value> {
    use serde_json::json;
    let id = &form["id"];
    if form["op"] != "open" {
        return None;
    }
    Some(match form["type"].as_str()? {
        "simple" if form["title"] == "Close me" => json!({ "id": id, "close": true }),
        "simple" => json!({ "id": id, "button": 1 }),
        "modal" => json!({ "id": id, "modal": true }),
        _ => json!({ "id": id, "values": ["bob", false, 12, 0] }),
    })
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let addr: SocketAddr = args.next().context("bridge address")?.parse()?;
    let seconds: u64 = args.next().map_or(Ok(5), |s| s.parse())?;
    let scenario = args.next();
    let answer_forms = scenario.as_deref() == Some("form");
    let script: &[(u64, Step)] = match scenario.as_deref() {
        Some("walk") => WALK,
        Some("dig") => DIG,
        Some("die") => DIE,
        Some("blast") => BLAST,
        Some("inv") => INV,
        Some("chest") => CHEST,
        Some("dim") => DIM,
        Some("fight") => FIGHT,
        _ => &[],
    };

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
    let mut chunks = Vec::new();
    let mut loaded = std::collections::HashSet::new();
    let mut spawned = BTreeMap::<String, u32>::new();
    let mut listed = Vec::new();
    let deadline = tokio::time::sleep(Duration::from_secs(seconds));
    tokio::pin!(deadline);
    let mut script = script.iter().peekable();
    let started = tokio::time::Instant::now();
    let mut spawn = None;
    let mut mobs = Vec::<(azalea_core::entity_id::MinecraftEntityId, Vec3)>::new();
    loop {
        let next_step = script.peek().map(|(at, _)| started + Duration::from_secs(*at));
        let frame = tokio::select! {
            f = conn.reader.raw.read() => f?,
            _ = tokio::time::sleep_until(next_step.unwrap_or(started + Duration::from_secs(seconds))), if next_step.is_some() => {
                let (at, step) = script.next().unwrap();
                println!("t={at}s {step:?}");
                match step {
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
                        conn.write(ServerboundPlayerAction { action: Action::StartDestroyBlock, pos, direction: Direction::Up, seq: 1 })
                            .await?
                    }
                    Step::Use([x, y, z]) => {
                        let block_pos = BlockPos::new(*x, *y, *z);
                        let location = Vec3 { x: *x as f64 + 0.5, y: *y as f64 + 1.0, z: *z as f64 + 0.5 };
                        let block_hit = BlockHit { block_pos, direction: Direction::Up, location, inside: false, world_border: false };
                        conn.write(ServerboundUseItemOn { hand: InteractionHand::MainHand, block_hit, seq: 2 }).await?
                    }
                    Step::Respawn => conn.write(ServerboundClientCommand { action: ClientCommand::PerformRespawn }).await?,
                    Step::Attack => {
                        let (id, at) = *mobs.last().context("no mob to attack")?;
                        let me = spawn.context("no spawn teleport")?;
                        println!("attack {} at {:?}", id.0, at);
                        let (dx, dz, dy) = (at.x - me.x, at.z - me.z, at.y + 0.5 - (me.y + 1.62));
                        let yaw = (-dx.atan2(dz)).to_degrees() as f32;
                        let pitch = (-dy.atan2(dx.hypot(dz))).to_degrees() as f32;
                        conn.write(ServerboundMovePlayerRot { look_direction: LookDirection::new(yaw, pitch), flags: MoveFlags::default() }).await?;
                        conn.write(ServerboundAttack { entity_id: id }).await?
                    }
                    Step::Close(container_id) => conn.write(ServerboundContainerClose { container_id: *container_id }).await?,
                    Step::Click(container_id, slot_num, click_type) => {
                        // the bridge ignores the client's predicted slots and cursor
                        let click = ServerboundContainerClick {
                            container_id: *container_id,
                            state_id: 0,
                            slot_num: *slot_num,
                            button_num: 0,
                            click_type: click_type.clone(),
                            changed_slots: Default::default(),
                            carried_item: HashedStack(None),
                        };
                        conn.write(click).await?
                    }
                }
                continue;
            }
            _ = &mut deadline => break,
        };
        let mut cursor = Cursor::new(&frame[..]);
        let id: u32 = azalea_buf::AzBufVar::azalea_read_var(&mut cursor)?;
        // azalea misreads some vanilla encodings (light masks), so undecodable frames are counted, not fatal
        let Ok(packet) = ClientboundGamePacket::read(id, &mut cursor) else {
            // the bridge writes Respawn itself: dimension type, then the level name
            if id == 84 {
                let kind = u32::azalea_read_var(&mut cursor)?;
                let name = azalea_registry::identifier::Identifier::azalea_read(&mut cursor)?;
                println!("respawn (frame): dimension type {kind}, level {name}");
                loaded.clear();
            }
            if !play.contains_key(&format!("undecoded #{id}")) {
                println!("UNDECODED #{id} ({} B)", frame.len());
            }
            *play.entry(format!("undecoded #{id}")).or_default() += 1;
            continue;
        };
        *play.entry(packet.name().to_owned()).or_default() += 1;
        match packet {
            ClientboundGamePacket::PlayerPosition(p) => {
                println!("teleport {} to {:?}", p.id, p.change.pos);
                spawn.get_or_insert(p.change.pos);
                let direction = p.change.look_direction;
                conn.write(ServerboundAcceptTeleportation { id: p.id, position: p.change.pos, direction }).await?;
            }
            ClientboundGamePacket::KeepAlive(p) => conn.write(ServerboundKeepAlive { id: p.id }).await?,
            ClientboundGamePacket::LevelChunkWithLight(p) => {
                chunks.push((p.x, p.z));
                loaded.insert((p.x, p.z));
                if (p.x, p.z) == (0, 0) || (p.x, p.z) == (1, 1) {
                    let l = &p.light_data;
                    let lit = l.sky_updates.iter().map(|s| s.iter().filter(|&&b| b != 0).count()).sum::<usize>();
                    println!("chunk (0,0): sky mask {:?}, {} sky sections, {lit} lit bytes", l.sky_y_mask, l.sky_updates.len());
                }
            }
            ClientboundGamePacket::ForgetLevelChunk(p) => {
                loaded.remove(&(p.pos.x, p.pos.z));
            }
            ClientboundGamePacket::AddEntity(p) => {
                if !matches!(p.entity_type, azalea_registry::builtin::EntityKind::Player) {
                    mobs.push((p.id, p.position));
                }
                *spawned.entry(format!("{:?}", p.entity_type)).or_default() += 1
            }
            ClientboundGamePacket::HurtAnimation(p) => println!("hurt animation {}", p.id.0),
            ClientboundGamePacket::EntityEvent(p) => println!("entity event {} on {}", p.event_id, p.entity_id.0),
            ClientboundGamePacket::Animate(p) => println!("animate {:?} on {}", p.action, p.id.0),
            ClientboundGamePacket::SetEntityData(p) => println!("entity data {} {:?}", p.id.0, p.packed_items.0),
            ClientboundGamePacket::RemoveEntities(p) => println!("removed {:?}", p.entity_ids),
            ClientboundGamePacket::PlayerInfoUpdate(p) => listed.extend(p.entries.iter().map(|e| e.profile.name.clone())),
            ClientboundGamePacket::SystemChat(p) => println!("chat: {}", p.content),
            ClientboundGamePacket::BlockUpdate(p) => println!("block {:?} = {:?}", p.pos, p.block_state),
            ClientboundGamePacket::BlockChangedAck(p) => println!("ack {}", p.seq),
            ClientboundGamePacket::SetHealth(p) => println!("health {} food {}", p.health, p.food),
            ClientboundGamePacket::ContainerSetContent(p) => {
                let held: Vec<_> = p.items.iter().enumerate().filter(|(_, s)| !s.is_empty()).map(|(i, s)| format!("{i}={s:?}")).collect();
                println!("window {} {held:?} cursor {:?}", p.container_id, p.carried_item);
            }
            ClientboundGamePacket::ContainerSetSlot(p) => println!("window {} slot {} = {:?}", p.container_id, p.slot, p.item_stack),
            ClientboundGamePacket::OpenScreen(p) => println!("open screen {} {:?} {}", p.container_id, p.menu_type, p.title),
            ClientboundGamePacket::ContainerClose(p) => println!("close screen {}", p.container_id),
            ClientboundGamePacket::SetCursorItem(p) => println!("cursor = {:?}", p.contents),
            ClientboundGamePacket::SetEntityMotion(p) if p.id.0 == 1 => println!("pushed {:?}", p.delta.to_vec3()),
            ClientboundGamePacket::Respawn(_) => {
                println!("respawn after {} chunks", chunks.len());
                // the client starts a new, empty level
                loaded.clear();
            }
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
    }
    println!("play: {play:?}");
    println!("listed: {listed:?}");
    println!("spawned: {spawned:?}");
    if !chunks.is_empty() {
        chunks.sort();
        let (xs, zs): (Vec<i32>, Vec<i32>) = chunks.iter().copied().unzip();
        let range = |v: &[i32]| (*v.iter().min().unwrap(), *v.iter().max().unwrap());
        println!("chunks: {} in x {:?} z {:?}, has (0,0): {}", chunks.len(), range(&xs), range(&zs), chunks.contains(&(0, 0)));
        println!("loaded at the end: {}, has (0,0): {}", loaded.len(), loaded.contains(&(0, 0)));
    }
    Ok(())
}

