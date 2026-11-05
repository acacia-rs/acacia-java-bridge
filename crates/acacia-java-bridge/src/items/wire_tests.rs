//! The item components the bridge sets, written by azalea and read back by hand with vanilla 26.3's codecs
//! (`DataComponents` lambdas, `DyedItemColor`, `ItemLore`, `ItemEnchantments`, `BannerPatternLayers`).

use std::collections::HashMap;

use acacia_bot::state::ItemStack as BedrockStack;
use azalea_buf::AzBuf;
use azalea_chat::FormattedText;
use azalea_inventory::{
    ItemStack, ItemStackData,
    components::{BannerPatternLayer, BannerPatterns, CustomName, Damage, DyedColor, EnchantmentGlintOverride, Enchantments, Lore, StoredEnchantments},
};
use azalea_registry::{DataRegistry, builtin::ItemKind, data::Enchantment};

use super::components::apply;
use crate::wire::Reader;

/// `minecraft:data_component_type` protocol ids in reports/registries.json of 26.3.
const DAMAGE: u32 = 3;
const CUSTOM_NAME: u32 = 6;
const LORE: u32 = 11;
const ENCHANTMENTS: u32 = 13;
const GLINT_OVERRIDE: u32 = 21;
const STORED_ENCHANTMENTS: u32 = 45;
const DYED_COLOR: u32 = 47;
const BANNER_PATTERNS: u32 = 74;
const DIAMOND_SWORD: u32 = 1050;

#[derive(Debug, PartialEq)]
enum Value {
    VarInt(u32),
    Int(i32),
    Bool(bool),
    Text(String),
    Texts(Vec<String>),
    Pairs(Vec<(u32, u32)>),
}

fn text(r: &mut Reader) -> String {
    r.plain_component().unwrap()
}

fn pairs(r: &mut Reader) -> Vec<(u32, u32)> {
    let n = r.var_int().unwrap();
    (0..n).map(|_| (r.var_int().unwrap(), r.var_int().unwrap())).collect()
}

/// One component value by its vanilla codec.
fn value(id: u32, r: &mut Reader) -> Value {
    match id {
        DAMAGE => Value::VarInt(r.var_int().unwrap()),
        DYED_COLOR => Value::Int(r.i32().unwrap()),
        GLINT_OVERRIDE => Value::Bool(r.bool().unwrap()),
        CUSTOM_NAME => Value::Text(text(r)),
        LORE => Value::Texts((0..r.var_int().unwrap()).map(|_| text(r)).collect()),
        ENCHANTMENTS | STORED_ENCHANTMENTS | BANNER_PATTERNS => Value::Pairs(pairs(r)),
        other => panic!("component {other} is not one the bridge sets"),
    }
}

/// `ItemStack.OPTIONAL_STREAM_CODEC`: count, item, then the patch (added count, removed count, entries).
fn read_stack(stack: &ItemStack) -> (u32, HashMap<u32, Value>) {
    let mut bytes = Vec::new();
    stack.azalea_write(&mut bytes).unwrap();
    let mut r = Reader::new(&bytes);
    assert_eq!(r.var_int().unwrap(), 1, "count");
    let item = r.var_int().unwrap();
    let (added, removed) = (r.var_int().unwrap(), r.var_int().unwrap());
    assert_eq!(removed, 0);
    let components: HashMap<u32, Value> = (0..added)
        .map(|_| {
            let id = r.var_int().unwrap();
            (id, value(id, &mut r))
        })
        .collect();
    assert!(r.is_empty(), "nothing after the patch");
    (item, components)
}

fn sword() -> ItemStack {
    ItemStack::Present(ItemStackData::new(ItemKind::DiamondSword, 1))
}

#[test]
fn the_components_the_bridge_sets_use_vanilla_widths() {
    let enchantment = Enchantment::new_raw(9);
    let stack = sword()
        .with_component(Damage { amount: 300 })
        .with_component(DyedColor { rgb: 0x0012_3456 })
        .with_component(CustomName { name: FormattedText::from("Blade") })
        .with_component(Lore { lines: vec![FormattedText::from("a"), FormattedText::from("b")] })
        .with_component(EnchantmentGlintOverride { show_glint: true })
        .with_component(Enchantments { levels: HashMap::from([(enchantment, 5)]) })
        .with_component(StoredEnchantments { enchantments: HashMap::from([(enchantment, 3)]) })
        .with_component(BannerPatterns { patterns: vec![BannerPatternLayer { pattern: 7, color: 14 }] });
    let (item, c) = read_stack(&stack);
    assert_eq!(item, DIAMOND_SWORD);
    assert_eq!(c[&DAMAGE], Value::VarInt(300));
    assert_eq!(c[&DYED_COLOR], Value::Int(0x0012_3456), "ByteBufCodecs.INT, four bytes, not a VarInt");
    assert_eq!(c[&CUSTOM_NAME], Value::Text("Blade".into()));
    assert_eq!(c[&LORE], Value::Texts(vec!["a".into(), "b".into()]));
    assert_eq!(c[&GLINT_OVERRIDE], Value::Bool(true));
    assert_eq!(c[&ENCHANTMENTS], Value::Pairs(vec![(9, 5)]), "holder registry id, VarInt level");
    assert_eq!(c[&STORED_ENCHANTMENTS], Value::Pairs(vec![(9, 3)]));
    assert_eq!(c[&BANNER_PATTERNS], Value::Pairs(vec![(7, 14)]), "holder id + 1, dye id");
}

#[test]
fn lore_stops_at_the_client_list_limit() {
    let bedrock = BedrockStack { network_id: 1, count: 1, lore: (0..300).map(|i| i.to_string()).collect(), ..Default::default() };
    let (_, c) = read_stack(&apply(sword(), &bedrock));
    let Value::Texts(lines) = &c[&LORE] else { panic!("no lore") };
    assert_eq!(lines.len(), 256);
}
