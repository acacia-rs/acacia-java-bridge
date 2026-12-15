//! Handshake, login and configuration of the headless client, ending in the play state.

use std::{collections::BTreeMap, net::SocketAddr};

use anyhow::bail;
use azalea_buf::UnsizedByteArray;
use azalea_protocol::{
    connect::Connection,
    packets::{
        ClientIntention, PROTOCOL_VERSION, ProtocolPacket,
        config::{ClientboundConfigPacket, s_finish_configuration::ServerboundFinishConfiguration, s_select_known_packs::ServerboundSelectKnownPacks},
        game::{ClientboundGamePacket, ServerboundGamePacket},
        handshake::s_intention::ServerboundIntention,
        login::{ClientboundLoginPacket, s_custom_query_answer::ServerboundCustomQueryAnswer, s_hello::ServerboundHello, s_login_acknowledged::ServerboundLoginAcknowledged},
    },
};
use uuid::Uuid;

pub async fn join(addr: &SocketAddr) -> anyhow::Result<Connection<ClientboundGamePacket, ServerboundGamePacket>> {
    let mut conn = Connection::new(addr).await?;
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
            ClientboundLoginPacket::CustomQuery(q) => {
                let token = std::env::var("ACACIA_BRIDGE_TOKEN")?.into_bytes();
                conn.write(ServerboundCustomQueryAnswer { transaction_id: q.transaction_id, data: Some(UnsizedByteArray(token)) }).await?;
            }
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

    Ok(conn.game())
}
