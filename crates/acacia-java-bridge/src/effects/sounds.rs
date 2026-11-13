//! Bedrock sounds → Java `Sound` packets: `PlaySound` by name, `LevelSoundEvent` by (event, entity or block) and the
//! sound-only `LevelEvent`s.

use std::str::FromStr;

use acacia_bot::{
    Bot,
    proto::packets::{EntityEvent, EntityEventEventId, LevelEvent, LevelSoundEvent, PlaySound},
    state::PLAYER_KIND,
};
use azalea_core::entity_id::MinecraftEntityId;
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_sound::{ClientboundSound, SoundSource},
    c_sound_entity::ClientboundSoundEntity,
};
use azalea_registry::{Holder, builtin::SoundEvent};

use crate::entities::{EntitySync, PLAYER_ID};

use super::{
    blocks,
    table::{TABLES, norm},
};

/// Why a sound was not translated; the key the drop count is kept under.
pub type Miss = String;

const STEP_VOLUME: f32 = 0.15;
/// Bedrock's instrument numbers → the end of Java's `block.note_block.<name>`.
const NOTE_INSTRUMENTS: [&str; 16] = [
    "harp", "basedrum", "snare", "hat", "bass", "bell", "flute", "chime", "guitar", "xylophone", "iron_xylophone", "cow_bell",
    "didgeridoo", "bit", "banjo", "pling",
];
/// Block events, normalised → the verb in Java's `block.<group>.<verb>`.
const BLOCK_EVENTS: [(&str, &str); 6] =
    [("breakblock", "break"), ("break", "break"), ("place", "place"), ("hit", "hit"), ("step", "step"), ("fall", "fall")];

pub fn named(p: &PlaySound) -> Result<ClientboundGamePacket, Miss> {
    let sound = *TABLES.named.get(p.name.as_str()).ok_or_else(|| format!("playsound {}", p.name))?;
    // coordinates come in eighths of a block, the unit Java's packet uses too
    let c = &p.coordinates;
    Ok(packet(sound, SoundSource::Master, [c.x, c.y, c.z], p.volume, p.pitch))
}

pub fn level_sound(bot: &Bot, entities: &EntitySync, p: &LevelSoundEvent) -> Result<ClientboundGamePacket, Miss> {
    let event = alias(norm(&p.sound_id));
    let kind = p.entity_type.trim_start_matches(':');
    let at = [p.position.x, p.position.y, p.position.z].map(|v| (v * 8.0) as i32);
    let block = block_name(bot, p.extra_data).filter(|_| kind.is_empty() || kind == "minecraft:player");
    let volume = if event == "step" { STEP_VOLUME } else { 1.0 };
    if let (Some(block), Some((_, verb))) = (block, BLOCK_EVENTS.iter().find(|(e, _)| *e == event)) {
        let sound = block_sound(&block, &event, verb).ok_or_else(|| format!("block sound {event} {block}"))?;
        return Ok(packet(sound, SoundSource::Blocks, at, volume, 1.0));
    }
    if event == "note" {
        return Ok(note(p.extra_data, at));
    }
    let sound = entity_sound(&event, kind)?;
    let pitch = if p.is_baby_mob { 1.5 } else { 1.0 };
    Ok(match java_entity(bot, entities, p.entity_unique_id) {
        Some(id) => entity_packet(sound, id, volume, pitch),
        None => packet(sound, SoundSource::Neutral, at, volume, pitch),
    })
}

/// The server sends no hurt sound; Bedrock clients play it on the hurt event, Java clients on nothing.
pub fn hurt(bot: &Bot, entities: &EntitySync, p: &EntityEvent) -> Option<Result<ClientboundGamePacket, Miss>> {
    if p.event_id != EntityEventEventId::HurtAnimation {
        return None;
    }
    let state = bot.state();
    let own = p.runtime_entity_id == state.player.runtime_entity_id;
    let kind = if own { PLAYER_KIND } else { state.entities.get(p.runtime_entity_id)?.kind.as_str() };
    let id = if own { Some(PLAYER_ID) } else { entities.java_id(p.runtime_entity_id) }?;
    Some(entity_sound("hurt", kind).map(|sound| entity_packet(sound, id, 1.0, 1.0)))
}

/// The entity's own row, else the event's for any entity; a muted pair has no Java sound.
fn entity_sound(event: &str, kind: &str) -> Result<SoundEvent, Miss> {
    let (table, mute) = (&TABLES.entity, &TABLES.mute);
    let silent = || Err(format!("silent {event} [{kind}]"));
    if mute.contains(&(event, kind)) {
        return silent();
    }
    if let Some(sound) = table.get(&(event, kind)) {
        return Ok(*sound);
    }
    if mute.contains(&(event, "")) {
        return silent();
    }
    table.get(&(event, "")).copied().ok_or_else(|| format!("sound {event} [{kind}]"))
}

/// The Java id of the entity a sound belongs to, when the bridge has sent that entity.
fn java_entity(bot: &Bot, entities: &EntitySync, unique_id: i64) -> Option<MinecraftEntityId> {
    let runtime_id = bot.state().entities.by_unique(unique_id)?.runtime_id;
    entities.java_id(runtime_id)
}

fn entity_packet(sound: SoundEvent, id: MinecraftEntityId, volume: f32, pitch: f32) -> ClientboundGamePacket {
    let source = SoundSource::Neutral;
    ClientboundGamePacket::SoundEntity(ClientboundSoundEntity { sound: Holder::Reference(sound), source, id, volume, pitch, seed: 0 })
}

/// A note block: the data is `instrument << 8 | note` and the note is 0 to 24 semitones.
fn note(data: i32, at: [i32; 3]) -> ClientboundGamePacket {
    let (instrument, note) = ((data >> 8) as usize, data & 0xFF);
    let name = NOTE_INSTRUMENTS.get(instrument).unwrap_or(&NOTE_INSTRUMENTS[0]);
    let sound = SoundEvent::from_str(&format!("block.note_block.{name}")).unwrap_or(SoundEvent::BlockNoteBlockHarp);
    packet(sound, SoundSource::Records, at, 3.0, 2f32.powf((note - 12) as f32 / 12.0))
}

/// A level event that is a sound by itself, at the event's position.
pub fn level_event(p: &LevelEvent) -> Option<Result<ClientboundGamePacket, Miss>> {
    let name = format!("{:?}", p.event);
    let sound = *TABLES.lsound.get(name.as_str())?;
    let at = [p.position.x, p.position.y, p.position.z].map(|v| (v * 8.0) as i32);
    Some(Ok(packet(sound, SoundSource::Blocks, at, 1.0, 1.0)))
}

fn alias(event: String) -> String {
    TABLES.alias.get(event.as_str()).map_or(event, |a| (*a).to_owned())
}

/// Geyser's per-block sounds first, else Java's own naming for the block's sound group.
fn block_sound(block: &str, event: &str, verb: &str) -> Option<SoundEvent> {
    TABLES
        .blockid
        .get(&(event, block))
        .copied()
        .or_else(|| SoundEvent::from_str(&format!("block.{}.{verb}", blocks::group(block))).ok())
}

fn packet(sound: SoundEvent, source: SoundSource, [x, y, z]: [i32; 3], volume: f32, pitch: f32) -> ClientboundGamePacket {
    ClientboundGamePacket::Sound(ClientboundSound { sound: Holder::Reference(sound), source, x, y, z, volume, pitch, seed: 0 })
}

/// The block a sound's data names: the server's id for it (a hash on BDS, so the i32 may be negative).
pub fn block_name(bot: &Bot, wire: i32) -> Option<String> {
    let world = bot.bedrock()?.world()?.view()?.world().clone();
    let id = world.runtime_id(wire as u32);
    Some(world.registry().get(id).filter(|s| !s.is_air())?.name.to_owned())
}
