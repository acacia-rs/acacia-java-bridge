//! Chat both ways: Java chat and commands → Bedrock `Text`/`CommandRequest`; Bedrock text and command output →
//! Java system chat.

mod keys;
mod rawtext;

use acacia_bot::{
    Bot,
    events::{ChatKind, ChatMessage},
    proto::{Packet, RawPacket, packets::CommandOutput},
};
use acacia_java_proto::{
    server::play::containers::SystemChat,
    text::{Color, Component, NamedColor},
};
use keys::{Plan, java_colours};

use crate::{java::play_in::PlayIn, text};

/// Sends the client's chat line or command on; false for any other packet. Signatures and the chat session are of no
/// use to Bedrock: only the text is kept.
pub fn inbound(packet: &PlayIn, bot: &Bot) -> bool {
    match packet {
        PlayIn::Chat(p) => {
            tracing::debug!(target: "chat", signed = p.signature.is_some(), "serverbound chat");
            bot.bedrock().map(|b| b.client().chat(&p.message));
        }
        PlayIn::ChatCommand(p) => {
            bot.bedrock().map(|b| b.client().command(&p.command));
        }
        PlayIn::ChatCommandSigned(p) => {
            tracing::debug!(target: "chat", arguments = p.arguments.len(), "serverbound signed command");
            bot.bedrock().map(|b| b.client().command(&p.command));
        }
        PlayIn::ChatSessionUpdate(_) => tracing::debug!(target: "chat", "chat session update"),
        PlayIn::ChatAck(_) => {}
        _ => return false,
    }
    true
}

pub fn outbound(m: &ChatMessage) -> SystemChat {
    tracing::debug!(target: "chat", ?m, "bedrock chat");
    let sender = m.sender.as_deref().unwrap_or_default();
    let json = m.rawtext.as_deref().and_then(rawtext::from_json);
    let content = match (m.kind, json) {
        (_, Some(plan)) => component(plan),
        (ChatKind::Chat, _) => coloured(&format!("<{sender}> {}", m.message)),
        (ChatKind::Whisper, _) => coloured(&format!("§7§o{sender} whispers to you: {}", m.message)),
        (ChatKind::Translation, _) => translated(&m.message, &m.params),
        _ => coloured(&m.message),
    };
    let overlay = matches!(m.kind, ChatKind::Popup | ChatKind::JukeboxPopup | ChatKind::Tip);
    SystemChat { content, overlay }
}

/// Bedrock text with `§` codes as a Java component.
pub fn coloured(text: &str) -> Component {
    text::legacy(&java_colours(text))
}

/// Boss names: Bedrock sends a bare lang key for vanilla bosses (`entity.wither.name`), anything else is text.
pub fn name_or_key(text: &str) -> Component {
    let is_key = text.contains('.') && !text.contains([' ', '§']);
    if is_key { translated(text, &[]) } else { coloured(text) }
}

/// Bedrock rawtext JSON (titles, `titleraw`) as a Java component; `None` when it is not JSON.
pub fn from_rawtext_json(json: &str) -> Option<Component> {
    rawtext::from_json(json).map(component)
}

/// The replies to the player's commands; nothing for other packets.
pub fn command_output(packet: &RawPacket) -> Vec<SystemChat> {
    if packet.id != CommandOutput::ID {
        return Vec::new();
    }
    let Ok(output) = packet.decode::<CommandOutput>() else { return Vec::new() };
    output
        .output
        .iter()
        .map(|line| {
            tracing::debug!(target: "chat", ?line, "bedrock command output");
            let mut content = translated(&line.message_id, &line.parameters);
            if !line.success {
                content.style.color = Some(Color::Named(NamedColor::Red));
            }
            SystemChat { content, overlay: false }
        })
        .collect()
}

fn translated(key: &str, params: &[String]) -> Component {
    component(keys::plan(key, params))
}

/// A plan as a component; its text is `text::fix`ed once, at the end.
fn component(plan: Plan) -> Component {
    text::fix(build(plan))
}

fn build(plan: Plan) -> Component {
    match plan {
        Plan::Literal(text) => Component::from_legacy(&text),
        Plan::Seq(parts) => Component { extra: parts.into_iter().map(build).collect(), ..Component::empty() },
        Plan::Translate { key, args, fallback } => Component::translate(key, args.into_iter().map(build).collect()).fallback(fallback.replace('%', "%%")),
    }
}
