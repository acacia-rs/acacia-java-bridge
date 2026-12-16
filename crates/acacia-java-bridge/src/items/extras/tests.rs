use acacia_bot::proto::nbt::{List, Nbt};

use super::*;
use crate::registry::ItemKind;

fn compound(entries: Vec<(&str, Value)>) -> Value {
    Value::Compound(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

fn stack(metadata: u32, nbt: Option<Value>) -> BedrockStack {
    BedrockStack { network_id: 1, count: 1, metadata, nbt: nbt.map(|value| Nbt { name: String::new(), value }), ..Default::default() }
}

fn star() -> Value {
    compound(vec![
        ("FireworkColor", Value::ByteArray(vec![1])),
        ("FireworkFade", Value::ByteArray(vec![15])),
        ("FireworkFlicker", Value::Byte(0)),
        ("FireworkTrail", Value::Byte(1)),
        ("FireworkType", Value::Byte(3)),
    ])
}

fn raw(c: &Components, id: i32) -> Vec<u8> {
    c.extra.iter().find(|(have, _)| *have == id).map(|(_, v)| v.clone()).unwrap_or_default()
}

#[test]
fn firework_star_bytes_follow_the_explosion_codec() {
    let bedrock = stack(1, Some(compound(vec![("FireworksItem", star())])));
    let mut c = Components::default();
    apply("minecraft:firework_star", &bedrock, &mut c);
    // shape varint, colour list (red), fade list (white), trail, twinkle
    assert_eq!(raw(&c, 70), [3, 1, 0, 0xB3, 0x31, 0x2C, 1, 0, 0xF0, 0xF0, 0xF0, 1, 0]);
}

#[test]
fn rocket_bytes_follow_the_fireworks_codec() {
    let explosions = Value::List(List { tag: 10, items: vec![star()] });
    let nbt = compound(vec![("Fireworks", compound(vec![("Explosions", explosions), ("Flight", Value::Byte(2))]))]);
    let mut c = Components::default();
    apply("minecraft:firework_rocket", &stack(0, Some(nbt)), &mut c);
    let fireworks = c.get::<Fireworks>().unwrap().unwrap();
    assert_eq!((fireworks.flight_duration, fireworks.explosions.len()), (2, 1));
    assert_eq!(raw(&c, 71)[..3], [2, 1, 3]);
}

#[test]
fn goat_horn_aux_picks_the_instrument() {
    let mut c = Components::default();
    apply("minecraft:goat_horn", &stack(7, None), &mut c);
    let dream = INSTRUMENTS["dream"];
    assert_eq!(c.get::<InstrumentHolder>().unwrap(), Some(InstrumentHolder(dream)));
    assert_eq!(raw(&c, 63), [dream as u8 + 1]);
    let mut c = Components::default();
    apply("minecraft:goat_horn", &stack(9, None), &mut c);
    assert!(c.get::<InstrumentHolder>().unwrap().is_none());
}

#[test]
fn every_horn_is_a_java_instrument() {
    assert_eq!(INSTRUMENTS.len(), HORNS.len());
}

#[test]
fn ominous_bottle_aux_is_the_amplifier() {
    let mut c = Components::default();
    apply("minecraft:ominous_bottle", &stack(4, None), &mut c);
    assert_eq!(raw(&c, 65), [4]);
    let mut c = Components::default();
    apply("minecraft:ominous_bottle", &stack(5, None), &mut c);
    assert!(raw(&c, 65).is_empty());
}

#[test]
fn shield_base_is_the_java_dye_and_unbreakable_is_kept() {
    let nbt = compound(vec![("Base", Value::Int(1)), ("Unbreakable", Value::Byte(1))]);
    let mut c = Components::default();
    apply("minecraft:shield", &stack(0, Some(nbt)), &mut c);
    assert_eq!(raw(&c, 75), [14], "Bedrock red 1 is Java red 14");
    assert!(c.unbreakable);
}

#[test]
fn components_apply_wires_extras_in() {
    let bedrock = stack(0, Some(compound(vec![("FireworksItem", star()), ("customColor", Value::Int(-1))])));
    let stack = crate::items::components::apply(ItemKind::named("firework_star"), 1, &bedrock);
    assert!(stack.components.get::<FireworkExplosion>().unwrap().is_some());
    assert!(stack.components.get::<acacia_java_proto::item::typed::DyedColor>().unwrap().is_none());
}
