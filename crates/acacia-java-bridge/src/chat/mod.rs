//! Chat both ways: Java chat and commands → Bedrock `Text`/`CommandRequest`; Bedrock text and command output →
//! Java system chat.

mod keys;
mod rawtext;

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
use keys::{Plan, java_colours};
use azalea_protocol::packets::game::{ClientboundGamePacket, ServerboundGamePacket, c_system_chat::ClientboundSystemChat};

/// Sends the client's chat line or command on; false for any other packet.
pub fn inbound(packet: &ServerboundGamePacket, bot: &Bot) -> bool {
    match packet {
        ServerboundGamePacket::Chat(p) => bot.bedrock().map(|b| b.client().chat(&p.message)),
        ServerboundGamePacket::ChatCommand(p) => bot.bedrock().map(|b| b.client().command(&p.command)),
        ServerboundGamePacket::ChatCommandSigned(p) => bot.bedrock().map(|b| b.client().command(&p.command)),
        _ => return false,
    };
    true
}

pub fn outbound(m: &ChatMessage) -> ClientboundGamePacket {
    tracing::debug!(target: "chat", ?m, "bedrock chat");
    let sender = m.sender.as_deref().unwrap_or_default();
    let json = m.rawtext.as_deref().and_then(rawtext::from_json);
    let content = match (m.kind, json) {
        (_, Some(plan)) => component(plan),
        (ChatKind::Chat, _) => java_colours(&format!("<{sender}> {}", m.message)).into(),
        (ChatKind::Whisper, _) => java_colours(&format!("§7§o{sender} whispers to you: {}", m.message)).into(),
        (ChatKind::Translation, _) => translated(&m.message, &m.params),
        _ => java_colours(&m.message).into(),
    };
    let overlay = matches!(m.kind, ChatKind::Popup | ChatKind::JukeboxPopup | ChatKind::Tip);
    system(content, overlay)
}

/// Bedrock text with `§` codes as a Java component.
pub fn coloured(text: &str) -> FormattedText {
    java_colours(text).into()
}

/// Boss names: Bedrock sends a bare lang key for vanilla bosses (`entity.wither.name`), anything else is text.
pub fn name_or_key(text: &str) -> FormattedText {
    let is_key = text.contains('.') && !text.contains([' ', '§']);
    if is_key { translated(text, &[]) } else { coloured(text) }
}

/// Bedrock rawtext JSON (titles, `titleraw`) as a Java component; `None` when it is not JSON.
pub fn from_rawtext_json(json: &str) -> Option<FormattedText> {
    rawtext::from_json(json).map(component)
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
            tracing::debug!(target: "chat", ?line, "bedrock command output");
            let mut text = translated(&line.message_id, &line.parameters);
            if !line.success {
                text.get_base_mut().style.apply_formatting(&ChatFormatting::Red);
            }
            system(text, false)
        })
        .collect()
}

fn translated(key: &str, params: &[String]) -> FormattedText {
    component(keys::plan(key, params))
}

fn component(plan: Plan) -> FormattedText {
    match plan {
        Plan::Literal(text) => text.as_str().into(),
        Plan::Seq(parts) => {
            let mut whole = FormattedText::from("");
            whole.get_base_mut().siblings.extend(parts.into_iter().map(component));
            whole
        }
        Plan::Translate { key, args, fallback } => {
            let args = args.into_iter().map(|a| PrimitiveOrComponent::FormattedText(component(a))).collect();
            let mut component = TranslatableComponent::new(key, args);
            component.fallback = Some(fallback.replace('%', "%%"));
            component.into()
        }
    }
}

fn system(content: FormattedText, overlay: bool) -> ClientboundGamePacket {
    ClientboundGamePacket::SystemChat(ClientboundSystemChat { content, overlay })
}
