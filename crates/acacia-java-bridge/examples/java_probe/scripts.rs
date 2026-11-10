//! Scripted probe scenarios: seconds after play starts → action.

use azalea_inventory::operations::ClickType;
use azalea_protocol::packets::game::s_container_click::{HashedStack, ServerboundContainerClick};

mod chat;
mod containers;
mod dims;
mod ents;
mod frames;
mod fx;
mod gear;
mod hud;
mod paintings;
mod rides;
mod rides2;
mod shifts;
mod stations;
mod status;
use containers::{ANVIL, CARTOGRAPHY, ENCHANT, GRIND, ITEMS, LOOM, RENAME, SMITH, STONECUT};
use dims::{DIE, DIM, DIM_LOOP, END, END_EXIT, NETHER_SLOW};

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
    /// Right-click the centre of the north face.
    UseNorth([i32; 3]),
    /// Right-click the top face at the height of a brewing stand (7/8 of a block).
    UseStand([i32; 3]),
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
    /// A click on a trade offer: Java's offer number.
    Trade(u32),
    /// The beacon's confirm: primary and secondary Java mob effect ids.
    Beacon(u32, Option<u32>),
    /// The anvil's text box.
    Rename(&'static str),
    /// A finished book edit: the hotbar slot 0's pages, and the title when signing.
    EditBook(&'static [&'static str], Option<&'static str>),
    /// Face the newest mob and hit it.
    Attack,
    /// Face the newest mob and right-click it with the main hand.
    Interact,
    /// `UseItem` in the air with the main hand (false) or the offhand (true).
    UseItem(bool),
    /// Holds (or releases) sneak.
    Sneak(bool),
    /// Forward, sprint and jump held (or released): a camel's dash.
    Dash(bool),
}

impl Step {
    /// The window click a `Click`, `RightClick` or `Shift` step sends (the bridge ignores the predicted slots and cursor).
    pub fn container_click(&self) -> ServerboundContainerClick {
        let (container_id, slot_num, click_type, button_num) = match self {
            Step::Click(id, slot, click_type) => (*id, *slot, click_type.clone(), if matches!(click_type, ClickType::Swap) { 2 } else { 0 }),
            Step::Shift(id, slot) => (*id, *slot, ClickType::QuickMove, 0),
            Step::RightClick(id, slot) => (*id, *slot, ClickType::Pickup, 1),
            _ => unreachable!("not a window click"),
        };
        ServerboundContainerClick {
            container_id,
            state_id: 0,
            slot_num,
            button_num,
            click_type,
            changed_slots: Default::default(),
            carried_item: HashedStack(None),
        }
    }
}

/// Scenarios whose vehicle the Java client steers (the probe answers its `MoveVehicle` each tick).
pub fn drives(name: Option<&str>) -> bool {
    matches!(
        name,
        Some("rideboat" | "ridehorse" | "ridecarrot" | "ridestrider" | "ridecamel" | "ridedonkey" | "ridemule" | "rideboat2" | "rideboat2late" | "ridechest" | "rideboatdim" | "ridehorsedim")
    )
}

pub type Script = &'static [(u64, Step)];

pub fn script(name: Option<&str>) -> Script {
    match name {
        Some("chat") => chat::CHAT,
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
        Some("dimloop") => DIM_LOOP,
        Some("nether") => NETHER_SLOW,
        Some("end") => END,
        Some("endexit") => END_EXIT,
        Some("fight") => FIGHT,
        Some("hurt") => HURT,
        Some("fx") => fx::FX,
        Some("fxmore") => fx::FX_MORE,
        Some("fxblocks") => fx::FX_BLOCKS,
        Some("boats") => ents::BOATS,
        Some("stand") => ents::STAND,
        Some("standsneak") => ents::STAND_SNEAK,
        Some("paintsizes") => paintings::SIZES,
        Some("paintdim") => paintings::DIM,
        Some("status") => status::STATUS,
        Some("pickup") => status::PICKUP,
        Some("effects") => status::EFFECTS,
        Some("mapbanner") => status::MAP_BANNER,
        Some("deathplace") => status::DEATH_PLACE,
        Some("hud") => hud::HUD,
        Some("slots") => hud::SLOTS,
        Some("titletimes") => hud::TITLE_TIMES,
        Some("painting") => ents::PAINTING,
        Some("frames") => frames::FRAMES,
        Some("framemap") => frames::MAP,
        Some("framemapother") => frames::MAP_OTHER,
        Some("framemapheld") => frames::MAP_HELD,
        Some("framemapfar") => frames::MAP_FAR,
        Some("fall") => ents::FALL,
        Some("skulls") => ents::SKULLS,
        Some("hanging") => ents::HANGING,
        Some("chips") => ents::CHIPS,
        Some("rideboat") => rides::BOAT,
        Some("ridecart") => rides::CART,
        Some("ridehorse") => rides::HORSE,
        Some("ridepig") => rides::PIG,
        Some("ridecarrot") => rides2::PIG_CARROT,
        Some("ridestrider") => rides2::STRIDER,
        Some("ridecamel") => rides2::CAMEL,
        Some("ridedonkey") => rides2::DONKEY,
        Some("ridemule") => rides2::MULE,
        Some("ridellama") => rides2::LLAMA,
        Some("rideboat2") => rides2::BOAT_TWO,
        Some("rideboat2late") => rides2::BOAT_TWO_LATE,
        Some("ridechest") => rides2::CHEST_BOAT,
        Some("ridecartslope") => rides2::CART_SLOPE,
        Some("rideboatdim") => rides2::BOAT_DIM,
        Some("rideboatdeath") => rides2::BOAT_DEATH,
        Some("ridehorsedim") => rides2::HORSE_DIM,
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
        Some("brew") => stations::BREW,
        Some("brewshift") => stations::BREWSHIFT,
        Some("trade") => stations::TRADE,
        Some("librarian") => stations::LIBRARIAN,
        Some("beacon") => stations::BEACON,
        Some("beaconagain") => gear::BEACON_AGAIN,
        Some("book") => gear::BOOK,
        Some("gamemode") => gear::GAMEMODE,
        Some("trim") => gear::TRIM,
        Some("offhand") => gear::OFFHAND,
        Some("arrows") => gear::ARROWS,
        Some("librariancursor") => gear::LIBRARIAN_CURSOR,
        Some("sidesort") => hud::SORT,
        Some(shift) if shift.starts_with("shift") => shifts::named(shift),
        _ => &[],
    }
}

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
