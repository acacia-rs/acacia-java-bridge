//! The play connection as two tasks, so the play loop never waits on the socket: a late `bot.next()` makes acacia
//! run the missed ticks in a burst with the current controls, which desyncs movement (a key released during
//! the stall also cancels the ticks before it).

use azalea_protocol::{
    packets::game::{ClientboundGamePacket, ServerboundGamePacket},
    read::ReadPacketError,
};
use tokio::{sync::mpsc, task::JoinHandle};

use super::config::GameConn;

/// Packets for the client, written in order; cheap to clone (the chunk worker holds one).
pub type Outbox = mpsc::UnboundedSender<ClientboundGamePacket>;
pub type Inbox = mpsc::Receiver<Result<ServerboundGamePacket, Box<ReadPacketError>>>;

/// `frames` (raw, already encoded) go out first. The writer ends once every `Outbox` is dropped and drained.
pub fn split(conn: GameConn, frames: Vec<Vec<u8>>) -> (Inbox, Outbox, JoinHandle<anyhow::Result<()>>) {
    let (mut reader, mut writer) = conn.into_split();
    let (packets, inbox) = mpsc::channel(256);
    tokio::spawn(async move {
        loop {
            let packet = reader.read().await;
            let closed = matches!(&packet, Err(e) if matches!(**e, ReadPacketError::ConnectionClosed));
            if closed || packets.send(packet).await.is_err() {
                return;
            }
        }
    });
    let (outbox, mut queue) = mpsc::unbounded_channel();
    let writing = tokio::spawn(async move {
        for frame in frames {
            writer.raw.write(&frame).await?;
        }
        while let Some(packet) = queue.recv().await {
            writer.write(packet).await?;
        }
        Ok(())
    });
    (inbox, outbox, writing)
}
