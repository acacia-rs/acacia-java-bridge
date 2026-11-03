use acacia_bot::{Bot, BotConfig, client::Client};
use anyhow::Context;

use crate::Args;

pub async fn connect(args: &Args) -> anyhow::Result<Bot> {
    let client = Client::builder(&args.server).offline(&args.offline).mouse_input(true);
    let config = BotConfig { physics: true, mouse_input: true, ..BotConfig::default() };
    let mut bot = Bot::connect(client, config).await.with_context(|| format!("joining {}", args.server))?;
    // state fills in from next(): the spawn packets are only applied once the bot ticks
    bot.wait_ticks(SPAWN_TICKS).await.context("waiting for the Bedrock spawn")?;
    Ok(bot)
}

const SPAWN_TICKS: u32 = 10;
