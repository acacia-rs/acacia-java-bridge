//! Held items and worn armour (Bedrock `MobEquipment` / `MobArmorEquipment`, kept by acacia) → Java `SetEquipment`.
//! A saddle is an entity flag in Bedrock but an equipment slot in Java, and the client only steers a saddled mount.

use acacia_bot::{Bot, proto::types::MetadataFlags1 as Flag, state::Entity};
use azalea_core::entity_id::MinecraftEntityId;
use azalea_inventory::{ItemStack, ItemStackData, components::EquipmentSlot};
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_set_equipment::{ClientboundSetEquipment, EquipmentSlots},
};
use azalea_registry::builtin::ItemKind;

use super::metadata::stack;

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
pub fn changed(id: MinecraftEntityId, old: &Slots, new: &Slots) -> Option<ClientboundGamePacket> {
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
    Some(ClientboundGamePacket::SetEquipment(ClientboundSetEquipment { entity_id: id, slots: EquipmentSlots { slots } }))
}
