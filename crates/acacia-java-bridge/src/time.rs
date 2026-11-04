//! Bedrock time of day → the Java world clock of the bot's dimension.

use acacia_bot::Bot;
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_set_time::{ClientboundSetTime, ClockState},
};
use azalea_registry::{DataRegistry, data::WorldClock};

use acacia_anvil::dimension::JavaDimension;

use crate::java::recorded::Registries;

pub struct TimeSync {
    /// The dimension type's default clock: the nether has none and both it and the End have fixed time.
    clock: Option<WorldClock>,
    sent: Option<(i32, bool)>,
}

impl TimeSync {
    pub fn new(dim: &JavaDimension, registries: &Registries) -> anyhow::Result<Self> {
        let name = match dim.name {
            "the_nether" => None,
            "the_end" => Some("minecraft:the_end"),
            _ => Some("minecraft:overworld"),
        };
        let clock = name.map(|n| registries.id("minecraft:world_clock", n)).transpose()?.map(WorldClock::new_raw);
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
            clock_updates: self.clock.map(|clock| (clock, state)).into_iter().collect(),
        }))
    }
}
