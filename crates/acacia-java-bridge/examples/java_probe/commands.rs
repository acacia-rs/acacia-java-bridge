//! `ClientboundCommands` read back from javap's layout of vanilla 26.3, independent of the bridge's writer, and the
//! `ChatCommandSigned` frame a client with a profile key sends.

const COMMANDS: u32 = 16;
const CHAT_COMMAND_SIGNED: u8 = 8;

struct R<'a>(&'a [u8]);

impl R<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn var(&mut self) -> Option<u32> {
        let mut v = 0u32;
        for shift in (0..35).step_by(7) {
            let b = self.take(1)?[0];
            v |= u32::from(b & 0x7F) << shift;
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }

    fn text(&mut self) -> Option<String> {
        let n = self.var()? as usize;
        Some(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

struct Node {
    flags: u8,
    children: Vec<usize>,
    text: String,
    parser: Option<u32>,
}

/// A one-line summary for the commands frame (`None` for any other), with the check results on it.
pub fn tree_frame(id: u32, frame: &[u8]) -> Option<String> {
    if id != COMMANDS {
        return None;
    }
    Some(summary(frame).unwrap_or_else(|| "BAD command tree: does not parse".into()))
}

fn parse(frame: &[u8]) -> Option<Vec<Node>> {
    let mut r = R(frame);
    r.var()?;
    let mut nodes = Vec::new();
    for _ in 0..r.var()? {
        let flags = r.take(1)?[0];
        let children = (0..r.var()?).map(|_| r.var().map(|c| c as usize)).collect::<Option<_>>()?;
        if flags & 8 != 0 {
            r.var()?;
        }
        let text = if flags & 3 != 0 { r.text()? } else { String::new() };
        let parser = if flags & 3 == 2 {
            let id = r.var()?;
            match id {
                1 | 3 | 5 | 6 => r.take(1)?,
                _ => &[],
            };
            Some(id)
        } else {
            None
        };
        nodes.push(Node { flags, children, text, parser });
    }
    let root = r.var()? as usize;
    (r.0.is_empty() && root == 0 && nodes.iter().all(|n| n.children.iter().all(|&c| c < nodes.len()))).then_some(nodes)
}

fn summary(frame: &[u8]) -> Option<String> {
    let nodes = parse(frame)?;
    let at = |path: &[&str]| path.iter().try_fold(0, |at, name| nodes[at].children.iter().copied().find(|&c| nodes[c].text == *name));
    let say = at(&["say", "message"]).map_or("missing".to_owned(), |n| format!("parser {:?} executable {}", nodes[n].parser, nodes[n].flags & 4 != 0));
    let modes = at(&["gamemode"]).map_or(0, |n| nodes[n].children.len());
    Some(format!("command tree: {} nodes, {} commands, say/message {say}, gamemode children {modes}", nodes.len(), nodes[0].children.len()))
}

/// `ServerboundChatCommandSignedPacket`: command, instant, salt, argument signatures (name, 256 bytes), last seen.
pub fn signed_frame(command: &str, signatures: u32) -> Vec<u8> {
    let mut out = vec![CHAT_COMMAND_SIGNED, command.len() as u8];
    out.extend(command.as_bytes());
    out.extend(1_700_000_000_000u64.to_be_bytes());
    out.extend(0x5EED_u64.to_be_bytes());
    out.push(signatures as u8);
    for _ in 0..signatures {
        out.extend([7, b'm', b'e', b's', b's', b'a', b'g', b'e']);
        out.extend([0xAB; 256]);
    }
    out.extend([0, 0, 0, 0, 0]);
    out
}
