//! The Java-protocol side: one client, handshake → login → configuration → play.

pub mod auth;
mod config;
mod dimension;
mod hand_frames;
pub mod io;
mod level;
mod loadwatch;
mod login;
mod packets;
mod particles;
mod play;
pub mod recorded;
mod serverbound;
mod signed_chat;

use acacia_bot::Bot;
use anyhow::Context;
use tokio::net::TcpListener;

use self::auth::Token;

use crate::{bedrock, skins::SkinHost};

/// Takes the listener so it closes after the first valid login: no second client can connect.
pub async fn serve(listener: TcpListener, token: Token, mut bot: Bot) -> anyhow::Result<()> {
    let registries = recorded::Registries::load()?;
    let skins = SkinHost::start().await.context("starting the skin server")?;
    let (conn, profile) = tokio::select! {
        joined = async {
            let (conn, profile) = login::accept(&listener, &token, skins.port()).await?;
            anyhow::Ok((config::configure(conn).await?, profile))
        } => joined?,
        lost = bedrock::keep_alive(&mut bot) => return Err(lost),
    };
    drop(listener);
    play::play(conn, profile, bot, &registries, skins).await
}
