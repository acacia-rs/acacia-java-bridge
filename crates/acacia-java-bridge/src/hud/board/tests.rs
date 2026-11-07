use super::*;

fn line(owner: &str, score: i32) -> Line {
    Line { owner: owner.into(), display: None, score, ascending: false }
}

#[test]
fn an_ascending_line_sends_the_negated_score_and_shows_the_real_one() {
    let line = Line { ascending: true, ..line("a", 7) };
    let ClientboundGamePacket::SetScore(p) = set_score("kills", &line) else { panic!("not a score") };
    assert_eq!(p.score as i32, -7);
    assert!(matches!(p.number_format, Some(NumberFormat::Fixed { ref value }) if value.to_string().contains('7')));
    let ClientboundGamePacket::SetScore(plain) = set_score("kills", &self::line("a", 7)) else { panic!("not a score") };
    assert_eq!((plain.score, plain.number_format), (7, None));
}

fn snapshot(slot: &'static str, name: &str, scores: &[(i64, Line)]) -> Snapshot {
    let shown = Shown { display_name: name.into(), scores: scores.iter().cloned().collect() };
    Snapshot { objectives: [(name.to_owned(), shown)].into(), slots: [(slot, name.to_owned())].into() }
}

fn kinds(packets: &[ClientboundGamePacket]) -> Vec<&'static str> {
    packets
        .iter()
        .map(|p| match p {
            ClientboundGamePacket::SetObjective(o) => match o.method {
                Method::Remove => "remove",
                Method::Add { .. } => "add",
                Method::Change { .. } => "change",
            },
            ClientboundGamePacket::SetScore(_) => "score",
            ClientboundGamePacket::ResetScore(_) => "reset",
            ClientboundGamePacket::SetDisplayObjective(d) if d.objective_name.is_empty() => "clear slot",
            ClientboundGamePacket::SetDisplayObjective(_) => "slot",
            other => panic!("{other:?}"),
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
