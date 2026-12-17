//! Item data Bedrock keeps outside the item: a bundle's contents (its own container) and where a lodestone compass
//! points (a position tracking database the client queries by the item's `trackingHandle`).

use std::collections::HashMap;

use acacia_bot::{
    Bot,
    proto::{
        Packet, RawPacket,
        nbt::Value,
        packets::{PositionTrackingDbBroadcast, PositionTrackingDbBroadcastBroadcastAction, PositionTrackingDbRequest, PositionTrackingDbRequestAction},
    },
    state::ItemStack as BedrockStack,
};
use acacia_java_proto::{actions::BlockPos, item::typed::LodestoneTracker};

pub const TRACKING_PACKET: u32 = PositionTrackingDbBroadcast::ID;

const DIMENSIONS: [&str; 3] = ["minecraft:overworld", "minecraft:the_nether", "minecraft:the_end"];

#[derive(Default)]
pub struct Lodestones {
    /// Asked handles; `None` until the answer, and for a lodestone that is gone.
    targets: HashMap<i32, Option<(String, BlockPos)>>,
}

impl Lodestones {
    pub fn observe(&mut self, packet: &RawPacket) {
        if packet.id != TRACKING_PACKET {
            return;
        }
        let Ok(p) = packet.decode::<PositionTrackingDbBroadcast>() else { return };
        let target = match p.broadcast_action {
            PositionTrackingDbBroadcastBroadcastAction::Update => p.nbt.decode().ok().and_then(|nbt| target(&nbt.value)),
            _ => None,
        };
        self.targets.insert(p.tracking_id, target);
    }

    /// The compass's component, asking the server where it points the first time it is seen.
    pub fn tracker(&mut self, bot: &Bot, compass: &BedrockStack) -> Option<LodestoneTracker> {
        let Some(Value::Int(handle)) = compass.nbt.as_ref()?.value.get("trackingHandle") else { return None };
        let target = self.targets.entry(*handle).or_insert_with(|| {
            if let Some(b) = bot.bedrock() {
                b.client().send(&PositionTrackingDbRequest { action: PositionTrackingDbRequestAction::Query, tracking_id: *handle });
            }
            None
        });
        Some(LodestoneTracker { target: target.clone(), tracked: true })
    }
}

fn target(nbt: &Value) -> Option<(String, BlockPos)> {
    let Some(Value::Int(dimension)) = nbt.get("dim") else { return None };
    let Some(Value::List(pos)) = nbt.get("pos") else { return None };
    let [Value::Int(x), Value::Int(y), Value::Int(z)] = pos.items[..] else { return None };
    Some(((*DIMENSIONS.get(usize::try_from(*dimension).ok()?)?).to_owned(), BlockPos([x, y, z])))
}

/// The stacks in a bundle, in the server's order.
pub fn bundled<'a>(bot: &'a Bot, bundle: &BedrockStack) -> impl Iterator<Item = &'a BedrockStack> {
    let id = match bundle.nbt.as_ref().and_then(|n| n.value.get("bundle_id")) {
        Some(Value::Int(id)) => u32::try_from(*id).ok(),
        _ => None,
    };
    id.and_then(|id| bot.state().inventory.dynamic_container(id)).unwrap_or_default().iter().filter(|s| !s.is_empty())
}
