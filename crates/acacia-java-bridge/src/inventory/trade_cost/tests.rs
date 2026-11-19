use acacia_java_proto::item::typed::PotionContents;
use azalea_registry::builtin::Potion;

use super::*;

fn paying(name: &str, damage: i16) -> (Item, BedrockStack) {
    let item = Item { name: name.into(), count: 1, damage, tag: None };
    (item, BedrockStack { network_id: 1, count: 1, metadata: damage as u32, ..BedrockStack::default() })
}

#[test]
fn a_plain_payment_expects_no_component() {
    let (item, stack) = paying("minecraft:emerald", i16::MAX);
    assert_eq!(cost(&item, &stack).unwrap().components, Components::default());
}

#[test]
fn a_potion_payment_expects_its_potion() {
    let (item, stack) = paying("minecraft:potion", 4);
    let potion = cost(&item, &stack).unwrap().components.get::<PotionContents>().unwrap().unwrap();
    assert_eq!(potion.potion, Some(Potion::Awkward.to_u32() as i32));
}
