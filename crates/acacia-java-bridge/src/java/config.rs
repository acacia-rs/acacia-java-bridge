use acacia_java_proto::{
    Wire,
    packets::{Empty, KnownPack, SelectKnownPacks},
    server::config::{CustomPayload, clientbound, serverbound},
};
use anyhow::{Context, bail};

use super::{
    framed::{Framed, VERSION_NAME, decode},
    login::ConfigConn,
    recorded,
};

/// The play connection: the configuration one, handed on.
pub type GameConn = Framed;

/// The brand the mod's client-side tweaks (`BridgeClient.connectedToBridge`) key on; sent after the recorded
/// frames, whose own brand the client would otherwise keep.
pub const BRAND: &str = "acacia-bridge";

fn brand() -> CustomPayload {
    let mut data = Vec::new();
    BRAND.to_owned().write(&mut data);
    CustomPayload { channel: "minecraft:brand".into(), data }
}

pub async fn configure(mut conn: ConfigConn) -> anyhow::Result<GameConn> {
    let core = KnownPack { namespace: "minecraft".into(), id: "core".into(), version: VERSION_NAME.into() };
    conn.write(clientbound::SELECT_KNOWN_PACKS, &SelectKnownPacks { packs: vec![core.clone()] }).await?;
    loop {
        let (id, body) = conn.read().await.context("waiting for known packs")?;
        if id != serverbound::SELECT_KNOWN_PACKS {
            continue;
        }
        // the recording carries no registry NBT, so a client without the vanilla pack can't use it
        if decode::<SelectKnownPacks>(&body)?.packs.contains(&core) {
            break;
        }
        bail!("client lacks the vanilla {VERSION_NAME} data pack");
    }
    for frame in recorded::frames(recorded::CONFIG) {
        conn.write_packet(frame).await?;
    }
    conn.write(clientbound::CUSTOM_PAYLOAD, &brand()).await?;
    conn.write(clientbound::FINISH_CONFIGURATION, &Empty {}).await?;
    loop {
        if conn.read().await.context("finishing configuration")?.0 == serverbound::FINISH_CONFIGURATION {
            return conn.into_game();
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::net::{TcpListener, TcpStream};

    use super::*;

    /// Drives `configure` as a client: the known-packs round trip, every recorded frame arriving, the brand, and the
    /// acknowledgement handing the socket on.
    #[tokio::test]
    async fn a_client_completes_configuration() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            configure(Framed::new(stream)).await.map(|_| ())
        });
        let stream = TcpStream::connect(addr).await.unwrap();
        let mut client = Framed::new(stream);
        let (id, body) = client.read().await.unwrap();
        assert_eq!(id, clientbound::SELECT_KNOWN_PACKS, "known packs first");
        let core = KnownPack { namespace: "minecraft".into(), id: "core".into(), version: VERSION_NAME.into() };
        assert_eq!(decode::<SelectKnownPacks>(&body).unwrap().packs, vec![core.clone()]);
        client.write(serverbound::SELECT_KNOWN_PACKS, &SelectKnownPacks { packs: vec![core] }).await.unwrap();
        let (mut recorded_frames, mut brand_seen) = (0, false);
        loop {
            let (id, body) = client.read().await.unwrap();
            match id {
                clientbound::FINISH_CONFIGURATION => break,
                clientbound::CUSTOM_PAYLOAD if decode::<CustomPayload>(&body).unwrap().channel == "minecraft:brand" && body.ends_with(BRAND.as_bytes()) => {
                    brand_seen = true;
                }
                _ => recorded_frames += 1,
            }
        }
        assert!(brand_seen);
        assert_eq!(recorded_frames, recorded::frames(recorded::CONFIG).count(), "every recorded frame arrives");
        client.write(serverbound::FINISH_CONFIGURATION, &Empty {}).await.unwrap();
        server.await.unwrap().unwrap();
    }
}
