//! The Bedrock player's inventory → Java's player container (id 0), and the hotbar selection both ways.

use std::collections::HashSet;

use acacia_bot::{Bot, state::ItemStack as BedrockStack};
use azalea_inventory::{ItemStack, ItemStackData};
use azalea_protocol::packets::game::{
    ClientboundGamePacket, ServerboundGamePacket, c_container_set_content::ClientboundContainerSetContent,
    c_container_set_slot::ClientboundContainerSetSlot, c_set_held_slot::ClientboundSetHeldSlot,
};

use crate::items;

/// Java's player container: crafting result and grid, armor, main, hotbar, offhand.
const SLOTS: usize = 46;
const ARMOR: usize = 5;
const MAIN: usize = 9;
const HOTBAR: usize = 36;
const OFFHAND: usize = 45;

pub struct InventorySync {
    /// Empty until the first full send, and again after a Java click (which changed the client's copy).
    sent: Vec<ItemStack>,
    selected: Option<u8>,
    state_id: u32,
    unmapped: HashSet<String>,
}

impl InventorySync {
    pub fn new() -> Self {
        Self { sent: Vec::new(), selected: None, state_id: 0, unmapped: HashSet::new() }
    }

    /// Handles the packets this module owns; false for others.
    pub fn inbound(&mut self, packet: &ServerboundGamePacket, bot: &mut Bot) -> bool {
        match packet {
            ServerboundGamePacket::SetCarriedItem(p) => {
                self.selected = Some(p.slot as u8);
                if let Err(e) = bot.select_hotbar(p.slot as u8) {
                    tracing::debug!(error = %e, "hotbar selection");
                }
            }
            // TODO: moving items (Bedrock ItemStackRequest); until then the move is undone
            ServerboundGamePacket::ContainerClick(_) => self.sent.clear(),
            _ => return false,
        }
        true
    }

    pub fn poll(&mut self, bot: &Bot) -> Vec<ClientboundGamePacket> {
        let slots = self.java_slots(bot);
        let mut out = Vec::new();
        if self.sent.is_empty() {
            self.state_id += 1;
            out.push(ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
                container_id: 0,
                state_id: self.state_id,
                items: slots.clone(),
                carried_item: ItemStack::Empty,
            }));
        } else if slots != self.sent {
            self.state_id += 1;
            for (slot, (now, before)) in slots.iter().zip(&self.sent).enumerate().filter(|(_, (a, b))| a != b) {
                tracing::trace!(slot, ?before, ?now, "inventory slot");
                out.push(ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
                    container_id: 0,
                    state_id: self.state_id,
                    slot: slot as u16,
                    item_stack: now.clone(),
                }));
            }
        }
        self.sent = slots;
        let selected = bot.state().inventory.selected_hotbar_slot;
        if self.selected != Some(selected) {
            self.selected = Some(selected);
            out.push(ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot { slot: selected.into() }));
        }
        out
    }

    fn java_slots(&mut self, bot: &Bot) -> Vec<ItemStack> {
        let inventory = &bot.state().inventory;
        let mut slots = vec![ItemStack::Empty; SLOTS];
        for (i, stack) in inventory.main.iter().enumerate().take(36) {
            slots[if i < 9 { HOTBAR + i } else { MAIN + i - 9 }] = self.java(bot, stack);
        }
        for (i, stack) in inventory.armor.iter().enumerate().take(4) {
            slots[ARMOR + i] = self.java(bot, stack);
        }
        slots[OFFHAND] = self.java(bot, &inventory.offhand);
        slots
    }

    // TODO: components (durability, enchantments, names, potion contents)
    fn java(&mut self, bot: &Bot, stack: &BedrockStack) -> ItemStack {
        if stack.is_empty() {
            return ItemStack::Empty;
        }
        let name = bot.state().items.name(stack.network_id).unwrap_or("?");
        match items::java(name, stack.metadata) {
            Some(kind) => ItemStack::Present(ItemStackData::new(kind, stack.count.into())),
            None => {
                if self.unmapped.insert(name.to_owned()) {
                    tracing::debug!(name, "no Java item");
                }
                ItemStack::Empty
            }
        }
    }
}
