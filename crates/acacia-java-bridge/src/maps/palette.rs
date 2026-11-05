//! Bedrock map pixels (RGBA) → Java map colour ids (`base << 2 | shade`). Java maps are palette indexed: 61 base
//! colours (`data/map_colors.tsv`, from `tools/gen-status.py`) in four brightnesses, `MapColor.Brightness`.

use std::{collections::HashMap, sync::LazyLock};

/// `MapColor.Brightness` modifiers by shade id (low, normal, high, lowest).
const SHADES: [u32; 4] = [180, 220, 255, 135];

/// Every opaque palette entry: its colour and its id byte. Ids 0..=3 (base colour NONE) are transparent.
static PALETTE: LazyLock<Vec<([u8; 3], u8)>> = LazyLock::new(|| {
    let mut entries = Vec::new();
    for line in include_str!("../../data/map_colors.tsv").lines() {
        let Some((id, rgb)) = line.split_once('\t') else { continue };
        let (Ok(base), Ok(rgb)) = (id.parse::<u8>(), rgb.parse::<u32>()) else { continue };
        if base == 0 {
            continue;
        }
        for (shade, modifier) in SHADES.iter().enumerate() {
            let scaled = |shift: u32| ((rgb >> shift & 0xFF) * modifier / 255) as u8;
            entries.push(([scaled(16), scaled(8), scaled(0)], base << 2 | shade as u8));
        }
    }
    entries
});

/// The id of the palette colour nearest to `rgb` (squared distance in RGB; an exact match wins).
pub fn nearest(rgb: [u8; 3]) -> u8 {
    let distance = |c: &[u8; 3]| c.iter().zip(rgb).map(|(a, b)| (i32::from(*a) - i32::from(b)).pow(2)).sum::<i32>();
    PALETTE.iter().min_by_key(|(c, _)| distance(c)).map_or(0, |&(_, id)| id)
}

/// RGBA (row-major, transparent = not explored) → Java colour ids.
pub fn quantize(rgba: &[u8]) -> Vec<u8> {
    let mut cache: HashMap<[u8; 3], u8> = HashMap::new();
    rgba.chunks_exact(4)
        .map(|p| if p[3] == 0 { 0 } else { *cache.entry([p[0], p[1], p[2]]).or_insert_with(|| nearest([p[0], p[1], p[2]])) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Grass is base 1 (8368696 = 0x7FB238); its high shade is the colour itself.
    #[test]
    fn exact_colours_round_trip() {
        assert_eq!(nearest([0x7F, 0xB2, 0x38]), 1 << 2 | 2);
        assert_eq!(nearest([67, 94, 29]), 1 << 2 | 3);
    }

    #[test]
    fn unexplored_pixels_stay_transparent() {
        assert_eq!(quantize(&[10, 20, 30, 0, 0x7F, 0xB2, 0x38, 255]), [0, 1 << 2 | 2]);
    }

    #[test]
    fn the_palette_has_four_shades_of_each_base() {
        assert_eq!(PALETTE.len(), 61 * 4);
    }
}
