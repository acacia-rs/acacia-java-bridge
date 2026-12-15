//! What the probe does with each clientbound play packet: the replies a client owes, the lines it prints, the counts.

use std::collections::{BTreeMap, HashSet};

use acacia_java_client::Link;
use acacia_java_proto::packets::{AcceptTeleportation, ClientboundAbilities, Empty, PlayerPosition, SetHealth};
use acacia_java_proto::registry::{ATTRIBUTE, BLOCK_ENTITY_TYPE, MENU, MOB_EFFECT};
use acacia_java_proto::server::config::CustomPayload;
use acacia_java_proto::server::play::chunks::blocks::{BlockEntityData, BlockUpdate, SectionBlocksUpdate};
use acacia_java_proto::server::play::chunks::chunk_packet::{ForgetLevelChunk, LevelChunkWithLight};
use acacia_java_proto::server::play::chunks::light::BitSet;
use acacia_java_proto::server::play::chunks::world::{GameEvent, SetDefaultSpawnPosition, SetTime, game_event};
use acacia_java_proto::server::play::containers::{
    ContainerClose, ContainerSetContent, ContainerSetData, ContainerSetSlot, MerchantOffers, OpenScreen, SetCursorItem, SystemChat,
};
use acacia_java_proto::server::play::entities::{
    effects::{RemoveMobEffect, UpdateAttributes, UpdateMobEffect}, movement::SetEntityMotion, player_info::PlayerInfoUpdate, spawn::AddEntity,
    status::TakeItemEntity,
};
use acacia_java_proto::text::Component;
use acacia_java_proto::{Error, Wire, entity_types::ENTITY_TYPES, ids::play::{clientbound as from, serverbound as to}, recipes::read_update_recipes};
use anyhow::bail;

use crate::effects::effect;
use crate::loading::Loading;
use crate::report::{self, block_pos, camel, entry, plain, show, vec3};
use crate::ride::Ride;
use crate::steps::{Aim, put};
use crate::{commands, frames, scripts::form_reply};

pub struct Probe {
    pub play: BTreeMap<String, u32>,
    pub sizes: BTreeMap<String, usize>,
    pub reported: report::Counts,
    pub aim: Aim,
    pub loading: Loading,
    pub ride: Ride,
    chunks: Vec<(i32, i32)>,
    loaded: HashSet<(i32, i32)>,
    spawned: BTreeMap<String, u32>,
    listed: Vec<String>,
    rules: acacia_java_bridge::wirecheck::Rules,
    furnace: bool,
    answer_forms: bool,
}

fn read<T: Wire>(body: &[u8]) -> Result<T, Error> {
    T::read(&mut &body[..])
}

fn words(set: &BitSet) -> Vec<u64> {
    set.0.chunks(8).map(|c| c.iter().rev().fold(0, |w, &b| w << 8 | u64::from(b))).collect()
}

fn game_event_name(event: u8) -> String {
    const NAMES: [&str; 14] = [
        "NoRespawnBlockAvailable", "StartRaining", "StopRaining", "ChangeGameMode", "WinGame", "DemoEvent", "PlayArrowHitSound", "RainLevelChange",
        "ThunderLevelChange", "PufferfishSting", "GuardianElderEffect", "ImmediateRespawn", "LimitedCrafting", "WaitForLevelChunks",
    ];
    NAMES.get(usize::from(event)).map_or_else(|| format!("#{event}"), |n| (*n).to_owned())
}

impl Probe {
    pub fn new(drives: bool, answer_forms: bool) -> Self {
        Self {
            play: BTreeMap::new(),
            sizes: BTreeMap::new(),
            reported: Default::default(),
            aim: Aim::default(),
            loading: Loading::new(),
            ride: Ride::new(drives),
            chunks: Vec::new(),
            loaded: HashSet::new(),
            spawned: BTreeMap::new(),
            listed: Vec::new(),
            rules: acacia_java_bridge::wirecheck::java_rules(None),
            furnace: false,
            answer_forms,
        }
    }

    fn count(&mut self, name: String, bytes: Option<usize>) {
        if let Some(bytes) = bytes {
            *self.sizes.entry(name.clone()).or_default() += bytes;
        }
        *self.play.entry(name).or_default() += 1;
    }

    pub fn handle(&mut self, link: &Link, id: i32, body: &[u8]) -> anyhow::Result<()> {
        // frames the proto codecs are not trusted with: read by hand, counted apart
        if let Some(line) = frames::spawn_frame(id, body) {
            println!("{line}");
            (self.loaded.clear(), self.loading.level());
            self.count(format!("spawn frame #{id}"), None);
            return Ok(());
        }
        let by_hand = [(commands::tree_frame(id, body), "commands"), (frames::map_frame(id, body), "map_item_data"), (frames::particle_frame(id, body), "level_particles")];
        if let Some((line, name)) = by_hand.into_iter().find_map(|(line, name)| line.map(|l| (l, name))) {
            println!("{line}");
            self.count(name.to_owned(), None);
            return Ok(());
        }
        if let Some(line) = self.ride.observe(id, body) {
            println!("{line}");
        }
        let name = from::name(id).unwrap_or("unknown").to_owned();
        let size = body.len() + if id < 128 { 1 } else { 2 };
        match self.dispatch(link, id, body) {
            Ok(()) => self.count(name, Some(size)),
            Err(e) if e.is::<Error>() => {
                if !self.play.contains_key(&format!("undecoded #{id}")) {
                    println!("UNDECODED #{id} ({size} B)\nundecoded #{id} ({name}): {e}");
                }
                self.count(format!("undecoded #{id}"), None);
                return Ok(());
            }
            Err(e) => return Err(e),
        }
        if self.loading.poll() {
            put(link, to::PLAYER_LOADED, &Empty {})?;
        }
        Ok(())
    }

    fn dispatch(&mut self, link: &Link, id: i32, body: &[u8]) -> anyhow::Result<()> {
        if let Some(line) = effect(id, body)? {
            println!("{line}");
            return Ok(());
        }
        match id {
            from::PLAYER_POSITION => {
                let p: PlayerPosition = read(body)?;
                let c = &p.change;
                println!("teleport {} to {}", p.id.0, vec3([c.x, c.y, c.z]));
                self.aim.spawn.get_or_insert([c.x, c.y, c.z]);
                self.loading.position(c.x, c.z);
                put(link, to::ACCEPT_TELEPORTATION, &AcceptTeleportation { id: p.id, x: c.x, y: c.y, z: c.z, y_rot: c.y_rot, x_rot: c.x_rot })?;
            }
            from::LEVEL_CHUNK_WITH_LIGHT => self.chunk(body)?,
            from::FORGET_LEVEL_CHUNK => {
                let pos = read::<ForgetLevelChunk>(body)?.pos;
                if !self.loaded.remove(&(pos.x, pos.z)) {
                    println!("BAD forget_level_chunk of a chunk never sent: ({}, {})", pos.x, pos.z);
                }
                self.loading.forget((pos.x, pos.z));
            }
            from::GAME_EVENT => {
                let p: GameEvent = read(body)?;
                if p.event == game_event::LEVEL_CHUNKS_LOAD_START {
                    self.loading.wait_event();
                } else {
                    println!("game event {} {}", game_event_name(p.event), p.param);
                }
            }
            from::PLAYER_ABILITIES => {
                let p: ClientboundAbilities = read(body)?;
                println!("abilities {} speeds {} {}", p.flags, p.flying_speed, p.walking_speed);
            }
            from::ADD_ENTITY => {
                let p: AddEntity = read(body)?;
                let kind = ENTITY_TYPES.get(p.entity_type.0 as usize).map_or("unknown", |n| n.trim_start_matches("minecraft:"));
                if kind != "player" {
                    self.aim.mobs.push((p.id.0, [p.x, p.y, p.z]));
                    let falling = if kind == "falling_block" { format!(" = state {}", p.data.0) } else { String::new() };
                    println!("spawn {} {} data {} at {}{falling}", p.id.0, camel(kind), p.data.0, vec3([p.x, p.y, p.z]));
                }
                *self.spawned.entry(camel(kind)).or_default() += 1;
            }
            from::PLAYER_INFO_UPDATE => self.listed.extend(read::<PlayerInfoUpdate>(body)?.entries.into_iter().map(|e| e.name)),
            from::SYSTEM_CHAT => {
                let content = read::<SystemChat>(body)?.content;
                println!("chat: {} {}", plain(&content), content.to_json());
            }
            from::SECTION_BLOCKS_UPDATE => {
                let p: SectionBlocksUpdate = read(body)?;
                println!("section blocks {:?} x{}", p.section, p.changes.len());
            }
            from::BLOCK_ENTITY_DATA => {
                let p: BlockEntityData = read(body)?;
                println!("block entity {} {} {:?}", block_pos(p.pos), camel(&entry(&BLOCK_ENTITY_TYPE, p.kind.0)), p.tag);
            }
            from::BLOCK_UPDATE => {
                let p: BlockUpdate = read(body)?;
                println!("block {} = state {}", block_pos(p.pos), p.state.0);
            }
            from::BLOCK_CHANGED_ACK => println!("ack {}", read::<acacia_java_proto::actions::BlockChangedAck>(body)?.sequence.0),
            from::UPDATE_MOB_EFFECT => {
                let p: UpdateMobEffect = read(body)?;
                println!("effect + {} on {} amplifier {} duration {} flags {}", camel(&entry(&MOB_EFFECT, p.effect.0)), p.entity.0, p.amplifier.0, p.duration.0, p.flags);
            }
            from::REMOVE_MOB_EFFECT => {
                let p: RemoveMobEffect = read(body)?;
                println!("effect - {} on {}", camel(&entry(&MOB_EFFECT, p.effect.0)), p.entity.0);
            }
            from::UPDATE_ATTRIBUTES => {
                let values: Vec<_> = read::<UpdateAttributes>(body)?
                    .attributes
                    .iter()
                    .map(|v| format!("{} base {} modifiers {:?}", camel(&entry(&ATTRIBUTE, v.attribute.0)), v.base, v.modifiers.iter().map(|m| (m.id.clone(), m.amount)).collect::<Vec<_>>()))
                    .collect();
                println!("attributes {values:?}");
            }
            from::SET_DEFAULT_SPAWN_POSITION => println!("spawn point {:?}", read::<SetDefaultSpawnPosition>(body)?.pos),
            from::TAKE_ITEM_ENTITY => {
                let p: TakeItemEntity = read(body)?;
                println!("take item {} by {} x{}", p.item.0, p.collector.0, p.amount.0);
            }
            from::SET_HEALTH => {
                let p: SetHealth = read(body)?;
                println!("health {} food {}", p.health, p.food.0);
            }
            from::CONTAINER_SET_CONTENT => {
                let p: ContainerSetContent = read(body)?;
                let held: Vec<_> = p.items.iter().enumerate().filter(|(_, s)| s.is_some()).map(|(i, s)| format!("{i}={}", show(s))).collect();
                println!("window {} {held:?} cursor {}", p.container.0, show(&p.carried));
            }
            from::CONTAINER_SET_SLOT => {
                let p: ContainerSetSlot = read(body)?;
                println!("window {} slot {} = {}", p.container.0, p.slot, show(&p.item));
            }
            from::OPEN_SCREEN => {
                let p: OpenScreen = read(body)?;
                let menu = camel(&entry(&MENU, p.menu));
                self.furnace = menu.contains("Furnace") || menu.contains("Smoker");
                let title = Component::read(&mut &p.title[..]).map(|t| plain(&t))?;
                println!("open screen {} {menu} {title}", p.container);
            }
            from::UPDATE_RECIPES => println!("recipes: {} stonecutter", read_update_recipes(&mut &body[..])?.len()),
            from::MERCHANT_OFFERS => report::offers(&read::<MerchantOffers>(body)?).iter().for_each(|l| println!("{l}")),
            from::CONTAINER_CLOSE => println!("close screen {}", read::<ContainerClose>(body)?.container.0),
            from::CONTAINER_SET_DATA => {
                let p: ContainerSetData = read(body)?;
                if p.id != 2 || !self.furnace {
                    println!("window {} property {} = {}", p.container.0, p.id, p.value);
                }
            }
            from::SET_CURSOR_ITEM => println!("cursor = {}", show(&read::<SetCursorItem>(body)?.item)),
            from::SET_ENTITY_MOTION => {
                let p: SetEntityMotion = read(body)?;
                if p.entity.0 == 1 {
                    println!("pushed {}", vec3(p.movement.0));
                }
            }
            from::SET_TIME => println!("{}", report::time_line(&read::<SetTime>(body)?)),
            from::CUSTOM_PAYLOAD if self.answer_forms => self.form(link, body)?,
            from::DISCONNECT => bail!("disconnected: {}", plain(&read::<Component>(body)?)),
            _ => {}
        }
        Ok(())
    }

    fn chunk(&mut self, body: &[u8]) -> Result<(), Error> {
        if let Err(e) = report::chunk_check(&self.rules, body) {
            let (x, z) = (read::<i32>(body)?, read::<i32>(body.get(4..).unwrap_or_default())?);
            println!("BAD chunk ({x}, {z}): {e}");
            *self.play.entry("BAD chunk frame".into()).or_default() += 1;
        }
        let p: LevelChunkWithLight = read(body)?;
        let pos = (p.x, p.z);
        self.chunks.push(pos);
        if !p.chunk.block_entities.is_empty() || pos == (0, 0) {
            let kinds: Vec<_> = p.chunk.block_entities.iter().map(|b| camel(&entry(&BLOCK_ENTITY_TYPE, b.kind.0))).collect();
            let maps: Vec<_> = p.chunk.heightmaps.iter().map(|h| (h.kind, h.data.len())).collect();
            println!("chunk ({}, {}): heightmaps {maps:?}, block entities {kinds:?}", p.x, p.z);
        }
        self.loaded.insert(pos);
        self.loading.chunk(pos);
        if pos == (0, 0) || pos == (1, 1) {
            let lit = p.light.sky.iter().map(|s| s.iter().filter(|&&b| b != 0).count()).sum::<usize>();
            println!("chunk (0,0): sky mask {:?}, {} sky sections, {lit} lit bytes", words(&p.light.sky_mask), p.light.sky.len());
        }
        Ok(())
    }

    fn form(&self, link: &Link, body: &[u8]) -> anyhow::Result<()> {
        let p: CustomPayload = read(body)?;
        if p.channel != "acacia_bridge:form" {
            return Ok(());
        }
        let form: serde_json::Value = serde_json::from_slice(&p.data)?;
        println!("form payload: {form}");
        if let Some(reply) = form_reply(&form) {
            println!("form reply: {reply}");
            put(link, to::CUSTOM_PAYLOAD, &CustomPayload { channel: p.channel, data: reply.to_string().into_bytes() })?;
        }
        Ok(())
    }

    pub fn summary(&mut self) {
        println!("play: {:?}", self.play);
        println!("listed: {:?}", self.listed);
        println!("spawned: {:?}", self.spawned);
        report::chunk_summary(&mut self.chunks, &self.loaded);
        self.loading.summary();
    }
}
