//! `data/config.bin`: a vanilla 26.3 server's configuration packets (registries without NBT for a
//! client that knows `minecraft:core`, all tags, enabled features), recorded by
//! `record_config` (crates/acacia-java-probe). Each frame is `u32 LE length ++ packet bytes`, id included.

use std::collections::HashMap;

use acacia_java_proto::server::{
    config::{RegistryData, clientbound},
    frame::split_packet,
};
use anyhow::{Context, bail};

pub static CONFIG: &[u8] = include_bytes!("../../data/config.bin");

pub fn frames(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = data;
    std::iter::from_fn(move || {
        let (len, tail) = rest.split_first_chunk::<4>()?;
        let (frame, tail) = tail.split_at(u32::from_le_bytes(*len) as usize);
        rest = tail;
        Some(frame)
    })
}

pub fn encode(frames: &[Box<[u8]>]) -> Vec<u8> {
    let mut out = Vec::new();
    for frame in frames {
        out.extend((frame.len() as u32).to_le_bytes());
        out.extend(frame.iter());
    }
    out
}

fn registry_data(frame: &[u8]) -> anyhow::Result<Option<RegistryData>> {
    let (id, body) = split_packet(frame).context("packet id")?;
    if id != clientbound::REGISTRY_DATA {
        return Ok(None);
    }
    Ok(Some(super::framed::decode(body)?))
}

/// Network ids of the recorded registries' entries, in the order vanilla sent them.
pub struct Registries {
    ids: HashMap<String, HashMap<String, u32>>,
}

impl Registries {
    pub fn load() -> anyhow::Result<Self> {
        let mut ids = HashMap::new();
        for frame in frames(CONFIG) {
            if let Some(data) = registry_data(frame)? {
                let entries = data.entries.iter().enumerate().map(|(i, entry)| (entry.id.clone(), i as u32));
                ids.insert(data.registry, entries.collect());
            }
        }
        if ids.is_empty() {
            bail!("data/config.bin holds no registries; run the record_config bin of acacia-java-probe");
        }
        Ok(Self { ids })
    }

    pub fn entries(&self, registry: &str) -> impl Iterator<Item = (&str, u32)> {
        self.ids.get(registry).into_iter().flatten().map(|(name, &id)| (name.as_str(), id))
    }

    pub fn id(&self, registry: &str, entry: &str) -> anyhow::Result<u32> {
        self.ids.get(registry).and_then(|r| r.get(entry)).copied().with_context(|| format!("{registry} has no {entry}"))
    }
}
