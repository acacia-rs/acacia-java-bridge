//! Entity data written by azalea, read back by hand: item framing (`SynchedEntityData.packAll`) and each
//! serializer the bridge uses (`EntityDataSerializers`), ids from its registration order.

use azalea_buf::AzBuf;
use azalea_chat::FormattedText;
use azalea_core::direction::Direction;
use azalea_entity::{EntityDataItem, EntityDataValue, EntityMetadataItems, Pose, Rotations, VillagerData};
use azalea_inventory::ItemStack;
use azalea_registry::{
    DataRegistry,
    builtin::{VillagerKind, VillagerProfession},
    data::{CatVariant, PaintingVariant, WolfVariant},
};

use crate::wire::Reader;

const BYTE: u32 = 0;
const INT: u32 = 1;
const FLOAT: u32 = 3;
const OPTIONAL_COMPONENT: u32 = 6;
const ITEM_STACK: u32 = 7;
const BOOLEAN: u32 = 8;
const ROTATIONS: u32 = 9;
const DIRECTION: u32 = 12;
const VILLAGER_DATA: u32 = 18;
const POSE: u32 = 20;
const CAT_VARIANT: u32 = 21;
const WOLF_VARIANT: u32 = 25;
const PAINTING_VARIANT: u32 = 34;

fn item(index: u8, value: EntityDataValue) -> EntityDataItem {
    EntityDataItem { index, value }
}

fn written(items: Vec<EntityDataItem>) -> Vec<u8> {
    let mut bytes = Vec::new();
    EntityMetadataItems(items).azalea_write(&mut bytes).unwrap();
    bytes
}

/// Reads one item's header: index byte and serializer VarInt.
fn header(r: &mut Reader, index: u8, serializer: u32) {
    assert_eq!((r.u8().unwrap(), r.var_int().unwrap()), (index, serializer), "item {index}");
}

fn float(r: &mut Reader) -> f32 {
    f32::from_bits(r.i32().unwrap() as u32)
}

#[test]
fn every_serializer_the_bridge_uses_has_the_vanilla_wire_form() {
    let bytes = written(vec![
        item(0, EntityDataValue::Byte(0x21)),
        item(1, EntityDataValue::Int(300)),
        item(9, EntityDataValue::Float(20.0)),
        item(3, EntityDataValue::Boolean(true)),
        item(2, EntityDataValue::OptionalFormattedText(None)),
        item(2, EntityDataValue::OptionalFormattedText(Some(Box::new(FormattedText::from("Rex"))))),
        item(8, EntityDataValue::ItemStack(ItemStack::Empty)),
        item(16, EntityDataValue::Rotations(Rotations { x: 1.0, y: 2.0, z: 3.0 })),
        item(8, EntityDataValue::Direction(Direction::East)),
        item(6, EntityDataValue::Pose(Pose::Crouching)),
        item(19, EntityDataValue::VillagerData(VillagerData {
            kind: VillagerKind::Plains,
            profession: VillagerProfession::Farmer,
            level: 3,
        })),
        item(20, EntityDataValue::CatVariant(CatVariant::new_raw(2))),
        item(23, EntityDataValue::WolfVariant(WolfVariant::new_raw(4))),
        item(9, EntityDataValue::PaintingVariant(PaintingVariant::new_raw(7))),
    ]);
    let mut r = Reader::new(&bytes);
    header(&mut r, 0, BYTE);
    assert_eq!(r.u8().unwrap(), 0x21);
    header(&mut r, 1, INT);
    assert_eq!(r.var_int().unwrap(), 300, "VAR_INT");
    header(&mut r, 9, FLOAT);
    assert_eq!(float(&mut r), 20.0);
    header(&mut r, 3, BOOLEAN);
    assert!(r.bool().unwrap());
    header(&mut r, 2, OPTIONAL_COMPONENT);
    assert!(!r.bool().unwrap(), "absent: one false byte");
    header(&mut r, 2, OPTIONAL_COMPONENT);
    assert!(r.bool().unwrap());
    assert_eq!(r.plain_component().unwrap(), "Rex");
    header(&mut r, 8, ITEM_STACK);
    assert_eq!(r.var_int().unwrap(), 0, "an empty stack is a zero count");
    header(&mut r, 16, ROTATIONS);
    assert_eq!([float(&mut r), float(&mut r), float(&mut r)], [1.0, 2.0, 3.0]);
    header(&mut r, 8, DIRECTION);
    assert_eq!(r.var_int().unwrap(), 5, "east is 3D data value 5");
    header(&mut r, 6, POSE);
    assert_eq!(r.var_int().unwrap(), 5, "crouching");
    header(&mut r, 19, VILLAGER_DATA);
    let (kind, profession, level) = (r.var_int().unwrap(), r.var_int().unwrap(), r.var_int().unwrap());
    assert_eq!((kind, profession, level), (2, 5, 3), "plains and farmer in reports/registries.json of 26.3");
    header(&mut r, 20, CAT_VARIANT);
    assert_eq!(r.var_int().unwrap(), 2, "holderRegistry: the plain registry id");
    header(&mut r, 23, WOLF_VARIANT);
    assert_eq!(r.var_int().unwrap(), 4);
    header(&mut r, 9, PAINTING_VARIANT);
    assert_eq!(r.var_int().unwrap(), 7, "holder: the caller adds the one");
    assert_eq!(r.u8().unwrap(), 0xFF, "end marker");
    assert!(r.is_empty());
}
