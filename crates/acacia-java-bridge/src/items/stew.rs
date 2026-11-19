//! Bedrock suspicious stew (its aux value picks the flower) → Java's `suspicious_stew_effects`.

use std::str::FromStr;

use acacia_java_proto::item::typed::SuspiciousStewEffects;
use azalea_registry::{Registry, builtin::MobEffect};

/// Aux → Java effect and ticks, as BDS 1.26 applied them on eating (2026-11-10, `stew_probe` in acacia): 5, 6 and
/// everything from 13 gave no effect (a saturation effect did not even raise saturation), so they have no row.
const EFFECTS: [(u32, &str, i32); 11] = [
    (0, "night_vision", 100), (1, "jump_boost", 100), (2, "weakness", 140), (3, "blindness", 140), (4, "poison", 220),
    (7, "fire_resistance", 60), (8, "regeneration", 140), (9, "wither", 140), (10, "night_vision", 100),
    (11, "blindness", 140), (12, "nausea", 140),
];

pub fn effects(aux: u32) -> Option<SuspiciousStewEffects> {
    let &(_, name, duration) = EFFECTS.iter().find(|e| e.0 == aux)?;
    let effect = MobEffect::from_str(&format!("minecraft:{name}")).ok()?;
    Some(SuspiciousStewEffects(vec![(effect.to_u32() as i32, duration)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn azalea_and_acacia_number_the_effects_alike() {
        for (_, name, _) in EFFECTS {
            let azalea = MobEffect::from_str(&format!("minecraft:{name}")).unwrap().to_u32() as i32;
            assert_eq!(acacia_java_proto::registry::MOB_EFFECT.id_lenient(name), Some(azalea), "{name}");
        }
    }

    #[test]
    fn every_row_is_a_java_effect() {
        for (aux, ..) in EFFECTS {
            assert!(effects(aux).is_some(), "aux {aux}");
        }
    }

    #[test]
    fn poison_lasts_eleven_seconds_and_unlisted_values_have_no_effect() {
        let poison = effects(4).unwrap();
        assert_eq!(poison.0, [(MobEffect::Poison.to_u32() as i32, 220)]);
        assert!(effects(5).is_none() && effects(13).is_none());
    }
}
