//! Block positions and states, inventory and chest slots, and where a teleport puts the Java player.

use acacia_bot::proto::{
    packets::{MovePlayer, MovePlayerMode, StartGame, UpdateBlock},
    types::{BlockCoordinates, UpdateBlockFlags, WindowType},
    Packet,
};
use acacia_java_proto::{
    actions::{BlockPos, Direction, UseItemOn},
    ids::play::serverbound as send_id,
    packets::{AcceptTeleportation, MovePlayerPos},
};
use acacia_testserver::bds_block_id;

use super::{bedrock_packets as send, *};

const SPAWN: [f64; 3] = [0.5, 306.0, 0.5];
/// Eye height above the feet in Bedrock's player positions.
const EYES: f32 = 1.62;

impl Harness {
    /// Reads until the Java client has column (`x`, `z`): updates before that are part of the chunk.
    async fn column(&mut self, x: i32, z: i32) {
        let wanted = [x.to_be_bytes(), z.to_be_bytes()].concat();
        let id = play_id::LEVEL_CHUNK_WITH_LIGHT;
        let chunk = self.until("chunk", |f| i32::from(f[0]) == id && f[1..9] == wanted[..]).await;
        self.seen.push(chunk);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn blocks_slots_and_position_reach_the_client() {
    let mut h = Harness::start().await;
    let inventory = h.server.serve_inventory();
    h.column(-1, 0).await;
    h.column(0, 0).await;

    let stone = bds_block_id("minecraft:stone");
    let position = BlockCoordinates { x: -3, y: -60, z: 5 };
    h.server.send(&UpdateBlock { position, block_runtime_id: stone, flags: UpdateBlockFlags(3), layer: 0 });
    h.expect(play_id::BLOCK_UPDATE, "block_stone").await;
    for (cell, name) in [([-2, -60, 4], "minecraft:diamond_block"), ([-14, -60, 6], "minecraft:oak_planks"), ([-7, -55, 6], "minecraft:glass")] {
        h.server.set_blocks(&[cell], bds_block_id(name));
    }
    h.expect(play_id::SECTION_BLOCKS_UPDATE, "block_section").await;

    h.server.give(0, "minecraft:diamond", 3, 100);
    h.expect(play_id::CONTAINER_SET_SLOT, "slot_diamonds").await;
    h.server.give(9, "minecraft:iron_ingot", 64, 101);
    h.expect(play_id::CONTAINER_SET_SLOT, "slot_iron").await;

    // a teleport the client has not caught up with: its old position draws the correction
    h.server.lay_floor([4, -60, 4], 3, stone);
    let sent = h.server.sent();
    let start: StartGame = sent.iter().find(|r| r.packet.id == StartGame::ID).unwrap().packet.decode().unwrap();
    h.server.send(&MovePlayer {
        runtime_id: start.runtime_entity_id as u32,
        position: send::vec3([4.5, -60.0 + EYES, 4.5]),
        pitch: 30.0,
        yaw: 90.0,
        head_yaw: 90.0,
        mode: MovePlayerMode::Teleport,
        on_ground: true,
        ridden_runtime_id: 0,
        teleport: None,
        tick: 0,
    });
    h.until("the join's position", |f| i32::from(f[0]) == play_id::PLAYER_POSITION).await;
    h.send(&encode_packet(send_id::ACCEPT_TELEPORTATION, &AcceptTeleportation { id: VarInt(1), x: SPAWN[0], y: SPAWN[1], z: SPAWN[2], y_rot: 0.0, x_rot: 0.0 })).await;
    let stale = MovePlayerPos { x: SPAWN[0], y: SPAWN[1], z: SPAWN[2], flags: 0 };
    h.send(&encode_packet(send_id::MOVE_PLAYER_POS, &stale)).await;
    h.expect(play_id::PLAYER_POSITION, "correction").await;

    inventory.add_container(&h.server, [6, -60, 4], WindowType::Container, &[(0, "minecraft:emerald", 7), (26, "minecraft:apple", 2)]);
    h.server.set_blocks(&[[6, -60, 4]], bds_block_id("minecraft:chest"));
    h.column_block([6, -60, 4]).await;
    let click = UseItemOn { pos: BlockPos([6, -60, 4]), face: Direction::West, click: [0.0, 0.5, 0.5], sequence: 1, ..Default::default() };
    // the join's player contents are a `container_set_content` too
    h.seen.clear();
    h.send(&encode_packet(send_id::USE_ITEM_ON, &click)).await;
    h.expect(play_id::OPEN_SCREEN, "chest_screen").await;
    h.expect(play_id::CONTAINER_SET_CONTENT, "chest_content").await;
}

impl Harness {
    /// Reads until the update for the single block at `pos` arrives, so the bot knows it is there.
    async fn column_block(&mut self, pos: [i32; 3]) {
        let mut wanted = Vec::new();
        BlockPos(pos).write(&mut wanted);
        self.until("the chest block", |f| i32::from(f[0]) == play_id::BLOCK_UPDATE && f[1..9] == wanted[..]).await;
    }
}
