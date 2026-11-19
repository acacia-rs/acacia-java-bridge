//! The Bedrock scoreboard's displayed objectives (sidebar, tab list, below name) → Java objectives, scores and
//! display slots, diffed per poll. Objectives that no slot shows are never sent. Teams do not exist on Bedrock.

use std::collections::{BTreeMap, HashMap};

use acacia_bot::{
    Bot,
    state::{SLOT_BELOW_NAME, SLOT_LIST, SLOT_SIDEBAR, SortOrder},
};
use acacia_java_proto::{
    server::play::containers::{
        DisplaySlot, NullableString, ObjectiveDisplay, ObjectiveMethod, OptionalText, ResetScore, SetDisplayObjective, SetObjective, SetScore,
    },
    text::NumberFormat,
    types::ObjectiveRenderType,
    VarInt,
};

use crate::{chat, java::io::Outgoing};

/// Vanilla's `PLAYER_NAME` codec rejects longer names (see `players.rs`).
const MAX_NAME: usize = 16;
const SLOTS: [(&str, DisplaySlot); 3] =
    [(SLOT_SIDEBAR, DisplaySlot::Sidebar), (SLOT_LIST, DisplaySlot::List), (SLOT_BELOW_NAME, DisplaySlot::BelowName)];

/// One score line. `display` replaces the owner's name on the sidebar (Bedrock's fake players).
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    owner: String,
    display: Option<String>,
    score: i32,
    /// Java's sidebar only sorts descending: an ascending objective sends the negated score and shows the real one.
    ascending: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    display_name: String,
    scores: BTreeMap<i64, Line>,
}

/// What the client should show: objective by name, and the objective in each slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    objectives: BTreeMap<String, Shown>,
    slots: BTreeMap<&'static str, String>,
}

impl Snapshot {
    pub fn of(bot: &Bot) -> Self {
        let state = bot.state();
        let names: HashMap<i64, String> = state
            .player_list
            .iter()
            .map(|p| (p.entity_unique_id, p.username.chars().take(MAX_NAME).collect()))
            .collect();
        let mut snapshot = Self::default();
        let displayed: Vec<_> = SLOTS.iter().filter_map(|(slot, _)| Some((*slot, state.scoreboard.displayed(slot)?))).collect();
        for (slot, o) in &displayed {
            snapshot.slots.insert(slot, o.name.clone());
            // negated scores would show in the other slots
            let alone = displayed.iter().filter(|(_, other)| other.name == o.name).count() == 1;
            let ascending = alone && *slot == SLOT_SIDEBAR && o.sort_order == SortOrder::Ascending;
            snapshot.objectives.entry(o.name.clone()).or_insert_with(|| shown(o, &names, ascending));
        }
        snapshot
    }
}

fn shown(o: &acacia_bot::state::Objective, names: &HashMap<i64, String>, ascending: bool) -> Shown {
    let scores = o
        .scores
        .iter()
        .map(|(&id, e)| {
            let line = match e.entity_unique_id {
                None => Line { owner: format!("b{id}"), display: Some(e.display.clone()), score: e.score, ascending },
                Some(uid) => Line { owner: names.get(&uid).cloned().unwrap_or_else(|| format!("#{uid}")), display: None, score: e.score, ascending },
            };
            (id, line)
        })
        .collect();
    Shown { display_name: o.display_name.clone(), scores }
}

#[derive(Default)]
pub struct BoardSync {
    sent: Snapshot,
}

impl BoardSync {
    pub fn poll(&mut self, bot: &Bot) -> Vec<Outgoing> {
        let wanted = Snapshot::of(bot);
        if wanted == self.sent {
            return Vec::new();
        }
        let out = diff(&self.sent, &wanted);
        self.sent = wanted;
        out.into_iter().map(Update::into_outgoing).collect()
    }
}

/// One packet of a diff, kept typed so tests can tell them apart.
pub enum Update {
    Objective(SetObjective),
    Score(SetScore),
    Reset(ResetScore),
    Slot(SetDisplayObjective),
}

impl Update {
    fn into_outgoing(self) -> Outgoing {
        match self {
            Self::Objective(p) => p.into(),
            Self::Score(p) => p.into(),
            Self::Reset(p) => p.into(),
            Self::Slot(p) => p.into(),
        }
    }
}

pub fn diff(sent: &Snapshot, wanted: &Snapshot) -> Vec<Update> {
    let mut out = Vec::new();
    for name in sent.objectives.keys().filter(|n| !wanted.objectives.contains_key(*n)) {
        out.push(objective(name, ObjectiveMethod::Remove));
    }
    for (name, now) in &wanted.objectives {
        let before = sent.objectives.get(name);
        if before.is_none() {
            // a Remove first: a client that kept an objective of the same name would throw on the Add
            out.push(objective(name, ObjectiveMethod::Remove));
            out.push(objective(name, ObjectiveMethod::Add(display(now))));
        } else if before.is_some_and(|b| b.display_name != now.display_name) {
            out.push(objective(name, ObjectiveMethod::Change(display(now))));
        }
        let old = before.map(|b| &b.scores);
        for (id, line) in &now.scores {
            if old.and_then(|o| o.get(id)) != Some(line) {
                out.push(set_score(name, line));
            }
        }
        for line in old.into_iter().flatten().filter(|(id, _)| !now.scores.contains_key(id)).map(|(_, line)| line) {
            out.push(Update::Reset(ResetScore { owner: line.owner.clone(), objective: NullableString(Some(name.clone())) }));
        }
    }
    for (bedrock, slot) in SLOTS {
        let (old, new) = (sent.slots.get(bedrock), wanted.slots.get(bedrock));
        // a removed objective already cleared its slots on the client
        if old != new && (new.is_some() || wanted.objectives.contains_key(old.map_or("", String::as_str))) {
            let objective = new.cloned().unwrap_or_default();
            out.push(Update::Slot(SetDisplayObjective { slot, objective }));
        }
    }
    out
}

fn objective(name: &str, method: ObjectiveMethod) -> Update {
    Update::Objective(SetObjective { objective: name.to_owned(), method })
}

/// No number format: the sidebar shows scores in the client's default (red) numbers.
fn display(shown: &Shown) -> ObjectiveDisplay {
    ObjectiveDisplay { name: chat::coloured(&shown.display_name), render_type: ObjectiveRenderType::Integer, number_format: None }
}

fn set_score(objective: &str, line: &Line) -> Update {
    tracing::debug!(target: "hud", objective, ?line, "score");
    let (score, number_format) = if line.ascending {
        // Java's default sidebar numbers are red
        (line.score.checked_neg().unwrap_or(i32::MAX), Some(NumberFormat::Fixed(chat::coloured(&format!("§c{}", line.score)))))
    } else {
        (line.score, None)
    };
    Update::Score(SetScore {
        owner: line.owner.clone(),
        objective: objective.to_owned(),
        score: VarInt(score),
        display: OptionalText(line.display.as_deref().map(chat::coloured)),
        number_format,
    })
}

#[cfg(test)]
mod tests;
