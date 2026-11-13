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

use super::{Batch, Converted, Epoch, Pos, Update, blockentity, distance, in_range, skull, watch::Watch};

/// Columns converted per poll: conversion runs on the play loop, which must keep ticking the bot.
const MAX_COLUMNS_PER_POLL: usize = 4;

/// Watches the bot's world and hands changed columns, converted to Java states, to the worker.
pub struct ChunkFeed {
    world: Option<(Arc<World>, Receiver<ChunkChange>, Converter)>,
    scratch: Scratch,
    buf: Box<[JavaState; VOLUME]>,
    dirty: HashSet<Pos>,
    /// Columns the client holds, as far as sent: the ones a far teleport pushed out of its range come back as dirty.
    sent: HashSet<Pos>,
    center: Option<Pos>,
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
            sent: HashSet::new(),
            center: None,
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
        let Some(world) = bot.bedrock().and_then(|b| b.world()).and_then(|w| w.view()).map(|v| v.world().clone()) else { return };
        let mut updates = Vec::new();
        if self.world.as_ref().is_none_or(|(w, ..)| !Arc::ptr_eq(w, &world)) {
            updates.push(Update::Reset);
            // subscribe first: a column created between the two calls would be missed by both and never sent
            let changes = world.subscribe();
            self.dirty = world.chunk_positions().into_iter().collect();
            self.sent.clear();
            self.center = None;
            self.watch = Watch::default();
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

        let center = {
            let p = crate::ride::position(bot);
            ((p.x.floor() as i32) >> 4, (p.z.floor() as i32) >> 4)
        };
        if self.center.replace(center) != Some(center) {
            self.sent.retain(|&p| in_range(p, center));
            self.dirty.extend(world.chunk_positions().into_iter().filter(|&p| in_range(p, center) && !self.sent.contains(&p)));
        }
        let batch = nearest(&self.dirty, center, MAX_COLUMNS_PER_POLL);
        for pos in batch {
            self.dirty.remove(&pos);
            let col = world.get(pos.0, pos.1).and_then(|c| {
                let c = c.read();
                let complete = (0..c.section_count()).all(|i| c.section_known(i));
                let filler = complete && converter.is_filler(&c, &mut self.scratch);
                if !complete || filler {
                    tracing::debug!(?pos, complete, filler, "column withheld");
                }
                (complete && !filler).then(|| converter.convert(&c, &mut self.scratch))
            });
            let converted = col.map(|mut col| {
                let bes: Vec<_> =
                    bot.state().block_entities.iter().filter(|(p, _)| (p[0] >> 4, p[2] >> 4) == pos).map(|(p, n)| (*p, &n.value)).collect();
                anvil_blockentity::apply(&mut col, bes.iter().copied(), world.registry(), &converter.map, &mut self.buf);
                skull::retype(&mut col, bes.iter().copied(), &mut self.buf);
                let entities = blockentity::convert(&col, bes);
                Converted { col, entities }
            });
            if converted.is_some() {
                self.sent.insert(pos);
            } else {
                self.sent.remove(&pos);
            }
            updates.push(Update::Column(pos, converted));
        }
        if !updates.is_empty() {
            let has_sky = java_dimension(world.dimension()).has_sky;
            // the worker only stops with the bridge
            let _ = self.batches.send(Batch { updates, has_sky, epoch: *self.epoch.lock().unwrap(), center });
        }
    }
}

/// Up to `n` of `columns`, the ones nearest `center` first: random order left the client's own column to arrive
/// anywhere in the first seconds of a level, and it will not leave its loading screen without it.
fn nearest(columns: &HashSet<Pos>, center: Pos, n: usize) -> Vec<Pos> {
    let mut all: Vec<Pos> = columns.iter().copied().collect();
    all.sort_unstable_by_key(|&p| (distance(p, center), p));
    all.truncate(n);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_nearest_the_player_come_first() {
        let columns: HashSet<Pos> = (-6..=6).flat_map(|x| (-6..=6).map(move |z| (x, z))).collect();
        let first = nearest(&columns, (2, -1), 4);
        assert_eq!(first[0], (2, -1));
        assert!(first[1..].iter().all(|&p| distance(p, (2, -1)) == 1), "then its four neighbours: {first:?}");
        assert_eq!(nearest(&columns, (0, 0), 1000).len(), columns.len());
    }
}
