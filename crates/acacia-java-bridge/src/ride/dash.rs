//! The camel dash. The Java client dashes on its own when the jump key is released (`START_RIDING_JUMP` with the bar's
//! power; `dashCooldown` is client-local, so it cannot be suppressed) and BDS dashes from the held and released jump
//! flags (`Controls::jump`, set from `PlayerInput`). The two bursts cover about the same ground (4-6 blocks, see
//! docs/DESIGN.md, Camel dash) but not in step, so while one is under way the drift limit is widened.

use std::time::{Duration, Instant};

/// Long enough for both bursts to end (BDS: 1.2 s to settle back to walking pace; Java: its cooldown starts then).
const WINDOW: Duration = Duration::from_millis(2500);
/// Blocks the two camels may be apart during the window.
const DASH_DRIFT: f64 = 8.0;

#[derive(Default)]
pub struct Dash {
    since: Option<Instant>,
}

impl Dash {
    /// The client released the jump key on a rideable with `power` (0-100) on the bar.
    pub fn started(&mut self, power: u32) {
        if power > 0 {
            self.since = Some(Instant::now());
            tracing::debug!(target: "ride", power, "the client dashes");
        }
    }

    pub fn active(&self) -> bool {
        self.since.is_some_and(|at| at.elapsed() < WINDOW)
    }

    /// `limit`, or the dash's while one is under way.
    pub fn limit(&self, limit: f64) -> f64 {
        if self.active() { limit.max(DASH_DRIFT) } else { limit }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dash_widens_the_limit_for_its_window() {
        let mut d = Dash::default();
        assert_eq!(d.limit(0.6), 0.6);
        d.started(0);
        assert_eq!(d.limit(0.6), 0.6);
        d.started(100);
        assert_eq!(d.limit(0.6), DASH_DRIFT);
        d.since = Some(Instant::now() - WINDOW);
        assert_eq!(d.limit(0.6), 0.6);
    }
}
