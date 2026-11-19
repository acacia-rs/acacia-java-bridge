use acacia_java_proto::{Wire, text::Component};
use azalea_protocol::simdnbt::owned::{NbtCompound, NbtTag};

use super::*;

const TRICKY: [&str; 4] = ["plain", "nul\0here", "smile \u{1F600} \u{e9} \u{20ac}", "\u{10FFFF}\0"];

/// simdnbt's string payload: what vanilla's `DataOutput.writeUTF` writes after the length.
fn simdnbt_payload(s: &str) -> Vec<u8> {
    let mut compound = NbtCompound::new();
    compound.insert("t", NbtTag::String(s.into()));
    let mut out = Vec::new();
    compound.write(&mut out);
    out[6..out.len() - 1].to_vec()
}

fn frame(component: &Component) -> Vec<u8> {
    let mut out = vec![0x7F];
    component.write(&mut out);
    out.push(0x55);
    out
}

#[test]
fn modified_utf8_is_what_simdnbt_writes() {
    for s in TRICKY {
        assert_eq!(mutf8(s), simdnbt_payload(s), "{s:?}");
    }
}

#[test]
fn a_patched_frame_holds_the_modified_utf8_string() {
    for s in TRICKY {
        let styled = fix(Component::text(s).bold(true));
        let patched = patch(frame(&styled));
        let want = {
            let mut reference = frame(&Component::text("@@").bold(true));
            let at = reference.windows(2).position(|w| w == b"@@").unwrap();
            let mut payload = mutf8(s);
            reference.splice(at - 2..at + 2, (payload.len() as u16).to_be_bytes().into_iter().chain(payload.drain(..)));
            reference
        };
        assert_eq!(patched, want, "{s:?}");
    }
}

#[test]
fn text_that_needs_nothing_is_left_alone() {
    let component = Component::from_legacy("§aplain §lbold").append(Component::translate("a.b", vec![Component::text("x")]));
    let written = frame(&component);
    assert_eq!(patch(written.clone()), written);
    assert_eq!(fix(component.clone()), component);
}

#[test]
fn tokens_in_keys_arguments_and_siblings_are_all_patched() {
    let component = fix(Component::translate("k\u{1F600}", vec![Component::text("a\0")]).fallback("f\0").append(Component::text("\u{1F600}").italic(true)));
    let patched = patch(frame(&component));
    for s in ["k\u{1F600}", "a\0", "f\0", "\u{1F600}"] {
        let payload = mutf8(s);
        assert!(patched.windows(payload.len()).any(|w| w == payload), "{s:?}");
    }
    assert!(!patched.windows(TOKEN_START.len()).any(|w| w == TOKEN_START), "a token is left");
}

#[test]
fn a_mark_in_ordinary_text_is_not_mistaken_for_a_token() {
    let apple = Component::text("\u{F8FF}mzz\u{F8FF}").bold(true);
    let written = frame(&apple);
    assert_eq!(patch(written.clone()), written, "not hex");
}
