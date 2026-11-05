//! Bedrock `{"rawtext":[...]}` messages (tellraw, command output sent as JSON) → plans. Only `translate` parts go
//! through the key tables; plain `text` stays text however much it looks like a key.

use serde_json::Value;

use super::keys::{Plan, java_colours, plan};

pub fn from_json(json: &str) -> Option<Plan> {
    Some(value(&serde_json::from_str(json).ok()?))
}

fn value(v: &Value) -> Plan {
    match v {
        Value::String(s) => Plan::Literal(java_colours(s)),
        Value::Array(parts) => Plan::Seq(parts.iter().map(value).collect()),
        Value::Object(o) => {
            if let Some(Value::Array(parts)) = o.get("rawtext") {
                return Plan::Seq(parts.iter().map(value).collect());
            }
            if let Some(Value::String(key)) = o.get("translate") {
                return plan(key, &args(o.get("with")));
            }
            match o.get("text") {
                Some(Value::String(text)) => Plan::Literal(java_colours(text)),
                _ => Plan::Literal(String::new()),
            }
        }
        _ => Plan::Literal(String::new()),
    }
}

/// The `with` list, an array or `{"rawtext":[...]}`, as the strings `plan` takes (a `%key` stays a key).
fn args(with: Option<&Value>) -> Vec<String> {
    let list = match with {
        Some(Value::Array(a)) => a.as_slice(),
        Some(Value::Object(o)) => match o.get("rawtext") {
            Some(Value::Array(a)) => a.as_slice(),
            _ => &[],
        },
        _ => &[],
    };
    list.iter().map(text_of).collect()
}

fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Object(o) => match (o.get("text"), o.get("translate"), o.get("rawtext")) {
            (Some(Value::String(t)), ..) => t.clone(),
            (_, Some(Value::String(key)), _) => format!("%{}", key.trim_start_matches('%')),
            (.., Some(Value::Array(parts))) => parts.iter().map(text_of).collect(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_that_looks_like_a_key_stays_text() {
        let json = r#"{"rawtext":[{"text":"commands.give.successRecipient"}]}"#;
        assert_eq!(from_json(json), Some(Plan::Seq(vec![Plan::Literal("commands.give.successRecipient".into())])));
    }

    #[test]
    fn translate_parts_use_their_with_list() {
        let json = r#"{"rawtext":[{"translate":"multiplayer.player.joined","with":{"rawtext":[{"text":"Alex"}]}}]}"#;
        let Some(Plan::Seq(parts)) = from_json(json) else { panic!() };
        let Plan::Translate { key, args, .. } = &parts[0] else { panic!() };
        assert_eq!(key, "multiplayer.player.joined");
        assert_eq!(args, &vec![Plan::Literal("Alex".into())]);
    }

    #[test]
    fn bad_json_is_none() {
        assert_eq!(from_json("not json"), None);
    }
}
