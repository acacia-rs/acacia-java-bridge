//! A converted, lit column as Java 26.3's `level_chunk_with_light`.

use std::{collections::HashMap, sync::Arc};

use acacia_anvil::{
    column::JavaColumn,
    light::SectionLight,
    mapping::{self, JavaState},
    props::{self, PropsTable},
    section::VOLUME,
};
use azalea_buf::AzBufVar;
use azalea_protocol::{
    common::optional_compound_tag::OptionalNbtCompound,
    packets::game::c_level_chunk_with_light::{BlockEntity, ClientboundLevelChunkPacketData, ClientboundLevelChunkWithLight},
};

use super::{blockentity::JavaBlockEntity, heightmap::heightmaps, light::light_data};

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

    /// The global palette widths: (block states, biomes).
    #[cfg(test)]
    pub(super) fn widths(&self) -> (u8, u8) {
        (self.block_bits, self.biome_bits)
    }

    /// `biome_id` maps acacia-anvil's biome index to the network id.
    pub fn packet(
        &self,
        col: &JavaColumn,
        block_entities: &[JavaBlockEntity],
        light: &[SectionLight],
        props: &PropsTable,
        has_sky: bool,
        biome_id: impl Fn(u16) -> u32,
    ) -> ClientboundLevelChunkWithLight {
        ClientboundLevelChunkWithLight {
            x: col.x,
            z: col.z,
            chunk_data: ClientboundLevelChunkPacketData {
                heightmaps: heightmaps(col, props),
                buffer: Arc::new(self.sections(col, props, biome_id).into_boxed_slice()),
                block_entities: block_entities.iter().map(chunk_entity).collect(),
            },
            light_data: light_data(light, has_sky, None),
        }
    }

    pub(super) fn sections(&self, col: &JavaColumn, props: &PropsTable, biome_id: impl Fn(u16) -> u32) -> Vec<u8> {
        let blocks = Palette { min: 4, max_linear: 8, global: self.block_bits };
        let biomes = Palette { min: 1, max_linear: 3, global: self.biome_bits };
        let mut buf = Vec::new();
        let mut states = Box::new([0; VOLUME]);
        for (section, cells) in col.sections.iter().zip(&col.biomes) {
            section.copy_to(&mut states);
            let solid = states.iter().filter(|s| !self.air.contains(s)).count() as u16;
            buf.extend(solid.to_be_bytes());
            let wet = states.iter().filter(|&&s| props.get(s).flags & props::FLUID != 0).count() as u16;
            buf.extend(wet.to_be_bytes());
            let ids: Vec<u32> = states.iter().map(|&s| s as u32).collect();
            write_container(&mut buf, &ids, &blocks);
            let ids: Vec<u32> = cells.iter().map(|&b| biome_id(b)).collect();
            write_container(&mut buf, &ids, &biomes);
        }
        buf
    }
}

fn chunk_entity(be: &JavaBlockEntity) -> BlockEntity {
    let [x, y, z] = be.pos;
    BlockEntity { packed_xz: ((x & 15) << 4 | (z & 15)) as u8, y: y as u16, kind: be.kind, tag: OptionalNbtCompound(Some(be.tag.clone())) }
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
    if palette.len() > 16 {
        tracing::debug!(target: "chunks", entries = palette.len(), bits, global = bits > p.max_linear, blocks = p.min == 4, "large palette");
    }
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

fn var(buf: &mut Vec<u8>, v: u32) {
    v.azalea_write_var(buf).unwrap();
}

fn ceil_log2(n: usize) -> u8 {
    (usize::BITS - n.saturating_sub(1).leading_zeros()) as u8
}
