//! Held items and worn armour (Bedrock `MobEquipment` / `MobArmorEquipment`, kept by acacia) → Java `SetEquipment`.

use acacia_bot::{Bot, state::Entity};
use azalea_core::entity_id::MinecraftEntityId;
use azalea_inventory::{ItemStack, components::EquipmentSlot};
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_set_equipment::{ClientboundSetEquipment, EquipmentSlots},
};

use super::metadata::stack;

pub type Slots = Vec<(EquipmentSlot, ItemStack)>;

/// Every slot Bedrock reports for `e`, empty ones included so a removed item is cleared.
pub fn of(e: &Entity, bot: &Bot) -> Slots {
    let Some(eq) = e.equipment.as_deref() else { return Vec::new() };
    let [head, chest, legs, feet] = &eq.armor;
    [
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
    .collect()
}

/// The packet for the slots of `new` that differ from `old` (a slot `old` never held counts as empty).
pub fn changed(id: MinecraftEntityId, old: &Slots, new: &Slots) -> Option<ClientboundGamePacket> {
    let slots: Slots = new
        .iter()
        .filter(|(slot, item)| old.iter().find(|(s, _)| s == slot).map_or(&ItemStack::Empty, |(_, i)| i) != item)
        .cloned()
        .collect();
    (!slots.is_empty()).then(|| ClientboundGamePacket::SetEquipment(ClientboundSetEquipment { entity_id: id, slots: EquipmentSlots { slots } }))
}
