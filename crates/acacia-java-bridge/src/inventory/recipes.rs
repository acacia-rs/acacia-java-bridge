//! The recipe data a Java client needs for workstation screens: the stonecutter's options per input item and the
//! items each smithing slot accepts, both built from the Bedrock server's recipe book.

use acacia_bot::{
    Bot,
    state::{Ingredient, RecipeKind},
};
use acacia_java_proto::{
    VarInt,
    server::play::session::{PropertySet, StonecutterOption, UpdateRecipes},
};
use crate::{items, registry::ItemKind};

fn id(kind: ItemKind) -> VarInt {
    VarInt(kind.0)
}

/// Stonecutter options in the book's order, which is the order `Bot::stonecutter_choices` lists them in for
/// each input: Java's screen and the bridge then agree on what button `n` means.
pub fn update(bot: &Bot) -> UpdateRecipes {
    let book = bot.state().recipes.book();
    let stonecutter = book
        .iter()
        .filter(|r| r.block == "stonecutter" && r.inputs.len() == 1)
        .filter_map(|r| {
            let Ingredient::Item { name, metadata, .. } = &r.inputs[0] else { return None };
            let input = items::java(name, metadata.unwrap_or(0).max(0) as u32)?;
            let result = items::java(bedrock_name(bot, r.outputs.first()?.network_id)?, 0)?;
            Some(StonecutterOption { input: vec![id(input)], result: id(result) })
        })
        .collect();
    UpdateRecipes { property_sets: smithing_sets(bot), stonecutter }
}

fn bedrock_name(bot: &Bot, network_id: i32) -> Option<&str> {
    bot.state().items.name(network_id)
}

/// The items accepted as smithing template, base and addition.
fn smithing_sets(bot: &Bot) -> Vec<PropertySet> {
    let smithing: Vec<_> = bot
        .state()
        .recipes
        .book()
        .iter()
        .filter(|r| matches!(r.kind, RecipeKind::SmithingTransform | RecipeKind::SmithingTrim) && r.inputs.len() == 3)
        .collect();
    ["template", "base", "addition"]
        .into_iter()
        .enumerate()
        .map(|(slot, name)| {
            let items = items::all().filter(|(bedrock, _)| smithing.iter().any(|r| r.inputs[slot].accepts(bedrock, 0))).map(|(_, kind)| id(kind)).collect();
            PropertySet { key: format!("minecraft:smithing_{name}"), items }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipe_items_are_item_registry_ids() {
        assert_eq!((id(ItemKind::named("air")), id(ItemKind::named("stone"))), (VarInt(0), VarInt(1)));
    }
}
