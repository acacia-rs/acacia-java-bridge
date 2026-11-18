//! Section light as Java light packet data, and per-section hashes to send only what changed.

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use acacia_anvil::light::SectionLight;
use acacia_java_proto::server::play::chunks::light::{LIGHT_BYTES, LightData};

/// Sky and block light hash of one section.
pub type LightHash = [u64; 2];

pub fn hashes(light: &[SectionLight]) -> Vec<LightHash> {
    let hash = |data: &[u8]| {
        let mut h = DefaultHasher::new();
        data.hash(&mut h);
        h.finish()
    };
    light.iter().map(|s| [hash(&s.sky[..]), hash(&s.block[..])]).collect()
}

/// Section light for the column, with the padding sections below and above it (bit 0 and the last); `only`
/// limits it to the sections flagged there (an update), and leaves the above-column padding to full packets.
pub fn light_data(light: &[SectionLight], has_sky: bool, only: Option<&[bool]>) -> LightData {
    let mut data = LightData::default();
    for (i, section) in light.iter().enumerate() {
        if only.is_none_or(|o| o[i]) {
            data.add_sky(i + 1, &section.sky[..]);
            data.add_block(i + 1, &section.block[..]);
        }
    }
    if has_sky && only.is_none() {
        data.add_sky(light.len() + 1, &[0xFF; LIGHT_BYTES]);
    }
    data
}
