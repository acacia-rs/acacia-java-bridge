//! Where and how Java wants a vehicle: Bedrock's wire pose is not always the Java entity pose.

use acacia_bot::{proto::types::Vec3f, state::Entity};

/// How far above the hull's bottom (Java's position) Bedrock reports a boat.
const BOAT_LIFT: f32 = 0.375;
/// A Bedrock boat at yaw 0 heads +x (acacia's boat physics moves it that way); a Java boat at yaw 0 heads +z.
const BOAT_TURN: f32 = -90.0;

pub fn is_boat(kind: &str) -> bool {
    matches!(kind, "minecraft:boat" | "minecraft:chest_boat")
}

/// The Java entity position for `e`: feet for players, hull bottom for boats, the wire position otherwise.
pub fn java_feet(e: &Entity) -> Vec3f {
    let mut p = e.feet();
    if is_boat(&e.kind) {
        p.y -= BOAT_LIFT;
    }
    p
}

/// The Java yaw for `e`.
pub fn java_yaw(e: &Entity) -> f32 {
    if is_boat(&e.kind) { e.yaw + BOAT_TURN } else { e.yaw }
}
