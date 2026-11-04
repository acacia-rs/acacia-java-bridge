//! Bedrock sounds → Java `Sound` packets: `PlaySound` by name, `LevelSoundEvent` by (event, entity or block) and the
//! sound-only `LevelEvent`s.

use std::str::FromStr;

use acacia_bot::{
    Bot,
    proto::packets::{LevelEvent, LevelSoundEvent, PlaySound},
};
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_sound::{ClientboundSound, SoundSource},
};
use azalea_registry::{Holder, builtin::SoundEvent};

use super::{
    blocks,
    table::{TABLES, norm},
};

/// Why a sound was not translated; the key the drop count is kept under.
pub type Miss = String;

const STEP_VOLUME: f32 = 0.15;
/// Block events, normalised → the verb in Java's `block.<group>.<verb>`.
const BLOCK_EVENTS: [(&str, &str); 6] =
    [("breakblock", "break"), ("break", "break"), ("place", "place"), ("hit", "hit"), ("step", "step"), ("fall", "fall")];

pub fn named(p: &PlaySound) -> Result<ClientboundGamePacket, Miss> {
    let sound = *TABLES.named.get(p.name.as_str()).ok_or_else(|| format!("playsound {}", p.name))?;
    // coordinates come in eighths of a block, the unit Java's packet uses too
    let c = &p.coordinates;
    Ok(packet(sound, SoundSource::Master, [c.x, c.y, c.z], p.volume, p.pitch))
}

pub fn level_sound(bot: &Bot, p: &LevelSoundEvent) -> Result<ClientboundGamePacket, Miss> {
    let event = alias(norm(&p.sound_id));
    let kind = p.entity_type.trim_start_matches(':');
    let at = [p.position.x, p.position.y, p.position.z].map(|v| (v * 8.0) as i32);
    let block = block_name(bot, p.extra_data).filter(|_| kind.is_empty() || kind == "minecraft:player");
    let volume = if event == "step" { STEP_VOLUME } else { 1.0 };
    if let (Some(block), Some((_, verb))) = (block, BLOCK_EVENTS.iter().find(|(e, _)| *e == event)) {
        let sound = block_sound(&block, &event, verb).ok_or_else(|| format!("block sound {event} {block}"))?;
        return Ok(packet(sound, SoundSource::Blocks, at, volume, 1.0));
    }
    let sound = TABLES.entity.get(&(event.as_str(), kind)).ok_or_else(|| format!("sound {event} [{kind}]"))?;
    Ok(packet(*sound, SoundSource::Neutral, at, volume, if p.is_baby_mob { 1.5 } else { 1.0 }))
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
    let world = bot.world()?.view()?.world().clone();
    let id = world.runtime_id(wire as u32);
    Some(world.registry().get(id).filter(|s| !s.is_air())?.name.to_owned())
}
