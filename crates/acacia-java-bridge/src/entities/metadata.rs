//! Bedrock entity metadata → Java entity data: flags, names, item stacks, babies and variants.
//! Indices are Java 26.3's, counted down each type's superclass chain (azalea's generated `metadata.rs`).

use acacia_bot::{
    Bot,
    proto::types::{MetadataDictionaryItemKey as Key, MetadataFlags1 as Flag},
    state::Entity,
};
use azalea_chat::FormattedText;
use azalea_entity::{EntityDataItem, EntityDataValue, OptionalUnsignedInt, Pose};
use azalea_inventory::{ItemStack, ItemStackData};

use super::{PLAYER_ID, armor_stand, variants::Variants, villagers};
use crate::items;

const FLAGS: u8 = 0;
const CUSTOM_NAME: u8 = 2;
const NAME_VISIBLE: u8 = 3;
const POSE: u8 = 6;
const ITEM: u8 = 8;
const PLAYER_SKIN_PARTS: u8 = 16;
const BABY: u8 = 16;
const HEALTH: u8 = 9;
/// `AbstractChestedHorse`: the saddlebags on a donkey, mule or llama.
const CHESTED: u8 = 19;
const ALL_SKIN_PARTS: u8 = 0x7f;
/// `FireworkRocketEntity.DATA_ATTACHED_TO_TARGET`, after Entity's 0-7 and the rocket's item at 8.
const ROCKET_ATTACHED: u8 = 9;
const RIDER_REACH: f32 = 4.0;

/// Mobs whose index 16 is the baby flag (`AgeableMob` and `Zombie` both put it there).
const AGEABLE: &[&str] = &[
    "armadillo", "axolotl", "bee", "camel", "cat", "chicken", "cow", "donkey", "drowned", "fox", "frog", "goat", "hoglin", "horse", "husk",
    "llama", "mooshroom", "mule", "ocelot", "panda", "pig", "polar_bear", "rabbit", "sheep", "sniffer", "strider", "trader_llama", "turtle",
    "villager", "wandering_trader", "wolf", "zombie", "zombie_villager", "zombified_piglin",
];

/// Mounts: the client draws the rider's heart row from the vehicle's health, which Java only learns through entity data.
const MOUNTS: &[&str] = &["camel", "donkey", "horse", "llama", "mule", "pig", "skeleton_horse", "strider", "trader_llama", "zombie_horse"];

/// Whether `kind` (a Bedrock identifier) is a mount.
pub fn is_mount(kind: &str) -> bool {
    let name = kind.strip_prefix("minecraft:").unwrap_or(kind);
    MOUNTS.contains(&name.strip_suffix("_v2").unwrap_or(name))
}

/// The Java data for `e` as it stands now: the full set this module knows, to diff against what was sent.
pub fn of(e: &Entity, bot: &Bot, variants: &Variants) -> Vec<EntityDataItem> {
    let name = e.kind.strip_prefix("minecraft:").unwrap_or(&e.kind);
    let name = name.strip_suffix("_v2").unwrap_or(name);
    let flags = e.metadata.flags();
    let mut out = vec![item(FLAGS, EntityDataValue::Byte(base_flags(flags)))];
    if !e.is_player() {
        let custom = e.metadata.name_tag().filter(|n| !n.is_empty());
        out.push(item(CUSTOM_NAME, EntityDataValue::OptionalFormattedText(custom.map(|n| Box::new(FormattedText::from(n))))));
        out.push(item(NAME_VISIBLE, EntityDataValue::Boolean(custom.is_some() && flags.contains(Flag::ALWAYS_SHOW_NAMETAG))));
    }
    if let Some(pose) = pose(e, flags) {
        out.push(item(POSE, EntityDataValue::Pose(pose)));
    }
    if e.is_player() {
        out.push(item(PLAYER_SKIN_PARTS, EntityDataValue::Byte(ALL_SKIN_PARTS)));
    } else if e.kind == acacia_bot::state::ITEM_KIND {
        out.push(item(ITEM, EntityDataValue::ItemStack(e.item.as_ref().map_or(ItemStack::Empty, |s| stack(bot, s)))));
    } else {
        out.extend(mob(name, e, bot, flags, variants));
    }
    out
}

/// Only the items of `new` that differ from `old`.
pub fn changed(old: &[EntityDataItem], new: &[EntityDataItem]) -> Vec<EntityDataItem> {
    new.iter().filter(|n| !old.iter().any(|o| o == *n)).cloned().collect()
}

fn mob(name: &str, e: &Entity, bot: &Bot, flags: Flag, variants: &Variants) -> Vec<EntityDataItem> {
    let m = &e.metadata;
    let mut out = Vec::new();
    if AGEABLE.contains(&name) {
        out.push(item(BABY, EntityDataValue::Boolean(flags.contains(Flag::BABY))));
    }
    if MOUNTS.contains(&name) {
        out.extend(e.health().map(|h| item(HEALTH, EntityDataValue::Float(h))));
    }
    let bedrock_variant = m.int(Key::Variant);
    if matches!(name, "donkey" | "mule" | "llama" | "trader_llama") {
        out.push(item(CHESTED, EntityDataValue::Boolean(flags.contains(Flag::CHESTED))));
    }
    match name {
        "sheep" => {
            let sheared = if flags.contains(Flag::SHEARED) { 0x10 } else { 0 };
            out.push(item(18, EntityDataValue::Byte((m.color() as u8 & 0xf) | sheared)));
        }
        "cat" | "wolf" => {
            let tamed = flags.contains(Flag::TAMED);
            let tame_bits = u8::from(flags.contains(Flag::SITTING)) | if tamed { 4 } else { 0 };
            out.push(item(18, EntityDataValue::Byte(tame_bits)));
            let collar = EntityDataValue::Int(i32::from(m.int(Key::Color2) as i8).max(0));
            if name == "cat" {
                out.extend(variants.cat(bedrock_variant).map(|v| item(20, EntityDataValue::CatVariant(v))));
                out.extend(tamed.then(|| item(23, collar)));
            } else {
                out.extend(variants.wolf(bedrock_variant).map(|v| item(23, EntityDataValue::WolfVariant(v))));
                out.extend(tamed.then(|| item(21, collar)));
            }
        }
        "horse" => out.push(item(19, EntityDataValue::Int(bedrock_variant & 0xff | (m.int(Key::MarkVariant) & 0xff) << 8))),
        "armor_stand" => out.extend(armor_stand::data(e)),
        "fireworks_rocket" => out.extend(attached_rider(e, bot).map(|id| item(ROCKET_ATTACHED, EntityDataValue::OptionalUnsignedInt(OptionalUnsignedInt(Some(id)))))),
        "rabbit" => out.push(item(18, EntityDataValue::Int(bedrock_variant))),
        "villager" => out.extend(villagers::data(e).map(|d| item(19, EntityDataValue::VillagerData(d)))),
        "zombie_villager" => out.extend(villagers::data(e).map(|d| item(20, EntityDataValue::VillagerData(d)))),
        _ => {}
    }
    out
}

/// The Java client predicts a firework boost only from a rocket attached to the gliding player (see docs/DESIGN.md,
/// Elytra), so the player's rocket gets the player's id: BDS names the rider in the rocket's owner or target, else
/// any rocket within `RIDER_REACH` of a gliding player is theirs.
fn attached_rider(e: &Entity, bot: &Bot) -> Option<u32> {
    let me = &bot.state().player;
    let (owner, target) = (e.metadata.entity(Key::OwnerEid), e.metadata.entity(Key::TargetEid));
    let named = [owner, target].contains(&Some(me.runtime_entity_id as i64));
    let d = (e.position.x - me.position.x, e.position.y - me.position.y, e.position.z - me.position.z);
    let dist2 = d.0 * d.0 + d.1 * d.1 + d.2 * d.2;
    let near = bot.is_gliding() && dist2 < RIDER_REACH * RIDER_REACH;
    let off = std::env::var_os("ACACIA_NO_ROCKET_ATTACH").is_some();
    tracing::debug!(target: "entities", ?owner, ?target, named, near, gliding = bot.is_gliding(), dist = dist2.sqrt(), off, "rocket attach");
    (!off && (named || near)).then_some(PLAYER_ID.0 as u32)
}

fn base_flags(f: Flag) -> u8 {
    [(Flag::ONFIRE, 0x1), (Flag::SNEAKING, 0x2), (Flag::SPRINTING, 0x8), (Flag::INVISIBLE, 0x20), (Flag::GLIDING, 0x80)]
        .into_iter()
        .filter(|(bedrock, _)| f.contains(*bedrock))
        .fold(0, |acc, (_, java)| acc | java)
}

/// Java draws the sneaking and gliding models off the pose, not the flags.
fn pose(e: &Entity, f: Flag) -> Option<Pose> {
    if f.contains(Flag::GLIDING) {
        Some(Pose::FallFlying)
    } else if f.contains(Flag::SNEAKING) && e.is_player() {
        Some(Pose::Crouching)
    } else {
        e.is_player().then_some(Pose::Standing)
    }
}

pub(super) fn stack(bot: &Bot, s: &acacia_bot::state::ItemStack) -> ItemStack {
    let name = bot.state().items.name(s.network_id).unwrap_or("?");
    match items::java(name, s.metadata) {
        Some(kind) if !s.is_empty() => items::components::apply(ItemStack::Present(ItemStackData::new(kind, s.count.into())), s),
        _ => ItemStack::Empty,
    }
}

fn item(index: u8, value: EntityDataValue) -> EntityDataItem {
    EntityDataItem { index, value }
}
