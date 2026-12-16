use acacia_bot::{
    Bot, BotConfig, BotEvent, Events,
    client::{
        Client, PacketFilter,
        proto::{
            Packet, RawPacket,
            packets::{Animate, ClientboundCloseForm, CommandOutput, SetEntityMotion, UpdateTrade},
        },
    },
    state::Trackers,
};
use anyhow::{Context, anyhow};

use crate::{account, args::Login};

pub async fn connect(server: &str, login: &Login) -> anyhow::Result<Bot> {
    let client = Client::builder(server).mouse_input(true).chunk_radius(CHUNK_RADIUS);
    let client = match login {
        Login::Offline(name) => client.offline(name),
        Login::Online(account) => account::online(client, account).await?,
    };
    let trackers = Trackers { entities: true, skins: true, maps: true, ..Trackers::default() };
    let config = BotConfig {
        physics: true,
        mouse_input: true,
        trackers,
        // HEALTH for Respawned; vitals themselves are polled
        events: Events::CHAT | Events::HEALTH | Events::FORMS,
        // the Java death screen's button respawns
        auto_respawn: false,
        subscribe: PacketFilter::none()
            .with(CommandOutput::ID)
            .with(crate::commands::PACKET)
            .with(SetEntityMotion::ID)
            .with(Animate::ID)
            .with(UpdateTrade::ID)
            .with(crate::inventory::TRACKING_PACKET)
            .with(ClientboundCloseForm::ID)
            .union(&crate::hud::TITLE_PACKETS.into_iter().fold(PacketFilter::none(), PacketFilter::with))
            .with(crate::entities::PICKUP_PACKET)
            .union(&crate::status::PACKETS.into_iter().fold(PacketFilter::none(), PacketFilter::with))
            .union(&crate::effects::packets())
            .union(&crate::entities::PAINTING_PACKETS.into_iter().fold(PacketFilter::none(), PacketFilter::with)),
        ..BotConfig::default()
    };
    let mut bot = Bot::connect(client, config).await.with_context(|| format!("joining {server}"))?;
    // state fills in from next(): the spawn packets are only applied once the bot ticks
    bot.wait_ticks(SPAWN_TICKS).await.context("waiting for the Bedrock spawn")?;
    Ok(bot)
}

const SPAWN_TICKS: u32 = 10;

/// Applies Bedrock packets while nothing else polls the bot; only returns when the connection is gone.
/// acacia stops reading the socket once undelivered events pile up, so an unpolled bot times out.
/// BDS sends its command list once, at join: the latest one is kept in `commands` for the Java client that logs in later.
pub async fn keep_alive(bot: &mut Bot, commands: &mut Option<RawPacket>) -> anyhow::Error {
    loop {
        match bot.next().await {
            Some(BotEvent::Disconnected(reason)) => return anyhow!("Bedrock server closed the connection: {reason:?}"),
            Some(BotEvent::Packet(p)) if p.id == crate::commands::PACKET => *commands = Some(p),
            Some(_) => {}
            None => return anyhow!("Bedrock connection closed"),
        }
    }
}

/// Bedrock chunk radius requested, and the Java view distance announced to match it.
pub const CHUNK_RADIUS: i32 = 6;
