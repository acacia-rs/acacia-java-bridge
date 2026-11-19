//! Java block actions → acacia's break and use. acacia's actions borrow the bot until the server answers, so
//! one runs nested in the play loop: other Java packets wait in a backlog, and an abort drops the break
//! (acacia sends `AbortBreak` for a dropped break).

use std::collections::VecDeque;

use acacia_bot::{ActionError, Bot, interact::Face};
use acacia_java_proto::actions::Hand;
use azalea_core::{direction::Direction, entity_id::MinecraftEntityId, position::BlockPos};
use azalea_protocol::packets::game::{
    ClientboundGamePacket, ServerboundGamePacket, c_block_changed_ack::ClientboundBlockChangedAck,
    s_interact::InteractionHand, s_player_action::Action as PlayerAction,
};

use crate::{
    entities::EntitySync,
    java::{
        entity_in::{EntityIn, Incoming},
        io::Inbox,
    },
};

pub enum Action {
    Break(BlockPos),
    /// Right-click on a face, at a point relative to the block's minimum corner: places the held block, or
    /// interacts (doors, containers).
    Use(BlockPos, Face, [f32; 3]),
    /// A right-click with the offhand: acknowledged only.
    OffhandIgnored,
}

/// The action a packet asks for, with the sequence number the client waits to have acknowledged.
pub fn action(packet: &ServerboundGamePacket) -> Option<(Action, u32)> {
    match packet {
        ServerboundGamePacket::PlayerAction(p) if p.action == PlayerAction::StartDestroyBlock => {
            Some((Action::Break(p.pos), p.seq))
        }
        // BDS uses only the held slot (docs/DESIGN.md, Offhand use): the click is acknowledged, not repeated as a main-hand one
        ServerboundGamePacket::UseItemOn(p) if p.hand == InteractionHand::OffHand => Some((Action::OffhandIgnored, p.seq)),
        ServerboundGamePacket::UseItemOn(p) => {
            let (pos, hit) = (p.block_hit.block_pos, p.block_hit.location);
            let click = [hit.x - pos.x as f64, hit.y - pos.y as f64, hit.z - pos.z as f64].map(|c| c as f32);
            Some((Action::Use(pos, face(p.block_hit.direction), click), p.seq))
        }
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
    let pos = BlockPos::new(block[0], block[1], block[2]);
    Some((if attack { Action::Break(pos) } else { Action::Use(pos, face(facing), [0.5; 3]) }, 0))
}

/// Runs `action` to the server's answer (or the client's abort), then acknowledges `seq`. Java packets that
/// arrive meanwhile go to `backlog`.
pub async fn run(
    bot: &mut Bot,
    (action, seq): (Action, u32),
    inbox: &mut Inbox,
    backlog: &mut VecDeque<Incoming>,
) -> ClientboundGamePacket {
    let started = std::time::Instant::now();
    let result = match action {
        Action::OffhandIgnored => Ok(()),
        Action::Break(pos) => {
            let breaking = bot.break_block(array(pos));
            tokio::pin!(breaking);
            loop {
                tokio::select! {
                    done = &mut breaking => break done,
                    packet = inbox.recv() => match packet {
                        Some(Ok(Incoming::Packet(ServerboundGamePacket::PlayerAction(p)))) if p.action == PlayerAction::AbortDestroyBlock => break Ok(()),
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
        Action::Use(pos, face, _) if opens(bot, pos) => bot.use_item_on_block(array(pos), face).await,
        Action::Use(pos, face, click) => match bot.place_block_at(array(pos), face, click).await {
            // nothing held, or a door, chest, button...: a plain click, which the server takes as a use
            Err(ActionError::NotPossible(why)) => {
                tracing::debug!(why, "not a placement");
                bot.use_item_on_block(array(pos), face).await
            }
            placed => placed,
        },
    };
    let ms = started.elapsed().as_millis() as u64;
    match result {
        Ok(()) => tracing::debug!(seq, ms, "block action done"),
        Err(e) => tracing::debug!(seq, ms, error = %e, "block action failed"),
    }
    ClientboundGamePacket::BlockChangedAck(ClientboundBlockChangedAck { seq })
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
fn opens(bot: &mut Bot, pos: BlockPos) -> bool {
    if bot.controls().is_some_and(|c| c.sneak) {
        return false;
    }
    bot.block_name(array(pos)).is_some_and(|name| USED.iter().any(|used| name.ends_with(used)))
}

fn array(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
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
    use azalea_core::position::Vec3;
    use azalea_protocol::packets::game::s_use_item_on::{BlockHit, ServerboundUseItemOn};

    use super::*;

    fn use_on(hand: InteractionHand) -> ServerboundGamePacket {
        let block_hit = BlockHit { block_pos: BlockPos::new(1, 2, 3), direction: Direction::Up, location: Vec3 { x: 1.5, y: 3.0, z: 3.5 }, inside: false, world_border: false };
        ServerboundGamePacket::UseItemOn(ServerboundUseItemOn { hand, block_hit, seq: 7 })
    }

    #[test]
    fn an_offhand_click_is_acknowledged_not_repeated() {
        assert!(matches!(action(&use_on(InteractionHand::OffHand)), Some((Action::OffhandIgnored, 7))));
        assert!(matches!(action(&use_on(InteractionHand::MainHand)), Some((Action::Use(..), 7))));
    }
}
