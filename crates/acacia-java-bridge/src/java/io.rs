//! The play connection as two tasks, so the play loop never waits on the socket: a late `bot.next()` makes acacia
//! run the missed ticks in a burst with the current controls, which desyncs movement (a key released during
//! the stall also cancels the ticks before it).

use std::io::Cursor;

use azalea_protocol::{
    packets::{
        ProtocolPacket,
        game::{ClientboundGamePacket, ServerboundGamePacket},
    },
    read::{ReadPacketError, deserialize_packet},
};
use tokio::{sync::mpsc, task::JoinHandle};

use super::{config::GameConn, hand_frames, packets, particles, serverbound};

pub enum Outgoing {
    Packet(ClientboundGamePacket),
    /// Already encoded (see `java/packets.rs`).
    Frame(Vec<u8>),
}

impl From<ClientboundGamePacket> for Outgoing {
    fn from(packet: ClientboundGamePacket) -> Self {
        match &packet {
            // azalea's layout of these is stale; see docs/PROTOCOL_AUDIT.md
            ClientboundGamePacket::LevelParticles(p) => particles::level_particles_frame(p).map_or(Self::Packet(packet), Self::Frame),
            ClientboundGamePacket::ForgetLevelChunk(p) => {
                packets::forget_level_chunk_frame(p.pos.x, p.pos.z).map_or(Self::Packet(packet), Self::Frame)
            }
            ClientboundGamePacket::PlayerInfoUpdate(p) => hand_frames::player_info_update_frame(packet.id(), p).map_or(Self::Packet(packet), Self::Frame),
            ClientboundGamePacket::PlayerPosition(p) => hand_frames::player_position_frame(packet.id(), p).map_or(Self::Packet(packet), Self::Frame),
            _ => Self::Packet(packet),
        }
    }
}

/// Packets for the client, written in order; cheap to clone (the chunk worker holds one).
#[derive(Clone)]
pub struct Outbox(mpsc::UnboundedSender<Outgoing>);

#[derive(Debug)]
pub struct Closed;

impl Outbox {
    pub fn send(&self, out: impl Into<Outgoing>) -> Result<(), Closed> {
        self.0.send(out.into()).map_err(|_| Closed)
    }
}

pub type Inbox = mpsc::Receiver<Result<ServerboundGamePacket, Box<ReadPacketError>>>;

/// The writer ends once every `Outbox` is dropped and drained.
pub fn split(conn: GameConn) -> (Inbox, Outbox, JoinHandle<anyhow::Result<()>>) {
    let (mut reader, mut writer) = conn.into_split();
    let (packets, inbox) = mpsc::channel(256);
    tokio::spawn(async move {
        loop {
            let packet = match reader.raw.read().await {
                Ok(frame) => match serverbound::prepare(frame) {
                    Some(frame) => deserialize_packet(&mut Cursor::new(&frame[..])),
                    None => continue,
                },
                Err(e) => Err(e),
            };
            let closed = matches!(&packet, Err(e) if matches!(**e, ReadPacketError::ConnectionClosed));
            if closed || packets.send(packet).await.is_err() {
                return;
            }
        }
    });
    let (outbox, mut queue) = mpsc::unbounded_channel();
    let writing = tokio::spawn(async move {
        while let Some(out) = queue.recv().await {
            match out {
                Outgoing::Packet(packet) => writer.write(packet).await?,
                Outgoing::Frame(frame) => writer.raw.write(&frame).await?,
            }
        }
        Ok(())
    });
    (inbox, Outbox(outbox), writing)
}
