//! Armor trims: Bedrock's `Trim` NBT (`Material`, `Pattern` names) as Java's `trim` component, and the trim a
//! smithing table puts on its result (acacia predicts the base armor unchanged).

use std::{collections::HashMap, sync::LazyLock};

use acacia_bot::{
    proto::nbt::{Nbt, Value},
    state::ItemStack as BedrockStack,
};
use azalea_inventory::components::Trim;
use azalea_registry::{
    DataRegistry,
    data::{TrimMaterial, TrimPattern},
};

use crate::java::recorded::Registries;

const TEMPLATE_SUFFIX: &str = "_armor_trim_smithing_template";
const ARMOR: [&str; 4] = ["_helmet", "_chestplate", "_leggings", "_boots"];

/// The trim material an item stands for.
const MATERIALS: [(&str, &str); 11] = [
    ("quartz", "quartz"),
    ("iron_ingot", "iron"),
    ("netherite_ingot", "netherite"),
    ("redstone", "redstone"),
    ("copper_ingot", "copper"),
    ("gold_ingot", "gold"),
    ("emerald", "emerald"),
    ("diamond", "diamond"),
    ("lapis_lazuli", "lapis"),
    ("amethyst_shard", "amethyst"),
    ("resin_brick", "resin"),
];

fn ids(registry: &str) -> HashMap<String, u32> {
    let registries = Registries::load().expect("data/config.bin is embedded");
    registries.entries(registry).filter_map(|(name, id)| Some((name.strip_prefix("minecraft:")?.to_owned(), id))).collect()
}

static MATERIAL_IDS: LazyLock<HashMap<String, u32>> = LazyLock::new(|| ids("minecraft:trim_material"));
static PATTERN_IDS: LazyLock<HashMap<String, u32>> = LazyLock::new(|| ids("minecraft:trim_pattern"));

fn name(v: &Value, key: &str) -> Option<String> {
    match v.get(key)? {
        Value::String(s) => Some(s.trim_start_matches("minecraft:").to_owned()),
        _ => None,
    }
}

/// The Java `trim` component of a stack carrying Bedrock's `Trim`. Both are registry holders on the wire: the entry
/// id plus one (0 would be an inline value), written through azalea's plain ids.
pub fn component(bedrock: &BedrockStack) -> Option<Trim> {
    let trim = bedrock.nbt.as_ref()?.value.get("Trim")?;
    let material = *MATERIAL_IDS.get(&name(trim, "Material")?)?;
    let pattern = *PATTERN_IDS.get(&name(trim, "Pattern")?)?;
    Some(Trim { material: TrimMaterial::new_raw(material + 1), pattern: TrimPattern::new_raw(pattern + 1) })
}

/// `base` as the smithing table trims it with `template` and `material` (item names), if that is a trim.
pub fn trimmed(base: &BedrockStack, base_name: &str, template: &str, material: &str) -> Option<BedrockStack> {
    let pattern = template.strip_prefix("minecraft:")?.strip_suffix(TEMPLATE_SUFFIX)?;
    let material = MATERIALS.iter().find(|m| m.0 == material.trim_start_matches("minecraft:"))?.1;
    if !ARMOR.iter().any(|a| base_name.ends_with(a)) {
        return None;
    }
    let trim = Value::Compound(vec![("Material".into(), Value::String(material.into())), ("Pattern".into(), Value::String(pattern.into()))]);
    let mut entries = match base.nbt.as_ref().map(|n| &n.value) {
        Some(Value::Compound(entries)) => entries.clone(),
        _ => Vec::new(),
    };
    entries.retain(|(k, _)| k != "Trim");
    entries.push(("Trim".into(), trim));
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    Some(BedrockStack { nbt: Some(Nbt { name: String::new(), value: Value::Compound(entries) }), ..base.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_material_and_pattern_is_a_java_entry() {
        for (_, material) in MATERIALS {
            assert!(MATERIAL_IDS.contains_key(material), "{material}");
        }
        assert!(PATTERN_IDS.contains_key("sentry"));
    }

    #[test]
    fn a_smithing_trim_adds_the_trim_tag() {
        let base = BedrockStack { network_id: 5, count: 1, ..Default::default() };
        let out = trimmed(&base, "minecraft:iron_boots", "minecraft:sentry_armor_trim_smithing_template", "minecraft:copper_ingot").unwrap();
        assert_eq!(component(&out).map(|t| (t.material.protocol_id(), t.pattern.protocol_id())), Some((MATERIAL_IDS["copper"] + 1, PATTERN_IDS["sentry"] + 1)));
    }

    /// `ArmorTrim.STREAM_CODEC` (javap): two registry holders, each the entry id plus one as a VarInt.
    #[test]
    fn the_trim_goes_out_as_two_holders() {
        use azalea_buf::AzBuf;
        let base = BedrockStack { network_id: 5, count: 1, ..Default::default() };
        let out = trimmed(&base, "minecraft:iron_boots", "minecraft:sentry_armor_trim_smithing_template", "minecraft:copper_ingot").unwrap();
        let mut wire = Vec::new();
        component(&out).unwrap().azalea_write(&mut wire).unwrap();
        assert_eq!(wire, [(MATERIAL_IDS["copper"] + 1) as u8, (PATTERN_IDS["sentry"] + 1) as u8]);
    }

    #[test]
    fn only_armor_takes_a_trim() {
        let base = BedrockStack { network_id: 5, count: 1, ..Default::default() };
        assert!(trimmed(&base, "minecraft:iron_sword", "minecraft:sentry_armor_trim_smithing_template", "minecraft:copper_ingot").is_none());
        assert!(trimmed(&base, "minecraft:iron_boots", "minecraft:netherite_upgrade_smithing_template", "minecraft:copper_ingot").is_none());
    }
}
