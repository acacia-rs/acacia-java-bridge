//! Bedrock skins → the Java `textures` profile property. The PNGs are served from a localhost HTTP endpoint and the
//! property is unsigned: the client accepts that (see docs/DESIGN.md, Skins) once the mod's mixin lets
//! `http://127.0.0.1:<port>/acacia-skin/` through its texture-domain check.

mod face;
mod geometry;
mod image;
mod png;
mod server;

use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    io,
    sync::{Arc, Mutex},
};

use acacia_bot::state::PlayerSkin;
use acacia_java_proto::server::login::ProfileProperty;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use uuid::Uuid;

use self::{
    geometry::Model,
    image::Image,
    server::{Files, PREFIX},
};

/// Players polled 20 times a second must not be re-encoded each time; a hostile server listing endless players
/// must not grow this.
const MAX_CACHED: usize = 512;

type Built = Option<(u64, ProfileProperty)>;

pub struct SkinHost {
    port: u16,
    files: Files,
    /// The last result per player, valid while acacia hands out the same `Arc<PlayerSkin>` and name.
    built: Mutex<HashMap<Uuid, (Arc<PlayerSkin>, String, Built)>>,
}

impl SkinHost {
    pub async fn start() -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let files = Files::default();
        tokio::spawn(server::serve(listener, files.clone()));
        Ok(Self { port, files, built: Mutex::default() })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Hosts what Java can draw of `skin` and returns the profile property pointing at it, plus a hash that changes
    /// with the pictures. `None` when there is nothing (custom geometry without a cape, blank or odd-sized images):
    /// the client then draws the default skin for the UUID.
    pub fn property(&self, uuid: Uuid, name: &str, skin: &Arc<PlayerSkin>) -> Option<(u64, ProfileProperty)> {
        let mut cache = self.built.lock().ok()?;
        if cache.len() > MAX_CACHED {
            cache.clear();
        }
        match cache.get(&uuid) {
            Some((seen, name_seen, result)) if Arc::ptr_eq(seen, skin) && name_seen == name => result.clone(),
            _ => {
                let result = self.build(uuid, name, skin);
                cache.insert(uuid, (skin.clone(), name.to_owned(), result.clone()));
                result
            }
        }
    }

    fn build(&self, uuid: Uuid, name: &str, skin: &PlayerSkin) -> Option<(u64, ProfileProperty)> {
        let model = geometry::model(skin);
        let mut body = (model != Model::Custom).then(|| image::java_skin(&skin.texture)).flatten();
        if let (Some(body), Some(face)) = (body.as_mut(), skin.face.as_ref()) {
            face::overlay_first_frame(body, face);
        }
        let cape = skin.cape.as_ref().and_then(image::java_cape);
        if body.is_none() && cape.is_none() {
            return None;
        }
        tracing::debug!(%uuid, name, ?model, body = body.is_some(), cape = cape.is_some(), "hosting skin");
        let body_url = body.map(|image| self.host(image));
        let cape_url = cape.map(|image| self.host(image));
        let payload = textures_json(uuid, name, body_url.as_deref(), model == Model::Slim, cape_url.as_deref());
        let value = base64(payload.to_string().as_bytes());
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        Some((hasher.finish(), ProfileProperty { name: "textures".to_owned(), value, signature: None }))
    }

    fn host(&self, image: Image) -> String {
        let file = format!("{:016x}", image.hash());
        if let Ok(mut files) = self.files.lock()
            && !files.contains(&file)
        {
            files.insert(file.clone(), png::encode_rgba(image.width, image.height, &image.rgba));
        }
        format!("http://127.0.0.1:{}{PREFIX}{file}.png", self.port)
    }
}

fn textures_json(uuid: Uuid, name: &str, skin_url: Option<&str>, slim: bool, cape_url: Option<&str>) -> Value {
    let mut textures = json!({});
    if let Some(url) = skin_url {
        textures["SKIN"] = json!({ "url": url });
        if slim {
            textures["SKIN"]["metadata"] = json!({ "model": "slim" });
        }
    }
    if let Some(url) = cape_url {
        textures["CAPE"] = json!({ "url": url });
    }
    json!({ "profileId": uuid.simple().to_string(), "profileName": name, "textures": textures })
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
    use acacia_bot::state::SkinTexture;

    use super::*;

    fn skin(patch: &str, cape: Option<SkinTexture>) -> Arc<PlayerSkin> {
        Arc::new(PlayerSkin {
            texture: SkinTexture { width: 64, height: 64, rgba: vec![200; 64 * 64 * 4] },
            cape,
            face: None,
            slim: false,
            resource_patch: patch.to_owned(),
            geometry_data: String::new(),
        })
    }

    fn cape() -> SkinTexture {
        SkinTexture { width: 64, height: 32, rgba: vec![90; 64 * 32 * 4] }
    }

    async fn host() -> SkinHost {
        SkinHost::start().await.unwrap()
    }

    #[test]
    fn base64_pads_like_the_standard_alphabet() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn textures_carry_slim_metadata_and_the_cape_url() {
        let json = textures_json(Uuid::nil(), "x", Some("http://s"), true, Some("http://c"));
        assert_eq!(json["textures"]["SKIN"]["metadata"]["model"], "slim");
        assert_eq!(json["textures"]["CAPE"]["url"], "http://c");
        let classic = textures_json(Uuid::nil(), "x", Some("http://s"), false, None);
        assert!(classic["textures"]["SKIN"].get("metadata").is_none() && classic["textures"].get("CAPE").is_none());
    }

    #[tokio::test]
    async fn custom_geometry_falls_back_to_the_default_skin_but_keeps_its_cape() {
        let host = host().await;
        let custom = r#"{"geometry":{"default":"geometry.weird"}}"#;
        assert!(host.property(Uuid::nil(), "x", &skin(custom, None)).is_none());
        let (_, property) = host.property(Uuid::nil(), "x", &skin(custom, Some(cape()))).unwrap();
        let plain = host.property(Uuid::nil(), "x", &skin("", None)).unwrap();
        assert_ne!(property.value, plain.1.value);
    }

    #[tokio::test]
    async fn the_cache_follows_the_skin_and_the_name() {
        let host = host().await;
        let worn = skin("", None);
        let first = host.property(Uuid::nil(), "x", &worn).unwrap();
        assert_eq!(host.property(Uuid::nil(), "x", &worn).unwrap().0, first.0);
        assert_ne!(host.property(Uuid::nil(), "y", &worn).unwrap().0, first.0, "the name is in the property");
    }

    #[tokio::test]
    async fn the_hash_changes_with_the_cape() {
        let host = host().await;
        let without = host.property(Uuid::nil(), "x", &skin("", None)).unwrap().0;
        let with = host.property(Uuid::nil(), "x", &skin("", Some(cape()))).unwrap().0;
        assert_ne!(without, with);
    }
}
