//! A trade's price as Java's `ItemCost`: the item, the count and the components its payment must carry.

use std::io::Cursor;

use acacia_bot::state::ItemStack as BedrockStack;
use azalea_buf::{AzBuf, AzBufVar};
use azalea_inventory::components::{DataComponentTrait, Enchantments, PotionContents, StoredEnchantments};
use azalea_protocol::packets::game::c_merchant_offers::{DataComponentExactPredicate, ItemCost};
use azalea_registry::builtin::ItemKind;

use super::merchant::Item;
use crate::items::{self, components};

/// Appends one component (kind, then value) the way `TypedDataComponent` goes on the wire; azalea can build one
/// only by decoding it.
fn part<T: DataComponentTrait + AzBuf>(buf: &mut Vec<u8>, component: &T) {
    T::KIND.azalea_write(buf).expect("a Vec takes any write");
    component.azalea_write(buf).expect("a Vec takes any write");
}

/// What a payment of `kind` must carry: its potion, its enchantments. Bedrock's "any aux value" (not a potion) and
/// plain items carry nothing.
fn expected(kind: ItemKind, bedrock: &BedrockStack) -> (u32, Vec<u8>) {
    let (mut count, mut buf) = (0, Vec::new());
    if matches!(kind, ItemKind::Potion | ItemKind::SplashPotion | ItemKind::LingeringPotion)
        && let Some(potion) = items::potions::contents(bedrock.metadata)
    {
        part::<PotionContents>(&mut buf, &potion);
        count += 1;
    }
    let levels = components::enchantments(bedrock);
    if !levels.is_empty() {
        if kind == ItemKind::EnchantedBook {
            part(&mut buf, &StoredEnchantments { enchantments: levels });
        } else {
            part(&mut buf, &Enchantments { levels });
        }
        count += 1;
    }
    (count, buf)
}

pub fn cost(item: &Item, bedrock: &BedrockStack) -> Option<ItemCost> {
    let kind = items::java(&item.name, item.damage as u32)?;
    let (count, parts) = expected(kind, bedrock);
    let mut wire = Vec::new();
    count.azalea_write_var(&mut wire).expect("a Vec takes any write");
    wire.extend(parts);
    let components = DataComponentExactPredicate::azalea_read(&mut Cursor::new(&wire)).ok()?;
    Some(ItemCost { item: kind, count: i32::from(item.count), components })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paying(name: &str, damage: i16) -> (Item, BedrockStack) {
        let item = Item { name: name.into(), count: 1, damage, tag: None };
        (item, BedrockStack { network_id: 1, count: 1, metadata: damage as u32, ..BedrockStack::default() })
    }

    #[test]
    fn a_plain_payment_expects_no_component() {
        let (item, stack) = paying("minecraft:emerald", i16::MAX);
        assert!(cost(&item, &stack).unwrap().components.expected.is_empty());
    }

    #[test]
    fn a_potion_payment_expects_its_potion() {
        let (item, stack) = paying("minecraft:potion", 4);
        let cost = cost(&item, &stack).unwrap();
        let potion = cost.components.expected[0].get::<PotionContents>().unwrap();
        assert_eq!(potion.potion, Some(azalea_registry::builtin::Potion::Awkward));
    }
}
