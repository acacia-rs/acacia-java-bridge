//! Java block actions → acacia's break and use. acacia's actions borrow the bot until the server answers, so
//! one runs nested in the play loop: other Java packets wait in a backlog, and an abort drops the break
//! (acacia sends `AbortBreak` for a dropped break).

use std::collections::VecDeque;

use acacia_bot::{ActionError, Bot, interact::Face};
use acacia_java_proto::{
    actions::{Action as ActionKind, BlockChangedAck, Direction as WireDirection, Hand},
    VarInt,
    ids::play::clientbound as id,
};
use azalea_core::{direction::Direction, entity_id::MinecraftEntityId};

use crate::{
    entities::EntitySync,
    java::{
        control_in::Control,
        entity_in::{EntityIn, Incoming},
        io::{Inbox, Outgoing},
    },
};

pub enum Action {
    Break([i32; 3]),
    /// Right-click on a face, at a point relative to the block's minimum corner: places the held block, or
    /// interacts (doors, containers).
    Use([i32; 3], Face, [f32; 3]),
    /// A right-click with the offhand: acknowledged only.
    OffhandIgnored,
}

/// The action a packet asks for, with the sequence number the client waits to have acknowledged.
pub fn action(packet: &Control) -> Option<(Action, u32)> {
    match packet {
        Control::Action(p) if p.action == ActionKind::StartDestroy => Some((Action::Break(p.pos.0), p.sequence as u32)),
        // BDS uses only the held slot (docs/DESIGN.md, Offhand use): the click is acknowledged, not repeated as a main-hand one
        Control::UseItemOn(p) if p.hand == Hand::Off => Some((Action::OffhandIgnored, p.sequence as u32)),
        Control::UseItemOn(p) => Some((Action::Use(p.pos.0, wire_face(p.face), p.click), p.sequence as u32)),
        _ => None,
    }
}

/// A click on an item frame entity: Bedrock's frame is a block, so it becomes a use (an item in, a turn) or a break of
/// that block, with no sequence to acknowledge (0 is below any the client predicts).
pub fn frame_action(packet: &EntityIn, entities: &EntitySync) -> Option<(Action, u32)> {
    let (id, attack) = match packet {
        EntityIn::Attack(p) => (p.entity.0, true),
        EntityIn::Interact(p) if p.hand == Hand::Main => (p.entity.0, false),
        _ => return None,
    };
    let (block, facing) = entities.frame_block(MinecraftEntityId(id))?;
    Some((if attack { Action::Break(block) } else { Action::Use(block, face(facing), [0.5; 3]) }, 0))
}

/// Runs `action` to the server's answer (or the client's abort), then acknowledges `seq`. Java packets that
/// arrive meanwhile go to `backlog`.
pub async fn run(
    bot: &mut Bot,
    (action, seq): (Action, u32),
    inbox: &mut Inbox,
    backlog: &mut VecDeque<Incoming>,
) -> Outgoing {
    let started = std::time::Instant::now();
    let result = match action {
        Action::OffhandIgnored => Ok(()),
        Action::Break(pos) => {
            let breaking = bot.break_block(pos);
            tokio::pin!(breaking);
            loop {
                tokio::select! {
                    done = &mut breaking => break done,
                    packet = inbox.recv() => match packet {
                        Some(Ok(Incoming::Control(Control::Action(p)))) if p.action == ActionKind::AbortDestroy => break Ok(()),
                        Some(Ok(packet)) => backlog.push_back(packet),
                        // the play loop sees the closed or failed connection on its next read
                        _ => break Ok(()),
                    },
                }
            }
        }
        // the client's own raycast hit: acacia's search for a visible point refuses some the client allows
        // (into a one-block hole at an angle)
        // the server opens a chest instead of placing against it; acacia would wait for the placement and retry
        Action::Use(pos, face, _) if opens(bot, pos) => bot.use_item_on_block(pos, face).await,
        Action::Use(pos, face, click) => match bot.place_block_at(pos, face, click).await {
            // nothing held, or a door, chest, button...: a plain click, which the server takes as a use
            Err(ActionError::NotPossible(why)) => {
                tracing::debug!(why, "not a placement");
                bot.use_item_on_block(pos, face).await
            }
            placed => placed,
        },
    };
    let ms = started.elapsed().as_millis() as u64;
    match result {
        Ok(()) => tracing::debug!(seq, ms, "block action done"),
        Err(e) => tracing::debug!(seq, ms, error = %e, "block action failed"),
    }
    Outgoing::acacia(id::BLOCK_CHANGED_ACK, &BlockChangedAck { sequence: VarInt(seq as i32) })
}

/// Bedrock blocks a right-click uses rather than places against, by name suffix.
// TODO: complete against Bedrock's block behaviours (decorated pots, cauldrons, jukeboxes, ...)
const USED: &[&str] = &[
    "chest", "barrel", "furnace", "smoker", "hopper", "dispenser", "dropper", "crafting_table", "shulker_box",
    "anvil", "enchanting_table", "brewing_stand", "door", "trapdoor", "fence_gate", "button", "lever", "bed",
    "noteblock", "repeater", "comparator", "cartography_table", "loom", "stonecutter_block", "grindstone",
    "smithing_table", "beacon", "lectern", "crafter", "frame",
];

/// Whether a right-click on the block at `pos` uses it: an interactive block, and the player isn't sneaking.
fn opens(bot: &mut Bot, pos: [i32; 3]) -> bool {
    if bot.controls().is_some_and(|c| c.sneak) {
        return false;
    }
    bot.block_name(pos).is_some_and(|name| USED.iter().any(|used| name.ends_with(used)))
}

fn wire_face(direction: WireDirection) -> Face {
    match direction {
        WireDirection::Down => Face::Down,
        WireDirection::Up => Face::Up,
        WireDirection::North => Face::North,
        WireDirection::South => Face::South,
        WireDirection::West => Face::West,
        WireDirection::East => Face::East,
    }
}

fn face(direction: Direction) -> Face {
    match direction {
        Direction::Down => Face::Down,
        Direction::Up => Face::Up,
        Direction::North => Face::North,
        Direction::South => Face::South,
        Direction::West => Face::West,
        Direction::East => Face::East,
    }
}

#[cfg(test)]
mod tests {
    use acacia_java_proto::actions::UseItemOn;

    use super::*;

    fn use_on(hand: Hand) -> Control {
        Control::UseItemOn(UseItemOn { hand, pos: acacia_java_proto::actions::BlockPos([1, 2, 3]), face: WireDirection::Up, click: [0.5, 0.0, 0.5], sequence: 7, ..Default::default() })
    }

    #[test]
    fn an_offhand_click_is_acknowledged_not_repeated() {
        assert!(matches!(action(&use_on(Hand::Off)), Some((Action::OffhandIgnored, 7))));
        assert!(matches!(action(&use_on(Hand::Main)), Some((Action::Use([1, 2, 3], Face::Up, [0.5, 0.0, 0.5]), 7))));
    }
}
