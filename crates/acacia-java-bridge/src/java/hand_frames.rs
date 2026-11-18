//! `PlayerInfoUpdate` written the way vanilla 26.3 reads it, because azalea's writer is wrong for options the bridge
//! does not use today (docs/PROTOCOL_AUDIT.md, "Latent"): it skips `update_list_order` and `update_hat`.
//! acacia-java-proto's `server::play::entities::player_info` covers this on the entities branch; not ported here.

use std::io;

use azalea_buf::{AzBuf, AzBufVar};
use azalea_protocol::packets::game::c_player_info_update::{
    ActionEnumSet, AddPlayerAction, ClientboundPlayerInfoUpdate, InitializeChatAction, PlayerInfoEntry, UpdateDisplayNameAction,
};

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
    use azalea_core::game_type::GameMode;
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
}
