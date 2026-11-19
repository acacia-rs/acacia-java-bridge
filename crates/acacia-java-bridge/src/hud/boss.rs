//! Bedrock boss bars (`Environment::boss_bars`, keyed by the boss's entity) → Java boss events, diffed per poll.

use std::collections::HashMap;

use acacia_bot::{
    Bot,
    proto::packets::{BossEventColor, BossEventOverlay},
    state::BossBar,
};
use acacia_java_proto::server::play::containers::{BossColor, BossEvent, BossFlags, BossOperation, BossOverlay};
use uuid::Uuid;

use crate::{chat, java::io::Outgoing};

/// Java identifies a bar by UUID; the Bedrock entity id fills the low half.
const UUID_HIGH: u64 = 0xacac_1a00_b055_0000;

#[derive(Default)]
pub struct BossSync {
    sent: HashMap<i64, BossBar>,
}

impl BossSync {
    pub fn poll(&mut self, bot: &Bot) -> Vec<Outgoing> {
        self.diff(&bot.state().environment.boss_bars).into_iter().map(Outgoing::from).collect()
    }

    fn diff(&mut self, bars: &HashMap<i64, BossBar>) -> Vec<BossEvent> {
        let mut out = Vec::new();
        let gone: Vec<i64> = self.sent.keys().filter(|id| !bars.contains_key(id)).copied().collect();
        for id in gone {
            self.sent.remove(&id);
            out.push(event(id, BossOperation::Remove));
        }
        for (&id, bar) in bars {
            match self.sent.get(&id) {
                None => out.push(event(id, BossOperation::Add {
                    name: chat::name_or_key(&bar.title),
                    progress: progress(bar),
                    color: color(bar),
                    overlay: overlay(bar),
                    flags: BossFlags::default(),
                })),
                Some(old) => {
                    if old.title != bar.title {
                        out.push(event(id, BossOperation::UpdateName(chat::name_or_key(&bar.title))));
                    }
                    if old.progress != bar.progress {
                        out.push(event(id, BossOperation::UpdateProgress(progress(bar))));
                    }
                    if (&old.color, &old.overlay) != (&bar.color, &bar.overlay) {
                        out.push(event(id, BossOperation::UpdateStyle { color: color(bar), overlay: overlay(bar) }));
                    }
                }
            }
            self.sent.insert(id, bar.clone());
        }
        out
    }
}

fn event(id: i64, operation: BossOperation) -> BossEvent {
    BossEvent { id: Uuid::from_u64_pair(UUID_HIGH, id as u64).as_u128(), operation }
}

fn progress(bar: &BossBar) -> f32 {
    bar.progress.clamp(0.0, 1.0)
}

fn color(bar: &BossBar) -> BossColor {
    match bar.color {
        BossEventColor::Pink => BossColor::Pink,
        BossEventColor::Blue => BossColor::Blue,
        BossEventColor::Red => BossColor::Red,
        BossEventColor::Green => BossColor::Green,
        BossEventColor::Yellow => BossColor::Yellow,
        BossEventColor::Purple | BossEventColor::RebeccaPurple => BossColor::Purple,
        _ => BossColor::White,
    }
}

fn overlay(bar: &BossBar) -> BossOverlay {
    match bar.overlay {
        BossEventOverlay::Notched6 => BossOverlay::Notched6,
        BossEventOverlay::Notched10 => BossOverlay::Notched10,
        BossEventOverlay::Notched12 => BossOverlay::Notched12,
        BossEventOverlay::Notched20 => BossOverlay::Notched20,
        _ => BossOverlay::Progress,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(title: &str, progress: f32) -> BossBar {
        BossBar { title: title.into(), progress, color: BossEventColor::Red, overlay: BossEventOverlay::Progress }
    }

    fn ops(events: Vec<BossEvent>) -> Vec<BossOperation> {
        events.into_iter().map(|e| e.operation).collect()
    }

    #[test]
    fn add_update_and_remove_follow_the_state() {
        let mut sync = BossSync::default();
        let mut bars = HashMap::from([(7, bar("Wither", 1.0))]);
        assert!(matches!(ops(sync.diff(&bars))[..], [BossOperation::Add { .. }]));
        assert!(sync.diff(&bars).is_empty(), "unchanged state sends nothing");
        bars.insert(7, bar("Wither", 0.5));
        assert_eq!(ops(sync.diff(&bars)), [BossOperation::UpdateProgress(0.5)]);
        bars.get_mut(&7).unwrap().color = BossEventColor::Blue;
        assert!(matches!(ops(sync.diff(&bars))[..], [BossOperation::UpdateStyle { .. }]));
        bars.clear();
        assert_eq!(ops(sync.diff(&bars)), [BossOperation::Remove]);
    }
}
