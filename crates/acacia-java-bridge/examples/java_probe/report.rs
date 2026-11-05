//! Formatting helpers for what the probe prints.

use std::collections::BTreeMap;

/// A stack with the values of the components the bridge fills in.
pub fn show(stack: &azalea_inventory::ItemStack) -> String {
    use azalea_inventory::components::{CustomName, Damage, Enchantments, StoredEnchantments};
    let patch = stack.component_patch();
    let mut out = format!("{:?}", stack);
    if let Some(Damage { amount }) = patch.get() {
        out += &format!(" damage={amount}");
    }
    if let Some(CustomName { name }) = patch.get() {
        out += &format!(" name={name}");
    }
    if let Some(Enchantments { levels }) = patch.get() {
        out += &format!(" enchantments={:?}", levels.iter().map(|(e, l)| (azalea_registry::DataRegistry::protocol_id(e), *l)).collect::<Vec<_>>());
    }
    if let Some(StoredEnchantments { enchantments }) = patch.get() {
        out += &format!(" stored={}", enchantments.len());
    }
    out
}

/// One line for each sound, particle and level-event packet; `None` for any other.
pub fn effect(packet: &azalea_protocol::packets::game::ClientboundGamePacket) -> Option<String> {
    use azalea_protocol::packets::game::ClientboundGamePacket as P;
    Some(match packet {
        P::Sound(p) => {
            let (x, y, z) = (p.x as f32 / 8.0, p.y as f32 / 8.0, p.z as f32 / 8.0);
            format!("sound {:?} {:?} at ({x:.1}, {y:.1}, {z:.1}) vol {} pitch {}", p.sound, p.source, p.volume, p.pitch)
        }
        P::SoundEntity(p) => format!("sound {:?} {:?} on entity {} vol {} pitch {}", p.sound, p.source, p.id.0, p.volume, p.pitch),
        P::LevelParticles(p) => format!("particle {:?} at {:?} x{}", p.particle, p.pos, p.count),
        P::LevelEvent(p) => format!("level event {} at {:?} data {}", p.event_type, p.pos, p.data),
        _ => return None,
    })
}

/// Every chunk packet received, and the columns the client holds at the end.
pub fn chunk_summary(chunks: &mut [(i32, i32)], loaded: &std::collections::HashSet<(i32, i32)>) {
    if chunks.is_empty() {
        return;
    }
    chunks.sort();
    let (xs, zs): (Vec<i32>, Vec<i32>) = chunks.iter().copied().unzip();
    let range = |v: &[i32]| (*v.iter().min().unwrap(), *v.iter().max().unwrap());
    println!("chunks: {} in x {:?} z {:?}, has (0,0): {}", chunks.len(), range(&xs), range(&zs), chunks.contains(&(0, 0)));
    println!("loaded at the end: {}, has (0,0): {}", loaded.len(), loaded.contains(&(0, 0)));
}

pub type Counts =(BTreeMap<String, u32>, BTreeMap<String, usize>);

/// Packets and bytes of the chunk-related kinds since the last report.
pub fn report_traffic(play: &BTreeMap<String, u32>, sizes: &BTreeMap<String, usize>, last: &Counts) {
    const KINDS: [&str; 7] =
        ["level_chunk_with_light", "light_update", "block_update", "section_blocks_update", "block_entity_data", "forget_level_chunk", "chunk_batch_start"];
    let (mut packets, mut bytes) = (0, 0);
    let mut parts = Vec::new();
    for kind in KINDS {
        let n = play.get(kind).unwrap_or(&0) - last.0.get(kind).unwrap_or(&0);
        let b = sizes.get(kind).unwrap_or(&0) - last.1.get(kind).unwrap_or(&0);
        if n > 0 {
            parts.push(format!("{kind} {n} ({b} B)"));
            packets += n;
            bytes += b;
        }
    }
    println!("TRAFFIC {packets} packets {bytes} B: {}", parts.join(", "));
}

/// Login (50) and Respawn (84) are hand-written frames azalea reads wrongly: print the level they name.
pub fn spawn_frame(id: u32, frame: &[u8]) -> Option<String> {
    use azalea_buf::{AzBuf, AzBufVar};
    use azalea_registry::identifier::Identifier;
    if id != 50 && id != 84 {
        return None;
    }
    let mut c = std::io::Cursor::new(frame);
    let _: u32 = AzBufVar::azalea_read_var(&mut c).ok()?;
    if id == 84 {
        return Some(spawn_line("respawn", &mut c)?);
    }
    let _ = (i32::azalea_read(&mut c).ok()?, bool::azalea_read(&mut c).ok()?);
    let levels = Vec::<Identifier>::azalea_read(&mut c).ok()?;
    for _ in 0..3 {
        let _: u32 = AzBufVar::azalea_read_var(&mut c).ok()?;
    }
    let _ = [bool::azalea_read(&mut c).ok()?, bool::azalea_read(&mut c).ok()?, bool::azalea_read(&mut c).ok()?];
    Some(format!("{} (levels {})", spawn_line("login", &mut c)?, levels.len()))
}

/// LevelParticles as vanilla 26.3 writes it (javap on `ClientboundLevelParticlesPacket.STREAM_CODEC`: the particle
/// first, three max speeds, a VarInt count and a randomization type); azalea's layout is older, so read it by hand.
/// A frame with bytes left over, or one that doesn't parse, is reported as BAD.
pub fn particle_frame(id: u32, frame: &[u8]) -> Option<String> {
    use azalea_buf::{AzBuf, AzBufVar};
    use azalea_protocol::packets::{ProtocolPacket, game::{ClientboundGamePacket, c_level_particles::ClientboundLevelParticles}};
    let sample = ClientboundLevelParticles {
        override_limiter: false,
        always_show: false,
        pos: Default::default(),
        x_dist: 0.0,
        y_dist: 0.0,
        z_dist: 0.0,
        max_speed: 0.0,
        count: 0,
        particle: azalea_entity::particle::Particle::Heart,
    };
    if id != ClientboundGamePacket::LevelParticles(sample).id() {
        return None;
    }
    let mut c = std::io::Cursor::new(frame);
    let parsed = (|| -> Option<String> {
        let _: u32 = AzBufVar::azalea_read_var(&mut c).ok()?;
        let particle = azalea_entity::particle::Particle::azalea_read(&mut c).ok()?;
        let _ = (bool::azalea_read(&mut c).ok()?, bool::azalea_read(&mut c).ok()?);
        let pos = [f64::azalea_read(&mut c).ok()?, f64::azalea_read(&mut c).ok()?, f64::azalea_read(&mut c).ok()?];
        for _ in 0..6 {
            f32::azalea_read(&mut c).ok()?;
        }
        let count: u32 = AzBufVar::azalea_read_var(&mut c).ok()?;
        let randomization: u32 = AzBufVar::azalea_read_var(&mut c).ok()?;
        Some(format!("particle {particle:?} at {pos:?} x{count} randomization {randomization}"))
    })();
    let left = frame.len() as u64 - c.position().min(frame.len() as u64);
    Some(match parsed {
        Some(line) if left == 0 => line,
        Some(line) => format!("BAD level_particles frame, {left} bytes left: {line}"),
        None => "BAD level_particles frame: does not parse".to_owned(),
    })
}

fn spawn_line(what: &str, c: &mut std::io::Cursor<&[u8]>) -> Option<String> {
    use azalea_buf::{AzBuf, AzBufVar};
    let kind: u32 = AzBufVar::azalea_read_var(c).ok()?;
    let name = azalea_registry::identifier::Identifier::azalea_read(c).ok()?;
    Some(format!("{what}: dimension type {kind}, level {name}"))
}

/// The clocks a SetTime updates, by registry id.
pub fn time_line(p: &azalea_protocol::packets::game::c_set_time::ClientboundSetTime) -> String {
    let clocks: Vec<_> =
        p.clock_updates.iter().map(|(k, s)| format!("clock {} ticks {} rate {}", azalea_registry::DataRegistry::protocol_id(k), s.total_ticks, s.rate)).collect();
    format!("time: game {} {clocks:?}", p.game_time)
}
