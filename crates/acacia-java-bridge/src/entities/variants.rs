//! Bedrock variant numbers → the Java data-registry entry ids (cat and wolf), by recorded network id.

use crate::java::recorded::Registries;

/// Java entry names indexed by Bedrock's `Variant` value, from the `minecraft:variant` groups of the BDS 1.26.52
/// `cat.json` / `wolf.json` (Bedrock's tuxedo is Java's `black`, its black is `all_black`).
const CATS: &[&str] = &["white", "black", "red", "siamese", "british_shorthair", "calico", "persian", "ragdoll", "tabby", "all_black", "jellie"];
const WOLVES: &[&str] = &["pale", "ashen", "black", "chestnut", "rusty", "snowy", "spotted", "striped", "woods"];

pub struct Variants {
    cats: Vec<Option<i32>>,
    wolves: Vec<Option<i32>>,
}

impl Variants {
    pub fn new(registries: &Registries) -> Self {
        Self { cats: table(registries, "minecraft:cat_variant", CATS), wolves: table(registries, "minecraft:wolf_variant", WOLVES) }
    }

    pub fn cat(&self, bedrock: i32) -> Option<i32> {
        self.cats.get(usize::try_from(bedrock).ok()?).copied().flatten()
    }

    pub fn wolf(&self, bedrock: i32) -> Option<i32> {
        self.wolves.get(usize::try_from(bedrock).ok()?).copied().flatten()
    }
}

fn table(registries: &Registries, registry: &str, names: &[&str]) -> Vec<Option<i32>> {
    names.iter().map(|n| registries.id(registry, &format!("minecraft:{n}")).ok().map(|id| id as i32)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_in_the_recorded_registries() {
        let variants = Variants::new(&Registries::load().expect("data/config.bin is embedded"));
        assert!(variants.cats.iter().all(Option::is_some) && variants.wolves.iter().all(Option::is_some));
    }
}
