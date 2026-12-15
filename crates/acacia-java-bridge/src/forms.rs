//! Bedrock server forms ↔ the mod's form screen, as JSON over the `acacia_bridge:form` plugin channel.
//! The payload format is in docs/DESIGN.md.

use acacia_bot::{
    Bot,
    proto::{Packet, RawPacket, packets::ClientboundCloseForm},
    forms::{Button, Element, Form, FormKind, FormReply, FormValue},
};
use acacia_java_proto::{ids::play::clientbound as id, server::config::CustomPayload};
use serde_json::{Value, json};

use crate::java::io::Outgoing;

pub const CHANNEL: &str = "acacia_bridge:form";

/// The form to show.
pub fn open(form: &Form) -> Outgoing {
    payload(&encode(form))
}

/// Tells the screen to go when the server withdraws its forms; nothing for other packets.
pub fn closed_by(packet: &RawPacket) -> Option<Outgoing> {
    (packet.id == ClientboundCloseForm::ID).then(|| payload(&json!({ "op": "close" })))
}

/// Answers the form the mod's screen reports; false for any other packet.
pub fn inbound(packet: &CustomPayload, bot: &mut Bot) -> bool {
    if packet.channel != CHANNEL {
        return false;
    }
    let answer = serde_json::from_slice::<Value>(&packet.data).ok().and_then(|v| {
        let id = u32::try_from(v["id"].as_u64()?).ok()?;
        let form = bot.state().forms.get(id)?;
        Some((id, reply(form, &v)?))
    });
    match answer {
        Some((id, reply)) => {
            if let Err(e) = bot.answer_form_now(id, reply) {
                tracing::debug!(error = %e, "form answer refused");
            }
        }
        None => tracing::debug!("unusable form reply from the client"),
    }
    true
}

/// `ClientboundCustomPayloadPacket`'s `DiscardedPayload.codec(id, 1048576)`: a longer body fails the client's decode.
const MAX_BODY: usize = 1 << 20;

fn payload(value: &Value) -> Outgoing {
    let mut body = value.to_string();
    if body.len() > MAX_BODY {
        tracing::warn!(bytes = body.len(), "form too large for a plugin message, closing instead");
        body = json!({ "op": "close" }).to_string();
    }
    Outgoing::acacia(id::CUSTOM_PAYLOAD, &CustomPayload { channel: CHANNEL.into(), data: body.into_bytes() })
}

fn encode(form: &Form) -> Value {
    let mut out = json!({ "op": "open", "id": form.id, "title": form.title });
    match &form.kind {
        FormKind::Simple { content, buttons, elements, positions } => {
            out["type"] = "simple".into();
            out["content"] = content.as_str().into();
            out["items"] = simple_items(buttons, elements, positions).into();
        }
        FormKind::Modal { content, yes, no } => {
            out["type"] = "modal".into();
            out["content"] = content.as_str().into();
            out["yes"] = yes.as_str().into();
            out["no"] = no.as_str().into();
        }
        FormKind::Custom { elements } => {
            out["type"] = "custom".into();
            out["items"] = elements.iter().map(element).collect::<Vec<_>>().into();
        }
        // Dialogs come from Java servers; the bridge only fronts Bedrock ones.
        FormKind::Dialog { .. } => out = json!({ "op": "close" }),
    }
    out
}

/// Buttons with the labels, headers and dividers between them; `positions[i]` counts the buttons before `elements[i]`.
fn simple_items(buttons: &[Button], elements: &[Element], positions: &[usize]) -> Vec<Value> {
    let mut items = Vec::new();
    let mut next = 0;
    for (index, button) in buttons.iter().enumerate() {
        while next < elements.len() && positions.get(next).is_some_and(|&p| p <= index) {
            items.push(element(&elements[next]));
            next += 1;
        }
        items.push(json!({ "type": "button", "index": index, "text": button.text, "image": safe_image(button.image.as_deref()) }));
    }
    items.extend(elements[next..].iter().map(element));
    items
}

/// Only plain resource paths reach the mod: it feeds them to `Identifier.withDefaultNamespace`, which throws (a render
/// crash) outside this alphabet. URLs are dropped on purpose: nothing on the Java side fetches them (docs/DESIGN.md, Security).
fn safe_image(image: Option<&str>) -> Option<&str> {
    let image = image?;
    let is_path = !image.contains("..") && image.chars().all(|c| matches!(c, 'a'..='z' | '0'..='9' | '/' | '_' | '-' | '.'));
    is_path.then_some(image)
}

fn element(e: &Element) -> Value {
    match e {
        Element::Label { text } => json!({ "type": "label", "text": text }),
        Element::Header { text } => json!({ "type": "header", "text": text }),
        Element::Divider => json!({ "type": "divider" }),
        Element::Input { text, placeholder, default } => {
            json!({ "type": "input", "text": text, "placeholder": placeholder, "default": default })
        }
        Element::Toggle { text, default } => json!({ "type": "toggle", "text": text, "default": default }),
        Element::Slider { text, min, max, step, default } => {
            json!({ "type": "slider", "text": text, "min": min, "max": max, "step": step, "default": default })
        }
        Element::StepSlider { text, steps, default } => {
            json!({ "type": "step_slider", "text": text, "options": steps, "default": default })
        }
        Element::Dropdown { text, options, default } => {
            json!({ "type": "dropdown", "text": text, "options": options, "default": default })
        }
    }
}

/// `{"close":true}`, `{"button":i}`, `{"modal":bool}` or `{"values":[...]}`; values are typed by the form's own defaults.
fn reply(form: &Form, v: &Value) -> Option<FormReply> {
    if v["close"].as_bool() == Some(true) {
        return Some(FormReply::Close);
    }
    match &form.kind {
        FormKind::Simple { .. } => Some(FormReply::Button(usize::try_from(v["button"].as_u64()?).ok()?)),
        FormKind::Modal { .. } => Some(FormReply::Modal(v["modal"].as_bool()?)),
        FormKind::Dialog { .. } => None,
        FormKind::Custom { .. } => {
            let values = v["values"].as_array()?;
            let shapes = form.defaults();
            if shapes.len() != values.len() {
                return None;
            }
            let typed = shapes.iter().zip(values).map(|(shape, v)| value(shape, v)).collect::<Option<Vec<_>>>()?;
            Some(FormReply::Custom(typed))
        }
    }
}

fn value(shape: &FormValue, v: &Value) -> Option<FormValue> {
    Some(match shape {
        FormValue::Text(_) => FormValue::Text(v.as_str()?.to_owned()),
        FormValue::Toggle(_) => FormValue::Toggle(v.as_bool()?),
        FormValue::Slider(_) => FormValue::Slider(v.as_f64()?),
        FormValue::Choice(_) => FormValue::Choice(usize::try_from(v.as_u64()?).ok()?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUSTOM: &str = r#"{"type":"custom_form","title":"Pay","content":[{"type":"label","text":"hi"},{"type":"input","text":"Player","placeholder":"name","default":""},{"type":"toggle","text":"Anon","default":true},{"type":"slider","text":"Amount","min":1,"max":100,"step":1,"default":5},{"type":"dropdown","text":"Cur","options":["a","b"],"default":1}]}"#;
    const ACTION: &str = r#"{"type":"form","title":"Shop","content":"Pick","buttons":[{"text":"Blocks"},{"text":"Tools"}]}"#;

    /// The frame's body, after checking its id is `custom_payload`'s.
    fn body_of(packet: Outgoing) -> Vec<u8> {
        let Outgoing::Frame(frame) = packet;
        assert_eq!(frame[0] as i32, id::CUSTOM_PAYLOAD);
        frame[1..].to_vec()
    }

    /// What azalea wrote on master: the packet id, then the identifier and the raw body.
    #[test]
    fn the_frame_is_what_azalea_wrote() {
        use azalea_buf::{AzBufVar, UnsizedByteArray};
        use azalea_protocol::packets::{ProtocolPacket, game::{ClientboundGamePacket, c_custom_payload::ClientboundCustomPayload}};
        let old = ClientboundGamePacket::CustomPayload(ClientboundCustomPayload {
            identifier: azalea_registry::identifier::Identifier::new(CHANNEL),
            data: UnsizedByteArray(br#"{"op":"close"}"#.to_vec()),
        });
        let mut want = Vec::new();
        old.id().azalea_write_var(&mut want).unwrap();
        old.write(&mut want).unwrap();
        let Outgoing::Frame(got) = payload(&json!({ "op": "close" }));
        assert_eq!(got, want);
    }

    /// `CustomPacketPayload.codec`: the identifier string, then the body to the end of the frame.
    #[test]
    fn the_payload_is_an_identifier_then_raw_json() {
        let bytes = body_of(payload(&json!({ "op": "close" })));
        let mut r = crate::wire::Reader::new(&bytes);
        assert_eq!(r.string(32767).unwrap(), CHANNEL);
        assert_eq!(r.take(bytes.len() - 1 - CHANNEL.len()).unwrap(), br#"{"op":"close"}"#);
        assert!(r.is_empty());
    }

    #[test]
    fn a_form_over_the_client_limit_becomes_a_close() {
        let big = json!({ "op": "open", "content": "x".repeat(MAX_BODY) });
        let bytes = body_of(payload(&big));
        assert!(bytes.ends_with(br#"{"op":"close"}"#));
    }

    #[test]
    fn custom_reply_is_typed_by_the_form() {
        let form = Form::parse(7, CUSTOM).unwrap();
        let got = reply(&form, &json!({ "id": 7, "values": ["bob", false, 12, 0] })).unwrap();
        let want = FormReply::Custom(vec![
            FormValue::Text("bob".into()),
            FormValue::Toggle(false),
            FormValue::Slider(12.0),
            FormValue::Choice(0),
        ]);
        assert_eq!(got, want);
        assert_eq!(reply(&form, &json!({ "values": ["bob", "no", 12, 0] })), None);
        assert_eq!(reply(&form, &json!({ "values": ["bob"] })), None);
    }

    #[test]
    fn only_urls_and_plain_resource_paths_reach_the_mod() {
        assert_eq!(safe_image(Some("textures/items/apple")), Some("textures/items/apple"));
        assert_eq!(safe_image(Some("https://x.example/a.png")), None);
        assert_eq!(safe_image(Some("http://127.0.0.1:8080/x")), None);
        assert_eq!(safe_image(Some("textures/Items/Apple")), None);
        assert_eq!(safe_image(Some("textures/../../x")), None);
        assert_eq!(safe_image(Some("file:///etc/passwd")), None);
        assert_eq!(safe_image(None), None);
    }

    #[test]
    fn simple_items_carry_the_button_indexes() {
        let form = Form::parse(1, ACTION).unwrap();
        let v = encode(&form);
        assert_eq!(v["type"], "simple");
        assert_eq!(v["items"][1]["index"], 1);
        assert_eq!(reply(&form, &json!({ "button": 1 })), Some(FormReply::Button(1)));
        assert_eq!(reply(&form, &json!({ "close": true })), Some(FormReply::Close));
    }
}
