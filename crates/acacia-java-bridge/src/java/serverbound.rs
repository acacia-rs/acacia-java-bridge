//! Fixes to serverbound frames before azalea decodes them (audit: docs/PROTOCOL_AUDIT.md).

use std::io::Cursor;

use azalea_buf::AzBufVar;

use super::signed_chat::{Chat, filter};

/// `play/serverbound` id of `player_action` in the 26.3 server's reports/packets.json.
const PLAYER_ACTION_ID: u32 = 41;
/// Vanilla's `CHANGE_DESTROY_DIRECTION` and `STAB`, which azalea's `Action` has no variant for.
const CHANGE_DESTROY_DIRECTION: u8 = 1;
const STAB: u8 = 8;

/// `play/serverbound` id of `move_vehicle`: vanilla ends it with an on-ground bool that azalea's struct lacks.
const MOVE_VEHICLE_ID: u32 = 34;

/// `play/serverbound` id of `set_creative_mode_slot`: the creative screen sends one per hotbar slot when it opens, and
/// azalea fails on an item with components (their values are length-prefixed there), which ended the session.
const SET_CREATIVE_SLOT_ID: u32 = 57;

/// The frame azalea should decode, or `None` for one to skip: azalea's numbering fixed, chat reduced to its text.
pub fn prepare(mut frame: Box<[u8]>) -> Option<Box<[u8]>> {
    if !keep(&mut frame) {
        return None;
    }
    if u32::azalea_read_var(&mut Cursor::new(&*frame)).ok() == Some(SET_CREATIVE_SLOT_ID) {
        tracing::debug!("creative slot frame dropped: the bridge has no creative item source");
        return None;
    }
    let frame = drop_vehicle_ground_flag(frame);
    match filter(&frame) {
        Chat::Untouched => Some(frame),
        Chat::Replace(plain) => Some(plain.into()),
        Chat::Drop(why) => {
            tracing::debug!(why, "serverbound chat frame dropped");
            None
        }
    }
}

/// azalea reads `MoveVehicle` as position and rotation and fails on the byte left over (audit: docs/PROTOCOL_AUDIT.md).
fn drop_vehicle_ground_flag(frame: Box<[u8]>) -> Box<[u8]> {
    if u32::azalea_read_var(&mut Cursor::new(&*frame)).ok() != Some(MOVE_VEHICLE_ID) {
        return frame;
    }
    frame[..frame.len() - 1].into()
}

/// Rewrites a `PlayerAction`'s action to azalea's numbering, which lacks vanilla's `CHANGE_DESTROY_DIRECTION` (1):
/// every later action sits one lower there. Returns false for the frame to drop, which azalea cannot represent.
pub fn keep(frame: &mut [u8]) -> bool {
    let mut c = Cursor::new(&*frame);
    if u32::azalea_read_var(&mut c).ok() != Some(PLAYER_ACTION_ID) {
        return true;
    }
    let at = c.position() as usize;
    match frame.get_mut(at) {
        Some(action) if matches!(*action, CHANGE_DESTROY_DIRECTION | STAB) => false,
        Some(action) => {
            *action = action.saturating_sub(1);
            true
        }
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use azalea_buf::AzBuf;
    use azalea_core::position::BlockPos;
    use azalea_protocol::{
        packets::game::{ServerboundGamePacket, s_player_action::Action},
        read::deserialize_packet,
    };

    use super::*;

    /// Vanilla 26.3 `ServerboundPlayerActionPacket` (javap): action VarInt, BlockPos, direction byte, sequence VarInt.
    fn vanilla_frame(action: u8) -> Vec<u8> {
        let mut buf = vec![PLAYER_ACTION_ID as u8, action];
        BlockPos::new(1, 2, 3).azalea_write(&mut buf).unwrap();
        buf.extend([1, 7]);
        buf
    }

    fn decode(action: u8) -> Option<Action> {
        let mut frame = vanilla_frame(action);
        keep(&mut frame).then(|| match deserialize_packet::<ServerboundGamePacket>(&mut Cursor::new(&frame[..])).unwrap() {
            ServerboundGamePacket::PlayerAction(p) => p.action,
            other => panic!("{other:?}"),
        })
    }

    #[test]
    fn vanilla_actions_decode_as_themselves() {
        // START_DESTROY_BLOCK, ABORT, STOP, DROP_ALL, DROP, RELEASE, SWAP
        let expected = [Action::StartDestroyBlock, Action::AbortDestroyBlock, Action::StopDestroyBlock, Action::DropAllItems, Action::DropItem, Action::ReleaseUseItem, Action::SwapItemWithOffhand];
        let wire = [0u8, 2, 3, 4, 5, 6, 7];
        for (wire, want) in wire.into_iter().zip(expected) {
            assert_eq!(decode(wire), Some(want), "wire action {wire}");
        }
    }

    #[test]
    fn actions_azalea_cannot_represent_are_dropped() {
        assert_eq!(decode(CHANGE_DESTROY_DIRECTION), None);
        assert_eq!(decode(STAB), None);
    }

    /// Vanilla 26.3 `ServerboundMoveVehiclePacket` (javap): Vec3 doubles, yRot and xRot floats, on-ground bool.
    #[test]
    fn move_vehicle_loses_its_ground_flag() {
        let mut frame = vec![MOVE_VEHICLE_ID as u8];
        for d in [1.5f64, 64.0, -2.25] {
            frame.extend(d.to_be_bytes());
        }
        for f in [90.0f32, 0.0] {
            frame.extend(f.to_be_bytes());
        }
        frame.push(1);
        let frame = prepare(frame.into()).unwrap();
        match deserialize_packet::<ServerboundGamePacket>(&mut Cursor::new(&frame[..])).unwrap() {
            ServerboundGamePacket::MoveVehicle(p) => assert_eq!((p.pos.x, p.pos.y, p.pos.z, p.look_direction.y_rot()), (1.5, 64.0, -2.25, 90.0)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn other_packets_pass_untouched() {
        let mut frame = vec![42, 1, 2, 3];
        assert!(keep(&mut frame));
        assert_eq!(frame, [42, 1, 2, 3]);
    }

    #[test]
    fn creative_slot_frames_are_skipped() {
        let stew = [57, 0, 37, 1, 212, 11, 1, 0, 55, 3, 1, 15, 100];
        assert!(prepare(stew.to_vec().into()).is_none());
    }
}
