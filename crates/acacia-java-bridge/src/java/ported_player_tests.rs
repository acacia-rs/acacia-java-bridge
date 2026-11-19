//! The tab list packets against what the bridge sent before: azalea's frame for the two actions it uses (add player,
//! update listed), and vanilla's layout of all eight, which azalea's writer did not follow (the hand-written frame
//! this replaces pinned the same bytes).

use acacia_java_proto::server::{
    login::ProfileProperty,
    play::entities::player_info::{
        ADD_PLAYER, INITIALIZE_CHAT, PlayerInfoEntry, PlayerInfoRemove, PlayerInfoUpdate, UPDATE_DISPLAY_NAME, UPDATE_GAME_MODE, UPDATE_HAT,
        UPDATE_LATENCY, UPDATE_LIST_ORDER, UPDATE_LISTED,
    },
};
use azalea_auth::game_profile::{GameProfile, GameProfileProperties, ProfilePropertyValue};
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_player_info_remove::ClientboundPlayerInfoRemove,
    c_player_info_update::{ActionEnumSet, ClientboundPlayerInfoUpdate, PlayerInfoEntry as AzaleaEntry},
};
use uuid::Uuid;

use super::ported_entity_tests::{azalea, frame};
use crate::wire::Reader;

const UUID: u128 = 0x0123_4567_89AB_CDEF_0011_2233_4455_6677;

fn azalea_entry(name: &str, textures: Option<&str>) -> AzaleaEntry {
    let mut profile = GameProfile::new(Uuid::from_u128(UUID), name.into());
    if let Some(value) = textures {
        let property = ProfilePropertyValue { value: value.into(), signature: None };
        profile.properties = std::sync::Arc::new(GameProfileProperties { map: [("textures".to_owned(), property)].into_iter().collect() });
    }
    AzaleaEntry { profile, listed: true, ..AzaleaEntry::default() }
}

fn wire_entry(name: &str, textures: Option<&str>) -> PlayerInfoEntry {
    let properties = textures.map(|v| ProfileProperty { name: "textures".into(), value: v.into(), signature: None }).into_iter().collect();
    PlayerInfoEntry { uuid: UUID, name: name.into(), properties, listed: true, ..PlayerInfoEntry::default() }
}

#[test]
fn the_player_list_is_unchanged() {
    let actions = ActionEnumSet {
        add_player: true,
        initialize_chat: false,
        update_game_mode: false,
        update_listed: true,
        update_latency: false,
        update_display_name: false,
        update_list_order: false,
        update_hat: false,
    };
    for textures in [None, Some("eyJ0ZXh0dXJlcyI6e319")] {
        let old = azalea(ClientboundGamePacket::PlayerInfoUpdate(ClientboundPlayerInfoUpdate { actions: actions.clone(), entries: vec![azalea_entry("Bob", textures)] }));
        let new = PlayerInfoUpdate { actions: ADD_PLAYER | UPDATE_LISTED, entries: vec![wire_entry("Bob", textures)] };
        assert_eq!(frame(new), old);
    }
    let uuids = vec![Uuid::from_u128(1), Uuid::from_u128(u128::MAX)];
    let old = azalea(ClientboundGamePacket::PlayerInfoRemove(ClientboundPlayerInfoRemove { profile_ids: uuids.clone() }));
    assert_eq!(frame(PlayerInfoRemove { uuids: uuids.iter().map(Uuid::as_u128).collect() }), old);
}

/// Reads `Action`'s eight codecs in order (javap of `ClientboundPlayerInfoUpdatePacket$Action`): name string(16) and a
/// property list, nullable chat session, VarInt game mode, bool listed, VarInt latency, nullable component, VarInt list
/// order, bool hat.
#[test]
fn every_action_is_written_in_vanilla_order() {
    let all = ADD_PLAYER | INITIALIZE_CHAT | UPDATE_GAME_MODE | UPDATE_LISTED | UPDATE_LATENCY | UPDATE_DISPLAY_NAME | UPDATE_LIST_ORDER | UPDATE_HAT;
    let entry = PlayerInfoEntry { game_mode: acacia_java_proto::types::GameMode::Creative, latency: 150, list_order: -2, show_hat: true, ..wire_entry("Bob", None) };
    let frame = frame(PlayerInfoUpdate { actions: all, entries: vec![entry] });
    let mut r = Reader::new(&frame);
    assert_eq!((r.var_int().unwrap(), r.u8().unwrap(), r.var_int().unwrap()), (71, 0xFF, 1));
    assert_eq!(r.take(16).unwrap(), UUID.to_be_bytes());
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
