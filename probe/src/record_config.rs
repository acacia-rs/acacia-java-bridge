//! Records a vanilla 26.3 server's configuration phase into data/config.bin (see `java::recorded`).
//! Usage: `cargo run --example record_config -- <host:port> <out>` against an offline-mode server.

use std::{io::Cursor, net::SocketAddr};

use acacia_java_bridge::java::recorded;
use anyhow::{Context, bail};
use azalea_protocol::{
    connect::Connection,
    packets::{
        ClientIntention, PROTOCOL_VERSION, ProtocolPacket,
        config::{
            ClientboundConfigPacket, s_finish_configuration::ServerboundFinishConfiguration,
            s_select_known_packs::ServerboundSelectKnownPacks,
        },
        handshake::s_intention::ServerboundIntention,
        login::{ClientboundLoginPacket, s_hello::ServerboundHello, s_login_acknowledged::ServerboundLoginAcknowledged},
    },
};
use uuid::Uuid;

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let addr: SocketAddr = args.next().context("server address")?.parse()?;
    let out = args.next().context("output path")?;

    let mut conn = Connection::new(&addr).await?;
    conn.write(ServerboundIntention {
        protocol_version: PROTOCOL_VERSION,
        hostname: addr.ip().to_string(),
        port: addr.port(),
        intention: ClientIntention::Login,
    })
    .await?;
    let mut conn = conn.login();
    conn.write(ServerboundHello { name: "recorder".into(), profile_id: Uuid::nil() }).await?;
    loop {
        match conn.read().await? {
            ClientboundLoginPacket::LoginCompression(p) => conn.set_compression_threshold(p.compression_threshold),
            ClientboundLoginPacket::LoginFinished(_) => break,
            other => bail!("unexpected login packet {other:?}"),
        }
    }
    conn.write(ServerboundLoginAcknowledged).await?;
    let mut conn = conn.config();

    let mut kept = Vec::new();
    loop {
        let frame = conn.reader.raw.read().await?;
        let mut cursor = Cursor::new(&frame[..]);
        let id = azalea_buf::AzBufVar::azalea_read_var(&mut cursor)?;
        match ClientboundConfigPacket::read(id, &mut cursor)? {
            ClientboundConfigPacket::SelectKnownPacks(p) => {
                conn.write(ServerboundSelectKnownPacks { known_packs: p.known_packs }).await?;
            }
            ClientboundConfigPacket::RegistryData(_)
            | ClientboundConfigPacket::UpdateTags(_)
            | ClientboundConfigPacket::UpdateEnabledFeatures(_) => kept.push(frame),
            ClientboundConfigPacket::FinishConfiguration(_) => break,
            other => eprintln!("skipped {}", other.name()),
        }
    }
    conn.write(ServerboundFinishConfiguration).await?;
    std::fs::write(&out, recorded::encode(&kept))?;
    println!("{} packets to {out}", kept.len());
    Ok(())
}
