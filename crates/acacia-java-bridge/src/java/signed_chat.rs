//! Serverbound chat frames, parsed by hand from vanilla 26.3's codecs and handed to azalea in their plain form.
//! The bridge reads only the text; a client with a Mojang profile also sends signatures and a chat session, and
//! a strict azalea decode of those would end the session on any layout drift (docs/PROTOCOL_AUDIT.md).

use crate::wire::{Reader, Result};

/// `play/serverbound` ids in the 26.3 server's reports/packets.json.
const CHAT_COMMAND: u8 = 7;
const CHAT_COMMAND_SIGNED: u8 = 8;
const CHAT: u8 = 9;
const CHAT_SESSION_UPDATE: u8 = 10;

/// `MessageSignature.BYTES`.
const SIGNATURE: usize = 256;
/// `LastSeenMessages.Update`: VarInt offset, `fixedBitSet(20)` (3 bytes), checksum byte.
const LAST_SEEN_BITS: usize = 3;
/// `ArgumentSignatures`: `ByteBufCodecs.list(8)` of (string(16), signature).
const MAX_ARGUMENTS: u32 = 8;

pub enum Chat {
    Untouched,
    /// The frame to decode instead.
    Replace(Vec<u8>),
    Drop(String),
}

pub fn filter(frame: &[u8]) -> Chat {
    let Some((&id, body)) = frame.split_first() else { return Chat::Untouched };
    let parsed = match id {
        CHAT_COMMAND_SIGNED => signed_command(body),
        CHAT => chat(body),
        CHAT_SESSION_UPDATE => session_update(body).map(|()| None),
        _ => return Chat::Untouched,
    };
    match parsed {
        Ok(Some(frame)) => Chat::Replace(frame),
        Ok(None) => Chat::Drop("chat session update".into()),
        Err(e) => Chat::Drop(format!("chat frame {id}: {e}")),
    }
}

fn string_frame(id: u8, text: &str) -> Vec<u8> {
    let mut out = vec![id];
    var_int(&mut out, text.len() as u32);
    out.extend(text.as_bytes());
    out
}

fn var_int(out: &mut Vec<u8>, mut v: u32) {
    while v >= 0x80 {
        out.push(v as u8 & 0x7F | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn last_seen(r: &mut Reader) -> Result<()> {
    r.var_int()?;
    r.take(LAST_SEEN_BITS + 1)?;
    Ok(())
}

fn end(r: &Reader) -> Result<()> {
    r.is_empty().then_some(()).ok_or_else(|| "bytes left over".into())
}

/// `ServerboundChatCommandSignedPacket`: command, instant, salt, argument signatures, last seen; sent as the
/// unsigned `ChatCommand`.
fn signed_command(body: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut r = Reader::new(body);
    let command = r.string(32767)?;
    r.take(16)?;
    let arguments = r.var_int()?;
    tracing::debug!(target: "chat", arguments, "serverbound signed command");
    if arguments > MAX_ARGUMENTS {
        return Err(format!("{arguments} argument signatures"));
    }
    for _ in 0..arguments {
        r.string(16)?;
        r.take(SIGNATURE)?;
    }
    last_seen(&mut r)?;
    end(&r)?;
    Ok(Some(string_frame(CHAT_COMMAND, command)))
}

/// `ServerboundChatPacket`: message (256), instant, salt, optional signature, last seen; sent with the
/// signature and bitset zeroed.
fn chat(body: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut r = Reader::new(body);
    let message = r.string(256)?;
    r.take(16)?;
    let signed = r.bool()?;
    tracing::debug!(target: "chat", signed, "serverbound chat");
    if signed {
        r.take(SIGNATURE)?;
    }
    last_seen(&mut r)?;
    end(&r)?;
    let mut out = string_frame(CHAT, message);
    out.extend([0; 16]);
    out.push(0);
    out.extend([0; 1 + LAST_SEEN_BITS + 1]);
    Ok(Some(out))
}

/// `RemoteChatSession.Data`: session UUID, expiry instant, key (at most 512 bytes), key signature (at most 4096).
fn session_update(body: &[u8]) -> Result<()> {
    let mut r = Reader::new(body);
    r.take(16 + 8)?;
    for max in [512, 4096] {
        let len = r.var_int()? as usize;
        if len > max {
            return Err(format!("key field of {len} bytes"));
        }
        r.take(len)?;
    }
    end(&r)
}

#[cfg(test)]
mod tests {
    use azalea_protocol::{
        packets::game::{ServerboundGamePacket, s_chat_command::ServerboundChatCommand},
        read::deserialize_packet,
    };

    use super::*;

    fn string(out: &mut Vec<u8>, s: &str) {
        var_int(out, s.len() as u32);
        out.extend(s.as_bytes());
    }

    /// `ServerboundChatCommandSignedPacket` as javap shows it: STRING_UTF8, INSTANT (long millis), LONG,
    /// ArgumentSignatures (list of string(16) + 256 bytes), LastSeenMessages.Update.
    fn signed_frame(arguments: u32) -> Vec<u8> {
        let mut f = vec![CHAT_COMMAND_SIGNED];
        string(&mut f, "msg Steve hello");
        f.extend(1_700_000_000_000u64.to_be_bytes());
        f.extend(0xDEAD_BEEFu64.to_be_bytes());
        var_int(&mut f, arguments);
        for i in 0..arguments {
            string(&mut f, ["target", "message"][i as usize % 2]);
            f.extend([0xAB; SIGNATURE]);
        }
        var_int(&mut f, 300);
        f.extend([0b0101_0101, 0xFF, 0x0F, 0x42]);
        f
    }

    fn decode(frame: &[u8]) -> ServerboundGamePacket {
        deserialize_packet(&mut std::io::Cursor::new(frame)).unwrap()
    }

    #[test]
    fn a_signed_command_becomes_a_plain_one() {
        let Chat::Replace(frame) = filter(&signed_frame(2)) else { panic!("not replaced") };
        let ServerboundGamePacket::ChatCommand(ServerboundChatCommand { command }) = decode(&frame) else { panic!("not a command") };
        assert_eq!(command, "msg Steve hello");
        assert!(matches!(filter(&signed_frame(0)), Chat::Replace(_)));
    }

    #[test]
    fn a_signed_message_keeps_its_text() {
        let mut f = vec![CHAT];
        string(&mut f, "héllo wörld");
        f.extend([0; 16]);
        f.push(1);
        f.extend([7; SIGNATURE]);
        var_int(&mut f, 3);
        f.extend([1, 2, 3, 4]);
        let Chat::Replace(frame) = filter(&f) else { panic!("not replaced") };
        let ServerboundGamePacket::Chat(p) = decode(&frame) else { panic!("not chat") };
        assert_eq!((p.message.as_str(), p.signature), ("héllo wörld", None));
        let flag = 2 + "héllo wörld".len() + 16;
        f[flag] = 0;
        assert!(matches!(filter(&f), Chat::Drop(_)), "a signature flag of 0 with 256 bytes after it is a bad frame");
    }

    #[test]
    fn layouts_off_vanillas_are_dropped_not_fatal() {
        let mut f = signed_frame(9);
        assert!(matches!(filter(&f), Chat::Drop(_)), "nine argument signatures");
        f = signed_frame(1);
        f.pop();
        assert!(matches!(filter(&f), Chat::Drop(_)), "truncated");
        f = signed_frame(1);
        f.push(0);
        assert!(matches!(filter(&f), Chat::Drop(_)), "trailing byte");
    }

    #[test]
    fn a_chat_session_update_is_dropped_and_other_packets_pass() {
        let mut f = vec![CHAT_SESSION_UPDATE];
        f.extend([1; 24]);
        var_int(&mut f, 294);
        f.extend([2; 294]);
        var_int(&mut f, 512);
        f.extend([3; 512]);
        assert!(matches!(filter(&f), Chat::Drop(_)));
        assert!(matches!(filter(&[42, 1, 2]), Chat::Untouched));
        let mut plain = vec![CHAT_COMMAND];
        string(&mut plain, "time set day");
        assert!(matches!(filter(&plain), Chat::Untouched));
    }
}
