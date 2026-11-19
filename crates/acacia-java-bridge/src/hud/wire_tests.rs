//! acacia's HUD packets written, then read back by hand the way vanilla 26.3's codecs do (javap on each
//! `Clientbound*Packet`: boss event `write`/`*Operation.write`, `SetObjective.write`, `SetScore.STREAM_CODEC`, ...).
//! acacia's own reader would accept anything it wrote, so only a hand reader proves the layout; the frames against
//! azalea's are in `java/ported_play_tests.rs`.

use acacia_java_proto::{
    VarInt, Wire,
    server::play::containers::{
        BossColor, BossEvent, BossFlags, BossOperation, BossOverlay, ClearTitles, DisplaySlot, NullableString, ObjectiveDisplay, ObjectiveMethod,
        OptionalText, ResetScore, SetDisplayObjective, SetObjective, SetScore, SetTitlesAnimation,
    },
    text::Component,
    types::ObjectiveRenderType,
};

use crate::wire::Reader;

fn bytes(p: &impl Wire) -> Vec<u8> {
    let mut buf = Vec::new();
    p.write(&mut buf);
    buf
}

fn text(s: &str) -> Component {
    s.into()
}

fn boss(operation: BossOperation) -> Vec<u8> {
    bytes(&BossEvent { id: 5, operation })
}

#[test]
fn boss_event_operations() {
    let flags = BossFlags { darken_screen: true, play_music: false, create_world_fog: true };
    let add = boss(BossOperation::Add { name: text("Wither"), progress: 0.5, color: BossColor::Yellow, overlay: BossOverlay::Notched12, flags });
    let mut r = Reader::new(&add);
    assert_eq!((r.take(16).unwrap(), r.var_int().unwrap()), (&5u128.to_be_bytes()[..], 0));
    assert_eq!(r.plain_component().unwrap(), "Wither");
    assert_eq!(r.take(4).unwrap(), 0.5f32.to_be_bytes());
    assert_eq!((r.var_int().unwrap(), r.var_int().unwrap()), (4, 3), "yellow, notched 12");
    assert_eq!(r.u8().unwrap(), 0b101, "darken and fog bits");
    assert!(r.is_empty());

    let removed = boss(BossOperation::Remove);
    let mut r = Reader::new(&removed);
    assert_eq!((r.take(16).unwrap().len(), r.var_int().unwrap()), (16, 1));
    assert!(r.is_empty());

    let progress = boss(BossOperation::UpdateProgress(0.25));
    let mut r = Reader::new(&progress);
    (r.take(16).unwrap(), assert_eq!(r.var_int().unwrap(), 2));
    assert_eq!(r.take(4).unwrap(), 0.25f32.to_be_bytes());
    assert!(r.is_empty());

    let name = boss(BossOperation::UpdateName(text("Dragon")));
    let mut r = Reader::new(&name);
    (r.take(16).unwrap(), assert_eq!(r.var_int().unwrap(), 3));
    assert_eq!(r.plain_component().unwrap(), "Dragon");

    let styled = boss(BossOperation::UpdateStyle { color: BossColor::Yellow, overlay: BossOverlay::Notched12 });
    let mut r = Reader::new(&styled);
    (r.take(16).unwrap(), assert_eq!(r.var_int().unwrap(), 4));
    assert_eq!((r.var_int().unwrap(), r.var_int().unwrap()), (4, 3));
    assert!(r.is_empty());

    let properties = boss(BossOperation::UpdateProperties(flags));
    let mut r = Reader::new(&properties);
    (r.take(16).unwrap(), assert_eq!(r.var_int().unwrap(), 5));
    assert_eq!(r.u8().unwrap(), 0b101);
    assert!(r.is_empty());
}

#[test]
fn objective_add_and_remove() {
    let display = ObjectiveDisplay { name: text("Kills"), render_type: ObjectiveRenderType::Hearts, number_format: None };
    let add = bytes(&SetObjective { objective: "kills".into(), method: ObjectiveMethod::Add(display) });
    let mut r = Reader::new(&add);
    assert_eq!((r.string(32767).unwrap(), r.u8().unwrap()), ("kills", 0));
    assert_eq!(r.plain_component().unwrap(), "Kills");
    assert_eq!(r.var_int().unwrap(), 1, "hearts is the enum's second constant");
    assert!(!r.bool().unwrap(), "no number format: vanilla's absent optional");
    assert!(r.is_empty());

    let remove = bytes(&SetObjective { objective: "kills".into(), method: ObjectiveMethod::Remove });
    let mut r = Reader::new(&remove);
    assert_eq!((r.string(32767).unwrap(), r.u8().unwrap()), ("kills", 1));
    assert!(r.is_empty());
}

#[test]
fn scores_and_slots() {
    let score = |display| {
        bytes(&SetScore { owner: "Bob".into(), objective: "kills".into(), score: VarInt(-2), display: OptionalText(display), number_format: None })
    };
    let plain = score(None);
    let mut r = Reader::new(&plain);
    assert_eq!((r.string(32767).unwrap(), r.string(32767).unwrap()), ("Bob", "kills"));
    assert_eq!(r.var_int().unwrap() as i32, -2);
    assert_eq!((r.bool().unwrap(), r.bool().unwrap()), (false, false), "no display, no number format");
    assert!(r.is_empty());

    let named = score(Some(text("Alice")));
    let mut r = Reader::new(&named);
    (r.string(32767).unwrap(), r.string(32767).unwrap(), r.var_int().unwrap());
    assert!(r.bool().unwrap());
    assert_eq!(r.plain_component().unwrap(), "Alice");
    assert!(!r.bool().unwrap());

    let reset = bytes(&ResetScore { owner: "Bob".into(), objective: NullableString(Some("kills".into())) });
    let mut r = Reader::new(&reset);
    assert_eq!(r.string(32767).unwrap(), "Bob");
    assert!(r.bool().unwrap());
    assert_eq!(r.string(32767).unwrap(), "kills");

    let slot = bytes(&SetDisplayObjective { slot: DisplaySlot::Sidebar, objective: "kills".into() });
    let mut r = Reader::new(&slot);
    assert_eq!((r.var_int().unwrap(), r.string(32767).unwrap()), (1, "kills"));
}

#[test]
fn title_timings_and_clear() {
    let times = bytes(&SetTitlesAnimation { fade_in: 10, stay: 70, fade_out: 20 });
    let mut r = Reader::new(&times);
    assert_eq!((r.i32().unwrap(), r.i32().unwrap(), r.i32().unwrap()), (10, 70, 20), "three plain ints");
    assert!(r.is_empty());
    assert_eq!(bytes(&ClearTitles { reset_times: true }), [1]);
}
