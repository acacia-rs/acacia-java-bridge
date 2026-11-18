//! The heightmaps the Java client syncs, computed from the converted column.

use acacia_anvil::{
    column::JavaColumn,
    mapping::AIR,
    props::{self, PropsTable},
};
use acacia_java_proto::{server::play::chunks::heightmap::{CLIENT_KINDS, Heightmap}, types::HeightmapKind};

/// (kind, flags wanted, flags excluded) as acacia-anvil's region writer defines them, in [`CLIENT_KINDS`] order.
const KINDS: [(HeightmapKind, u8, u8); 3] = [
    (CLIENT_KINDS[0], props::NON_AIR, 0),
    (CLIENT_KINDS[1], props::BLOCKS_MOTION | props::FLUID, 0),
    (CLIENT_KINDS[2], props::BLOCKS_MOTION | props::FLUID, props::LEAVES),
];

/// Per column (index `z * 16 + x`) one above the highest matching block, from the world bottom.
pub fn heightmaps(col: &JavaColumn, props: &PropsTable) -> Vec<Heightmap> {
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
    KINDS.iter().zip(&heights).map(|(&(kind, ..), h)| Heightmap::from_heights(kind, h, col.height() as u32)).collect()
}

#[cfg(test)]
mod tests {
    use acacia_java_proto::server::play::chunks::heightmap::bits_for;

    /// The bridge's own width rule before acacia's: the bit length of the height.
    #[test]
    fn acacia_widths_agree_with_the_old_rule() {
        for height in [16u32, 256, 384, 128] {
            assert_eq!(bits_for(height), u32::BITS - height.leading_zeros(), "height {height}");
        }
    }
}
