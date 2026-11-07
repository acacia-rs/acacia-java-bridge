//! When the Java client and acacia disagree about a position (the player, or a vehicle it drives): Java and
//! Bedrock physics differ in small ways, so only a sustained gap against every recent position counts.

use std::collections::VecDeque;

use azalea_core::position::Vec3;

/// Blocks between the client and every recent simulated position before it is corrected.
pub const DRIFT: f64 = 0.6;
/// Jump arcs and surface bobbing have a different phase in Java and Bedrock (1 block apart is normal), so
/// height counts for less than distance along the ground.
const VERTICAL_WEIGHT: f64 = 0.3;
/// Polls of positions kept on each side (1 s): acacia applies an input after the client predicts it (300 ms
/// seen on a loaded box), so either can be ahead along the same path. A real desync is far from all of them.
const HISTORY: usize = 20;
/// Polls in a row the two must disagree before a correction.
const SUSTAIN: u32 = 3;

#[derive(Default)]
pub struct Drift {
    client: VecDeque<Vec3>,
    simulated: VecDeque<Vec3>,
    drifting: u32,
}

impl Drift {
    /// Records acacia's position for this poll (also while the client has none to compare).
    pub fn simulated(&mut self, p: Vec3) {
        push(&mut self.simulated, p);
    }

    /// Blocks per poll (one tick) acacia moved between its last two polls.
    pub fn velocity(&self) -> Vec3 {
        let mut last = self.simulated.iter().rev();
        match (last.next(), last.next()) {
            (Some(a), Some(b)) => Vec3 { x: a.x - b.x, y: a.y - b.y, z: a.z - b.z },
            _ => Vec3::ZERO,
        }
    }

    pub fn forget_client(&mut self) {
        self.client.clear();
        self.drifting = 0;
    }

    /// The gap to the closest recent pair, and whether it has been over the limit for `SUSTAIN` polls: then the
    /// caller corrects the client, and the client's history is dropped.
    pub fn check(&mut self, client: Vec3, simulated: Vec3) -> (f64, bool) {
        self.check_within(client, simulated, DRIFT)
    }

    /// `check` with a wider limit, for a vehicle whose heading the client decides (see `ride::STEERED_DRIFT`).
    pub fn check_within(&mut self, client: Vec3, simulated: Vec3, limit: f64) -> (f64, bool) {
        push(&mut self.client, client);
        let gap = |p: Vec3, recent: &VecDeque<Vec3>| recent.iter().map(|q| separation(*q, p)).fold(f64::MAX, f64::min);
        let err = gap(client, &self.simulated).min(gap(simulated, &self.client));
        if err <= limit {
            self.drifting = 0;
            return (err, false);
        }
        self.drifting += 1;
        let correct = self.drifting >= SUSTAIN;
        if correct {
            self.forget_client();
        }
        (err, correct)
    }
}

/// Distance with the vertical part scaled by `VERTICAL_WEIGHT`.
fn separation(a: Vec3, b: Vec3) -> f64 {
    (a.x - b.x).hypot(a.z - b.z).hypot((a.y - b.y) * VERTICAL_WEIGHT)
}

fn push(recent: &mut VecDeque<Vec3>, p: Vec3) {
    if recent.len() == HISTORY {
        recent.pop_front();
    }
    recent.push_back(p);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64) -> Vec3 {
        Vec3 { x, y: 0.0, z: 0.0 }
    }

    #[test]
    fn corrects_only_after_a_sustained_gap() {
        let mut d = Drift::default();
        let verdicts: Vec<bool> = (0..4)
            .map(|_| {
                d.simulated(at(0.0));
                d.check(at(5.0), at(0.0)).1
            })
            .collect();
        assert_eq!(verdicts, [false, false, true, false]);
    }

    #[test]
    fn a_client_on_the_recent_path_is_fine() {
        let mut d = Drift::default();
        for x in [0.0, 0.5, 1.0] {
            d.simulated(at(x));
        }
        assert_eq!(d.check(at(0.5), at(1.0)).1, false);
    }
}
