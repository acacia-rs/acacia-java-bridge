//! Bedrock time of day → the Java world clock of the bot's dimension.

use acacia_bot::Bot;
use acacia_java_proto::{
    VarInt,
    server::play::chunks::{
        VarLong,
        world::{ClockState, ClockUpdate, SetTime},
    },
};

use acacia_anvil::dimension::JavaDimension;

use crate::java::recorded::Registries;

pub struct TimeSync {
    /// The `world_clock` registry id of the dimension type's default clock: the nether has none and both it and the End
    /// have fixed time.
    clock: Option<i32>,
    sent: Option<(i32, bool)>,
}

impl TimeSync {
    pub fn new(dim: &JavaDimension, registries: &Registries) -> anyhow::Result<Self> {
        let name = match dim.name {
            "the_nether" => None,
            "the_end" => Some("minecraft:the_end"),
            _ => Some("minecraft:overworld"),
        };
        let clock = name.map(|n| registries.id("minecraft:world_clock", n)).transpose()?.map(|id| id as i32);
        Ok(Self { clock, sent: None })
    }

    /// Only on change: both clients advance the clock themselves between updates.
    pub fn poll(&mut self, bot: &Bot) -> Option<SetTime> {
        let env = &bot.state().environment;
        let now = (env.time, env.time_paused);
        if self.sent == Some(now) {
            return None;
        }
        self.sent = Some(now);
        let ticks = i64::from(env.time.max(0));
        let state = ClockState { total_ticks: VarLong(ticks), partial_tick: 0.0, rate: if env.time_paused { 0.0 } else { 1.0 } };
        Some(SetTime { game_time: ticks, clocks: self.clock.map(|clock| ClockUpdate { clock: VarInt(clock), state }).into_iter().collect() })
    }
}
