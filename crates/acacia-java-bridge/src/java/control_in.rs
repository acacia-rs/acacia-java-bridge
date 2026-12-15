//! The serverbound movement, input, block action and session packets, decoded by acacia-java-proto in the reader task
//! (see `entity_in.rs`). Any other frame is not read: nothing in the bridge acts on it.

use acacia_java_proto::{
    Error, Wire,
    actions::{PlayerAction, UseItemOn},
    ids::play::serverbound as id,
    packets::{
        AcceptTeleportation, MovePlayerPos, MovePlayerPosRot, MovePlayerRot, MoveVehicle, PlayerCommand, PlayerInput, ServerboundAbilities,
    },
    read_varint,
    server::{config::CustomPayload, play::session::ClientCommand},
};

/// `PlayerInput`'s flags, in `Input` order.
const FORWARD: u8 = 1;
const BACKWARD: u8 = 1 << 1;
const LEFT: u8 = 1 << 2;
const RIGHT: u8 = 1 << 3;
const JUMP: u8 = 1 << 4;
const SHIFT: u8 = 1 << 5;

/// `Abilities` flags: bit 1 is flying.
const ABILITY_FLYING: u8 = 2;

pub enum Control {
    Teleported(AcceptTeleportation),
    Pos(MovePlayerPos),
    PosRot(MovePlayerPosRot),
    Rot(MovePlayerRot),
    Input(PlayerInput),
    Command(PlayerCommand),
    Abilities(ServerboundAbilities),
    Vehicle(MoveVehicle),
    Action(PlayerAction),
    UseItemOn(UseItemOn),
    Loaded,
    Payload(CustomPayload),
    Client(ClientCommand),
}

/// The keys of a `PlayerInput`.
#[derive(Clone, Copy)]
pub struct Keys(u8);

impl Keys {
    pub fn new(input: &PlayerInput) -> Self {
        Self(input.flags)
    }

    pub fn forward(self) -> bool {
        self.0 & FORWARD != 0
    }

    pub fn backward(self) -> bool {
        self.0 & BACKWARD != 0
    }

    pub fn left(self) -> bool {
        self.0 & LEFT != 0
    }

    pub fn right(self) -> bool {
        self.0 & RIGHT != 0
    }

    pub fn jump(self) -> bool {
        self.0 & JUMP != 0
    }

    pub fn shift(self) -> bool {
        self.0 & SHIFT != 0
    }
}

pub fn flying(abilities: &ServerboundAbilities) -> bool {
    abilities.flags & ABILITY_FLYING != 0
}

impl Control {
    /// `None` for a frame that is not one of these.
    pub fn decode(frame: &[u8]) -> Option<Result<Self, Error>> {
        let mut body = frame;
        let packet = read_varint(&mut body).ok()?;
        let decoded = match packet {
            id::ACCEPT_TELEPORTATION => AcceptTeleportation::read(&mut body).map(Self::Teleported),
            id::MOVE_PLAYER_POS => MovePlayerPos::read(&mut body).map(Self::Pos),
            id::MOVE_PLAYER_POS_ROT => MovePlayerPosRot::read(&mut body).map(Self::PosRot),
            id::MOVE_PLAYER_ROT => MovePlayerRot::read(&mut body).map(Self::Rot),
            id::PLAYER_INPUT => PlayerInput::read(&mut body).map(Self::Input),
            id::PLAYER_COMMAND => PlayerCommand::read(&mut body).map(Self::Command),
            id::PLAYER_ABILITIES => ServerboundAbilities::read(&mut body).map(Self::Abilities),
            id::MOVE_VEHICLE => MoveVehicle::read(&mut body).map(Self::Vehicle),
            id::PLAYER_ACTION => PlayerAction::read(&mut body).map(Self::Action),
            id::USE_ITEM_ON => UseItemOn::read(&mut body).map(Self::UseItemOn),
            id::PLAYER_LOADED => Ok(Self::Loaded),
            id::CUSTOM_PAYLOAD => CustomPayload::read(&mut body).map(Self::Payload),
            id::CLIENT_COMMAND => ClientCommand::read(&mut body).map(Self::Client),
            _ => return None,
        };
        Some(decoded.and_then(|packet| if body.is_empty() { Ok(packet) } else { Err(Error::Invalid("bytes after the packet")) }))
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Teleported(_) => "AcceptTeleportation",
            Self::Pos(_) => "MovePlayerPos",
            Self::PosRot(_) => "MovePlayerPosRot",
            Self::Rot(_) => "MovePlayerRot",
            Self::Input(_) => "PlayerInput",
            Self::Command(_) => "PlayerCommand",
            Self::Abilities(_) => "PlayerAbilities",
            Self::Vehicle(_) => "MoveVehicle",
            Self::Action(_) => "PlayerAction",
            Self::UseItemOn(_) => "UseItemOn",
            Self::Loaded => "PlayerLoaded",
            Self::Payload(_) => "CustomPayload",
            Self::Client(_) => "ClientCommand",
        }
    }
}

#[cfg(test)]
mod tests;
