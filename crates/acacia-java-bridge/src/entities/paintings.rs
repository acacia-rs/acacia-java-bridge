//! Paintings: Bedrock sends them as `AddPainting` (acacia's entity tracker ignores that packet) and removes them
//! with `RemoveEntity`, so they are tracked here from the raw packets and spawned as Java painting entities.

use std::collections::{BTreeMap, HashMap};

use acacia_bot::proto::{
    Packet, RawPacket,
    packets::{AddPainting, RemoveEntity},
};
use azalea_core::{direction::Direction, position::Vec3};
use azalea_entity::{EntityDataItem, EntityDataValue};
use azalea_registry::{DataRegistry, data::PaintingVariant};

use super::painting_sizes;
use crate::java::recorded::Registries;

const REGISTRY: &str = "minecraft:painting_variant";
const DIRECTION: u8 = 8;
const VARIANT: u8 = 9;
/// Java's 1x1 painting, for titles it has no entry for.
const FALLBACK: &str = "kebab";

/// The Bedrock packets this module reads, for the bot's subscription.
pub const PACKETS: [u32; 2] = [AddPainting::ID, RemoveEntity::ID];

/// Whether `packet` is one `Paintings::observe` reads.
pub fn is_painting_packet(packet: &RawPacket) -> bool {
    PACKETS.contains(&packet.id)
}

#[derive(Clone)]
pub struct Painting {
    pub position: Vec3,
    pub direction: Direction,
    pub data: Vec<EntityDataItem>,
}

pub struct Paintings {
    held: BTreeMap<i64, Painting>,
    /// Network id by variant name (`kebab`).
    variants: HashMap<String, u32>,
}

impl Paintings {
    pub fn new(registries: &Registries) -> Self {
        let variants = registries.entries(REGISTRY).map(|(name, id)| (name.trim_start_matches("minecraft:").to_owned(), id)).collect();
        Self { held: BTreeMap::new(), variants }
    }

    /// Tracks `packet` if it adds or removes a painting.
    pub fn observe(&mut self, packet: &RawPacket) {
        match packet.id {
            AddPainting::ID => {
                let Ok(p) = packet.decode::<AddPainting>() else { return };
                tracing::debug!(target: "entities", ?p, "painting");
                let direction = direction(p.direction);
                let c = &p.coordinates;
                let name = self.name(&p.title);
                let position = painting_sizes::anchor([c.x, c.y, c.z], direction, painting_sizes::size(&name).unwrap_or((1, 1)));
                let data = vec![
                    EntityDataItem { index: DIRECTION, value: EntityDataValue::Direction(direction) },
                    EntityDataItem { index: VARIANT, value: EntityDataValue::PaintingVariant(self.variant(&name)) },
                ];
                self.held.insert(p.entity_id_self, Painting { position, direction, data });
            }
            RemoveEntity::ID => {
                if let Ok(p) = packet.decode::<RemoveEntity>() {
                    self.held.remove(&p.entity_id_self);
                }
            }
            _ => {}
        }
    }

    /// Takes over the paintings `other` tracks, for a level restart in the same dimension: Bedrock sends each
    /// `AddPainting` once, so a rebuilt level would otherwise never see them again.
    pub fn adopt(&mut self, other: &Paintings) {
        self.held.clone_from(&other.held);
    }

    pub fn contains(&self, unique_id: i64) -> bool {
        self.held.contains_key(&unique_id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (i64, &Painting)> {
        self.held.iter().map(|(id, p)| (*id, p))
    }

    /// The Java variant name for a Bedrock title: itself, or `kebab` when Java has none.
    fn name(&self, title: &str) -> String {
        let name = snake_case(title);
        if self.variants.contains_key(&name) { name } else { FALLBACK.to_owned() }
    }

    fn variant(&self, name: &str) -> PaintingVariant {
        let id = self.variants.get(name).copied().unwrap_or(0);
        // javap: PaintingVariant.STREAM_CODEC is ByteBufCodecs.holder (id + 1, 0 = inline), unlike the cat and wolf
        // serializers; azalea writes the raw id
        PaintingVariant::new_raw(id + 1)
    }
}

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

/// Bedrock's horizontal directions: 0 south, 1 west, 2 north, 3 east.
fn direction(bedrock: i32) -> Direction {
    match bedrock.rem_euclid(4) {
        0 => Direction::South,
        1 => Direction::West,
        2 => Direction::North,
        _ => Direction::East,
    }
}

/// `SkullAndRoses` → `skull_and_roses`; names already in snake case pass through.
fn snake_case(title: &str) -> String {
    let mut out = String::new();
    for (i, c) in title.chars().enumerate() {
        if c.is_uppercase() && i > 0 && !out.ends_with('_') {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_become_registry_names() {
        assert_eq!(snake_case("Kebab"), "kebab");
        assert_eq!(snake_case("SkullAndRoses"), "skull_and_roses");
        assert_eq!(snake_case("DonkeyKong"), "donkey_kong");
        assert_eq!(snake_case("prairie_ride"), "prairie_ride");
        assert_eq!(snake_case("Aztec2"), "aztec2");
    }

    #[test]
    fn the_classic_titles_are_java_variants() {
        let registries = Registries::load().expect("data/config.bin is embedded");
        for title in ["Kebab", "Aztec", "Alban", "Aztec2", "Bomb", "Plant", "Wasteland", "Pool", "Courbet", "Sea", "Sunset", "Creebet", "Wanderer", "Graham", "Match", "Bust", "Stage", "Void", "SkullAndRoses", "Wither", "Fighters", "Pointer", "Pigscene", "BurningSkull", "Skeleton", "DonkeyKong"] {
            assert!(registries.id(REGISTRY, &format!("minecraft:{}", snake_case(title))).is_ok(), "{title}");
        }
    }

    fn raw<T: Packet>(p: &T) -> RawPacket {
        let mut body = bytes::BytesMut::new();
        p.encode(&mut body);
        RawPacket { id: T::ID, sender_subclient: 0, target_subclient: 0, body: body.freeze() }
    }

    fn add(unique_id: i64, title: &str) -> RawPacket {
        let coordinates = acacia_bot::proto::types::Vec3f { x: 4.0, y: -59.0, z: 7.0 };
        raw(&AddPainting { entity_id_self: unique_id, runtime_entity_id: unique_id as u64, coordinates, direction: 2, title: title.into() })
    }

    #[test]
    fn only_painting_packets_are_held_across_a_dimension_switch() {
        assert!(is_painting_packet(&add(1, "Kebab")));
        assert!(is_painting_packet(&raw(&RemoveEntity { entity_id_self: 1 })));
        assert!(!is_painting_packet(&RawPacket { id: 0, sender_subclient: 0, target_subclient: 0, body: Default::default() }));
    }

    #[test]
    fn observed_paintings_carry_to_a_rebuilt_level_and_follow_removals() {
        let registries = Registries::load().expect("data/config.bin is embedded");
        let mut old = Paintings::new(&registries);
        old.observe(&add(7, "Aztec"));
        old.observe(&add(8, "Pool"));
        let mut fresh = Paintings::new(&registries);
        assert!(!fresh.contains(7));
        fresh.adopt(&old);
        assert!(fresh.contains(7) && fresh.contains(8));
        fresh.observe(&raw(&RemoveEntity { entity_id_self: 7 }));
        assert!(!fresh.contains(7));
        assert!(old.contains(7), "the old level keeps its own");
    }

    #[test]
    fn directions_turn_with_the_index() {
        assert_eq!(direction(0), Direction::South);
        assert_eq!(direction(2), Direction::North);
        assert_eq!(direction(5), Direction::West);
    }
}
