//! Handshake, status, login and configuration against the 26.3 client jar (`tools/jar-oracle/Joining.java`): the
//! bridge is fed the jar's own serverbound bytes and must answer with the jar's bytes where they are fixed. The
//! frames with run-dependent parts go to the tap for `tools/frame-audit.sh` to decode.

use std::net::SocketAddr;

use acacia_java_proto::{
    VarInt, Wire,
    ids::{self, login::clientbound, status},
    packets::Intention,
    server::{frame::encode_packet, login::CustomQuery, login::LoginFinishedPacket},
};
use tokio::net::{TcpListener, TcpStream};

use super::{
    auth::Token,
    config,
    framed::{Framed, decode},
    jar_values::{self, JOINING},
    login, tap,
};

const TOKEN: &str = "0123456789abcdef";
const UUID: u128 = 0x0123_4567_89ab_cdef_8011_2233_4455_6677;

fn jar(label: &str) -> Vec<u8> {
    jar_values::frame(JOINING, label)
}

async fn next(client: &mut Framed) -> (i32, Vec<u8>) {
    client.read().await.expect("a frame from the bridge")
}

/// The next frame whole (id, body), as the jar writes it.
async fn whole(client: &mut Framed) -> Vec<u8> {
    let (id, body) = next(client).await;
    let mut frame = Vec::new();
    VarInt(id).write(&mut frame);
    frame.extend(body);
    frame
}

async fn send(client: &mut Framed, label: &str) {
    client.write_packet(&jar(label)).await.unwrap();
}

/// A bridge that accepts one login and configures it; returns the profile it saw.
async fn bridge() -> (SocketAddr, tokio::task::JoinHandle<(String, u128)>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (conn, profile) = login::accept(&listener, &Token::from_str_for_test(TOKEN), 4242).await.unwrap();
        config::configure(conn).await.unwrap();
        (profile.name, profile.uuid)
    });
    (addr, server)
}

async fn connect(addr: SocketAddr) -> Framed {
    Framed::new(TcpStream::connect(addr).await.unwrap())
}

#[test]
fn intentions_read_the_jars_values() {
    for (label, intent) in [("sb_intention_status", 1), ("sb_intention_login", 2), ("sb_intention_transfer", 3)] {
        let frame = jar(label);
        assert_eq!(i32::from(frame[0]), ids::handshake::serverbound::INTENTION);
        let got: Intention = decode(&frame[1..]).unwrap();
        assert_eq!(got, Intention { protocol: VarInt(777), host: "127.0.0.1".into(), port: 54321, intent: VarInt(intent) });
    }
}

#[tokio::test]
async fn a_jar_encoded_status_ping_is_answered() {
    let (addr, server) = bridge().await;
    let mut client = connect(addr).await;
    send(&mut client, "sb_intention_status").await;
    send(&mut client, "sb_status_request").await;
    let response = whole(&mut client).await;
    assert_eq!(i32::from(response[0]), status::clientbound::STATUS_RESPONSE);
    tap::record_as("status_clientbound", "status_response", &response);
    send(&mut client, "sb_ping_request").await;
    assert_eq!(whole(&mut client).await, jar("cb_pong_response"));
    server.abort();
}

#[tokio::test]
async fn a_jar_encoded_login_and_configuration_complete() {
    let (addr, server) = bridge().await;

    let mut old = connect(addr).await;
    let intention = Intention { protocol: VarInt(1), host: "127.0.0.1".into(), port: 1, intent: VarInt(2) };
    old.write_packet(&encode_packet(ids::handshake::serverbound::INTENTION, &intention)).await.unwrap();
    assert_eq!(whole(&mut old).await, jar("cb_login_disconnect"));

    let mut unanswered = connect(addr).await;
    send(&mut unanswered, "sb_intention_login").await;
    send(&mut unanswered, "sb_hello").await;
    next(&mut unanswered).await;
    send(&mut unanswered, "sb_custom_query_unanswered").await;
    assert!(unanswered.read().await.is_err(), "no token, no login");

    let mut client = connect(addr).await;
    send(&mut client, "sb_intention_login").await;
    send(&mut client, "sb_hello").await;
    let query = whole(&mut client).await;
    let (id, asked) = (i32::from(query[0]), decode::<CustomQuery>(&query[1..]).unwrap());
    assert_eq!((id, asked.transaction.0, asked.channel.as_str(), asked.data.as_slice()), (clientbound::CUSTOM_QUERY, 1, "acacia_bridge:auth", &b"4242"[..]));
    tap::record_as("login_clientbound", "custom_query", &query);
    send(&mut client, "sb_custom_query_answer").await;
    assert_eq!(whole(&mut client).await, jar("cb_login_compression"));
    client.set_compression(256);
    let finished = whole(&mut client).await;
    tap::record_as("login_clientbound", "login_finished", &finished);
    let profile = decode::<LoginFinishedPacket>(&finished[1..]).unwrap().profile;
    assert_eq!((profile.uuid, profile.name.as_str()), (UUID, "Steve_123"));
    send(&mut client, "sb_login_acknowledged").await;

    assert_eq!(whole(&mut client).await, jar("cb_select_known_packs"));
    send(&mut client, "sb_select_known_packs").await;
    let mut before_finish = Vec::new();
    loop {
        let frame = whole(&mut client).await;
        if frame == jar("cb_finish_configuration") {
            break;
        }
        // the recorded config.bin frames and the brand
        tap::record_as("configuration_clientbound", "configuration", &frame);
        before_finish = frame;
    }
    assert_eq!(before_finish, jar("cb_brand"), "the bridge's brand comes last");
    send(&mut client, "sb_finish_configuration").await;
    assert_eq!(server.await.unwrap(), ("Steve_123".to_owned(), UUID));
}
