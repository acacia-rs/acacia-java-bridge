//! When the Java client and acacia disagree about a position (the player, or a vehicle it drives): Java and
//! Bedrock physics differ in small ways, so only a sustained gap against every recent position counts.

use std::collections::VecDeque;

use azalea_core::position::Vec3;

/// Blocks between the client and every recent simulated position before it is corrected.
pub const DRIFT: f64 = 0.6;
/// Jump arcs and surface bobbing have a different phase in Java and Bedrock (1 block apart is normal), so
/// height counts for less than distance along the ground.
const VERTICAL_WEIGHT: f64 = 0.3;
/// Ticks of travel a gap may be before it counts (see `Drift::limit`).
const SPEED_SLACK: f64 = 1.5;
/// Blocks a tick is the fastest acacia moves on its own (terminal fall is under 4); a bigger step is a teleport.
const MAX_STEP: f64 = 6.0;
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

    /// Blocks per tick acacia moved: the shortest of the last three steps between distinct positions. Polls run
    /// faster than acacia ticks (repeats give zero, a double tick gives twice the step), and a zero velocity left a
    /// teleported glider at rest.
    pub fn velocity(&self) -> Vec3 {
        let mut distinct: Vec<Vec3> = Vec::new();
        for p in self.simulated.iter().rev() {
            if distinct.last() != Some(p) {
                distinct.push(*p);
            }
            if distinct.len() == 4 {
                break;
            }
        }
        let step = |w: &[Vec3]| Vec3 { x: w[0].x - w[1].x, y: w[0].y - w[1].y, z: w[0].z - w[1].z };
        let len = |v: &Vec3| v.x * v.x + v.y * v.y + v.z * v.z;
        distinct
            .windows(2)
            .map(step)
            .filter(|v| len(v) <= MAX_STEP * MAX_STEP)
            .min_by(|a, b| len(a).total_cmp(&len(b)))
            .unwrap_or(Vec3::ZERO)
    }

    /// `DRIFT`, or more at speed: a gap of a tick and a half of travel is poll timing, not a desync (a glider
    /// covers 1.5 blocks a tick, so the client was "ahead" by that much on every poll).
    pub fn limit(&self) -> f64 {
        let v = self.velocity();
        DRIFT.max(SPEED_SLACK * (v.x * v.x + v.y * v.y + v.z * v.z).sqrt())
    }

    pub fn forget_client(&mut self) {
        self.client.clear();
        self.drifting = 0;
    }

    /// The gap to the closest recent pair, and whether it has been over `limit` (`DRIFT`; wider for a glider, see
    /// `limit`, or a vehicle whose heading the client decides, see `ride::STEERED_DRIFT`) for `SUSTAIN` polls: then
    /// the caller corrects the client, and the client's history is dropped.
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
                d.check_within(at(5.0), at(0.0), DRIFT).1
            })
            .collect();
        assert_eq!(verdicts, [false, false, true, false]);
    }

    #[test]
    fn velocity_is_one_tick_despite_repeated_and_double_polls() {
        let mut d = Drift::default();
        for x in [0.0, 1.0, 1.0, 2.0, 2.0, 2.0] {
            d.simulated(at(x));
        }
        assert_eq!(d.velocity().x, 1.0);
        d.simulated(at(4.0));
        assert_eq!(d.velocity().x, 1.0);
    }

    #[test]
    fn velocity_ignores_a_teleport_step() {
        let mut d = Drift::default();
        for x in [0.0, 200.0, 201.0] {
            d.simulated(at(x));
        }
        assert_eq!(d.velocity().x, 1.0);
        let mut d = Drift::default();
        for x in [0.0, 200.0] {
            d.simulated(at(x));
        }
        assert_eq!(d.velocity().x, 0.0);
    }

    #[test]
    fn a_client_on_the_recent_path_is_fine() {
        let mut d = Drift::default();
        for x in [0.0, 0.5, 1.0] {
            d.simulated(at(x));
        }
        assert_eq!(d.check_within(at(0.5), at(1.0), DRIFT).1, false);
    }

    #[test]
    fn a_glider_allows_a_tick_and_a_half_of_travel() {
        let mut d = Drift::default();
        for x in [0.0, 2.0, 4.0] {
            d.simulated(at(x));
        }
        assert_eq!(d.limit(), 3.0);
        assert_eq!(Drift::default().limit(), DRIFT);
    }
}
