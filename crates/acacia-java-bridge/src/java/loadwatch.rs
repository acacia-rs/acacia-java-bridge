//! Watches for the client's `PlayerLoaded`, which it sends once it leaves the loading screen. A level that does not
//! finish loading is sent again from the `Respawn` (a few times), which gives the client a fresh wait for chunks
//! instead of a screen that never closes (its own timeout is 30 s, and only once it has the wait event).
//! A hang is injected with `JAVA_BRIDGE_TEST_SKIP_WAIT=<n>` (see `skip_wait`): see docs/DESIGN.md, Dimensions.
//! Armed by the first `PlayerLoaded`: a client that never sends one (the probes) is not watched.

use std::time::{Duration, Instant};

/// Past the client's own 30 s limit for the chunk under the player: a slow level (8-11 s measured, more on a loaded
/// box) then lets itself in, so only a wait that never ends (the wait event missed) needs the level sent again.
const OVERDUE: Duration = Duration::from_secs(35);
const MAX_RETRIES: u32 = 3;

pub struct LoadWatch {
    armed: bool,
    since: Option<Instant>,
    retries: u32,
    max_retries: u32,
    skip_waits: u32,
}

fn env_count(name: &str) -> Option<u32> {
    std::env::var(name).ok().and_then(|v| v.parse().ok())
}

/// `JAVA_BRIDGE_LOAD_RETRIES=0` only logs a client that stays on its loading screen.
impl Default for LoadWatch {
    fn default() -> Self {
        let max_retries = env_count("JAVA_BRIDGE_LOAD_RETRIES").unwrap_or(MAX_RETRIES);
        Self { armed: false, since: None, retries: 0, max_retries, skip_waits: env_count("JAVA_BRIDGE_TEST_SKIP_WAIT").unwrap_or(0) }
    }
}

impl LoadWatch {
    /// The client's level was just (re)started and it is loading it.
    pub fn started(&mut self, now: Instant) {
        self.since = self.armed.then_some(now);
    }

    pub fn loaded(&mut self, now: Instant) {
        if let Some(since) = self.since {
            tracing::info!(ms = now.duration_since(since).as_millis() as u64, retries = self.retries, "client loaded the level");
        }
        *self = Self { armed: true, skip_waits: self.skip_waits, ..Self::default() };
    }

    /// Test hook: true for the first `JAVA_BRIDGE_TEST_SKIP_WAIT` levels started after the watch is armed. The caller
    /// then leaves out the `WaitForLevelChunks` event, which leaves the client on its loading screen for good (its
    /// own 30 s limit only runs after that event), so the retry in `overdue` has something to recover.
    pub fn skip_wait(&mut self) -> bool {
        let skip = self.armed && self.skip_waits > 0;
        self.skip_waits -= u32::from(skip);
        skip
    }

    /// True when the level should be sent again: the client has not loaded it in time. Starts the next wait.
    pub fn overdue(&mut self, now: Instant) -> bool {
        let Some(since) = self.since.filter(|&s| now.duration_since(s) >= OVERDUE) else { return false };
        let resend = self.retries < self.max_retries;
        tracing::warn!(waited_s = now.duration_since(since).as_secs(), retry = self.retries + 1, resend, "client still loading");
        self.retries += u32::from(resend);
        self.since = Some(now);
        resend
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn armed(t0: Instant) -> LoadWatch {
        let mut watch = LoadWatch::default();
        watch.loaded(t0);
        watch.started(t0);
        watch
    }

    #[test]
    fn retries_a_stuck_level_a_few_times_then_gives_up() {
        let t0 = Instant::now();
        let mut watch = armed(t0);
        assert!(!watch.overdue(t0 + OVERDUE - Duration::from_secs(1)));
        let mut now = t0 + OVERDUE;
        for _ in 0..MAX_RETRIES {
            assert!(watch.overdue(now));
            assert!(!watch.overdue(now + Duration::from_secs(1)), "each retry waits again");
            now += OVERDUE;
        }
        assert!(!watch.overdue(now), "gives up after the retries");
    }

    #[test]
    fn a_loaded_client_ends_the_watch_and_the_retries() {
        let t0 = Instant::now();
        let mut watch = armed(t0);
        assert!(watch.overdue(t0 + OVERDUE));
        watch.loaded(t0 + OVERDUE);
        assert!(!watch.overdue(t0 + OVERDUE * 3));
        watch.started(t0);
        assert!(watch.overdue(t0 + OVERDUE), "retries count again for the next level");
    }

    #[test]
    fn the_wait_event_is_skipped_only_when_asked_and_armed() {
        let t0 = Instant::now();
        let mut watch = LoadWatch { skip_waits: 1, ..LoadWatch::default() };
        assert!(!watch.skip_wait(), "not before the first PlayerLoaded");
        watch.loaded(t0);
        assert!(watch.skip_wait());
        assert!(!watch.skip_wait(), "once per count");
        watch.loaded(t0);
        assert!(!watch.skip_wait(), "loading keeps the spent count");
    }

    #[test]
    fn a_client_that_never_reports_loading_is_not_watched() {
        let t0 = Instant::now();
        let mut watch = LoadWatch::default();
        watch.started(t0);
        assert!(!watch.overdue(t0 + OVERDUE * 10));
    }
}
