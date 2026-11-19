//! Text components for Java. acacia's `Tag` writes strings as plain UTF-8 where vanilla's `StringTag` needs modified
//! UTF-8 (NUL and supplementary characters differ; docs/PROTOCOL_AUDIT.md), so such a string leaves here as a token
//! and `patch` rewrites the written frame: the token is a whole NBT string, so its length prefix is rewritten too.

use acacia_java_proto::text::{Component, Content};

const MARK: char = '\u{F8FF}';
const MARK_BYTES: [u8; 3] = [0xEF, 0xA3, 0xBF];
const TOKEN_START: [u8; 4] = [0xEF, 0xA3, 0xBF, b'm'];

fn needs_mutf8(s: &str) -> bool {
    s.chars().any(|c| c == '\0' || c > '\u{FFFF}')
}

/// `DataOutput.writeUTF`'s bytes: NUL as C0 80, a supplementary character as two three-byte surrogates.
pub fn mutf8(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for unit in s.encode_utf16() {
        match unit {
            0 => out.extend([0xC0, 0x80]),
            1..=0x7F => out.push(unit as u8),
            0x80..=0x7FF => out.extend([0xC0 | (unit >> 6) as u8, 0x80 | (unit & 0x3F) as u8]),
            _ => out.extend([0xE0 | (unit >> 12) as u8, 0x80 | ((unit >> 6) & 0x3F) as u8, 0x80 | (unit & 0x3F) as u8]),
        }
    }
    out
}

fn safe(s: &str) -> String {
    if !needs_mutf8(s) {
        return s.to_owned();
    }
    let hex: String = mutf8(s).iter().map(|b| format!("{b:02x}")).collect();
    format!("{MARK}m{hex}{MARK}")
}

/// `component` with every string that needs modified UTF-8 as a token.
pub fn fix(mut component: Component) -> Component {
    component.content = match component.content {
        Content::Text(text) => Content::Text(safe(&text)),
        Content::Translatable { key, fallback, args } => Content::Translatable {
            key: safe(&key),
            fallback: fallback.map(|f| safe(&f)),
            args: args.into_iter().map(fix).collect(),
        },
    };
    component.extra = component.extra.into_iter().map(fix).collect();
    component
}

/// Bedrock text with `§` codes.
pub fn legacy(text: &str) -> Component {
    fix(Component::from_legacy(text))
}

fn unhex(hex: &[u8]) -> Option<Vec<u8>> {
    let digit = |b: u8| char::from(b).to_digit(16).map(|d| d as u8);
    (hex.len() % 2 == 0).then(|| hex.chunks(2).map(|p| Some(digit(p[0])? << 4 | digit(p[1])?)).collect::<Option<_>>()).flatten()
}

fn find(haystack: &[u8], from: usize) -> Option<usize> {
    haystack.get(from..)?.windows(TOKEN_START.len()).position(|w| w == TOKEN_START).map(|p| p + from)
}

/// `frame` with each token (a whole NBT string) as the modified UTF-8 it stands for.
pub fn patch(frame: Vec<u8>) -> Vec<u8> {
    let (mut out, mut copied, mut from) = (Vec::new(), 0, 0);
    while let Some(start) = find(&frame, from) {
        from = start + 1;
        let Some(prefix) = start.checked_sub(2).filter(|&p| p >= copied) else { continue };
        let len = usize::from(u16::from_be_bytes([frame[prefix], frame[prefix + 1]]));
        let end = start + len;
        let Some(token) = frame.get(start..end).filter(|t| t.len() >= TOKEN_START.len() + MARK_BYTES.len() && t.ends_with(&MARK_BYTES)) else { continue };
        let Some(bytes) = unhex(&token[TOKEN_START.len()..token.len() - MARK_BYTES.len()]) else { continue };
        out.extend_from_slice(&frame[copied..prefix]);
        out.extend((bytes.len().min(usize::from(u16::MAX)) as u16).to_be_bytes());
        out.extend(&bytes[..bytes.len().min(usize::from(u16::MAX))]);
        (copied, from) = (end, end);
    }
    if copied == 0 {
        return frame;
    }
    out.extend_from_slice(&frame[copied..]);
    out
}

#[cfg(test)]
mod tests;
