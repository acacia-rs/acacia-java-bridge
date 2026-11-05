//! The beacon screen: its pyramid level, and the powers a Java client picks as Bedrock's effect ids.

use acacia_bot::{Bot, workstation::BeaconEffect};
use azalea_registry::builtin::MobEffect;

/// The Bedrock power for a Java mob effect registry id; the six a beacon offers.
pub fn effect(java_id: u32) -> Option<BeaconEffect> {
    Some(match MobEffect::try_from(java_id).ok()? {
        MobEffect::Speed => BeaconEffect::Speed,
        MobEffect::Haste => BeaconEffect::Haste,
        MobEffect::Strength => BeaconEffect::Strength,
        MobEffect::JumpBoost => BeaconEffect::JumpBoost,
        MobEffect::Regeneration => BeaconEffect::Regeneration,
        MobEffect::Resistance => BeaconEffect::Resistance,
        _ => return None,
    })
}

/// Java's three beacon properties: pyramid levels, then the primary and secondary power (registry id + 1, 0 for
/// none). Bedrock never sends the powers set, so the screen opens with none chosen.
pub fn properties(bot: &Bot) -> Vec<(u16, u16)> {
    vec![(0, u16::from(bot.beacon_levels().unwrap_or(0))), (1, 0), (2, 0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn javas_effect_ids_name_the_six_powers() {
        assert_eq!(effect(0), Some(BeaconEffect::Speed));
        assert_eq!(effect(2), Some(BeaconEffect::Haste));
        assert_eq!(effect(9), Some(BeaconEffect::Regeneration));
        assert_eq!(effect(10), Some(BeaconEffect::Resistance));
        assert_eq!(effect(1), None);
    }
}
