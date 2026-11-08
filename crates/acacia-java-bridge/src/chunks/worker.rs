use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

use acacia_anvil::{
    column::JavaColumn,
    fixup::Fixups,
    light::{Lighter, Neighbourhood},
    mapping::{self, JavaState},
    props::PropsTable,
    section::VOLUME,
};
use azalea_core::position::{BlockPos, ChunkPos};
use azalea_protocol::{
    packets::game::{
        ClientboundGamePacket, c_chunk_batch_finished::ClientboundChunkBatchFinished,
        c_chunk_batch_start::ClientboundChunkBatchStart, c_forget_level_chunk::ClientboundForgetLevelChunk,
        c_light_update::ClientboundLightUpdate,
    },
    simdnbt::owned::{BaseNbt, Nbt},
};

use super::{
    Batch, Converted, Pos, Update, blockentity::JavaBlockEntity, diff, distance, encode::Encoder, in_range, light::{self, LightHash},
};
use crate::java::recorded::Registries;

const BIOMES: &str = "minecraft:worldgen/biome";

/// A column as the client has it.
struct Held {
    col: JavaColumn,
    entities: Vec<JavaBlockEntity>,
    light: Vec<LightHash>,
}

/// Holds the client's view of the world. A changed column is sent whole only when it is new or changed a lot;
/// otherwise its block changes go out as block updates, and the light of it and its neighbours (which fixups and
/// light read) as light updates for the sections that differ.
pub struct Worker {
    props: PropsTable,
    fixups: Fixups,
    lighter: Lighter,
    bufs: [Box<[JavaState; VOLUME]>; 2],
    columns: HashMap<Pos, Held>,
    encoder: Encoder,
    /// Network biome id by acacia-anvil biome index.
    biome_ids: Vec<u32>,
    plains: u32,
    /// `JAVA_BRIDGE_RESEND_3X3=1`: the old behaviour (a change resends its 3×3), to measure against.
    resend_3x3: bool,
}

/// What changed this batch, by column: the column as the client had it, if it had one.
type Changed = HashMap<Pos, Option<Held>>;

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
            bufs: [Box::new([0; VOLUME]), Box::new([0; VOLUME])],
            columns: HashMap::new(),
            encoder: Encoder::new(registries.entries(BIOMES).count()),
            biome_ids,
            plains,
            resend_3x3: std::env::var_os("JAVA_BRIDGE_RESEND_3X3").is_some(),
        })
    }

    /// Hands packets to `send` as soon as they exist: block changes go out before the slower lighting.
    pub fn apply(&mut self, batch: Batch, send: &mut impl FnMut(ClientboundGamePacket)) {
        let started = Instant::now();
        let mut changed = Changed::new();
        for update in batch.updates {
            match update {
                // follows a Java respawn, whose new level already holds no chunks; forgetting them anyway queues
                // light clears on the client that can land after the resent columns' light (black ground)
                Update::Reset => {
                    self.columns.clear();
                    changed.clear();
                }
                Update::Column(pos, Some(Converted { col, entities })) => {
                    let old = self.columns.insert(pos, Held { col, entities, light: Vec::new() });
                    changed.entry(pos).or_insert(old);
                }
                Update::Column(pos, None) => {
                    changed.remove(&pos);
                    if self.columns.remove(&pos).is_some() {
                        send(forget(pos));
                    }
                }
            }
        }
        self.columns.retain(|&p, _| in_range(p, batch.center));
        changed.retain(|p, _| self.columns.contains_key(p));
        for (pos, old) in &changed {
            if let (Some(old), Some(held)) = (old, self.columns.get_mut(pos)) {
                held.light = old.light.clone();
            }
        }
        let affected: HashSet<Pos> =
            changed.keys().flat_map(|&p| around(p)).filter(|p| self.columns.contains_key(p)).collect();
        let mut full = self.send_block_changes(&affected, &changed, send);
        if self.resend_3x3 {
            full = affected.iter().copied().collect();
        }
        full.sort_unstable_by_key(|&p| (distance(p, batch.center), p));
        let lit = self.send_light(&affected, &full, batch.has_sky, send);
        self.send_columns(&full, batch.has_sky, send);
        tracing::debug!(
            columns = changed.len(),
            full = full.len(),
            light_updates = lit,
            ms = started.elapsed().as_millis() as u64,
            "chunk batch"
        );
    }

    /// Applies fixups across `affected` and sends what changed in each column; returns the columns that need resending.
    fn send_block_changes(
        &mut self,
        affected: &HashSet<Pos>,
        changed: &Changed,
        send: &mut impl FnMut(ClientboundGamePacket),
    ) -> Vec<Pos> {
        let mut full = Vec::new();
        for &pos in affected {
            // in place, as acacia-anvil's store does: fixups derive states from neighbours, so reapplying is harmless
            let mut edits = self.fixups.edits(&neighbourhood(&self.columns, pos), &self.props);
            let held = self.columns.get_mut(&pos).unwrap();
            let edited = changed.get(&pos).is_none().then(|| diff::edits_as_changes(&held.col, &edits));
            held.col.apply_edits(&mut edits, &mut self.bufs[0]);
            let changes = match (changed.get(&pos), edited) {
                (_, Some(edited)) => edited,
                (Some(Some(old)), None) => match diff::changes(&old.col, &held.col, &mut self.bufs) {
                    Some(changes) => changes,
                    None => {
                        full.push(pos);
                        continue;
                    }
                },
                _ => {
                    full.push(pos);
                    continue;
                }
            };
            for packet in diff::packets(&held.col, &changes) {
                send(packet);
            }
            if let Some(Some(old)) = changed.get(&pos) {
                for be in held.entities.iter().filter(|be| !old.entities.contains(be)) {
                    send(block_entity(be));
                }
            }
        }
        full
    }

    /// Light updates for the sections of columns the client already has whose light differs; returns their count.
    fn send_light(
        &mut self,
        affected: &HashSet<Pos>,
        full: &[Pos],
        has_sky: bool,
        send: &mut impl FnMut(ClientboundGamePacket),
    ) -> usize {
        let mut sent = 0;
        for &pos in affected.iter().filter(|p| !full.contains(p)) {
            let lit = self.lighter.light(&neighbourhood(&self.columns, pos), &self.props, has_sky);
            let hashes = light::hashes(&lit);
            let held = self.columns.get_mut(&pos).unwrap();
            let differs: Vec<bool> = (0..hashes.len()).map(|i| held.light.get(i) != Some(&hashes[i])).collect();
            held.light = hashes;
            if differs.contains(&true) {
                let light_data = light::light_data(&lit, has_sky, Some(&differs));
                send(ClientboundGamePacket::LightUpdate(ClientboundLightUpdate { x: pos.0, z: pos.1, light_data }));
                sent += 1;
            }
        }
        sent
    }

    fn send_columns(&mut self, full: &[Pos], has_sky: bool, send: &mut impl FnMut(ClientboundGamePacket)) {
        if full.is_empty() {
            return;
        }
        send(ClientboundGamePacket::ChunkBatchStart(ClientboundChunkBatchStart));
        for &pos in full {
            let lit = self.lighter.light(&neighbourhood(&self.columns, pos), &self.props, has_sky);
            let biome_id = |i: u16| self.biome_ids.get(i as usize).copied().unwrap_or(self.plains);
            let held = self.columns.get_mut(&pos).unwrap();
            held.light = light::hashes(&lit);
            let packet = self.encoder.packet(&held.col, &held.entities, &lit, &self.props, has_sky, biome_id);
            send(ClientboundGamePacket::LevelChunkWithLight(packet));
        }
        send(ClientboundGamePacket::ChunkBatchFinished(ClientboundChunkBatchFinished { batch_size: full.len() as u32 }));
    }
}

fn block_entity(be: &JavaBlockEntity) -> ClientboundGamePacket {
    let [x, y, z] = be.pos;
    ClientboundGamePacket::BlockEntityData(azalea_protocol::packets::game::c_block_entity_data::ClientboundBlockEntityData {
        pos: BlockPos::new(x, y, z),
        block_entity_type: be.kind,
        tag: Nbt::Some(BaseNbt::new("", be.tag.clone())),
    })
}

fn neighbourhood(columns: &HashMap<Pos, Held>, pos: Pos) -> Neighbourhood<'_> {
    let mut cols = [None; 9];
    for (i, p) in around(pos).enumerate() {
        cols[i] = columns.get(&p).map(|h| &h.col);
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
