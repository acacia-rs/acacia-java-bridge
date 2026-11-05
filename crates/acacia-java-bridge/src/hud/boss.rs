//! Bedrock boss bars (`Environment::boss_bars`, keyed by the boss's entity) → Java boss events, diffed per poll.

use std::collections::HashMap;

use acacia_bot::{
    Bot,
    proto::packets::{BossEventColor, BossEventOverlay},
    state::BossBar,
};
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_boss_event::{AddOperation, BossBarColor, BossBarOverlay, ClientboundBossEvent, Operation, Properties, Style},
};
use uuid::Uuid;

use crate::chat;

/// Java identifies a bar by UUID; the Bedrock entity id fills the low half.
const UUID_HIGH: u64 = 0xacac_1a00_b055_0000;

#[derive(Default)]
pub struct BossSync {
    sent: HashMap<i64, BossBar>,
}

impl BossSync {
    pub fn poll(&mut self, bot: &Bot) -> Vec<ClientboundGamePacket> {
        self.diff(&bot.state().environment.boss_bars)
    }

    fn diff(&mut self, bars: &HashMap<i64, BossBar>) -> Vec<ClientboundGamePacket> {
        let mut out = Vec::new();
        let gone: Vec<i64> = self.sent.keys().filter(|id| !bars.contains_key(id)).copied().collect();
        for id in gone {
            self.sent.remove(&id);
            out.push(event(id, Operation::Remove));
        }
        for (&id, bar) in bars {
            match self.sent.get(&id) {
                None => out.push(event(id, Operation::Add(AddOperation {
                    name: chat::name_or_key(&bar.title),
                    progress: progress(bar),
                    style: style(bar),
                    properties: Properties { darken_screen: false, play_music: false, create_world_fog: false },
                }))),
                Some(old) => {
                    if old.title != bar.title {
                        out.push(event(id, Operation::UpdateName(chat::name_or_key(&bar.title))));
                    }
                    if old.progress != bar.progress {
                        out.push(event(id, Operation::UpdateProgress(progress(bar))));
                    }
                    if (&old.color, &old.overlay) != (&bar.color, &bar.overlay) {
                        out.push(event(id, Operation::UpdateStyle(style(bar))));
                    }
                }
            }
            self.sent.insert(id, bar.clone());
        }
        out
    }
}

fn event(id: i64, operation: Operation) -> ClientboundGamePacket {
    ClientboundGamePacket::BossEvent(ClientboundBossEvent { id: Uuid::from_u64_pair(UUID_HIGH, id as u64), operation })
}

fn progress(bar: &BossBar) -> f32 {
    bar.progress.clamp(0.0, 1.0)
}

fn style(bar: &BossBar) -> Style {
    let color = match bar.color {
        BossEventColor::Pink => BossBarColor::Pink,
        BossEventColor::Blue => BossBarColor::Blue,
        BossEventColor::Red => BossBarColor::Red,
        BossEventColor::Green => BossBarColor::Green,
        BossEventColor::Yellow => BossBarColor::Yellow,
        BossEventColor::Purple | BossEventColor::RebeccaPurple => BossBarColor::Purple,
        _ => BossBarColor::White,
    };
    let overlay = match bar.overlay {
        BossEventOverlay::Notched6 => BossBarOverlay::Notched6,
        BossEventOverlay::Notched10 => BossBarOverlay::Notched10,
        BossEventOverlay::Notched12 => BossBarOverlay::Notched12,
        BossEventOverlay::Notched20 => BossBarOverlay::Notched20,
        _ => BossBarOverlay::Progress,
    };
    Style { color, overlay }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(title: &str, progress: f32) -> BossBar {
        BossBar { title: title.into(), progress, color: BossEventColor::Red, overlay: BossEventOverlay::Progress }
    }

    fn ops(packets: Vec<ClientboundGamePacket>) -> Vec<Operation> {
        packets
            .into_iter()
            .map(|p| match p {
                ClientboundGamePacket::BossEvent(e) => e.operation,
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn add_update_and_remove_follow_the_state() {
        let mut sync = BossSync::default();
        let mut bars = HashMap::from([(7, bar("Wither", 1.0))]);
        assert!(matches!(ops(sync.diff(&bars))[..], [Operation::Add(_)]));
        assert!(sync.diff(&bars).is_empty(), "unchanged state sends nothing");
        bars.insert(7, bar("Wither", 0.5));
        assert_eq!(ops(sync.diff(&bars)), [Operation::UpdateProgress(0.5)]);
        bars.get_mut(&7).unwrap().color = BossEventColor::Blue;
        assert!(matches!(ops(sync.diff(&bars))[..], [Operation::UpdateStyle(_)]));
        bars.clear();
        assert_eq!(ops(sync.diff(&bars)), [Operation::Remove]);
    }
}
