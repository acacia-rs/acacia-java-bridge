//! Packets the probe reads by hand from vanilla 26.3's layouts (javap), from the wire primitives only: independent of
//! the packet structs the bridge writes with. A body with bytes left over, or one that doesn't parse, is reported as BAD.

use acacia_java_proto::actions::BlockPos;
use acacia_java_proto::text::Component;
use acacia_java_proto::{Wire, ids, read_varint, registry};

use crate::report::{block_pos, camel, plain};

type Input<'a> = &'a [u8];

fn var(c: &mut Input) -> Option<i32> {
    read_varint(c).ok()
}

fn get<T: Wire>(c: &mut Input) -> Option<T> {
    T::read(c).ok()
}

/// Login and Respawn: print the level they name.
pub fn spawn_frame(id: i32, body: &[u8]) -> Option<String> {
    use ids::play::clientbound::{LOGIN, RESPAWN};
    if id != LOGIN && id != RESPAWN {
        return None;
    }
    let c = &mut &body[..];
    if id == RESPAWN {
        return spawn_line("respawn", c);
    }
    let _ = (get::<i32>(c)?, get::<bool>(c)?);
    let levels = get::<Vec<String>>(c)?;
    for _ in 0..3 {
        var(c)?;
    }
    let _ = [get::<bool>(c)?, get::<bool>(c)?, get::<bool>(c)?];
    Some(format!("{} (levels {})", spawn_line("login", c)?, levels.len()))
}

fn spawn_line(what: &str, c: &mut Input) -> Option<String> {
    let kind = var(c)?;
    let name = get::<String>(c)?;
    let mut line = format!("{what}: dimension type {kind}, level {name}");
    // seed, game type, previous game type, debug, flat, then the last death location
    let _ = (get::<i64>(c)?, var(c)?, var(c)?, get::<bool>(c)?, get::<bool>(c)?);
    if get::<bool>(c)? {
        let dimension = get::<String>(c)?;
        line += &format!(", last death {dimension} {}", block_pos(get::<BlockPos>(c)?));
    }
    Some(line)
}

fn checked(what: &str, c: Input, parsed: Option<String>) -> String {
    match parsed {
        Some(line) if c.is_empty() => line,
        Some(line) => format!("BAD {what} frame, {} bytes left: {line}", c.len()),
        None => format!("BAD {what} frame: does not parse"),
    }
}

/// LevelParticles as vanilla 26.3 writes it (the particle first, three max speeds, a VarInt count and a
/// randomization type).
pub fn particle_frame(id: i32, body: &[u8]) -> Option<String> {
    if id != ids::play::clientbound::LEVEL_PARTICLES {
        return None;
    }
    let c = &mut &body[..];
    let parsed = (|| {
        let particle = particle_options(c)?;
        let _ = (get::<bool>(c)?, get::<bool>(c)?);
        let pos = [get::<f64>(c)?, get::<f64>(c)?, get::<f64>(c)?];
        for _ in 0..6 {
            get::<f32>(c)?;
        }
        let (count, randomization) = (var(c)?, var(c)?);
        Some(format!("particle {particle} at {pos:?} x{count} randomization {randomization}"))
    })();
    Some(checked("level_particles", *c, parsed))
}

/// `MapItemData` read as vanilla 26.3 lays it out: map id, scale, locked, decorations (type, x, y, rotation, optional
/// name), patch (four bytes, colour array).
pub fn map_frame(id: i32, body: &[u8]) -> Option<String> {
    if id != ids::play::clientbound::MAP_ITEM_DATA {
        return None;
    }
    let c = &mut &body[..];
    let parsed = (|| {
        let map = var(c)?;
        let (scale, locked) = (get::<u8>(c)?, get::<bool>(c)?);
        let mut decorations = Vec::new();
        if get::<bool>(c)? {
            for _ in 0..var(c)? {
                let kind = var(c)?;
                let at = [get::<i8>(c)?, get::<i8>(c)?, get::<i8>(c)?];
                let name = if get::<bool>(c)? { Some(plain(&get::<Component>(c)?)) } else { None };
                decorations.push((kind, at, name));
            }
        }
        let patch = match get::<u8>(c)? {
            0 => "no patch".to_owned(),
            width => {
                let (height, x, y) = (get::<u8>(c)?, get::<u8>(c)?, get::<u8>(c)?);
                let colours = get::<Vec<u8>>(c)?;
                let used = colours.iter().filter(|&&b| b != 0).count();
                format!("patch {width}x{height} at ({x}, {y}), {used} of {} pixels coloured", colours.len())
            }
        };
        Some(format!("map {map} scale {scale} locked {locked} decorations {decorations:?}, {patch}"))
    })();
    Some(checked("map_item_data", *c, parsed))
}

/// A particle id and its options as vanilla 26.3's `ParticleTypes` stream codecs lay them out, independent of the
/// proto's `Particle`. Returns the kind (and what the options held) or `None` when the bytes run out.
fn particle_options(c: &mut Input) -> Option<String> {
    let kind = registry::PARTICLE_TYPE.name(var(c)?)?.trim_start_matches("minecraft:");
    let rgb = |c: &mut Input| Some(get::<i32>(c)? & 0xFFFFFF);
    let detail = match kind {
        "block" | "block_marker" | "falling_dust" | "dust_pillar" | "block_crumble" => format!("state {}", var(c)?),
        "dust" => format!("rgb {:06x} scale {}", rgb(c)?, get::<f32>(c)?),
        "dust_color_transition" => format!("rgb {:06x} to {:06x} scale {}", rgb(c)?, rgb(c)?, get::<f32>(c)?),
        "entity_effect" | "tinted_leaves" | "flash" => format!("argb {:08x}", get::<i32>(c)?),
        "effect" | "instant_effect" => format!("argb {:08x} power {}", get::<i32>(c)?, get::<f32>(c)?),
        "dragon_breath" | "sculk_charge" => format!("float {}", get::<f32>(c)?),
        "shriek" => format!("delay {}", var(c)?),
        "geyser" | "geyser_plume" => format!("water {}", get::<i32>(c)?),
        "geyser_base" | "geyser_poof" => format!("water {} impulse {}", get::<i32>(c)?, get::<f32>(c)?),
        "trail" => format!("target {:?} argb {:08x} ticks {}", [get::<f64>(c)?, get::<f64>(c)?, get::<f64>(c)?], get::<i32>(c)?, var(c)?),
        // ItemStackTemplate: item, count, then the component patch (added, removed)
        "item" => format!("item {} x{} patch +{} -{}", var(c)?, var(c)?, var(c)?, var(c)?),
        // PositionSource: type 0 block (a packed position), 1 entity (id, y offset); then the arrival ticks
        "vibration" => match var(c)? {
            0 => format!("block {} in {}", get::<i64>(c)?, var(c)?),
            _ => format!("entity {} +{} in {}", var(c)?, get::<f32>(c)?, var(c)?),
        },
        _ => String::new(),
    };
    Some(format!("{} {detail}", camel(kind)).trim_end().to_owned())
}
