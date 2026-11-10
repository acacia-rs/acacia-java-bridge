//! Commands: the tree the bridge sends (`command tree:` line), a signed and a plain command, and replies to bad ones.

use super::{Script, Step};

pub const CMDS: Script = &[
    (3, Step::Signed("say signedprobe", 1)),
    (4, Step::Command("gamemode creative")),
    (5, Step::Command("gamemode notamode")),
    (6, Step::Command("foobar")),
    (7, Step::Command("time set")),
    (8, Step::Command("tp @s notacoordinate")),
];
