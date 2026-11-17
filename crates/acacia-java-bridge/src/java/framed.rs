//! Handshake, status, login and configuration run on acacia-java-proto's framing; `into_game` hands the socket to
//! azalea for play.

use acacia_java_proto::{
    Wire,
    server::frame::{FrameCodec, encode_packet, split_packet},
};
use anyhow::{Context, bail};
use azalea_protocol::{
    connect::Connection,
    packets::login::{ClientboundLoginPacket, ServerboundLoginPacket},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

use super::config::GameConn;

/// The Java release the bridge speaks; the protocol number is `acacia_java_proto::PROTOCOL_VERSION`.
pub const VERSION_NAME: &str = "26.3";

pub struct Framed {
    stream: TcpStream,
    codec: FrameCodec,
    buf: Vec<u8>,
    threshold: i32,
}

impl Framed {
    pub fn new(stream: TcpStream) -> Self {
        Self { stream, codec: FrameCodec::new(), buf: Vec::new(), threshold: -1 }
    }

    /// Takes effect for frames after the ones already read; call it after writing `LoginCompression`.
    pub fn set_compression(&mut self, threshold: i32) {
        self.threshold = threshold;
        self.codec.set_compression(threshold);
    }

    /// The next packet's id and body.
    pub async fn read(&mut self) -> anyhow::Result<(i32, Vec<u8>)> {
        loop {
            if let Some((packet, taken)) = self.codec.unframe(&self.buf)? {
                self.buf.drain(..taken);
                let (id, body) = split_packet(&packet)?;
                return Ok((id, body.to_vec()));
            }
            if self.stream.read_buf(&mut self.buf).await? == 0 {
                bail!("connection closed");
            }
        }
    }

    pub async fn write(&mut self, id: i32, body: &impl Wire) -> anyhow::Result<()> {
        self.write_packet(&encode_packet(id, body)).await
    }

    /// A packet already encoded as id then body.
    pub async fn write_packet(&mut self, packet: &[u8]) -> anyhow::Result<()> {
        let framed = self.codec.frame(packet)?;
        self.stream.write_all(&framed).await.context("writing a packet")
    }

    /// The play connection; the client has nothing more to say until play starts, so a leftover byte is a bug.
    pub fn into_game(self) -> anyhow::Result<GameConn> {
        if !self.buf.is_empty() {
            bail!("client sent {} bytes past the end of configuration", self.buf.len());
        }
        // azalea only offers set_compression_threshold on login connections
        let mut conn: Connection<ServerboundLoginPacket, ClientboundLoginPacket> = Connection::wrap(self.stream);
        conn.set_compression_threshold(self.threshold);
        Ok(conn.config().game())
    }
}

pub fn decode<T: Wire>(body: &[u8]) -> anyhow::Result<T> {
    Ok(T::read(&mut &body[..])?)
}
