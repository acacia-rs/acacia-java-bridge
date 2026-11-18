//! The packets of `java/ported.rs` against what the bridge sent before: azalea's writers where azalea is right,
//! the hand-written frames (`packets`, `particles`, kept for these tests only) where it was not. Remove with them.

use acacia_java_proto::{
    VarInt,
    actions::BlockPos as WireBlockPos,
    server::play::chunks::{
        batch::{ChunkBatchFinished, SetChunkCacheCenter},
        blocks::{BlockChange, BlockUpdate, SectionBlocksUpdate},
        effects::{LevelEvent as WireLevelEvent, Sound as WireSound, SoundEntity as WireSoundEntity, SoundRef, SoundSource as WireSource},
        world::{ClockState as WireClock, ClockUpdate, GameEvent as WireGameEvent, SetDefaultSpawnPosition, SetTime as WireSetTime, game_event},
    },
    types::{GlobalPos as WireGlobalPos, SectionBlockPos, SectionPos},
};
use azalea_block::BlockState;
use azalea_core::{
    entity_id::MinecraftEntityId,
    position::{BlockPos, ChunkSectionBlockPos, ChunkSectionPos, GlobalPos},
};
use azalea_protocol::packets::{
    ProtocolPacket,
    game::{
        ClientboundGamePacket,
        c_block_update::ClientboundBlockUpdate,
        c_chunk_batch_finished::ClientboundChunkBatchFinished,
        c_chunk_batch_start::ClientboundChunkBatchStart,
        c_game_event::{ClientboundGameEvent, EventType},
        c_level_event::ClientboundLevelEvent,
        c_section_blocks_update::{BlockStateWithPosition, ClientboundSectionBlocksUpdate},
        c_set_chunk_cache_center::ClientboundSetChunkCacheCenter,
        c_set_default_spawn_position::ClientboundSetDefaultSpawnPosition,
        c_set_time::{ClientboundSetTime, ClockState},
        c_sound::{ClientboundSound, SoundSource},
        c_sound_entity::ClientboundSoundEntity,
    },
};
use azalea_registry::{DataRegistry, Holder, Registry, builtin::SoundEvent, data::WorldClock, identifier::Identifier};

use super::io::Outgoing;

fn azalea(packet: ClientboundGamePacket) -> Vec<u8> {
    let mut out = Vec::new();
    packet.write(&mut out).unwrap();
    out
}

fn frame(out: impl Into<Outgoing>) -> Vec<u8> {
    match out.into() {
        // azalea's `write` is the body alone; every id here is one byte
        Outgoing::Frame(frame) => frame[1..].to_vec(),
        Outgoing::Packet(_) => panic!("not a frame"),
    }
}

#[test]
fn block_updates_are_unchanged() {
    let state = BlockState::try_from(1234u32).unwrap();
    let old = azalea(ClientboundGamePacket::BlockUpdate(ClientboundBlockUpdate { pos: BlockPos::new(-17, -60, 300), block_state: state }));
    assert_eq!(frame(BlockUpdate { pos: WireBlockPos([-17, -60, 300]), state: VarInt(1234) }), old);

    let states = [((1, 2, 3), 77u32), ((15, 0, 9), 35000), ((0, 15, 0), 1)];
    let old = azalea(ClientboundGamePacket::SectionBlocksUpdate(ClientboundSectionBlocksUpdate {
        section_pos: ChunkSectionPos::new(-3, -4, 9),
        states: states
            .iter()
            .map(|&((x, y, z), s)| BlockStateWithPosition { pos: ChunkSectionBlockPos { x, y, z }, state: BlockState::try_from(s).unwrap() })
            .collect(),
    }));
    let changes = states.iter().map(|&((x, y, z), state)| BlockChange { pos: SectionBlockPos { x, y, z }, state }).collect();
    assert_eq!(frame(SectionBlocksUpdate { section: SectionPos { x: -3, y: -4, z: 9 }, changes }), old);
}

#[test]
fn chunk_batches_and_centre_are_unchanged() {
    assert_eq!(frame(Outgoing::chunk_batch_start()), azalea(ClientboundGamePacket::ChunkBatchStart(ClientboundChunkBatchStart)));
    let old = azalea(ClientboundGamePacket::ChunkBatchFinished(ClientboundChunkBatchFinished { batch_size: 49 }));
    assert_eq!(frame(ChunkBatchFinished { batch_size: VarInt(49) }), old);
    let old = azalea(ClientboundGamePacket::SetChunkCacheCenter(ClientboundSetChunkCacheCenter { x: -7, z: 200 }));
    assert_eq!(frame(SetChunkCacheCenter { x: VarInt(-7), z: VarInt(200) }), old);
}

#[test]
fn world_packets_are_unchanged() {
    let old = azalea(ClientboundGamePacket::GameEvent(ClientboundGameEvent { event: EventType::WaitForLevelChunks, param: 0.0 }));
    assert_eq!(frame(WireGameEvent { event: game_event::LEVEL_CHUNKS_LOAD_START, param: 0.0 }), old);
    let old = azalea(ClientboundGamePacket::GameEvent(ClientboundGameEvent { event: EventType::ChangeGameMode, param: 1.0 }));
    assert_eq!(frame(WireGameEvent { event: game_event::CHANGE_GAME_MODE, param: 1.0 }), old);

    let state = ClockState { total_ticks: 123_456, partial_tick: 0.0, rate: 1.0 };
    let old = azalea(ClientboundGamePacket::SetTime(ClientboundSetTime { game_time: 123_456, clock_updates: [(WorldClock::new_raw(1), state)].into_iter().collect() }));
    let clock = WireClock { total_ticks: acacia_java_proto::server::play::chunks::VarLong(123_456), partial_tick: 0.0, rate: 1.0 };
    let new = WireSetTime { game_time: 123_456, clocks: vec![ClockUpdate { clock: VarInt(1), state: clock }] };
    assert_eq!(frame(new), old);

    let pos = BlockPos::new(-10, 64, 33);
    let global_pos = GlobalPos { dimension: Identifier::new("minecraft:overworld"), pos };
    let old = azalea(ClientboundGamePacket::SetDefaultSpawnPosition(ClientboundSetDefaultSpawnPosition { global_pos, yaw: 0.0, pitch: 0.0 }));
    let wire = WireGlobalPos { dimension: "minecraft:overworld".into(), pos: WireBlockPos([-10, 64, 33]) };
    assert_eq!(frame(SetDefaultSpawnPosition { pos: wire, yaw: 0.0, pitch: 0.0 }), old);

    let old = azalea(ClientboundGamePacket::LevelEvent(ClientboundLevelEvent { event_type: 2001, pos, data: 35_000, global_event: false }));
    assert_eq!(frame(WireLevelEvent { event: 2001, pos: WireBlockPos([-10, 64, 33]), data: 35_000, global: false }), old);
}

#[test]
fn sounds_are_unchanged() {
    for sound in [SoundEvent::BlockNoteBlockHarp, SoundEvent::EntityCowAmbient, SoundEvent::from_u32(1000).unwrap()] {
        let old = azalea(ClientboundGamePacket::Sound(ClientboundSound {
            sound: Holder::Reference(sound),
            source: SoundSource::Records,
            x: -81,
            y: 512,
            z: 7,
            volume: 3.0,
            pitch: 0.5,
            seed: 0,
        }));
        let new = WireSound { sound: SoundRef::Id(sound.to_u32() as i32), source: WireSource::Records, x: -81, y: 512, z: 7, volume: 3.0, pitch: 0.5, seed: 0 };
        assert_eq!(frame(new), old);
        let old = azalea(ClientboundGamePacket::SoundEntity(ClientboundSoundEntity {
            sound: Holder::Reference(sound),
            source: SoundSource::Neutral,
            id: MinecraftEntityId(300),
            volume: 1.0,
            pitch: 1.5,
            seed: 0,
        }));
        let new = WireSoundEntity { sound: SoundRef::Id(sound.to_u32() as i32), source: WireSource::Neutral, entity: VarInt(300), volume: 1.0, pitch: 1.5, seed: 0 };
        assert_eq!(frame(new), old);
    }
}

/// Every id the bridge takes from azalea's registries is the id acacia's generated registries give the same name.
#[test]
fn azalea_and_acacia_registries_agree() {
    use acacia_java_proto::registry::{BLOCK_ENTITY_TYPE, PARTICLE_TYPE, SOUND_EVENT};
    use azalea_registry::builtin::{BlockEntityKind, ParticleKind};

    fn check<R: Registry>(registry: &acacia_java_proto::registry::Registry, name: impl Fn(&R) -> &'static str) {
        let mut seen = 0;
        while let Some(kind) = R::from_u32(seen) {
            assert_eq!(registry.id_lenient(name(&kind)), Some(seen as i32), "{} {}", registry.key, name(&kind));
            seen += 1;
        }
        assert_eq!(seen as usize, registry.len(), "{} size", registry.key);
    }
    check::<SoundEvent>(&SOUND_EVENT, SoundEvent::to_str);
    check::<ParticleKind>(&PARTICLE_TYPE, ParticleKind::to_str);
    check::<BlockEntityKind>(&BLOCK_ENTITY_TYPE, BlockEntityKind::to_str);
}
