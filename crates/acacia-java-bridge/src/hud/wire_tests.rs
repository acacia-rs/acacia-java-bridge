//! azalea's HUD packets written, then read back by hand the way vanilla 26.3's codecs do (javap on each
//! `Clientbound*Packet`: boss event `write`/`*Operation.write`, `SetObjective.write`, `SetScore.STREAM_CODEC`, ...).
//! azalea's own reader would accept anything it wrote, so only a hand reader proves the layout.

use azalea_buf::AzBuf;
use azalea_chat::{FormattedText, numbers::NumberFormat};
use azalea_core::objectives::ObjectiveCriteria;
use azalea_protocol::packets::game::{
    c_boss_event::{AddOperation, BossBarColor, BossBarOverlay, ClientboundBossEvent, Operation, Properties, Style},
    c_clear_titles::ClientboundClearTitles,
    c_reset_score::ClientboundResetScore,
    c_set_display_objective::{ClientboundSetDisplayObjective, DisplaySlot},
    c_set_objective::{ClientboundSetObjective, Method},
    c_set_score::ClientboundSetScore,
    c_set_titles_animation::ClientboundSetTitlesAnimation,
};
use uuid::Uuid;

use crate::wire::Reader;

fn bytes(p: &impl AzBuf) -> Vec<u8> {
    let mut buf = Vec::new();
    p.azalea_write(&mut buf).unwrap();
    buf
}

fn text(s: &str) -> FormattedText {
    s.into()
}

fn boss(operation: Operation) -> Vec<u8> {
    bytes(&ClientboundBossEvent { id: Uuid::from_u128(5), operation })
}

#[test]
fn boss_event_operations() {
    let props = Properties { darken_screen: true, play_music: false, create_world_fog: true };
    let style = Style { color: BossBarColor::Yellow, overlay: BossBarOverlay::Notched12 };
    let add = boss(Operation::Add(AddOperation { name: text("Wither"), progress: 0.5, style: style.clone(), properties: props.clone() }));
    let mut r = Reader::new(&add);
    assert_eq!((r.take(16).unwrap(), r.var_int().unwrap()), (&5u128.to_be_bytes()[..], 0));
    assert_eq!(r.plain_component().unwrap(), "Wither");
    assert_eq!(r.take(4).unwrap(), 0.5f32.to_be_bytes());
    assert_eq!((r.var_int().unwrap(), r.var_int().unwrap()), (4, 3), "yellow, notched 12");
    assert_eq!(r.u8().unwrap(), 0b101, "darken and fog bits");
    assert!(r.is_empty());

    let removed = boss(Operation::Remove);
    let mut r = Reader::new(&removed);
    assert_eq!((r.take(16).unwrap().len(), r.var_int().unwrap()), (16, 1));
    assert!(r.is_empty());

    let progress = boss(Operation::UpdateProgress(0.25));
    let mut r = Reader::new(&progress);
    (r.take(16).unwrap(), assert_eq!(r.var_int().unwrap(), 2));
    assert_eq!(r.take(4).unwrap(), 0.25f32.to_be_bytes());
    assert!(r.is_empty());

    let name = boss(Operation::UpdateName(text("Dragon")));
    let mut r = Reader::new(&name);
    (r.take(16).unwrap(), assert_eq!(r.var_int().unwrap(), 3));
    assert_eq!(r.plain_component().unwrap(), "Dragon");

    let styled = boss(Operation::UpdateStyle(style));
    let mut r = Reader::new(&styled);
    (r.take(16).unwrap(), assert_eq!(r.var_int().unwrap(), 4));
    assert_eq!((r.var_int().unwrap(), r.var_int().unwrap()), (4, 3));
    assert!(r.is_empty());

    let properties = boss(Operation::UpdateProperties(props));
    let mut r = Reader::new(&properties);
    (r.take(16).unwrap(), assert_eq!(r.var_int().unwrap(), 5));
    assert_eq!(r.u8().unwrap(), 0b101);
    assert!(r.is_empty());
}

#[test]
fn objective_add_and_remove() {
    let add = bytes(&ClientboundSetObjective {
        objective_name: "kills".into(),
        method: Method::Add { display_name: text("Kills"), render_type: ObjectiveCriteria::Hearts, number_format: NumberFormat::Blank },
    });
    let mut r = Reader::new(&add);
    assert_eq!((r.string(32767).unwrap(), r.u8().unwrap()), ("kills", 0));
    assert_eq!(r.plain_component().unwrap(), "Kills");
    assert_eq!(r.var_int().unwrap(), 1, "hearts is the enum's second constant");
    assert!(!r.bool().unwrap(), "azalea's bare Blank kind 0 is vanilla's absent optional");
    assert!(r.is_empty());

    let remove = bytes(&ClientboundSetObjective { objective_name: "kills".into(), method: Method::Remove });
    let mut r = Reader::new(&remove);
    assert_eq!((r.string(32767).unwrap(), r.u8().unwrap()), ("kills", 1));
    assert!(r.is_empty());
}

#[test]
fn scores_and_slots() {
    let score = |display| {
        bytes(&ClientboundSetScore { owner: "Bob".into(), objective_name: "kills".into(), score: -2i32 as u32, display, number_format: None })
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

    let reset = bytes(&ClientboundResetScore { owner: "Bob".into(), objective_name: Some("kills".into()) });
    let mut r = Reader::new(&reset);
    assert_eq!(r.string(32767).unwrap(), "Bob");
    assert!(r.bool().unwrap());
    assert_eq!(r.string(32767).unwrap(), "kills");

    let slot = bytes(&ClientboundSetDisplayObjective { slot: DisplaySlot::Sidebar, objective_name: "kills".into() });
    let mut r = Reader::new(&slot);
    assert_eq!((r.var_int().unwrap(), r.string(32767).unwrap()), (1, "kills"));
}

#[test]
fn title_timings_and_clear() {
    let times = bytes(&ClientboundSetTitlesAnimation { fade_in: 10, stay: 70, fade_out: 20 });
    let mut r = Reader::new(&times);
    assert_eq!((r.i32().unwrap(), r.i32().unwrap(), r.i32().unwrap()), (10, 70, 20), "three plain ints");
    assert!(r.is_empty());
    assert_eq!(bytes(&ClientboundClearTitles { reset_times: true }), [1]);
}
