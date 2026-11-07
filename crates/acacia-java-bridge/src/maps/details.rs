//! What acacia's `MapImage` leaves out of Bedrock's `MapItemData`: the map's scale and locked flag and each
//! decoration's label (banner and named markers). Read from the raw packets, which outlive Java levels.

use std::collections::HashMap;

use acacia_bot::proto::{Packet, RawPacket, packets::ClientboundMapItemData};

pub const PACKET: u32 = ClientboundMapItemData::ID;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail {
    /// Java's scale byte, 0 (1:1) to 4.
    pub scale: u8,
    pub locked: bool,
    /// By decoration index, as acacia lists the markers.
    pub labels: Vec<String>,
    /// Bumped on every packet, so a change that leaves the picture alone (a renamed marker) is still resent.
    pub revision: u64,
}

#[derive(Default)]
pub struct Details(HashMap<i64, Detail>);

impl Details {
    pub fn observe(&mut self, packet: &RawPacket) {
        if packet.id != PACKET {
            return;
        }
        if let Ok(p) = packet.decode::<ClientboundMapItemData>() {
            tracing::trace!(target: "maps", map = p.map_id, picture = p.pixels.is_some(), "map packet");
            self.apply(&p);
        }
    }

    fn apply(&mut self, p: &ClientboundMapItemData) {
        let old = self.0.entry(p.map_id).or_default();
        let mut detail = old.clone();
        if let Some(scale) = p.scale {
            detail.scale = scale.clamp(0, 4) as u8;
        }
        detail.locked = p.locked;
        if let Some(decorations) = &p.decorations {
            detail.labels = decorations.iter().map(|d| d.label.clone()).collect();
        }
        // BDS repeats the packet every few ticks while the map is held: only a change is a new revision
        if detail != *old {
            tracing::debug!(target: "maps", map = p.map_id, ?detail, decorations = ?p.decorations.iter().flatten().map(|d| (&d.r#type, &d.label, d.color_abgr)).collect::<Vec<_>>(), "map details");
            detail.revision = old.revision + 1;
            *old = detail;
        }
    }

    pub fn get(&self, map_id: i64) -> Detail {
        self.0.get(&map_id).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use acacia_bot::proto::types::{MapDecoration, MapDecorationType, Vec3i};

    use super::*;

    fn packet(scale: Option<i8>, labels: &[&str]) -> ClientboundMapItemData {
        let marker = |label: &&str| MapDecoration { r#type: MapDecorationType::MarkerWhite, rotation: 0, x: 0, y: 0, label: (*label).into(), color_abgr: -1 };
        ClientboundMapItemData {
            map_id: 5,
            dimension: 0,
            locked: false,
            origin: Vec3i { x: 0, y: 0, z: 0 },
            included_in: None,
            scale,
            tracked_objects: None,
            decorations: Some(labels.iter().map(marker).collect()),
            width: None,
            height: None,
            x_offset: None,
            y_offset: None,
            pixels: None,
        }
    }

    #[test]
    fn only_a_change_is_a_new_revision() {
        let mut details = Details::default();
        details.apply(&packet(Some(2), &["Home"]));
        let first = details.get(5);
        assert_eq!((first.scale, first.labels.clone()), (2, vec!["Home".to_owned()]));
        for _ in 0..5 {
            details.apply(&packet(None, &["Home"]));
        }
        assert_eq!(details.get(5).revision, first.revision, "BDS repeats the packet while the map is held");
        details.apply(&packet(None, &["Office"]));
        assert_eq!(details.get(5).revision, first.revision + 1);
    }
}
