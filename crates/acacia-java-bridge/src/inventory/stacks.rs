use std::collections::{HashMap, HashSet};

use acacia_bot::{Bot, proto::RawPacket, proto::nbt::Nbt, state::ItemStack as BedrockStack};
use acacia_java_proto::item::typed::BundleContents;

use super::held_data::{self, Lodestones};
use crate::items::{self, Stack};

/// A bundle can hold bundles; past this their contents are left out.
const MAX_NESTING: u8 = 4;

/// Bedrock stacks → Java stacks.
#[derive(Default)]
pub struct Stacks {
    unmapped: HashSet<String>,
    /// NBT the server's stacks have but acacia's predicted ones lack (a trade's enchanted book), by server stack id.
    tags: HashMap<i32, Nbt>,
    lodestones: Lodestones,
}

impl Stacks {
    pub fn java_at(&mut self, bot: &Bot, slot: Option<acacia_bot::items::SlotRef>) -> Option<Stack> {
        self.java(bot, slot?.stack(bot.state())?)
    }

    pub fn remember_tag(&mut self, stack_id: i32, nbt: Nbt) {
        self.tags.insert(stack_id, nbt);
    }

    pub fn observe(&mut self, packet: &RawPacket) {
        self.lodestones.observe(packet);
    }

    pub fn java(&mut self, bot: &Bot, stack: &BedrockStack) -> Option<Stack> {
        self.nested(bot, stack, 0)
    }

    fn nested(&mut self, bot: &Bot, stack: &BedrockStack, depth: u8) -> Option<Stack> {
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
                let mut java = items::components::apply(kind, stack.count.into(), stack);
                if name == "minecraft:lodestone_compass"
                    && let Some(tracker) = self.lodestones.tracker(bot, stack)
                {
                    java.components.set(&tracker);
                }
                if name.ends_with("bundle") && depth < MAX_NESTING {
                    let inside: Vec<_> = held_data::bundled(bot, stack).filter_map(|s| self.nested(bot, s, depth + 1)).collect();
                    if !inside.is_empty() {
                        java.components.set(&BundleContents(inside));
                    }
                }
                Some(java)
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
