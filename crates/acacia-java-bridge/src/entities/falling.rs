//! Falling blocks: Bedrock keeps the block's network id (a hash on BDS) in `Variant`; Java wants its state id as the
//! spawn data.

use std::sync::Arc;

use acacia_anvil::mapping::StateMap;
use acacia_bot::{Bot, proto::types::MetadataDictionaryItemKey as Key, state::Entity};
use acacia_world::World;

#[derive(Default)]
pub struct FallingBlocks {
    map: Option<(Arc<World>, StateMap)>,
}

impl FallingBlocks {
    /// The Java state of the falling block `e`, air when the world or the id is unknown.
    pub fn state(&mut self, bot: &Bot, e: &Entity) -> i32 {
        let Some(world) = bot.bedrock().and_then(|b| b.world()).and_then(|w| w.view()).map(|v| v.world().clone()) else { return 0 };
        // BDS sends the block's network hash (a signed 32-bit wrap); a server without hashed ids sends the runtime id
        let variant = e.metadata.int(Key::Variant) as u32;
        let runtime_id = world.registry().runtime_id_from_hash(variant).unwrap_or(variant);
        if self.map.as_ref().is_none_or(|(w, _)| !Arc::ptr_eq(w, &world)) {
            let map = StateMap::new(world.registry());
            self.map = Some((world, map));
        }
        self.map.as_ref().map_or(0, |(_, map)| i32::from(map.java(runtime_id)))
    }
}
