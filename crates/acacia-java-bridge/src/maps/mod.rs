//! Filled maps: the pictures acacia keeps (`state.maps`, by Bedrock `map_uuid`) for the maps in the player's
//! inventory, as Java `MapItemData`. Java maps are palette indexed (`palette.rs`) and named by a small id, here the
//! low 31 bits of Bedrock's. The packet is written by hand: azalea's decoration enum stops at `red_x`.
//! Pictures are resent after a `Respawn` (a new Java level holds no map data) and whenever acacia's changes.

mod details;
mod palette;

use std::{
    collections::{BTreeSet, HashMap},
    io,
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};

use acacia_bot::{
    Bot,
    proto::{packets::MapInfoRequest, types::MapDecorationType as Bedrock},
    state::{MAP_SIZE, MapImage},
};
use acacia_java_proto::Wire;
use azalea_buf::AzBufVar;

use crate::{chat, java::io::Outgoing, text};

pub use self::details::{Details, PACKET as DETAIL_PACKET};
use self::details::Detail;

/// `play/clientbound` id of `minecraft:map_item_data` in the 26.3 server's reports/packets.json.
const MAP_ITEM_DATA_ID: u32 = 52;

/// The Java map id for a Bedrock map: its low 31 bits (Bedrock's are sequential, Java's id is a VarInt).
pub fn java_id(bedrock: i64) -> i32 {
    (bedrock & 0x7FFF_FFFF) as i32
}

/// The picture and the details last sent for a map.
type SentMap = (Arc<MapImage>, u64);

/// How long a `MapInfoRequest` goes unanswered before it is sent again.
const ASK_AGAIN: Duration = Duration::from_secs(5);

/// Test hook: ask for every map once, even one BDS already sent (BDS sends them unasked, so the ask path never runs).
static TEST_ASK_ALL: LazyLock<bool> = LazyLock::new(|| std::env::var_os("JAVA_BRIDGE_TEST_ASK_MAPS").is_some());

#[derive(Default)]
pub struct MapSync {
    sent: HashMap<i64, SentMap>,
    asked: HashMap<i64, Instant>,
}

impl MapSync {
    /// Pictures for the maps in the player's inventory and `shown`, the ones in frames and other entities' hands. BDS
    /// sends a held map unasked; any other the client has to ask for (`MapInfoRequest`), as the Bedrock client does.
    pub fn poll(&mut self, bot: &Bot, details: &Details, shown: impl IntoIterator<Item = i64>) -> Vec<Outgoing> {
        let state = bot.state();
        let held = state.inventory.iter().map(|(_, _, s)| s).chain([state.inventory.cursor()]).filter_map(|s| s.map_id());
        let wanted: BTreeSet<i64> = held.chain(shown).collect();
        let mut out = Vec::new();
        for id in wanted {
            if *TEST_ASK_ALL && !self.asked.contains_key(&id) {
                self.ask(bot, id);
            }
            let Some(image) = state.maps.get(id) else {
                self.ask(bot, id);
                continue;
            };
            let detail = details.get(id);
            if self.sent.get(&id).is_some_and(|(sent, revision)| Arc::ptr_eq(sent, image) && *revision == detail.revision) {
                continue;
            }
            self.sent.insert(id, (image.clone(), detail.revision));
            tracing::debug!(target: "maps", map = id, markers = ?image.markers.iter().map(|m| (decoration(m.kind), m.offset)).collect::<Vec<_>>(), "map frame sent");
            out.extend(item_data_frame(id, image, &detail).map(Outgoing::Frame));
        }
        out
    }

    fn ask(&mut self, bot: &Bot, id: i64) {
        if self.asked.get(&id).is_some_and(|at| at.elapsed() < ASK_AGAIN) {
            return;
        }
        self.asked.insert(id, Instant::now());
        tracing::debug!(target: "maps", id, "asking for a map");
        if let Some(b) = bot.bedrock() {
            b.client().send(&MapInfoRequest { map_id: id, client_pixels: Vec::new() });
        }
    }
}

/// Vanilla's `ClientboundMapItemDataPacket` (javap 26.3): map id VarInt, scale byte, locked bool, optional
/// decoration list (type, x, y, rotation, optional name component), optional patch (four unsigned bytes,
/// VarInt-prefixed colours; a lone zero byte for none).
fn item_data_frame(bedrock_id: i64, image: &MapImage, detail: &Detail) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    MAP_ITEM_DATA_ID.azalea_write_var(&mut buf)?;
    (java_id(bedrock_id) as u32).azalea_write_var(&mut buf)?;
    buf.extend([detail.scale, u8::from(detail.locked)]);
    let markers: Vec<_> =
        image.markers.iter().enumerate().filter_map(|(i, m)| Some((decoration(m.kind)?, m, detail.labels.get(i).filter(|l| !l.is_empty())))).collect();
    buf.push(1);
    (markers.len() as u32).azalea_write_var(&mut buf)?;
    for (kind, m, label) in markers {
        kind.azalea_write_var(&mut buf)?;
        buf.extend([m.offset[0] as u8, m.offset[1] as u8, m.rotation & 15]);
        match label {
            Some(label) => {
                buf.push(1);
                chat::coloured(label).write(&mut buf);
            }
            None => buf.push(0),
        }
    }
    buf.extend([MAP_SIZE as u8, MAP_SIZE as u8, 0, 0]);
    let colours = palette::quantize(&image.rgba);
    (colours.len() as u32).azalea_write_var(&mut buf)?;
    buf.extend(colours);
    Ok(text::patch(buf))
}

/// Bedrock's decoration types → Java's `map_decoration_type` registry ids (reports/registries.json); the `…2` set of
/// Bedrock types repeats the first. Types Java has no picture for are left out.
fn decoration(kind: Bedrock) -> Option<u32> {
    use Bedrock::*;
    Some(match kind {
        MarkerWhite | MarkerWhite2 => 0,
        MarkerGreen | MarkerGreen2 => 1,
        MarkerRed | MarkerRed2 | MarkerSign | MarkerSign2 => 2,
        MarkerBlue | MarkerBlue2 => 3,
        CrossWhite | CrossWhite2 => 4,
        TriangleRed | TriangleRed2 | TriangleGreen | TriangleGreen2 => 5,
        SquareWhite | SquareWhite2 => 6,
        SmallSquareWhite | SmallSquareWhite2 => 7,
        Mansion | Mansion2 => 8,
        Monument | Monument2 => 9,
        MarkerOrange | MarkerOrange2 => 11,
        MarkerYellow | MarkerYellow2 => 14,
        MarkerPink | MarkerPink2 => 16,
        MarkerTeal | MarkerTeal2 => 19,
        VillageDesert | VillageDesert2 => 27,
        VillagePlains | VillagePlains2 => 28,
        VillageSavanna | VillageSavanna2 => 29,
        VillageSnowy | VillageSnowy2 => 30,
        VillageTaiga | VillageTaiga2 => 31,
        JungleTemple | JungleTemple2 => 32,
        WitchHut | WitchHut2 => 33,
        NoDraw | NoDraw2 | Unknown(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use acacia_bot::state::MapMarker;

    use super::*;

    fn image(markers: Vec<MapMarker>) -> MapImage {
        MapImage { rgba: vec![0; MAP_SIZE * MAP_SIZE * 4], markers }
    }

    #[test]
    fn java_ids_are_small_and_stable() {
        assert_eq!(java_id(7), 7);
        assert_eq!(java_id(-4_294_967_295), 1);
        assert!(java_id(i64::MIN) >= 0);
    }

    #[test]
    fn frame_layout_is_vanillas() {
        let marker = MapMarker { offset: [-10, 20], rotation: 17, kind: Bedrock::MarkerWhite };
        let frame = item_data_frame(5, &image(vec![marker]), &Detail::default()).unwrap();
        assert_eq!(frame[..9], [52, 5, 0, 0, 1, 1, 0, 246, 20]);
        assert_eq!(frame[9..14], [1, 0, 128, 128, 0]);
        assert_eq!(frame[14], 0, "start y");
        assert_eq!(frame[15..18], [0x80, 0x80, 1], "VarInt 16384");
        assert_eq!(frame.len(), 18 + MAP_SIZE * MAP_SIZE);
    }

    #[test]
    fn scale_lock_and_labels_are_written() {
        let markers = vec![
            MapMarker { offset: [0, 0], rotation: 0, kind: Bedrock::NoDraw },
            MapMarker { offset: [1, 2], rotation: 0, kind: Bedrock::MarkerWhite },
            MapMarker { offset: [3, 4], rotation: 0, kind: Bedrock::MarkerGreen },
        ];
        let detail = Detail { scale: 3, locked: true, labels: vec!["x".into(), "Home".into(), String::new()], revision: 1 };
        let frame = item_data_frame(5, &image(markers), &detail).unwrap();
        assert_eq!(frame[..6], [52, 5, 3, 1, 1, 2], "scale, locked, present, two drawn markers (the NoDraw one is dropped)");
        assert_eq!(frame[6..10], [0, 1, 2, 0], "type, x, y, rotation of the named marker");
        assert_eq!(frame[10], 1, "a name follows");
        assert!(frame.windows(4).any(|w| w == b"Home"), "the label is in the component");
    }

    #[test]
    fn every_bedrock_decoration_maps_into_the_java_registry() {
        for kind in [Bedrock::MarkerWhite, Bedrock::TriangleRed, Bedrock::Mansion, Bedrock::Monument2, Bedrock::VillageTaiga] {
            assert!(decoration(kind).is_some_and(|id| id < 40), "{kind:?}");
        }
        assert_eq!(decoration(Bedrock::NoDraw), None);
    }
}
