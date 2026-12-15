//! Handshake and login of the headless client (shared with record_config), ending after `LoginAcknowledged`.

use std::net::SocketAddr;

use acacia_java_client::Connection;
use acacia_java_proto::packets::{Empty, INTENT_LOGIN, Intention, LoginCompression, LoginHello};
use acacia_java_proto::server::login::{CustomQuery, CustomQueryAnswer};
use acacia_java_proto::{PROTOCOL_VERSION, VarInt, Wire, ids};
use anyhow::bail;
use tokio::net::TcpStream;

pub async fn login(addr: &SocketAddr, name: &str) -> anyhow::Result<Connection> {
    use ids::login::{clientbound as from, serverbound as to};
    let mut conn = Connection::new(TcpStream::connect(addr).await?);
    let intention = Intention { protocol: VarInt(PROTOCOL_VERSION), host: addr.ip().to_string(), port: addr.port(), intent: VarInt(INTENT_LOGIN) };
    conn.send(ids::handshake::serverbound::INTENTION, &intention).await?;
    conn.send(to::HELLO, &LoginHello { name: name.to_owned(), uuid: 0 }).await?;
    loop {
        let (id, body) = conn.read().await?;
        let mut input = &body[..];
        match id {
            from::LOGIN_COMPRESSION => conn.set_compression(LoginCompression::read(&mut input)?.threshold.0),
            from::CUSTOM_QUERY => {
                let token = std::env::var("ACACIA_BRIDGE_TOKEN")?.into_bytes();
                let query = CustomQuery::read(&mut input)?;
                conn.send(to::CUSTOM_QUERY_ANSWER, &CustomQueryAnswer { transaction: query.transaction, data: Some(token) }).await?;
            }
            from::LOGIN_FINISHED => break,
            other => bail!("login: {} (#{other})", from_name(other)),
        }
    }
    conn.send(to::LOGIN_ACKNOWLEDGED, &Empty {}).await?;
    Ok(conn)
}

fn from_name(id: i32) -> &'static str {
    ids::login::clientbound::name(id).unwrap_or("unknown")
}
