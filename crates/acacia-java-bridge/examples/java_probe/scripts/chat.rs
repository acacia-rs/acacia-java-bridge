//! Chat scenarios: command output keys and plain text that merely looks like a key.

use super::{Script, Step};

/// Command replies (give, gamemode, tp), a tellraw that only looks like a key, a translated tellraw and a `/say`.
pub const CHAT: Script = &[
    (3, Step::Command("give @s diamond 3")),
    (4, Step::Command("gamemode creative")),
    (5, Step::Command("tp @s 0 -60 0")),
    (6, Step::Command("tellraw @s {\"rawtext\":[{\"text\":\"commands.give.successRecipient\"}]}")),
    (
        7,
        Step::Command(
            "tellraw @s {\"rawtext\":[{\"translate\":\"commands.give.successRecipient\",\"with\":{\"rawtext\":[{\"text\":\"Bridge\"}]}}]}",
        ),
    ),
    (8, Step::Command("say item.name")),
];
