//! Bedrock `SetTitle` → Java title, subtitle, action bar, timings and clears. Read from the raw packet: acacia's
//! title event drops the durations.

use acacia_bot::proto::{
    Packet, RawPacket,
    packets::{SetTitle, SetTitleType},
};
use azalea_chat::FormattedText;
use azalea_protocol::packets::game::{
    ClientboundGamePacket, c_clear_titles::ClientboundClearTitles, c_set_action_bar_text::ClientboundSetActionBarText,
    c_set_subtitle_text::ClientboundSetSubtitleText, c_set_title_text::ClientboundSetTitleText,
    c_set_titles_animation::ClientboundSetTitlesAnimation,
};

use crate::chat;

pub const PACKETS: [u32; 1] = [SetTitle::ID];

/// What the Java client's title timer was last told (fade in, stay, fade out), to send a change only.
#[derive(Default)]
pub struct TitleSync {
    times: Option<(u32, u32, u32)>,
}

impl TitleSync {
    pub fn translate(&mut self, packet: &RawPacket) -> Vec<ClientboundGamePacket> {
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
    fn carried_times(&mut self, p: &SetTitle) -> Option<ClientboundGamePacket> {
        use SetTitleType as T;
        let is_text = matches!(p.r#type, T::SetTitle | T::SetTitleJson | T::SetSubtitle | T::SetSubtitleJson | T::ActionBarMessage | T::ActionBarMessageJson);
        if !(is_text && p.stay_time > 0 && p.fade_in_time >= 0 && p.fade_out_time >= 0) {
            return None;
        }
        self.animation(p)
    }

    fn animation(&mut self, p: &SetTitle) -> Option<ClientboundGamePacket> {
        let times = (p.fade_in_time.max(0) as u32, p.stay_time.max(0) as u32, p.fade_out_time.max(0) as u32);
        if self.times == Some(times) {
            return None;
        }
        self.times = Some(times);
        Some(ClientboundGamePacket::SetTitlesAnimation(ClientboundSetTitlesAnimation { fade_in: times.0, stay: times.1, fade_out: times.2 }))
    }

    fn frame(&mut self, p: &SetTitle, text: impl Fn(bool) -> FormattedText) -> Option<ClientboundGamePacket> {
        use SetTitleType as T;
        Some(match p.r#type {
            T::SetTitle | T::SetTitleJson => ClientboundGamePacket::SetTitleText(ClientboundSetTitleText { text: text(p.r#type == T::SetTitleJson) }),
            T::SetSubtitle | T::SetSubtitleJson => {
                ClientboundGamePacket::SetSubtitleText(ClientboundSetSubtitleText { text: text(p.r#type == T::SetSubtitleJson) })
            }
            T::ActionBarMessage | T::ActionBarMessageJson => {
                ClientboundGamePacket::SetActionBarText(ClientboundSetActionBarText { text: text(p.r#type == T::ActionBarMessageJson) })
            }
            T::SetDurations => {
                let times = (p.fade_in_time.max(0) as u32, p.stay_time.max(0) as u32, p.fade_out_time.max(0) as u32);
                self.times = Some(times);
                ClientboundGamePacket::SetTitlesAnimation(ClientboundSetTitlesAnimation { fade_in: times.0, stay: times.1, fade_out: times.2 })
            }
            T::Clear => ClientboundGamePacket::ClearTitles(ClientboundClearTitles { reset_times: false }),
            T::Reset => {
                self.times = None;
                ClientboundGamePacket::ClearTitles(ClientboundClearTitles { reset_times: true })
            }
            T::Unknown(_) => return None,
        })
    }
}

#[cfg(test)]
mod tests {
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

    fn kinds(sync: &mut TitleSync, p: &SetTitle) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = sync.carried_times(p).iter().map(|_| "times").collect();
        out.extend(sync.frame(p, |_| FormattedText::from("hi")).map(|f| match f {
            ClientboundGamePacket::SetTitleText(_) => "title",
            ClientboundGamePacket::SetTitlesAnimation(_) => "durations",
            _ => "other",
        }));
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
}
