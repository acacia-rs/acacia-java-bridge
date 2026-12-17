//! Bedrock item data with a Java component of its own: firework stars and rockets, goat horns (aux = call), ominous
//! bottles (aux = amplifier), shield bases and `Unbreakable`.

use std::{collections::HashMap, sync::LazyLock};

use acacia_bot::{proto::nbt::Value, state::ItemStack as BedrockStack};
use acacia_java_proto::item::{
    Components,
    typed::{BaseColor, FireworkExplosion, Fireworks, InstrumentHolder, MAX_EXPLOSIONS, OminousBottleAmplifier},
};

use crate::java::recorded::Registries;

/// `DyeColor.getFireworkColor` by Bedrock dye id (black to white).
const FIREWORK_COLORS: [i32; 16] = [
    0x1E1B1B, 0xB3312C, 0x3B511A, 0x51301A, 0x253192, 0x7B2FBE, 0x287697, 0xABABAB, 0x434343, 0xD88198, 0x41CD34, 0xDECF2A, 0x6689D3,
    0xC354CD, 0xEB8844, 0xF0F0F0,
];

/// Bedrock goat horn aux values 0-7.
const HORNS: [&str; 8] = ["ponder", "sing", "seek", "feel", "admire", "call", "yearn", "dream"];

static INSTRUMENTS: LazyLock<HashMap<&'static str, i32>> = LazyLock::new(|| {
    let registries = Registries::load().expect("data/config.bin is embedded");
    let ids: HashMap<&str, u32> = registries.entries("minecraft:instrument").collect();
    HORNS.iter().filter_map(|&horn| Some((horn, *ids.get(format!("minecraft:{horn}_goat_horn").as_str())? as i32))).collect()
});

pub fn apply(item: &str, bedrock: &BedrockStack, c: &mut Components) {
    let Some(nbt) = bedrock.nbt.as_ref().map(|n| &n.value) else { return apply_aux(item, bedrock, c) };
    c.unbreakable = matches!(nbt.get("Unbreakable"), Some(Value::Byte(b)) if *b != 0);
    match item {
        "minecraft:firework_star" => {
            if let Some(explosion) = nbt.get("FireworksItem").map(explosion) {
                c.set(&explosion);
            }
        }
        "minecraft:firework_rocket" => {
            if let Some(fireworks) = nbt.get("Fireworks") {
                c.set(&rocket(fireworks));
            }
        }
        "minecraft:shield" => {
            if let Some(Value::Int(base)) = nbt.get("Base") {
                c.set(&BaseColor(15 - base.clamp(&0, &15)));
            }
        }
        _ => {}
    }
    apply_aux(item, bedrock, c);
}

fn apply_aux(item: &str, bedrock: &BedrockStack, c: &mut Components) {
    match item {
        "minecraft:goat_horn" => {
            let instrument = HORNS.get(bedrock.metadata as usize).and_then(|horn| INSTRUMENTS.get(horn));
            if let Some(&id) = instrument {
                c.set(&InstrumentHolder(id));
            }
        }
        "minecraft:ominous_bottle" if bedrock.metadata <= 4 => c.set(&OminousBottleAmplifier(bedrock.metadata as i32)),
        _ => {}
    }
}

/// Top-level item NBT keys some conversion reads (or that carry nothing Java shows).
const READ_KEYS: [&str; 24] = [
    "ench", "Damage", "display", "customColor", "Trim", "Patterns", "map_uuid", "Unbreakable", "FireworksItem", "Fireworks", "Base",
    "pages", "title", "author", "generation", "RepairCost", "map_name_index", "Type", "chargedItem", "Items", "bundle_id",
    "trackingHandle", "storage_item_component_content", "bundle_weight",
];

/// The item NBT keys no conversion reads: data the Java client never sees.
pub fn unread_keys(bedrock: &BedrockStack) -> Vec<String> {
    let Some(Value::Compound(entries)) = bedrock.nbt.as_ref().map(|n| &n.value) else { return Vec::new() };
    // a mob bucket holds the mob's whole save data; `variants` takes what Java shows
    if entries.iter().any(|(k, _)| &**k == "identifier") {
        return Vec::new();
    }
    entries.iter().filter(|(k, _)| !READ_KEYS.contains(&&**k)).map(|(k, _)| k.to_string()).collect()
}

fn dyes(explosion: &Value, key: &str) -> Vec<i32> {
    match explosion.get(key) {
        Some(Value::ByteArray(ids)) => ids.iter().filter_map(|&id| FIREWORK_COLORS.get(usize::from(id)).copied()).collect(),
        _ => Vec::new(),
    }
}

fn flag(explosion: &Value, key: &str) -> bool {
    matches!(explosion.get(key), Some(Value::Byte(b)) if *b != 0)
}

fn explosion(nbt: &Value) -> FireworkExplosion {
    let shape = match nbt.get("FireworkType") {
        Some(Value::Byte(shape)) if (0..=4).contains(shape) => i32::from(*shape),
        _ => 0,
    };
    FireworkExplosion { shape, colors: dyes(nbt, "FireworkColor"), fade_colors: dyes(nbt, "FireworkFade"), trail: flag(nbt, "FireworkTrail"), twinkle: flag(nbt, "FireworkFlicker") }
}

fn rocket(nbt: &Value) -> Fireworks {
    let flight_duration = match nbt.get("Flight") {
        Some(Value::Byte(flight)) => i32::from(*flight).clamp(1, 255),
        _ => 1,
    };
    let explosions = match nbt.get("Explosions") {
        Some(Value::List(list)) => list.items.iter().take(MAX_EXPLOSIONS).map(explosion).collect(),
        _ => Vec::new(),
    };
    Fireworks { flight_duration, explosions }
}

#[cfg(test)]
mod tests;
