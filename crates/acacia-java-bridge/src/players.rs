//! The Bedrock player list → the Java tab list, with each player's skin as an unsigned `textures` property.

use std::{collections::HashMap, sync::Arc};

use acacia_bot::{Bot, proto::manual::Uuid as BedrockUuid};
use azalea_auth::game_profile::{GameProfile, GameProfileProperties};
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_player_info_remove::ClientboundPlayerInfoRemove,
    c_player_info_update::{ActionEnumSet, ClientboundPlayerInfoUpdate, PlayerInfoEntry},
};
use uuid::Uuid;

use crate::skins::SkinHost;

/// Vanilla's `PLAYER_NAME` codec rejects more than this many UTF-16 units (an emoji is two) and disconnects.
const MAX_NAME: usize = 16;

fn clip_name(name: &str) -> String {
    let mut units = 0;
    name.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= MAX_NAME
        })
        .collect()
}

/// What was last sent for a listed player; a change of either field re-sends the entry.
#[derive(PartialEq)]
struct Listed {
    name: String,
    skin: Option<u64>,
}

pub struct PlayerListSync {
    /// The Java client's own profile: its Bedrock entry is listed under this UUID so the client sees itself.
    me: Uuid,
    listed: HashMap<Uuid, Listed>,
    skins: SkinHost,
}

impl PlayerListSync {
    pub fn new(me: &GameProfile, skins: SkinHost) -> Self {
        Self { me: me.uuid, listed: HashMap::new(), skins }
    }

    pub fn is_listed(&self, uuid: &Uuid) -> bool {
        self.listed.contains_key(uuid)
    }

    pub fn poll(&mut self, bot: &Bot) -> Vec<ClientboundGamePacket> {
        let state = bot.state();
        let my_unique_id = state.player.unique_entity_id;
        let current: HashMap<Uuid, (String, &BedrockUuid)> = state
            .player_list
            .iter()
            .map(|p| {
                let uuid = if p.entity_unique_id == my_unique_id { self.me } else { java_uuid(&p.uuid) };
                (uuid, (clip_name(&p.username), &p.uuid))
            })
            .collect();

        let mut out = Vec::new();
        let gone: Vec<Uuid> = self.listed.keys().filter(|u| !current.contains_key(u)).copied().collect();
        if !gone.is_empty() {
            gone.iter().for_each(|u| drop(self.listed.remove(u)));
            out.push(ClientboundGamePacket::PlayerInfoRemove(ClientboundPlayerInfoRemove { profile_ids: gone }));
        }
        let mut added = Vec::new();
        for (uuid, (name, bedrock_uuid)) in current {
            let mut profile = GameProfile::new(uuid, name.clone());
            let textures = state.skins.get(bedrock_uuid).and_then(|skin| self.skins.property(uuid, &name, skin));
            let listed = Listed { name, skin: textures.as_ref().map(|(key, _)| *key) };
            if let Some((_, property)) = textures {
                profile.properties = Arc::new(GameProfileProperties { map: [("textures".to_owned(), property)].into_iter().collect() });
            }
            if self.listed.get(&uuid) != Some(&listed) {
                self.listed.insert(uuid, listed);
                added.push(PlayerInfoEntry { profile, listed: true, ..PlayerInfoEntry::default() });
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

#[cfg(test)]
mod tests {
    use super::clip_name;

    #[test]
    fn names_clip_to_sixteen_utf16_units() {
        assert_eq!(clip_name("short"), "short");
        assert_eq!(clip_name(&"a".repeat(20)), "a".repeat(16));
        assert_eq!(clip_name(&"\u{1F600}".repeat(10)), "\u{1F600}".repeat(8));
        assert_eq!(clip_name(&format!("{}\u{1F600}", "a".repeat(15))), "a".repeat(15));
    }
}
