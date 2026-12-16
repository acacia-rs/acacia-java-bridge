use std::collections::{HashMap, HashSet};

use acacia_bot::{Bot, proto::nbt::Nbt, state::ItemStack as BedrockStack};

use crate::items::{self, Stack};

/// Bedrock stacks → Java stacks.
#[derive(Default)]
pub struct Stacks {
    unmapped: HashSet<String>,
    /// NBT the server's stacks have but acacia's predicted ones lack (a trade's enchanted book), by server stack id.
    tags: HashMap<i32, Nbt>,
}

impl Stacks {
    pub fn java_at(&mut self, bot: &Bot, slot: Option<acacia_bot::items::SlotRef>) -> Option<Stack> {
        self.java(bot, slot?.stack(bot.state())?)
    }

    pub fn remember_tag(&mut self, stack_id: i32, nbt: Nbt) {
        self.tags.insert(stack_id, nbt);
    }

    pub fn java(&mut self, bot: &Bot, stack: &BedrockStack) -> Option<Stack> {
        if stack.is_empty() {
            return None;
        }
        let tagged;
        let stack = match stack.stack_network_id.and_then(|id| self.tags.get(&id)).filter(|_| stack.nbt.is_none()) {
            Some(nbt) => {
                tagged = BedrockStack { nbt: Some(nbt.clone()), ..stack.clone() };
                &tagged
            }
            None => stack,
        };
        let name = bot.state().items.name(stack.network_id).unwrap_or("?");
        match items::java(name, stack.metadata) {
            Some(kind) => {
                for key in items::unread_keys(stack) {
                    if self.unmapped.insert(format!("{name}/{key}")) {
                        tracing::warn!(name, key, "item data not sent to the Java client");
                    }
                }
                Some(items::components::apply(kind, stack.count.into(), stack))
            }
            None => {
                if self.unmapped.insert(name.to_owned()) {
                    tracing::debug!(name, "no Java item");
                }
                None
            }
        }
    }
}
