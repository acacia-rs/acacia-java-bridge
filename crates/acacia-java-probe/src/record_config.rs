//! Records a vanilla 26.3 server's configuration phase into data/config.bin (see `java::recorded`).
//! Usage: `cargo run -p acacia-java-probe --bin record_config -- <host:port> <out>` against an offline-mode server.

use std::net::SocketAddr;

use acacia_java_bridge::java::recorded;
use acacia_java_proto::packets::{Empty, SelectKnownPacks};
use acacia_java_proto::{Wire, ids, write_varint};
use anyhow::Context;

#[path = "java_probe/login.rs"]
mod login;

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    use ids::configuration::{clientbound as from, serverbound as to};
    let mut args = std::env::args().skip(1);
    let addr: SocketAddr = args.next().context("server address")?.parse()?;
    let out = args.next().context("output path")?;

    let mut conn = login::login(&addr, "recorder").await?;
    let mut kept: Vec<Box<[u8]>> = Vec::new();
    loop {
        let (id, body) = conn.read().await?;
        match id {
            from::SELECT_KNOWN_PACKS => conn.send(to::SELECT_KNOWN_PACKS, &SelectKnownPacks::read(&mut &body[..])?).await?,
            from::REGISTRY_DATA | from::UPDATE_TAGS | from::UPDATE_ENABLED_FEATURES => {
                let mut frame = Vec::new();
                write_varint(id, &mut frame);
                frame.extend(body);
                kept.push(frame.into());
            }
            from::FINISH_CONFIGURATION => break,
            other => eprintln!("skipped {}", from::name(other).unwrap_or("unknown")),
        }
    }
    conn.send(to::FINISH_CONFIGURATION, &Empty {}).await?;
    std::fs::write(&out, recorded::encode(&kept))?;
    println!("{} packets to {out}", kept.len());
    Ok(())
}
