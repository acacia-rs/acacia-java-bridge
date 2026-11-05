//! The beacon screen: its pyramid level, the powers a Java client picks as Bedrock's effect ids, and the powers
//! the beacon has now.

use acacia_bot::{Bot, proto::nbt::Value, workstation::BeaconEffect};
use azalea_registry::{Registry, builtin::MobEffect};

/// A beacon's primary and secondary power.
pub type Powers = (BeaconEffect, Option<BeaconEffect>);

const POWERS: [(BeaconEffect, MobEffect); 6] = [
    (BeaconEffect::Speed, MobEffect::Speed),
    (BeaconEffect::Haste, MobEffect::Haste),
    (BeaconEffect::Strength, MobEffect::Strength),
    (BeaconEffect::JumpBoost, MobEffect::JumpBoost),
    (BeaconEffect::Regeneration, MobEffect::Regeneration),
    (BeaconEffect::Resistance, MobEffect::Resistance),
];

/// The Bedrock power for a Java mob effect registry id; the six a beacon offers.
pub fn effect(java_id: u32) -> Option<BeaconEffect> {
    let java = MobEffect::try_from(java_id).ok()?;
    POWERS.iter().find(|p| p.1 == java).map(|p| p.0)
}

/// Java's data slot value for a power: registry id + 1, 0 for none.
fn encode(power: Option<BeaconEffect>) -> u16 {
    power.and_then(|p| POWERS.iter().find(|q| q.0 == p)).map_or(0, |q| q.1.to_u32() as u16 + 1)
}

fn from_bedrock(id: i32) -> Option<BeaconEffect> {
    POWERS.iter().map(|p| p.0).find(|p| *p as i32 == id)
}

/// The open beacon's powers from its block entity (`primary` and `secondary` effect ids, 0 for none); the
/// `fallback` (what the client last confirmed) when BDS has not sent them.
pub fn active(bot: &Bot, fallback: Option<Powers>) -> Option<Powers> {
    let at = bot.open_container()?.position.as_ref()?;
    let tag = bot.state().block_entities.get([at.x, at.y, at.z]);
    let power = |key: &str| match tag.and_then(|t| t.value.get(key)) {
        Some(Value::Int(n)) => from_bedrock(*n),
        Some(Value::Short(n)) => from_bedrock(i32::from(*n)),
        Some(Value::Byte(n)) => from_bedrock(i32::from(*n)),
        _ => None,
    };
    match power("primary") {
        Some(primary) => Some((primary, power("secondary"))),
        None => {
            tracing::trace!(block_entity = ?tag.map(|t| &t.value), "beacon powers not in the block entity");
            fallback
        }
    }
}

/// Java's three beacon properties: pyramid levels, then the primary and secondary power.
pub fn properties(bot: &Bot, fallback: Option<Powers>) -> Vec<(u16, u16)> {
    let (primary, secondary) = active(bot, fallback).map_or((None, None), |(p, s)| (Some(p), s));
    vec![(0, u16::from(bot.beacon_levels().unwrap_or(0))), (1, encode(primary)), (2, encode(secondary))]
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

    #[test]
    fn data_slots_are_registry_id_plus_one() {
        assert_eq!(encode(None), 0);
        assert_eq!(encode(Some(BeaconEffect::Speed)), 1);
        assert_eq!(encode(Some(BeaconEffect::Regeneration)), 10);
    }

    #[test]
    fn bedrock_ids_name_the_powers() {
        assert_eq!(from_bedrock(1), Some(BeaconEffect::Speed));
        assert_eq!(from_bedrock(10), Some(BeaconEffect::Regeneration));
        assert_eq!(from_bedrock(2), None);
    }
}
