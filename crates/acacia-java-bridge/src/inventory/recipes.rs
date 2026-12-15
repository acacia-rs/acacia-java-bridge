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
use azalea_registry::{Registry, builtin::ItemKind};

use crate::items;

fn id(kind: ItemKind) -> VarInt {
    VarInt(kind.to_u32() as i32)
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
    use std::collections::HashMap;

    use azalea_buf::AzBufVar;
    use azalea_protocol::{
        common::recipe::{Ingredient as JavaIngredient, ItemSlotDisplay, SlotDisplayData},
        packets::{
            ProtocolPacket,
            game::{
                ClientboundGamePacket,
                c_update_recipes::{ClientboundUpdateRecipes, RecipePropertySet, SelectableRecipe, SingleInputEntry},
            },
        },
    };
    use azalea_registry::{HolderSet, identifier::Identifier};

    use super::*;
    use crate::java::io::Outgoing;

    /// What master sent: azalea's packet, with one property set (a map azalea orders by hash) and two options.
    #[test]
    fn the_frame_is_what_azalea_wrote() {
        let (stick, plank, stone) = (ItemKind::Stick, ItemKind::OakPlanks, ItemKind::Stone);
        let old = ClientboundGamePacket::UpdateRecipes(ClientboundUpdateRecipes {
            item_sets: HashMap::from([(Identifier::new("minecraft:smithing_base"), RecipePropertySet { items: vec![stick, plank] })]),
            stonecutter_recipes: [(stone, stick), (plank, stone)]
                .into_iter()
                .map(|(input, result)| SingleInputEntry {
                    input: JavaIngredient { allowed: HolderSet::Direct { contents: vec![input] } },
                    recipe: SelectableRecipe { option_display: SlotDisplayData::Item(ItemSlotDisplay { item: result }) },
                })
                .collect(),
        });
        let mut want = Vec::new();
        old.id().azalea_write_var(&mut want).unwrap();
        old.write(&mut want).unwrap();
        let ours = UpdateRecipes {
            property_sets: vec![PropertySet { key: "minecraft:smithing_base".into(), items: vec![id(stick), id(plank)] }],
            stonecutter: vec![
                StonecutterOption { input: vec![id(stone)], result: id(stick) },
                StonecutterOption { input: vec![id(plank)], result: id(stone) },
            ],
        };
        let Outgoing::Frame(got) = ours.into();
        assert_eq!(got, want);
    }
}
