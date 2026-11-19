//! Bedrock `SetTitle` → Java title, subtitle, action bar, timings and clears. Read from the raw packet: acacia's
//! title event drops the durations.

use acacia_bot::proto::{
    Packet, RawPacket,
    packets::{SetTitle, SetTitleType},
};
use acacia_java_proto::{
    server::play::containers::{ClearTitles, SetActionBarText, SetSubtitleText, SetTitleText, SetTitlesAnimation},
    text::Component,
};

use crate::{chat, java::io::Outgoing};

pub const PACKETS: [u32; 1] = [SetTitle::ID];

/// What the Java client's title timer was last told (fade in, stay, fade out), to send a change only.
#[derive(Default)]
pub struct TitleSync {
    times: Option<(i32, i32, i32)>,
}

impl TitleSync {
    pub fn translate(&mut self, packet: &RawPacket) -> Vec<Outgoing> {
        if packet.id != SetTitle::ID {
            return Vec::new();
        }
        let Ok(p) = packet.decode::<SetTitle>() else { return Vec::new() };
        tracing::debug!(target: "hud", ?p, "bedrock title");
        let text = |json: bool| if json { chat::from_rawtext_json(&p.text).unwrap_or_else(|| chat::coloured(&p.text)) } else { chat::coloured(&p.text) };
        let mut out = Vec::new();
        out.extend(self.carried_times(&p));
        out.extend(self.frame(&p, text));
        out
    }

    /// Text packets can carry their own fade times (script titles); a stay of zero is the unset default, which
    /// would make the title vanish, so it is not taken for times.
    fn carried_times(&mut self, p: &SetTitle) -> Option<Outgoing> {
        use SetTitleType as T;
        let is_text = matches!(p.r#type, T::SetTitle | T::SetTitleJson | T::SetSubtitle | T::SetSubtitleJson | T::ActionBarMessage | T::ActionBarMessageJson);
        if !(is_text && p.stay_time > 0 && p.fade_in_time >= 0 && p.fade_out_time >= 0) {
            return None;
        }
        self.animation(p)
    }

    fn animation(&mut self, p: &SetTitle) -> Option<Outgoing> {
        let times = times(p);
        if self.times == Some(times) {
            return None;
        }
        self.times = Some(times);
        Some(animation(times))
    }

    fn frame(&mut self, p: &SetTitle, text: impl Fn(bool) -> Component) -> Option<Outgoing> {
        use SetTitleType as T;
        Some(match p.r#type {
            T::SetTitle | T::SetTitleJson => SetTitleText { text: text(p.r#type == T::SetTitleJson) }.into(),
            T::SetSubtitle | T::SetSubtitleJson => SetSubtitleText { text: text(p.r#type == T::SetSubtitleJson) }.into(),
            T::ActionBarMessage | T::ActionBarMessageJson => SetActionBarText { text: text(p.r#type == T::ActionBarMessageJson) }.into(),
            T::SetDurations => {
                self.times = Some(times(p));
                animation(times(p))
            }
            T::Clear => ClearTitles { reset_times: false }.into(),
            T::Reset => {
                self.times = None;
                ClearTitles { reset_times: true }.into()
            }
            T::Unknown(_) => return None,
        })
    }
}

fn times(p: &SetTitle) -> (i32, i32, i32) {
    (p.fade_in_time.max(0), p.stay_time.max(0), p.fade_out_time.max(0))
}

fn animation((fade_in, stay, fade_out): (i32, i32, i32)) -> Outgoing {
    SetTitlesAnimation { fade_in, stay, fade_out }.into()
}

#[cfg(test)]
mod tests;
