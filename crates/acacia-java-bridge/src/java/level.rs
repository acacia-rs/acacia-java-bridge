//! Everything the client keeps per level. A `Respawn` gives the client a new, empty level, so the bridge
//! rebuilds this and resends it all; the tab list and movement outlive it.

use acacia_bot::{Bot, proto::RawPacket};
use acacia_java_proto::{
    VarInt,
    server::play::chunks::{
        batch::SetChunkCacheCenter,
        world::{GameEvent, game_event},
    },
};
use azalea_protocol::packets::game::{ClientboundGamePacket, ServerboundGamePacket};

use super::{dimension, entity_in::EntityIn, io::Outgoing, recorded::Registries};
use crate::{
    combat::{self, CombatSync},
    entities::EntitySync,
    hud::HudSync,
    inventory::InventorySync,
    maps::MapSync,
    players::PlayerListSync,
    ride::{self, RideSync},
    status::{EntityEffects, StatusSync, Tracker},
    time::TimeSync,
    vitals::VitalsSync,
};

pub struct LevelSync {
    center: (i32, i32),
    time: TimeSync,
    entities: EntitySync,
    ride: RideSync,
    pub inventory: InventorySync,
    vitals: VitalsSync,
    combat: CombatSync,
    hud: HudSync,
    status: StatusSync,
    entity_effects: EntityEffects,
    maps: MapSync,
}

impl LevelSync {
    pub fn entities(&self) -> &EntitySync {
        &self.entities
    }

    /// With the packets that open the level: the wait for its chunks (unless `wait` is false, a test hook: see
    /// `LoadWatch::skip_wait`) and the chunk centre.
    pub fn new(bot: &Bot, registries: &Registries, wait: bool) -> anyhow::Result<(Self, Vec<Outgoing>)> {
        let center = chunk_of(bot);
        let wait = wait.then(|| Outgoing::from(GameEvent { event: game_event::LEVEL_CHUNKS_LOAD_START, param: 0.0 }));
        let level = Self {
            center,
            time: TimeSync::new(&dimension::current(bot), registries)?,
            entities: EntitySync::new(registries),
            ride: RideSync::default(),
            inventory: InventorySync::new(),
            vitals: VitalsSync::new(bot),
            combat: CombatSync::default(),
            hud: HudSync::default(),
            status: StatusSync::default(),
            entity_effects: EntityEffects::default(),
            maps: MapSync::default(),
        };
        Ok((level, wait.into_iter().chain([center_packet(center)]).collect()))
    }

    /// Paintings are only announced once (see `Paintings::adopt`), so a level replaced in the same dimension keeps them.
    pub fn adopt_paintings(&mut self, old: &LevelSync) {
        self.entities.adopt_paintings(&old.entities);
    }

    pub fn combat_inbound(&mut self, packet: &ServerboundGamePacket, bot: &mut Bot) -> bool {
        self.combat.inbound(packet, bot)
    }

    /// Acts on an entity packet: a hotbar selection, or a click, swing or item use.
    pub fn entity_inbound(&mut self, packet: &EntityIn, bot: &mut Bot) {
        match packet {
            EntityIn::SetCarriedItem(p) => self.inventory.select(p.slot, bot),
            _ => drop(self.combat.entity_inbound(packet, bot, &self.entities)),
        }
    }

    /// Whether `packet` asks the player to leave its vehicle.
    pub fn ride_inbound(&mut self, packet: &ServerboundGamePacket, bot: &Bot) -> bool {
        self.ride.inbound(packet, bot)
    }

    /// Holds the keys a steered vehicle needs (`RideSync::steer`).
    pub fn steer(&mut self, bot: &mut Bot) {
        self.ride.steer(bot);
    }

    pub fn observe(&mut self, packet: &RawPacket) {
        self.entities.observe(packet);
        self.ride.observe(packet);
        self.inventory.observe(packet);
    }

    pub fn title(&mut self, packet: &RawPacket) -> Vec<ClientboundGamePacket> {
        self.hud.title(packet)
    }

    /// The client keeps its boss bars, scoreboard and title timer across a `Respawn`: `old`'s sync carries over.
    pub fn adopt_hud(&mut self, old: &mut LevelSync) {
        self.hud = std::mem::take(&mut old.hud);
    }

    pub fn animation(&self, packet: &RawPacket, bot: &Bot) -> Option<Outgoing> {
        combat::animate(packet, bot, &self.entities)
    }

    pub fn pickup(&self, packet: &RawPacket, bot: &Bot) -> Option<Outgoing> {
        self.entities.pickup(packet, bot)
    }

    pub fn poll(&mut self, bot: &Bot, players: &PlayerListSync, status: &Tracker) -> Vec<Outgoing> {
        let mut out: Vec<Outgoing> = Vec::new();
        if chunk_of(bot) != self.center {
            self.center = chunk_of(bot);
            out.push(center_packet(self.center));
        }
        add(&mut out, self.time.poll(bot));
        add(&mut out, self.entities.poll(bot, players));
        add(&mut out, self.ride.poll(bot, &mut self.entities));
        add(&mut out, self.inventory.poll(bot));
        out.extend(self.vitals.poll(bot));
        out.extend(self.status.poll(bot, status));
        add(&mut out, self.entity_effects.poll(bot, &self.entities, status.marks()));
        add(&mut out, self.combat.poll(bot, &self.entities));
        add(&mut out, self.hud.poll(bot));
        out.extend(self.maps.poll(bot, status.map_details(), self.entities.shown_maps(bot)));
        out
    }
}

fn add<P: Into<Outgoing>>(out: &mut Vec<Outgoing>, packets: impl IntoIterator<Item = P>) {
    out.extend(packets.into_iter().map(Into::into));
}

fn chunk_of(bot: &Bot) -> (i32, i32) {
    let p = ride::position(bot);
    ((p.x.floor() as i32) >> 4, (p.z.floor() as i32) >> 4)
}

fn center_packet((x, z): (i32, i32)) -> Outgoing {
    SetChunkCacheCenter { x: VarInt(x), z: VarInt(z) }.into()
}
