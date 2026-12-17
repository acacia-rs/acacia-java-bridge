//! Items stored inside an item's own NBT, in Bedrock's save form (`Name`, `Count`, `Damage`, `tag`): a loaded
//! crossbow's `chargedItem`, a shulker box's `Items` and a bundle's `storage_item_component_content`.

use acacia_bot::{
    proto::nbt::{Nbt, Value},
    state::ItemStack as BedrockStack,
};
use acacia_java_proto::item::{
    Components,
    typed::{BundleContents, ChargedProjectiles, Container},
};

use super::{Stack, components};

/// `ItemContainerContents.MAX_SIZE`.
const MAX_SLOTS: usize = 256;

pub fn apply(item: &str, bedrock: &BedrockStack, c: &mut Components) {
    let Some(nbt) = bedrock.nbt.as_ref().map(|n| &n.value) else { return };
    if item == "minecraft:crossbow"
        && let Some(charged) = nbt.get("chargedItem").and_then(saved)
    {
        c.set(&ChargedProjectiles(vec![charged]));
    }
    // a bundle's own NBT has them only when saved (inside a shulker box) or just picked up
    if item.ends_with("bundle")
        && let Some(Value::List(list)) = nbt.get("storage_item_component_content")
    {
        let inside: Vec<Stack> = list.items.iter().filter_map(saved).collect();
        if !inside.is_empty() {
            c.set(&BundleContents(inside));
        }
    }
    if item.ends_with("shulker_box")
        && let Some(Value::List(list)) = nbt.get("Items")
    {
        let mut slots: Vec<Option<Stack>> = Vec::new();
        for entry in &list.items {
            let slot = number(entry, "Slot") as usize;
            let Some(stack) = saved(entry).filter(|_| slot < MAX_SLOTS) else { continue };
            slots.resize(slots.len().max(slot + 1), None);
            slots[slot] = Some(stack);
        }
        if !slots.is_empty() {
            c.set(&Container(slots));
        }
    }
}

fn number(nbt: &Value, key: &str) -> i32 {
    match nbt.get(key) {
        Some(Value::Byte(v)) => i32::from(*v),
        Some(Value::Short(v)) => i32::from(*v),
        Some(Value::Int(v)) => *v,
        _ => 0,
    }
}

/// A saved stack as Java's; `None` for an empty one or an item Java lacks.
fn saved(entry: &Value) -> Option<Stack> {
    let Some(Value::String(name)) = entry.get("Name") else { return None };
    let count = u16::try_from(number(entry, "Count")).ok().filter(|&c| c > 0)?;
    let metadata = u32::try_from(number(entry, "Damage")).unwrap_or(0);
    let kind = super::java(name, metadata)?;
    let tag = entry.get("tag").map(|tag| Nbt { name: String::new(), value: tag.clone() });
    let bedrock = BedrockStack { network_id: 1, count, metadata, ..BedrockStack::default() }.with_nbt(tag);
    Some(components::apply(kind, count.into(), &bedrock))
}
