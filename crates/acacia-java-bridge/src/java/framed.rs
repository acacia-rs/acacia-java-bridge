//! Every state of the Java connection runs on acacia-java-proto's framing: handshake, status, login and configuration
//! on [`Framed`], play on its two halves ([`Framed::into_split`]).

use std::fmt;

use acacia_java_proto::{
    Wire,
    server::frame::{FrameCodec, encode_packet, split_packet},
};
use anyhow::{Context, bail};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    net::{
        TcpStream,
        tcp::{OwnedReadHalf, OwnedWriteHalf},
    },
};

use super::config::GameConn;

/// The Java release the bridge speaks; the protocol number is `acacia_java_proto::PROTOCOL_VERSION`.
pub const VERSION_NAME: &str = "26.3";

/// The peer ended the stream.
#[derive(Debug)]
pub struct ConnectionClosed;

impl fmt::Display for ConnectionClosed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("connection closed")
    }
}

impl std::error::Error for ConnectionClosed {}

pub struct Framed {
    stream: TcpStream,
    codec: FrameCodec,
    buf: Vec<u8>,
}

/// The next packet's bytes (id, then body) off `stream`, reading into `buf` until a whole frame is there.
async fn read_packet(stream: &mut (impl AsyncRead + Unpin), codec: &FrameCodec, buf: &mut Vec<u8>) -> anyhow::Result<Vec<u8>> {
    loop {
        if let Some((packet, taken)) = codec.unframe(buf)? {
            buf.drain(..taken);
            return Ok(packet);
        }
        if stream.read_buf(buf).await? == 0 {
            return Err(ConnectionClosed.into());
        }
    }
}

impl Framed {
    pub fn new(stream: TcpStream) -> Self {
        Self { stream, codec: FrameCodec::new(), buf: Vec::new() }
    }

    /// Takes effect for frames after the ones already read; call it after writing `LoginCompression`.
    pub fn set_compression(&mut self, threshold: i32) {
        self.codec.set_compression(threshold);
    }

    /// The next packet's id and body.
    pub async fn read(&mut self) -> anyhow::Result<(i32, Vec<u8>)> {
        let packet = read_packet(&mut self.stream, &self.codec, &mut self.buf).await?;
        let (id, body) = split_packet(&packet)?;
        Ok((id, body.to_vec()))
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
        Ok(self)
    }

    pub fn into_split(self) -> (FramedReader, FramedWriter) {
        let (read, write) = self.stream.into_split();
        (FramedReader { stream: read, codec: self.codec, buf: self.buf }, FramedWriter { stream: write, codec: self.codec })
    }
}

pub struct FramedReader {
    stream: OwnedReadHalf,
    codec: FrameCodec,
    buf: Vec<u8>,
}

impl FramedReader {
    /// The next packet's bytes: id, then body.
    pub async fn read(&mut self) -> anyhow::Result<Vec<u8>> {
        read_packet(&mut self.stream, &self.codec, &mut self.buf).await
    }
}

pub struct FramedWriter {
    stream: OwnedWriteHalf,
    codec: FrameCodec,
}

impl FramedWriter {
    /// A packet already encoded as id then body.
    pub async fn write_packet(&mut self, packet: &[u8]) -> anyhow::Result<()> {
        let framed = self.codec.frame(packet)?;
        self.stream.write_all(&framed).await.context("writing a packet")
    }
}

pub fn decode<T: Wire>(body: &[u8]) -> anyhow::Result<T> {
    Ok(T::read(&mut &body[..])?)
}
