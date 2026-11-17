use acacia_java_proto::{
    Wire,
    packets::{Empty, KnownPack, SelectKnownPacks},
    server::config::{CustomPayload, clientbound, serverbound},
};
use anyhow::{Context, bail};
use azalea_protocol::{
    connect::Connection,
    packets::game::{ClientboundGamePacket, ServerboundGamePacket},
};

use super::{
    framed::{VERSION_NAME, decode},
    login::ConfigConn,
    recorded,
};

pub type GameConn = Connection<ServerboundGamePacket, ClientboundGamePacket>;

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
    use azalea_protocol::packets::config::{
        ClientboundConfigPacket, ServerboundConfigPacket, s_finish_configuration::ServerboundFinishConfiguration,
        s_select_known_packs::{KnownPack as AzKnownPack, ServerboundSelectKnownPacks},
    };
    use tokio::net::{TcpListener, TcpStream};

    use super::*;
    use crate::java::framed::Framed;

    /// Drives `configure` with an azalea client: the known-packs round trip, every recorded frame decoding, the
    /// brand, and the acknowledgement handing the socket on.
    #[tokio::test]
    async fn azalea_client_completes_configuration() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            configure(Framed::new(stream)).await.map(|_| ())
        });
        let stream = TcpStream::connect(addr).await.unwrap();
        let mut client: Connection<ClientboundConfigPacket, ServerboundConfigPacket> = Connection::wrap(stream);
        let ClientboundConfigPacket::SelectKnownPacks(packs) = client.read().await.unwrap() else { panic!("known packs first") };
        let core = AzKnownPack { namespace: "minecraft".into(), id: "core".into(), version: VERSION_NAME.into() };
        assert_eq!(packs.known_packs, vec![core.clone()]);
        client.write(ServerboundSelectKnownPacks { known_packs: vec![core] }).await.unwrap();
        let (mut recorded_frames, mut brand_seen) = (0, false);
        loop {
            match client.read().await.unwrap() {
                ClientboundConfigPacket::FinishConfiguration(_) => break,
                ClientboundConfigPacket::CustomPayload(p) if p.identifier.to_string() == "minecraft:brand" && p.data.0.ends_with(BRAND.as_bytes()) => {
                    brand_seen = true;
                }
                _ => recorded_frames += 1,
            }
        }
        assert!(brand_seen);
        assert_eq!(recorded_frames, recorded::frames(recorded::CONFIG).count(), "every recorded frame arrives and decodes");
        client.write(ServerboundFinishConfiguration).await.unwrap();
        server.await.unwrap().unwrap();
    }
}
