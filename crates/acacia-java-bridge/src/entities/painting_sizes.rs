//! Width and height in blocks of each Java painting variant (`PaintingVariants.bootstrap`, read with javap on the 26.3
//! jar). Bedrock names the painting by its centre, Java by an anchor block that depends on this size.

use acacia_java_proto::actions::Direction;

use crate::jtypes::Vec3;

/// Variant name, width, height.
const SIZES: [(&str, i32, i32); 51] = [
    ("kebab", 1, 1),
    ("aztec", 1, 1),
    ("alban", 1, 1),
    ("aztec2", 1, 1),
    ("bomb", 1, 1),
    ("plant", 1, 1),
    ("wasteland", 1, 1),
    ("pool", 2, 1),
    ("courbet", 2, 1),
    ("sea", 2, 1),
    ("sunset", 2, 1),
    ("creebet", 2, 1),
    ("wanderer", 1, 2),
    ("graham", 1, 2),
    ("match", 2, 2),
    ("bust", 2, 2),
    ("stage", 2, 2),
    ("void", 2, 2),
    ("skull_and_roses", 2, 2),
    ("wither", 2, 2),
    ("fighters", 4, 2),
    ("pointer", 4, 4),
    ("pigscene", 4, 4),
    ("burning_skull", 4, 4),
    ("skeleton", 4, 3),
    ("earth", 2, 2),
    ("wind", 2, 2),
    ("water", 2, 2),
    ("fire", 2, 2),
    ("donkey_kong", 4, 3),
    ("baroque", 2, 2),
    ("humble", 2, 2),
    ("meditative", 1, 1),
    ("prairie_ride", 1, 2),
    ("unpacked", 4, 4),
    ("backyard", 3, 4),
    ("bouquet", 3, 3),
    ("cavebird", 3, 3),
    ("changing", 4, 2),
    ("cotan", 3, 3),
    ("endboss", 3, 3),
    ("fern", 3, 3),
    ("finding", 4, 2),
    ("lowmist", 4, 2),
    ("orb", 4, 4),
    ("owlemons", 3, 3),
    ("passage", 4, 2),
    ("pond", 3, 4),
    ("sunflowers", 3, 3),
    ("tides", 3, 3),
    ("dennis", 3, 3),
];

pub fn size(variant: &str) -> Option<(i32, i32)> {
    SIZES.iter().find(|(name, ..)| *name == variant).map(|&(_, w, h)| (w, h))
}

#[cfg(test)]
pub fn names() -> impl Iterator<Item = &'static str> {
    SIZES.iter().map(|(name, ..)| *name)
}

/// Java centres an even size half a block towards the painting's counter-clockwise side (width) or up (height).
fn offset(size: i32) -> f64 {
    if size % 2 == 0 { 0.5 } else { 0.0 }
}

/// The Java anchor block (`Painting.calculateBoundingBox`, inverted) of a painting facing `facing` whose centre is
/// `centre`: its block, 0.03125 off the wall plane on the depth axis, is the block in front of the wall.
pub fn anchor(centre: [f32; 3], facing: Direction, (width, height): (i32, i32)) -> Vec3 {
    let (sx, sz) = match facing {
        Direction::North => (0.0, -1.0),
        Direction::South => (0.0, 1.0),
        Direction::West => (-1.0, 0.0),
        _ => (1.0, 0.0),
    };
    let (cx, cz) = (sz, -sx);
    let [x, y, z] = centre.map(f64::from);
    Vec3 {
        x: (x + 0.46875 * sx - cx * offset(width)).floor(),
        y: (y - offset(height)).floor(),
        z: (z + 0.46875 * sz - cz * offset(width)).floor(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(centre: [f32; 3], facing: Direction, size: (i32, i32)) -> [f64; 3] {
        let v = anchor(centre, facing, size);
        [v.x, v.y, v.z]
    }

    #[test]
    fn a_1x1_painting_anchors_on_its_own_block() {
        assert_eq!(at([0.5, -58.5, 7.96875], Direction::North, (1, 1)), [0.0, -59.0, 7.0]);
    }

    #[test]
    fn a_1x2_painting_anchors_a_block_below_its_centre() {
        assert_eq!(at([10.5, -58.0, 7.96875], Direction::North, (1, 2)), [10.0, -59.0, 7.0]);
    }

    #[test]
    fn even_widths_anchor_on_the_counter_clockwise_middle_block() {
        // 4x2 facing north covering x 14..17, y -59..-58: Java's anchor is the second block from the viewer's left (x 16)
        assert_eq!(at([16.0, -58.0, 7.96875], Direction::North, (4, 2)), [16.0, -59.0, 7.0]);
        // counter-clockwise of west is south, of east north, of south east
        assert_eq!(at([7.96875, -58.0, 6.0], Direction::West, (4, 2)), [7.0, -59.0, 5.0]);
        assert_eq!(at([2.03125, -58.5, 3.0], Direction::East, (4, 1)), [2.0, -59.0, 3.0]);
        assert_eq!(at([4.0, -58.5, 2.03125], Direction::South, (2, 1)), [3.0, -59.0, 2.0]);
    }

    #[test]
    fn odd_sizes_anchor_on_the_middle_block() {
        assert_eq!(at([27.5, -57.5, 7.96875], Direction::North, (3, 3)), [27.0, -58.0, 7.0]);
        assert_eq!(at([32.5, -57.0, 7.96875], Direction::North, (3, 4)), [32.0, -58.0, 7.0]);
    }

    #[test]
    fn sizes_cover_the_registry() {
        let registries = crate::java::recorded::Registries::load().expect("data/config.bin is embedded");
        for name in names() {
            assert!(registries.id("minecraft:painting_variant", &format!("minecraft:{name}")).is_ok(), "{name}");
        }
        assert_eq!(registries.entries("minecraft:painting_variant").count(), SIZES.len());
    }
}
