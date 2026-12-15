//! The stacks the bridge sends, built as acacia's typed components, against the azalea stacks it sent before (what
//! `items::components::apply` built on master). Each component alone must be written byte for byte as azalea wrote it,
//! except the text ones (`{text: ..}` compound against vanilla's collapsed string tag, see PROTOCOL_AUDIT.md); several
//! together are compared as decoded stacks, since acacia orders components by id.

use std::{collections::HashMap, str::FromStr};

use acacia_bot::{
    proto::nbt::{List, Nbt, Value},
    state::ItemStack as BedrockStack,
};
use acacia_java_proto::{
    Wire,
    item::typed::{ItemName, Lore, WrittenBook},
    text::Component,
};
use azalea_buf::AzBuf;
use azalea_chat::FormattedText;
use azalea_core::filterable::Filterable;
use azalea_inventory::{
    ItemStack as AzaleaStack, ItemStackData,
    components::{
        BannerPatternLayer, BannerPatterns, CustomName, Damage, DyedColor, EnchantmentGlintOverride, Enchantments, Lore as AzaleaLore, MapId,
        PotionContents, StoredEnchantments, SuspiciousStewEffect, SuspiciousStewEffects, Trim, WritableBookContent, WrittenBookContent,
    },
};
use azalea_registry::{
    DataRegistry,
    builtin::{ItemKind, MobEffect, Potion},
    data::{Enchantment, TrimMaterial, TrimPattern},
};

use super::{Stack, components::{self, apply}};
use crate::{chunks::banner, java::recorded::Registries};

pub struct Case {
    pub label: &'static str,
    pub azalea: AzaleaStack,
    pub wire: Stack,
    /// Whether the stack carries text components.
    pub text: bool,
}

fn compound(fields: Vec<(&str, Value)>) -> Value {
    Value::Compound(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

fn bedrock(fields: Vec<(&str, Value)>) -> BedrockStack {
    BedrockStack { network_id: 1, count: 1, nbt: Some(Nbt { name: String::new(), value: compound(fields) }), ..Default::default() }
}

fn of(kind: ItemKind) -> AzaleaStack {
    AzaleaStack::Present(ItemStackData::new(kind, 1))
}

fn registry(name: &str, entry: &str) -> u32 {
    Registries::load().unwrap().id(name, &format!("minecraft:{entry}")).unwrap()
}

fn pages(pages: &[&str]) -> Value {
    let page = |s: &str| compound(vec![("photoname", Value::String("".into())), ("text", Value::String(s.into()))]);
    Value::List(List { tag: 10, items: pages.iter().map(|p| page(p)).collect() })
}

/// One case per component the bridge sets, then the stacks that hold several.
pub fn cases() -> Vec<Case> {
    let sword = || of(ItemKind::DiamondSword);
    let (sharpness, unbreaking) = (components::java_enchantment_id(9).unwrap(), components::java_enchantment_id(17).unwrap());
    let ench = |levels: &[(i16, i16)]| {
        let item = |&(id, lvl): &(i16, i16)| compound(vec![("id", Value::Short(id)), ("lvl", Value::Short(lvl))]);
        Value::List(List { tag: 10, items: levels.iter().map(item).collect() })
    };
    let one = |kind, b: BedrockStack| apply(kind, 1, &b);
    let named = BedrockStack { custom_name: Some("Blade \u{1F600} \u{e9}".into()), ..bedrock(vec![]) };
    let lored = BedrockStack { lore: vec!["a".into(), "b".into()], ..bedrock(vec![]) };
    let banner_nbt = bedrock(vec![("Patterns", Value::List(List { tag: 10, items: vec![compound(vec![("Color", Value::Int(1)), ("Pattern", Value::String("cr".into()))])] }))]);
    let dye = banner::layers(&banner_nbt.nbt.as_ref().unwrap().value)[0].1 as i32;
    let trim = bedrock(vec![("Trim", compound(vec![("Material", Value::String("copper".into())), ("Pattern", Value::String("sentry".into()))]))]);
    let trim_wire = Trim {
        material: TrimMaterial::new_raw(registry("minecraft:trim_material", "copper") + 1),
        pattern: TrimPattern::new_raw(registry("minecraft:trim_pattern", "sentry") + 1),
    };
    let potion = |name: &str| PotionContents { potion: Some(Potion::from_str(&format!("minecraft:{name}")).unwrap()), ..PotionContents::new() };
    let filterable = |s: &str| Filterable { raw: s.to_owned(), filtered: None };
    let book = bedrock(vec![("pages", pages(&["hello", "two"])), ("title", Value::String("Saga".into())), ("author", Value::String("Me".into()))]);
    let case = |label, azalea, wire, text| Case { label, azalea, wire, text };
    let dyed = bedrock(vec![("customColor", Value::Int(0x0012_3456))]);
    vec![
        case("name", sword().with_component(CustomName { name: FormattedText::from("Blade \u{1F600} \u{e9}") }), one(ItemKind::DiamondSword, named), true),
        case("lore", sword().with_component(AzaleaLore { lines: vec![FormattedText::from("a"), FormattedText::from("b")] }), one(ItemKind::DiamondSword, lored), true),
        case("damage", sword().with_component(Damage { amount: 300 }), one(ItemKind::DiamondSword, bedrock(vec![("Damage", Value::Int(300))])), false),
        case("dye", of(ItemKind::LeatherHelmet).with_component(DyedColor { rgb: 0x0012_3456 }), one(ItemKind::LeatherHelmet, dyed), false),
        case(
            "enchanted book",
            of(ItemKind::EnchantedBook)
                .with_component(StoredEnchantments { enchantments: HashMap::from([(Enchantment::new_raw(sharpness), 3)]) })
                .with_component(EnchantmentGlintOverride { show_glint: true }),
            one(ItemKind::EnchantedBook, bedrock(vec![("ench", ench(&[(9, 3)]))])),
            false,
        ),
        case(
            "enchantments",
            sword().with_component(Enchantments { levels: HashMap::from([(Enchantment::new_raw(sharpness), 5)]) }),
            one(ItemKind::DiamondSword, bedrock(vec![("ench", ench(&[(9, 5)]))])),
            false,
        ),
        case(
            "banner",
            of(ItemKind::WhiteBanner).with_component(BannerPatterns {
                patterns: vec![BannerPatternLayer { pattern: registry("minecraft:banner_pattern", "cross") as i32 + 1, color: dye }],
            }),
            one(ItemKind::WhiteBanner, banner_nbt),
            false,
        ),
        case("map", of(ItemKind::FilledMap).with_component(MapId { id: 3 }), one(ItemKind::FilledMap, bedrock(vec![("map_uuid", Value::Long(3))])), false),
        case("trim", of(ItemKind::IronChestplate).with_component(trim_wire.clone()), one(ItemKind::IronChestplate, trim), false),
        case("potion", of(ItemKind::Potion).with_component(potion("night_vision")), one(ItemKind::Potion, BedrockStack { metadata: 5, ..bedrock(vec![]) }), false),
        case("arrow", of(ItemKind::TippedArrow).with_component(potion("long_invisibility")), one(ItemKind::TippedArrow, BedrockStack { metadata: 9, ..bedrock(vec![]) }), false),
        case(
            "stew",
            of(ItemKind::SuspiciousStew).with_component(SuspiciousStewEffects { effects: vec![SuspiciousStewEffect { effect: MobEffect::Blindness, duration: 140 }] }),
            one(ItemKind::SuspiciousStew, BedrockStack { metadata: 3, ..bedrock(vec![]) }),
            false,
        ),
        case(
            "book and quill",
            of(ItemKind::WritableBook).with_component(WritableBookContent { pages: vec![filterable("hello"), filterable("two")] }),
            one(ItemKind::WritableBook, book.clone()),
            false,
        ),
        case(
            "written book",
            of(ItemKind::WrittenBook).with_component(WrittenBookContent {
                title: filterable("Saga"),
                author: "Me".into(),
                generation: 0,
                pages: vec![Filterable { raw: FormattedText::from("hello"), filtered: None }, Filterable { raw: FormattedText::from("two"), filtered: None }],
                resolved: true,
            }),
            one(ItemKind::WrittenBook, book),
            true,
        ),
        case(
            "several",
            sword()
                .with_component(Damage { amount: 12 })
                .with_component(CustomName { name: FormattedText::from("Blade") })
                .with_component(AzaleaLore { lines: vec![FormattedText::from("x")] })
                .with_component(Enchantments { levels: HashMap::from([(Enchantment::new_raw(sharpness), 2), (Enchantment::new_raw(unbreaking), 3)]) })
                .with_component(trim_wire),
            one(
                ItemKind::DiamondSword,
                BedrockStack {
                    custom_name: Some("Blade".into()),
                    lore: vec!["x".into()],
                    ..bedrock(vec![("Damage", Value::Int(12)), ("ench", ench(&[(9, 2), (17, 3)])), ("Trim", compound(vec![("Material", Value::String("copper".into())), ("Pattern", Value::String("sentry".into()))]))])
                },
            ),
            true,
        ),
    ]
}

pub fn azalea_bytes(stack: &AzaleaStack) -> Vec<u8> {
    let mut bytes = Vec::new();
    stack.azalea_write(&mut bytes).unwrap();
    bytes
}

/// The stack as the bridge writes it.
pub fn wire_bytes(stack: &Stack) -> Vec<u8> {
    let mut out = Vec::new();
    Some(stack.clone()).write(&mut out);
    out
}

fn read(bytes: &[u8]) -> Stack {
    <Option<Stack>>::read(&mut &bytes[..]).unwrap().expect("a non-empty stack")
}

/// The stack without its text components, and those as components.
fn split(mut stack: Stack) -> (Stack, Vec<Component>) {
    let mut texts = Vec::new();
    texts.extend(stack.components.custom_name.take().map(|raw| Component::read(&mut &raw[..]).unwrap()));
    texts.extend(stack.components.get::<ItemName>().unwrap().map(|n| n.0));
    texts.extend(stack.components.get::<Lore>().unwrap().into_iter().flat_map(|l| l.0));
    texts.extend(stack.components.get::<WrittenBook>().unwrap().into_iter().flat_map(|b| b.pages.into_iter().map(|p| p.raw)));
    stack.components.extra.retain(|(id, _)| ![9, 11, 57].contains(id));
    stack.components.enchantments.sort_unstable();
    (stack, texts)
}

#[test]
fn every_stack_decodes_to_what_azalea_wrote() {
    for case in cases() {
        let (old, new) = (read(&azalea_bytes(&case.azalea)), read(&wire_bytes(&case.wire)));
        let (old, old_text) = split(old);
        let (new, new_text) = split(new);
        assert_eq!(new, old, "{}", case.label);
        assert_eq!(new_text.len(), old_text.len(), "{}", case.label);
        for (a, b) in new_text.iter().zip(&old_text) {
            assert_eq!(a.to_json(), b.to_json(), "{}", case.label);
        }
        assert_eq!(!new_text.is_empty(), case.text, "{}", case.label);
    }
}

/// The cases whose bytes must equal azalea's: no text, and one component (two come in acacia's id order, azalea's own).
pub fn byte_identical() -> Vec<Case> {
    cases().into_iter().filter(|c| !c.text && !["several", "enchanted book"].contains(&c.label)).collect()
}

#[test]
fn a_stack_without_text_is_written_byte_for_byte() {
    for case in byte_identical() {
        assert_eq!(wire_bytes(&case.wire), azalea_bytes(&case.azalea), "{}", case.label);
    }
}

#[test]
fn text_is_written_as_vanilla_does_with_modified_utf8_intact() {
    let case = cases().into_iter().find(|c| c.label == "name").unwrap();
    let mutf8 = [b"Blade ".as_slice(), &[0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80], b" ", &[0xC3, 0xA9]].concat();
    let contains = |bytes: &[u8]| bytes.windows(mutf8.len()).any(|w| w == mutf8);
    assert!(contains(&azalea_bytes(&case.azalea)) && contains(&wire_bytes(&case.wire)));
}
