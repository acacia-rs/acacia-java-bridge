//! The brewing stand: which Java input slot takes a shift-clicked stack, and the screen's two properties.

use std::collections::HashMap;

/// Java's slot positions among the stand's inputs: three bottles, the ingredient, the fuel.
const BOTTLES: std::ops::Range<usize> = 0..3;
const INGREDIENT: usize = 3;
const FUEL: usize = 4;

/// Whether the input at `position` takes an item of this name (shift-click routing).
pub fn takes(position: Option<usize>, name: &str) -> bool {
    let bottle = name.ends_with("potion");
    match position {
        Some(p) if BOTTLES.contains(&p) => bottle,
        Some(FUEL) => name == "minecraft:blaze_powder",
        Some(INGREDIENT) => !bottle && name != "minecraft:blaze_powder",
        _ => false,
    }
}

/// Java's brew time (property 0, counts down from 400) and fuel (property 1, of 20) from Bedrock's data, which a
/// BDS sends as 0 brew time, 1 fuel left, 2 fuel total.
pub fn properties(data: &HashMap<i32, i32>) -> Vec<(u16, u16)> {
    let get = |key| data.get(&key).map_or(0, |&v| v.clamp(0, i32::from(u16::MAX)) as u16);
    vec![(0, get(0)), (1, get(1))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potions_go_to_bottles_blaze_to_fuel() {
        assert!(takes(Some(0), "minecraft:potion"));
        assert!(takes(Some(2), "minecraft:splash_potion"));
        assert!(!takes(Some(0), "minecraft:nether_wart"));
        assert!(takes(Some(FUEL), "minecraft:blaze_powder"));
        assert!(takes(Some(INGREDIENT), "minecraft:nether_wart"));
        assert!(!takes(Some(INGREDIENT), "minecraft:potion"));
    }
}
