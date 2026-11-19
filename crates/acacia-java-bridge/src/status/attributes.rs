//! Player attributes: maximum health (the number of hearts) and movement speed (field of view). The Java client
//! only applies effect modifiers that arrive in `UpdateAttributes` (`LivingEntity.onEffectAdded` skips them on a
//! client), so Bedrock's finished speed is sent as base speed times one modifier. Absorption is entity data.

use acacia_bot::Bot;
use acacia_java_proto::{
    server::play::entities::{
        data::{DataItem, DataValue},
        effects::AttributeModifier,
    },
    types::AttributeModifierOperation,
};
use azalea_registry::builtin::Attribute;

use crate::{
    entities::{PLAYER_ID, packets},
    java::io::Outgoing,
};

/// `Player` entity data after `Avatar`'s main hand (15) and skin parts (16): the absorption amount.
const ABSORPTION: u8 = 17;
/// Vanilla's base `movement_speed` for a player.
const BASE_SPEED: f32 = 0.1;
/// `LivingEntity.SPEED_MODIFIER_SPRINTING`: the client adds it itself when it sprints, and `UpdateAttributes`
/// removes every modifier it does not list.
const SPRINT_BONUS: f64 = 0.300_000_011_920_928_96;

#[derive(Clone, Copy, PartialEq)]
struct Snapshot {
    max_health: f32,
    speed: f32,
    sprinting: bool,
}

#[derive(Default)]
pub struct AttributeSync {
    sent: Option<Snapshot>,
    absorption: Option<f32>,
}

impl AttributeSync {
    pub fn poll(&mut self, bot: &Bot, absorption: f32) -> Vec<Outgoing> {
        let p = &bot.state().player;
        let sprinting = bot.bedrock().and_then(|b| b.movement()).is_some_and(|m| m.controls.sprint);
        let now = Snapshot { max_health: p.max_health, speed: p.movement_speed, sprinting };
        let mut out = Vec::new();
        if self.sent != Some(now) {
            tracing::debug!(target: "status", speed = now.speed, sprinting, max_health = now.max_health, "attributes");
            self.sent = Some(now);
            out.push(snapshot_packet(now));
        }
        if self.absorption.unwrap_or(0.0) != absorption {
            self.absorption = Some(absorption);
            out.extend(packets::data(PLAYER_ID, vec![DataItem::new(ABSORPTION, DataValue::Float(absorption))]));
        }
        out
    }
}

fn snapshot_packet(s: Snapshot) -> Outgoing {
    let sprint = if s.sprinting { 1.0 + SPRINT_BONUS } else { 1.0 };
    let rest = f64::from(s.speed) / (f64::from(BASE_SPEED) * sprint) - 1.0;
    let mut speed = Vec::new();
    if rest.abs() > 1e-4 {
        speed.push(modifier("acacia_bridge:bedrock_speed", rest));
    }
    if s.sprinting {
        speed.push(modifier("minecraft:sprinting", SPRINT_BONUS));
    }
    let values = vec![
        packets::attribute(Attribute::MaxHealth, f64::from(s.max_health), Vec::new()),
        packets::attribute(Attribute::MovementSpeed, f64::from(BASE_SPEED), speed),
    ];
    packets::update_attributes(PLAYER_ID, values)
}

fn modifier(id: &str, amount: f64) -> AttributeModifier {
    AttributeModifier { id: id.to_owned(), amount, operation: AttributeModifierOperation::AddMultipliedTotal }
}

#[cfg(test)]
mod tests {
    use acacia_java_proto::{Wire, read_varint, server::play::entities::effects::UpdateAttributes};

    use super::*;

    fn decoded(out: Outgoing) -> UpdateAttributes {
        let Outgoing::Frame(frame) = out else { panic!("not a frame") };
        let mut body = &frame[..];
        read_varint(&mut body).unwrap();
        UpdateAttributes::read(&mut body).unwrap()
    }

    fn total(p: &UpdateAttributes) -> f64 {
        let speed = &p.attributes[1];
        speed.modifiers.iter().fold(speed.base, |v, m| v * (1.0 + m.amount))
    }

    #[test]
    fn the_client_ends_on_bedrocks_speed() {
        for (speed, sprinting) in [(0.1, false), (0.13, true), (0.12, false), (0.156, true)] {
            let p = decoded(snapshot_packet(Snapshot { max_health: 20.0, speed, sprinting }));
            assert!((total(&p) - f64::from(speed)).abs() < 1e-6, "{speed} {sprinting}");
        }
    }

    #[test]
    fn plain_walking_needs_no_modifier() {
        let p = decoded(snapshot_packet(Snapshot { max_health: 20.0, speed: 0.1, sprinting: false }));
        assert!(p.attributes[1].modifiers.is_empty());
    }

    /// Vanilla 26.3 (javap `AttributeSnapshot.STREAM_CODEC`): attribute registry VarInt, double base, VarInt count
    /// of modifiers (identifier, double amount, operation VarInt).
    #[test]
    fn layout_is_vanillas() {
        let Outgoing::Frame(frame) = snapshot_packet(Snapshot { max_health: 40.0, speed: 0.1, sprinting: true }) else { panic!("not a frame") };
        let body = &frame[3..];
        assert_eq!(&frame[..3], [0x86, 0x01, 1], "update_attributes, the player");
        assert_eq!(body[0], 2, "two snapshots");
        let speed = &body[1 + 10..];
        assert_eq!(speed[0], 26, "movement_speed");
        assert_eq!(speed[1..9], f64::from(BASE_SPEED).to_be_bytes());
        assert_eq!(speed[9], 2, "bedrock factor and sprint");
        assert_eq!(speed[10] as usize, "acacia_bridge:bedrock_speed".len());
    }
}
