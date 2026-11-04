//! The localhost HTTP endpoint the Java client downloads skin PNGs from: `GET /acacia-skin/<hash>.png`.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

/// URL path prefix; the mod's texture-domain check allows loopback URLs only under it.
pub const PREFIX: &str = "/acacia-skin/";

pub type Files = Arc<Mutex<HashMap<String, Arc<Vec<u8>>>>>;

pub async fn serve(listener: TcpListener, files: Files) {
    while let Ok((stream, _)) = listener.accept().await {
        tokio::spawn(respond(stream, files.clone()));
    }
}

async fn respond(mut stream: TcpStream, files: Files) {
    let mut buf = [0u8; 1024];
    let Ok(n) = stream.read(&mut buf).await else { return };
    let request = String::from_utf8_lossy(&buf[..n]);
    let png = request
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("GET ")?.split(' ').next()?.strip_prefix(PREFIX)?.strip_suffix(".png"))
        .and_then(|hash| files.lock().ok()?.get(hash).cloned());
    tracing::debug!(found = png.is_some(), request = request.lines().next().unwrap_or(""), "skin request");
    let _ = match png {
        Some(png) => {
            let head = format!("HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", png.len());
            stream.write_all(head.as_bytes()).await.and(stream.write_all(&png).await)
        }
        None => stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await,
    };
    let _ = stream.shutdown().await;
}
