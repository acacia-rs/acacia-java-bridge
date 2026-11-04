//! The recipe data a Java client needs for workstation screens: the stonecutter's options per input item and the
//! items each smithing slot accepts, both built from the Bedrock server's recipe book.

use std::collections::HashMap;

use acacia_bot::{
    Bot,
    state::{Ingredient, RecipeKind},
};
use azalea_protocol::{
    common::recipe::{Ingredient as JavaIngredient, ItemSlotDisplay, SlotDisplayData},
    packets::game::{
        ClientboundGamePacket,
        c_update_recipes::{ClientboundUpdateRecipes, RecipePropertySet, SelectableRecipe, SingleInputEntry},
    },
};
use azalea_registry::{HolderSet, builtin::ItemKind, identifier::Identifier};

use crate::items;

/// Stonecutter options in the book's order, which is the order `Bot::stonecutter_choices` lists them in for
/// each input: Java's screen and the bridge then agree on what button `n` means.
pub fn update(bot: &Bot) -> ClientboundGamePacket {
    let book = bot.state().recipes.book();
    let stonecutter_recipes = book
        .iter()
        .filter(|r| r.block == "stonecutter" && r.inputs.len() == 1)
        .filter_map(|r| {
            let Ingredient::Item { name, metadata, .. } = &r.inputs[0] else { return None };
            let input = items::java(name, metadata.unwrap_or(0).max(0) as u32)?;
            let result = items::java(bedrock_name(bot, r.outputs.first()?.network_id)?, 0)?;
            Some(SingleInputEntry {
                input: JavaIngredient { allowed: HolderSet::Direct { contents: vec![input] } },
                recipe: SelectableRecipe { option_display: SlotDisplayData::Item(ItemSlotDisplay { item: result }) },
            })
        })
        .collect();
    ClientboundGamePacket::UpdateRecipes(ClientboundUpdateRecipes { item_sets: smithing_sets(bot), stonecutter_recipes })
}

fn bedrock_name(bot: &Bot, network_id: i32) -> Option<&str> {
    bot.state().items.name(network_id)
}

/// The items accepted as smithing template, base and addition.
fn smithing_sets(bot: &Bot) -> HashMap<Identifier, RecipePropertySet> {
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
            let accepted: Vec<ItemKind> =
                items::all().filter(|(bedrock, _)| smithing.iter().any(|r| r.inputs[slot].accepts(bedrock, 0))).map(|(_, kind)| kind).collect();
            (Identifier::new(format!("minecraft:smithing_{name}")), RecipePropertySet { items: accepted })
        })
        .collect()
}
