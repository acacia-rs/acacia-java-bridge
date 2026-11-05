use std::collections::HashSet;

use acacia_bot::{Bot, state::ItemStack as BedrockStack};
use azalea_inventory::{ItemStack, ItemStackData};

use crate::items;

/// Bedrock stacks → Java stacks.
#[derive(Default)]
pub struct Stacks {
    unmapped: HashSet<String>,
}

impl Stacks {
    pub fn java_at(&mut self, bot: &Bot, slot: Option<acacia_bot::items::SlotRef>) -> ItemStack {
        match slot.and_then(|s| s.stack(bot.state())) {
            Some(stack) => self.java(bot, stack),
            None => ItemStack::Empty,
        }
    }

    // TODO: book text
    pub fn java(&mut self, bot: &Bot, stack: &BedrockStack) -> ItemStack {
        if stack.is_empty() {
            return ItemStack::Empty;
        }
        let name = bot.state().items.name(stack.network_id).unwrap_or("?");
        match items::java(name, stack.metadata) {
            Some(kind) => items::components::apply(ItemStack::Present(ItemStackData::new(kind, stack.count.into())), stack),
            None => {
                if self.unmapped.insert(name.to_owned()) {
                    tracing::debug!(name, "no Java item");
                }
                ItemStack::Empty
            }
        }
    }
}
