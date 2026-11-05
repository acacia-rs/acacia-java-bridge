//! Bedrock HUD → Java HUD: boss bars, titles and action bar, the scoreboard (sidebar, tab list score, below name).
//! Boss bars (the client's `Hud`) and the scoreboard (its `ClientPacketListener`) outlive a `Respawn`, so a fresh
//! `LevelSync` adopts the old `HudSync` and nothing is resent. Bedrock has no tab list header/footer and no teams,
//! so there is nothing to translate for those. See docs/DESIGN.md, HUD.

mod board;
mod boss;
mod title;
#[cfg(test)]
mod wire_tests;

use acacia_bot::{Bot, proto::RawPacket};
use azalea_protocol::packets::game::ClientboundGamePacket;

pub use self::title::PACKETS as TITLE_PACKETS;

#[derive(Default)]
pub struct HudSync {
    boss: boss::BossSync,
    board: board::BoardSync,
    titles: title::TitleSync,
}

impl HudSync {
    pub fn title(&mut self, packet: &RawPacket) -> Vec<ClientboundGamePacket> {
        self.titles.translate(packet)
    }

    pub fn poll(&mut self, bot: &Bot) -> Vec<ClientboundGamePacket> {
        let mut out = self.boss.poll(bot);
        out.extend(self.board.poll(bot));
        out
    }
}
