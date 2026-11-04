//! Bedrock skins → the Java `textures` profile property. The PNG is served from a localhost HTTP endpoint and the
//! property is unsigned: the client accepts that (see docs/DESIGN.md, Skins) once the mod's mixin lets
//! `http://127.0.0.1:<port>/acacia-skin/` through its texture-domain check.

mod png;
mod server;

use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    io,
    sync::{Arc, Mutex},
};

use acacia_bot::state::PlayerSkin;
use azalea_auth::game_profile::ProfilePropertyValue;
use serde_json::json;
use tokio::net::TcpListener;
use uuid::Uuid;

use self::server::{Files, PREFIX};

/// Java skins are 64x64 (or the legacy 64x32).
const JAVA_SIZE: u32 = 64;

pub struct SkinHost {
    port: u16,
    files: Files,
}

impl SkinHost {
    pub async fn start() -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let files: Files = Arc::new(Mutex::new(HashMap::new()));
        tokio::spawn(server::serve(listener, files.clone()));
        Ok(Self { port, files })
    }

    /// Hosts `skin` and returns the profile property pointing at it, plus a hash that changes with the picture.
    /// `None` for skins Java cannot draw (persona skins without a baked texture, odd sizes).
    pub fn property(&self, uuid: Uuid, name: &str, skin: &PlayerSkin) -> Option<(u64, ProfilePropertyValue)> {
        let (width, height, rgba) = java_texture(skin)?;
        let hash = content_hash(&rgba, width, height);
        let file = format!("{hash:016x}");
        if let std::collections::hash_map::Entry::Vacant(slot) = self.files.lock().ok()?.entry(file.clone()) {
            tracing::debug!(%uuid, name, width, height, slim = skin.slim, "hosting skin");
            slot.insert(Arc::new(png::encode_rgba(width, height, &rgba)));
        }
        let mut texture = json!({ "url": format!("http://127.0.0.1:{}{PREFIX}{file}.png", self.port) });
        if skin.slim {
            texture["metadata"] = json!({ "model": "slim" });
        }
        let payload = json!({ "profileId": uuid.simple().to_string(), "profileName": name, "textures": { "SKIN": texture } });
        let value = base64(payload.to_string().as_bytes());
        Some((hash ^ u64::from(skin.slim), ProfilePropertyValue { value, signature: None }))
    }
}

/// The skin as Java accepts it: a Bedrock 128x128 (or any 64-multiple square) is box-filtered down to 64x64.
fn java_texture(skin: &PlayerSkin) -> Option<(u32, u32, Vec<u8>)> {
    let t = &skin.texture;
    match (t.width, t.height) {
        (JAVA_SIZE, 64 | 32) => Some((t.width, t.height, t.rgba.clone())),
        (w, h) if w == h && w % JAVA_SIZE == 0 => Some((JAVA_SIZE, JAVA_SIZE, downscale(&t.rgba, w, w / JAVA_SIZE))),
        _ => None,
    }
}

/// Averages `factor`² blocks, weighting colour by alpha so transparent pixels don't darken the edges.
fn downscale(rgba: &[u8], width: u32, factor: u32) -> Vec<u8> {
    let out_size = (width / factor) as usize;
    let (width, factor) = (width as usize, factor as usize);
    let mut out = Vec::with_capacity(out_size * out_size * 4);
    for y in 0..out_size {
        for x in 0..out_size {
            let mut sum = [0u32; 3];
            let mut alpha = 0u32;
            for (dy, dx) in (0..factor).flat_map(|dy| (0..factor).map(move |dx| (dy, dx))) {
                let i = ((y * factor + dy) * width + x * factor + dx) * 4;
                let a = u32::from(rgba[i + 3]);
                (0..3).for_each(|c| sum[c] += u32::from(rgba[i + c]) * a);
                alpha += a;
            }
            let area = (factor * factor) as u32;
            out.extend((0..3).map(|c| if alpha == 0 { 0 } else { (sum[c] / alpha) as u8 }));
            out.push((alpha / area) as u8);
        }
    }
    out
}

fn content_hash(rgba: &[u8], width: u32, height: u32) -> u64 {
    let mut hasher = DefaultHasher::new();
    (width, height, rgba).hash(&mut hasher);
    hasher.finish()
}

fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |acc, (i, b)| acc | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_pads_like_the_standard_alphabet() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn downscale_halves_and_ignores_transparent_pixels() {
        let rgba = [200, 100, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(downscale(&rgba, 2, 2), vec![200, 100, 0, 63]);
    }
}
