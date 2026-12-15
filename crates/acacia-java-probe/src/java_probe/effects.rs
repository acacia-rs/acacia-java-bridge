//! One line each for the sound, level-event, entity-state, boss bar, scoreboard and title packets.

use acacia_java_proto::server::play::chunks::effects::{LevelEvent, Sound, SoundEntity};
use acacia_java_proto::server::play::containers::{
    BossEvent, ClearTitles, ResetScore, SetActionBarText, SetDisplayObjective, SetObjective, SetScore, SetSubtitleText, SetTitleText, SetTitlesAnimation,
};
use acacia_java_proto::server::play::entities::{
    data::SetEntityData, spawn::RemoveEntities,
    status::{Animate, EntityEvent, HurtAnimation},
};
use acacia_java_proto::{Error, Wire, ids::play::clientbound as from};

use crate::report::{block_pos, plain, sound, sound_on_entity};

fn read<T: Wire>(body: &[u8]) -> Result<T, Error> {
    T::read(&mut &body[..])
}

/// The line for `id`'s body if it is one of these packets; an error when the body does not decode.
pub fn effect(id: i32, body: &[u8]) -> Result<Option<String>, Error> {
    Ok(Some(match id {
        from::HURT_ANIMATION => {
            let p: HurtAnimation = read(body)?;
            format!("hurt animation {} yaw {:.1}", p.entity.0, p.yaw)
        }
        from::ENTITY_EVENT => {
            let p: EntityEvent = read(body)?;
            format!("entity event {} on {}", p.event, p.entity)
        }
        from::ANIMATE => {
            let p: Animate = read(body)?;
            let action = ["WakeUp", "CriticalHit", "MagicCriticalHit"].get(usize::from(p.action)).map_or_else(|| p.action.to_string(), |a| (*a).to_owned());
            format!("animate {action} on {}", p.entity.0)
        }
        from::SET_ENTITY_DATA => {
            let p: SetEntityData = read(body)?;
            format!("entity data {} {:?}", p.entity.0, p.items.0)
        }
        from::REMOVE_ENTITIES => format!("removed {:?}", read::<RemoveEntities>(body)?.ids.iter().map(|i| i.0).collect::<Vec<_>>()),
        from::BOSS_EVENT => {
            let p: BossEvent = read(body)?;
            format!("boss {:x} {:?}", p.id as u64, p.operation)
        }
        from::SET_OBJECTIVE => {
            let p: SetObjective = read(body)?;
            format!("objective {} {:?}", p.objective, p.method)
        }
        from::SET_SCORE => {
            let p: SetScore = read(body)?;
            format!("score {} {} = {} display {:?}", p.objective, p.owner, p.score.0, p.display.0.as_ref().map(plain))
        }
        from::RESET_SCORE => {
            let p: ResetScore = read(body)?;
            format!("score reset {:?} {}", p.objective.0, p.owner)
        }
        from::SET_DISPLAY_OBJECTIVE => {
            let p: SetDisplayObjective = read(body)?;
            format!("display slot {:?} = {:?}", p.slot, p.objective)
        }
        from::SET_TITLE_TEXT => format!("title {}", plain(&read::<SetTitleText>(body)?.text)),
        from::SET_SUBTITLE_TEXT => format!("subtitle {}", plain(&read::<SetSubtitleText>(body)?.text)),
        from::SET_ACTION_BAR_TEXT => format!("actionbar {}", plain(&read::<SetActionBarText>(body)?.text)),
        from::SET_TITLES_ANIMATION => {
            let p: SetTitlesAnimation = read(body)?;
            format!("title times {} {} {}", p.fade_in, p.stay, p.fade_out)
        }
        from::CLEAR_TITLES => format!("title clear reset_times {}", read::<ClearTitles>(body)?.reset_times),
        from::SOUND => {
            let p: Sound = read(body)?;
            sound(&p.sound, p.source, [p.x, p.y, p.z], p.volume, p.pitch)
        }
        from::SOUND_ENTITY => {
            let p: SoundEntity = read(body)?;
            sound_on_entity(&p.sound, p.source, p.entity.0, p.volume, p.pitch)
        }
        from::LEVEL_EVENT => {
            let p: LevelEvent = read(body)?;
            format!("level event {} at {} data {}", p.event, block_pos(p.pos), p.data)
        }
        _ => return Ok(None),
    }))
}
