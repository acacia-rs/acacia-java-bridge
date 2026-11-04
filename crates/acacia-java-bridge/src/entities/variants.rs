//! Bedrock variant numbers → the Java data-registry entries (cat and wolf), by recorded network id.

use azalea_registry::{
    DataRegistry,
    data::{CatVariant, WolfVariant},
};

use crate::java::recorded::Registries;

/// Java entry names indexed by Bedrock's `Variant` value (unverified against a live BDS for wolves).
const CATS: &[&str] = &["white", "black", "red", "siamese", "british_shorthair", "calico", "persian", "ragdoll", "tabby", "all_black", "jellie"];
const WOLVES: &[&str] = &["pale", "ashen", "black", "chestnut", "rusty", "snowy", "spotted", "striped", "woods"];

pub struct Variants {
    cats: Vec<Option<CatVariant>>,
    wolves: Vec<Option<WolfVariant>>,
}

impl Variants {
    pub fn new(registries: &Registries) -> Self {
        Self {
            cats: table(registries, "minecraft:cat_variant", CATS, CatVariant::new_raw),
            wolves: table(registries, "minecraft:wolf_variant", WOLVES, WolfVariant::new_raw),
        }
    }

    pub fn cat(&self, bedrock: i32) -> Option<CatVariant> {
        self.cats.get(usize::try_from(bedrock).ok()?).copied().flatten()
    }

    pub fn wolf(&self, bedrock: i32) -> Option<WolfVariant> {
        self.wolves.get(usize::try_from(bedrock).ok()?).copied().flatten()
    }
}

fn table<T>(registries: &Registries, registry: &str, names: &[&str], make: fn(u32) -> T) -> Vec<Option<T>> {
    names.iter().map(|n| registries.id(registry, &format!("minecraft:{n}")).ok().map(make)).collect()
}
