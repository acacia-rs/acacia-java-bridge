//! Formatting helpers for what the probe prints.

use std::collections::BTreeMap;

/// An independent vanilla-layout read of a whole `level_chunk_with_light` frame (id included): palettes, bit widths,
/// counts, heightmaps and light masks (docs/PROTOCOL_AUDIT.md). azalea only sees the section bytes as a blob.
pub fn chunk_check(rules: &acacia_java_bridge::wirecheck::Rules, frame: &[u8]) -> Result<(), String> {
    let id_len = frame.iter().position(|b| b & 0x80 == 0).map_or(frame.len(), |i| i + 1);
    acacia_java_bridge::wirecheck::read_chunk(&frame[id_len..], rules).map(|_| ())
}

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
    if let Some(azalea_inventory::components::PotionContents { potion: Some(potion), .. }) = patch.get() {
        out += &format!(" potion={potion}");
    }
    if let Some(azalea_inventory::components::Trim { material, pattern }) = patch.get() {
        out += &format!(" trim=(material {}, pattern {})", azalea_registry::DataRegistry::protocol_id(material), azalea_registry::DataRegistry::protocol_id(pattern));
    }
    if let Some(book) = patch.get::<azalea_inventory::components::WritableBookContent>() {
        out += &format!(" book_pages={:?}", book.pages.iter().map(|p| &p.raw).collect::<Vec<_>>());
    }
    if let Some(book) = patch.get::<azalea_inventory::components::WrittenBookContent>() {
        out += &format!(" written title={:?} author={:?} pages={:?}", book.title.raw, book.author, book.pages.iter().map(|p| p.raw.to_string()).collect::<Vec<_>>());
    }
    out
}

/// One line per offer of a `MerchantOffers`: price, goods, stock.
pub fn offers(p: &azalea_protocol::packets::game::c_merchant_offers::ClientboundMerchantOffers) -> Vec<String> {
    let mut lines = vec![format!("merchant offers {}: level {} xp {} progress {}", p.container_id, p.villager_level, p.villager_xp, p.show_progress)];
    for o in &p.offers {
        let b = o.cost_b.as_ref().map(|b| format!(" + {:?} x{}", b.item, b.count)).unwrap_or_default();
        lines.push(format!(
            "  {:?} x{} ({} components){b} -> {} uses {}/{} xp {} out_of_stock {}",
            o.base_cost_a.item, o.base_cost_a.count, o.base_cost_a.components.expected.len(), show(&o.result), o.uses, o.max_uses, o.xp, o.out_of_stock
        ));
    }
    lines
}

/// `spawn <id> <type> data <n> at <pos>`; a falling block's data is also named as the block state it is.
pub fn added(p: &azalea_protocol::packets::game::c_add_entity::ClientboundAddEntity) -> String {
    let mut line = format!("spawn {} {:?} data {} at {:?}", p.id.0, p.entity_type, p.data, p.position);
    if matches!(p.entity_type, azalea_registry::builtin::EntityKind::FallingBlock) {
        line += &format!(" = {:?}", azalea_block::BlockState::try_from(p.data as u32));
    }
    line
}

/// One line for each sound, particle, level-event and entity-state packet; `None` for any other.
pub fn effect(packet: &azalea_protocol::packets::game::ClientboundGamePacket) -> Option<String> {
    use azalea_protocol::packets::game::ClientboundGamePacket as P;
    Some(match packet {
        P::HurtAnimation(p) => format!("hurt animation {} yaw {:.1}", p.id.0, p.yaw),
        P::EntityEvent(p) => format!("entity event {} on {}", p.event_id, p.entity_id.0),
        P::Animate(p) => format!("animate {:?} on {}", p.action, p.id.0),
        P::SetEntityData(p) => format!("entity data {} {:?}", p.id.0, p.packed_items.0),
        P::RemoveEntities(p) => format!("removed {:?}", p.entity_ids),
        P::BossEvent(p) => format!("boss {:x} {:?}", p.id.as_u64_pair().1, p.operation),
        P::SetObjective(p) => format!("objective {} {:?}", p.objective_name, p.method),
        P::SetScore(p) => format!("score {} {} = {} display {:?}", p.objective_name, p.owner, p.score, p.display),
        P::ResetScore(p) => format!("score reset {:?} {}", p.objective_name, p.owner),
        P::SetDisplayObjective(p) => format!("display slot {:?} = {:?}", p.slot, p.objective_name),
        P::SetTitleText(p) => format!("title {}", p.text),
        P::SetSubtitleText(p) => format!("subtitle {}", p.text),
        P::SetActionBarText(p) => format!("actionbar {}", p.text),
        P::SetTitlesAnimation(p) => format!("title times {} {} {}", p.fade_in, p.stay, p.fade_out),
        P::ClearTitles(p) => format!("title clear reset_times {}", p.reset_times),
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
        let particle = particle_options(&mut c)?;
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

/// `MapItemData` (52) read as vanilla 26.3 lays it out (javap), since azalea's decoration enum stops at `red_x`:
/// map id, scale, locked, decorations (type, x, y, rotation, optional name), patch (four bytes, colour array).
pub fn map_frame(id: u32, frame: &[u8]) -> Option<String> {
    use azalea_buf::{AzBuf, AzBufVar};
    if id != 52 {
        return None;
    }
    let mut c = std::io::Cursor::new(frame);
    let parsed = (|| -> Option<String> {
        let _: u32 = AzBufVar::azalea_read_var(&mut c).ok()?;
        let map: u32 = AzBufVar::azalea_read_var(&mut c).ok()?;
        let (scale, locked) = (u8::azalea_read(&mut c).ok()?, bool::azalea_read(&mut c).ok()?);
        let mut decorations = Vec::new();
        if bool::azalea_read(&mut c).ok()? {
            for _ in 0..u32::azalea_read_var(&mut c).ok()? {
                let kind: u32 = AzBufVar::azalea_read_var(&mut c).ok()?;
                let at = [i8::azalea_read(&mut c).ok()?, i8::azalea_read(&mut c).ok()?, i8::azalea_read(&mut c).ok()?];
                let name = if bool::azalea_read(&mut c).ok()? { Some(azalea_chat::FormattedText::azalea_read(&mut c).ok()?.to_string()) } else { None };
                decorations.push((kind, at, name));
            }
        }
        let patch = match u8::azalea_read(&mut c).ok()? {
            0 => "no patch".to_owned(),
            width => {
                let (height, x, y) = (u8::azalea_read(&mut c).ok()?, u8::azalea_read(&mut c).ok()?, u8::azalea_read(&mut c).ok()?);
                let colours = Vec::<u8>::azalea_read(&mut c).ok()?;
                let used = colours.iter().filter(|&&b| b != 0).count();
                format!("patch {width}x{height} at ({x}, {y}), {used} of {} pixels coloured", colours.len())
            }
        };
        Some(format!("map {map} scale {scale} locked {locked} decorations {decorations:?}, {patch}"))
    })();
    let left = frame.len() as u64 - c.position().min(frame.len() as u64);
    Some(match parsed {
        Some(line) if left == 0 => line,
        Some(line) => format!("BAD map_item_data frame, {left} bytes left: {line}"),
        None => "BAD map_item_data frame: does not parse".to_owned(),
    })
}

/// A particle id and its options as vanilla 26.3's `ParticleTypes` stream codecs lay them out (javap), independent
/// of azalea's `Particle` enum, whose options are missing or ordered differently for some kinds. Returns the kind
/// (and what the options held) or `None` when the bytes run out.
fn particle_options(c: &mut std::io::Cursor<&[u8]>) -> Option<String> {
    use azalea_buf::{AzBuf, AzBufVar};
    use azalea_registry::{Registry, builtin::ParticleKind as K};
    let int = |c: &mut std::io::Cursor<&[u8]>| i32::azalea_read(c).ok();
    let float = |c: &mut std::io::Cursor<&[u8]>| f32::azalea_read(c).ok();
    let var = |c: &mut std::io::Cursor<&[u8]>| u32::azalea_read_var(c).ok();
    let kind = K::from_u32(var(c)?)?;
    let detail = match kind {
        K::Block | K::BlockMarker | K::FallingDust | K::DustPillar | K::BlockCrumble => format!("state {}", var(c)?),
        K::Dust => format!("rgb {:06x} scale {}", int(c)? & 0xFFFFFF, float(c)?),
        K::DustColorTransition => format!("rgb {:06x} to {:06x} scale {}", int(c)? & 0xFFFFFF, int(c)? & 0xFFFFFF, float(c)?),
        K::EntityEffect | K::TintedLeaves | K::Flash => format!("argb {:08x}", int(c)?),
        K::Effect | K::InstantEffect => format!("argb {:08x} power {}", int(c)?, float(c)?),
        K::DragonBreath | K::SculkCharge => format!("float {}", float(c)?),
        K::Shriek => format!("delay {}", var(c)?),
        K::Geyser | K::GeyserPlume => format!("water {}", int(c)?),
        K::GeyserBase | K::GeyserPoof => format!("water {} impulse {}", int(c)?, float(c)?),
        K::Trail => format!("target {:?} argb {:08x} ticks {}", [f64::azalea_read(c).ok()?, f64::azalea_read(c).ok()?, f64::azalea_read(c).ok()?], int(c)?, var(c)?),
        // ItemStackTemplate: item, count, then the component patch (added, removed)
        K::Item => format!("item {} x{} patch +{} -{}", var(c)?, var(c)?, var(c)?, var(c)?),
        // PositionSource: type 0 block (a packed position), 1 entity (id, y offset); then the arrival ticks
        K::Vibration => match var(c)? {
            0 => format!("block {} in {}", i64::azalea_read(c).ok()?, var(c)?),
            _ => format!("entity {} +{} in {}", var(c)?, float(c)?, var(c)?),
        },
        _ => String::new(),
    };
    Some(format!("{kind:?} {detail}").trim_end().to_owned())
}

fn spawn_line(what: &str, c: &mut std::io::Cursor<&[u8]>) -> Option<String> {
    use azalea_buf::{AzBuf, AzBufVar};
    let kind: u32 = AzBufVar::azalea_read_var(c).ok()?;
    let name = azalea_registry::identifier::Identifier::azalea_read(c).ok()?;
    let mut line = format!("{what}: dimension type {kind}, level {name}");
    // seed, game type, previous game type, debug, flat, then the last death location
    let _ = (i64::azalea_read(c).ok()?, u32::azalea_read_var(c).ok()?, u32::azalea_read_var(c).ok()?, bool::azalea_read(c).ok()?, bool::azalea_read(c).ok()?);
    if bool::azalea_read(c).ok()? {
        let dimension = azalea_registry::identifier::Identifier::azalea_read(c).ok()?;
        line += &format!(", last death {dimension} {:?}", azalea_core::position::BlockPos::azalea_read(c).ok()?);
    }
    Some(line)
}

/// The clocks a SetTime updates, by registry id.
pub fn time_line(p: &azalea_protocol::packets::game::c_set_time::ClientboundSetTime) -> String {
    let clocks: Vec<_> =
        p.clock_updates.iter().map(|(k, s)| format!("clock {} ticks {} rate {}", azalea_registry::DataRegistry::protocol_id(k), s.total_ticks, s.rate)).collect();
    format!("time: game {} {clocks:?}", p.game_time)
}
