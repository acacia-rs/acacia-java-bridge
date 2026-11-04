//! The id tables: `data/effects.tsv` (generated, see `tools/gen-effects.py`) then `data/effects_hand.tsv`, whose
//! rows win. Row kinds are listed in the generator; the hand file adds `alias`, `lsound`, `lparticle`, `lgeneric`
//! and `mute` (whose Java column is a placeholder).

use std::{
    collections::{HashMap, HashSet},
    str::FromStr,
    sync::LazyLock,
};

use azalea_registry::builtin::{ParticleKind, SoundEvent};

pub static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    Tables::parse([include_str!("../../data/effects.tsv"), include_str!("../../data/effects_hand.tsv")])
});

type Pair = (&'static str, &'static str);

#[derive(Default)]
pub struct Tables {
    pub named: HashMap<&'static str, SoundEvent>,
    pub entity: HashMap<Pair, SoundEvent>,
    pub blockid: HashMap<Pair, SoundEvent>,
    /// A Bedrock level event that is a sound by itself (`SoundPop`).
    pub lsound: HashMap<&'static str, SoundEvent>,
    pub pid: HashMap<&'static str, ParticleKind>,
    pub pevent: HashMap<&'static str, ParticleKind>,
    /// A Bedrock level event that is a particle by itself (`ParticleCritical`).
    pub lparticle: HashMap<&'static str, ParticleKind>,
    /// A generic level event (`LevelEventGeneric`) that is a particle at the position in its NBT.
    pub lgeneric: HashMap<&'static str, ParticleKind>,
    pub alias: HashMap<&'static str, &'static str>,
    /// (event, entity type) pairs Java has no sound for; the type may be empty for any.
    pub mute: HashSet<Pair>,
    pub unparsed: Vec<&'static str>,
}

impl Tables {
    fn parse<const N: usize>(files: [&'static str; N]) -> Self {
        let mut t = Tables::default();
        for line in files.into_iter().flat_map(str::lines) {
            let mut f = line.split('\t');
            let (Some(kind), Some(a), Some(b), Some(java)) = (f.next(), f.next(), f.next(), f.next()) else { continue };
            t.insert(kind, a, b, java);
        }
        t
    }

    fn insert(&mut self, kind: &str, a: &'static str, b: &'static str, java: &'static str) {
        let (sound, particle) = (SoundEvent::from_str(java).ok(), ParticleKind::from_str(java).ok());
        match (kind, sound, particle) {
            ("mute", ..) => drop(self.mute.insert((a, b))),
            ("lgeneric", _, Some(p)) => drop(self.lgeneric.insert(a, p)),
            ("named", Some(s), _) => drop(self.named.insert(a, s)),
            ("entity", Some(s), _) => drop(self.entity.insert((a, b), s)),
            ("blockid", Some(s), _) => drop(self.blockid.insert((a, b), s)),
            ("lsound", Some(s), _) => drop(self.lsound.insert(a, s)),
            ("pid", _, Some(p)) => drop(self.pid.insert(a, p)),
            ("pevent", _, Some(p)) => drop(self.pevent.insert(a, p)),
            ("lparticle", _, Some(p)) => drop(self.lparticle.insert(a, p)),
            ("alias", ..) => drop(self.alias.insert(a, java)),
            _ => self.unparsed.push(java),
        }
    }
}

/// Lowercase, no underscores: how the generator keys events.
pub fn norm(name: &str) -> String {
    name.chars().filter(|c| *c != '_').flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_java_name_is_known_to_azalea() {
        assert!(TABLES.unparsed.is_empty(), "not in azalea's 26.3 registries: {:?}", TABLES.unparsed);
    }

    #[test]
    fn inverts_geyser() {
        let t = &*TABLES;
        assert_eq!(t.named.get("mob.cow.hurt"), Some(&SoundEvent::from_str("entity.cow.hurt").unwrap()));
        assert!(t.entity.contains_key(&("hurt", "minecraft:zombie")));
        assert!(t.pid.contains_key("minecraft:villager_angry"));
    }
}
