//! The Java-protocol side: one client, handshake → login → configuration → play.

pub mod auth;
mod config;
pub mod control_in;
mod dimension;
pub mod entity_in;
#[cfg(test)]
mod frame_samples;
mod framed;
pub mod io;
#[cfg(test)]
mod jar_e2e;
#[cfg(test)]
mod jar_ids;
#[cfg(test)]
mod jar_joining;
#[cfg(test)]
mod jar_serverbound;
#[cfg(test)]
mod jar_values;
mod level;
mod loadwatch;
mod login;
mod play;
pub mod play_in;
pub mod ported;
#[cfg(test)]
mod ported_tests_hand;
pub mod recorded;
mod restart;
pub mod tap;

use acacia_bot::Bot;
use anyhow::Context;
use tokio::net::TcpListener;

use self::auth::Token;

use crate::{bedrock, skins::SkinHost};

/// The Java level name of the dimension the Bedrock player is in.
pub fn dimension_identifier(bot: &Bot) -> String {
    dimension::identifier(&dimension::current(bot))
}

/// Takes the listener so it closes after the first valid login: no second client can connect.
pub async fn serve(listener: TcpListener, token: Token, mut bot: Bot) -> anyhow::Result<()> {
    let registries = recorded::Registries::load()?;
    let skins = SkinHost::start().await.context("starting the skin server")?;
    let mut commands = None;
    let (conn, profile) = tokio::select! {
        joined = async {
            let (conn, profile) = login::accept(&listener, &token, skins.port()).await?;
            anyhow::Ok((config::configure(conn).await?, profile))
        } => joined?,
        lost = bedrock::keep_alive(&mut bot, &mut commands) => return Err(lost),
    };
    drop(listener);
    play::play(conn, profile, bot, &registries, skins, commands).await
}
