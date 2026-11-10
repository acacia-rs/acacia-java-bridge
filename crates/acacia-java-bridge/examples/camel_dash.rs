//! Bedrock-only camel dash probe: waits to be seated on a camel (console `ride`), walks, holds jump for HOLD ticks,
//! releases, and prints the camel's speed each 2 ticks. usage: camel_dash <server> [hold ticks]; see tools/camel-probe.sh.

use acacia_bot::{Bot, BotConfig, client::Client, state::Trackers};

fn camel_pos(bot: &Bot) -> Option<(f32, f32, f32)> {
    let e = bot.state().entities.get(bot.vehicle()?.runtime_id?)?;
    Some((e.position.x, e.position.y, e.position.z))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let server = args.next().expect("usage: camel_dash <server> [hold ticks]");
    let hold: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(20);
    let client = Client::builder(&server).offline("Rider");
    let trackers = Trackers { entities: true, ..Trackers::default() };
    let mut bot = Bot::connect(client, BotConfig { physics: true, trackers, ..BotConfig::default() }).await?;
    while bot.vehicle().is_none() {
        bot.wait_ticks(5).await?;
    }
    eprintln!("seated on {:?}", bot.vehicle().map(|v| v.kind.clone()));
    bot.wait_ticks(20).await?;
    let phases: [(&str, u32, bool, bool); 4] = [("walk", 30, true, false), ("hold", hold, true, true), ("release", 60, true, false), ("rest", 30, false, false)];
    let mut last = camel_pos(&bot).unwrap_or_default();
    let mut peak = 0.0f32;
    let mut start = last;
    for (name, ticks, forward, jump) in phases {
        for t in 0..ticks {
            if let Some(c) = bot.controls() {
                c.forward = f32::from(forward);
                c.jump = jump;
            }
            bot.wait_ticks(1).await?;
            let now = camel_pos(&bot).unwrap_or_default();
            let speed = ((now.0 - last.0).powi(2) + (now.2 - last.2).powi(2)).sqrt() * 20.0;
            peak = peak.max(speed);
            if t % 2 == 0 {
                eprintln!("{name} t={t} pos=({:.2},{:.2},{:.2}) speed={speed:.2} b/s", now.0, now.1, now.2);
            }
            last = now;
        }
        if name == "walk" {
            start = last;
        }
    }
    eprintln!("RESULT hold={hold} peak_speed={peak:.2} b/s walk_end=({:.2},{:.2}) end=({:.2},{:.2})", start.0, start.2, last.0, last.2);
    Ok(())
}
