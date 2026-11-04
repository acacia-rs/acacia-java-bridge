//! Falling blocks: Bedrock keeps the block's runtime id in `Variant`; Java wants its state id as the spawn data.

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
        let Some(world) = bot.world().and_then(|w| w.view()).map(|v| v.world().clone()) else { return 0 };
        let Ok(runtime_id) = u32::try_from(e.metadata.int(Key::Variant)) else { return 0 };
        if self.map.as_ref().is_none_or(|(w, _)| !Arc::ptr_eq(w, &world)) {
            let map = StateMap::new(world.registry());
            self.map = Some((world, map));
        }
        self.map.as_ref().map_or(0, |(_, map)| i32::from(map.java(runtime_id)))
    }
}
