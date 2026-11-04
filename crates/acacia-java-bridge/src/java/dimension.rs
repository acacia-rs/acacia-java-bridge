//! Which Java dimension the Bedrock player is in. Heights differ per dimension (the overworld is 24 sections,
//! Java's nether 16 where Bedrock sends 8, padded by acacia-anvil), so the client needs the matching type.

use acacia_anvil::dimension::{JavaDimension, java_dimension};
use acacia_bot::Bot;
use acacia_world::Dimension;
use azalea_registry::{DataRegistry, data::DimensionKind, identifier::Identifier};

use super::recorded::Registries;

/// Positions above this are the placeholder BDS names when leaving the End, before the real teleport.
const PLACEHOLDER_Y: f32 = 4000.0;

pub const LEVELS: [&str; 3] = ["minecraft:overworld", "minecraft:the_nether", "minecraft:the_end"];

pub fn current(bot: &Bot) -> JavaDimension {
    java_dimension(Dimension::from_id(bot.state().player.dimension, 0))
}

/// A dimension change the Java client has not been told about yet, once the player's position is real.
pub fn changed(bot: &Bot, known: i32) -> bool {
    let player = &bot.state().player;
    player.dimension != known && player.position.y < PLACEHOLDER_Y
}

/// The bot has moved to another dimension and the client has not been switched yet.
pub fn pending(bot: &Bot, known: i32) -> bool {
    bot.state().player.dimension != known
}

pub fn identifier(dim: &JavaDimension) -> Identifier {
    Identifier::new(format!("minecraft:{}", dim.name))
}

pub fn kind(dim: &JavaDimension, registries: &Registries) -> anyhow::Result<DimensionKind> {
    Ok(DimensionKind::new_raw(registries.id("minecraft:dimension_type", &format!("minecraft:{}", dim.name))?))
}

pub fn sea_level(dim: &JavaDimension) -> i32 {
    match dim.name {
        "the_nether" => 32,
        "the_end" => 0,
        _ => 63,
    }
}
