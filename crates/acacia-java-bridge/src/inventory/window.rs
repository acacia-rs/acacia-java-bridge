use std::collections::HashMap;

use acacia_java_proto::{
    VarInt,
    server::play::containers::{ContainerSetContent, ContainerSetData, ContainerSetSlot},
};

use super::layout::Layout;
use crate::{items::Stack, java::io::Outgoing};

/// One Java window's contents as last sent; changes go out per slot.
pub struct WindowSync {
    pub id: i32,
    pub layout: Layout,
    /// Empty until the first full send, and again after a Java click (which changed the client's copy).
    sent: Vec<Option<Stack>>,
    sent_properties: HashMap<u16, u16>,
    state_id: i32,
}

impl WindowSync {
    pub fn new(id: i32, layout: Layout) -> Self {
        Self { id, layout, sent: Vec::new(), sent_properties: HashMap::new(), state_id: 0 }
    }

    pub fn resend(&mut self) {
        self.sent.clear();
    }

    pub fn diff(&mut self, slots: Vec<Option<Stack>>, cursor: &Option<Stack>) -> Vec<Outgoing> {
        let mut out = Vec::new();
        if self.sent.is_empty() {
            self.state_id += 1;
            out.push(ContainerSetContent { container: VarInt(self.id), state_id: VarInt(self.state_id), items: slots.clone(), carried: cursor.clone() }.into());
        } else if slots != self.sent {
            self.state_id += 1;
            for (slot, now) in slots.iter().enumerate().filter(|&(i, now)| *now != self.sent[i]) {
                out.push(ContainerSetSlot { container: VarInt(self.id), state_id: VarInt(self.state_id), slot: slot as i16, item: now.clone() }.into());
            }
        }
        self.sent = slots;
        out
    }

    /// Changed window properties (furnace progress) as `(id, value)`.
    pub fn diff_properties(&mut self, properties: Vec<(u16, u16)>) -> Vec<Outgoing> {
        let mut out = Vec::new();
        for (id, value) in properties {
            if self.sent_properties.insert(id, value) != Some(value) {
                out.push(ContainerSetData { container: VarInt(self.id), id: id as i16, value: value as i16 }.into());
            }
        }
        out
    }
}
