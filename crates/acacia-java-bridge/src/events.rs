//! JSON lines on stdout: the mod's only view of the bridge.

use serde_json::{Value, json};

pub fn listening(port: u16) {
    emit(json!({ "event": "listening", "port": port }));
}

/// Sign-in needs the user: open `url` and enter `code` within `expires_in` seconds.
pub fn device_code(url: &str, code: &str, expires_in: u64) {
    emit(json!({ "event": "device_code", "url": url, "code": code, "expires_in": expires_in }));
}

/// `name` is the account's gamertag.
pub fn signed_in(name: &str, xuid: &str) {
    emit(json!({ "event": "signed_in", "name": name, "xuid": xuid }));
}

pub fn error(message: &str) {
    emit(json!({ "event": "error", "message": message }));
}

fn emit(event: Value) {
    println!("{event}");
}
