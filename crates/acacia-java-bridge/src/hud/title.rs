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

pub fn translate(packet: &RawPacket) -> Option<ClientboundGamePacket> {
    if packet.id != SetTitle::ID {
        return None;
    }
    let p = packet.decode::<SetTitle>().ok()?;
    tracing::debug!(target: "hud", ?p, "bedrock title");
    let text = |json: bool| if json { chat::from_rawtext_json(&p.text).unwrap_or_else(|| chat::coloured(&p.text)) } else { chat::coloured(&p.text) };
    frame(&p, text)
}

fn frame(p: &SetTitle, text: impl Fn(bool) -> FormattedText) -> Option<ClientboundGamePacket> {
    use SetTitleType as T;
    Some(match p.r#type {
        T::SetTitle | T::SetTitleJson => ClientboundGamePacket::SetTitleText(ClientboundSetTitleText { text: text(p.r#type == T::SetTitleJson) }),
        T::SetSubtitle | T::SetSubtitleJson => {
            ClientboundGamePacket::SetSubtitleText(ClientboundSetSubtitleText { text: text(p.r#type == T::SetSubtitleJson) })
        }
        T::ActionBarMessage | T::ActionBarMessageJson => {
            ClientboundGamePacket::SetActionBarText(ClientboundSetActionBarText { text: text(p.r#type == T::ActionBarMessageJson) })
        }
        T::SetDurations => ClientboundGamePacket::SetTitlesAnimation(ClientboundSetTitlesAnimation {
            fade_in: p.fade_in_time.max(0) as u32,
            stay: p.stay_time.max(0) as u32,
            fade_out: p.fade_out_time.max(0) as u32,
        }),
        T::Clear => ClientboundGamePacket::ClearTitles(ClientboundClearTitles { reset_times: false }),
        T::Reset => ClientboundGamePacket::ClearTitles(ClientboundClearTitles { reset_times: true }),
        T::Unknown(_) => return None,
    })
}
