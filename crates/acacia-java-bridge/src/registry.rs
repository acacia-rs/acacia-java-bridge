//! Registry entries by name and protocol id, from acacia-java-proto's 26.3 tables (docs/PROTOCOL_AUDIT.md).

use std::{collections::HashMap, sync::LazyLock};

use acacia_java_proto::{entity_types::ENTITY_TYPES, registry as tables};

struct Index {
    names: Vec<&'static str>,
    ids: HashMap<&'static str, i32>,
}

impl Index {
    fn new(names: impl Iterator<Item = &'static str>) -> Self {
        let names: Vec<_> = names.collect();
        let ids = names.iter().enumerate().map(|(i, n)| (*n, i as i32)).collect();
        Self { names, ids }
    }

    fn id(&self, name: &str) -> Option<i32> {
        self.ids.get(name).copied().or_else(|| if name.contains(':') { None } else { self.ids.get(format!("minecraft:{name}").as_str()).copied() })
    }
}

macro_rules! kind {
    ($(#[$doc:meta])* $name:ident, $names:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub struct $name(pub i32);

        #[allow(dead_code)] // each kind uses a different subset
        impl $name {
            fn index() -> &'static Index {
                static INDEX: LazyLock<Index> = LazyLock::new(|| Index::new($names));
                &INDEX
            }

            /// By full name or the bare name of the `minecraft` namespace.
            pub fn from_name(name: &str) -> Option<Self> {
                Self::index().id(name).map(Self)
            }

            /// For names the bridge itself spells; a missing one is a bug the tests catch.
            pub fn named(name: &str) -> Self {
                Self::from_name(name).unwrap_or_else(|| panic!("no {} named {name}", stringify!($name)))
            }

            pub fn all() -> impl Iterator<Item = Self> {
                (0..Self::index().names.len() as i32).map(Self)
            }

            pub fn from_id(id: i32) -> Option<Self> {
                usize::try_from(id).ok().filter(|i| *i < Self::index().names.len()).map(|_| Self(id))
            }

            /// The full name, `minecraft:` included.
            pub fn name(self) -> &'static str {
                Self::index().names[self.0 as usize]
            }
        }
    };
}

kind!(ItemKind, tables::ITEM.names());
kind!(BlockKind, tables::BLOCK.names());
kind!(EntityKind, ENTITY_TYPES.iter().copied());
kind!(SoundEvent, tables::SOUND_EVENT.names());
kind!(ParticleKind, tables::PARTICLE_TYPE.names());
kind!(BlockEntityKind, tables::BLOCK_ENTITY_TYPE.names());
kind!(MobEffect, tables::MOB_EFFECT.names());
kind!(Potion, tables::POTION.names());
kind!(MenuKind, tables::MENU.names());
kind!(Attribute, tables::ATTRIBUTE.names());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_ids_agree() {
        assert_eq!(ItemKind::named("diamond_sword").name(), "minecraft:diamond_sword");
        assert_eq!(ItemKind::from_name("minecraft:stone"), Some(ItemKind(1)));
        assert_eq!(MobEffect::named("speed"), MobEffect(0));
        assert_eq!(SoundEvent::named("block.note_block.harp"), SoundEvent(1171));
        assert_eq!(EntityKind::named("player").name(), "minecraft:player");
        assert_eq!(ItemKind::from_id(-1), None);
        assert_eq!(ItemKind::from_name("nope"), None);
    }
}
