use std::collections::HashMap;

use azalea_inventory::ItemStack;
use azalea_protocol::packets::game::{
    ClientboundGamePacket, c_container_set_content::ClientboundContainerSetContent,
    c_container_set_data::ClientboundContainerSetData, c_container_set_slot::ClientboundContainerSetSlot,
};

use super::layout::Layout;

/// One Java window's contents as last sent; changes go out per slot.
pub struct WindowSync {
    pub id: i32,
    pub layout: Layout,
    /// Empty until the first full send, and again after a Java click (which changed the client's copy).
    sent: Vec<ItemStack>,
    sent_properties: HashMap<u16, u16>,
    state_id: u32,
}

impl WindowSync {
    pub fn new(id: i32, layout: Layout) -> Self {
        Self { id, layout, sent: Vec::new(), sent_properties: HashMap::new(), state_id: 0 }
    }

    pub fn resend(&mut self) {
        self.sent.clear();
    }

    pub fn diff(&mut self, slots: Vec<ItemStack>, cursor: &ItemStack) -> Vec<ClientboundGamePacket> {
        let mut out = Vec::new();
        if self.sent.is_empty() {
            self.state_id += 1;
            out.push(ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent {
                container_id: self.id,
                state_id: self.state_id,
                items: slots.clone(),
                carried_item: cursor.clone(),
            }));
        } else if slots != self.sent {
            self.state_id += 1;
            for (slot, now) in slots.iter().enumerate().filter(|&(i, now)| *now != self.sent[i]) {
                out.push(ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot {
                    container_id: self.id,
                    state_id: self.state_id,
                    slot: slot as u16,
                    item_stack: now.clone(),
                }));
            }
        }
        self.sent = slots;
        out
    }

    /// Changed window properties (furnace progress) as `(id, value)`.
    pub fn diff_properties(&mut self, properties: Vec<(u16, u16)>) -> Vec<ClientboundGamePacket> {
        let mut out = Vec::new();
        for (id, value) in properties {
            if self.sent_properties.insert(id, value) != Some(value) {
                out.push(ClientboundGamePacket::ContainerSetData(ClientboundContainerSetData { container_id: self.id, id, value }));
            }
        }
        out
    }
}
