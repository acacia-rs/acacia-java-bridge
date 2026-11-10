//! Bedrock translation keys to what a Java client can show. Only key names and parameter order live here, never
//! Mojang's Bedrock strings. Keys that are Java keys too pass through, the rest becomes readable text.

/// One translated message, independent of the component types so it can be tested bare.
#[derive(Debug, PartialEq)]
pub enum Plan {
    Literal(String),
    /// Parts shown one after the other.
    Seq(Vec<Plan>),
    Translate { key: String, args: Vec<Plan>, fallback: String },
}

/// Bedrock key to Java key and the Bedrock parameter that fills each Java slot.
const REMAPS: &[(&str, &str, &[usize])] = &[
    ("commands.give.success", "commands.give.success.single", &[1, 0, 2]),
    ("commands.kill.successful", "commands.kill.success.single", &[0]),
    ("commands.tp.success", "commands.teleport.success.entity.single", &[0, 1]),
    ("commands.tp.success.coordinates", "commands.teleport.success.location.single", &[0, 1, 2, 3]),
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
    "gameMode.changed",
];

/// Messages to the target of a command that Java never shows: our own wording over Bedrock's parameter order
/// (`%1` is the first parameter).
const PHRASES: &[(&str, &str)] = &[
    ("commands.give.successRecipient", "You were given %2 %1"),
    ("commands.tp.successVictim", "You were teleported to %1"),
    // BDS parameters: the command up to the bad part (with the slash), the bad word, the rest
    ("commands.generic.syntax", "Incorrect argument for command: %1>>%2<<%3"),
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

/// `%s` (in order) and `%1`..`%9` (by position) filled from `params`; a `%key` parameter reads as its key words.
fn fill(template: &str, params: &[String]) -> String {
    let text = |p: Option<&String>| p.map_or_else(String::new, |p| p.strip_prefix('%').map_or_else(|| p.clone(), |k| readable(k, &[])));
    let (mut out, mut next, mut chars) = (String::new(), 0, template.chars().peekable());
    while let Some(c) = chars.next() {
        match (c, chars.peek().copied()) {
            ('%', Some('s')) => {
                chars.next();
                out.push_str(&text(params.get(next)));
                next += 1;
            }
            ('%', Some(d @ '1'..='9')) => {
                chars.next();
                out.push_str(&text(params.get(d as usize - '1' as usize)));
            }
            _ => out.push(c),
        }
    }
    out
}

/// What a Bedrock translation (a `Translation` text, a command output line or a rawtext `translate`) shows in Java.
/// A key with spaces is a plain template (server plugins), not a Bedrock key.
pub fn plan(key: &str, params: &[String]) -> Plan {
    if key.contains(char::is_whitespace) {
        return Plan::Literal(java_colours(&fill(key, params)));
    }
    let key = key.trim_start_matches('%');
    if let Some((_, template)) = PHRASES.iter().find(|(k, _)| *k == key) {
        return Plan::Literal(java_colours(&fill(template, params)));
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
    let key = key.strip_prefix("createWorldScreen.").unwrap_or(key);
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
        assert_eq!(plan("commands.give.successThing", &s(&["Diamond", "3"])), lit("Give success thing: Diamond, 3"));
        assert_eq!(plan("commands.foo.bar", &[]), lit("Foo bar"));
        assert_eq!(plan("single", &s(&["a"])), lit("a"));
    }

    #[test]
    fn a_syntax_error_marks_where_the_command_went_wrong() {
        assert_eq!(plan("commands.generic.syntax", &s(&["/gamemode ", "notamode", ""])), lit("Incorrect argument for command: /gamemode >>notamode<<"));
        assert_eq!(plan("commands.generic.syntax", &s(&["/time set", "", ""])), lit("Incorrect argument for command: /time set>><<"));
    }

    #[test]
    fn recipient_message_has_our_own_wording() {
        assert_eq!(plan("commands.give.successRecipient", &s(&["Diamond", "3"])), lit("You were given 3 Diamond"));
    }

    #[test]
    fn game_mode_param_maps_to_javas_key() {
        let Plan::Translate { args, .. } = plan("gameMode.changed", &s(&["%createWorldScreen.gameMode.creative"])) else { panic!() };
        let Plan::Translate { key, .. } = &args[0] else { panic!() };
        assert_eq!(key, "gameMode.creative");
    }

    #[test]
    fn teleport_coordinates_use_javas_key() {
        let Plan::Translate { key, args, .. } = plan("commands.tp.success.coordinates", &s(&["Bridge", "1", "2", "3"])) else { panic!() };
        assert_eq!((key.as_str(), args.len()), ("commands.teleport.success.location.single", 4));
    }

    #[test]
    fn spaced_text_is_a_filled_template() {
        assert_eq!(plan("Hello world", &[]), lit("Hello world"));
        assert_eq!(plan("%s joined, %s left", &s(&["A", "B"])), lit("A joined, B left"));
    }

    #[test]
    fn bedrock_colours_become_java() {
        assert_eq!(java_colours("§gGold §cred §rplain§"), "§6Gold §cred §rplain§");
    }
}
