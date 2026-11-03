//! A second Bedrock player for headless tests: joins offline and walks a square around spawn until killed.
//! usage: bedrock_walker <server> [name]

use acacia_bot::{Bot, BotConfig, client::Client, pathfind::Goal};

const CORNERS: [[i32; 3]; 4] = [[4, -60, 4], [-4, -60, 4], [-4, -60, -4], [4, -60, -4]];

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let server = args.next().expect("usage: bedrock_walker <server> [name]");
    let name = args.next().unwrap_or_else(|| "Walker".into());
    let client = Client::builder(&server).offline(&name);
    let mut bot = Bot::connect(client, BotConfig { physics: true, ..BotConfig::default() }).await?;
    bot.wait_ticks(20).await?;
    for corner in CORNERS.iter().cycle() {
        if let Err(e) = bot.goto(Goal::Block(*corner)).await {
            eprintln!("walker: {e:?}");
            bot.wait_ticks(20).await?;
        }
    }
    Ok(())
}
