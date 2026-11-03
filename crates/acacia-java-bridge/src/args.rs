use std::net::SocketAddr;

use anyhow::{Context, bail};

pub struct Args {
    pub server: String,
    pub offline: String,
    pub listen: SocketAddr,
}

impl Args {
    pub fn parse() -> anyhow::Result<Self> {
        let mut server = None;
        let mut offline = None;
        let mut listen = "127.0.0.1:0".to_owned();
        let mut args = std::env::args().skip(1);
        while let Some(flag) = args.next() {
            let value = args.next().with_context(|| format!("{flag} needs a value"))?;
            match flag.as_str() {
                "--server" => server = Some(value),
                "--offline" => offline = Some(value),
                "--listen" => listen = value,
                _ => bail!("unknown argument {flag}"),
            }
        }
        Ok(Self {
            server: server.context("--server is required")?,
            // TODO: online accounts (--account) with acacia-auth device code, milestone M3
            offline: offline.context("--offline is required")?,
            listen: listen.parse().context("--listen")?,
        })
    }
}
