//! JSON lines on stdout: the mod's only view of the bridge.

use serde_json::{Value, json};

pub fn listening(port: u16) {
    emit(json!({ "event": "listening", "port": port }));
}

pub fn error(message: &str) {
    emit(json!({ "event": "error", "message": message }));
}

fn emit(event: Value) {
    println!("{event}");
}
