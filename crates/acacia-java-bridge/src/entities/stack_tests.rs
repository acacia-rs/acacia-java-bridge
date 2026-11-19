//! Every item stack the entity packets carry (metadata, equipment, frames) goes through acacia's `ItemStack`, whose
//! `Components` skips the components it has no type for. These stacks hold one of each component the bridge sets
//! (`items::components::apply`): none may be lost on the way.

use std::collections::HashMap;

use acacia_bot::state::ItemStack as BedrockStack;
use acacia_java_proto::Wire;
use azalea_buf::AzBuf;
use azalea_chat::FormattedText;
use azalea_inventory::{
    ItemStack, ItemStackData,
    components::{
        BannerPatternLayer, BannerPatterns, CustomName, Damage, DyedColor, EnchantmentGlintOverride, Enchantments, Lore, MapId, StoredEnchantments, Trim,
    },
};
use azalea_registry::{
    DataRegistry,
    builtin::ItemKind,
    data::{Enchantment, TrimMaterial, TrimPattern},
};

use super::packets;
use crate::items::components::apply;

fn of(kind: ItemKind) -> ItemStack {
    ItemStack::Present(ItemStackData::new(kind, 1))
}

fn enchantment(level: i32) -> HashMap<Enchantment, i32> {
    HashMap::from([(Enchantment::new_raw(9), level), (Enchantment::new_raw(17), level + 1)])
}

/// One stack per component, then one with several.
pub fn stacks_with_every_component() -> Vec<ItemStack> {
    let sword = || of(ItemKind::DiamondSword);
    let bedrock = |metadata| BedrockStack { network_id: 1, count: 1, metadata, ..Default::default() };
    let single = vec![
        sword().with_component(CustomName { name: FormattedText::from("Blade \u{1F600} \u{e9}") }),
        sword().with_component(Lore { lines: vec![FormattedText::from("a"), FormattedText::from("b")] }),
        sword().with_component(Damage { amount: 300 }),
        of(ItemKind::LeatherHelmet).with_component(DyedColor { rgb: 0x0012_3456 }),
        sword().with_component(EnchantmentGlintOverride { show_glint: true }),
        sword().with_component(Enchantments { levels: enchantment(5) }),
        of(ItemKind::EnchantedBook).with_component(StoredEnchantments { enchantments: enchantment(3) }),
        of(ItemKind::WhiteBanner).with_component(BannerPatterns { patterns: vec![BannerPatternLayer { pattern: 7, color: 14 }] }),
        of(ItemKind::FilledMap).with_component(MapId { id: 3 }),
        of(ItemKind::IronChestplate).with_component(Trim { material: TrimMaterial::new_raw(2), pattern: TrimPattern::new_raw(3) }),
        apply(of(ItemKind::Potion), &bedrock(5)),
        apply(of(ItemKind::TippedArrow), &bedrock(9)),
        apply(of(ItemKind::SuspiciousStew), &bedrock(3)),
        apply(of(ItemKind::WritableBook), &bedrock(0)),
        apply(of(ItemKind::WrittenBook), &bedrock(0)),
    ];
    let combined = sword()
        .with_component(Damage { amount: 12 })
        .with_component(CustomName { name: FormattedText::from("Blade") })
        .with_component(Lore { lines: vec![FormattedText::from("x")] })
        .with_component(Enchantments { levels: enchantment(2) })
        .with_component(Trim { material: TrimMaterial::new_raw(2), pattern: TrimPattern::new_raw(3) });
    single.into_iter().chain([combined]).collect()
}

fn azalea_bytes(stack: &ItemStack) -> Vec<u8> {
    let mut bytes = Vec::new();
    stack.azalea_write(&mut bytes).unwrap();
    bytes
}

#[test]
fn a_single_component_is_written_back_byte_for_byte() {
    let stacks = stacks_with_every_component();
    for stack in &stacks[..stacks.len() - 1] {
        let wire = packets::stack(stack).unwrap_or_else(|| panic!("lost: {stack:?}"));
        let mut out = Vec::new();
        Some(wire).write(&mut out);
        assert_eq!(out, azalea_bytes(stack), "{stack:?}");
    }
}

#[test]
fn several_components_keep_their_length_and_values() {
    let stack = stacks_with_every_component().pop().unwrap();
    let wire = packets::stack(&stack).unwrap();
    let mut out = Vec::new();
    Some(wire.clone()).write(&mut out);
    assert_eq!(out.len(), azalea_bytes(&stack).len(), "a component was dropped");
    assert_eq!(wire.components.damage, Some(12));
    assert_eq!(wire.components.enchantments.len(), 2);
}

#[test]
fn an_empty_stack_is_none() {
    assert!(packets::stack(&ItemStack::Empty).is_none());
}
