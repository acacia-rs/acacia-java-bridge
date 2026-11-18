//! A converted, lit column as Java 26.3's `level_chunk_with_light`: sections, heightmaps and light on
//! acacia-java-proto's writers, block entities in [`super::nbt_packets`].

use acacia_anvil::{
    column::JavaColumn,
    light::SectionLight,
    mapping::{self, JavaState},
    props::{self, PropsTable},
    section::VOLUME,
};
use acacia_java_proto::{
    chunk::{Section, Values},
    server::play::chunks::sections::{Widths, write_sections},
};

use super::{
    blockentity::JavaBlockEntity,
    heightmap::heightmaps,
    light::light_data,
    nbt_packets::{chunk_frame, level_chunk},
};
use crate::java::io::Outgoing;

pub struct Encoder {
    air: [JavaState; 3],
    widths: Widths,
}

impl Encoder {
    pub fn new(biome_count: usize) -> Self {
        let j = mapping::java();
        let air = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"]
            .map(|name| j.state(name, &[]).expect("air states in the mapping"));
        Self { air, widths: Widths::new(biome_count) }
    }

    /// The global palette widths: (block states, biomes).
    #[cfg(test)]
    pub(super) fn widths(&self) -> (u8, u8) {
        (self.widths.block_bits, self.widths.biome_bits)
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
    ) -> Outgoing {
        chunk_frame(&self.body(col, block_entities, light, props, has_sky, biome_id))
    }

    pub(super) fn body(
        &self,
        col: &JavaColumn,
        block_entities: &[JavaBlockEntity],
        light: &[SectionLight],
        props: &PropsTable,
        has_sky: bool,
        biome_id: impl Fn(u16) -> u32,
    ) -> Vec<u8> {
        let buffer = self.sections(col, props, biome_id);
        level_chunk(col.x, col.z, &heightmaps(col, props), &buffer, block_entities, &light_data(light, has_sky, None))
    }

    pub(super) fn sections(&self, col: &JavaColumn, props: &PropsTable, biome_id: impl Fn(u16) -> u32) -> Vec<u8> {
        let mut states = Box::new([0; VOLUME]);
        let sections: Vec<Section> = col
            .sections
            .iter()
            .zip(&col.biomes)
            .map(|(blocks, cells)| {
                let values = match blocks.uniform() {
                    Some(state) => Values::Single(u32::from(state)),
                    None => {
                        blocks.copy_to(&mut states);
                        log_large_palette(&states[..]);
                        Values::Each(states.iter().map(|&s| u32::from(s)).collect())
                    }
                };
                let biomes = Values::Each(cells.iter().map(|&b| biome_id(b)).collect());
                let mut section = Section { non_empty: 0, fluids: 0, blocks: values, biomes };
                let air = |s: u32| self.air.iter().any(|&a| u32::from(a) == s);
                section.recount(air, |s| props.get(s as JavaState).flags & props::FLUID != 0);
                section
            })
            .collect();
        let mut buffer = Vec::new();
        write_sections(&sections, self.widths, &mut buffer);
        buffer
    }
}

/// The debug line tools/qa-palette.sh reads: blocks palettes over 16 entries (linear up to 8 bits, then global).
fn log_large_palette(states: &[JavaState]) {
    if !tracing::enabled!(target: "chunks", tracing::Level::DEBUG) {
        return;
    }
    let entries = states.iter().collect::<std::collections::HashSet<_>>().len();
    if entries > 16 {
        let bits = (usize::BITS - (entries - 1).leading_zeros()).max(4);
        tracing::debug!(target: "chunks", entries, bits, global = bits > 8, blocks = true, "large palette");
    }
}
