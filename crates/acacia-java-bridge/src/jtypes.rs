//! Small Java-side value types the bridge passes around; the wire forms are acacia-java-proto's.

pub use acacia_java_proto::types::Vec3;

pub fn distance(a: Vec3, b: Vec3) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

/// A Java entity id (`Entity.getId`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MinecraftEntityId(pub i32);

/// Yaw and pitch in degrees; pitch is held within ±90 as vanilla does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookDirection {
    y_rot: f32,
    x_rot: f32,
}

impl LookDirection {
    pub fn new(y_rot: f32, x_rot: f32) -> Self {
        Self { y_rot, x_rot: x_rot.clamp(-90.0, 90.0) }
    }

    pub fn y_rot(&self) -> f32 {
        self.y_rot
    }

    pub fn x_rot(&self) -> f32 {
        self.x_rot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_is_clamped_and_yaw_is_not() {
        let look = LookDirection::new(725.0, -120.0);
        assert_eq!((look.y_rot(), look.x_rot()), (725.0, -90.0));
    }
}
