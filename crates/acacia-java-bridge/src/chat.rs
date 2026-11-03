//! Chat both ways: Java chat and commands → Bedrock `Text`/`CommandRequest`; Bedrock text and command output →
//! Java system chat.

use acacia_bot::{
    Bot,
    events::{ChatKind, ChatMessage},
    proto::{Packet, RawPacket, packets::CommandOutput},
};
use azalea_chat::{
    FormattedText,
    style::ChatFormatting,
    translatable_component::{PrimitiveOrComponent, TranslatableComponent},
};
use azalea_protocol::packets::game::{ClientboundGamePacket, ServerboundGamePacket, c_system_chat::ClientboundSystemChat};

/// Sends the client's chat line or command on; false for any other packet.
pub fn inbound(packet: &ServerboundGamePacket, bot: &Bot) -> bool {
    match packet {
        ServerboundGamePacket::Chat(p) => bot.client().chat(&p.message),
        ServerboundGamePacket::ChatCommand(p) => bot.client().command(&p.command),
        ServerboundGamePacket::ChatCommandSigned(p) => bot.client().command(&p.command),
        _ => return false,
    };
    true
}

pub fn outbound(m: &ChatMessage) -> ClientboundGamePacket {
    let sender = m.sender.as_deref().unwrap_or_default();
    let content = match m.kind {
        ChatKind::Chat => format!("<{sender}> {}", m.message).into(),
        ChatKind::Whisper => format!("§7§o{sender} whispers to you: {}", m.message).into(),
        ChatKind::Translation => translated(m.message.trim_start_matches('%'), &m.params),
        _ => m.message.as_str().into(),
    };
    let overlay = matches!(m.kind, ChatKind::Popup | ChatKind::JukeboxPopup | ChatKind::Tip);
    system(content, overlay)
}

/// The replies to the player's commands; nothing for other packets.
pub fn command_output(packet: &RawPacket) -> Vec<ClientboundGamePacket> {
    if packet.id != CommandOutput::ID {
        return Vec::new();
    }
    let Ok(output) = packet.decode::<CommandOutput>() else { return Vec::new() };
    output
        .output
        .iter()
        .map(|line| {
            let mut text = translated(&line.message_id, &line.parameters);
            if !line.success {
                text.get_base_mut().style.apply_formatting(&ChatFormatting::Red);
            }
            system(text, false)
        })
        .collect()
}

/// Many Bedrock keys are Java's too (multiplayer.player.joined, death messages, command errors); for the rest
/// the client shows the fallback, the key and its arguments.
fn translated(key: &str, params: &[String]) -> FormattedText {
    let args = params.iter().map(|p| PrimitiveOrComponent::String(p.clone())).collect();
    let mut component = TranslatableComponent::new(key.to_owned(), args);
    component.fallback = Some(key.replace('%', "%%") + &" %s".repeat(params.len()));
    component.into()
}

fn system(content: FormattedText, overlay: bool) -> ClientboundGamePacket {
    ClientboundGamePacket::SystemChat(ClientboundSystemChat { content, overlay })
}
