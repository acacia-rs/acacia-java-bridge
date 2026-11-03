//! The Bedrock player's inventory → Java's player container (id 0) and cursor; hotbar selection both ways; Java
//! clicks back as acacia moves (`clicks.rs`).

mod clicks;

use std::collections::HashSet;

use acacia_bot::{
    Bot,
    items::SlotRef,
    state::ItemStack as BedrockStack,
};
use azalea_inventory::{ItemStack, ItemStackData};
use azalea_protocol::packets::game::{
    ClientboundGamePacket, ServerboundGamePacket, c_container_set_content::ClientboundContainerSetContent,
    c_container_set_slot::ClientboundContainerSetSlot, c_set_cursor_item::ClientboundSetCursorItem,
    c_set_held_slot::ClientboundSetHeldSlot,
};
pub use clicks::{Move, run};

use crate::items;

/// Java's player container: crafting result and grid, armor, main, hotbar, offhand.
const SLOTS: i16 = 46;
const PLAYER_CONTAINER: i32 = 0;

pub enum Inbound {
    /// Not an inventory packet.
    NotMine,
    Handled,
    /// A click to carry out with [`run`]; the contents are resent after it.
    Move(Move),
}

pub struct InventorySync {
    /// Empty until the first full send, and again after a Java click (which changed the client's copy).
    sent: Vec<ItemStack>,
    sent_cursor: ItemStack,
    selected: Option<u8>,
    state_id: u32,
    drag: clicks::Drag,
    unmapped: HashSet<String>,
}

impl InventorySync {
    pub fn new() -> Self {
        Self {
            sent: Vec::new(),
            sent_cursor: ItemStack::Empty,
            selected: None,
            state_id: 0,
            drag: clicks::Drag::default(),
            unmapped: HashSet::new(),
        }
    }

    pub fn inbound(&mut self, packet: &ServerboundGamePacket, bot: &mut Bot) -> Inbound {
        match packet {
            ServerboundGamePacket::SetCarriedItem(p) => {
                self.selected = Some(p.slot as u8);
                if let Err(e) = bot.select_hotbar(p.slot as u8) {
                    tracing::debug!(error = %e, "hotbar selection");
                }
                Inbound::Handled
            }
            // TODO: other containers (chests, furnaces) once they open on the Java side
            ServerboundGamePacket::ContainerClick(p) if p.container_id == PLAYER_CONTAINER => {
                self.sent.clear();
                match clicks::parse(p, &mut self.drag) {
                    Some(m) => Inbound::Move(m),
                    None => Inbound::Handled,
                }
            }
            _ => Inbound::NotMine,
        }
    }

    pub fn poll(&mut self, bot: &Bot) -> Vec<ClientboundGamePacket> {
        let slots: Vec<_> = (0..SLOTS).map(|i| self.java_at(bot, clicks::slot(i))).collect();
        let cursor = self.java_at(bot, Some(SlotRef::Cursor));
        let mut out = Vec::new();
        if self.sent.is_empty() {
            self.state_id += 1;
            out.push(ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
                container_id: PLAYER_CONTAINER,
                state_id: self.state_id,
                items: slots.clone(),
                carried_item: cursor.clone(),
            }));
        } else {
            if slots != self.sent {
                self.state_id += 1;
            }
            for (slot, (now, before)) in slots.iter().zip(&self.sent).enumerate().filter(|(_, (a, b))| a != b) {
                tracing::trace!(slot, ?before, ?now, "inventory slot");
                out.push(ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
                    container_id: PLAYER_CONTAINER,
                    state_id: self.state_id,
                    slot: slot as u16,
                    item_stack: now.clone(),
                }));
            }
            if cursor != self.sent_cursor {
                out.push(ClientboundGamePacket::SetCursorItem(ClientboundSetCursorItem { contents: cursor.clone() }));
            }
        }
        (self.sent, self.sent_cursor) = (slots, cursor);
        let selected = bot.state().inventory.selected_hotbar_slot;
        if self.selected != Some(selected) {
            self.selected = Some(selected);
            out.push(ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot { slot: selected.into() }));
        }
        out
    }

    fn java_at(&mut self, bot: &Bot, slot: Option<SlotRef>) -> ItemStack {
        match slot.and_then(|s| s.stack(bot.state())) {
            Some(stack) => self.java(bot, stack),
            None => ItemStack::Empty,
        }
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
