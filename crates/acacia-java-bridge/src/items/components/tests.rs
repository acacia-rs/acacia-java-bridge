use super::*;

#[test]
fn every_bedrock_enchantment_has_a_java_id() {
    assert_eq!(IDS.len(), ENCHANTMENTS.len());
}

#[test]
fn every_banner_pattern_has_a_java_id() {
    for (_, java) in banner::PATTERNS {
        assert!(BANNER_PATTERNS.contains_key(java), "{java}");
    }
}

#[test]
fn loom_result_layers_become_a_component() {
    use acacia_bot::proto::nbt::{List, Nbt, Value};
    let layer = Value::Compound(vec![("Color".into(), Value::Int(1)), ("Pattern".into(), Value::String("cr".into()))]);
    let nbt = Nbt { name: String::new(), value: Value::Compound(vec![("Patterns".into(), Value::List(List { tag: 10, items: vec![layer] }))]) };
    let stack = BedrockStack { network_id: 1, count: 1, nbt: Some(nbt), ..Default::default() };
    assert_eq!(banner_layers(&stack), vec![BannerLayer { pattern: BANNER_PATTERNS["cross"], color: 14 }]);
}

#[test]
fn damage_needs_durability_and_stays_below_max() {
    assert_eq!(damage(ItemKind::named("diamond_sword"), 10), Some(10));
    assert_eq!(damage(ItemKind::named("diamond_sword"), 5000), Some(1560));
    assert_eq!(damage(ItemKind::named("diamond_sword"), 0), None);
    assert_eq!(damage(ItemKind::named("dirt"), 3), None);
}

#[test]
fn lore_stops_at_the_client_list_limit() {
    let bedrock = BedrockStack { network_id: 1, count: 1, lore: (0..300).map(|i| i.to_string()).collect(), ..Default::default() };
    let lore = apply(ItemKind::named("diamond_sword"), 1, &bedrock).components.get::<Lore>().unwrap().unwrap();
    assert_eq!(lore.0.len(), MAX_LORE_LINES);
}
