//! Bedrock chunks from the bot's world → Java chunk packets, via acacia-anvil's mapping, fixups and light.
//! Two halves: [`ChunkFeed`] converts changed columns on the play loop (it needs the bot), and a worker thread
//! fixes up, lights and encodes them, since a column depends on its 3×3 and that work takes seconds in bulk.

mod encode;
mod feed;
mod worker;

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    thread,
};

use acacia_anvil::column::JavaColumn;

use crate::java::{io::Outbox, recorded::Registries};
pub use feed::ChunkFeed;

type Pos = (i32, i32);

/// What changed since the last batch, in order.
enum Update {
    /// The client's level was replaced (a Java respawn): every held column is gone.
    Reset,
    /// A column converted anew, or `None` once unloaded.
    Column(Pos, Option<JavaColumn>),
}

struct Batch {
    updates: Vec<Update>,
    has_sky: bool,
    epoch: u32,
}

/// Bumped on each Java respawn: the worker drops what it built for an earlier level, which would land after the
/// respawn on the client (another dimension's columns do not fit its height).
type Epoch = Arc<AtomicU32>;

/// Starts the worker, which writes its packets to `outbox`; it stops when the feed is dropped.
pub fn spawn(registries: &Registries, outbox: Outbox) -> anyhow::Result<ChunkFeed> {
    let mut worker = worker::Worker::new(registries)?;
    let feed_outbox = outbox.clone();
    let epoch = Epoch::default();
    let worker_epoch = epoch.clone();
    let (batches, jobs) = std::sync::mpsc::channel::<Batch>();
    thread::Builder::new().name("chunks".into()).spawn(move || {
        while let Ok(mut batch) = jobs.recv() {
            // a backlog becomes one batch: each column is lit once with its latest neighbours
            while let Ok(more) = jobs.try_recv() {
                if more.epoch != batch.epoch {
                    batch.updates.clear();
                    batch.epoch = more.epoch;
                }
                batch.updates.extend(more.updates);
                batch.has_sky = more.has_sky;
            }
            let epoch = batch.epoch;
            for packet in worker.apply(batch) {
                if worker_epoch.load(Ordering::SeqCst) != epoch {
                    break;
                }
                if outbox.send(packet).is_err() {
                    return;
                }
            }
        }
    })?;
    Ok(ChunkFeed::new(batches, feed_outbox, epoch))
}
