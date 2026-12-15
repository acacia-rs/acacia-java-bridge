//! Bridge between a Java 26.3 client and a Bedrock server: a localhost Java server in front of an
//! acacia bot. See docs/DESIGN.md.

mod account;
mod args;
mod bedrock;
mod blocks;
mod chat;
mod combat;
mod commands;
mod chunks;
mod drift;
mod effects;
mod entities;
mod forms;
mod hud;
mod inventory;
mod items;
mod jtypes;
pub mod events;
pub mod java;
mod maps;
mod movement;
mod players;
mod registry;
mod ride;
mod skins;
mod status;
mod time;
mod vitals;
mod wire;

pub use args::Args;

/// The independent chunk wire reader the headless probe checks every chunk packet with.
pub mod wirecheck {
    pub use crate::chunks::{check::*, check_packet::*};
}

use anyhow::Context;
use tokio::net::TcpListener;

pub async fn run(args: Args) -> anyhow::Result<()> {
    let (server, login, listen, token) = match args {
        Args::SignIn(account) => return account::sign_in_only(&account).await,
        Args::Join { server, login, listen, token } => (server, login, listen, token),
    };
    let bot = bedrock::connect(&server, &login).await?;
    let listener = TcpListener::bind(listen).await.context("binding the Java listener")?;
    events::listening(listener.local_addr()?.port());
    java::serve(listener, token, bot).await
}
