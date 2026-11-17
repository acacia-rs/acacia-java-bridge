use acacia_java_proto::{
    PROTOCOL_VERSION, VarInt,
    ids::{handshake, login::{clientbound, serverbound}, status as status_ids},
    packets::{Intention, LoginCompression, LoginHello},
    server::{
        Intent,
        login::{CustomQuery, CustomQueryAnswer, GameProfile as WireProfile, LoginDisconnect, LoginFinishedPacket},
        status::{PingRequest, PongResponse, ServerStatus},
    },
};
use anyhow::bail;
use azalea_auth::game_profile::GameProfile;
use std::time::Duration;

use tokio::{
    net::{TcpListener, TcpStream},
    time::timeout,
};
use uuid::Uuid;

use super::{
    auth::{self, Token},
    framed::{Framed, VERSION_NAME, decode},
};

pub type ConfigConn = Framed;

const COMPRESSION_THRESHOLD: i32 = 256;
const AUTH_QUERY: i32 = 1;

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
    let mut conn = Framed::new(stream);
    let (id, body) = conn.read().await?;
    if id != handshake::serverbound::INTENTION {
        bail!("expected the handshake intention, got packet {id}");
    }
    let intent: Intention = decode(&body)?;
    match intent.intent()? {
        Intent::Status => {
            tokio::spawn(async move { timeout(CONNECTION_TIMEOUT, answer_status(conn)).await });
            Ok(None)
        }
        Intent::Login => login(conn, intent.protocol.0, token, skin_port).await.map(Some),
        Intent::Transfer => bail!("transfers into the bridge are not supported"),
    }
}

async fn answer_status(mut conn: Framed) -> anyhow::Result<()> {
    let status = ServerStatus {
        description: "acacia bridge".into(),
        version_name: VERSION_NAME.into(),
        protocol: PROTOCOL_VERSION,
        max_players: 1,
        online_players: 0,
        enforces_secure_chat: true,
    };
    loop {
        let (id, body) = conn.read().await?;
        match id {
            status_ids::serverbound::STATUS_REQUEST => conn.write(status_ids::clientbound::STATUS_RESPONSE, &status.response()).await?,
            status_ids::serverbound::PING_REQUEST => {
                let ping: PingRequest = decode(&body)?;
                conn.write(status_ids::clientbound::PONG_RESPONSE, &PongResponse::answering(&ping)).await?;
                return Ok(());
            }
            other => bail!("unexpected status packet {other}"),
        }
    }
}

async fn login(mut conn: Framed, protocol: i32, token: &Token, skin_port: u16) -> anyhow::Result<(ConfigConn, GameProfile)> {
    if protocol != PROTOCOL_VERSION {
        let reason = format!("The Bedrock bridge needs Java {VERSION_NAME} (protocol {PROTOCOL_VERSION}).");
        conn.write(clientbound::LOGIN_DISCONNECT, &LoginDisconnect::text(&reason)).await?;
        bail!("client speaks protocol {protocol}, not {PROTOCOL_VERSION}");
    }
    let (id, body) = conn.read().await?;
    if id != serverbound::HELLO {
        bail!("expected Hello first in login");
    }
    let hello: LoginHello = decode(&body)?;
    authenticate(&mut conn, token, skin_port).await?;
    conn.write(clientbound::LOGIN_COMPRESSION, &LoginCompression { threshold: VarInt(COMPRESSION_THRESHOLD) }).await?;
    conn.set_compression(COMPRESSION_THRESHOLD);
    let profile = GameProfile::new(Uuid::from_u128(hello.uuid), hello.name.clone());
    let finished = LoginFinishedPacket {
        profile: WireProfile { uuid: hello.uuid, name: hello.name, properties: Vec::new() },
        session_id: Uuid::new_v4().as_u128(),
    };
    conn.write(clientbound::LOGIN_FINISHED, &finished).await?;
    loop {
        match conn.read().await? {
            (serverbound::LOGIN_ACKNOWLEDGED, _) => return Ok((conn, profile)),
            (other, _) => bail!("unexpected login packet {other}"),
        }
    }
}

/// The mod answers this query with the run's token; the query also tells it the skin server's port.
async fn authenticate(conn: &mut Framed, token: &Token, skin_port: u16) -> anyhow::Result<()> {
    let query = CustomQuery { transaction: VarInt(AUTH_QUERY), channel: auth::CHANNEL.into(), data: skin_port.to_string().into_bytes() };
    conn.write(clientbound::CUSTOM_QUERY, &query).await?;
    let (id, body) = conn.read().await?;
    if id != serverbound::CUSTOM_QUERY_ANSWER {
        bail!("expected the auth answer after Hello");
    }
    let answer: CustomQueryAnswer = decode(&body)?;
    if answer.transaction.0 != AUTH_QUERY || !token.accepts(answer.data.as_deref()) {
        bail!("login without the run's token");
    }
    Ok(())
}

/// The clients here are azalea's: its codecs are the independent check of acacia's layouts.
#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use azalea_buf::UnsizedByteArray;
    use azalea_protocol::{
        connect::Connection,
        packets::{
            ClientIntention,
            handshake::s_intention::ServerboundIntention,
            login::{
                ClientboundLoginPacket, s_custom_query_answer::ServerboundCustomQueryAnswer, s_hello::ServerboundHello,
                s_login_acknowledged::ServerboundLoginAcknowledged,
            },
            status::{ClientboundStatusPacket, s_ping_request::ServerboundPingRequest, s_status_request::ServerboundStatusRequest},
        },
    };

    use super::*;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    async fn connect(addr: SocketAddr, protocol_version: i32, intention: ClientIntention) -> Connection<azalea_protocol::packets::handshake::ClientboundHandshakePacket, azalea_protocol::packets::handshake::ServerboundHandshakePacket> {
        let mut conn = Connection::new(&addr).await.unwrap();
        conn.write(ServerboundIntention { protocol_version, hostname: "127.0.0.1".into(), port: addr.port(), intention }).await.unwrap();
        conn
    }

    /// Logs in as a client that answers the auth query with `answer`; true when LoginFinished came back.
    async fn try_login(addr: SocketAddr, answer: Option<&str>) -> (bool, u16) {
        let mut conn = connect(addr, azalea_protocol::packets::PROTOCOL_VERSION, ClientIntention::Login).await.login();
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

    #[tokio::test]
    async fn status_pings_are_answered_and_wrong_protocols_told_why() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let token = Token::from_str_for_test(TOKEN);
        let server = tokio::spawn(async move { accept(&listener, &token, 1).await.map(|_| ()) });
        let mut conn = connect(addr, azalea_protocol::packets::PROTOCOL_VERSION, ClientIntention::Status).await.status();
        conn.write(ServerboundStatusRequest).await.unwrap();
        let ClientboundStatusPacket::StatusResponse(status) = conn.read().await.unwrap() else { panic!("not a status response") };
        assert_eq!((status.version.name.as_str(), status.version.protocol), (azalea_protocol::packets::VERSION_NAME, azalea_protocol::packets::PROTOCOL_VERSION));
        assert_eq!((status.players.max, status.enforces_secure_chat), (1, Some(true)));
        conn.write(ServerboundPingRequest { time: 0x0102_0304_0506_0708 }).await.unwrap();
        let ClientboundStatusPacket::PongResponse(pong) = conn.read().await.unwrap() else { panic!("not a pong") };
        assert_eq!(pong.time, 0x0102_0304_0506_0708);

        let mut old = connect(addr, 1, ClientIntention::Login).await.login();
        old.write(ServerboundHello { name: "t".into(), profile_id: Uuid::nil() }).await.unwrap();
        let ClientboundLoginPacket::LoginDisconnect(why) = old.read().await.unwrap() else { panic!("not a disconnect") };
        assert!(why.reason.to_string().contains(VERSION_NAME));
        assert!(!server.is_finished());
    }

    #[test]
    fn version_constants_match_azalea() {
        assert_eq!((PROTOCOL_VERSION, VERSION_NAME), (azalea_protocol::packets::PROTOCOL_VERSION, azalea_protocol::packets::VERSION_NAME));
    }
}
