//! A converted, lit column as Java 26.3's `level_chunk_with_light`.

use std::{collections::HashMap, sync::Arc};

use acacia_anvil::{
    column::JavaColumn,
    light::SectionLight,
    mapping::{self, JavaState},
    section::VOLUME,
};
use azalea_buf::AzBufVar;
use azalea_protocol::{
    common::bitset::BitSet,
    packets::game::{
        c_level_chunk_with_light::{ClientboundLevelChunkPacketData, ClientboundLevelChunkWithLight},
        c_light_update::ClientboundLightUpdatePacketData,
    },
};

pub struct Encoder {
    air: [JavaState; 3],
    block_bits: u8,
    biome_bits: u8,
}

/// Bits per entry: linear palettes up to `max_linear`, then the global registry at `global` bits.
struct Palette {
    min: u8,
    max_linear: u8,
    global: u8,
}

impl Encoder {
    pub fn new(biome_count: usize) -> Self {
        let j = mapping::java();
        let air = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"]
            .map(|name| j.state(name, &[]).expect("air states in the mapping"));
        Self { air, block_bits: ceil_log2(j.state_count()), biome_bits: ceil_log2(biome_count) }
    }

    /// `biome_id` maps acacia-anvil's biome index to the network id.
    pub fn packet(
        &self,
        col: &JavaColumn,
        light: &[SectionLight],
        has_sky: bool,
        biome_id: impl Fn(u16) -> u32,
    ) -> ClientboundLevelChunkWithLight {
        ClientboundLevelChunkWithLight {
            x: col.x,
            z: col.z,
            chunk_data: ClientboundLevelChunkPacketData {
                // TODO: heightmaps (rain and snow rendering); the client tolerates none
                heightmaps: Vec::new(),
                buffer: Arc::new(self.sections(col, biome_id).into_boxed_slice()),
                // TODO: block entities (chests, signs, banners render through them)
                block_entities: Vec::new(),
            },
            light_data: light_data(light, has_sky),
        }
    }

    fn sections(&self, col: &JavaColumn, biome_id: impl Fn(u16) -> u32) -> Vec<u8> {
        let blocks = Palette { min: 4, max_linear: 8, global: self.block_bits };
        let biomes = Palette { min: 1, max_linear: 3, global: self.biome_bits };
        let mut buf = Vec::new();
        let mut states = Box::new([0; VOLUME]);
        for (section, cells) in col.sections.iter().zip(&col.biomes) {
            section.copy_to(&mut states);
            let solid = states.iter().filter(|s| !self.air.contains(s)).count() as u16;
            buf.extend(solid.to_be_bytes());
            // ticking fluid count: only drives client-side fluid ticking, which the server owns here
            buf.extend(0u16.to_be_bytes());
            let ids: Vec<u32> = states.iter().map(|&s| s as u32).collect();
            write_container(&mut buf, &ids, &blocks);
            let ids: Vec<u32> = cells.iter().map(|&b| biome_id(b)).collect();
            write_container(&mut buf, &ids, &biomes);
        }
        buf
    }
}

fn write_container(buf: &mut Vec<u8>, values: &[u32], p: &Palette) {
    let mut palette = Vec::new();
    let mut index = HashMap::new();
    for &v in values {
        index.entry(v).or_insert_with(|| {
            palette.push(v);
            palette.len() as u32 - 1
        });
    }
    if palette.len() == 1 {
        buf.push(0);
        var(buf, palette[0]);
        return;
    }
    let bits = ceil_log2(palette.len()).max(p.min);
    let (bits, entries): (u8, Vec<u32>) = if bits <= p.max_linear {
        buf.push(bits);
        var(buf, palette.len() as u32);
        for &v in &palette {
            var(buf, v);
        }
        (bits, values.iter().map(|v| index[v]).collect())
    } else {
        buf.push(p.global);
        (p.global, values.to_vec())
    };
    // entries never straddle two longs; since 1.21.5 the long count is implied, not written
    let per_long = 64 / bits as usize;
    for chunk in entries.chunks(per_long) {
        let word = chunk.iter().enumerate().fold(0u64, |w, (i, &e)| w | (e as u64) << (i * bits as usize));
        buf.extend(word.to_be_bytes());
    }
}

/// Section light for the column, with the padding sections below and above it (bit 0 and the last).
fn light_data(light: &[SectionLight], has_sky: bool) -> ClientboundLightUpdatePacketData {
    let (mut sky, mut block) = (Masks::default(), Masks::default());
    for (i, section) in light.iter().enumerate() {
        sky.add(i + 1, &section.sky[..]);
        block.add(i + 1, &section.block[..]);
    }
    if has_sky {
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

fn var(buf: &mut Vec<u8>, v: u32) {
    v.azalea_write_var(buf).unwrap();
}

fn ceil_log2(n: usize) -> u8 {
    (usize::BITS - n.saturating_sub(1).leading_zeros()) as u8
}
