//! Section light as Java light packet data, and per-section hashes to send only what changed.

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    sync::Arc,
};

use acacia_anvil::light::SectionLight;
use azalea_protocol::{common::bitset::BitSet, packets::game::c_light_update::ClientboundLightUpdatePacketData};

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
pub fn light_data(light: &[SectionLight], has_sky: bool, only: Option<&[bool]>) -> ClientboundLightUpdatePacketData {
    let (mut sky, mut block) = (Masks::default(), Masks::default());
    for (i, section) in light.iter().enumerate() {
        if only.is_none_or(|o| o[i]) {
            sky.add(i + 1, &section.sky[..]);
            block.add(i + 1, &section.block[..]);
        }
    }
    if has_sky && only.is_none() {
        sky.add(light.len() + 1, &[0xFF; 2048]);
    }
    ClientboundLightUpdatePacketData {
        sky_y_mask: bitset(sky.set),
        block_y_mask: bitset(block.set),
        empty_sky_y_mask: bitset(sky.empty),
        empty_block_y_mask: bitset(block.empty),
        sky_updates: Arc::new(sky.arrays.into_boxed_slice()),
        block_updates: Arc::new(block.arrays.into_boxed_slice()),
    }
}

/// One long per mask is enough: an overworld column is 24 sections + 2 padding.
#[derive(Default)]
struct Masks {
    set: u64,
    empty: u64,
    arrays: Vec<Box<[u8]>>,
}

impl Masks {
    fn add(&mut self, bit: usize, data: &[u8]) {
        if data.iter().all(|&b| b == 0) {
            self.empty |= 1 << bit;
        } else {
            self.set |= 1 << bit;
            self.arrays.push(data.into());
        }
    }
}

/// 26.3's `BIT_SET` is `BitSet.toByteArray`: little-endian bytes, trailing zero bytes dropped.
fn bitset(bits: u64) -> BitSet {
    let bytes = bits.to_le_bytes();
    let len = 8 - bits.leading_zeros() as usize / 8;
    BitSet { data: bytes[..len].into() }
}
