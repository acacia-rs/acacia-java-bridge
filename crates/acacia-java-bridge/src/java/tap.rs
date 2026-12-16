//! Debug tap: `ACACIA_BRIDGE_FRAME_TAP=<file>` appends every outgoing play frame as `clientbound <name>#<n> <hex>` (at
//! most `PER_ID` per packet id), for `tools/jar-oracle.sh` and `tools/frame-audit.sh`. Unit tests record the frames
//! they build through the seam too.

use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    io::Write,
    sync::{Mutex, OnceLock},
};

const PER_ID: u32 = 40;

struct Tap {
    file: File,
    seen: HashMap<i32, u32>,
}

static TAP: OnceLock<Option<Mutex<Tap>>> = OnceLock::new();

fn tap() -> Option<&'static Mutex<Tap>> {
    TAP.get_or_init(|| {
        let path = std::env::var_os("ACACIA_BRIDGE_FRAME_TAP")?;
        let file = OpenOptions::new().create(true).append(true).open(path).ok()?;
        Some(Mutex::new(Tap { file, seen: HashMap::new() }))
    })
    .as_ref()
}

pub fn record(frame: &[u8]) {
    let Some(tap) = tap() else { return };
    let Some(id) = read_varint(frame) else { return };
    let mut tap = tap.lock().unwrap();
    let count = tap.seen.entry(id).or_default();
    *count += 1;
    let count = *count;
    if count > PER_ID {
        return;
    }
    let name = acacia_java_proto::ids::play::clientbound::name(id).unwrap_or("unknown");
    let hex: String = frame.iter().map(|b| format!("{b:02x}")).collect();
    let _ = writeln!(tap.file, "clientbound {name}#{count} {hex}");
}

/// A frame of a state other than play, labelled `<state>_<direction> <label>` for the oracle.
#[cfg(test)]
pub fn record_as(state: &str, label: &str, frame: &[u8]) {
    let Some(tap) = tap() else { return };
    let hex: String = frame.iter().map(|b| format!("{b:02x}")).collect();
    let _ = writeln!(tap.lock().unwrap().file, "{state} {label} {hex}");
}

fn read_varint(frame: &[u8]) -> Option<i32> {
    let mut value = 0u32;
    for (i, byte) in frame.iter().take(5).enumerate() {
        value |= u32::from(byte & 0x7f) << (7 * i);
        if byte & 0x80 == 0 {
            return Some(value as i32);
        }
    }
    None
}
