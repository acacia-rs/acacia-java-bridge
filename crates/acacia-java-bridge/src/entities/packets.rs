//! The entity packets as acacia-java-proto bodies, built from the bridge's azalea-typed game values.

use acacia_java_proto::{
    VarInt,
    actions::{Direction as WireDirection, Hand},
    entity::{LpVec3, PositionPath},
    server::play::entities::{
        data::{DataItem, EntityData, SetEntityData},
        effects::{AttributeModifier, AttributeSnapshot, UpdateAttributes},
        movement::{EntityPositionSync, RotateHead},
        spawn::{AddEntity, RemoveEntities},
    },
    server::play::session::SwingAnimation,
};
use azalea_core::{direction::Direction, entity_id::MinecraftEntityId, position::Vec3};
use azalea_entity::LookDirection;
use azalea_registry::{
    Registry,
    builtin::{Attribute, EntityKind},
};
use uuid::Uuid;

use crate::java::io::Outgoing;

/// Java's `Direction.get3DDataValue`, which a hanging entity's spawn packet carries as its data.
pub fn data_3d(d: Direction) -> i32 {
    match d {
        Direction::Down => 0,
        Direction::Up => 1,
        Direction::North => 2,
        Direction::South => 3,
        Direction::West => 4,
        Direction::East => 5,
    }
}

/// Degrees → the protocol's 1/256-turn byte, rounded (`Mth.packDegrees` floors, which moved every angle by up to a step).
pub fn angle(degrees: f32) -> u8 {
    (degrees * 256.0 / 360.0).round() as i32 as i8 as u8
}

pub fn add_entity(id: MinecraftEntityId, uuid: Uuid, kind: EntityKind, at: &Vec3, [x_rot, y_rot, y_head_rot]: [u8; 3], data: i32) -> AddEntity {
    AddEntity {
        id: VarInt(id.0),
        uuid: uuid.as_u128(),
        entity_type: VarInt(kind.to_u32() as i32),
        x: at.x,
        y: at.y,
        z: at.z,
        movement: LpVec3::default(),
        x_rot,
        y_rot,
        y_head_rot,
        data: VarInt(data),
    }
}

pub fn remove(ids: impl IntoIterator<Item = MinecraftEntityId>) -> Outgoing {
    RemoveEntities { ids: ids.into_iter().map(|id| VarInt(id.0)).collect() }.into()
}

pub fn position_sync(id: MinecraftEntityId, at: &Vec3, yaw: f32, pitch: f32, on_ground: bool) -> Outgoing {
    let look = LookDirection::new(yaw, pitch);
    EntityPositionSync { entity: VarInt(id.0), path: PositionPath::Linear([at.x, at.y, at.z]), y_rot: look.y_rot(), x_rot: look.x_rot(), on_ground }.into()
}

pub fn rotate_head(id: MinecraftEntityId, head_yaw: f32) -> Outgoing {
    RotateHead { entity: VarInt(id.0), y_head_rot: angle(head_yaw) }.into()
}

/// The main-hand swing of a default item: whack, six ticks.
pub fn swing(id: MinecraftEntityId) -> Outgoing {
    SwingAnimation { entity: VarInt(id.0), hand: Hand::Main, kind: VarInt(1), duration: VarInt(6) }.into()
}

pub fn attribute(attribute: Attribute, base: f64, modifiers: Vec<AttributeModifier>) -> AttributeSnapshot {
    AttributeSnapshot { attribute: VarInt(attribute.to_u32() as i32), base, modifiers }
}

pub fn update_attributes(id: MinecraftEntityId, attributes: Vec<AttributeSnapshot>) -> Outgoing {
    UpdateAttributes { entity: VarInt(id.0), attributes }.into()
}

pub fn direction(d: Direction) -> WireDirection {
    WireDirection::from_index(data_3d(d)).expect("3D data values are directions")
}

/// `SetEntityData` for the items, none when there are none.
pub fn data(id: MinecraftEntityId, items: Vec<DataItem>) -> Vec<Outgoing> {
    if items.is_empty() {
        return Vec::new();
    }
    vec![SetEntityData { entity: VarInt(id.0), items: EntityData(items) }.into()]
}
