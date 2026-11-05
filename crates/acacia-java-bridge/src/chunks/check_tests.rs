//! The chunk encoder against the independent vanilla-layout reader in [`super::check`].

use acacia_anvil::{
    column::JavaColumn,
    light::SectionLight,
    mapping::{self, JavaState},
    props::{self, PropsTable},
    section::{Blocks, VOLUME},
};
use azalea_buf::AzBuf;

use super::{
    check::{Reader, Rules, ceillog2, read_section, read_sections},
    check_packet::{CLIENT_HEIGHTMAPS, read_chunk},
    encode::Encoder,
};

const BIOMES: u32 = 65;

fn state(name: &str, props: &[(&str, &str)]) -> JavaState {
    mapping::java().state(name, props).unwrap_or_else(|| panic!("{name}"))
}

fn rules() -> Rules {
    super::check::java_rules(Some(BIOMES))
}

fn column(sections: Vec<Blocks>, biomes: Vec<[u16; 64]>) -> JavaColumn {
    JavaColumn { x: -3, z: 7, min_section: -4, sections, biomes }
}

/// `n` distinct non-air states, cycled over the section.
fn cycled(n: usize) -> Blocks {
    let states: Vec<JavaState> = (1..=n as JavaState).collect();
    let mut full = Box::new([0; VOLUME]);
    for (i, s) in full.iter_mut().enumerate() {
        *s = states[i % n];
    }
    Blocks::from_full(&full)
}

fn encode(col: &JavaColumn) -> Vec<u8> {
    Encoder::new(BIOMES as usize).sections(col, &PropsTable::new(), |b| u32::from(b) + 1)
}

fn expected_block_bits(distinct: usize) -> u8 {
    match distinct {
        1 => 0,
        2..=16 => 4,
        17..=32 => 5,
        33..=64 => 6,
        65..=128 => 7,
        129..=256 => 8,
        _ => 16,
    }
}

fn expected_biome_bits(distinct: usize) -> u8 {
    match distinct {
        1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=8 => 3,
        _ => 7,
    }
}

#[test]
fn global_widths_are_the_registry_sizes() {
    assert_eq!(mapping::java().state_count(), 35723, "block states in reports/blocks.json of 26.3");
    assert_eq!(ceillog2(35723), 16);
    assert_eq!(ceillog2(BIOMES), 7);
    let enc = Encoder::new(BIOMES as usize);
    assert_eq!(enc.widths(), (16, 7));
}

#[test]
fn block_palette_thresholds_match_vanilla_strategy() {
    for n in [1, 2, 3, 4, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 300, 1000] {
        let col = column(vec![cycled(n)], vec![[0; 64]]);
        let sections = read_sections(&encode(&col), &rules()).unwrap_or_else(|e| panic!("{n} states: {e}"));
        let s = &sections[0];
        assert_eq!(s.block_bits, expected_block_bits(n), "{n} distinct states");
        let mut want = Box::new([0; VOLUME]);
        col.sections[0].copy_to(&mut want);
        assert_eq!(s.blocks, want.iter().map(|&b| u32::from(b)).collect::<Vec<_>>(), "{n} states");
    }
}

#[test]
fn biome_palette_thresholds_match_vanilla_strategy() {
    for n in 1..=64usize {
        let cells: [u16; 64] = std::array::from_fn(|i| (i % n) as u16);
        let col = column(vec![Blocks::Uniform(0)], vec![cells]);
        let s = &read_sections(&encode(&col), &rules()).unwrap()[0];
        assert_eq!(s.biome_bits, expected_biome_bits(n), "{n} distinct biomes");
        assert_eq!(s.biomes, cells.iter().map(|&b| u32::from(b) + 1).collect::<Vec<_>>());
    }
}

#[test]
fn counts_are_non_air_and_fluid_states() {
    let air = [state("minecraft:air", &[]), state("minecraft:cave_air", &[]), state("minecraft:void_air", &[])];
    let wet = [
        state("minecraft:water", &[]),
        state("minecraft:lava", &[]),
        state("minecraft:kelp", &[]),
        state("minecraft:seagrass", &[]),
        state("minecraft:bubble_column", &[]),
        state("minecraft:oak_slab", &[("waterlogged", "true")]),
    ];
    let dry = [state("minecraft:stone", &[]), state("minecraft:oak_slab", &[("waterlogged", "false")])];
    let table = PropsTable::new();
    assert!(wet.iter().all(|&s| table.get(s).flags & props::FLUID != 0), "fluid flag on every wet state");
    assert!(dry.iter().chain(&air).all(|&s| table.get(s).flags & props::FLUID == 0));
    let pool: Vec<JavaState> = air.iter().chain(&wet).chain(&dry).copied().collect();
    let mut full = Box::new([0; VOLUME]);
    full.iter_mut().enumerate().for_each(|(i, s)| *s = pool[(i * 31 + i / 3) % pool.len()]);
    let col = column(vec![Blocks::from_full(&full)], vec![[0; 64]]);
    let s = &read_sections(&encode(&col), &rules()).unwrap()[0];
    let count = |set: &[JavaState]| full.iter().filter(|b| set.contains(b)).count() as u16;
    assert_eq!(s.non_empty, 4096 - count(&air));
    assert_eq!(s.fluids, count(&wet));
}

#[test]
fn empty_sections_are_single_values_with_zero_counts() {
    let col = column(vec![Blocks::Uniform(0), Blocks::Uniform(state("minecraft:water", &[]))], vec![[0; 64], [3; 64]]);
    let bytes = encode(&col);
    // air: counts 0, 0; blocks bits 0 + VarInt 0; biomes bits 0 + VarInt 1
    assert_eq!(&bytes[..8], [0, 0, 0, 0, 0, 0, 0, 1]);
    let sections = read_sections(&bytes, &rules()).unwrap();
    assert_eq!((sections[1].non_empty, sections[1].fluids), (4096, 4096));
}

fn light(sky: u8, block: u8) -> SectionLight {
    SectionLight { sky: Box::new([sky; 2048]), block: Box::new([block; 2048]) }
}

/// Heightmaps recomputed by scanning every block from the sky, the way `Heightmap.update` defines them.
fn naive_height(col: &JavaColumn, table: &PropsTable, x: usize, z: usize, hit: impl Fn(u8) -> bool) -> u32 {
    (col.min_y()..col.min_y() + col.height())
        .rev()
        .find(|&y| hit(table.get(col.block(x, y, z)).flags))
        .map_or(0, |y| (y - col.min_y() + 1) as u32)
}

#[test]
fn a_whole_packet_reads_back_as_vanilla_lays_it_out() {
    let table = PropsTable::new();
    let stone = state("minecraft:stone", &[]);
    let (water, leaves) = (state("minecraft:water", &[]), state("minecraft:oak_leaves", &[("persistent", "true")]));
    let mut mixed = Box::new([0; VOLUME]);
    for (i, s) in mixed.iter_mut().enumerate() {
        let (x, y, z) = (i & 15, i >> 8, i >> 4 & 15);
        *s = match y + (x * 3 + z) % 5 {
            0..=3 => stone,
            4..=5 => water,
            6 => leaves,
            _ => 0,
        };
    }
    let sections = vec![Blocks::from_full(&mixed), cycled(40), Blocks::Uniform(0), Blocks::Uniform(0)];
    let biomes = vec![[0; 64], std::array::from_fn(|i| (i % 5) as u16), [2; 64], [2; 64]];
    let col = column(sections, biomes);
    let lit = vec![light(0xFF, 0), light(0x11, 0x22), light(0, 0), light(0xFF, 0)];
    let packet = Encoder::new(BIOMES as usize).packet(&col, &[], &lit, &table, true, |b| u32::from(b) + 1);
    let mut bytes = Vec::new();
    packet.azalea_write(&mut bytes).unwrap();
    let chunk = read_chunk(&bytes, &rules()).unwrap();

    assert_eq!((chunk.x, chunk.z), (-3, 7));
    assert_eq!(chunk.sections.len(), 4);
    let kinds: Vec<u32> = chunk.heightmaps.iter().map(|(k, _)| *k).collect();
    assert_eq!(kinds, CLIENT_HEIGHTMAPS, "exactly the Usage.CLIENT heightmaps, in Types order");
    for (kind, values) in &chunk.heightmaps {
        for (i, &got) in values.iter().enumerate() {
            let (x, z) = (i % 16, i / 16);
            let want = match kind {
                1 => naive_height(&col, &table, x, z, |f| f & props::NON_AIR != 0),
                4 => naive_height(&col, &table, x, z, |f| f & (props::BLOCKS_MOTION | props::FLUID) != 0),
                _ => naive_height(&col, &table, x, z, |f| f & (props::BLOCKS_MOTION | props::FLUID) != 0 && f & props::LEAVES == 0),
            };
            assert_eq!(got, want, "heightmap {kind} at x {x} z {z}");
        }
    }

    // sections 0..4 sit at light bits 1..=4; bit 0 is below the world, bit 5 above it
    let sky: Vec<usize> = chunk.light.sky.iter().map(|(b, _)| *b).collect();
    assert_eq!(sky, [1, 2, 4, 5]);
    assert_eq!(chunk.light.sky_empty, [3]);
    let block: Vec<usize> = chunk.light.block.iter().map(|(b, _)| *b).collect();
    assert_eq!((block, chunk.light.block_empty), (vec![2], vec![1, 3, 4]));
    assert_eq!(chunk.light.sky[1].1, vec![0x11; 2048]);
    assert_eq!(chunk.light.sky[3].1, vec![0xFF; 2048], "full sky light above the column");
}

/// Hand-assembled from the javap'd codecs, so the reader is checked without the encoder.
#[test]
fn the_reader_accepts_hand_built_vanilla_bytes() {
    let mut buf = vec![0, 5, 0, 0]; // 5 non-empty blocks, no fluid
    buf.extend([4, 2, 0, 7]); // 4 bits, palette [0, 7]
    let mut longs = vec![0u64; 256];
    (0..5).for_each(|i| longs[0] |= 1 << (i * 4));
    longs.iter().for_each(|l| buf.extend(l.to_be_bytes()));
    buf.extend([0, 3]); // single biome 3
    let mut r = Reader::new(&buf);
    let s = read_section(&mut r, &rules()).unwrap();
    assert!(r.is_empty());
    assert_eq!(s.blocks.iter().filter(|&&b| b == 7).count(), 5);
    assert_eq!(s.biomes, vec![3; 64]);
}

#[test]
fn the_reader_rejects_what_the_client_would_misread() {
    let long_run = |n: usize| (0..n).flat_map(|_| 0u64.to_be_bytes()).collect::<Vec<u8>>();
    let section = |blocks: &[u8], storage: Vec<u8>| [&[0u8, 0, 0, 0][..], blocks, &storage, &[0, 0]].concat();
    // 1-bit block storage: the client allocates 4-bit storage for it
    assert!(read_sections(&section(&[1, 2, 0, 1], long_run(64)), &rules()).is_err());
    // a 9-bit block container: not 8 and not the 16-bit global width
    assert!(read_sections(&section(&[9], long_run(586)), &rules()).is_err());
    // palette longer than the bits allow
    assert!(read_sections(&section(&[4, 17], vec![]), &rules()).is_err());
    // wrong long count
    assert!(read_sections(&section(&[4, 1, 0], long_run(255)), &rules()).is_err());
    // right shape, wrong counts
    assert!(read_sections(&[0, 1, 0, 0, 0, 0, 0, 0], &rules()).is_err());
}
