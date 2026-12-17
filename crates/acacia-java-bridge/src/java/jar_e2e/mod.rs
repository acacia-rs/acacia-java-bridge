//! Values end to end: a Bedrock server (acacia-testserver) sends packets with known contents, the whole bridge
//! serves a Java client, and the frames it gets must be the ones the 26.3 jar writes for those contents
//! (`tools/jar-oracle/Expected.java`).

use std::time::Duration;

use acacia_java_proto::{
    PROTOCOL_VERSION, VarInt, Wire,
    ids::{self, login::clientbound as login_id, play::clientbound as play_id},
    packets::{Empty, Intention, KnownPack, LoginCompression, LoginHello, SelectKnownPacks},
    server::{
        config::{clientbound as config_id, serverbound as config_send},
        frame::encode_packet,
        login::{CustomQuery, CustomQueryAnswer},
    },
};
use acacia_testserver::FakeServer;
use tokio::net::{TcpListener, TcpStream};

use super::{
    auth::Token,
    framed::{Framed, VERSION_NAME, decode},
    jar_values::{self, EXPECTED},
};
use crate::{args::Login, bedrock};

const TOKEN: &str = "0123456789abcdef";

pub struct Harness {
    pub server: FakeServer,
    client: Framed,
    /// Every play frame (id, body) not yet matched.
    pub seen: Vec<Vec<u8>>,
    bridge: tokio::task::JoinHandle<anyhow::Result<()>>,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.bridge.abort();
    }
}

async fn write(client: &mut Framed, id: i32, body: &impl Wire) {
    client.write_packet(&encode_packet(id, body)).await.unwrap();
}

/// Joins as a Java client does, up to the start of play.
async fn java_join(mut client: Framed, port: u16) -> Framed {
    let intention = Intention { protocol: VarInt(PROTOCOL_VERSION), host: "127.0.0.1".into(), port, intent: VarInt(2) };
    write(&mut client, ids::handshake::serverbound::INTENTION, &intention).await;
    write(&mut client, ids::login::serverbound::HELLO, &LoginHello { name: "t".into(), uuid: 1 }).await;
    loop {
        let (id, body) = client.read().await.unwrap();
        match id {
            login_id::CUSTOM_QUERY => {
                let query: CustomQuery = decode(&body).unwrap();
                let answer = CustomQueryAnswer { transaction: query.transaction, data: Some(TOKEN.into()) };
                write(&mut client, ids::login::serverbound::CUSTOM_QUERY_ANSWER, &answer).await;
            }
            login_id::LOGIN_COMPRESSION => client.set_compression(decode::<LoginCompression>(&body).unwrap().threshold.0),
            login_id::LOGIN_FINISHED => break,
            other => panic!("login packet {other}"),
        }
    }
    write(&mut client, ids::login::serverbound::LOGIN_ACKNOWLEDGED, &Empty {}).await;
    loop {
        match client.read().await.unwrap().0 {
            config_id::SELECT_KNOWN_PACKS => {
                let core = KnownPack { namespace: "minecraft".into(), id: "core".into(), version: VERSION_NAME.into() };
                write(&mut client, config_send::SELECT_KNOWN_PACKS, &SelectKnownPacks { packs: vec![core] }).await;
            }
            config_id::FINISH_CONFIGURATION => break,
            _ => {}
        }
    }
    write(&mut client, config_send::FINISH_CONFIGURATION, &Empty {}).await;
    client
}

impl Harness {
    pub async fn start() -> Self {
        let server = FakeServer::start(bedrock_packets::script()).await.unwrap();
        let login = Login::Offline("Audit".into());
        let bot = bedrock::connect(&server.addr().to_string(), &login).await.unwrap();
        server.spawned().await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let bridge = tokio::spawn(super::serve(listener, Token::from_str_for_test(TOKEN), bot));
        let client = java_join(Framed::new(TcpStream::connect(addr).await.unwrap()), addr.port()).await;
        Self { server, client, seen: Vec::new(), bridge }
    }

    pub async fn send(&mut self, frame: &[u8]) {
        self.client.write_packet(frame).await.unwrap();
    }

    async fn read(&mut self) -> Option<Vec<u8>> {
        let (id, body) = tokio::time::timeout(Duration::from_secs(5), self.client.read()).await.ok()?.unwrap();
        let mut frame = Vec::new();
        VarInt(id).write(&mut frame);
        frame.extend(body);
        Some(frame)
    }

    /// Reads until a frame satisfies `wanted` and takes it.
    pub async fn until(&mut self, what: &str, wanted: impl Fn(&[u8]) -> bool) -> Vec<u8> {
        if let Some(i) = self.seen.iter().position(|f| wanted(f)) {
            return self.seen.remove(i);
        }
        let started = std::time::Instant::now();
        while started.elapsed() < Duration::from_secs(20) {
            let Some(frame) = self.read().await else { break };
            if wanted(&frame) {
                return frame;
            }
            self.seen.push(frame);
        }
        let ids: Vec<_> = self.seen.iter().filter_map(|f| play_id::name(i32::from(f[0]))).collect();
        panic!("no {what}; got {ids:?}");
    }

    /// The next frame of packet `id` is the jar's `label` line, byte for byte.
    pub async fn expect(&mut self, id: i32, label: &str) {
        let want = jar_values::frame(EXPECTED, label);
        assert_eq!(i32::from(want[0]), id, "{label}");
        let got = self.until(label, |f| i32::from(f[0]) == id).await;
        assert_eq!(hex(&got), hex(&want), "{label}");
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

mod bedrock_packets;
mod entities;
mod world;
