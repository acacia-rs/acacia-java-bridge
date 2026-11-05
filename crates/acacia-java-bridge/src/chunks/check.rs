//! An independent reader of the Java 26.3 chunk section wire format, written from the vanilla classes
//! (`LevelChunkSection.read`, `PalettedContainer.read`, `Strategy`, `SimpleBitStorage`) and sharing no code with
//! [`super::encode`] or azalea: it is what the unit tests and the headless probe check the encoder against.
//! See docs/PROTOCOL_AUDIT.md.

use std::{collections::HashSet, rc::Rc};

pub use crate::wire::{Reader, Result};
use acacia_anvil::{
    mapping::{self, JavaState},
    props::{self, PropsTable},
};

/// What the decoder needs to know about the registries and the block states.
pub struct Rules {
    pub block_states: u32,
    /// `None` when the registry size is unknown (any global biome width above 3 bits is accepted).
    pub biomes: Option<u32>,
    pub is_air: Box<dyn Fn(u32) -> bool>,
    pub has_fluid: Box<dyn Fn(u32) -> bool>,
}

/// Rules for the 26.3 block states, with air and fluid read from acacia-anvil's dump of Java itself.
pub fn java_rules(biomes: Option<u32>) -> Rules {
    let j = mapping::java();
    let air = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"].map(|n| u32::from(j.state(n, &[]).expect("air")));
    let table = Rc::new(PropsTable::new());
    let wet = Rc::clone(&table);
    Rules {
        block_states: j.state_count() as u32,
        biomes,
        is_air: Box::new(move |s| air.contains(&s)),
        has_fluid: Box::new(move |s| wet.get(s as JavaState).flags & props::FLUID != 0),
    }
}

pub struct Section {
    pub non_empty: u16,
    pub fluids: u16,
    pub blocks: Vec<u32>,
    pub biomes: Vec<u32>,
    pub block_bits: u8,
    pub biome_bits: u8,
}

/// `Mth.ceillog2`.
pub fn ceillog2(n: u32) -> u8 {
    if n <= 1 { 0 } else { (32 - (n - 1).leading_zeros()) as u8 }
}

/// Vanilla's `SimpleBitStorage`: `64 / bits` values to a long, none straddling two. Returns the values and whether
/// every unused high bit was zero.
pub fn read_bit_storage(r: &mut Reader, bits: u8, entries: usize) -> Result<(Vec<u32>, bool)> {
    let per_long = 64 / bits as usize;
    let mask = (1u64 << bits) - 1;
    let mut values = Vec::with_capacity(entries);
    let mut clean = true;
    for _ in 0..entries.div_ceil(per_long) {
        let word = r.u64()?;
        let used = per_long.min(entries - values.len());
        values.extend((0..used).map(|i| ((word >> (i * bits as usize)) & mask) as u32));
        let used_bits = used * bits as usize;
        clean &= used_bits >= 64 || word >> used_bits == 0;
    }
    Ok((values, clean))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Blocks,
    Biomes,
}

/// `PalettedContainer.read`: the palette-driven values as global ids, and the bits byte.
fn read_container(r: &mut Reader, kind: Kind, rules: &Rules) -> Result<(Vec<u32>, u8)> {
    let (entries, registry) = match kind {
        Kind::Blocks => (4096, Some(rules.block_states)),
        Kind::Biomes => (64, rules.biomes),
    };
    let bits = r.u8()?;
    let global_bits = registry.map(ceillog2);
    // Strategy$1 / Strategy$2.getConfigurationForBitCount: the storage width the client allocates
    let (storage, linear) = match kind {
        Kind::Blocks => match bits {
            0 => (0, false),
            1..=4 => (4, true),
            5..=8 => (bits, true),
            _ => (global_bits.unwrap_or(bits), false),
        },
        Kind::Biomes => match bits {
            0 => (0, false),
            1..=3 => (bits, true),
            _ => (global_bits.unwrap_or(bits), false),
        },
    };
    if storage != bits {
        return Err(format!("{} bits written, the client allocates {storage}-bit storage", bits));
    }
    let id_ok = |id: u32| registry.is_none_or(|n| id < n);
    if bits == 0 {
        let id = r.var_int()?;
        return id_ok(id).then(|| (vec![id; entries], 0)).ok_or(format!("single value {id} outside the registry"));
    }
    let palette = if linear {
        let len = r.var_int()?;
        if len == 0 || len > 1 << bits {
            return Err(format!("palette of {len} entries at {bits} bits"));
        }
        let palette: Vec<u32> = (0..len).map(|_| r.var_int()).collect::<Result<_>>()?;
        if palette.iter().collect::<HashSet<_>>().len() != palette.len() || !palette.iter().all(|&id| id_ok(id)) {
            return Err(format!("palette {palette:?} has duplicates or ids outside the registry"));
        }
        Some(palette)
    } else {
        None
    };
    let (values, clean) = read_bit_storage(r, bits, entries)?;
    if !clean {
        return Err("non-zero padding bits in the storage longs".into());
    }
    let resolve = |v: u32| match &palette {
        Some(p) => p.get(v as usize).copied().ok_or(format!("index {v} past a palette of {}", p.len())),
        None => id_ok(v).then_some(v).ok_or(format!("global id {v} outside the registry")),
    };
    Ok((values.into_iter().map(resolve).collect::<Result<_>>()?, bits))
}

/// `LevelChunkSection.read`, with the two counts checked against the contents.
pub fn read_section(r: &mut Reader, rules: &Rules) -> Result<Section> {
    let non_empty = r.u16()?;
    let fluids = r.u16()?;
    let (blocks, block_bits) = read_container(r, Kind::Blocks, rules)?;
    let (biomes, biome_bits) = read_container(r, Kind::Biomes, rules)?;
    let solid = blocks.iter().filter(|&&s| !(rules.is_air)(s)).count();
    let wet = blocks.iter().filter(|&&s| (rules.has_fluid)(s)).count();
    if (solid, wet) != (non_empty as usize, fluids as usize) {
        return Err(format!("counts {non_empty}/{fluids} written, contents have {solid}/{wet}"));
    }
    Ok(Section { non_empty, fluids, blocks, biomes, block_bits, biome_bits })
}

pub fn read_sections(buf: &[u8], rules: &Rules) -> Result<Vec<Section>> {
    let mut r = Reader::new(buf);
    let mut out = Vec::new();
    while !r.is_empty() {
        out.push(read_section(&mut r, rules).map_err(|e| format!("section {}: {e}", out.len()))?);
    }
    Ok(out)
}
