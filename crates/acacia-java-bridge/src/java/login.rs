use anyhow::{Context, bail};
use azalea_auth::game_profile::GameProfile;
use azalea_protocol::{
    connect::Connection,
    packets::{
        ClientIntention, PROTOCOL_VERSION, VERSION_NAME,
        config::{ClientboundConfigPacket, ServerboundConfigPacket},
        handshake::{ClientboundHandshakePacket, ServerboundHandshakePacket},
        login::{
            ClientboundLoginPacket, ServerboundLoginPacket, c_login_compression::ClientboundLoginCompression,
            c_login_disconnect::ClientboundLoginDisconnect, c_login_finished::ClientboundLoginFinished,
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

pub type ConfigConn = Connection<ServerboundConfigPacket, ClientboundConfigPacket>;
type LoginConn = Connection<ServerboundLoginPacket, ClientboundLoginPacket>;
type StatusConn = Connection<ServerboundStatusPacket, ClientboundStatusPacket>;

const COMPRESSION_THRESHOLD: i32 = 256;

/// A stray or stalled local connection must not end the session or block the real client.
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(10);

/// Answers status pings until a client logs in, then completes its login. Bad connections are dropped, not fatal.
pub async fn accept(listener: &TcpListener) -> anyhow::Result<(ConfigConn, GameProfile)> {
    loop {
        let (stream, _) = listener.accept().await?;
        match timeout(CONNECTION_TIMEOUT, handshake(stream)).await {
            Ok(Ok(Some(joined))) => return Ok(joined),
            Ok(Ok(None)) => {}
            Ok(Err(e)) => tracing::debug!(error = %e, "dropped a connection"),
            Err(_) => tracing::debug!("dropped a stalled connection"),
        }
    }
}

async fn handshake(stream: TcpStream) -> anyhow::Result<Option<(ConfigConn, GameProfile)>> {
    stream.set_nodelay(true)?;
    let mut conn: Connection<ServerboundHandshakePacket, ClientboundHandshakePacket> = Connection::wrap(stream);
    let ServerboundHandshakePacket::Intention(intent) = conn.read().await?;
    match intent.intention {
        ClientIntention::Status => {
            let status = conn.status();
            tokio::spawn(async move { timeout(CONNECTION_TIMEOUT, answer_status(status)).await });
            Ok(None)
        }
        ClientIntention::Login => login(conn.login(), intent.protocol_version).await.map(Some),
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

async fn login(mut conn: LoginConn, protocol: i32) -> anyhow::Result<(ConfigConn, GameProfile)> {
    if protocol != PROTOCOL_VERSION {
        let reason = format!("The Bedrock bridge needs Java {VERSION_NAME} (protocol {PROTOCOL_VERSION}).");
        conn.write(ClientboundLoginDisconnect { reason: reason.as_str().into() }).await?;
        bail!("client speaks protocol {protocol}, not {PROTOCOL_VERSION}");
    }
    let ServerboundLoginPacket::Hello(hello) = conn.read().await? else {
        bail!("expected Hello first in login");
    };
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
