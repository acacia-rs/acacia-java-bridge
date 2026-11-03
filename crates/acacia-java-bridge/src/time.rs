//! Bedrock time of day → Java's overworld world clock.

use acacia_bot::Bot;
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_set_time::{ClientboundSetTime, ClockState},
};
use azalea_registry::{DataRegistry, data::WorldClock};
use indexmap::IndexMap;

use crate::java::recorded::Registries;

pub struct TimeSync {
    clock: WorldClock,
    sent: Option<(i32, bool)>,
}

impl TimeSync {
    pub fn new(registries: &Registries) -> anyhow::Result<Self> {
        let clock = WorldClock::new_raw(registries.id("minecraft:world_clock", "minecraft:overworld")?);
        Ok(Self { clock, sent: None })
    }

    /// Only on change: both clients advance the clock themselves between updates.
    pub fn poll(&mut self, bot: &Bot) -> Option<ClientboundGamePacket> {
        let env = &bot.state().environment;
        let now = (env.time, env.time_paused);
        if self.sent == Some(now) {
            return None;
        }
        self.sent = Some(now);
        let state = ClockState { total_ticks: env.time.max(0) as u64, partial_tick: 0.0, rate: if env.time_paused { 0.0 } else { 1.0 } };
        Some(ClientboundGamePacket::SetTime(ClientboundSetTime {
            game_time: env.time.max(0) as u64,
            clock_updates: IndexMap::from([(self.clock, state)]),
        }))
    }
}
