//! `PlayerInfoUpdate` and `PlayerPosition` written the way vanilla 26.3 reads them, because azalea's writers are
//! wrong for options the bridge does not use today (docs/PROTOCOL_AUDIT.md, "Latent"): its `PlayerInfoUpdate`
//! write skips `update_list_order` and `update_hat`, and `RelativeMovements` goes out least-significant byte first
//! where vanilla's `Relative.SET_STREAM_CODEC` is a big-endian int.

use std::io;

use azalea_buf::{AzBuf, AzBufVar};
use azalea_protocol::{
    common::movements::RelativeMovements,
    packets::game::{
        c_player_info_update::{
            ActionEnumSet, AddPlayerAction, ClientboundPlayerInfoUpdate, InitializeChatAction, PlayerInfoEntry, UpdateDisplayNameAction,
        },
        c_player_position::ClientboundPlayerPosition,
    },
};

/// `Relative`'s constants in declaration order; the wire is an int with bit `ordinal` set for each member.
pub fn relative_mask(r: &RelativeMovements) -> u32 {
    let members = [r.x, r.y, r.z, r.y_rot, r.x_rot, r.delta_x, r.delta_y, r.delta_z, r.rotate_delta];
    members.iter().enumerate().fold(0, |mask, (ordinal, &on)| mask | u32::from(on) << ordinal)
}

pub fn player_position_frame(id: u32, p: &ClientboundPlayerPosition) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    id.azalea_write_var(&mut buf)?;
    p.id.azalea_write_var(&mut buf)?;
    p.change.azalea_write(&mut buf)?;
    buf.extend(relative_mask(&p.relative).to_be_bytes());
    Ok(buf)
}

/// `Action` constants in declaration order: bit `ordinal` of the one-byte `EnumSet` (`writeFixedBitSet(8)`).
fn action_byte(a: &ActionEnumSet) -> u8 {
    let members = [
        a.add_player,
        a.initialize_chat,
        a.update_game_mode,
        a.update_listed,
        a.update_latency,
        a.update_display_name,
        a.update_list_order,
        a.update_hat,
    ];
    members.iter().enumerate().fold(0, |byte, (ordinal, &on)| byte | u8::from(on) << ordinal)
}

pub fn player_info_update_frame(id: u32, p: &ClientboundPlayerInfoUpdate) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    id.azalea_write_var(&mut buf)?;
    buf.push(action_byte(&p.actions));
    (p.entries.len() as u32).azalea_write_var(&mut buf)?;
    for entry in &p.entries {
        entry_actions(&mut buf, &p.actions, entry)?;
    }
    Ok(buf)
}

/// One entry: the UUID, then each selected action's value in `Action` order.
fn entry_actions(buf: &mut Vec<u8>, actions: &ActionEnumSet, e: &PlayerInfoEntry) -> io::Result<()> {
    e.profile.uuid.azalea_write(buf)?;
    if actions.add_player {
        AddPlayerAction { name: e.profile.name.clone(), properties: (*e.profile.properties).clone() }.azalea_write(buf)?;
    }
    if actions.initialize_chat {
        InitializeChatAction { chat_session: e.chat_session.clone() }.azalea_write(buf)?;
    }
    if actions.update_game_mode {
        u32::from(e.game_mode.to_id()).azalea_write_var(buf)?;
    }
    if actions.update_listed {
        e.listed.azalea_write(buf)?;
    }
    if actions.update_latency {
        e.latency.azalea_write_var(buf)?;
    }
    if actions.update_display_name {
        UpdateDisplayNameAction { display_name: e.display_name.clone() }.azalea_write(buf)?;
    }
    if actions.update_list_order {
        e.list_order.azalea_write_var(buf)?;
    }
    if actions.update_hat {
        e.update_hat.azalea_write(buf)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use azalea_auth::game_profile::GameProfile;
    use azalea_core::{game_type::GameMode, position::Vec3};
    use azalea_entity::LookDirection;
    use azalea_protocol::common::movements::PositionMoveRotation;
    use uuid::Uuid;

    use super::*;
    use crate::wire::Reader;

    const ID: u32 = 0x3F;

    fn all_actions() -> ActionEnumSet {
        ActionEnumSet {
            add_player: true,
            initialize_chat: true,
            update_game_mode: true,
            update_listed: true,
            update_latency: true,
            update_display_name: true,
            update_list_order: true,
            update_hat: true,
        }
    }

    fn entry() -> PlayerInfoEntry {
        PlayerInfoEntry {
            profile: GameProfile::new(Uuid::from_u128(0x0123_4567_89AB_CDEF_0011_2233_4455_6677), "Bob".into()),
            chat_session: None,
            game_mode: GameMode::Creative,
            listed: true,
            latency: 150,
            display_name: None,
            list_order: -2,
            update_hat: true,
        }
    }

    /// Reads `Action`'s eight codecs in order (javap of `ClientboundPlayerInfoUpdatePacket$Action`): name string(16) and
    /// a property list, nullable chat session, VarInt game mode, bool listed, VarInt latency, nullable component,
    /// VarInt list order, bool hat.
    #[test]
    fn every_action_is_written_in_vanilla_order() {
        let packet = ClientboundPlayerInfoUpdate { actions: all_actions(), entries: vec![entry()] };
        let frame = player_info_update_frame(ID, &packet).unwrap();
        let mut r = Reader::new(&frame);
        assert_eq!((r.var_int().unwrap(), r.u8().unwrap(), r.var_int().unwrap()), (ID, 0xFF, 1));
        assert_eq!(r.take(16).unwrap(), 0x0123_4567_89AB_CDEF_0011_2233_4455_6677u128.to_be_bytes());
        assert_eq!((r.string(16).unwrap(), r.var_int().unwrap()), ("Bob", 0), "name, no properties");
        assert!(!r.bool().unwrap(), "no chat session");
        assert_eq!(r.var_int().unwrap(), 1, "creative");
        assert!(r.bool().unwrap(), "listed");
        assert_eq!(r.var_int().unwrap(), 150);
        assert!(!r.bool().unwrap(), "no display name");
        assert_eq!(r.var_int().unwrap(), (-2i32) as u32, "list order, a negative VarInt");
        assert!(r.bool().unwrap(), "hat");
        assert!(r.is_empty());
    }

    #[test]
    fn what_the_bridge_sends_is_unchanged_from_azalea() {
        let actions = ActionEnumSet {
            add_player: true,
            update_listed: true,
            initialize_chat: false,
            update_game_mode: false,
            update_latency: false,
            update_display_name: false,
            update_list_order: false,
            update_hat: false,
        };
        let packet = ClientboundPlayerInfoUpdate { actions, entries: vec![entry()] };
        let mine = player_info_update_frame(ID, &packet).unwrap();
        let mut azalea = Vec::new();
        ID.azalea_write_var(&mut azalea).unwrap();
        packet.azalea_write(&mut azalea).unwrap();
        assert_eq!(mine, azalea);
    }

    #[test]
    fn azalea_drops_the_two_actions_this_writer_adds() {
        let packet = ClientboundPlayerInfoUpdate { actions: all_actions(), entries: vec![entry()] };
        let mut azalea = Vec::new();
        packet.azalea_write(&mut azalea).unwrap();
        let mine = player_info_update_frame(ID, &packet).unwrap();
        assert!(azalea.len() < mine.len() - 1, "azalea writes no list order and no hat");
        // azalea's own reader accepts the vanilla layout
        let back = ClientboundPlayerInfoUpdate::azalea_read(&mut Cursor::new(&mine[1..])).unwrap();
        assert_eq!((back.entries[0].list_order, back.entries[0].update_hat), (-2, true));
    }

    #[test]
    fn relative_flags_are_a_big_endian_int_by_ordinal() {
        let one = |f: fn(&mut RelativeMovements)| {
            let mut r = RelativeMovements::default();
            f(&mut r);
            relative_mask(&r)
        };
        assert_eq!(one(|r| r.x = true), 1);
        assert_eq!(one(|r| r.y_rot = true), 8);
        assert_eq!(one(|r| r.delta_z = true), 128);
        assert_eq!(one(|r| r.rotate_delta = true), 256);
        assert_eq!(relative_mask(&RelativeMovements::all_relative()), 0x1FF);
    }

    #[test]
    fn player_position_ends_in_the_big_endian_mask() {
        let mut relative = RelativeMovements::default();
        relative.x = true;
        relative.rotate_delta = true;
        let packet = ClientboundPlayerPosition {
            id: 9,
            change: PositionMoveRotation { pos: Vec3::new(1.0, 2.0, 3.0), delta: Vec3::ZERO, look_direction: LookDirection::new(90.0, -10.0) },
            relative,
        };
        let frame = player_position_frame(ID, &packet).unwrap();
        let mut change = Vec::new();
        packet.change.azalea_write(&mut change).unwrap();
        assert_eq!(change.len(), 6 * 8 + 2 * 4, "two Vec3 and two floats");
        assert_eq!(frame[..2], [ID as u8, 9]);
        assert_eq!(frame[2..], [&change[..], &[0, 0, 1, 1]].concat(), "then 0x101");
        let mut azalea = Vec::new();
        packet.azalea_write(&mut azalea).unwrap();
        assert_eq!(azalea[azalea.len() - 4..], [1, 1, 0, 0], "azalea's own write is little-endian");
    }

    #[test]
    fn all_absolute_is_zero_either_way() {
        assert_eq!(relative_mask(&RelativeMovements::all_absolute()), 0);
    }
}
