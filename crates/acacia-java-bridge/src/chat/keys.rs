//! Bedrock translation keys to what a Java client can show. Only key names and parameter order live here, never
//! Mojang's Bedrock strings. Keys that are Java keys too pass through, the rest becomes readable text.

/// One translated message, independent of the component types so it can be tested bare.
#[derive(Debug, PartialEq)]
pub enum Plan {
    Literal(String),
    Translate { key: String, args: Vec<Plan>, fallback: String },
}

/// Bedrock key to Java key and the Bedrock parameter that fills each Java slot.
const REMAPS: &[(&str, &str, &[usize])] = &[
    ("commands.give.success", "commands.give.success.single", &[1, 0, 2]),
    ("commands.kill.successful", "commands.kill.success.single", &[0]),
    ("commands.tp.success", "commands.teleport.success.entity.single", &[0, 1]),
    ("commands.weather.clear", "commands.weather.set.clear", &[]),
    ("commands.weather.rain", "commands.weather.set.rain", &[]),
    ("commands.weather.thunder", "commands.weather.set.thunder", &[]),
    ("commands.generic.player.notFound", "argument.entity.notfound.player", &[]),
    ("commands.generic.entity.notFound", "argument.entity.notfound.entity", &[]),
    ("commands.generic.noTargetMatch", "argument.entity.notfound.entity", &[]),
    ("commands.generic.unknown", "command.unknown.command", &[]),
];

/// Bedrock keys whose Java twin has the same name and parameters.
const SAME: &[&str] = &[
    "commands.time.set",
    "commands.difficulty.success",
    "commands.op.success",
    "commands.deop.success",
    "commands.gamemode.success.self",
    "commands.gamemode.success.other",
    "commands.message.display.incoming",
    "commands.message.display.outgoing",
];

const SAME_PREFIXES: &[&str] = &["death.", "multiplayer.player.", "chat.type."];

/// Bedrock-only colour codes and the nearest Java colour.
const COLOUR_CODES: &[(char, char)] = &[
    ('g', '6'),
    ('h', 'f'),
    ('i', '8'),
    ('j', '8'),
    ('m', '4'),
    ('n', '6'),
    ('p', '6'),
    ('q', 'a'),
    ('s', '3'),
    ('t', '1'),
    ('u', '5'),
    ('v', '6'),
];

/// Bedrock sometimes sends a bare key as plain text (`commands.give.successRecipient` as a Raw line).
pub fn is_key(text: &str) -> bool {
    text.contains('.') && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_')) && !text.ends_with('.')
}

pub fn plan(key: &str, params: &[String]) -> Plan {
    let key = key.trim_start_matches('%');
    if key.contains(char::is_whitespace) {
        return Plan::Literal(java_colours(key));
    }
    let fallback = readable(key, params);
    if let Some((_, java, order)) = REMAPS.iter().find(|(bedrock, ..)| *bedrock == key) {
        let args = order.iter().filter_map(|&i| params.get(i)).map(|p| param(p)).collect();
        return Plan::Translate { key: (*java).to_owned(), args, fallback };
    }
    if SAME.contains(&key) || SAME_PREFIXES.iter().any(|p| key.starts_with(p)) {
        let args = params.iter().map(|p| param(p)).collect();
        return Plan::Translate { key: key.to_owned(), args, fallback };
    }
    Plan::Literal(fallback)
}

/// A parameter is text, or a `%key` naming something Java knows (entity, item, block, game mode).
fn param(p: &str) -> Plan {
    let Some(key) = p.strip_prefix('%') else { return Plan::Literal(java_colours(p)) };
    let java = name_key(key, "entity.", "entity.minecraft.")
        .or_else(|| name_key(key, "item.", "item.minecraft."))
        .or_else(|| name_key(key, "tile.", "block.minecraft."))
        .or_else(|| ["gameMode.", "options.difficulty."].iter().any(|p| key.starts_with(p)).then(|| key.to_owned()));
    match java {
        Some(java) => Plan::Translate { key: java, args: Vec::new(), fallback: readable(key, &[]) },
        None => Plan::Literal(readable(key, &[])),
    }
}

fn name_key(key: &str, bedrock: &str, java: &str) -> Option<String> {
    let name = key.strip_prefix(bedrock)?.strip_suffix(".name")?;
    Some(format!("{java}{name}"))
}

/// "commands.give.successRecipient" with args a, b becomes "Give success recipient: a, b".
fn readable(key: &str, params: &[String]) -> String {
    let segments: Vec<&str> = key.split('.').filter(|s| !matches!(*s, "name" | "single" | "")).collect();
    let keep = if segments.len() > 2 { 2 } else { 1 };
    let mut text = String::new();
    for segment in &segments[segments.len().saturating_sub(keep)..] {
        for c in segment.chars() {
            if c.is_uppercase() {
                text.push(' ');
            }
            text.extend(c.to_lowercase());
        }
        text.push(' ');
    }
    let mut text = text.trim().to_owned();
    if text.is_empty() {
        return java_colours(&params.join(", "));
    }
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    let args: Vec<String> = params.iter().map(|p| p.strip_prefix('%').map_or_else(|| p.clone(), |k| readable(k, &[]))).collect();
    if !args.is_empty() {
        text = format!("{text}: {}", args.join(", "));
    }
    java_colours(&text)
}

/// Java drops colour letters it doesn't know, so Bedrock's extra ones are swapped for close Java colours.
pub fn java_colours(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '§' {
            if let Some(code) = chars.next() {
                let lower = code.to_ascii_lowercase();
                out.push(COLOUR_CODES.iter().find(|(b, _)| *b == lower).map_or(code, |(_, j)| *j));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn lit(t: &str) -> Plan {
        Plan::Literal(t.into())
    }

    #[test]
    fn same_key_passes_through() {
        let Plan::Translate { key, args, .. } = plan("%multiplayer.player.joined", &s(&["Steve"])) else { panic!() };
        assert_eq!(key, "multiplayer.player.joined");
        assert_eq!(args, vec![lit("Steve")]);
    }

    #[test]
    fn death_message_with_entity_param() {
        let Plan::Translate { args, .. } = plan("death.attack.mob", &s(&["Alex", "%entity.zombie.name"])) else { panic!() };
        let Plan::Translate { key, fallback, .. } = &args[1] else { panic!() };
        assert_eq!(key, "entity.minecraft.zombie");
        assert_eq!(fallback, "Zombie");
    }

    #[test]
    fn remap_reorders() {
        let Plan::Translate { key, args, .. } = plan("commands.give.success", &s(&["Diamond", "3", "Steve"])) else { panic!() };
        assert_eq!(key, "commands.give.success.single");
        assert_eq!(args, vec![lit("3"), lit("Diamond"), lit("Steve")]);
    }

    #[test]
    fn unknown_key_is_readable_text() {
        assert_eq!(plan("commands.give.successRecipient", &s(&["Diamond", "3"])), lit("Give success recipient: Diamond, 3"));
        assert_eq!(plan("commands.foo.bar", &[]), lit("Foo bar"));
        assert_eq!(plan("single", &s(&["a"])), lit("a"));
    }

    #[test]
    fn bare_keys_are_recognised() {
        assert!(is_key("commands.give.successRecipient"));
        assert!(!is_key("Hello world."));
        assert!(!is_key("hi"));
    }

    #[test]
    fn spaced_text_is_literal() {
        assert_eq!(plan("Hello world", &[]), lit("Hello world"));
    }

    #[test]
    fn bedrock_colours_become_java() {
        assert_eq!(java_colours("§gGold §cred §rplain§"), "§6Gold §cred §rplain§");
    }
}
