//! Player attributes: maximum health (the number of hearts) and movement speed (field of view). The Java client
//! only applies effect modifiers that arrive in `UpdateAttributes` (`LivingEntity.onEffectAdded` skips them on a
//! client), so Bedrock's finished speed is sent as base speed times one modifier. Absorption is entity data.

use acacia_bot::Bot;
use azalea_core::attribute_modifier_operation::AttributeModifierOperation;
use azalea_entity::{EntityDataItem, EntityDataValue, EntityMetadataItems};
use azalea_inventory::components::AttributeModifier;
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_set_entity_data::ClientboundSetEntityData,
    c_update_attributes::{AttributeSnapshot, ClientboundUpdateAttributes},
};
use azalea_registry::{builtin::Attribute, identifier::Identifier};

use crate::entities::PLAYER_ID;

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
    pub fn poll(&mut self, bot: &Bot, absorption: f32) -> Vec<ClientboundGamePacket> {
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
            let items = vec![EntityDataItem { index: ABSORPTION, value: EntityDataValue::Float(absorption) }];
            out.push(ClientboundGamePacket::SetEntityData(ClientboundSetEntityData { id: PLAYER_ID, packed_items: EntityMetadataItems(items) }));
        }
        out
    }
}

fn snapshot_packet(s: Snapshot) -> ClientboundGamePacket {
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
        AttributeSnapshot { attribute: Attribute::MaxHealth, base: f64::from(s.max_health), modifiers: Vec::new() },
        AttributeSnapshot { attribute: Attribute::MovementSpeed, base: f64::from(BASE_SPEED), modifiers: speed },
    ];
    ClientboundGamePacket::UpdateAttributes(ClientboundUpdateAttributes { entity_id: PLAYER_ID, values })
}

fn modifier(id: &str, amount: f64) -> AttributeModifier {
    AttributeModifier { id: Identifier::new(id), amount, operation: AttributeModifierOperation::AddMultipliedTotal }
}

#[cfg(test)]
mod tests {
    use azalea_buf::AzBuf;

    use super::*;

    fn total(p: &ClientboundGamePacket) -> f64 {
        let ClientboundGamePacket::UpdateAttributes(p) = p else { unreachable!() };
        let speed = &p.values[1];
        speed.modifiers.iter().fold(speed.base, |v, m| v * (1.0 + m.amount))
    }

    #[test]
    fn the_client_ends_on_bedrocks_speed() {
        for (speed, sprinting) in [(0.1, false), (0.13, true), (0.12, false), (0.156, true)] {
            let p = snapshot_packet(Snapshot { max_health: 20.0, speed, sprinting });
            assert!((total(&p) - f64::from(speed)).abs() < 1e-6, "{speed} {sprinting}");
        }
    }

    #[test]
    fn plain_walking_needs_no_modifier() {
        let ClientboundGamePacket::UpdateAttributes(p) = snapshot_packet(Snapshot { max_health: 20.0, speed: 0.1, sprinting: false }) else { unreachable!() };
        assert!(p.values[1].modifiers.is_empty());
    }

    /// Vanilla 26.3 (javap `AttributeSnapshot.STREAM_CODEC`): attribute registry VarInt, double base, VarInt count
    /// of modifiers (identifier, double amount, operation VarInt).
    #[test]
    fn layout_is_vanillas() {
        let ClientboundGamePacket::UpdateAttributes(p) = snapshot_packet(Snapshot { max_health: 40.0, speed: 0.1, sprinting: true }) else { unreachable!() };
        let mut buf = Vec::new();
        p.values[1].azalea_write(&mut buf).unwrap();
        assert_eq!(buf[0], 26, "movement_speed");
        assert_eq!(buf[1..9], f64::from(BASE_SPEED).to_be_bytes());
        assert_eq!(buf[9], 2, "bedrock factor and sprint");
        assert_eq!(buf[10] as usize, "acacia_bridge:bedrock_speed".len());
    }
}
