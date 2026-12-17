//! Entity ids, positions, angles, metadata and equipment. Entities are added one at a time so their Java ids follow.

use acacia_bot::proto::{
    packets::{AddItemEntity, MobEquipment, MoveEntity, MoveEntityDelta,RemoveEntity, SetEntityMotion, StartGame},
    types::{MetadataDictionaryItemKey as Key, MetadataFlags1 as Flag, Rotation, WindowID},
    Packet,
};

use super::{bedrock_packets as send, *};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn entity_values_reach_the_client() {
    let mut h = Harness::start().await;
    let sheep = vec![send::flags(&[]), send::byte(Key::Color, 14)];
    h.server.send(&send::spawn("minecraft:sheep", 9001, [10.5, 100.0, -3.5], 90.0, sheep));
    h.expect(play_id::ADD_ENTITY, "sheep_add").await;
    h.expect(play_id::SET_ENTITY_DATA, "sheep_data").await;

    let renamed = vec![
        send::flags(&[Flag::BABY, Flag::SHEARED, Flag::ALWAYS_SHOW_NAMETAG]),
        send::text(Key::Nametag, "Rex"),
        send::byte(Key::Color, 4),
    ];
    h.server.send(&send::data(9001, renamed));
    h.expect(play_id::SET_ENTITY_DATA, "sheep_changed").await;

    // acacia's generated names are off: the wire order is pitch, yaw, head yaw
    let rotation = Rotation { yaw: -45.0, pitch: -45.0, head_yaw: -45.0 };
    h.server.send(&MoveEntity { runtime_entity_id: 9001, flags: 1, position: send::vec3([12.25, 101.0, -4.0]), rotation });
    h.expect(play_id::ENTITY_POSITION_SYNC, "sheep_moved").await;
    h.expect(play_id::ROTATE_HEAD, "sheep_head").await;
    h.server.send(&MoveEntityDelta {
        runtime_entity_id: 9001,
        x: Some(13.0),
        y: None,
        z: None,
        rot_x: Some(240),
        rot_y: Some(64),
        rot_z: None,
        on_ground: true,
        force_move: false,
        force_move_local_entity: false,
        force_completion: false,
        ticks: 0,
    });
    h.expect(play_id::ENTITY_POSITION_SYNC, "sheep_delta").await;

    let wolf = vec![send::flags(&[Flag::TAMED, Flag::SITTING]), send::int(Key::Variant, 3), send::byte(Key::Color, 14), send::byte(Key::Color2, 0)];
    h.server.send(&send::spawn("minecraft:wolf", 9002, [14.5, 100.0, -3.5], 90.0, wolf));
    h.expect(play_id::ADD_ENTITY, "wolf_add").await;
    h.expect(play_id::SET_ENTITY_DATA, "wolf_data").await;

    let villager = vec![send::flags(&[]), send::int(Key::Variant, 5), send::int(Key::MarkVariant, 1), send::int(Key::TradeTier, 2)];
    h.server.send(&send::spawn("minecraft:villager_v2", 9003, [16.5, 100.0, -3.5], 90.0, villager));
    h.expect(play_id::ADD_ENTITY, "villager_add").await;
    h.expect(play_id::SET_ENTITY_DATA, "villager_data").await;

    let diamonds = send::stack(h.server.item_id("minecraft:diamond").unwrap(), 5);
    h.server.send(&AddItemEntity {
        entity_id_self: 9004,
        runtime_entity_id: 9004,
        item: diamonds,
        position: send::vec3([18.5, 100.0, -3.5]),
        velocity: send::vec3([0.0; 3]),
        metadata: vec![send::flags(&[])],
        is_from_fishing: false,
    });
    h.expect(play_id::ADD_ENTITY, "item_add").await;
    h.expect(play_id::SET_ENTITY_DATA, "item_data").await;

    h.server.send(&send::spawn("minecraft:zombie", 9005, [20.5, 100.0, -3.5], 90.0, vec![send::flags(&[])]));
    h.expect(play_id::ADD_ENTITY, "zombie_add").await;
    let sword = send::stack(h.server.item_id("minecraft:diamond_sword").unwrap(), 1);
    h.server.send(&MobEquipment { runtime_entity_id: 9005, item: sword, slot: 0, selected_slot: 0, window_id: WindowID::Inventory });
    h.expect(play_id::SET_EQUIPMENT, "zombie_holds").await;
    h.server.send(&RemoveEntity { entity_id_self: 9005 });
    h.expect(play_id::REMOVE_ENTITIES, "zombie_removed").await;

    let sent = h.server.sent();
    let start: StartGame = sent.iter().find(|r| r.packet.id == StartGame::ID).unwrap().packet.decode().unwrap();
    let velocity = send::vec3([0.25, 0.4, -0.5]);
    h.server.send(&SetEntityMotion { runtime_entity_id: start.runtime_entity_id, velocity, tick: 0 });
    h.expect(play_id::SET_ENTITY_MOTION, "knockback").await;
}
