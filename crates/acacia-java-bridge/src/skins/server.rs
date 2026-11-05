//! The localhost HTTP endpoint the Java client downloads skin PNGs from: `GET /acacia-skin/<hash>.png`. It binds
//! 127.0.0.1 only and answers nothing but files the bridge registered (an exact name lookup, no filesystem).

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

/// URL path prefix; the mod's texture-domain check allows loopback URLs only under it.
pub const PREFIX: &str = "/acacia-skin/";
/// A server that keeps changing its players' skins must not grow the bridge without bound.
const MAX_FILES: usize = 256;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// Registered PNGs by name, oldest evicted first (the client keeps what it downloaded in its disk cache).
#[derive(Default)]
pub struct Store {
    files: HashMap<String, Arc<Vec<u8>>>,
    order: VecDeque<String>,
}

impl Store {
    pub fn contains(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }

    pub fn insert(&mut self, name: String, png: Vec<u8>) {
        if self.files.insert(name.clone(), Arc::new(png)).is_none() {
            self.order.push_back(name);
        }
        while self.order.len() > MAX_FILES {
            if let Some(old) = self.order.pop_front() {
                self.files.remove(&old);
            }
        }
    }

    fn get(&self, name: &str) -> Option<Arc<Vec<u8>>> {
        self.files.get(name).cloned()
    }
}

pub type Files = Arc<Mutex<Store>>;

pub async fn serve(listener: TcpListener, files: Files) {
    let port = listener.local_addr().map_or(0, |a| a.port());
    while let Ok((stream, _)) = listener.accept().await {
        let files = files.clone();
        tokio::spawn(async move {
            let _ = timeout(REQUEST_TIMEOUT, respond(stream, files, port)).await;
        });
    }
}

/// The `<hash>` of a `GET /acacia-skin/<hash>.png HTTP/1.1` request line.
fn requested_file(request: &str) -> Option<&str> {
    request.lines().next()?.strip_prefix("GET ")?.split(' ').next()?.strip_prefix(PREFIX)?.strip_suffix(".png")
}

/// A `Host` header that names anything but this endpoint is a DNS-rebinding page; a missing one is allowed.
fn host_allowed(request: &str, port: u16) -> bool {
    let host = request
        .lines()
        .skip(1)
        .take_while(|line| !line.is_empty())
        .find_map(|line| line.split_once(':').filter(|(name, _)| name.eq_ignore_ascii_case("host")).map(|(_, value)| value.trim()));
    host.is_none_or(|host| host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}"))
}

async fn respond(mut stream: TcpStream, files: Files, port: u16) {
    let mut buf = [0u8; 1024];
    let Ok(n) = stream.read(&mut buf).await else { return };
    let request = String::from_utf8_lossy(&buf[..n]);
    let png = if host_allowed(&request, port) { requested_file(&request).and_then(|name| files.lock().ok()?.get(name)) } else { None };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_skin_path_is_a_file_request() {
        assert_eq!(requested_file("GET /acacia-skin/00ff.png HTTP/1.1\r\nHost: x"), Some("00ff"));
        assert_eq!(requested_file("GET /other/00ff.png HTTP/1.1"), None);
        assert_eq!(requested_file("POST /acacia-skin/00ff.png HTTP/1.1"), None);
        assert_eq!(requested_file("GET /acacia-skin/00ff HTTP/1.1"), None);
    }

    #[test]
    fn a_foreign_host_header_is_refused() {
        assert!(host_allowed("GET /x HTTP/1.1\r\nHost: 127.0.0.1:5000\r\n\r\n", 5000));
        assert!(host_allowed("GET /x HTTP/1.1\r\nhost: localhost:5000\r\n\r\n", 5000));
        assert!(host_allowed("GET /x HTTP/1.0\r\n\r\n", 5000));
        assert!(!host_allowed("GET /x HTTP/1.1\r\nHost: evil.example:5000\r\n\r\n", 5000));
        assert!(!host_allowed("GET /x HTTP/1.1\r\nHost: 127.0.0.1:5001\r\n\r\n", 5000));
    }

    #[test]
    fn the_store_evicts_the_oldest_past_its_cap() {
        let mut store = Store::default();
        (0..MAX_FILES + 3).for_each(|i| store.insert(i.to_string(), vec![0]));
        assert!(!store.contains("0") && !store.contains("2") && store.contains("3"));
        store.insert("3".into(), vec![1]);
        assert_eq!(store.order.len(), MAX_FILES);
    }

    #[tokio::test]
    async fn serves_registered_files_and_404s_the_rest() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let files: Files = Arc::default();
        files.lock().unwrap().insert("ab".into(), vec![1, 2, 3]);
        tokio::spawn(serve(listener, files));
        let get = |path: &'static str| async move {
            let mut s = TcpStream::connect(addr).await.unwrap();
            s.write_all(format!("GET {path} HTTP/1.1\r\n\r\n").as_bytes()).await.unwrap();
            let mut out = Vec::new();
            s.read_to_end(&mut out).await.unwrap();
            out
        };
        let hit = get("/acacia-skin/ab.png").await;
        assert!(hit.starts_with(b"HTTP/1.1 200") && hit.ends_with(&[1, 2, 3]));
        assert!(get("/acacia-skin/../../etc/passwd.png").await.starts_with(b"HTTP/1.1 404"));
        assert!(get("/acacia-skin/zz.png").await.starts_with(b"HTTP/1.1 404"));
        let mut s = TcpStream::connect(addr).await.unwrap();
        s.write_all(b"GET /acacia-skin/ab.png HTTP/1.1\r\nHost: evil.example\r\n\r\n").await.unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).await.unwrap();
        assert!(out.starts_with(b"HTTP/1.1 404"));
    }
}
