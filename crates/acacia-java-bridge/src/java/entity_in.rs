//! The serverbound entity packets, decoded by acacia-java-proto in the reader task, and what that task hands the
//! play loop (javap `ServerboundInteractPacket`, `ServerboundUseItemPacket`).

use acacia_java_proto::{
    Error, Wire,
    ids::play::serverbound as id,
    read_varint,
    server::play::entities::serverbound::{Attack, Interact, PickItemFromEntity, Punch, SetCarriedItem, UseItem},
};
use super::{control_in::Control, play_in::PlayIn};

pub enum EntityIn {
    Interact(Interact),
    Attack(Attack),
    Punch(Punch),
    UseItem(UseItem),
    SetCarriedItem(SetCarriedItem),
    PickItemFromEntity(PickItemFromEntity),
}

/// What the client sent that the bridge acts on, as acacia-java-proto decoded it.
pub enum Incoming {
    Control(Control),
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
    use acacia_java_proto::{entity::LpVec3, write_varint};

    use super::*;

    fn frame(packet: i32, body: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
        let mut out = Vec::new();
        write_varint(packet, &mut out);
        body(&mut out);
        out
    }

    fn entity(frame: &[u8]) -> EntityIn {
        EntityIn::decode(frame).expect("an entity packet").expect("decodes")
    }

    #[test]
    fn interact_and_attack_follow_vanillas_layouts() {
        let EntityIn::Interact(p) = entity(&frame(id::INTERACT, |f| {
            write_varint(300, f);
            write_varint(1, f);
            LpVec3([0.25, -0.5, 0.75]).write(f);
            f.push(1);
        })) else { panic!("not an interact") };
        assert_eq!((p.entity.0, p.hand, p.using_secondary_action), (300, Hand::Off, true));
        for (got, want) in p.location.0.iter().zip([0.25, -0.5, 0.75]) {
            assert!((got - want).abs() < 1e-3, "{got} {want}");
        }
        let EntityIn::Attack(p) = entity(&frame(id::ATTACK, |f| write_varint(70000, f))) else { panic!() };
        assert_eq!(p.entity.0, 70000);
    }

    #[test]
    fn use_item_carried_item_punch_and_pick_decode() {
        let EntityIn::UseItem(p) = entity(&frame(id::USE_ITEM, |f| {
            write_varint(0, f);
            write_varint(300, f);
            f.extend(90.5f32.to_be_bytes());
            f.extend((-12.25f32).to_be_bytes());
        })) else {
            panic!("not a use item")
        };
        assert_eq!((p.hand, p.sequence.0, p.y_rot, p.x_rot), (Hand::Main, 300, 90.5, -12.25));
        let EntityIn::SetCarriedItem(p) = entity(&frame(id::SET_CARRIED_ITEM, |f| f.extend(8i16.to_be_bytes()))) else { panic!() };
        assert_eq!(p.slot, 8);
        assert!(matches!(entity(&frame(id::PUNCH, |_| {})), EntityIn::Punch(_)));
        let EntityIn::PickItemFromEntity(p) = entity(&frame(id::PICK_ITEM_FROM_ENTITY, |f| {
            write_varint(12, f);
            f.push(1);
        })) else { panic!() };
        assert_eq!((p.entity.0, p.include_data), (12, true));
    }

    #[test]
    fn other_frames_are_not_entity_packets() {
        let frame = frame(id::PUNCH, |_| {});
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
