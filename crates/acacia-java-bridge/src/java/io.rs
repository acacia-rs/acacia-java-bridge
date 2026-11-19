//! The play connection as two tasks, so the play loop never waits on the socket: a late `bot.next()` makes acacia
//! run the missed ticks in a burst with the current controls, which desyncs movement (a key released during
//! the stall also cancels the ticks before it).

use std::io::Cursor;

use azalea_protocol::{
    packets::game::ClientboundGamePacket,
    read::{ReadPacketError, deserialize_packet},
};
use tokio::{sync::mpsc, task::JoinHandle};

use super::{
    config::GameConn,
    entity_in::{EntityIn, Incoming},
    play_in::PlayIn,
    serverbound,
};

pub enum Outgoing {
    Packet(ClientboundGamePacket),
    /// Already encoded: id and body (see `java/ported.rs`).
    Frame(Vec<u8>),
}

impl From<ClientboundGamePacket> for Outgoing {
    fn from(packet: ClientboundGamePacket) -> Self {
        Self::Packet(packet)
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

pub type Inbox = mpsc::Receiver<Result<Incoming, Box<ReadPacketError>>>;

/// The writer ends once every `Outbox` is dropped and drained.
pub fn split(conn: GameConn) -> (Inbox, Outbox, JoinHandle<anyhow::Result<()>>) {
    let (mut reader, mut writer) = conn.into_split();
    let (packets, inbox) = mpsc::channel(256);
    tokio::spawn(async move {
        loop {
            let packet = match reader.raw.read().await {
                Ok(frame) => match serverbound::prepare(frame) {
                    Some(frame) => match (EntityIn::decode(&frame), PlayIn::decode(&frame)) {
                        (Some(Ok(entity)), _) => Ok(Incoming::Entity(entity)),
                        (_, Some(Ok(play))) => Ok(Incoming::Play(play)),
                        (Some(Err(e)), _) | (_, Some(Err(e))) => {
                            tracing::debug!(error = %e, "serverbound frame dropped");
                            continue;
                        }
                        (None, None) => deserialize_packet(&mut Cursor::new(&frame[..])).map(Incoming::Packet),
                    },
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
