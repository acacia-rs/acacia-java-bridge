//! Bedrock HUD → Java HUD: boss bars, titles and action bar, the scoreboard (sidebar, tab list score, below name).
//! Per level, like the rest of `LevelSync`: a fresh one resends everything after a `Respawn`. Bedrock has no tab
//! list header/footer and no teams, so there is nothing to translate for those. See docs/DESIGN.md, HUD.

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
}

impl HudSync {
    pub fn title(&self, packet: &RawPacket) -> Option<ClientboundGamePacket> {
        title::translate(packet)
    }

    pub fn poll(&mut self, bot: &Bot) -> Vec<ClientboundGamePacket> {
        let mut out = self.boss.poll(bot);
        out.extend(self.board.poll(bot));
        out
    }
}
