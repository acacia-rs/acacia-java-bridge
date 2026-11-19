//! Held items and worn armour (Bedrock `MobEquipment` / `MobArmorEquipment`, kept by acacia) → Java `SetEquipment`.
//! A saddle is an entity flag in Bedrock but an equipment slot in Java, and the client only steers a saddled mount.

use acacia_bot::{Bot, proto::types::MetadataFlags1 as Flag, state::Entity};
use acacia_java_proto::{
    VarInt,
    server::play::entities::status::{EquipmentSlot as WireSlot, SetEquipment},
};
use azalea_core::entity_id::MinecraftEntityId;
use azalea_inventory::{ItemStack, ItemStackData, components::EquipmentSlot};
use azalea_registry::builtin::ItemKind;

use super::{metadata::stack, packets};
use crate::java::io::Outgoing;

pub type Slots = Vec<(EquipmentSlot, ItemStack)>;

/// Every slot Bedrock reports for `e`, empty ones included so a removed item is cleared.
pub fn of(e: &Entity, bot: &Bot) -> Slots {
    let mut slots = Slots::new();
    if let Some(eq) = e.equipment.as_deref() {
        let [head, chest, legs, feet] = &eq.armor;
        slots = [
            (EquipmentSlot::Mainhand, &eq.main_hand),
            (EquipmentSlot::Offhand, &eq.off_hand),
            (EquipmentSlot::Head, head),
            (EquipmentSlot::Chest, chest),
            (EquipmentSlot::Legs, legs),
            (EquipmentSlot::Feet, feet),
            (EquipmentSlot::Body, &eq.body),
        ]
        .into_iter()
        .map(|(slot, s)| (slot, stack(bot, s)))
        .collect();
    }
    if !e.is_player() {
        slots.push((EquipmentSlot::Saddle, saddle(e.metadata.flags().contains(Flag::SADDLED))));
    }
    slots
}

fn saddle(worn: bool) -> ItemStack {
    if worn { ItemStack::Present(ItemStackData::new(ItemKind::Saddle, 1)) } else { ItemStack::Empty }
}

/// The packet for the slots of `new` that differ from `old` (a slot `old` never held counts as empty).
pub fn changed(id: MinecraftEntityId, old: &Slots, new: &Slots) -> Option<Outgoing> {
    let slots: Slots = new
        .iter()
        .filter(|(slot, item)| old.iter().find(|(s, _)| s == slot).map_or(&ItemStack::Empty, |(_, i)| i) != item)
        .cloned()
        .collect();
    if slots.is_empty() {
        return None;
    }
    let saddle = slots.iter().any(|(s, i)| *s == EquipmentSlot::Saddle && *i != ItemStack::Empty);
    tracing::debug!(target: "ride", id = id.0, slots = slots.len(), saddle, "equipment changed");
    let slots = slots.iter().map(|(slot, item)| (wire_slot(*slot), packets::stack(item))).collect();
    Some(SetEquipment { entity: VarInt(id.0), slots }.into())
}

fn wire_slot(slot: EquipmentSlot) -> WireSlot {
    match slot {
        EquipmentSlot::Mainhand => WireSlot::MainHand,
        EquipmentSlot::Offhand => WireSlot::OffHand,
        EquipmentSlot::Feet => WireSlot::Feet,
        EquipmentSlot::Legs => WireSlot::Legs,
        EquipmentSlot::Chest => WireSlot::Chest,
        EquipmentSlot::Head => WireSlot::Head,
        EquipmentSlot::Body => WireSlot::Body,
        EquipmentSlot::Saddle => WireSlot::Saddle,
    }
}
