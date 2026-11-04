//! Block changes between two versions of a column, as block update packets instead of a column resend.

use acacia_anvil::{
    column::JavaColumn,
    mapping::JavaState,
    section::{VOLUME, index},
};
use azalea_block::BlockState;
use azalea_core::position::{BlockPos, ChunkSectionBlockPos, ChunkSectionPos};
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_block_update::ClientboundBlockUpdate,
    c_section_blocks_update::{BlockStateWithPosition, ClientboundSectionBlocksUpdate},
};

/// Past this many changed blocks a column resend is the smaller packet.
const MAX_CHANGES: usize = 1024;

/// A changed block: section index in the column, position inside the section, new state.
pub struct Change {
    pub section: usize,
    pub at: [u8; 3],
    pub state: JavaState,
}

/// What differs between `old` and `new`, or `None` when a resend is the better answer (different shape or biomes, or
/// too much changed).
pub fn changes(old: &JavaColumn, new: &JavaColumn, bufs: &mut [Box<[JavaState; VOLUME]>; 2]) -> Option<Vec<Change>> {
    if old.min_section != new.min_section || old.sections.len() != new.sections.len() || old.biomes != new.biomes {
        return None;
    }
    let mut out = Vec::new();
    for (section, (a, b)) in old.sections.iter().zip(&new.sections).enumerate() {
        if a == b {
            continue;
        }
        a.copy_to(&mut bufs[0]);
        b.copy_to(&mut bufs[1]);
        for y in 0..16 {
            for z in 0..16 {
                for x in 0..16 {
                    let i = index(x, y, z);
                    if bufs[0][i] != bufs[1][i] {
                        out.push(Change { section, at: [x as u8, y as u8, z as u8], state: bufs[1][i] });
                    }
                }
            }
        }
        if out.len() > MAX_CHANGES {
            return None;
        }
    }
    Some(out)
}

/// The fixup edits (local x, y above the column's bottom, local z) that alter `col`.
pub fn edits_as_changes(col: &JavaColumn, edits: &[([usize; 3], JavaState)]) -> Vec<Change> {
    let min_y = col.min_y();
    let mut out: Vec<Change> = edits
        .iter()
        .filter(|&&([x, y, z], state)| col.block(x, min_y + y as i32, z) != state)
        .map(|&([x, y, z], state)| Change { section: y >> 4, at: [x as u8, (y & 15) as u8, z as u8], state })
        .collect();
    out.sort_by_key(|c| c.section);
    out
}

/// One block update for a single change, one section update per section otherwise.
pub fn packets(col: &JavaColumn, changes: &[Change]) -> Vec<ClientboundGamePacket> {
    let state = |c: &Change| BlockState::try_from(c.state as u32).ok();
    if let [only] = changes {
        let Some(block_state) = state(only) else { return Vec::new() };
        let [x, y, z] = only.at.map(i32::from);
        let pos = BlockPos::new(col.x * 16 + x, (col.min_section + only.section as i32) * 16 + y, col.z * 16 + z);
        return vec![ClientboundGamePacket::BlockUpdate(ClientboundBlockUpdate { pos, block_state })];
    }
    changes
        .chunk_by(|a, b| a.section == b.section)
        .map(|group| {
            let section_pos = ChunkSectionPos::new(col.x, col.min_section + group[0].section as i32, col.z);
            let states = group
                .iter()
                .filter_map(|c| {
                    let [x, y, z] = c.at;
                    Some(BlockStateWithPosition { pos: ChunkSectionBlockPos { x, y, z }, state: state(c)? })
                })
                .collect();
            ClientboundGamePacket::SectionBlocksUpdate(ClientboundSectionBlocksUpdate { section_pos, states })
        })
        .collect()
}
