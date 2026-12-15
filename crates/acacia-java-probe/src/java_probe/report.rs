//! Formatting helpers for what the probe prints.

use std::collections::BTreeMap;

use acacia_java_proto::actions::BlockPos;
use acacia_java_proto::item::{Components, ItemStack, typed};
use acacia_java_proto::registry;
use acacia_java_proto::server::play::chunks::effects::{SoundRef, SoundSource};
use acacia_java_proto::server::play::chunks::world::{ClockUpdate, SetTime};
use acacia_java_proto::server::play::containers::MerchantOffers;
use acacia_java_proto::text::{Component, Content};
use acacia_java_proto::types::Filterable;

/// An independent vanilla-layout read of a whole `level_chunk_with_light` body: palettes, bit widths, counts,
/// heightmaps and light masks (docs/PROTOCOL_AUDIT.md). The proto codec only sees the section bytes as a blob.
pub fn chunk_check(rules: &acacia_java_bridge::wirecheck::Rules, body: &[u8]) -> Result<(), String> {
    acacia_java_bridge::wirecheck::read_chunk(body, rules).map(|_| ())
}

/// A text component as plain text; a translation shows its fallback, or its key with the arguments.
pub fn plain(text: &Component) -> String {
    let own = match &text.content {
        Content::Text(t) => t.clone(),
        Content::Translatable { fallback: Some(f), .. } => f.clone(),
        Content::Translatable { key, args, .. } if args.is_empty() => key.clone(),
        Content::Translatable { key, args, .. } => format!("{key}[{}]", args.iter().map(plain).collect::<Vec<_>>().join(", ")),
    };
    own + &text.extra.iter().map(plain).collect::<String>()
}

/// `dust_color_transition` as `DustColorTransition`, the spelling the logs always had.
pub fn camel(name: &str) -> String {
    name.split('_').filter(|w| !w.is_empty()).map(|w| w[..1].to_uppercase() + &w[1..]).collect()
}

/// Positions as the logs always spelled them.
pub fn block_pos(pos: BlockPos) -> String {
    let [x, y, z] = pos.0;
    format!("BlockPos {{ x: {x}, y: {y}, z: {z} }}")
}

pub fn vec3([x, y, z]: [f64; 3]) -> String {
    format!("Vec3 {{ x: {x:?}, y: {y:?}, z: {z:?} }}")
}

pub fn item_name(item: i32) -> String {
    registry::ITEM.name(item).map_or_else(|| format!("item#{item}"), |n| n.trim_start_matches("minecraft:").to_owned())
}

/// The registry entry named by `id`, without its namespace.
pub fn entry(registry: &registry::Registry, id: i32) -> String {
    registry.name(id).map_or_else(|| format!("#{id}"), |n| n.trim_start_matches("minecraft:").to_owned())
}

/// The components a patch sets, by count.
fn patch_len(c: &Components) -> usize {
    let ints = [c.max_stack_size, c.max_damage, c.damage, c.map_id].iter().flatten().count();
    ints + c.extra.len() + usize::from(c.unbreakable) + usize::from(c.custom_name.is_some()) + usize::from(!c.enchantments.is_empty())
}

/// A stack with the values of the components the bridge fills in.
pub fn show(stack: &Option<ItemStack>) -> String {
    let Some(stack) = stack else { return "Empty".to_owned() };
    let c = &stack.components;
    let mut out = format!("{} x{}", item_name(stack.item), stack.count);
    if let Some(amount) = c.damage {
        out += &format!(" damage={amount}");
    }
    if let Some(name) = c.custom_name_text() {
        out += &format!(" name={name}");
    }
    if !c.enchantments.is_empty() {
        out += &format!(" enchantments={:?}", c.enchantments);
    }
    if let Ok(Some(typed::StoredEnchantments(stored))) = c.get() {
        out += &format!(" stored={}", stored.len());
    }
    if let Ok(Some(typed::PotionContents { potion: Some(potion), .. })) = c.get() {
        out += &format!(" potion={}", entry(&registry::POTION, potion));
    }
    if let Ok(Some(typed::Trim { material, pattern })) = c.get() {
        out += &format!(" trim=(material {material}, pattern {pattern})");
    }
    if let Ok(Some(typed::WritableBook(pages))) = c.get() {
        out += &format!(" book_pages={:?}", pages.iter().map(|p| &p.raw).collect::<Vec<_>>());
    }
    if let Ok(Some(book)) = c.get::<typed::WrittenBook>() {
        let pages: Vec<_> = book.pages.iter().map(|Filterable { raw, .. }| plain(raw)).collect();
        out += &format!(" written title={:?} author={:?} pages={pages:?}", book.title.raw, book.author);
    }
    out
}

/// One line per offer of a `MerchantOffers`: price, goods, stock.
pub fn offers(p: &MerchantOffers) -> Vec<String> {
    let mut lines = vec![format!("merchant offers {}: level {} xp {} progress {}", p.container, p.level, p.xp, p.show_progress)];
    for o in &p.offers {
        let b = o.cost_b.as_ref().map(|b| format!(" + {} x{}", item_name(b.item), b.count)).unwrap_or_default();
        lines.push(format!(
            "  {} x{} ({} components){b} -> {} uses {}/{} xp {} out_of_stock {}",
            item_name(o.cost_a.item), o.cost_a.count, patch_len(&o.cost_a.components), show(&o.result), o.uses, o.max_uses, o.xp, o.out_of_stock
        ));
    }
    lines
}

fn sound_name(sound: &SoundRef) -> String {
    match sound {
        SoundRef::Id(id) => entry(&registry::SOUND_EVENT, *id),
        SoundRef::Inline { name, .. } => name.clone(),
    }
}

/// `sound <name> <source> at (x, y, z) vol v pitch p`; positions are the packet's eighth-block fixed point.
pub fn sound(sound: &SoundRef, source: SoundSource, at: [i32; 3], volume: f32, pitch: f32) -> String {
    let [x, y, z] = at.map(|v| v as f32 / 8.0);
    format!("sound {} {source:?} at ({x:.1}, {y:.1}, {z:.1}) vol {volume} pitch {pitch}", sound_name(sound))
}

pub fn sound_on_entity(sound: &SoundRef, source: SoundSource, entity: i32, volume: f32, pitch: f32) -> String {
    format!("sound {} {source:?} on entity {entity} vol {volume} pitch {pitch}", sound_name(sound))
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

pub type Counts = (BTreeMap<String, u32>, BTreeMap<String, usize>);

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

/// The clocks a SetTime updates, by registry id.
pub fn time_line(p: &SetTime) -> String {
    let clocks: Vec<_> = p.clocks.iter().map(|ClockUpdate { clock, state }| format!("clock {} ticks {} rate {}", clock.0, state.total_ticks.0, state.rate)).collect();
    format!("time: game {} {clocks:?}", p.game_time)
}
