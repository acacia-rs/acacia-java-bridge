//! The entity packets of `java/ported.rs` against what the bridge sent before: azalea's full frame, id included.
//! Where azalea was wrong (`Animate`, `SwingAnimation`, `PlayerInfoUpdate`, javap in docs/PROTOCOL_AUDIT.md) the test
//! pins the vanilla bytes instead.

use std::io::Cursor;

use acacia_java_proto::{
    VarInt,
    server::play::entities::{
        data::{DataItem, DataValue},
        data_types::{PaintingHolder, Pose, Rotations, VariantKind, VillagerData},
        particle::{Particle, ParticleOptions},
        status::{EntityEvent, HurtAnimation},
    },
    text::Component,
};
use azalea_buf::{AzBuf, AzBufVar};
use azalea_chat::FormattedText;
use azalea_core::{color::RgbColor, delta::LpVec3, direction::Direction, entity_id::MinecraftEntityId, position::Vec3};
use azalea_entity::{
    EntityDataItem, EntityDataValue, EntityMetadataItems, LookDirection, OptionalUnsignedInt, Pose as AzaleaPose, Rotations as AzaleaRotations,
    VillagerData as AzaleaVillagerData,
    particle::{ColorParticle, Particle as AzaleaParticle},
};
use azalea_protocol::packets::{
    ProtocolPacket,
    game::{
        ClientboundGamePacket,
        c_add_entity::ClientboundAddEntity,
        c_animate::{AnimationAction, ClientboundAnimate},
        c_entity_event::ClientboundEntityEvent,
        c_entity_position_sync::{ClientboundEntityPositionSync, PositionPath},
        c_hurt_animation::ClientboundHurtAnimation,
        c_remove_entities::ClientboundRemoveEntities,
        c_rotate_head::ClientboundRotateHead,
        c_set_entity_data::ClientboundSetEntityData,
        c_set_entity_motion::ClientboundSetEntityMotion,
        c_set_equipment::{ClientboundSetEquipment, EquipmentSlots},
        c_take_item_entity::ClientboundTakeItemEntity,
        c_update_attributes::{AttributeSnapshot, ClientboundUpdateAttributes},
    },
};
use azalea_inventory::{ItemStack, ItemStackData, components::EquipmentSlot};
use azalea_registry::{
    DataRegistry, Registry,
    builtin::{Attribute, EntityKind, ItemKind, VillagerKind, VillagerProfession},
    data::{CatVariant, PaintingVariant, WolfVariant},
};
use uuid::Uuid;

use super::io::Outgoing;
use crate::{
    entities::packets::{self, angle},
    items::{self, azalea_tests::{Case, byte_identical}},
};

pub(super) fn azalea(packet: ClientboundGamePacket) -> Vec<u8> {
    let mut out = Vec::new();
    packet.id().azalea_write_var(&mut out).unwrap();
    packet.write(&mut out).unwrap();
    out
}

fn frames(out: impl IntoIterator<Item = Outgoing>) -> Vec<Vec<u8>> {
    out.into_iter()
        .map(|o| match o {
            Outgoing::Frame(frame) => frame,
        })
        .collect()
}

pub(super) fn frame(out: impl Into<Outgoing>) -> Vec<u8> {
    frames([out.into()]).remove(0)
}

fn argb(rgb: u32) -> RgbColor {
    let [_, r, g, b] = rgb.to_be_bytes();
    RgbColor::azalea_read(&mut Cursor::new(&[0xFF, r, g, b][..])).unwrap()
}

#[test]
fn spawns_and_removals_are_unchanged() {
    let uuid = Uuid::from_u64_pair(0xacac_1a00_0000_0000, 77);
    let at = Vec3 { x: -12.5, y: 64.0, z: 300.25 };
    for (kind, data) in [(EntityKind::Cow, 0), (EntityKind::ItemFrame, 3), (EntityKind::FallingBlock, 1234), (EntityKind::Painting, 5)] {
        let old = azalea(ClientboundGamePacket::AddEntity(ClientboundAddEntity {
            id: MinecraftEntityId(200),
            uuid,
            entity_type: kind,
            position: at.clone(),
            movement: LpVec3::Zero,
            x_rot: angle(-12.0) as i8,
            y_rot: angle(179.9) as i8,
            y_head_rot: angle(-90.0) as i8,
            data,
        }));
        let new = packets::add_entity(MinecraftEntityId(200), uuid, kind, &at, [angle(-12.0), angle(179.9), angle(-90.0)], data);
        assert_eq!(frame(new), old, "{kind:?}");
    }
    let old = azalea(ClientboundGamePacket::RemoveEntities(ClientboundRemoveEntities { entity_ids: vec![MinecraftEntityId(2), MinecraftEntityId(300)] }));
    assert_eq!(frame(packets::remove([MinecraftEntityId(2), MinecraftEntityId(300)])), old);
}

#[test]
fn moves_heads_motion_and_events_are_unchanged() {
    let at = Vec3 { x: 1.5, y: 70.0, z: -3.0 };
    for (yaw, pitch, ground) in [(0.0, 0.0, true), (-135.5, 33.0, false), (400.0, -95.0, true)] {
        let old = azalea(ClientboundGamePacket::EntityPositionSync(ClientboundEntityPositionSync {
            id: MinecraftEntityId(9),
            position: PositionPath::Linear(at.clone()),
            look_direction: LookDirection::new(yaw, pitch),
            on_ground: ground,
        }));
        assert_eq!(frame(packets::position_sync(MinecraftEntityId(9), &at, yaw, pitch, ground)), old, "{yaw} {pitch}");
    }
    let old = azalea(ClientboundGamePacket::RotateHead(ClientboundRotateHead { entity_id: MinecraftEntityId(9), y_head_rot: angle(-33.0) as i8 }));
    assert_eq!(frame(packets::rotate_head(MinecraftEntityId(9), -33.0)), old);

    for v in [[0.0, 0.0, 0.0], [0.5, -0.25, 1.0], [3.7, 0.08, -12.0], [0.0003, 0.0, 0.0]] {
        let old = azalea(ClientboundGamePacket::SetEntityMotion(ClientboundSetEntityMotion {
            id: MinecraftEntityId(1),
            delta: Vec3 { x: v[0], y: v[1], z: v[2] }.into(),
        }));
        let new = acacia_java_proto::server::play::entities::movement::SetEntityMotion { entity: VarInt(1), movement: acacia_java_proto::entity::LpVec3(v) };
        assert_eq!(frame(new), old, "{v:?}");
    }

    let old = azalea(ClientboundGamePacket::EntityEvent(ClientboundEntityEvent { entity_id: MinecraftEntityId(40), event_id: 3 }));
    assert_eq!(frame(EntityEvent { entity: 40, event: 3 }), old);
    let old = azalea(ClientboundGamePacket::HurtAnimation(ClientboundHurtAnimation { id: MinecraftEntityId(40), yaw: -45.5 }));
    assert_eq!(frame(HurtAnimation { entity: VarInt(40), yaw: -45.5 }), old);
    let pickup = ClientboundTakeItemEntity { item_id: 300, player_id: MinecraftEntityId(1), amount: 3 };
    let new = acacia_java_proto::server::play::entities::status::TakeItemEntity { item: VarInt(300), collector: VarInt(1), amount: VarInt(3) };
    assert_eq!(frame(new), azalea(ClientboundGamePacket::TakeItemEntity(pickup)));
}

/// azalea's `Animate` numbering is the pre-26.1 one (`ClientboundAnimatePacket` javap constants: wake up 0, critical hit
/// 1, magic critical hit 2; swings moved to `ClientboundSwingAnimationPacket`), and its swing packet writes the entity as
/// an int where vanilla has a VarInt.
#[test]
fn animations_follow_vanilla_not_azalea() {
    let animate = |action| frame(acacia_java_proto::server::play::entities::status::Animate { entity: VarInt(5), action });
    let azalea_wire = |a| azalea(ClientboundGamePacket::Animate(ClientboundAnimate { id: MinecraftEntityId(5), action: a }))[2];
    assert_eq!((animate(1)[2], azalea_wire(AnimationAction::Hurt)), (1, 1), "vanilla 1 is a critical hit; azalea means hurt");
    assert_ne!(azalea_wire(AnimationAction::CriticalHit), animate(1)[2]);
    assert_eq!(azalea_wire(AnimationAction::SwingMainHand), animate(0)[2], "azalea's swing is wire 0, vanilla's wake up");
    let swing = frame(packets::swing(MinecraftEntityId(300)));
    assert_eq!(swing, [123, 0xAC, 0x02, 0, 1, 6], "id, entity VarInt, main hand, whack, six ticks");
}

fn data_cases() -> Vec<(EntityDataItem, DataItem)> {
    let both = |index, old, new| (EntityDataItem { index, value: old }, DataItem::new(index, new));
    vec![
        both(0, EntityDataValue::Byte(0x21), DataValue::Byte(0x21)),
        both(1, EntityDataValue::Int(300), DataValue::Int(300)),
        both(9, EntityDataValue::Float(20.5), DataValue::Float(20.5)),
        both(3, EntityDataValue::Boolean(true), DataValue::Boolean(true)),
        both(2, EntityDataValue::OptionalFormattedText(None), DataValue::OptionalComponent(None)),
        both(8, EntityDataValue::ItemStack(ItemStack::Empty), DataValue::ItemStack(None)),
        both(16, EntityDataValue::Rotations(AzaleaRotations { x: 1.0, y: -2.0, z: 3.5 }), DataValue::Rotations(Rotations { x: 1.0, y: -2.0, z: 3.5 })),
        both(8, EntityDataValue::Direction(Direction::East), DataValue::Direction(packets::direction(Direction::East))),
        both(6, EntityDataValue::Pose(AzaleaPose::Crouching), DataValue::Pose(Pose::Crouching)),
        both(6, EntityDataValue::Pose(AzaleaPose::FallFlying), DataValue::Pose(Pose::FallFlying)),
        both(
            19,
            EntityDataValue::VillagerData(AzaleaVillagerData { kind: VillagerKind::Snow, profession: VillagerProfession::Librarian, level: 3 }),
            DataValue::VillagerData(VillagerData { villager_type: VarInt(VillagerKind::Snow.to_u32() as i32), profession: VarInt(VillagerProfession::Librarian.to_u32() as i32), level: VarInt(3) }),
        ),
        both(20, EntityDataValue::CatVariant(CatVariant::new_raw(2)), DataValue::Variant(VariantKind::Cat, 2)),
        both(23, EntityDataValue::WolfVariant(WolfVariant::new_raw(4)), DataValue::Variant(VariantKind::Wolf, 4)),
        both(9, EntityDataValue::PaintingVariant(PaintingVariant::new_raw(8)), DataValue::PaintingVariant(PaintingHolder::Registered(7))),
        both(9, EntityDataValue::OptionalUnsignedInt(OptionalUnsignedInt(Some(1))), DataValue::OptionalUnsignedInt(Some(1))),
        both(9, EntityDataValue::OptionalUnsignedInt(OptionalUnsignedInt(None)), DataValue::OptionalUnsignedInt(None)),
        both(
            10,
            EntityDataValue::Particles(vec![AzaleaParticle::EntityEffect(ColorParticle { color: argb(0x33EBFF) })].into()),
            DataValue::Particles(vec![Particle::of("entity_effect", ParticleOptions::Int(0xFF33_EBFFu32 as i32)).unwrap()]),
        ),
    ]
}

#[test]
fn every_entity_data_value_the_bridge_writes_is_unchanged() {
    for (old, new) in data_cases() {
        let id = MinecraftEntityId(77);
        let before = azalea(ClientboundGamePacket::SetEntityData(ClientboundSetEntityData { id, packed_items: EntityMetadataItems(vec![old.clone()]) }));
        let after = frames(packets::data(id, vec![new]));
        assert_eq!(after, [before], "{old:?}");
    }
}

/// Not byte-identical: azalea writes `{text: "Rex"}` as a compound, acacia (like vanilla's `tryCollapseToString`) as a
/// string tag. The client's codec reads both, and acacia's reader gives the same component for each.
#[test]
fn a_plain_name_is_the_same_component_in_a_shorter_form() {
    let id = MinecraftEntityId(77);
    let name = |value| ClientboundSetEntityData {
        id,
        packed_items: EntityMetadataItems(vec![EntityDataItem { index: 2, value: EntityDataValue::OptionalFormattedText(value) }]),
    };
    let old = azalea(ClientboundGamePacket::SetEntityData(name(Some(Box::new(FormattedText::from("Rex"))))));
    let new = frames(packets::data(id, vec![DataItem::new(2, DataValue::OptionalComponent(Some(Component::from("Rex"))))])).remove(0);
    assert!(new.len() < old.len());
    let read = |frame: &[u8]| {
        use acacia_java_proto::{Wire, read_varint, server::play::entities::data::SetEntityData};
        let mut body = frame;
        read_varint(&mut body).unwrap();
        SetEntityData::read(&mut body).unwrap().items.0.remove(0).value
    };
    assert_eq!(read(&new), read(&old));
    assert_eq!(read(&new), DataValue::OptionalComponent(Some(Component::from("Rex"))));
}

/// A name with a NUL or an emoji is one packet like any other, written in modified UTF-8. azalea collapsed nothing
/// (`{text: ..}`); vanilla writes a string tag, which the bytes below are (id, entity, index, serializer, present, tag).
#[test]
fn a_name_that_needs_modified_utf8_is_one_packet() {
    let id = MinecraftEntityId(5);
    let want = |tag: &[u8]| [&[101u8, 5, 2, 6, 1, 8][..], tag, &[255]].concat();
    for (name, tag) in [("plain", &[0u8, 5, b'p', b'l', b'a', b'i', b'n'][..]), ("n\0", &[0, 3, b'n', 0xC0, 0x80]), ("\u{1F600}", &[0, 6, 0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80])] {
        let item = DataItem::new(2, DataValue::OptionalComponent(Some(Component::from(name))));
        assert_eq!(frames(packets::data(id, vec![item])), [want(tag)], "{name:?}");
    }
}

/// Stacks with text or several components are compared in `items::azalea_tests`; the rest must be unchanged here too.
#[test]
fn equipment_with_every_component_is_unchanged() {
    let cases = byte_identical();
    assert!(cases.len() >= 10);
    let slots = [EquipmentSlot::Mainhand, EquipmentSlot::Head, EquipmentSlot::Saddle];
    let plain = Case { label: "diamond", azalea: ItemStack::Present(ItemStackData::new(ItemKind::Diamond, 3)), wire: items::stack(ItemKind::Diamond, 3), text: false };
    let empty = (ItemStack::Empty, None);
    let pairs = cases.into_iter().chain([plain]).map(|c| (c.azalea, Some(c.wire))).chain([empty]);
    for (azalea_stack, wire_stack) in pairs {
        let old = azalea(ClientboundGamePacket::SetEquipment(ClientboundSetEquipment {
            entity_id: MinecraftEntityId(8),
            slots: EquipmentSlots { slots: slots.iter().map(|s| (*s, azalea_stack.clone())).collect() },
        }));
        let wire = slots.iter().map(|s| (equipment_slot(*s), wire_stack.clone())).collect();
        let new = frame(acacia_java_proto::server::play::entities::status::SetEquipment { entity: VarInt(8), slots: wire });
        assert_eq!(new, old, "{azalea_stack:?}");
    }
}

fn equipment_slot(slot: EquipmentSlot) -> acacia_java_proto::server::play::entities::status::EquipmentSlot {
    use acacia_java_proto::server::play::entities::status::EquipmentSlot as Wire;
    match slot {
        EquipmentSlot::Mainhand => Wire::MainHand,
        EquipmentSlot::Head => Wire::Head,
        _ => Wire::Saddle,
    }
}

#[test]
fn attributes_are_unchanged() {
    let modifier = azalea_inventory::components::AttributeModifier {
        id: azalea_registry::identifier::Identifier::new("minecraft:sprinting"),
        amount: 0.3,
        operation: azalea_core::attribute_modifier_operation::AttributeModifierOperation::AddMultipliedTotal,
    };
    let old = azalea(ClientboundGamePacket::UpdateAttributes(ClientboundUpdateAttributes {
        entity_id: MinecraftEntityId(300),
        values: vec![
            AttributeSnapshot { attribute: Attribute::MaxHealth, base: 20.0, modifiers: Vec::new() },
            AttributeSnapshot { attribute: Attribute::MovementSpeed, base: 0.1, modifiers: vec![modifier] },
        ],
    }));
    let wire_modifier = acacia_java_proto::server::play::entities::effects::AttributeModifier {
        id: "minecraft:sprinting".into(),
        amount: 0.3,
        operation: acacia_java_proto::types::AttributeModifierOperation::AddMultipliedTotal,
    };
    let new = packets::update_attributes(
        MinecraftEntityId(300),
        vec![packets::attribute(Attribute::MaxHealth, 20.0, Vec::new()), packets::attribute(Attribute::MovementSpeed, 0.1, vec![wire_modifier])],
    );
    assert_eq!(frame(new), old);
}

