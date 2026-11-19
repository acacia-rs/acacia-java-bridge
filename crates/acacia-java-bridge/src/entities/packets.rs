//! The entity packets as acacia-java-proto bodies, built from the bridge's azalea-typed game values.

use acacia_java_proto::{
    VarInt,
    actions::{Direction as WireDirection, Hand},
    ids::play::clientbound,
    entity::{LpVec3, PositionPath},
    item::ItemStack as WireStack,
    server::play::entities::{
        data::{DataItem, DataValue, EntityData, SetEntityData},
        effects::{AttributeModifier, AttributeSnapshot, UpdateAttributes},
        movement::{EntityPositionSync, RotateHead},
        spawn::{AddEntity, RemoveEntities},
    },
    text::Content,
    Wire,
};
use azalea_buf::AzBuf;
use azalea_core::{direction::Direction, entity_id::MinecraftEntityId, position::Vec3};
use azalea_entity::{EntityDataItem, EntityDataValue, EntityMetadataItems, LookDirection};
use azalea_inventory::ItemStack;
use azalea_protocol::packets::game::{ClientboundGamePacket, c_set_entity_data::ClientboundSetEntityData};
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

/// `ClientboundSwingAnimationPacket` (javap): entity VarInt, hand VarInt, `SwingAnimation` (type VarInt: none 0, whack 1,
/// stab 2; duration VarInt). acacia has its id but no body, and azalea writes the entity as an int.
struct Swing {
    entity: VarInt,
    hand: Hand,
    kind: VarInt,
    duration: VarInt,
}

impl Wire for Swing {
    fn read(input: &mut &[u8]) -> Result<Self, acacia_java_proto::Error> {
        Ok(Self { entity: VarInt::read(input)?, hand: Hand::read(input)?, kind: VarInt::read(input)?, duration: VarInt::read(input)? })
    }

    fn write(&self, out: &mut Vec<u8>) {
        self.entity.write(out);
        self.hand.write(out);
        self.kind.write(out);
        self.duration.write(out);
    }
}

/// The main-hand swing of a default item: whack, six ticks.
pub fn swing(id: MinecraftEntityId) -> Outgoing {
    Outgoing::acacia(clientbound::SWING_ANIMATION, &Swing { entity: VarInt(id.0), hand: Hand::Main, kind: VarInt(1), duration: VarInt(6) })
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

/// The stack as acacia writes it, through its wire form: acacia's `Components` keeps the components it types (name,
/// lore, damage, enchantments, dye, map id, potion, stew, books, trim, profile, banner) and skips the rest, which is
/// every one the bridge sets (`items::wire_tests`). `None` for an empty stack.
pub fn stack(stack: &ItemStack) -> Option<WireStack> {
    let mut bytes = Vec::new();
    stack.azalea_write(&mut bytes).ok()?;
    match <Option<WireStack>>::read(&mut &bytes[..]) {
        Ok(wire) => wire,
        Err(e) => {
            tracing::warn!(error = %e, "an item stack acacia cannot read was sent empty");
            None
        }
    }
}

/// `SetEntityData` for the items, none when there are none. acacia's `Tag` writes strings as plain UTF-8 where vanilla
/// wants modified UTF-8 (NUL, supplementary characters: docs/PROTOCOL_AUDIT.md), so a name with either goes out as an
/// azalea packet of its own.
pub fn data(id: MinecraftEntityId, items: Vec<DataItem>) -> Vec<Outgoing> {
    let (plain, hard): (Vec<_>, Vec<_>) = items.into_iter().partition(|item| needs_mutf8(item).is_none());
    let mut out = Vec::new();
    if !plain.is_empty() {
        out.push(SetEntityData { entity: VarInt(id.0), items: EntityData(plain) }.into());
    }
    out.extend(hard.iter().filter_map(|item| {
        let name = needs_mutf8(item)?;
        let value = EntityDataValue::OptionalFormattedText(Some(Box::new(name.into())));
        let packed_items = EntityMetadataItems(vec![EntityDataItem { index: item.index, value }]);
        Some(Outgoing::Packet(ClientboundGamePacket::SetEntityData(ClientboundSetEntityData { id, packed_items })))
    }));
    out
}

fn needs_mutf8(item: &DataItem) -> Option<&str> {
    let DataValue::OptionalComponent(Some(name)) = &item.value else { return None };
    let Content::Text(text) = &name.content else { return None };
    text.chars().any(|c| c == '\0' || c > '\u{FFFF}').then_some(text.as_str())
}
