//! The Bedrock player list → the Java tab list.

use std::collections::HashMap;

use acacia_bot::{Bot, proto::manual::Uuid as BedrockUuid};
use azalea_auth::game_profile::GameProfile;
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_player_info_remove::ClientboundPlayerInfoRemove,
    c_player_info_update::{ActionEnumSet, ClientboundPlayerInfoUpdate, PlayerInfoEntry},
};
use uuid::Uuid;

/// Vanilla's `PLAYER_NAME` codec rejects longer names.
const MAX_NAME: usize = 16;

pub struct PlayerListSync {
    /// The Java client's own profile: its Bedrock entry is listed under this UUID so the client sees itself.
    me: Uuid,
    listed: HashMap<Uuid, String>,
}

impl PlayerListSync {
    pub fn new(me: &GameProfile) -> Self {
        Self { me: me.uuid, listed: HashMap::new() }
    }

    pub fn is_listed(&self, uuid: &Uuid) -> bool {
        self.listed.contains_key(uuid)
    }

    pub fn poll(&mut self, bot: &Bot) -> Vec<ClientboundGamePacket> {
        let state = bot.state();
        let my_unique_id = state.player.unique_entity_id;
        let current: HashMap<Uuid, String> = state
            .player_list
            .iter()
            .map(|p| {
                let uuid = if p.entity_unique_id == my_unique_id { self.me } else { java_uuid(&p.uuid) };
                (uuid, p.username.chars().take(MAX_NAME).collect())
            })
            .collect();

        let mut out = Vec::new();
        let gone: Vec<Uuid> = self.listed.keys().filter(|u| !current.contains_key(u)).copied().collect();
        if !gone.is_empty() {
            gone.iter().for_each(|u| drop(self.listed.remove(u)));
            out.push(ClientboundGamePacket::PlayerInfoRemove(ClientboundPlayerInfoRemove { profile_ids: gone }));
        }
        let mut added = Vec::new();
        for (uuid, name) in current {
            if self.listed.get(&uuid) != Some(&name) {
                self.listed.insert(uuid, name.clone());
                // TODO: skins (Bedrock skin images → a textures property needs a signed upload; offline default for now)
                added.push(PlayerInfoEntry { profile: GameProfile::new(uuid, name), listed: true, ..PlayerInfoEntry::default() });
            }
        }
        if !added.is_empty() {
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
            out.push(ClientboundGamePacket::PlayerInfoUpdate(ClientboundPlayerInfoUpdate { actions, entries: added }));
        }
        out
    }
}

pub fn java_uuid(uuid: &BedrockUuid) -> Uuid {
    uuid.to_string().parse().expect("Bedrock UUIDs display canonically")
}
