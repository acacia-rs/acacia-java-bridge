//! Which Java player model a Bedrock skin fits. Java only has the two stock bodies, so a skin whose geometry is
//! neither is flattened when its bones still use the stock UV layout (many persona skins do), else it is `Custom`.

use acacia_bot::state::PlayerSkin;
use serde_json::Value;

const CLASSIC: &str = "geometry.humanoid.custom";
const SLIM: &str = "geometry.humanoid.customSlim";
/// A malicious server could send megabytes of geometry; real files are a few KB.
const MAX_GEOMETRY_JSON: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Classic,
    Slim,
    /// Its texture would map wrongly onto the Java body: leave the player on the default skin.
    Custom,
}

/// Stock layout of the 64x64 skin: bone, box UV origin, box width (arms: 4 classic, 3 slim).
const LAYOUT: [(&str, [f64; 2], f64); 6] = [
    ("head", [0.0, 0.0], 8.0),
    ("body", [16.0, 16.0], 8.0),
    ("rightarm", [40.0, 16.0], 0.0),
    ("leftarm", [32.0, 48.0], 0.0),
    ("rightleg", [0.0, 16.0], 4.0),
    ("leftleg", [16.0, 48.0], 4.0),
];

pub fn model(skin: &PlayerSkin) -> Model {
    let flagged = |slim: bool| if slim || skin.slim { Model::Slim } else { Model::Classic };
    let Some(id) = default_geometry(&skin.resource_patch) else { return flagged(false) };
    match id.as_str() {
        CLASSIC | "geometry.humanoid" => flagged(false),
        SLIM => Model::Slim,
        _ => stock_layout(&skin.geometry_data, &id).map_or(Model::Custom, flagged),
    }
}

fn default_geometry(resource_patch: &str) -> Option<String> {
    let patch: Value = serde_json::from_str(resource_patch).ok()?;
    Some(patch["geometry"]["default"].as_str()?.to_owned())
}

/// `Some(slim)` when geometry `id` has the stock bones at the stock UVs.
fn stock_layout(geometry_data: &str, id: &str) -> Option<bool> {
    if geometry_data.len() > MAX_GEOMETRY_JSON {
        return None;
    }
    let data: Value = serde_json::from_str(geometry_data).ok()?;
    let (bones, texture_width) = find_geometry(&data, id)?;
    let scale = 64.0 / texture_width;
    let mut slim = None;
    for (name, uv, width) in LAYOUT {
        let bone = bones.iter().find(|b| b["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))?;
        let found = bone["cubes"].as_array()?.iter().find_map(|cube| {
            let origin = number_pair(&cube["uv"])?;
            let size = cube["size"].get(0)?.as_f64()?;
            let same_uv = origin.iter().zip(uv).all(|(a, b)| (a * scale - b).abs() < 0.01);
            (same_uv && (width == 0.0 || size == width)).then_some(size)
        })?;
        if width == 0.0 {
            match (found, slim) {
                (3.0, None | Some(true)) => slim = Some(true),
                (4.0, None | Some(false)) => slim = Some(false),
                _ => return None,
            }
        }
    }
    slim
}

/// The bones and texture width of geometry `id`, in the 1.12+ (`minecraft:geometry`) or the 1.8 layout.
fn find_geometry<'a>(data: &'a Value, id: &str) -> Option<(&'a Vec<Value>, f64)> {
    let (entry, width) = if let Some(list) = data["minecraft:geometry"].as_array() {
        let entry = list.iter().find(|g| g["description"]["identifier"].as_str() == Some(id))?;
        (entry, entry["description"]["texture_width"].as_f64())
    } else {
        let (_, entry) = data.as_object()?.iter().find(|(k, _)| k.split(':').next() == Some(id))?;
        (entry, entry["texturewidth"].as_f64())
    };
    Some((entry["bones"].as_array()?, width.unwrap_or(64.0).max(1.0)))
}

fn number_pair(value: &Value) -> Option<[f64; 2]> {
    Some([value.get(0)?.as_f64()?, value.get(1)?.as_f64()?])
}

#[cfg(test)]
mod tests {
    use acacia_bot::state::SkinTexture;
    use serde_json::json;

    use super::*;

    fn skin(patch: &str, geometry: &str, slim: bool) -> PlayerSkin {
        PlayerSkin {
            texture: SkinTexture { width: 64, height: 64, rgba: vec![255; 64 * 64 * 4] },
            cape: None,
            face: None,
            slim,
            resource_patch: patch.to_owned(),
            geometry_data: geometry.to_owned(),
        }
    }

    fn patch(id: &str) -> String {
        json!({ "geometry": { "default": id } }).to_string()
    }

    fn bones(arm: f64, uv_head: [f64; 2]) -> Value {
        let bone = |name: &str, uv: [f64; 2], w: f64| json!({ "name": name, "cubes": [{ "uv": uv, "size": [w, 12, 4] }] });
        json!([bone("head", uv_head, 8.0), bone("body", [16, 16].map(f64::from), 8.0), bone("rightArm", [40, 16].map(f64::from), arm),
            bone("leftArm", [32, 48].map(f64::from), arm), bone("rightLeg", [0, 16].map(f64::from), 4.0), bone("leftLeg", [16, 48].map(f64::from), 4.0)])
    }

    #[test]
    fn stock_geometry_names_decide_the_arms() {
        assert_eq!(model(&skin(&patch(CLASSIC), "", false)), Model::Classic);
        assert_eq!(model(&skin(&patch(SLIM), "", false)), Model::Slim);
        assert_eq!(model(&skin(&patch(CLASSIC), "", true)), Model::Slim);
        assert_eq!(model(&skin("", "", false)), Model::Classic);
    }

    #[test]
    fn persona_geometry_with_stock_uvs_is_flattened() {
        let data = json!({ "minecraft:geometry": [{ "description": { "identifier": "geometry.persona_x", "texture_width": 64 }, "bones": bones(3.0, [0.0, 0.0]) }] });
        assert_eq!(model(&skin(&patch("geometry.persona_x"), &data.to_string(), false)), Model::Slim);
        let old = json!({ "geometry.persona_x:geometry.humanoid": { "texturewidth": 128, "bones": bones(4.0, [0.0, 0.0]).as_array().unwrap().iter()
            .map(|b| { let mut b = b.clone(); b["cubes"][0]["uv"] = json!(b["cubes"][0]["uv"].as_array().unwrap().iter().map(|n| n.as_f64().unwrap() * 2.0).collect::<Vec<_>>()); b }).collect::<Vec<_>>() } });
        assert_eq!(model(&skin(&patch("geometry.persona_x"), &old.to_string(), false)), Model::Classic);
    }

    #[test]
    fn moved_uvs_unknown_or_oversized_geometry_is_custom() {
        let moved = json!({ "minecraft:geometry": [{ "description": { "identifier": "geometry.x" }, "bones": bones(4.0, [8.0, 0.0]) }] });
        assert_eq!(model(&skin(&patch("geometry.x"), &moved.to_string(), false)), Model::Custom);
        assert_eq!(model(&skin(&patch("geometry.x"), "", false)), Model::Custom);
        assert_eq!(model(&skin(&patch("geometry.x"), &" ".repeat(MAX_GEOMETRY_JSON + 1), false)), Model::Custom);
        assert_eq!(model(&skin(&patch("geometry.x"), "not json", false)), Model::Custom);
    }
}
