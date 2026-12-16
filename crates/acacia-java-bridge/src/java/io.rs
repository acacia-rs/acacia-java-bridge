//! The play connection as two tasks, so the play loop never waits on the socket: a late `bot.next()` makes acacia
//! run the missed ticks in a burst with the current controls, which desyncs movement (a key released during
//! the stall also cancels the ticks before it).

use acacia_java_proto::Error;
use tokio::{sync::mpsc, task::JoinHandle};

use super::{
    config::GameConn,
    control_in::Control,
    entity_in::{EntityIn, Incoming},
    framed::ConnectionClosed,
    play_in::PlayIn,
};

/// An encoded packet for the client: id, then body (see `java/ported.rs`).
pub enum Outgoing {
    Frame(Vec<u8>),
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

pub type Inbox = mpsc::Receiver<anyhow::Result<Incoming>>;

impl Incoming {
    /// `None` for a frame the bridge has no use for.
    pub(super) fn decode(frame: &[u8]) -> Option<Result<Self, Error>> {
        if let Some(entity) = EntityIn::decode(frame) {
            return Some(entity.map(Self::Entity));
        }
        if let Some(play) = PlayIn::decode(frame) {
            return Some(play.map(Self::Play));
        }
        Control::decode(frame).map(|control| control.map(Self::Control))
    }
}

/// The writer ends once every `Outbox` is dropped and drained.
pub fn split(conn: GameConn) -> (Inbox, Outbox, JoinHandle<anyhow::Result<()>>) {
    let (mut reader, mut writer) = conn.into_split();
    let (packets, inbox) = mpsc::channel(256);
    tokio::spawn(async move {
        loop {
            let packet = match reader.read().await {
                Ok(frame) => match Incoming::decode(&frame) {
                    Some(Ok(incoming)) => Ok(incoming),
                    Some(Err(e)) => {
                        tracing::debug!(error = %e, "serverbound frame dropped");
                        continue;
                    }
                    None => continue,
                },
                Err(e) => Err(e),
            };
            let ended = matches!(&packet, Err(e) if e.is::<ConnectionClosed>());
            let failed = packet.is_err();
            if ended || packets.send(packet).await.is_err() || failed {
                return;
            }
        }
    });
    let (outbox, mut queue) = mpsc::unbounded_channel();
    let writing = tokio::spawn(async move {
        while let Some(Outgoing::Frame(frame)) = queue.recv().await {
            super::tap::record(&frame);
            writer.write_packet(&frame).await?;
        }
        Ok(())
    });
    (inbox, Outbox(outbox), writing)
}
