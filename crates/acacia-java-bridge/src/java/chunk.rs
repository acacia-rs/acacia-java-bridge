use std::sync::Arc;

use azalea_buf::AzBufVar;
use azalea_protocol::packets::game::c_level_chunk_with_light::{
    ClientboundLevelChunkPacketData, ClientboundLevelChunkWithLight,
};

/// Overworld height 384 / 16. TODO: read from the dimension type once other dimensions are bridged.
pub const SECTIONS: usize = 24;

/// An all-air column with one biome; single-value paletted containers carry no data array.
pub fn empty(x: i32, z: i32, biome: u32) -> ClientboundLevelChunkWithLight {
    let mut buffer = Vec::new();
    for _ in 0..SECTIONS {
        buffer.extend([0, 0, 0, 0]);
        buffer.push(0);
        0u32.azalea_write_var(&mut buffer).unwrap();
        buffer.push(0);
        biome.azalea_write_var(&mut buffer).unwrap();
    }
    ClientboundLevelChunkWithLight {
        x,
        z,
        chunk_data: ClientboundLevelChunkPacketData {
            heightmaps: Vec::new(),
            buffer: Arc::new(buffer.into_boxed_slice()),
            block_entities: Vec::new(),
        },
        light_data: Default::default(),
    }
}
