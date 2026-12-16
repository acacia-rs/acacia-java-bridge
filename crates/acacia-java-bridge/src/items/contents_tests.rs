//! Byte-exact patches for the components of `nested`, `variants` and the held data. The layouts are the 26.3 jar's
//! stream codecs; each frame also goes through `tools/frame-audit.sh`, which has the jar decode and re-encode it.

use acacia_bot::{
    proto::nbt::{List, Nbt, Value},
    state::ItemStack as BedrockStack,
};
use acacia_java_proto::{
    Wire,
    actions::BlockPos,
    item::typed::{BundleContents, LodestoneTracker},
    server::play::containers::SetCursorItem,
};

use super::{Stack, components::apply, stack};
use crate::{
    java::{io::Outgoing, recorded::Registries},
    registry::{BlockKind, ItemKind},
};

fn compound(fields: &[(&str, Value)]) -> Value {
    Value::Compound(fields.iter().map(|(k, v)| ((*k).into(), v.clone())).collect())
}

fn list(items: Vec<Value>) -> Value {
    Value::List(List { tag: 10, items })
}

fn saved(name: &str, count: i8, extra: &[(&str, Value)]) -> Value {
    let mut fields = vec![("Name", Value::String(name.into())), ("Count", Value::Byte(count)), ("Damage", Value::Short(0))];
    fields.extend(extra.iter().cloned());
    compound(&fields)
}

fn bedrock(fields: &[(&str, Value)]) -> BedrockStack {
    let nbt = Nbt { name: String::new(), value: compound(fields) };
    BedrockStack { network_id: 1, count: 1, nbt: Some(nbt), ..BedrockStack::default() }
}

fn java(item: &str, stack: &BedrockStack) -> Stack {
    apply(ItemKind::named(item), 1, stack)
}

/// The stack's patch, after sending the stack through the frame tap for the jar to decode.
fn patch(stack: Stack) -> Vec<u8> {
    let mut patch = Vec::new();
    stack.components.write(&mut patch);
    let Outgoing::Frame(_) = Outgoing::from(SetCursorItem { item: Some(stack) });
    patch
}

fn var(value: i32) -> Vec<u8> {
    let mut out = Vec::new();
    acacia_java_proto::write_varint(value, &mut out);
    out
}

/// `ItemStackTemplate`: item, count, no added or removed components.
fn template(item: &str, count: u8) -> Vec<u8> {
    [var(ItemKind::named(item).0), vec![count, 0, 0]].concat()
}

#[test]
fn ominous_banner() {
    let registries = Registries::load().unwrap();
    let patterns: std::collections::HashMap<&str, u32> = registries.entries("minecraft:banner_pattern").collect();
    let layer = |name: &str, dye: u8| [var(patterns[format!("minecraft:{name}").as_str()] as i32 + 1), vec![dye]].concat();
    let mut want = vec![4, 0, 9, 0x0a, 0x08, 0, 9];
    want.extend(b"translate");
    want.extend([0, 30]);
    want.extend(b"block.minecraft.ominous_banner");
    want.extend([0, 12, 1, 18, 0, 1, 74, 74, 8]);
    for (name, dye) in [("rhombus", 9), ("stripe_bottom", 8), ("stripe_center", 7), ("border", 8), ("stripe_middle", 15), ("half_horizontal", 8), ("circle", 8), ("border", 15)] {
        want.extend(layer(name, dye));
    }
    assert_eq!(patch(java("white_banner", &bedrock(&[("Type", Value::Int(1))]))), want);
    assert_eq!(patch(java("white_banner", &bedrock(&[("Type", Value::Int(0))]))), [0, 0]);
}

#[test]
fn charged_crossbow() {
    let charged = bedrock(&[("chargedItem", saved("minecraft:arrow", 1, &[]))]);
    let want = [vec![1, 0, 51, 1], template("arrow", 1)].concat();
    assert_eq!(patch(java("crossbow", &charged)), want);
    let empty = bedrock(&[("chargedItem", saved("", 0, &[]))]);
    assert_eq!(patch(java("crossbow", &empty)), [0, 0]);
}

#[test]
fn shulker_box_slots() {
    let entry = |name, count, slot| saved(name, count, &[("Slot", Value::Byte(slot))]);
    let items = list(vec![entry("minecraft:diamond", 5, 0), entry("minecraft:iron_sword", 1, 2)]);
    let want = [vec![1, 0, 77, 3, 1], template("diamond", 5), vec![0, 1], template("iron_sword", 1)].concat();
    assert_eq!(patch(java("shulker_box", &bedrock(&[("Items", items)]))), want);
}

#[test]
fn bundle_contents() {
    let mut bundle = stack(ItemKind::named("bundle"), 1);
    bundle.components.set(&BundleContents(vec![stack(ItemKind::named("diamond"), 5)]));
    assert_eq!(patch(bundle), [vec![1, 0, 52, 1], template("diamond", 5)].concat());
}

/// The save form a bundle inside a shulker box keeps: 64 slots, the empty ones with no name.
#[test]
fn saved_bundle() {
    let inside = list(vec![saved("minecraft:diamond", 5, &[]), saved("", 0, &[]), saved("minecraft:apple", 3, &[])]);
    let want = [vec![1, 0, 52, 2], template("diamond", 5), template("apple", 3)].concat();
    assert_eq!(patch(java("bundle", &bedrock(&[("storage_item_component_content", inside)]))), want);
}

#[test]
fn lodestone_compass() {
    let mut compass = stack(ItemKind::named("compass"), 1);
    compass.components.set(&LodestoneTracker { target: Some(("minecraft:overworld".into(), BlockPos([0, -60, 2]))), tracked: true });
    let mut want = vec![1, 0, 69, 1, 19];
    want.extend(b"minecraft:overworld");
    want.extend([0, 0, 0, 0, 0, 0, 0x2f, 0xc4, 1]);
    assert_eq!(patch(compass), want);
}

#[test]
fn tropical_fish_bucket() {
    // a betty (large, pattern 4), light blue with pink
    let fish = bedrock(&[("Variant", Value::Int(1)), ("MarkVariant", Value::Int(4)), ("Color", Value::Byte(3)), ("Color2", Value::Byte(6))]);
    assert_eq!(patch(java("tropical_fish_bucket", &fish)), [3, 0, 95, 0x81, 0x08, 96, 3, 97, 6]);
}

#[test]
fn axolotl_bucket() {
    let axolotl = |colour: &str| bedrock(&[("ColorID", Value::String(format!("item.axolotlColor{colour}.name").into()))]);
    assert_eq!(patch(java("axolotl_bucket", &axolotl("Lucy"))), [1, 0, 111, 0]);
    assert_eq!(patch(java("axolotl_bucket", &axolotl("Blue"))), [1, 0, 111, 4]);
}

#[test]
fn adventure_blocks() {
    let names = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    let tool = BedrockStack {
        network_id: 1,
        count: 1,
        can_place_on: names(&["minecraft:grass_block"]),
        can_destroy: names(&["minecraft:stone", "minecraft:dirt", "minecraft:not_a_block"]),
        ..BedrockStack::default()
    };
    let block = |name: &str| var(BlockKind::named(name).0);
    let predicate = |blocks: &[&str]| {
        let mut ids: Vec<i32> = blocks.iter().map(|b| BlockKind::named(b).0).collect();
        ids.sort_unstable();
        [vec![1, 1, blocks.len() as u8 + 1], ids.into_iter().flat_map(var).collect(), vec![0; 4]].concat()
    };
    assert_eq!(block("stone"), [1]);
    let want = [vec![2, 0, 14], predicate(&["grass_block"]), vec![15], predicate(&["stone", "dirt"])].concat();
    assert_eq!(patch(java("stone_pickaxe", &tool)), want);
}
