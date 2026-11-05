//! A model of what the 26.3 client needs to leave its loading screen after a Respawn (javap of
//! `LevelLoadTracker`): the `WaitForLevelChunks` game event after the Respawn, then the chunk under the player
//! (renderable once its 3x3 is there) arriving after the event. The real client waits forever in the first
//! state, and 30 s in the second. The 3x3 is stricter than the real client (it left a Nether level in 2 s that this
//! model waited 19 s on): a "stuck" Nether level here is BDS generating, not a hang. Overworld returns are the signal.

use std::collections::HashSet;
use std::time::Instant;

pub struct Loading {
    since: Instant,
    waiting: bool,
    position: Option<(i32, i32)>,
    chunks: HashSet<(i32, i32)>,
    ready_after: Option<u128>,
    pub ready: u32,
    pub stuck: u32,
}

impl Loading {
    pub fn new() -> Self {
        Self { since: Instant::now(), waiting: false, position: None, chunks: HashSet::new(), ready_after: Some(0), ready: 0, stuck: 0 }
    }

    /// A Respawn (or the login): a fresh level. A previous one still not ready counts as stuck.
    pub fn level(&mut self) {
        self.close("replaced");
        *self = Self { ready: self.ready, stuck: self.stuck, ready_after: None, ..Self::new() };
    }

    pub fn wait_event(&mut self) {
        self.waiting = true;
    }

    pub fn position(&mut self, x: f64, z: f64) {
        self.position = Some(((x.floor() as i32) >> 4, (z.floor() as i32) >> 4));
    }

    pub fn chunk(&mut self, pos: (i32, i32)) {
        if !self.waiting && self.ready_after.is_none() {
            println!("LOADING chunk {pos:?} arrived before the WaitForLevelChunks event");
        }
        self.chunks.insert(pos);
    }

    pub fn forget(&mut self, pos: (i32, i32)) {
        self.chunks.remove(&pos);
    }

    /// True once, when the client would leave the loading screen (and send `PlayerLoaded`).
    pub fn poll(&mut self) -> bool {
        let (Some((cx, cz)), true, None) = (self.position, self.waiting, self.ready_after) else { return false };
        let missing = missing(&self.chunks, cx, cz);
        if !missing.is_empty() {
            return false;
        }
        let ms = self.since.elapsed().as_millis();
        self.ready_after = Some(ms);
        self.ready += 1;
        println!("LOADING ready after {ms} ms at chunk ({cx}, {cz})");
        true
    }

    pub fn summary(&mut self) {
        self.close("end of run");
        println!("LOADING SUMMARY ready {} stuck {}", self.ready, self.stuck);
    }

    pub fn status(&self) {
        let missing = self.position.map(|(x, z)| missing(&self.chunks, x, z));
        println!("LOADING status at {} ms: held {}, ready {:?}, missing {missing:?}", self.since.elapsed().as_millis(), self.chunks.len(), self.ready_after);
    }

    /// The end of the run: whatever is still pending is stuck.
    pub fn close(&mut self, why: &str) {
        if self.ready_after.is_some() {
            return;
        }
        self.stuck += 1;
        let (waiting, position) = (self.waiting, self.position);
        let missing = position.map(|(x, z)| missing(&self.chunks, x, z));
        println!("LOADING STUCK ({why}) after {} ms: event {waiting}, position chunk {position:?}, missing {missing:?}", self.since.elapsed().as_millis());
    }
}

fn missing(chunks: &HashSet<(i32, i32)>, cx: i32, cz: i32) -> Vec<(i32, i32)> {
    (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (cx + dx, cz + dz))).filter(|p| !chunks.contains(p)).collect()
}
