//! A second Bedrock player for headless tests: joins offline and walks a square around spawn until killed.
//! usage: bedrock_walker <server> [name]

use acacia_bot::{Bot, BotConfig, client::{Client, auth::login::Skin}, pathfind::Goal};

const CORNERS: [[i32; 3]; 4] = [[4, -60, 4], [-4, -60, 4], [-4, -60, -4], [4, -60, -4]];

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let server = args.next().expect("usage: bedrock_walker <server> [name]");
    let name = args.next().unwrap_or_else(|| "Walker".into());
    let mut client = Client::builder(&server).offline(&name);
    // WALKER_CAPE=1: wear the flat classic skin with a solid red cape instead of the pool skin
    if std::env::var_os("WALKER_CAPE").is_some() {
        client = client.skin(Skin::classic_with_cape(64, 32, &[230, 20, 20, 255].repeat(64 * 32)));
    }
    let mut bot = Bot::connect(client, BotConfig { physics: true, ..BotConfig::default() }).await?;
    bot.wait_ticks(20).await?;
    // WALKER_DIG=x,y,z: break that block first, so the server sends the other player's dig particles
    if let Some(target) = std::env::var("WALKER_DIG").ok().and_then(|s| s.split(',').map(|c| c.parse().ok()).collect::<Option<Vec<i32>>>()) {
        bot.wait_ticks(160).await?;
        let result = bot.break_block([target[0], target[1], target[2]]).await;
        eprintln!("walker dig {target:?}: {result:?}");
    }
    // WALKER_MAP=1|x,y,z: once the console has given it an empty map (replaceitem ... slot.hotbar 0 map 1), fill it and
    // keep it in hand, or put it into the frame at x,y,z (the north face, the way tests hang them)
    if let Ok(spec) = std::env::var("WALKER_MAP") {
        while bot.state().items.name(bot.state().inventory.held().network_id) != Some("minecraft:empty_map") {
            bot.wait_ticks(10).await?;
        }
        eprintln!("walker map: {:?}", bot.make_map().await);
        if let Some(at) = spec.split(',').map(|c| c.parse().ok()).collect::<Option<Vec<i32>>>().filter(|c| c.len() == 3) {
            bot.wait_ticks(20).await?;
            eprintln!("walker frame {at:?}: {:?}", bot.use_item_on_block([at[0], at[1], at[2]], acacia_bot::interact::Face::North).await);
        }
    }
    // WALKER_GLIDE=1: wait to be given an elytra and teleported up (tests do both), then glide until killed
    if std::env::var_os("WALKER_GLIDE").is_some() {
        loop {
            bot.wait_ticks(20).await?;
            if bot.wears_elytra() && bot.state().player.position.y > -50.0 {
                let result = bot.start_gliding().await;
                eprintln!("walker glide: {result:?}");
                break;
            }
        }
        loop {
            bot.wait_ticks(20).await?;
        }
    }
    // WALKER_STAY=1: stand where the server put it (tests tp it into view)
    while std::env::var_os("WALKER_STAY").is_some() {
        bot.wait_ticks(20).await?;
    }
    for corner in CORNERS.iter().cycle() {
        if let Err(e) = bot.goto(Goal::Block(*corner)).await {
            eprintln!("walker: {e:?}");
            bot.wait_ticks(20).await?;
        }
    }
    Ok(())
}
