use acacia_java_proto::ids::play::clientbound as id;

use super::*;

fn packet(kind: SetTitleType, times: (i32, i32, i32)) -> SetTitle {
    SetTitle {
        r#type: kind,
        text: "hi".into(),
        fade_in_time: times.0,
        stay_time: times.1,
        fade_out_time: times.2,
        xuid: String::new(),
        platform_online_id: String::new(),
        filtered_message: String::new(),
    }
}

fn name(out: Outgoing) -> &'static str {
    let Outgoing::Frame(frame) = out else { panic!("not a frame") };
    match i32::from(frame[0]) {
        id::SET_TITLE_TEXT => "title",
        id::SET_TITLES_ANIMATION => "durations",
        _ => "other",
    }
}

fn kinds(sync: &mut TitleSync, p: &SetTitle) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = sync.carried_times(p).into_iter().map(|_| "times").collect();
    out.extend(sync.frame(p, |_| Component::text("hi")).map(name));
    out
}

#[test]
fn carried_times_precede_the_text_once() {
    let mut sync = TitleSync::default();
    let p = packet(SetTitleType::SetTitle, (5, 100, 5));
    assert_eq!(kinds(&mut sync, &p), ["times", "title"]);
    assert_eq!(kinds(&mut sync, &p), ["title"], "the same times are not repeated");
}

#[test]
fn unset_times_leave_the_client_alone() {
    let mut sync = TitleSync::default();
    assert_eq!(kinds(&mut sync, &packet(SetTitleType::SetTitle, (0, 0, 0))), ["title"]);
}

#[test]
fn a_reset_forgets_the_times() {
    let mut sync = TitleSync::default();
    kinds(&mut sync, &packet(SetTitleType::SetDurations, (1, 2, 3)));
    assert_eq!(sync.times, Some((1, 2, 3)));
    kinds(&mut sync, &packet(SetTitleType::Reset, (0, 0, 0)));
    assert_eq!(sync.times, None);
}
