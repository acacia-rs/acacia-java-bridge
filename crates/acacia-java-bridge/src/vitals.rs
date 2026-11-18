//! Health, hunger, experience and game mode. Zero health opens Java's death screen; its button comes back as a
//! respawn command (see `java/play.rs`).

use acacia_bot::{Bot, proto::types::GameMode as BedrockGameMode};
use crate::java::io::Outgoing;
use acacia_java_proto::server::play::chunks::world::{GameEvent, game_event};
use azalea_core::game_type::GameMode;
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_player_abilities::{ClientboundPlayerAbilities, PlayerAbilitiesFlags}, c_set_experience::ClientboundSetExperience,
    c_set_health::ClientboundSetHealth,
};

pub fn game_mode(mode: &BedrockGameMode) -> GameMode {
    match mode {
        BedrockGameMode::Creative => GameMode::Creative,
        BedrockGameMode::Adventure => GameMode::Adventure,
        BedrockGameMode::Spectator | BedrockGameMode::SurvivalSpectator | BedrockGameMode::CreativeSpectator => {
            GameMode::Spectator
        }
        _ => GameMode::Survival,
    }
}

/// What vanilla sends with a game mode change: the client's `instabuild` (which screens like the anvil read) comes
/// only from the abilities packet. Not flying; the speeds are Java's defaults.
fn abilities(mode: GameMode) -> ClientboundGamePacket {
    let creative = matches!(mode, GameMode::Creative);
    let spectator = matches!(mode, GameMode::Spectator);
    ClientboundGamePacket::PlayerAbilities(ClientboundPlayerAbilities {
        flags: PlayerAbilitiesFlags { invulnerable: creative || spectator, flying: false, can_fly: creative || spectator, instant_break: creative },
        flying_speed: 0.05,
        walking_speed: 0.1,
    })
}

#[derive(Default)]
pub struct VitalsSync {
    health: Option<(f32, u32, f32)>,
    experience: Option<(u32, f32)>,
    /// The mode the client has: Login and Respawn carry it, a later change goes out as a game event (creative
    /// changes what the client's screens allow, e.g. the anvil's cost).
    mode: Option<GameMode>,
}

impl VitalsSync {
    /// A level opened with the bot's mode already sent.
    pub fn new(bot: &Bot) -> Self {
        Self { mode: Some(game_mode(&bot.state().player.game_mode)), ..Self::default() }
    }

    pub fn poll(&mut self, bot: &Bot) -> Vec<Outgoing> {
        let p = &bot.state().player;
        let mut out: Vec<Outgoing> = Vec::new();
        let mode = game_mode(&p.game_mode);
        if self.mode.replace(mode) != Some(mode) {
            out.push(GameEvent { event: game_event::CHANGE_GAME_MODE, param: f32::from(mode.to_id()) }.into());
            out.push(abilities(mode).into());
        }
        let health = (if p.alive { p.health } else { 0.0 }, p.hunger.round() as u32, p.saturation);
        if self.health != Some(health) {
            self.health = Some(health);
            let (health, food, saturation) = health;
            out.push(ClientboundGamePacket::SetHealth(ClientboundSetHealth { health, food, saturation }).into());
        }
        let experience = (p.xp_level.max(0) as u32, p.xp_progress);
        if self.experience != Some(experience) {
            self.experience = Some(experience);
            let (experience_level, experience_progress) = experience;
            // TODO: total experience (the score on the death screen); Bedrock sends levels and progress only
            out.push(ClientboundGamePacket::SetExperience(ClientboundSetExperience {
                experience_progress,
                experience_level,
                total_experience: 0,
            }).into());
        }
        out
    }
}
