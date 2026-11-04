//! Notices block entities that change what is drawn, which arrive apart from the chunk and move no block.

use std::collections::{HashMap, HashSet};

use acacia_bot::Bot;
use acacia_nbt::{Nbt, Value};

use super::{Pos, blockentity::WATCHED};

#[derive(Default)]
pub struct Watch {
    seen: HashMap<[i32; 3], Nbt>,
}

impl Watch {
    /// Columns where a watched block entity appeared, changed or vanished since the last call.
    pub fn changed(&mut self, bot: &Bot) -> HashSet<Pos> {
        let column = |p: &[i32; 3]| (p[0] >> 4, p[2] >> 4);
        let mut out = HashSet::new();
        let mut present = HashSet::new();
        for (pos, nbt) in bot.state().block_entities.iter().filter(|(_, n)| is_watched(n)) {
            present.insert(*pos);
            if self.seen.get(pos) != Some(nbt) {
                self.seen.insert(*pos, nbt.clone());
                out.insert(column(pos));
            }
        }
        let gone: Vec<[i32; 3]> = self.seen.keys().filter(|p| !present.contains(*p)).copied().collect();
        for pos in gone {
            self.seen.remove(&pos);
            out.insert(column(&pos));
        }
        out
    }
}

fn is_watched(nbt: &Nbt) -> bool {
    matches!(nbt.value.get("id"), Some(Value::String(id)) if WATCHED.contains(&&**id))
}
