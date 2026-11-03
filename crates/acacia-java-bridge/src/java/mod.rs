//! The Java-protocol side: one client, handshake → login → configuration → play.

mod chunk;
mod config;
mod login;
mod packets;
mod play;
pub mod recorded;

use acacia_bot::Bot;
use tokio::net::TcpListener;

pub async fn serve(listener: &TcpListener, bot: Bot) -> anyhow::Result<()> {
    let (conn, profile) = login::accept(listener).await?;
    let registries = recorded::Registries::load()?;
    let conn = config::configure(conn).await?;
    play::play(conn, profile, bot, &registries).await
}
