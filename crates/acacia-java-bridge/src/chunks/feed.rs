use std::{
    collections::HashSet,
    sync::{
        Arc,
        mpsc::{Receiver, Sender},
    },
};

use acacia_anvil::{
    blockentity as anvil_blockentity,
    column::{Converter, Scratch},
    dimension::java_dimension,
    mapping::JavaState,
    section::VOLUME,
};
use acacia_bot::Bot;
use acacia_world::{ChunkChange, World};

use super::{Batch, Converted, Epoch, Pos, Update, blockentity, skull, watch::Watch};

/// Columns converted per poll: conversion runs on the play loop, which must keep ticking the bot.
const MAX_COLUMNS_PER_POLL: usize = 4;

/// Watches the bot's world and hands changed columns, converted to Java states, to the worker.
pub struct ChunkFeed {
    world: Option<(Arc<World>, Receiver<ChunkChange>, Converter)>,
    scratch: Scratch,
    buf: Box<[JavaState; VOLUME]>,
    dirty: HashSet<Pos>,
    watch: Watch,
    batches: Sender<Batch>,
    epoch: Epoch,
}

impl ChunkFeed {
    pub(super) fn new(batches: Sender<Batch>, epoch: Epoch) -> Self {
        Self {
            world: None,
            scratch: Scratch::default(),
            buf: Box::new([0; VOLUME]),
            dirty: HashSet::new(),
            watch: Watch::default(),
            batches,
            epoch,
        }
    }

    /// Sends every chunk again on the next poll (the client's level was replaced). `respawn` sends the `Respawn`:
    /// it runs under the epoch lock, so nothing built for the old level is sent after it.
    pub fn resend(&mut self, respawn: impl FnOnce()) {
        let mut epoch = self.epoch.lock().unwrap();
        respawn();
        *epoch += 1;
        self.world = None;
    }

    pub fn poll(&mut self, bot: &Bot) {
        let Some(world) = bot.world().and_then(|w| w.view()).map(|v| v.world().clone()) else { return };
        let mut updates = Vec::new();
        if self.world.as_ref().is_none_or(|(w, ..)| !Arc::ptr_eq(w, &world)) {
            updates.push(Update::Reset);
            self.dirty = world.chunk_positions().into_iter().collect();
            self.watch = Watch::default();
            let changes = world.subscribe();
            let converter = Converter::new(world.registry());
            self.world = Some((world, changes, converter));
        }
        let (world, changes, converter) = self.world.as_mut().unwrap();
        for change in changes.try_iter() {
            self.dirty.insert(match change {
                ChunkChange::Column { x, z } | ChunkChange::Section { x, z, .. } => (x, z),
                ChunkChange::Block { x, z, .. } => (x >> 4, z >> 4),
            });
        }
        self.dirty.extend(self.watch.changed(bot));

        let batch: Vec<Pos> = self.dirty.iter().copied().take(MAX_COLUMNS_PER_POLL).collect();
        for pos in batch {
            self.dirty.remove(&pos);
            let col = world.get(pos.0, pos.1).and_then(|c| {
                let c = c.read();
                let complete = (0..c.section_count()).all(|i| c.section_known(i));
                (complete && !converter.is_filler(&c, &mut self.scratch)).then(|| converter.convert(&c, &mut self.scratch))
            });
            let converted = col.map(|mut col| {
                let bes: Vec<_> =
                    bot.state().block_entities.iter().filter(|(p, _)| (p[0] >> 4, p[2] >> 4) == pos).map(|(p, n)| (*p, &n.value)).collect();
                anvil_blockentity::apply(&mut col, bes.iter().copied(), world.registry(), &converter.map, &mut self.buf);
                skull::retype(&mut col, bes.iter().copied(), &mut self.buf);
                let entities = blockentity::convert(&col, bes);
                Converted { col, entities }
            });
            updates.push(Update::Column(pos, converted));
        }
        if !updates.is_empty() {
            let has_sky = java_dimension(world.dimension()).has_sky;
            // the worker only stops with the bridge
            let _ = self.batches.send(Batch { updates, has_sky, epoch: *self.epoch.lock().unwrap() });
        }
    }
}
