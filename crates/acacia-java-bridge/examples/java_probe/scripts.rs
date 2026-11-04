//! Scripted probe scenarios: seconds after play starts → action.

use azalea_inventory::operations::ClickType;

#[derive(Debug)]
pub enum Step {
    Keys(bool),
    /// Prints the chunk traffic since the previous report.
    Report,
    ReportSpawn,
    Command(&'static str),
    Break([i32; 3]),
    /// Right-click the centre of the top face.
    Use([i32; 3]),
    /// The death screen's button.
    Respawn,
    /// A left click in a window (0 is the player's inventory): window id, slot.
    Click(i32, i16, ClickType),
    /// A right click (one item off the cursor) in a window: window id, slot.
    RightClick(i32, i16),
    Close(i32),
    /// A screen button (enchanting option, stonecutter recipe): window id, button.
    Button(i32, u32),
    /// A shift-click in a window: window id, slot.
    Shift(i32, i16),
    /// The anvil's text box.
    Rename(&'static str),
    /// Face the newest mob and hit it.
    Attack,
}

pub type Script = &'static [(u64, Step)];

pub fn script(name: Option<&str>) -> Script {
    match name {
        Some("walk") => WALK,
        Some("dig") => DIG,
        Some("edit") => EDIT,
        Some("bes") => BES,
        Some("die") => DIE,
        Some("blast") => BLAST,
        Some("inv") => INV,
        Some("chest") => CHEST,
        Some("furnace") => FURNACE,
        Some("craft") => CRAFT,
        Some("dim") => DIM,
        Some("end") => END,
        Some("endexit") => END_EXIT,
        Some("fight") => FIGHT,
        Some("hurt") => HURT,
        Some("fx") => FX,
        Some("mobs") => MOBS,
        Some("items") => ITEMS,
        Some("anvil") => ANVIL,
        Some("rename") => RENAME,
        Some("enchant") => ENCHANT,
        Some("grind") => GRIND,
        Some("smith") => SMITH,
        Some("stonecut") => STONECUT,
        Some("loom") => LOOM,
        Some("cartography") => CARTOGRAPHY,
        _ => &[],
    }
}

/// A damaged, enchanted sword in hotbar 0: the window dump shows Damage and Enchantments components.
const ITEMS: Script = &[
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 diamond_sword 1 120")),
    (4, Step::Command("enchant @s sharpness 3")),
    (5, Step::Command("enchant @s unbreaking 2")),
    (6, Step::Click(0, 36, ClickType::Pickup)),
    (7, Step::Click(0, 36, ClickType::Pickup)),
];

/// A damaged sword and two diamonds in an anvil two blocks south: repair (hotbar 1 and 2 are Java 31 and 32), then
/// rename and take the result.
const ANVIL: Script = &[
    (3, Step::Command("xp 30L @s")),
    (3, Step::Command("setblock 0 -60 2 anvil")),
    (3, Step::Command("give @s diamond_sword 1 900")),
    (3, Step::Command("give @s diamond 2")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 31)),
    (8, Step::Shift(1, 32)),
    (10, Step::Click(1, 2, ClickType::Pickup)),
    (11, Step::Click(1, 3, ClickType::Pickup)),
    (12, Step::Rename("Excalibur")),
];

/// A sword alone in an anvil (hotbar 1 is Java 31), renamed, the result taken with number key 3 (a Swap click is sent with button 2): its name should show in the result
/// slot and on the stack that lands in the inventory.
const RENAME: Script = &[
    (3, Step::Command("xp 30L @s")),
    (3, Step::Command("setblock 0 -60 2 anvil")),
    (3, Step::Command("give @s diamond_sword")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 31)),
    (8, Step::Rename("Excalibur")),
    (10, Step::Click(1, 2, ClickType::Swap)),
];

/// A sword and lapis in an enchanting table ringed by bookshelves (hotbar 1 and 2 are Java 30 and 31), option 0 clicked.
/// Shift-clicks: sword 30, lapis 31.
const ENCHANT: Script = &[
    (3, Step::Command("xp 30L @s")),
    (2, Step::Command("fill -2 -60 1 2 -59 3 bookshelf")),
    (2, Step::Command("fill -1 -60 4 1 -59 4 bookshelf")),
    (3, Step::Command("fill -1 -60 1 1 -59 3 air")),
    (3, Step::Command("setblock 0 -60 2 enchanting_table")),
    (3, Step::Command("give @s diamond_sword")),
    (3, Step::Command("give @s lapis_lazuli 3")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 30)),
    (8, Step::Shift(1, 31)),
    (10, Step::Button(1, 0)),
];

/// An enchanted sword in a grindstone (hotbar 0 is Java 30): disenchant, take.
const GRIND: Script = &[
    (3, Step::Command("setblock 0 -60 2 grindstone")),
    (3, Step::Command("replaceitem entity @s slot.hotbar 0 diamond_sword 1 100")),
    (4, Step::Command("enchant @s sharpness 3")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 30)),
    (9, Step::Click(1, 2, ClickType::Pickup)),
];

/// A smithing table with a netherite upgrade (template, sword, ingot are hotbar 1-3, Java 32-34), result taken.
const SMITH: Script = &[
    (3, Step::Command("setblock 0 -60 2 smithing_table")),
    (3, Step::Command("give @s netherite_upgrade_smithing_template")),
    (3, Step::Command("give @s diamond_sword")),
    (3, Step::Command("give @s netherite_ingot")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 32)),
    (8, Step::Shift(1, 33)),
    (9, Step::Shift(1, 34)),
    (11, Step::Click(1, 3, ClickType::Pickup)),
];

/// Stone in a stonecutter (hotbar 1 is Java 30), the second recipe picked and taken.
const STONECUT: Script = &[
    (3, Step::Command("setblock 0 -60 2 stonecutter_block")),
    (3, Step::Command("give @s cobblestone 4")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 30)),
    (9, Step::Button(1, 1)),
    (11, Step::Click(1, 1, ClickType::Pickup)),
];

/// A white banner and a red dye in a loom (hotbar 1 and 2 are Java 32 and 33), a pattern picked and taken.
/// Shift-clicks: banner 32, dye 33.
const LOOM: Script = &[
    (3, Step::Command("setblock 0 -60 2 loom")),
    (3, Step::Command("give @s banner 1 15")),
    (3, Step::Command("give @s red_dye")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 32)),
    (8, Step::Shift(1, 33)),
    (10, Step::Button(1, 0)),
    (12, Step::Click(1, 3, ClickType::Pickup)),
];

/// A map in a cartography table (hotbar 1 and 2 are Java 31 and 32): the table's copy of it.
const CARTOGRAPHY: Script = &[
    (3, Step::Command("setblock 0 -60 2 cartography_table")),
    (3, Step::Command("give @s map")),
    (3, Step::Command("give @s paper")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Shift(1, 31)),
    (8, Step::Shift(1, 32)),
];

/// Dies, then respawns: the bridge should answer with a Java respawn (undecodable #84 for azalea), a teleport
/// and the chunks again.
const DIE: Script = &[(4, Step::Command("kill")), (7, Step::Respawn)];

/// To the Nether and back: a Java respawn into the nether (type, short column), then the overworld again.
/// To the End and back. The overworld teleport follows the End exit's placeholder position (y 32767).
const END: Script = &[
    (4, Step::Command("execute in the_end run tp @s 100 50 0")),
    (14, Step::Command("execute in overworld run tp @s 0 -60 0")),
    (24, Step::Command("execute in the_end run tp @s 100 50 0")),
];

/// Falls through an end portal: the real End exit, which names y 32767 before the credits and the overworld spawn.
const END_EXIT: Script = &[
    (4, Step::Command("execute in the_end run tp @s 0 75 0")),
    (8, Step::Command("execute in the_end run fill -1 70 -1 1 70 1 end_portal")),
];

const DIM: Script = &[
    (4, Step::Command("execute in nether run tp @s 30 70 30")),
    (14, Step::Command("execute in overworld run tp @s 0 -60 0")),
];

/// Moves the scene's dirt from hotbar slot 0 (Java 36) into the main inventory (Java 9), then shift-clicks it back.
const INV: Script = &[
    (4, Step::Click(0, 36, ClickType::Pickup)),
    (5, Step::Click(0, 9, ClickType::Pickup)),
    (7, Step::Click(0, 9, ClickType::QuickMove)),
];

/// A chest with cobblestone two blocks south, opened; its first stack shift-clicked out, then closed.
const CHEST: Script = &[
    (3, Step::Command("setblock 0 -60 2 chest")),
    (4, Step::Command("replaceitem block 0 -60 2 slot.container 0 cobblestone 5")),
    (5, Step::Use([0, -60, 2])),
    (7, Step::Click(1, 0, ClickType::QuickMove)),
    (9, Step::Close(1)),
];

/// Two planks into the 2x2 grid's left column, the four sticks clicked onto the cursor and put in hotbar slot 2.
const CRAFT: Script = &[
    (3, Step::Command("give @s oak_planks 2")),
    (4, Step::Click(0, 37, ClickType::Pickup)),
    (5, Step::RightClick(0, 1)),
    (5, Step::RightClick(0, 3)),
    (7, Step::Click(0, 0, ClickType::Pickup)),
    (8, Step::Click(0, 38, ClickType::Pickup)),
];

/// A lit furnace two blocks south smelting iron, open long enough to watch its progress.
const FURNACE: Script = &[
    (3, Step::Command("setblock 0 -60 2 furnace")),
    (4, Step::Command("replaceitem block 0 -60 2 slot.container 0 raw_iron 3")),
    (4, Step::Command("replaceitem block 0 -60 2 slot.container 1 coal 2")),
    (5, Step::Use([0, -60, 2])),
];

/// A cow hit bare-handed (it survives) and the player hurt: hurt animations with the direction of the attacker.
const HURT: Script = &[
    (3, Step::Command("summon cow ~ ~ ~2")),
    (5, Step::Attack),
    (6, Step::Attack),
    (8, Step::Command("damage @s 1")),
];

/// A chicken two blocks south, hit with strength: hurt animation, health, death event, then its removal.
const FIGHT: Script = &[
    (3, Step::Command("effect @s strength 60 5 true")),
    (3, Step::Command("summon chicken ~ ~ ~2")),
    (5, Step::Attack),
    (6, Step::Attack),
    (7, Step::Attack),
    (9, Step::Command("damage @s 2")),
];

/// Sounds and particles from the server: a block broken by command, a hurt cow, a named sound, two particles
/// and a TNT blast. Prints each `Sound`, `LevelParticles` and `LevelEvent` the bridge sends.
const FX: Script = &[
    (4, Step::Command("setblock 0 -61 2 air destroy")),
    (5, Step::Command("summon cow ~ ~ ~4")),
    (6, Step::Command("damage @e[type=cow,c=1] 1")),
    (6, Step::Command("kill @e[type=cow,c=1]")),
    (6, Step::Command("setblock 1 -61 2 stone")),
    (7, Step::Command("setblock 1 -61 2 air destroy")),
    (7, Step::Command("playsound mob.pig.say @a")),
    (8, Step::Command("particle minecraft:heart_particle ~ ~2 ~")),
    (8, Step::Command("particle minecraft:villager_happy ~ ~2 ~")),
    (9, Step::Command("summon tnt ~ ~ ~6")),
];

/// Entity metadata: a baby cow, a named sheep, a cat and a rabbit; killing the sheep drops its wool and mutton.
/// Prints `spawn <id> <type>` then the `entity data` the bridge sends for each id.
const MOBS: Script = &[
    (3, Step::Command("summon cow ~ ~ ~3 0 0 minecraft:entity_born")),
    (3, Step::Command("summon sheep ~2 ~ ~3 0 0 minecraft:entity_spawned Dolly")),
    (3, Step::Command("summon cat ~-2 ~ ~3")),
    (3, Step::Command("summon rabbit ~-3 ~ ~3")),
    (5, Step::Command("kill @e[type=sheep]")),
];

/// Primed TNT two blocks south: the blast should push the player (a motion packet for entity 1).
const BLAST: Script = &[(4, Step::Command("summon tnt ~ ~ ~2"))];

/// Breaks the grass two blocks south of spawn, then places the held block on the grass beside the hole (the
/// hole's floor is barely in sight from spawn).
const DIG: Script = &[(4, Step::Break([0, -61, 2])), (7, Step::Use([1, -61, 2]))];

const WALK: Script =
    &[(4, Step::Keys(true)), (7, Step::Keys(false)), (8, Step::ReportSpawn), (9, Step::Command("say hello from java"))];
// TODO: a plain chat line too (ServerboundChat needs the last-seen bookkeeping)

/// Scripted answers for tools/formtest-pack: pick the second button, say yes, fill in the custom form, close the last.
pub fn form_reply(form: &serde_json::Value) -> Option<serde_json::Value> {
    use serde_json::json;
    let id = &form["id"];
    if form["op"] != "open" {
        return None;
    }
    Some(match form["type"].as_str()? {
        "simple" if form["title"] == "Close me" => json!({ "id": id, "close": true }),
        "simple" => json!({ "id": id, "button": 1 }),
        "modal" => json!({ "id": id, "modal": true }),
        _ => json!({ "id": id, "values": ["bob", false, 12, 0] }),
    })
}

/// Break and place with traffic reports around each: a single change must not resend its 3x3 columns.
const EDIT: Script = &[
    (4, Step::Report),
    (5, Step::Break([0, -61, 2])),
    (7, Step::Report),
    (8, Step::Use([1, -61, 2])),
    (10, Step::Report),
    (11, Step::Command("fill 15 -61 0 16 -61 1 stone")),
    (13, Step::Report),
];

/// Block entities placed by command: the chunk (or an update) should carry them.
const BES: Script = &[
    (4, Step::Report),
    (5, Step::Command("setblock 3 -60 3 standing_sign")),
    (5, Step::Command("setblock 5 -60 3 standing_banner")),
    (5, Step::Command("setblock 7 -60 3 bed")),
    (5, Step::Command("setblock 9 -60 3 flower_pot")),
    (5, Step::Command("setblock 11 -60 3 skull")),
    (8, Step::Report),
];
