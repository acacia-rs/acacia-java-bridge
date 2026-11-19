//! The serverbound entity packets, decoded by acacia-java-proto before azalea sees the frame, and what the reader
//! task hands the play loop. Layouts agree with azalea's (javap `ServerboundInteractPacket`, `ServerboundUseItemPacket`).

use acacia_java_proto::{
    Error, Wire,
    ids::play::serverbound as id,
    read_varint,
    server::play::entities::serverbound::{Attack, Interact, PickItemFromEntity, Punch, SetCarriedItem, UseItem},
};
use azalea_protocol::packets::game::ServerboundGamePacket;

use super::play_in::PlayIn;

pub enum EntityIn {
    Interact(Interact),
    Attack(Attack),
    Punch(Punch),
    UseItem(UseItem),
    SetCarriedItem(SetCarriedItem),
    PickItemFromEntity(PickItemFromEntity),
}

/// What the client sent: a packet acacia decoded, or anything else as azalea's.
pub enum Incoming {
    Packet(ServerboundGamePacket),
    Entity(EntityIn),
    Play(PlayIn),
}

impl EntityIn {
    /// `None` for a frame that is not an entity packet.
    pub fn decode(frame: &[u8]) -> Option<Result<Self, Error>> {
        let mut body = frame;
        let packet = read_varint(&mut body).ok()?;
        Some(match packet {
            id::INTERACT => Interact::read(&mut body).map(Self::Interact),
            id::ATTACK => Attack::read(&mut body).map(Self::Attack),
            id::PUNCH => Punch::read(&mut body).map(Self::Punch),
            id::USE_ITEM => UseItem::read(&mut body).map(Self::UseItem),
            id::SET_CARRIED_ITEM => SetCarriedItem::read(&mut body).map(Self::SetCarriedItem),
            id::PICK_ITEM_FROM_ENTITY => PickItemFromEntity::read(&mut body).map(Self::PickItemFromEntity),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use acacia_java_proto::actions::Hand;
    use azalea_buf::AzBufVar;
    use azalea_core::{delta::LpVec3, entity_id::MinecraftEntityId, position::Vec3};
    use azalea_protocol::packets::{
        ProtocolPacket,
        game::{
            s_attack::ServerboundAttack,
            s_interact::{InteractionHand, ServerboundInteract},
            s_pick_item_from_entity::ServerboundPickItemFromEntity,
            s_punch::ServerboundPunch,
            s_set_carried_item::ServerboundSetCarriedItem,
            s_use_item::ServerboundUseItem,
        },
    };

    use super::*;

    /// azalea's frame for `packet`: its id as a VarInt, then the body.
    fn azalea(packet: ServerboundGamePacket) -> Vec<u8> {
        let mut out = Vec::new();
        packet.id().azalea_write_var(&mut out).unwrap();
        packet.write(&mut out).unwrap();
        out
    }

    fn entity(packet: ServerboundGamePacket) -> EntityIn {
        EntityIn::decode(&azalea(packet)).expect("an entity packet").expect("decodes")
    }

    #[test]
    fn interact_and_attack_read_what_azalea_writes() {
        let interact = ServerboundInteract {
            entity_id: MinecraftEntityId(300),
            hand: InteractionHand::OffHand,
            location: LpVec3::from(Vec3 { x: 0.25, y: -0.5, z: 0.75 }),
            using_secondary_action: true,
        };
        let EntityIn::Interact(p) = entity(ServerboundGamePacket::Interact(interact)) else { panic!("not an interact") };
        assert_eq!((p.entity.0, p.hand, p.using_secondary_action), (300, Hand::Off, true));
        for (got, want) in p.location.0.iter().zip([0.25, -0.5, 0.75]) {
            assert!((got - want).abs() < 1e-3, "{got} {want}");
        }
        let EntityIn::Attack(p) = entity(ServerboundGamePacket::Attack(ServerboundAttack { entity_id: MinecraftEntityId(70000) })) else { panic!() };
        assert_eq!(p.entity.0, 70000);
    }

    #[test]
    fn use_item_carried_item_punch_and_pick_read_what_azalea_writes() {
        let EntityIn::UseItem(p) = entity(ServerboundGamePacket::UseItem(ServerboundUseItem {
            hand: InteractionHand::MainHand,
            seq: 300,
            y_rot: 90.5,
            x_rot: -12.25,
        })) else {
            panic!("not a use item")
        };
        assert_eq!((p.hand, p.sequence.0, p.y_rot, p.x_rot), (Hand::Main, 300, 90.5, -12.25));
        let EntityIn::SetCarriedItem(p) = entity(ServerboundGamePacket::SetCarriedItem(ServerboundSetCarriedItem { slot: 8 })) else { panic!() };
        assert_eq!(p.slot, 8);
        assert!(matches!(entity(ServerboundGamePacket::Punch(ServerboundPunch)), EntityIn::Punch(_)));
        let pick = ServerboundPickItemFromEntity { id: MinecraftEntityId(12), include_data: true };
        let EntityIn::PickItemFromEntity(p) = entity(ServerboundGamePacket::PickItemFromEntity(pick)) else { panic!() };
        assert_eq!((p.entity.0, p.include_data), (12, true));
    }

    #[test]
    fn other_frames_are_left_to_azalea() {
        let frame = azalea(ServerboundGamePacket::Punch(ServerboundPunch));
        assert!(EntityIn::decode(&frame).is_some());
        for other in [vec![id::ACCEPT_TELEPORTATION as u8, 1], vec![id::PICK_ITEM_FROM_BLOCK as u8, 0, 0, 0, 0, 0, 0, 0, 0, 0]] {
            assert!(EntityIn::decode(&other).is_none());
        }
    }

    #[test]
    fn a_truncated_entity_frame_is_an_error_not_a_skip() {
        assert!(EntityIn::decode(&[id::USE_ITEM as u8, 0]).is_some_and(|r| r.is_err()));
    }
}
