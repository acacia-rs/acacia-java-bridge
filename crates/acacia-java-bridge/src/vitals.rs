//! Health, hunger and experience. Zero health opens Java's death screen; its button comes back as a respawn
//! command (see `java/play.rs`).

use acacia_bot::Bot;
use azalea_protocol::packets::game::{
    ClientboundGamePacket, c_set_experience::ClientboundSetExperience, c_set_health::ClientboundSetHealth,
};

#[derive(Default)]
pub struct VitalsSync {
    health: Option<(f32, u32, f32)>,
    experience: Option<(u32, f32)>,
}

impl VitalsSync {
    pub fn poll(&mut self, bot: &Bot) -> Vec<ClientboundGamePacket> {
        let p = &bot.state().player;
        let mut out = Vec::new();
        let health = (if p.alive { p.health } else { 0.0 }, p.hunger.round() as u32, p.saturation);
        if self.health != Some(health) {
            self.health = Some(health);
            let (health, food, saturation) = health;
            out.push(ClientboundGamePacket::SetHealth(ClientboundSetHealth { health, food, saturation }));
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
            }));
        }
        out
    }
}
