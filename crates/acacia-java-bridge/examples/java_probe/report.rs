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
