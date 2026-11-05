//! Filled maps: the pictures acacia keeps (`state.maps`, by Bedrock `map_uuid`) for the maps in the player's
//! inventory, as Java `MapItemData`. Java maps are palette indexed (`palette.rs`) and named by a small id, here the
//! low 31 bits of Bedrock's. The packet is written by hand: azalea's decoration enum stops at `red_x`.
//! Pictures are resent after a `Respawn` (a new Java level holds no map data) and whenever acacia's changes.

mod palette;

use std::{collections::HashMap, io, sync::Arc};

use acacia_bot::{
    Bot,
    proto::types::MapDecorationType as Bedrock,
    state::{MAP_SIZE, MapImage},
};
use azalea_buf::AzBufVar;

use crate::java::io::Outgoing;

/// `play/clientbound` id of `minecraft:map_item_data` in the 26.3 server's reports/packets.json.
const MAP_ITEM_DATA_ID: u32 = 52;

/// The Java map id for a Bedrock map: its low 31 bits (Bedrock's are sequential, Java's id is a VarInt).
pub fn java_id(bedrock: i64) -> i32 {
    (bedrock & 0x7FFF_FFFF) as i32
}

#[derive(Default)]
pub struct MapSync {
    sent: HashMap<i64, Arc<MapImage>>,
}

impl MapSync {
    pub fn poll(&mut self, bot: &Bot) -> Vec<Outgoing> {
        let state = bot.state();
        let held = state.inventory.iter().map(|(_, _, s)| s).chain([state.inventory.cursor()]).filter_map(|s| s.map_id());
        let mut out = Vec::new();
        for id in held {
            let Some(image) = state.maps.get(id) else { continue };
            if self.sent.get(&id).is_some_and(|sent| Arc::ptr_eq(sent, image)) {
                continue;
            }
            self.sent.insert(id, image.clone());
            out.extend(item_data_frame(id, image).map(Outgoing::Frame));
        }
        out
    }
}

/// Vanilla's `ClientboundMapItemDataPacket` (javap 26.3): map id VarInt, scale byte, locked bool, optional
/// decoration list, optional patch (four unsigned bytes, VarInt-prefixed colours; a lone zero byte for none).
fn item_data_frame(bedrock_id: i64, image: &MapImage) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    MAP_ITEM_DATA_ID.azalea_write_var(&mut buf)?;
    (java_id(bedrock_id) as u32).azalea_write_var(&mut buf)?;
    buf.extend([0, 0]);
    let markers: Vec<_> = image.markers.iter().filter_map(|m| Some((decoration(m.kind)?, m))).collect();
    buf.push(1);
    (markers.len() as u32).azalea_write_var(&mut buf)?;
    for (kind, m) in markers {
        kind.azalea_write_var(&mut buf)?;
        buf.extend([m.offset[0] as u8, m.offset[1] as u8, m.rotation & 15, 0]);
    }
    buf.extend([MAP_SIZE as u8, MAP_SIZE as u8, 0, 0]);
    let colours = palette::quantize(&image.rgba);
    (colours.len() as u32).azalea_write_var(&mut buf)?;
    buf.extend(colours);
    Ok(buf)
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
        let frame = item_data_frame(5, &image(vec![marker])).unwrap();
        assert_eq!(frame[..9], [52, 5, 0, 0, 1, 1, 0, 246, 20]);
        assert_eq!(frame[9..14], [1, 0, 128, 128, 0]);
        assert_eq!(frame[14], 0, "start y");
        assert_eq!(frame[15..18], [0x80, 0x80, 1], "VarInt 16384");
        assert_eq!(frame.len(), 18 + MAP_SIZE * MAP_SIZE);
    }

    #[test]
    fn every_bedrock_decoration_maps_into_the_java_registry() {
        for kind in [Bedrock::MarkerWhite, Bedrock::TriangleRed, Bedrock::Mansion, Bedrock::Monument2, Bedrock::VillageTaiga] {
            assert!(decoration(kind).is_some_and(|id| id < 40), "{kind:?}");
        }
        assert_eq!(decoration(Bedrock::NoDraw), None);
    }
}
