//! Headless Java 26.3 client for bridge smoke tests: logs in, confirms the spawn teleport and prints a
//! summary of the play packets received in the first seconds.
//! Usage: `cargo run --example java_probe -- <host:port> [seconds]`

use std::{collections::BTreeMap, net::SocketAddr, time::Duration};

use anyhow::{Context, bail};
use azalea_protocol::{
    connect::Connection,
    packets::{
        ClientIntention, PROTOCOL_VERSION, ProtocolPacket,
        config::{
            ClientboundConfigPacket, s_finish_configuration::ServerboundFinishConfiguration,
            s_select_known_packs::ServerboundSelectKnownPacks,
        },
        game::{
            ClientboundGamePacket, s_accept_teleportation::ServerboundAcceptTeleportation,
            s_keep_alive::ServerboundKeepAlive,
        },
        handshake::s_intention::ServerboundIntention,
        login::{ClientboundLoginPacket, s_hello::ServerboundHello, s_login_acknowledged::ServerboundLoginAcknowledged},
    },
};
use uuid::Uuid;

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let addr: SocketAddr = args.next().context("bridge address")?.parse()?;
    let seconds: u64 = args.next().map_or(Ok(5), |s| s.parse())?;

    let mut conn = Connection::new(&addr).await?;
    conn.write(ServerboundIntention {
        protocol_version: PROTOCOL_VERSION,
        hostname: addr.ip().to_string(),
        port: addr.port(),
        intention: ClientIntention::Login,
    })
    .await?;
    let mut conn = conn.login();
    conn.write(ServerboundHello { name: "probe".into(), profile_id: Uuid::nil() }).await?;
    loop {
        match conn.read().await? {
            ClientboundLoginPacket::LoginCompression(p) => conn.set_compression_threshold(p.compression_threshold),
            ClientboundLoginPacket::LoginFinished(_) => break,
            other => bail!("login: {other:?}"),
        }
    }
    conn.write(ServerboundLoginAcknowledged).await?;
    let mut conn = conn.config();
    let mut config = BTreeMap::<&str, u32>::new();
    loop {
        let packet = conn.read().await?;
        *config.entry(packet.name()).or_default() += 1;
        match packet {
            ClientboundConfigPacket::SelectKnownPacks(p) => {
                conn.write(ServerboundSelectKnownPacks { known_packs: p.known_packs }).await?;
            }
            ClientboundConfigPacket::FinishConfiguration(_) => break,
            _ => {}
        }
    }
    conn.write(ServerboundFinishConfiguration).await?;
    println!("config: {config:?}");

    let mut conn = conn.game();
    let mut play = BTreeMap::<&str, u32>::new();
    let deadline = tokio::time::sleep(Duration::from_secs(seconds));
    tokio::pin!(deadline);
    loop {
        let packet = tokio::select! {
            p = conn.read() => p?,
            _ = &mut deadline => break,
        };
        *play.entry(packet.name()).or_default() += 1;
        match packet {
            ClientboundGamePacket::PlayerPosition(p) => {
                println!("teleport {} to {:?}", p.id, p.change.pos);
                let direction = p.change.look_direction;
                conn.write(ServerboundAcceptTeleportation { id: p.id, position: p.change.pos, direction }).await?;
            }
            ClientboundGamePacket::KeepAlive(p) => conn.write(ServerboundKeepAlive { id: p.id }).await?,
            ClientboundGamePacket::Disconnect(p) => bail!("disconnected: {}", p.reason),
            _ => {}
        }
    }
    println!("play: {play:?}");
    Ok(())
}
