//! azalea's particle values → acacia-java-proto's. azalea's variants for kinds with options are unit (`dragon_breath`,
//! `effect`, `flash`, `tinted_leaves`, `instant_effect`, `trail`, `dust_pillar`, `block_crumble`), carry nothing visible
//! (`dust`, `entity_effect`) or hold the stack in the wrong order (`item`), so those get vanilla-visible options here
//! (docs/PROTOCOL_AUDIT.md). Every other kind keeps azalea's options, read back by acacia.

use acacia_java_proto::{
    VarInt, Wire,
    item::Components,
    server::play::chunks::particles::{ItemTemplate, Options, Particle as WireParticle},
    types::Vec3,
};
use azalea_buf::AzBuf;
use azalea_core::color::RgbColor;
use azalea_entity::particle::Particle;
use azalea_inventory::ItemStack;
use azalea_registry::{Registry, builtin::{ItemKind, ParticleKind}};

use super::sounds::Miss;

/// Block state id of stone: azalea defaults carry no block, vanilla needs one.
const STONE_STATE: i32 = 1;
const WHITE: i32 = -1;
/// Vanilla's default foliage colour, for `tinted_leaves` when Bedrock names none.
const LEAF_GREEN: i32 = 0xFF48B518u32 as i32;
const RED: u32 = 0xFF0000;
const TRAIL_TICKS: i32 = 20;

fn of(kind: ParticleKind, options: Options) -> WireParticle {
    WireParticle { kind: VarInt(kind.to_u32() as i32), options }
}

pub fn convert(p: &Particle) -> Result<WireParticle, Miss> {
    Ok(match p {
        Particle::DragonBreath => of(ParticleKind::DragonBreath, Options::Power(1.0)),
        Particle::Effect => of(ParticleKind::Effect, Options::Spell { argb: WHITE, power: 1.0 }),
        Particle::InstantEffect => of(ParticleKind::InstantEffect, Options::Spell { argb: WHITE, power: 1.0 }),
        Particle::Flash => of(ParticleKind::Flash, Options::Color(WHITE)),
        Particle::TintedLeaves => of(ParticleKind::TintedLeaves, Options::Color(LEAF_GREEN)),
        Particle::Trail => of(ParticleKind::Trail, Options::Trail { target: Vec3::default(), rgb: WHITE, duration: TRAIL_TICKS }),
        Particle::DustPillar => of(ParticleKind::DustPillar, Options::BlockState(STONE_STATE)),
        Particle::BlockCrumble => of(ParticleKind::BlockCrumble, Options::BlockState(STONE_STATE)),
        Particle::Item(item) => of(ParticleKind::Item, Options::Item(item_template(&item.item))),
        Particle::EntityEffect(c) => of(ParticleKind::EntityEffect, Options::Color(argb(c.color))),
        Particle::Dust(d) => of(ParticleKind::Dust, Options::Dust { rgb: visible_rgb(d.color), scale: visible_scale(d.scale) }),
        Particle::DustColorTransition(d) => of(
            ParticleKind::DustColorTransition,
            Options::DustTransition { from: visible_rgb(d.from), to: visible_rgb(d.to), scale: visible_scale(d.scale) },
        ),
        other => unchanged(other)?,
    })
}

/// azalea's own options for the kind, which acacia reads by the kind's shape.
fn unchanged(p: &Particle) -> Result<WireParticle, Miss> {
    let mut bytes = Vec::new();
    p.azalea_write(&mut bytes).map_err(|e| format!("particle write: {e}"))?;
    WireParticle::read(&mut &bytes[..]).map_err(|e| format!("particle options: {e}"))
}

/// The bridge's items are azalea's defaults, which carry no patch; the stack's own would need converting.
fn item_template(item: &ItemStack) -> ItemTemplate {
    match item {
        ItemStack::Present(data) => ItemTemplate { item: VarInt(data.kind.to_u32() as i32), count: VarInt(data.count.max(1)), patch: Components::default() },
        ItemStack::Empty => ItemTemplate { item: VarInt(ItemKind::Snowball.to_u32() as i32), count: VarInt(1), patch: Components::default() },
    }
}

/// `ColorParticleOption` carries ARGB; azalea's default is 0, which is fully transparent.
fn argb(c: RgbColor) -> i32 {
    (0xFF00_0000u32 | rgb(c)) as i32
}

fn rgb(c: RgbColor) -> u32 {
    (u32::from(c.red()) << 16) | (u32::from(c.green()) << 8) | u32::from(c.blue())
}

/// Dust options are plain RGB; azalea's default is black and scale 0 (vanilla clamps that to 0.01).
fn visible_rgb(c: RgbColor) -> i32 {
    if rgb(c) == 0 { RED as i32 } else { rgb(c) as i32 }
}

fn visible_scale(scale: f32) -> f32 {
    if scale > 0.0 { scale } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use azalea_entity::particle::ItemParticle;
    use azalea_inventory::ItemStackData;

    use super::*;

    fn options(p: Particle) -> Options {
        convert(&p).unwrap().options
    }

    /// Layouts from the 26.3 option classes (javap), as acacia-java-proto's particle docs.
    #[test]
    fn options_use_vanilla_layouts() {
        assert_eq!(options(Particle::DragonBreath), Options::Power(1.0));
        assert_eq!(options(Particle::Effect), Options::Spell { argb: -1, power: 1.0 });
        assert_eq!(options(Particle::Flash), Options::Color(-1));
        assert_eq!(options(Particle::DustPillar), Options::BlockState(STONE_STATE));
        assert!(matches!(options(Particle::Trail), Options::Trail { duration: 20, .. }));
    }

    #[test]
    fn item_particle_carries_its_item_and_count() {
        let item = ItemStackData::new(ItemKind::Apple, 3);
        let Options::Item(t) = options(Particle::Item(ItemParticle { item: ItemStack::Present(item) })) else { panic!() };
        assert_eq!((t.item.0, t.count.0), (ItemKind::Apple.to_u32() as i32, 3));
    }

    #[test]
    fn entity_effect_is_opaque_and_dust_visible() {
        assert_eq!(options(Particle::EntityEffect(Default::default())), Options::Color(0xFF00_0000u32 as i32));
        assert_eq!(options(Particle::Dust(Default::default())), Options::Dust { rgb: RED as i32, scale: 1.0 });
    }

    #[test]
    fn every_kind_converts() {
        let mut id = 0;
        while let Some(kind) = ParticleKind::from_u32(id) {
            id += 1;
            assert!(convert(&Particle::from(kind)).is_ok(), "{kind:?}");
        }
    }
}
