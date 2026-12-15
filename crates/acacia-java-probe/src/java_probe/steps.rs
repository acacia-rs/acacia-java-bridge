//! What each scripted `Step` sends.

use acacia_java_client::Link;
use acacia_java_proto::actions::{Action, Attack, BlockPos, Direction, Hand, Interact, PlayerAction, UseItem, UseItemOn};
use acacia_java_proto::entity::LpVec3;
use acacia_java_proto::packets::{ChatCommand, ContainerButtonClick, MovePlayerPos, MovePlayerRot, PlayerInput, RenameItem, SelectTrade, SetBeacon};
use acacia_java_proto::server::play::containers::{ContainerClose, EditBook};
use acacia_java_proto::server::play::session::{ClientAction, ClientCommand};
use acacia_java_proto::{VarInt, Wire, ids::play::serverbound as to};
use anyhow::{Context, bail};

use crate::commands;
use crate::scripts::Step;
use crate::wire::Raw;

const FORWARD: u8 = 1;
const JUMP: u8 = 16;
const SHIFT: u8 = 32;
const SPRINT: u8 = 64;

/// What the steps aim at: where the server put the player, the mobs seen and whether sneak is held.
#[derive(Default)]
pub struct Aim {
    pub spawn: Option<[f64; 3]>,
    pub mobs: Vec<(i32, [f64; 3])>,
    pub sneaking: bool,
}

pub fn put(link: &Link, id: i32, body: &impl Wire) -> anyhow::Result<()> {
    if !link.send(id, body) {
        bail!("the connection is closed");
    }
    Ok(())
}

/// The facing that puts the crosshair on `at` from the player's eyes.
fn aim_at(me: [f64; 3], at: [f64; 3]) -> (f32, f32) {
    let (dx, dz, dy) = (at[0] - me[0], at[2] - me[2], at[1] + 0.5 - (me[1] + 1.62));
    ((-dx.atan2(dz)).to_degrees() as f32, (-dy.atan2(dx.hypot(dz))).to_degrees() as f32)
}

fn look(link: &Link, y_rot: f32, x_rot: f32) -> anyhow::Result<()> {
    put(link, to::MOVE_PLAYER_ROT, &MovePlayerRot { y_rot, x_rot, flags: 0 })
}

fn block_hit(link: &Link, [x, y, z]: [i32; 3], step: &Step) -> anyhow::Result<()> {
    let (north, stand) = (matches!(step, Step::UseNorth(_)), matches!(step, Step::UseStand(_)));
    let (dy, dz) = if north { (0.5, 0.0) } else if stand { (0.875, 0.5) } else { (1.0, 0.5) };
    let face = if north { Direction::North } else { Direction::Up };
    let hit = UseItemOn { hand: Hand::Main, pos: BlockPos([x, y, z]), face, click: [0.5, dy, dz], inside: false, world_border: false, sequence: 2 };
    put(link, to::USE_ITEM_ON, &hit)
}

/// Sends `step`; `Step::Report` is the caller's.
pub fn send(link: &Link, step: &Step, aim: &mut Aim) -> anyhow::Result<()> {
    match step {
        Step::Report => {}
        Step::Keys(forward) => {
            put(link, to::PLAYER_INPUT, &PlayerInput { flags: if *forward { FORWARD } else { 0 } })?;
            look(link, 0.0, 0.0)?;
        }
        Step::ReportSpawn => {
            let [x, y, z] = aim.spawn.context("no spawn teleport")?;
            put(link, to::MOVE_PLAYER_POS, &MovePlayerPos { x, y, z, flags: 0 })?;
        }
        Step::Command(command) => put(link, to::CHAT_COMMAND, &ChatCommand { command: (*command).into() })?,
        Step::Signed(command, signatures) => put(link, to::CHAT_COMMAND_SIGNED, &Raw(commands::signed_body(command, *signatures)))?,
        Step::Break(pos) => put(link, to::PLAYER_ACTION, &PlayerAction { action: Action::StartDestroy, pos: BlockPos(*pos), face: Direction::Up, sequence: 1 })?,
        Step::Use(pos) | Step::UseNorth(pos) | Step::UseStand(pos) => block_hit(link, *pos, step)?,
        Step::Respawn => put(link, to::CLIENT_COMMAND, &ClientCommand { action: ClientAction::PerformRespawn })?,
        Step::Attack | Step::Interact => {
            let me = aim.spawn.context("no spawn teleport")?;
            let near = |m: &&(_, [f64; 3])| ((m.1[0] - me[0]).hypot(m.1[2] - me[2]) * 1000.0) as i64;
            let picked = if matches!(step, Step::Attack) { aim.mobs.last() } else { aim.mobs.iter().min_by_key(near) };
            let (entity, at) = *picked.context("no mob to attack")?;
            println!("attack {entity} at {}", crate::report::vec3(at));
            let (yaw, pitch) = aim_at(me, at);
            look(link, yaw, pitch)?;
            match step {
                Step::Attack => put(link, to::ATTACK, &Attack { entity: VarInt(entity) })?,
                _ => put(link, to::INTERACT, &Interact { entity: VarInt(entity), hand: Hand::Main, location: LpVec3([0.0; 3]), secondary: aim.sneaking })?,
            }
        }
        Step::UseItem(off) => put(link, to::USE_ITEM, &UseItem { hand: if *off { Hand::Off } else { Hand::Main }, sequence: VarInt(3), y_rot: 0.0, x_rot: 0.0 })?,
        Step::Close(container) => put(link, to::CONTAINER_CLOSE, &ContainerClose { container: VarInt(*container) })?,
        Step::Button(container, button) => put(link, to::CONTAINER_BUTTON_CLICK, &ContainerButtonClick { container: VarInt(*container), button: VarInt(*button as i32) })?,
        Step::Trade(offer) => put(link, to::SELECT_TRADE, &SelectTrade { offer: VarInt(*offer as i32) })?,
        Step::Beacon(primary, secondary) => {
            let (primary, secondary) = (Some(VarInt(*primary as i32)), secondary.map(|s| VarInt(s as i32)));
            put(link, to::SET_BEACON, &SetBeacon { primary, secondary })?
        }
        Step::Rename(name) => put(link, to::RENAME_ITEM, &RenameItem { name: (*name).into() })?,
        Step::EditBook(pages, title) => {
            let pages = pages.iter().map(|p| (*p).to_owned()).collect();
            put(link, to::EDIT_BOOK, &EditBook { slot: VarInt(0), pages, title: title.map(str::to_owned) })?
        }
        Step::Sneak(shift) => {
            aim.sneaking = *shift;
            put(link, to::PLAYER_INPUT, &PlayerInput { flags: if *shift { SHIFT } else { 0 } })?
        }
        Step::Dash(on) => put(link, to::PLAYER_INPUT, &PlayerInput { flags: FORWARD | if *on { SPRINT | JUMP } else { 0 } })?,
        Step::Click(..) | Step::RightClick(..) | Step::Shift(..) => put(link, to::CONTAINER_CLICK, &step.container_click())?,
    }
    Ok(())
}
