//! Prints the item NBT the Bedrock server sends in `CreativeContent`, one line per item name and metadata with any.
//! usage: creative_nbt <server>; see tools/creative-nbt.sh.

use acacia_bot::{Bot, BotConfig, client::Client};

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let server = std::env::args().nth(1).expect("usage: creative_nbt <server>");
    let mut bot = Bot::connect(Client::builder(&server).offline("Auditor"), BotConfig::default()).await?;
    bot.wait_ticks(40).await?;
    let state = bot.state();
    let mut seen = std::collections::HashSet::new();
    let items = state.creative.items();
    eprintln!("creative items: {}", items.len());
    for item in items {
        let stack = &item.stack;
        let Some(nbt) = &stack.nbt else { continue };
        let name = state.items.name(stack.network_id).unwrap_or("?");
        if !seen.insert((name.to_owned(), stack.metadata)) {
            continue;
        }
        let text = format!("{:?}", nbt.value);
        println!("NBT {name} meta={} {}", stack.metadata, text.chars().take(400).collect::<String>());
    }
    let metas: std::collections::BTreeSet<_> = items.iter().filter(|i| i.stack.metadata != 0).map(|i| state.items.name(i.stack.network_id).unwrap_or("?")).collect();
    println!("META {metas:?}");
    Ok(())
}
