//! Bedrock chunks from the bot's world → Java chunk packets, via acacia-anvil's mapping, fixups and light.
//! Two halves: [`ChunkFeed`] converts changed columns on the play loop (it needs the bot), and a worker thread
//! fixes up, lights and encodes them, since a column depends on its 3×3 and that work takes seconds in bulk.

pub(crate) mod banner;
mod blockentity;
pub mod check;
pub mod check_packet;
#[cfg(test)]
mod check_tests;
mod diff;
mod encode;
mod feed;
mod heightmap;
mod light;
mod nbt_packets;
mod skull;
mod watch;
mod worker;

use std::{
    sync::{Arc, Mutex},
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
    Column(Pos, Option<Converted>),
}

struct Converted {
    col: JavaColumn,
    entities: Vec<blockentity::JavaBlockEntity>,
}

struct Batch {
    updates: Vec<Update>,
    has_sky: bool,
    epoch: u32,
    /// The player's column: what the client needs first, so columns go out nearest first.
    center: Pos,
}

/// The client cache's storage range for a view radius (`ClientChunkCache.calculateStorageRange`; verified with javap).
fn storage_range(radius: i32) -> i32 {
    radius.max(2) + 3
}

/// Whether the client still serves a column around `center`: its cache answers only within the storage range of the
/// centre (`Storage.inRange`) and a far teleport's columns overwrite the slots, so a column outside it must be sent in
/// full again on the way back (a superset of what is really lost, which is safe).
fn in_range((x, z): Pos, (cx, cz): Pos) -> bool {
    let keep = storage_range(crate::bedrock::CHUNK_RADIUS);
    (x - cx).abs() <= keep && (z - cz).abs() <= keep
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_range_matches_client_cache() {
        assert_eq!(storage_range(0), 5);
        assert_eq!(storage_range(2), 5);
        assert_eq!(storage_range(6), 9);
        assert_eq!(storage_range(32), 35);
    }

    #[test]
    fn in_range_is_a_square_of_storage_range() {
        let keep = storage_range(crate::bedrock::CHUNK_RADIUS);
        assert!(in_range((keep, -keep), (0, 0)));
        assert!(!in_range((keep + 1, 0), (0, 0)));
        assert!(!in_range((0, -keep - 1), (0, 0)));
        assert!(in_range((-5 + keep, 7 - keep), (-5, 7)));
    }
}

/// Squared distance in columns: the order columns are converted and sent in.
fn distance((x, z): Pos, (cx, cz): Pos) -> i64 {
    let (dx, dz) = (i64::from(x - cx), i64::from(z - cz));
    dx * dx + dz * dz
}

/// Bumped on each Java respawn: the worker drops what it built for an earlier level, which would land after the
/// respawn on the client (another dimension's columns do not fit its height). A mutex, not an atomic: the worker
/// sends under it, so no old packet slips in between the bump and the `Respawn` the feed sends under it too.
type Epoch = Arc<Mutex<u32>>;

/// Starts the worker, which writes its packets to `outbox`; it stops when the feed is dropped.
pub fn spawn(registries: &Registries, outbox: Outbox) -> anyhow::Result<ChunkFeed> {
    let mut worker = worker::Worker::new(registries)?;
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
                batch.center = more.center;
            }
            let epoch = batch.epoch;
            let mut closed = false;
            worker.apply(batch, &mut |packet| {
                let current = worker_epoch.lock().unwrap();
                if !closed && *current == epoch {
                    closed = outbox.send(packet).is_err();
                }
            });
            if closed {
                return;
            }
        }
    })?;
    Ok(ChunkFeed::new(batches, epoch))
}
