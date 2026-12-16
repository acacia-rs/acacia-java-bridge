//! Configuration of the headless client, ending in the play state.

use std::{collections::BTreeMap, net::SocketAddr};

use acacia_java_client::Link;
use acacia_java_proto::packets::{Empty, SelectKnownPacks};
use acacia_java_proto::{Wire, ids};

use crate::login::login;

pub async fn join(addr: &SocketAddr) -> anyhow::Result<Link> {
    use ids::configuration::{clientbound as from, serverbound as to};
    let mut conn = login(addr, "probe").await?;
    let mut config = BTreeMap::<&str, u32>::new();
    loop {
        let (id, body) = conn.read().await?;
        *config.entry(from::name(id).unwrap_or("unknown")).or_default() += 1;
        match id {
            from::SELECT_KNOWN_PACKS => conn.send(to::SELECT_KNOWN_PACKS, &SelectKnownPacks::read(&mut &body[..])?).await?,
            from::FINISH_CONFIGURATION => break,
            _ => {}
        }
    }
    conn.send(to::FINISH_CONFIGURATION, &Empty {}).await?;
    println!("config: {config:?}");
    Ok(Link::spawn(conn, Default::default()))
}
