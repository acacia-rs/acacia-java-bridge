use anyhow::{Context, bail};
use azalea_auth::game_profile::GameProfile;
use azalea_buf::UnsizedByteArray;
use azalea_registry::identifier::Identifier;
use azalea_protocol::{
    connect::Connection,
    packets::{
        ClientIntention, PROTOCOL_VERSION, VERSION_NAME,
        config::{ClientboundConfigPacket, ServerboundConfigPacket},
        handshake::{ClientboundHandshakePacket, ServerboundHandshakePacket},
        login::{
            ClientboundLoginPacket, ServerboundLoginPacket, c_login_compression::ClientboundLoginCompression,
            c_custom_query::ClientboundCustomQuery, c_login_disconnect::ClientboundLoginDisconnect, c_login_finished::ClientboundLoginFinished,
        },
        status::{
            ClientboundStatusPacket, ServerboundStatusPacket,
            c_pong_response::ClientboundPongResponse,
            c_status_response::{ClientboundStatusResponse, Players, Version},
        },
    },
};
use std::time::Duration;

use tokio::{
    net::{TcpListener, TcpStream},
    time::timeout,
};
use uuid::Uuid;

use super::auth::{self, Token};

pub type ConfigConn = Connection<ServerboundConfigPacket, ClientboundConfigPacket>;
type LoginConn = Connection<ServerboundLoginPacket, ClientboundLoginPacket>;
type StatusConn = Connection<ServerboundStatusPacket, ClientboundStatusPacket>;

const COMPRESSION_THRESHOLD: i32 = 256;
const AUTH_QUERY: u32 = 1;

/// A stray or stalled local connection must not end the session or block the real client.
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(10);

/// Answers status pings until a client logs in with `token`, then completes its login. Bad connections (including
/// ones with a wrong token) are dropped, not fatal; the first valid login wins. `skin_port` is told to the client.
pub async fn accept(listener: &TcpListener, token: &Token, skin_port: u16) -> anyhow::Result<(ConfigConn, GameProfile)> {
    loop {
        let (stream, _) = listener.accept().await?;
        match timeout(CONNECTION_TIMEOUT, handshake(stream, token, skin_port)).await {
            Ok(Ok(Some(joined))) => return Ok(joined),
            Ok(Ok(None)) => {}
            Ok(Err(e)) => tracing::debug!(error = %e, "dropped a connection"),
            Err(_) => tracing::debug!("dropped a stalled connection"),
        }
    }
}

async fn handshake(stream: TcpStream, token: &Token, skin_port: u16) -> anyhow::Result<Option<(ConfigConn, GameProfile)>> {
    stream.set_nodelay(true)?;
    let mut conn: Connection<ServerboundHandshakePacket, ClientboundHandshakePacket> = Connection::wrap(stream);
    let ServerboundHandshakePacket::Intention(intent) = conn.read().await?;
    match intent.intention {
        ClientIntention::Status => {
            let status = conn.status();
            tokio::spawn(async move { timeout(CONNECTION_TIMEOUT, answer_status(status)).await });
            Ok(None)
        }
        ClientIntention::Login => login(conn.login(), intent.protocol_version, token, skin_port).await.map(Some),
        ClientIntention::Transfer => bail!("transfers into the bridge are not supported"),
    }
}

async fn answer_status(mut conn: StatusConn) -> anyhow::Result<()> {
    loop {
        match conn.read().await? {
            ServerboundStatusPacket::StatusRequest(_) => {
                conn.write(ClientboundStatusResponse {
                    description: "acacia bridge".into(),
                    favicon: None,
                    players: Players { max: 1, online: 0, sample: Vec::new() },
                    version: Version { name: VERSION_NAME.to_owned(), protocol: PROTOCOL_VERSION },
                    enforces_secure_chat: Some(true),
                })
                .await?;
            }
            ServerboundStatusPacket::PingRequest(ping) => {
                conn.write(ClientboundPongResponse { time: ping.time }).await?;
                return Ok(());
            }
        }
    }
}

async fn login(mut conn: LoginConn, protocol: i32, token: &Token, skin_port: u16) -> anyhow::Result<(ConfigConn, GameProfile)> {
    if protocol != PROTOCOL_VERSION {
        let reason = format!("The Bedrock bridge needs Java {VERSION_NAME} (protocol {PROTOCOL_VERSION}).");
        conn.write(ClientboundLoginDisconnect { reason: reason.as_str().into() }).await?;
        bail!("client speaks protocol {protocol}, not {PROTOCOL_VERSION}");
    }
    let ServerboundLoginPacket::Hello(hello) = conn.read().await? else {
        bail!("expected Hello first in login");
    };
    authenticate(&mut conn, token, skin_port).await?;
    conn.write(ClientboundLoginCompression { compression_threshold: COMPRESSION_THRESHOLD }).await?;
    conn.set_compression_threshold(COMPRESSION_THRESHOLD);
    let profile = GameProfile::new(hello.profile_id, hello.name);
    conn.write(ClientboundLoginFinished { game_profile: profile.clone(), session_id: Uuid::new_v4() }).await?;
    loop {
        match conn.read().await.context("waiting for login acknowledgement")? {
            ServerboundLoginPacket::LoginAcknowledged(_) => return Ok((conn.config(), profile)),
            other => bail!("unexpected login packet {other:?}"),
        }
    }
}

/// The mod answers this query with the run's token; the query also tells it the skin server's port.
async fn authenticate(conn: &mut LoginConn, token: &Token, skin_port: u16) -> anyhow::Result<()> {
    conn.write(ClientboundCustomQuery {
        transaction_id: AUTH_QUERY,
        identifier: Identifier::new(auth::CHANNEL),
        data: UnsizedByteArray(skin_port.to_string().into_bytes()),
    })
    .await?;
    let ServerboundLoginPacket::CustomQueryAnswer(answer) = conn.read().await? else {
        bail!("expected the auth answer after Hello");
    };
    let sent = answer.data.as_ref().map(|data| data.0.as_slice());
    if answer.transaction_id != AUTH_QUERY || !token.accepts(sent) {
        bail!("login without the run's token");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use azalea_protocol::packets::{
        handshake::s_intention::ServerboundIntention,
        login::{
            s_custom_query_answer::ServerboundCustomQueryAnswer, s_hello::ServerboundHello,
            s_login_acknowledged::ServerboundLoginAcknowledged,
        },
    };

    use super::*;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    /// Logs in as a client that answers the auth query with `answer`; true when LoginFinished came back.
    async fn try_login(addr: SocketAddr, answer: Option<&str>) -> (bool, u16) {
        let mut conn = Connection::new(&addr).await.unwrap();
        conn.write(ServerboundIntention {
            protocol_version: PROTOCOL_VERSION,
            hostname: "127.0.0.1".into(),
            port: addr.port(),
            intention: ClientIntention::Login,
        })
        .await
        .unwrap();
        let mut conn = conn.login();
        conn.write(ServerboundHello { name: "t".into(), profile_id: Uuid::nil() }).await.unwrap();
        let mut skin_port = 0;
        loop {
            match conn.read().await {
                Ok(ClientboundLoginPacket::CustomQuery(q)) => {
                    skin_port = String::from_utf8(q.data.0.clone()).unwrap().parse().unwrap();
                    let data = answer.map(|a| UnsizedByteArray(a.as_bytes().to_vec()));
                    conn.write(ServerboundCustomQueryAnswer { transaction_id: q.transaction_id, data }).await.unwrap();
                }
                Ok(ClientboundLoginPacket::LoginCompression(p)) => conn.set_compression_threshold(p.compression_threshold),
                Ok(ClientboundLoginPacket::LoginFinished(_)) => {
                    conn.write(ServerboundLoginAcknowledged).await.unwrap();
                    return (true, skin_port);
                }
                _ => return (false, skin_port),
            }
        }
    }

    #[tokio::test]
    async fn wrong_tokens_are_dropped_and_the_first_right_one_wins() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let token = Token::from_str_for_test(TOKEN);
        let server = tokio::spawn(async move { accept(&listener, &token, 4242).await.map(|(_, profile)| profile.name) });
        assert_eq!(try_login(addr, None).await, (false, 4242));
        assert!(!try_login(addr, Some("wrong")).await.0);
        assert!(!server.is_finished(), "bad logins must not end the listener");
        assert_eq!(try_login(addr, Some(TOKEN)).await, (true, 4242));
        assert_eq!(server.await.unwrap().unwrap(), "t");
    }
}
