//! The Bedrock scoreboard's displayed objectives (sidebar, tab list, below name) → Java objectives, scores and
//! display slots, diffed per poll. Objectives that no slot shows are never sent. Teams do not exist on Bedrock.

use std::collections::{BTreeMap, HashMap};

use acacia_bot::{
    Bot,
    state::{SLOT_BELOW_NAME, SLOT_LIST, SLOT_SIDEBAR},
};
use azalea_chat::numbers::NumberFormat;
use azalea_core::objectives::ObjectiveCriteria;
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_reset_score::ClientboundResetScore,
    c_set_display_objective::{ClientboundSetDisplayObjective, DisplaySlot},
    c_set_objective::{ClientboundSetObjective, Method},
    c_set_score::ClientboundSetScore,
};

use crate::chat;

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
        for (slot, _) in SLOTS {
            let Some(o) = state.scoreboard.displayed(slot) else { continue };
            snapshot.slots.insert(slot, o.name.clone());
            snapshot.objectives.entry(o.name.clone()).or_insert_with(|| shown(o, &names));
        }
        snapshot
    }
}

fn shown(o: &acacia_bot::state::Objective, names: &HashMap<i64, String>) -> Shown {
    let scores = o
        .scores
        .iter()
        .map(|(&id, e)| {
            let line = match e.entity_unique_id {
                None => Line { owner: format!("b{id}"), display: Some(e.display.clone()), score: e.score },
                Some(uid) => Line { owner: names.get(&uid).cloned().unwrap_or_else(|| format!("#{uid}")), display: None, score: e.score },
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
    pub fn poll(&mut self, bot: &Bot) -> Vec<ClientboundGamePacket> {
        let wanted = Snapshot::of(bot);
        if wanted == self.sent {
            return Vec::new();
        }
        let out = diff(&self.sent, &wanted);
        self.sent = wanted;
        out
    }
}

pub fn diff(sent: &Snapshot, wanted: &Snapshot) -> Vec<ClientboundGamePacket> {
    let mut out = Vec::new();
    for name in sent.objectives.keys().filter(|n| !wanted.objectives.contains_key(*n)) {
        out.push(objective(name, Method::Remove));
    }
    for (name, now) in &wanted.objectives {
        let before = sent.objectives.get(name);
        if before.is_none() {
            // a Remove first: a client that kept an objective of the same name would throw on the Add
            out.push(objective(name, Method::Remove));
            out.push(objective(name, add_or_change(now, true)));
        } else if before.is_some_and(|b| b.display_name != now.display_name) {
            out.push(objective(name, add_or_change(now, false)));
        }
        let old = before.map(|b| &b.scores);
        for (id, line) in &now.scores {
            if old.and_then(|o| o.get(id)) != Some(line) {
                out.push(set_score(name, line));
            }
        }
        for line in old.into_iter().flatten().filter(|(id, _)| !now.scores.contains_key(id)).map(|(_, line)| line) {
            out.push(ClientboundGamePacket::ResetScore(ClientboundResetScore {
                owner: line.owner.clone(),
                objective_name: Some(name.clone()),
            }));
        }
    }
    for (bedrock, slot) in SLOTS {
        let (old, new) = (sent.slots.get(bedrock), wanted.slots.get(bedrock));
        // a removed objective already cleared its slots on the client
        if old != new && (new.is_some() || wanted.objectives.contains_key(old.map_or("", String::as_str))) {
            let objective_name = new.cloned().unwrap_or_default();
            out.push(ClientboundGamePacket::SetDisplayObjective(ClientboundSetDisplayObjective { slot, objective_name }));
        }
    }
    out
}

fn objective(name: &str, method: Method) -> ClientboundGamePacket {
    ClientboundGamePacket::SetObjective(ClientboundSetObjective { objective_name: name.to_owned(), method })
}

fn add_or_change(shown: &Shown, add: bool) -> Method {
    // azalea writes this field without vanilla's presence byte, so Blank's kind 0 reads as "absent" (default format)
    let (display_name, render_type, number_format) = (chat::coloured(&shown.display_name), ObjectiveCriteria::Integer, NumberFormat::Blank);
    if add { Method::Add { display_name, render_type, number_format } } else { Method::Change { display_name, render_type, number_format } }
}

fn set_score(objective: &str, line: &Line) -> ClientboundGamePacket {
    tracing::debug!(target: "hud", objective, ?line, "score");
    ClientboundGamePacket::SetScore(ClientboundSetScore {
        owner: line.owner.clone(),
        objective_name: objective.to_owned(),
        score: line.score as u32,
        display: line.display.as_deref().map(chat::coloured),
        number_format: None,
    })
}

#[cfg(test)]
mod tests;
