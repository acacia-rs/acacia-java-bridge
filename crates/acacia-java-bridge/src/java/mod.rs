//! The Java-protocol side: one client, handshake → login → configuration → play.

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
mod restart;
mod serverbound;
mod signed_chat;

use acacia_bot::Bot;
use tokio::net::TcpListener;

use crate::bedrock;

/// The Java level name of the dimension the Bedrock player is in.
pub fn dimension_identifier(bot: &Bot) -> azalea_registry::identifier::Identifier {
    dimension::identifier(&dimension::current(bot))
}

pub async fn serve(listener: &TcpListener, mut bot: Bot) -> anyhow::Result<()> {
    let registries = recorded::Registries::load()?;
    let (conn, profile) = tokio::select! {
        joined = async {
            let (conn, profile) = login::accept(listener).await?;
            anyhow::Ok((config::configure(conn).await?, profile))
        } => joined?,
        lost = bedrock::keep_alive(&mut bot) => return Err(lost),
    };
    play::play(conn, profile, bot, &registries).await
}
