//! The rest of `level_chunk_with_light` and `light_update`, read the way vanilla's codecs do
//! (`ClientboundLevelChunkPacketData`, `ClientboundLightUpdatePacketData`); see [`super::check`].

use super::check::{Reader, Result, Rules, Section, ceillog2, read_bit_storage, read_sections};

/// `Heightmap.Types` wire ids (ordinals) the vanilla server sends: those with `Usage.CLIENT`.
pub const CLIENT_HEIGHTMAPS: [u32; 3] = [1, 4, 5];

pub struct Light {
    pub sky: Vec<(usize, Vec<u8>)>,
    pub block: Vec<(usize, Vec<u8>)>,
    pub sky_empty: Vec<usize>,
    pub block_empty: Vec<usize>,
}

pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub sections: Vec<Section>,
    /// (wire type id, 256 values indexed `z * 16 + x`).
    pub heightmaps: Vec<(u32, Vec<u32>)>,
    pub block_entities: usize,
    pub light: Light,
}

/// A packet body (after the packet id) of `level_chunk_with_light`.
pub fn read_chunk(body: &[u8], rules: &Rules) -> Result<Chunk> {
    let mut r = Reader::new(body);
    let (x, z) = (r.i32()?, r.i32()?);
    let maps = r.var_int()?;
    let raw_maps: Vec<(u32, Vec<u64>)> = (0..maps)
        .map(|_| {
            let kind = r.var_int()?;
            let longs = r.var_int()?;
            Ok((kind, (0..longs).map(|_| r.u64()).collect::<Result<_>>()?))
        })
        .collect::<Result<_>>()?;
    let len = r.var_int()? as usize;
    let sections = read_sections(r.take(len)?, rules)?;
    let height = sections.len() as u32 * 16;
    let heightmaps = raw_maps.iter().map(|(kind, longs)| Ok((*kind, heightmap(longs, height)?))).collect::<Result<_>>()?;
    let block_entities = r.var_int()? as usize;
    for _ in 0..block_entities {
        r.take(1)?;
        r.u16()?;
        r.var_int()?;
        skip_network_nbt(&mut r)?;
    }
    let light = read_light(&mut r, sections.len() + 2)?;
    if !r.is_empty() {
        return Err("bytes left after the light data".into());
    }
    Ok(Chunk { x, z, sections, heightmaps, block_entities, light })
}

/// A packet body of `light_update` (`x`, `z`, light data).
pub fn read_light_update(body: &[u8], sections: usize) -> Result<Light> {
    let mut r = Reader::new(body);
    r.var_int()?;
    r.var_int()?;
    let light = read_light(&mut r, sections + 2)?;
    r.is_empty().then_some(light).ok_or_else(|| "bytes left after the light data".into())
}

/// `Heightmap`'s raw data: `ceillog2(height + 1)` bits per column, 256 columns.
fn heightmap(longs: &[u64], height: u32) -> Result<Vec<u32>> {
    let bits = ceillog2(height + 1);
    let mut bytes = Vec::new();
    longs.iter().for_each(|l| bytes.extend(l.to_be_bytes()));
    let (values, clean) = read_bit_storage(&mut Reader::new(&bytes), bits, 256)?;
    let expected = 256usize.div_ceil(64 / bits as usize);
    if longs.len() != expected || !clean || values.iter().any(|&v| v > height) {
        return Err(format!("heightmap of {} longs, expected {expected} at {bits} bits, or values past {height}", longs.len()));
    }
    Ok(values)
}

/// `BitSet.valueOf(toByteArray())`, which vanilla writes without trailing zero bytes.
fn read_bitset(r: &mut Reader, limit: usize) -> Result<Vec<usize>> {
    let len = r.var_int()? as usize;
    let bytes = r.take(len)?;
    if bytes.last() == Some(&0) {
        return Err("bit set with a trailing zero byte".into());
    }
    let bits: Vec<usize> = (0..len * 8).filter(|&i| bytes[i / 8] >> (i % 8) & 1 == 1).collect();
    match bits.last() {
        Some(&last) if last >= limit => Err(format!("light bit {last} past {limit} sections")),
        _ => Ok(bits),
    }
}

fn read_arrays(r: &mut Reader, set: &[usize]) -> Result<Vec<(usize, Vec<u8>)>> {
    let count = r.var_int()? as usize;
    if count != set.len() {
        return Err(format!("{count} light arrays for {} set bits", set.len()));
    }
    set.iter()
        .map(|&bit| {
            let len = r.var_int()?;
            (len == 2048).then(|| r.take(2048).map(|d| (bit, d.to_vec()))).unwrap_or_else(|| Err(format!("light array of {len} bytes")))
        })
        .collect()
}

fn read_light(r: &mut Reader, slots: usize) -> Result<Light> {
    let (sky_set, block_set) = (read_bitset(r, slots)?, read_bitset(r, slots)?);
    let (sky_empty, block_empty) = (read_bitset(r, slots)?, read_bitset(r, slots)?);
    let (sky, block) = (read_arrays(r, &sky_set)?, read_arrays(r, &block_set)?);
    for (set, empty) in [(&sky_set, &sky_empty), (&block_set, &block_empty)] {
        if set.iter().any(|b| empty.contains(b)) {
            return Err("a section is both set and empty".into());
        }
    }
    Ok(Light { sky, block, sky_empty, block_empty })
}

/// A nameless network compound, or the single 0 byte of an absent one.
fn skip_network_nbt(r: &mut Reader) -> Result<()> {
    match r.u8()? {
        0 => Ok(()),
        kind => skip_payload(r, kind),
    }
}

fn skip_payload(r: &mut Reader, kind: u8) -> Result<()> {
    match kind {
        1 => drop(r.take(1)?),
        2 => drop(r.take(2)?),
        3 | 5 => drop(r.take(4)?),
        4 | 6 => drop(r.take(8)?),
        7 | 11 | 12 => {
            let n = r.i32()? as usize;
            r.take(n * [1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 4, 8][kind as usize])?;
        }
        8 => {
            let n = r.u16()? as usize;
            r.take(n)?;
        }
        9 => {
            let inner = r.u8()?;
            for _ in 0..r.i32()? {
                skip_payload(r, inner)?;
            }
        }
        10 => loop {
            let inner = r.u8()?;
            if inner == 0 {
                break;
            }
            let n = r.u16()? as usize;
            r.take(n)?;
            skip_payload(r, inner)?;
        },
        _ => return Err(format!("NBT tag type {kind}")),
    }
    Ok(())
}
