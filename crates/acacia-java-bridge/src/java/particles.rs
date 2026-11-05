//! `LevelParticles`, written as vanilla 26.3 reads it. azalea's packet layout is older, and its particle options
//! are missing or wrong for several kinds; see docs/PROTOCOL_AUDIT.md.

use std::io::{self, Cursor, Write};

use azalea_buf::{AzBuf, AzBufVar, BufReadError};
use azalea_core::color::RgbColor;
use azalea_entity::particle::Particle;
use azalea_inventory::ItemStack;
use azalea_protocol::packets::{ProtocolPacket, game::{ClientboundGamePacket, c_level_particles::ClientboundLevelParticles}};
use azalea_registry::{Registry, builtin::{ItemKind, ParticleKind}};

use super::packets::frame;

/// Block state id of stone: azalea defaults carry no block, vanilla needs one.
const STONE_STATE: u32 = 1;
const WHITE: i32 = -1;
/// Vanilla's default foliage colour, for `tinted_leaves` when Bedrock names none.
const LEAF_GREEN: i32 = 0xFF48B518u32 as i32;
const RED: u32 = 0xFF0000;

/// Vanilla's `ClientboundLevelParticlesPacket`: the particle comes first, then three max speeds and a
/// randomization type. azalea's layout is the older one (particle last, one max speed, `count` fixed-width).
#[derive(AzBuf)]
struct LevelParticles {
    particle: ParticleOptions,
    override_limiter: bool,
    always_show: bool,
    x: f64,
    y: f64,
    z: f64,
    x_dist: f32,
    y_dist: f32,
    z_dist: f32,
    x_max_speed: f32,
    y_max_speed: f32,
    z_max_speed: f32,
    #[var]
    count: u32,
    /// 0 is `DEFAULT`, which vanilla's short constructor uses.
    #[var]
    randomization: u32,
}

/// A particle with vanilla's option encoding (`ParticleTypes` stream codecs, javap 26.3). azalea's variants for
/// kinds with options are unit (`dragon_breath`, `effect`, `flash`, `tinted_leaves`, `instant_effect`, `trail`,
/// `dust_pillar`, `block_crumble`), carry the stack in the wrong order (`item`) or default to nothing visible.
#[derive(Clone, Debug)]
pub struct ParticleOptions(pub Particle);

impl ParticleOptions {
    fn write_kind(kind: ParticleKind, buf: &mut impl Write) -> io::Result<()> {
        kind.to_u32().azalea_write_var(buf)
    }
}

impl AzBuf for ParticleOptions {
    fn azalea_read(buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        Particle::azalea_read(buf).map(Self)
    }

    fn azalea_write(&self, buf: &mut impl Write) -> io::Result<()> {
        match &self.0 {
            Particle::DragonBreath => {
                Self::write_kind(ParticleKind::DragonBreath, buf)?;
                1.0f32.azalea_write(buf)
            }
            Particle::Effect | Particle::InstantEffect => {
                let kind = if matches!(self.0, Particle::Effect) { ParticleKind::Effect } else { ParticleKind::InstantEffect };
                Self::write_kind(kind, buf)?;
                WHITE.azalea_write(buf)?;
                1.0f32.azalea_write(buf)
            }
            Particle::Flash => {
                Self::write_kind(ParticleKind::Flash, buf)?;
                WHITE.azalea_write(buf)
            }
            Particle::TintedLeaves => {
                Self::write_kind(ParticleKind::TintedLeaves, buf)?;
                LEAF_GREEN.azalea_write(buf)
            }
            Particle::Trail => {
                Self::write_kind(ParticleKind::Trail, buf)?;
                [0.0f64; 3].iter().try_for_each(|c| c.azalea_write(buf))?;
                WHITE.azalea_write(buf)?;
                20u32.azalea_write_var(buf)
            }
            Particle::DustPillar | Particle::BlockCrumble => {
                let kind = if matches!(self.0, Particle::DustPillar) { ParticleKind::DustPillar } else { ParticleKind::BlockCrumble };
                Self::write_kind(kind, buf)?;
                STONE_STATE.azalea_write_var(buf)
            }
            Particle::Item(item) => {
                Self::write_kind(ParticleKind::Item, buf)?;
                write_item_template(&item.item, buf)
            }
            Particle::EntityEffect(c) => {
                Self::write_kind(ParticleKind::EntityEffect, buf)?;
                argb(c.color).azalea_write(buf)
            }
            Particle::Dust(d) => {
                Self::write_kind(ParticleKind::Dust, buf)?;
                visible_rgb(d.color).azalea_write(buf)?;
                visible_scale(d.scale).azalea_write(buf)
            }
            Particle::DustColorTransition(d) => {
                Self::write_kind(ParticleKind::DustColorTransition, buf)?;
                visible_rgb(d.from).azalea_write(buf)?;
                visible_rgb(d.to).azalea_write(buf)?;
                visible_scale(d.scale).azalea_write(buf)
            }
            other => other.azalea_write(buf),
        }
    }
}

/// Vanilla's `ItemStackTemplate.STREAM_CODEC`: item, then count, then the patch (a stack has count first).
fn write_item_template(item: &ItemStack, buf: &mut impl Write) -> io::Result<()> {
    match item {
        ItemStack::Present(data) => {
            data.kind.azalea_write(buf)?;
            (data.count.max(1) as u32).azalea_write_var(buf)?;
            data.component_patch.azalea_write(buf)
        }
        ItemStack::Empty => {
            ItemKind::Snowball.azalea_write(buf)?;
            1u32.azalea_write_var(buf)?;
            azalea_inventory::DataComponentPatch::default().azalea_write(buf)
        }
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

/// The frame for azalea's packet; the id is azalea's, which agrees with 26.3.
pub fn level_particles_frame(p: &ClientboundLevelParticles) -> io::Result<Vec<u8>> {
    let id = ClientboundGamePacket::LevelParticles(p.clone()).id();
    let wire = LevelParticles {
        particle: ParticleOptions(p.particle.clone()),
        override_limiter: p.override_limiter,
        always_show: p.always_show,
        x: p.pos.x,
        y: p.pos.y,
        z: p.pos.z,
        x_dist: p.x_dist,
        y_dist: p.y_dist,
        z_dist: p.z_dist,
        x_max_speed: p.max_speed,
        y_max_speed: p.max_speed,
        z_max_speed: p.max_speed,
        count: p.count,
        randomization: 0,
    };
    frame(id, &wire)
}

#[cfg(test)]
mod tests {
    use azalea_core::position::Vec3;

    use super::*;

    fn packet(particle: Particle) -> ClientboundLevelParticles {
        ClientboundLevelParticles {
            override_limiter: false,
            always_show: true,
            pos: Vec3 { x: 1.0, y: 2.0, z: 3.0 },
            x_dist: 0.5,
            y_dist: 0.25,
            z_dist: 0.125,
            max_speed: 0.05,
            count: 300,
            particle,
        }
    }

    /// Field order of vanilla's `ClientboundLevelParticlesPacket.STREAM_CODEC` (javap, 26.3), read back by hand.
    #[test]
    fn level_particles_is_the_vanilla_layout() {
        let p = packet(Particle::Heart);
        let frame = level_particles_frame(&p).unwrap();
        let mut c = Cursor::new(&frame[..]);
        assert_eq!(u32::azalea_read_var(&mut c).unwrap(), ClientboundGamePacket::LevelParticles(p).id());
        assert_eq!(Particle::azalea_read(&mut c).unwrap(), Particle::Heart);
        assert_eq!((bool::azalea_read(&mut c).unwrap(), bool::azalea_read(&mut c).unwrap()), (false, true));
        assert_eq!([f64::azalea_read(&mut c).unwrap(), f64::azalea_read(&mut c).unwrap(), f64::azalea_read(&mut c).unwrap()], [1.0, 2.0, 3.0]);
        let floats: Vec<f32> = (0..6).map(|_| f32::azalea_read(&mut c).unwrap()).collect();
        assert_eq!(floats, [0.5, 0.25, 0.125, 0.05, 0.05, 0.05]);
        assert_eq!(u32::azalea_read_var(&mut c).unwrap(), 300);
        assert_eq!(u32::azalea_read_var(&mut c).unwrap(), 0);
        assert_eq!(c.position() as usize, frame.len());
    }

    /// The bytes after the particle id, up to the packet's `override_limiter` flag.
    fn options_of(particle: Particle) -> (u32, Vec<u8>) {
        let frame = level_particles_frame(&packet(particle)).unwrap();
        let mut c = Cursor::new(&frame[..]);
        let _: u32 = AzBufVar::azalea_read_var(&mut c).unwrap();
        let kind: u32 = AzBufVar::azalea_read_var(&mut c).unwrap();
        let tail = 2 + 24 + 24 + 2 + 1;
        (kind, frame[c.position() as usize..frame.len() - tail].to_vec())
    }

    fn var(n: u32) -> Vec<u8> {
        let mut out = Vec::new();
        n.azalea_write_var(&mut out).unwrap();
        out
    }

    #[test]
    fn options_use_vanilla_layouts() {
        let (kind, data) = options_of(Particle::DragonBreath);
        assert_eq!(kind, ParticleKind::DragonBreath.to_u32());
        assert_eq!(data, 1.0f32.to_be_bytes());
        let (_, data) = options_of(Particle::Effect);
        assert_eq!(data, [&[0xFF; 4][..], &1.0f32.to_be_bytes()].concat());
        let (_, data) = options_of(Particle::Flash);
        assert_eq!(data, [0xFF; 4]);
        let (_, data) = options_of(Particle::DustPillar);
        assert_eq!(data, [STONE_STATE as u8]);
        let (_, data) = options_of(Particle::Trail);
        assert_eq!(data.len(), 24 + 4 + 1);
    }

    /// `ItemStackTemplate.STREAM_CODEC`: item id, count, then an empty patch (two zero counts).
    #[test]
    fn item_particle_writes_item_before_count() {
        let item = azalea_inventory::ItemStackData::new(ItemKind::Apple, 3);
        let (kind, data) = options_of(Particle::Item(azalea_entity::particle::ItemParticle { item: ItemStack::Present(item) }));
        assert_eq!(kind, ParticleKind::Item.to_u32());
        assert_eq!(data, [var(ItemKind::Apple.to_u32()), vec![3, 0, 0]].concat());
    }

    #[test]
    fn entity_effect_is_opaque_and_dust_visible() {
        let (_, data) = options_of(Particle::EntityEffect(Default::default()));
        assert_eq!(data, [0xFF, 0, 0, 0]);
        let (_, data) = options_of(Particle::Dust(Default::default()));
        assert_eq!(data, [&[0, 0xFF, 0, 0][..], &1.0f32.to_be_bytes()].concat());
    }
}
