use anyhow::{Context, bail};
use azalea_buf::UnsizedByteArray;
use azalea_protocol::{
    connect::Connection,
    packets::{
        VERSION_NAME,
        config::{
            ServerboundConfigPacket, c_custom_payload::ClientboundCustomPayload,
            c_finish_configuration::ClientboundFinishConfiguration,
            c_select_known_packs::ClientboundSelectKnownPacks, s_select_known_packs::KnownPack,
        },
        game::{ClientboundGamePacket, ServerboundGamePacket},
    },
};

use azalea_registry::identifier::Identifier;

use super::{login::ConfigConn, recorded};

pub type GameConn = Connection<ServerboundGamePacket, ClientboundGamePacket>;

/// The brand the mod's client-side tweaks (`BridgeClient.connectedToBridge`) key on; sent after the recorded
/// frames, whose own brand the client would otherwise keep.
pub const BRAND: &str = "acacia-bridge";

fn brand() -> ClientboundCustomPayload {
    let mut data = vec![BRAND.len() as u8];
    data.extend(BRAND.as_bytes());
    ClientboundCustomPayload { identifier: Identifier::new("minecraft:brand"), data: UnsizedByteArray(data) }
}

pub async fn configure(mut conn: ConfigConn) -> anyhow::Result<GameConn> {
    let core = KnownPack { namespace: "minecraft".into(), id: "core".into(), version: VERSION_NAME.into() };
    conn.write(ClientboundSelectKnownPacks { known_packs: vec![core.clone()] }).await?;
    loop {
        match conn.read().await.context("waiting for known packs")? {
            ServerboundConfigPacket::SelectKnownPacks(p) if p.known_packs.contains(&core) => break,
            // the recording carries no registry NBT, so a client without the vanilla pack can't use it
            ServerboundConfigPacket::SelectKnownPacks(_) => bail!("client lacks the vanilla {VERSION_NAME} data pack"),
            _ => {}
        }
    }
    for frame in recorded::frames(recorded::CONFIG) {
        conn.writer.raw.write(frame).await?;
    }
    conn.write(brand()).await?;
    conn.write(ClientboundFinishConfiguration).await?;
    loop {
        if let ServerboundConfigPacket::FinishConfiguration(_) = conn.read().await.context("finishing configuration")? {
            return Ok(conn.game());
        }
    }
}
