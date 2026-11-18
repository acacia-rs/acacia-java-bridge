//! Packets azalea writes wrongly (docs/PROTOCOL_AUDIT.md), pinned to vanilla's layout on acacia-java-proto's writers.

use acacia_java_proto::{
    VarInt, Wire,
    ids::play::clientbound as id,
    server::{
        frame::encode_packet,
        play::chunks::{
            chunk_packet::ForgetLevelChunk,
            world::{PlayerPosition, PositionMoveRotation, SpawnInfo},
        },
    },
    types::{ChunkPos, GameMode, OptionalGameMode},
};

/// Vanilla 26.3: `writeChunkPos` is one long, `(x & 0xFFFFFFFF) | (z & 0xFFFFFFFF) << 32` (javap, `ChunkPos.pack`);
/// azalea sign-extends x, so a negative x overwrote z.
#[test]
fn forget_level_chunk_packs_like_vanilla() {
    for (x, z) in [(3, 5), (-1, 5), (7, -2), (-300, -9)] {
        let frame = encode_packet(id::FORGET_LEVEL_CHUNK, &ForgetLevelChunk { pos: ChunkPos { x, z } });
        let long = u64::from_be_bytes(frame[1..].try_into().unwrap());
        assert_eq!(long, u64::from(x as u32) | (u64::from(z as u32) << 32), "{x} {z}");
    }
}

/// `GameType.OPTIONAL_STREAM_CODEC` is a VarInt (0 = none); azalea writes an i8 (-1 = none).
#[test]
fn previous_game_mode_is_a_var_int() {
    // dimension type (1 byte), empty dimension name (1), seed (8), game type (1), then the previous one
    let at = 1 + 1 + 8 + 1;
    let mut out = Vec::new();
    SpawnInfo::default().write(&mut out);
    assert_eq!(out[at], 0);
    out.clear();
    SpawnInfo { previous_game_type: OptionalGameMode(Some(GameMode::Creative)), ..SpawnInfo::default() }.write(&mut out);
    assert_eq!(out[at], 2);
}

/// The id and teleport id, two Vec3 and two floats, then the relative flags as a big-endian int (a bit per
/// `Relative` ordinal); azalea writes the flags least-significant byte first.
#[test]
fn player_position_is_vanilla_with_a_big_endian_mask() {
    let change = PositionMoveRotation { x: 1.0, y: 2.0, z: 3.0, delta_x: 0.5, delta_y: -0.5, delta_z: 0.0, y_rot: 90.0, x_rot: -10.0 };
    let mut want = vec![id::PLAYER_POSITION as u8, 9];
    [1.0f64, 2.0, 3.0, 0.5, -0.5, 0.0].iter().for_each(|d| want.extend(d.to_be_bytes()));
    [90.0f32, -10.0].iter().for_each(|f| want.extend(f.to_be_bytes()));
    want.extend([0, 0, 1, 1]);
    assert_eq!(encode_packet(id::PLAYER_POSITION, &PlayerPosition { id: VarInt(9), change, relatives: 0x101 }), want);
}
