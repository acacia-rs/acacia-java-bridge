use std::{
    collections::HashSet,
    sync::{
        Arc,
        atomic::Ordering,
        mpsc::{Receiver, Sender},
    },
};

use acacia_anvil::{
    blockentity,
    column::{Converter, Scratch},
    dimension::java_dimension,
    mapping::JavaState,
    section::VOLUME,
};
use acacia_bot::Bot;
use acacia_world::{ChunkChange, World};
use azalea_block::BlockState;
use azalea_core::position::BlockPos;
use azalea_protocol::packets::game::{ClientboundGamePacket, c_block_update::ClientboundBlockUpdate};

use super::{Batch, Epoch, Pos, Update};
use crate::java::io::Outbox;

/// Columns converted per poll: conversion runs on the play loop, which must keep ticking the bot.
const MAX_COLUMNS_PER_POLL: usize = 4;

/// Watches the bot's world and hands changed columns, converted to Java states, to the worker.
pub struct ChunkFeed {
    world: Option<(Arc<World>, Receiver<ChunkChange>, Converter)>,
    scratch: Scratch,
    buf: Box<[JavaState; VOLUME]>,
    dirty: HashSet<Pos>,
    batches: Sender<Batch>,
    outbox: Outbox,
    epoch: Epoch,
}

impl ChunkFeed {
    pub(super) fn new(batches: Sender<Batch>, outbox: Outbox, epoch: Epoch) -> Self {
        Self { world: None, scratch: Scratch::default(), buf: Box::new([0; VOLUME]), dirty: HashSet::new(), batches, outbox, epoch }
    }

    /// Sends every chunk again on the next poll (the client's level was replaced).
    pub fn resend(&mut self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        self.world = None;
    }

    pub fn poll(&mut self, bot: &Bot) {
        let Some(world) = bot.world().and_then(|w| w.view()).map(|v| v.world().clone()) else { return };
        let mut updates = Vec::new();
        if self.world.as_ref().is_none_or(|(w, ..)| !Arc::ptr_eq(w, &world)) {
            updates.push(Update::Reset);
            self.dirty = world.chunk_positions().into_iter().collect();
            let changes = world.subscribe();
            let converter = Converter::new(world.registry());
            self.world = Some((world, changes, converter));
        }
        let (world, changes, converter) = self.world.as_mut().unwrap();
        for change in changes.try_iter() {
            self.dirty.insert(match change {
                ChunkChange::Column { x, z } | ChunkChange::Section { x, z, .. } => (x, z),
                ChunkChange::Block { x, y, z } => {
                    if let Some(packet) = block_update(world, converter, x, y, z) {
                        let _ = self.outbox.send(packet);
                    }
                    (x >> 4, z >> 4)
                }
            });
        }

        let batch: Vec<Pos> = self.dirty.iter().copied().take(MAX_COLUMNS_PER_POLL).collect();
        for pos in batch {
            self.dirty.remove(&pos);
            let col = world.get(pos.0, pos.1).and_then(|c| {
                let c = c.read();
                let complete = (0..c.section_count()).all(|i| c.section_known(i));
                (complete && !converter.is_filler(&c, &mut self.scratch)).then(|| converter.convert(&c, &mut self.scratch))
            });
            let col = col.map(|mut col| {
                let bes = bot.state().block_entities.iter().filter(|(p, _)| (p[0] >> 4, p[2] >> 4) == pos);
                blockentity::apply(&mut col, bes.map(|(p, n)| (*p, &n.value)), world.registry(), &converter.map, &mut self.buf);
                col
            });
            updates.push(Update::Column(pos, col));
        }
        if !updates.is_empty() {
            let has_sky = java_dimension(world.dimension()).has_sky;
            // the worker only stops with the bridge
            let _ = self.batches.send(Batch { updates, has_sky, epoch: self.epoch.load(Ordering::SeqCst) });
        }
    }
}

/// The changed block at once, mapped alone: the column resend that follows adds fixups, waterlogging and light.
fn block_update(world: &World, converter: &Converter, x: i32, y: i32, z: i32) -> Option<ClientboundGamePacket> {
    let block = world.get(x >> 4, z >> 4)?.read().block(x, y, z);
    let block_state = BlockState::try_from(converter.map.java(block) as u32).ok()?;
    tracing::debug!(x, y, z, ?block_state, "block update");
    Some(ClientboundGamePacket::BlockUpdate(ClientboundBlockUpdate { pos: BlockPos::new(x, y, z), block_state }))
}
