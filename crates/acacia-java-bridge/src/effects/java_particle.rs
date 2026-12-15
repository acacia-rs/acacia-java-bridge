//! Particle kinds → acacia-java-proto's particles with options vanilla can show (docs/PROTOCOL_AUDIT.md). The
//! Bedrock tables name a kind only, so kinds with options get visible defaults (a block, white, a scale) and every
//! other kind carries its zero options.

use acacia_java_proto::{
    VarInt,
    item::Components,
    server::play::chunks::particles::{ItemTemplate, Options, Particle},
    types::Vec3,
};

use super::sounds::Miss;
use crate::registry::{ItemKind, ParticleKind};

/// Block state id of stone, for the block particles that need one.
const STONE_STATE: i32 = 1;
const WHITE: i32 = -1;
/// Vanilla's default foliage colour, for `tinted_leaves` when Bedrock names none.
const LEAF_GREEN: i32 = 0xFF48B518u32 as i32;
const RED: i32 = 0xFF0000;
const OPAQUE_BLACK: i32 = 0xFF00_0000u32 as i32;
const TRAIL_TICKS: i32 = 20;

fn of(kind: ParticleKind, options: Options) -> Particle {
    Particle { kind: VarInt(kind.0), options }
}

/// The block particle (`block`) for a Java block state id.
pub fn block(state: i32) -> Particle {
    of(ParticleKind::named("block"), Options::BlockState(state))
}

pub fn convert(kind: ParticleKind) -> Result<Particle, Miss> {
    let options = match kind.name() {
        "minecraft:dragon_breath" => Options::Power(1.0),
        "minecraft:effect" | "minecraft:instant_effect" => Options::Spell { argb: WHITE, power: 1.0 },
        "minecraft:flash" => Options::Color(WHITE),
        "minecraft:tinted_leaves" => Options::Color(LEAF_GREEN),
        "minecraft:entity_effect" => Options::Color(OPAQUE_BLACK),
        "minecraft:trail" => Options::Trail { target: Vec3::default(), rgb: WHITE, duration: TRAIL_TICKS },
        "minecraft:dust_pillar" | "minecraft:block_crumble" => Options::BlockState(STONE_STATE),
        "minecraft:item" => Options::Item(ItemTemplate { item: VarInt(ItemKind::named("snowball").0), count: VarInt(1), patch: Components::default() }),
        "minecraft:dust" => Options::Dust { rgb: RED, scale: 1.0 },
        "minecraft:dust_color_transition" => Options::DustTransition { from: RED, to: RED, scale: 1.0 },
        name => return Particle::plain(name).map_err(|e| format!("particle {name}: {e}")),
    };
    Ok(of(kind, options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(name: &str) -> Options {
        convert(ParticleKind::named(name)).unwrap().options
    }

    /// Layouts from the 26.3 option classes (javap), as acacia-java-proto's particle docs.
    #[test]
    fn options_use_vanilla_layouts() {
        assert_eq!(options("dragon_breath"), Options::Power(1.0));
        assert_eq!(options("effect"), Options::Spell { argb: -1, power: 1.0 });
        assert_eq!(options("flash"), Options::Color(-1));
        assert_eq!(options("dust_pillar"), Options::BlockState(STONE_STATE));
        assert!(matches!(options("trail"), Options::Trail { duration: 20, .. }));
    }

    #[test]
    fn item_particle_is_a_snowball() {
        let Options::Item(t) = options("item") else { panic!() };
        assert_eq!((t.item.0, t.count.0), (ItemKind::named("snowball").0, 1));
    }

    #[test]
    fn entity_effect_is_opaque_and_dust_visible() {
        assert_eq!(options("entity_effect"), Options::Color(OPAQUE_BLACK));
        assert_eq!(options("dust"), Options::Dust { rgb: RED, scale: 1.0 });
    }

    #[test]
    fn block_particles_carry_their_state() {
        assert_eq!(block(77).options, Options::BlockState(77));
    }

    #[test]
    fn every_kind_converts() {
        for kind in ParticleKind::all() {
            assert!(convert(kind).is_ok(), "{}", kind.name());
        }
    }
}
