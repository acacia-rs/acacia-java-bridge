use std::collections::{HashMap, HashSet};

use acacia_anvil::{
    column::JavaColumn,
    fixup::Fixups,
    light::{Lighter, Neighbourhood},
    mapping::{self, JavaState},
    props::PropsTable,
    section::VOLUME,
};
use azalea_core::position::ChunkPos;
use azalea_protocol::packets::game::{
    ClientboundGamePacket, c_chunk_batch_finished::ClientboundChunkBatchFinished,
    c_chunk_batch_start::ClientboundChunkBatchStart, c_forget_level_chunk::ClientboundForgetLevelChunk,
};

use super::{Batch, Pos, Update, encode::Encoder};
use crate::java::recorded::Registries;

const BIOMES: &str = "minecraft:worldgen/biome";

/// Holds the client's view of the world. A column is (re)sent whenever it or a neighbour changes, since
/// fixups and light read the 3×3 around it.
pub struct Worker {
    props: PropsTable,
    fixups: Fixups,
    lighter: Lighter,
    buf: Box<[JavaState; VOLUME]>,
    columns: HashMap<Pos, JavaColumn>,
    encoder: Encoder,
    /// Network biome id by acacia-anvil biome index.
    biome_ids: Vec<u32>,
    plains: u32,
}

impl Worker {
    pub fn new(registries: &Registries) -> anyhow::Result<Self> {
        let plains = registries.id(BIOMES, "minecraft:plains")?;
        let mut biome_ids = Vec::new();
        for (name, id) in registries.entries(BIOMES) {
            if let Some(i) = mapping::biomes().index(name) {
                let i = i as usize;
                biome_ids.resize(biome_ids.len().max(i + 1), plains);
                biome_ids[i] = id;
            }
        }
        Ok(Self {
            props: PropsTable::new(),
            fixups: Fixups::new(),
            lighter: Lighter::default(),
            buf: Box::new([0; VOLUME]),
            columns: HashMap::new(),
            encoder: Encoder::new(registries.entries(BIOMES).count()),
            biome_ids,
            plains,
        })
    }

    pub fn apply(&mut self, batch: Batch) -> Vec<ClientboundGamePacket> {
        let started = std::time::Instant::now();
        let mut out = Vec::new();
        let mut resend = HashSet::new();
        for update in batch.updates {
            match update {
                // follows a Java respawn, whose new level already holds no chunks; forgetting them anyway queues
                // light clears on the client that can land after the resent columns' light (black ground)
                Update::Reset => {
                    self.columns.clear();
                    resend.clear();
                }
                Update::Column(pos, Some(col)) => {
                    self.columns.insert(pos, col);
                    resend.extend(around(pos).filter(|p| self.columns.contains_key(p)));
                }
                Update::Column(pos, None) => {
                    if self.columns.remove(&pos).is_some() {
                        out.push(forget(pos));
                    }
                }
            }
        }
        resend.retain(|p| self.columns.contains_key(p));
        if resend.is_empty() {
            return out;
        }

        out.push(ClientboundGamePacket::ChunkBatchStart(ClientboundChunkBatchStart));
        let batch_size = resend.len() as u32;
        for pos in resend {
            // in place, as acacia-anvil's store does: fixups derive states from neighbours, so reapplying is harmless
            let mut edits = self.fixups.edits(&neighbourhood(&self.columns, pos), &self.props);
            self.columns.get_mut(&pos).unwrap().apply_edits(&mut edits, &mut self.buf);
            let light = self.lighter.light(&neighbourhood(&self.columns, pos), &self.props, batch.has_sky);
            let biome_id = |i: u16| self.biome_ids.get(i as usize).copied().unwrap_or(self.plains);
            let packet = self.encoder.packet(&self.columns[&pos], &light, batch.has_sky, biome_id);
            out.push(ClientboundGamePacket::LevelChunkWithLight(packet));
        }
        tracing::debug!(sent = batch_size, ms = started.elapsed().as_millis() as u64, "chunk batch");
        out.push(ClientboundGamePacket::ChunkBatchFinished(ClientboundChunkBatchFinished { batch_size }));
        out
    }
}

fn neighbourhood(columns: &HashMap<Pos, JavaColumn>, pos: Pos) -> Neighbourhood<'_> {
    let mut cols = [None; 9];
    for (i, p) in around(pos).enumerate() {
        cols[i] = columns.get(&p);
    }
    Neighbourhood { cols }
}

/// The 3×3 around `pos`, row by row in z (the order `Neighbourhood` expects).
fn around((x, z): Pos) -> impl Iterator<Item = Pos> {
    (-1..=1).flat_map(move |dz| (-1..=1).map(move |dx| (x + dx, z + dz)))
}

fn forget((x, z): Pos) -> ClientboundGamePacket {
    ClientboundGamePacket::ForgetLevelChunk(ClientboundForgetLevelChunk { pos: ChunkPos::new(x, z) })
}
