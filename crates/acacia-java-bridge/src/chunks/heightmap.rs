//! The heightmaps the Java client syncs, computed from the converted column.

use acacia_anvil::{
    column::JavaColumn,
    mapping::AIR,
    props::{self, PropsTable},
};
use azalea_core::heightmap_kind::HeightmapKind;

/// (kind, flags wanted, flags excluded) as acacia-anvil's region writer defines them. Only the `Usage.CLIENT`
/// types: vanilla's `ClientboundLevelChunkPacketData` filters on `sendToClient`, so OCEAN_FLOOR is not sent.
const KINDS: [(HeightmapKind, u8, u8); 3] = [
    (HeightmapKind::WorldSurface, props::NON_AIR, 0),
    (HeightmapKind::MotionBlocking, props::BLOCKS_MOTION | props::FLUID, 0),
    (HeightmapKind::MotionBlockingNoLeaves, props::BLOCKS_MOTION | props::FLUID, props::LEAVES),
];

/// Per column (index `z * 16 + x`) one above the highest matching block, from the world bottom.
pub fn heightmaps(col: &JavaColumn, props: &PropsTable) -> Vec<(HeightmapKind, Box<[u64]>)> {
    let min_y = col.min_y();
    let top = col.sections.iter().rposition(|b| b.uniform() != Some(AIR)).map_or(min_y, |t| min_y + (t as i32 + 1) * 16);
    let mut heights = [[0u16; 256]; KINDS.len()];
    for z in 0..16 {
        for x in 0..16 {
            let mut open = (1u8 << KINDS.len()) - 1;
            for y in (min_y..top).rev() {
                let flags = props.get(col.block(x, y, z)).flags;
                for (k, &(_, want, exclude)) in KINDS.iter().enumerate() {
                    if open >> k & 1 == 1 && flags & want != 0 && flags & exclude == 0 {
                        heights[k][z * 16 + x] = (y - min_y + 1) as u16;
                        open &= !(1 << k);
                    }
                }
                if open == 0 {
                    break;
                }
            }
        }
    }
    let bits = u32::BITS - (col.height() as u32).leading_zeros();
    KINDS.iter().zip(&heights).map(|(&(kind, ..), h)| (kind, pack(h, bits))).collect()
}

/// Entries never straddle two longs.
fn pack(values: &[u16], bits: u32) -> Box<[u64]> {
    let per_long = (64 / bits) as usize;
    values
        .chunks(per_long)
        .map(|chunk| chunk.iter().enumerate().fold(0u64, |w, (i, &v)| w | (v as u64) << (i as u32 * bits)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::pack;

    #[test]
    fn packs_nine_bit_entries_seven_to_a_long() {
        let longs = pack(&[1, 2, 3, 4, 5, 6, 7, 8], 9);
        assert_eq!(longs.len(), 2);
        assert_eq!(longs[0], 1 | 2 << 9 | 3 << 18 | 4 << 27 | 5 << 36 | 6 << 45 | 7 << 54);
        assert_eq!(longs[1], 8);
    }
}
