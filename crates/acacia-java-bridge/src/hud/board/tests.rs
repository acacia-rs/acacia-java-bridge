use acacia_java_proto::text::{Component, Content};

use super::*;

fn line(owner: &str, score: i32) -> Line {
    Line { owner: owner.into(), display: None, score, ascending: false }
}

fn score(update: Update) -> SetScore {
    let Update::Score(p) = update else { panic!("not a score") };
    p
}

#[test]
fn an_ascending_line_sends_the_negated_score_and_shows_the_real_one() {
    let line = Line { ascending: true, ..line("a", 7) };
    let p = score(set_score("kills", &line));
    assert_eq!(p.score.0, -7);
    assert!(matches!(p.number_format, Some(NumberFormat::Fixed(Component { content: Content::Text(ref t), .. })) if t == "7"));
    let plain = score(set_score("kills", &self::line("a", 7)));
    assert_eq!((plain.score.0, plain.number_format), (7, None));
}

fn snapshot(slot: &'static str, name: &str, scores: &[(i64, Line)]) -> Snapshot {
    let shown = Shown { display_name: name.into(), scores: scores.iter().cloned().collect() };
    Snapshot { objectives: [(name.to_owned(), shown)].into(), slots: [(slot, name.to_owned())].into() }
}

fn kinds(updates: &[Update]) -> Vec<&'static str> {
    updates
        .iter()
        .map(|u| match u {
            Update::Objective(o) => match o.method {
                ObjectiveMethod::Remove => "remove",
                ObjectiveMethod::Add(_) => "add",
                ObjectiveMethod::Change(_) => "change",
            },
            Update::Score(_) => "score",
            Update::Reset(_) => "reset",
            Update::Slot(d) if d.objective.is_empty() => "clear slot",
            Update::Slot(_) => "slot",
        })
        .collect()
}

#[test]
fn a_new_objective_is_replaced_scored_then_shown() {
    let wanted = snapshot(SLOT_SIDEBAR, "kills", &[(1, line("a", 3)), (2, line("b", 5))]);
    assert_eq!(kinds(&diff(&Snapshot::default(), &wanted)), ["remove", "add", "score", "score", "slot"]);
}

#[test]
fn only_changed_scores_are_sent() {
    let before = snapshot(SLOT_SIDEBAR, "kills", &[(1, line("a", 3)), (2, line("b", 5))]);
    let after = snapshot(SLOT_SIDEBAR, "kills", &[(1, line("a", 4)), (3, line("c", 1))]);
    assert_eq!(kinds(&diff(&before, &after)), ["score", "score", "reset"]);
    assert!(diff(&after, &after).is_empty());
}

#[test]
fn a_hidden_objective_is_removed_without_clearing_its_slot() {
    let before = snapshot(SLOT_SIDEBAR, "kills", &[(1, line("a", 3))]);
    assert_eq!(kinds(&diff(&before, &Snapshot::default())), ["remove"]);
}

#[test]
fn a_cleared_slot_of_a_still_shown_objective_is_unset() {
    let mut before = snapshot(SLOT_SIDEBAR, "kills", &[]);
    before.slots.insert(SLOT_LIST, "kills".into());
    let after = snapshot(SLOT_LIST, "kills", &[]);
    assert_eq!(kinds(&diff(&before, &after)), ["clear slot"]);
}

#[test]
fn a_renamed_objective_changes() {
    let mut after = snapshot(SLOT_SIDEBAR, "kills", &[]);
    after.objectives.get_mut("kills").unwrap().display_name = "Kills!".into();
    assert_eq!(kinds(&diff(&snapshot(SLOT_SIDEBAR, "kills", &[]), &after)), ["change"]);
}
