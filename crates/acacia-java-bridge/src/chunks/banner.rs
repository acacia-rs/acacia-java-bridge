//! Bedrock banner NBT → Java banner block entity data.

use acacia_nbt::Value;
use azalea_protocol::simdnbt::owned::{NbtCompound, NbtList};

use super::blockentity::DYES;

/// Bedrock pattern code → Java banner pattern id.
pub(crate) const PATTERNS: [(&str, &str); 38] = [
    ("b", "base"),
    ("bs", "stripe_bottom"),
    ("ts", "stripe_top"),
    ("ls", "stripe_left"),
    ("rs", "stripe_right"),
    ("cs", "stripe_center"),
    ("ms", "stripe_middle"),
    ("drs", "stripe_downright"),
    ("dls", "stripe_downleft"),
    ("ss", "small_stripes"),
    ("cr", "cross"),
    ("sc", "straight_cross"),
    ("bt", "triangle_bottom"),
    ("tt", "triangle_top"),
    ("bts", "triangles_bottom"),
    ("tts", "triangles_top"),
    ("ld", "diagonal_left"),
    ("rd", "diagonal_right"),
    ("lud", "diagonal_up_left"),
    ("rud", "diagonal_up_right"),
    ("mc", "circle"),
    ("mr", "rhombus"),
    ("vh", "half_vertical"),
    ("hh", "half_horizontal"),
    ("vhr", "half_vertical_right"),
    ("hhb", "half_horizontal_bottom"),
    ("bo", "border"),
    ("cbo", "curly_border"),
    ("bri", "bricks"),
    ("gra", "gradient"),
    ("gru", "gradient_up"),
    ("cre", "creeper"),
    ("sku", "skull"),
    ("flo", "flower"),
    ("moj", "mojang"),
    ("glb", "globe"),
    ("pig", "piglin"),
    ("flw", "flow"),
];

/// The `Patterns` list of a banner's NBT (block entity or item) as (Java pattern name, Java dye id) pairs; Bedrock's
/// dye numbering runs black to white, Java's white to black.
pub(crate) fn layers(nbt: &Value) -> Vec<(&'static str, usize)> {
    let Some(Value::List(list)) = nbt.get("Patterns") else { return Vec::new() };
    list.items
        .iter()
        .filter_map(|layer| {
            let (Some(Value::String(code)), Some(Value::Int(color))) = (layer.get("Pattern"), layer.get("Color")) else { return None };
            let (_, pattern) = PATTERNS.iter().find(|(c, _)| *c == &**code)?;
            let dye = 15usize.checked_sub(usize::try_from(*color).ok()?)?;
            Some((*pattern, dye))
        })
        .collect()
}

/// The base colour is in the block (see acacia-anvil's `blockentity`); only the layers are data.
pub fn tag(be: &Value) -> NbtCompound {
    let mut layers = Vec::new();
    for (pattern, dye) in self::layers(be) {
        let mut entry = NbtCompound::new();
        entry.insert("pattern", format!("minecraft:{pattern}").as_str());
        entry.insert("color", DYES[dye].0);
        layers.push(entry);
    }
    let mut tag = NbtCompound::new();
    if !layers.is_empty() {
        tag.insert("patterns", NbtList::from(layers));
    }
    tag
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_a_layer_with_reversed_colour() {
        let layer = Value::Compound(vec![
            ("Pattern".into(), Value::String("cr".into())),
            ("Color".into(), Value::Int(1)),
        ]);
        let be = Value::Compound(vec![(
            "Patterns".into(),
            Value::List(acacia_nbt::List { tag: 10, items: vec![layer] }),
        )]);
        let tag = tag(&be);
        let layers = tag.list("patterns").and_then(|l| l.compounds()).expect("patterns");
        assert_eq!(layers[0].string("pattern").unwrap().to_string(), "minecraft:cross");
        assert_eq!(layers[0].string("color").unwrap().to_string(), "red");
    }
}
