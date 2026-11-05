//! Armor stand flags and pose. Bedrock stands always show arms and a base plate and have one of 13 preset poses
//! (`ArmorStandPoseIndex`); the rotations are the pack's `armor_stand.animation.json` offsets, in degrees as
//! Java's `Rotations` (the default pose equals Java's default). Bedrock's yaw sign is assumed to match Java's.

use acacia_bot::{proto::types::MetadataDictionaryItemKey as Key, state::Entity};
use azalea_entity::{EntityDataItem, EntityDataValue, Rotations};

const CLIENT_FLAGS: u8 = 15;
const HEAD_POSE: u8 = 16;
const SMALL: u8 = 0x1;
const SHOW_ARMS: u8 = 0x4;
/// Bedrock stands scaled below this are Java's small stands.
const SMALL_SCALE: f32 = 0.75;

type Pose = [[f32; 3]; 6];

const NONE: Pose = [[0.0; 3]; 6];

/// Head, body, left arm, right arm, left leg, right leg, by `ArmorStandPoseIndex`.
const POSES: [Pose; 13] = [
    [[0.0; 3], [0.0; 3], [-10.0, 0.0, -10.0], [-15.0, 0.0, 10.0], [-1.0, 0.0, -1.0], [1.0, 0.0, 1.0]],
    NONE,
    [[15.0, 0.0, 0.0], [0.0, 0.0, 2.0], [-30.0, 15.0, 15.0], [-60.0, -20.0, -10.0], [-1.0, 0.0, -1.0], [1.0, 0.0, 1.0]],
    [[-5.0, 0.0, 0.0], [0.0, 0.0, 2.0], [10.0, 0.0, -5.0], [-60.0, 20.0, -10.0], [-3.0, -3.0, -3.0], [3.0, 3.0, 3.0]],
    [[-15.0, 0.0, 0.0], [0.0, 0.0, -2.0], [20.0, 0.0, -10.0], [-110.0, 50.0, 0.0], [5.0, -3.0, -3.0], [-5.0, 3.0, 3.0]],
    [[-15.0, 0.0, 0.0], [0.0; 3], [-110.0, 35.0, 0.0], [-110.0, -35.0, 0.0], [5.0, -3.0, -3.0], [-5.0, 3.0, 3.0]],
    [[-15.0, 0.0, 0.0], [0.0; 3], [-110.0, -35.0, 0.0], [-110.0, 35.0, 0.0], [5.0, -3.0, -3.0], [-5.0, 3.0, 3.0]],
    [[0.0; 3], [0.0; 3], [10.0, 0.0, -5.0], [-70.0, -40.0, 0.0], [-1.0, 0.0, -1.0], [1.0, 0.0, 1.0]],
    [[16.0, 20.0, 0.0], [0.0; 3], [4.0, 8.0, 237.0], [246.0, 0.0, 89.0], [-14.0, -18.0, -16.0], [8.0, 20.0, 4.0]],
    [[-10.0, 0.0, -5.0], [0.0; 3], [-105.0, 0.0, 0.0], [-100.0, 0.0, 0.0], [7.0, 0.0, 0.0], [-46.0, 0.0, 0.0]],
    [[-5.0, 18.0, 0.0], [0.0, 22.0, 0.0], [8.0, 0.0, -114.0], [0.0, 84.0, 111.0], [-111.0, 55.0, 0.0], [0.0, 23.0, -13.0]],
    [[-10.0, -20.0, 0.0], [0.0, -18.0, 0.0], [0.0, 0.0, -112.0], [8.0, 90.0, 111.0], [0.0, 0.0, 13.0], [-119.0, -42.0, 0.0]],
    [[-4.0, 67.0, 0.0], [0.0, 8.0, 0.0], [16.0, 32.0, -8.0], [-99.0, 63.0, 0.0], [0.0, -75.0, -8.0], [4.0, 63.0, 8.0]],
];

/// The stand's client flags and its six poses.
pub fn data(e: &Entity) -> Vec<EntityDataItem> {
    let scale = e.metadata.scale();
    let small = scale > 0.0 && scale < SMALL_SCALE;
    let flags = SHOW_ARMS | if small { SMALL } else { 0 };
    let mut out = vec![EntityDataItem { index: CLIENT_FLAGS, value: EntityDataValue::Byte(flags) }];
    let pose = pose(e.metadata.int(Key::ArmorStandPoseIndex));
    out.extend(pose.iter().enumerate().map(|(i, [x, y, z])| EntityDataItem {
        index: HEAD_POSE + i as u8,
        value: EntityDataValue::Rotations(Rotations { x: *x, y: *y, z: *z }),
    }));
    out
}

/// An index outside the table keeps the default pose.
fn pose(index: i32) -> &'static Pose {
    usize::try_from(index).ok().and_then(|i| POSES.get(i)).unwrap_or(&POSES[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_pose_is_javas() {
        assert_eq!(pose(0)[2], [-10.0, 0.0, -10.0]);
        assert_eq!(pose(0)[3], [-15.0, 0.0, 10.0]);
    }

    #[test]
    fn pose_index_picks_the_row() {
        assert_eq!(pose(1), &NONE);
        assert_eq!(pose(9)[3], [-100.0, 0.0, 0.0]);
        assert_eq!(pose(12)[0], [-4.0, 67.0, 0.0]);
    }

    #[test]
    fn unknown_index_is_the_default() {
        assert_eq!(pose(-1), &POSES[0]);
        assert_eq!(pose(13), &POSES[0]);
    }
}
