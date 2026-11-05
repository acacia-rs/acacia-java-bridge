use std::{net::SocketAddr, path::PathBuf};

use anyhow::{Context, bail};

use crate::java::auth::Token;

/// `--server <host:port> (--offline <name> | --account <id> --tokens <dir>) [--listen <addr>]` joins;
/// a join needs the login token in the environment (java/auth.rs); `--sign-in <id> --tokens <dir>` only signs the account in (the mod's "add account").
pub enum Args {
    Join { server: String, login: Login, listen: SocketAddr, token: Token },
    SignIn(AccountRef),
}

pub enum Login {
    Offline(String),
    Online(AccountRef),
}

/// A saved account: its tokens live in `tokens`, one file per id (acacia-auth's `FileTokenCache`).
pub struct AccountRef {
    pub id: String,
    pub tokens: PathBuf,
}

impl Args {
    pub fn parse() -> anyhow::Result<Self> {
        let (mut server, mut offline, mut account, mut sign_in, mut tokens) = (None, None, None, None, None);
        let mut listen = "127.0.0.1:0".to_owned();
        let mut args = std::env::args().skip(1);
        while let Some(flag) = args.next() {
            let value = args.next().with_context(|| format!("{flag} needs a value"))?;
            match flag.as_str() {
                "--server" => server = Some(value),
                "--offline" => offline = Some(value),
                "--account" => account = Some(value),
                "--sign-in" => sign_in = Some(value),
                "--tokens" => tokens = Some(PathBuf::from(value)),
                "--listen" => listen = value,
                _ => bail!("unknown argument {flag}"),
            }
        }
        let account_ref = |id| -> anyhow::Result<AccountRef> {
            Ok(AccountRef { id, tokens: tokens.clone().context("--tokens is required with an account")? })
        };
        if let Some(id) = sign_in {
            return Ok(Self::SignIn(account_ref(id)?));
        }
        let login = match (offline, account) {
            (Some(name), None) => Login::Offline(name),
            (None, Some(id)) => Login::Online(account_ref(id)?),
            _ => bail!("give one of --offline or --account"),
        };
        Ok(Self::Join {
            server: server.context("--server is required")?,
            login,
            listen: listen.parse().context("--listen")?,
            token: Token::from_env()?,
        })
    }
}
