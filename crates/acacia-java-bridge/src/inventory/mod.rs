//! The Bedrock player's inventory → Java's player container (id 0); an open Bedrock container (chest, furnace, ...)
//! → a Java screen; the cursor; hotbar selection both ways; Java clicks back as acacia moves (`clicks.rs`).

mod beacon;
mod book;
mod brewing;
mod clicks;
mod layout;
mod merchant;
mod recipes;
mod stacks;
mod station;
mod result_tags;
mod trade_cost;
mod trade_take;
mod window;

use std::collections::HashMap;

use acacia_bot::{Bot, proto::{RawPacket, types::WindowType}};
use azalea_chat::{FormattedText, translatable_component::TranslatableComponent};
use azalea_inventory::ItemStack;
use azalea_protocol::packets::game::{
    ClientboundGamePacket, ServerboundGamePacket, c_container_close::ClientboundContainerClose,
    c_open_screen::ClientboundOpenScreen, c_set_cursor_item::ClientboundSetCursorItem,
    c_set_held_slot::ClientboundSetHeldSlot,
};
pub use clicks::{Move, run};
use layout::Layout;
use merchant::TradeBook;
use stacks::Stacks;
use station::{Picks, Station};
use window::WindowSync;

const PLAYER_CONTAINER: i32 = 0;

pub enum Inbound {
    /// Not an inventory packet.
    NotMine,
    Handled,
    /// A click to carry out with [`run`]; the contents are resent after it.
    Move(Move),
    /// The player closed the container screen: close the Bedrock window too, after putting back what a trade or
    /// beacon screen still holds (`tidy`).
    Close { tidy: bool },
}

/// A Bedrock window shown as a Java screen.
struct Open {
    bedrock_id: i32,
    window: WindowSync,
    picks: Picks,
    /// The trade book version whose offers went out for this screen.
    offers_sent: Option<u64>,
}

pub struct InventorySync {
    player: WindowSync,
    open: Option<Open>,
    /// The Bedrock window last seen open, shown or not; one that Java can't show is only logged once.
    seen: Option<i32>,
    last_java_id: i32,
    sent_cursor: Option<ItemStack>,
    selected: Option<u8>,
    drag: clicks::Drag,
    stacks: Stacks,
    trade: TradeBook,
    /// The powers confirmed at each beacon, by position.
    beacons: HashMap<[i32; 3], beacon::Powers>,
    /// A trade of tagged goods made since the last poll.
    claim: Option<result_tags::Claim>,
}

impl InventorySync {
    pub fn new() -> Self {
        Self {
            player: WindowSync::new(PLAYER_CONTAINER, Layout::Player),
            open: None,
            seen: None,
            last_java_id: 0,
            sent_cursor: None,
            selected: None,
            drag: clicks::Drag::default(),
            stacks: Stacks::default(),
            trade: TradeBook::default(),
            beacons: HashMap::new(),
            claim: None,
        }
    }

    pub fn observe(&mut self, packet: &RawPacket) {
        self.trade.observe(packet);
    }

    pub fn inbound(&mut self, packet: &ServerboundGamePacket, bot: &mut Bot) -> Inbound {
        match packet {
            ServerboundGamePacket::SetCarriedItem(p) => {
                self.selected = Some(p.slot as u8);
                if let Err(e) = bot.select_hotbar(p.slot as u8) {
                    tracing::debug!(error = %e, "hotbar selection");
                }
                Inbound::Handled
            }
            ServerboundGamePacket::ContainerClick(p) => {
                let picks = self.open.as_ref().filter(|o| o.window.id == p.container_id).map(|o| o.picks.clone()).unwrap_or_default();
                let Some(window) = self.window(p.container_id) else { return Inbound::Handled };
                window.resend();
                let layout = window.layout;
                let Some(m) = clicks::parse(p, layout, &mut self.drag, picks) else { return Inbound::Handled };
                if let Move::Take { station, picks, .. } = &m {
                    self.claim = result_tags::Claim::of(bot, *station, picks, &self.trade);
                }
                Inbound::Move(m)
            }
            ServerboundGamePacket::ContainerButtonClick(p) => {
                let Some(open) = self.open.as_mut().filter(|o| o.window.id == p.container_id) else { return Inbound::Handled };
                match open.window.layout {
                    Layout::Station(Station::Enchanting) => Inbound::Move(Move::Enchant(p.button_id as usize)),
                    Layout::Station(Station::Stonecutter | Station::Loom) => {
                        open.picks.selected = Some(p.button_id as usize);
                        Inbound::Handled
                    }
                    _ => Inbound::Handled,
                }
            }
            ServerboundGamePacket::SelectTrade(p) => {
                let Some(offer) = self.trade.bedrock_index(p.item) else { return Inbound::Handled };
                let Some(open) = self.open.as_mut().filter(|o| o.window.layout == Layout::Station(Station::Trade)) else { return Inbound::Handled };
                open.picks.selected = Some(offer);
                open.picks.tagged = self.trade.sell_tag(offer).is_some();
                open.window.resend();
                Inbound::Move(Move::SelectTrade(offer))
            }
            ServerboundGamePacket::SetBeacon(p) => {
                let Some(open) = self.open.as_mut().filter(|o| o.window.layout == Layout::Station(Station::Beacon)) else { return Inbound::Handled };
                let Some(primary) = p.primary.and_then(beacon::effect) else { return Inbound::Handled };
                let secondary = p.secondary.and_then(beacon::effect);
                open.picks.beacon = Some((primary, secondary));
                if let Some(at) = bot.open_container().and_then(|c| c.position.as_ref()) {
                    self.beacons.insert([at.x, at.y, at.z], (primary, secondary));
                }
                Inbound::Move(Move::Beacon { primary, secondary })
            }
            ServerboundGamePacket::EditBook(p) => {
                book::edit(bot, p);
                Inbound::Handled
            }
            ServerboundGamePacket::RenameItem(p) => {
                if let Some(open) = self.open.as_mut() {
                    open.picks.rename = Some(p.name.clone()).filter(|n| !n.is_empty());
                }
                Inbound::Handled
            }
            ServerboundGamePacket::ContainerClose(p) if self.open.as_ref().is_some_and(|o| o.window.id == p.container_id) => {
                let tidy = self.open.as_ref().is_some_and(|o| matches!(o.window.layout, Layout::Station(Station::Trade | Station::Beacon)));
                self.open = None;
                Inbound::Close { tidy }
            }
            ServerboundGamePacket::ContainerClose(_) => Inbound::Handled,
            _ => Inbound::NotMine,
        }
    }

    pub fn poll(&mut self, bot: &Bot) -> Vec<ClientboundGamePacket> {
        if let Some(claim) = self.claim.take() {
            claim.settle(bot, &mut self.stacks);
        }
        let mut out = self.open_or_close(bot);
        if let Some(open) = self.open.as_mut().filter(|o| o.window.layout == Layout::Station(Station::Trade) && o.offers_sent != Some(self.trade.version)) {
            open.offers_sent = Some(self.trade.version);
            out.extend(self.trade.packet(bot, &mut self.stacks, open.window.id));
        }
        if let (Some(open), Some(container)) = (self.open.as_mut(), bot.open_container()) {
            let properties = match open.window.layout {
                Layout::Station(station) => station.properties(bot, &open.picks),
                _ => layout::properties(container, &bot.state().containers.data),
            };
            out.extend(open.window.diff_properties(properties));
        }
        let cursor = self.stacks.java_at(bot, Some(acacia_bot::items::SlotRef::Cursor));
        let crafted = bot.grid_recipe().and_then(|r| r.outputs.first()).map(|s| self.stacks.java(bot, s)).unwrap_or(ItemStack::Empty);
        // the table's grid is the one in use while it is open
        let crafting = if self.open.as_ref().is_some_and(|o| o.window.layout == Layout::Table) { Layout::Table } else { Layout::Player };
        let made = self.open.as_ref().and_then(|o| match o.window.layout {
            Layout::Station(Station::Trade) => Some(self.trade.result(bot, o.picks.selected)),
            Layout::Station(station) => Some(station.result_stack(bot, &o.picks)),
            _ => None,
        });
        let made = made.map(|stack| stack.map_or(ItemStack::Empty, |s| self.stacks.java(bot, &s)));
        for window in std::iter::once(&mut self.player).chain(self.open.as_mut().map(|o| &mut o.window)) {
            let layout = window.layout;
            let slots = (0..layout.len())
                .map(|i| match layout.slot(i) {
                    None if layout.result() == Some(i) && matches!(layout, Layout::Station(_)) => made.clone().unwrap_or_default(),
                    None if layout.result() == Some(i) && layout == crafting => crafted.clone(),
                    slot => self.stacks.java_at(bot, slot),
                })
                .collect();
            out.extend(window.diff(slots, &cursor));
        }
        if self.sent_cursor.as_ref() != Some(&cursor) {
            out.push(ClientboundGamePacket::SetCursorItem(ClientboundSetCursorItem { contents: cursor.clone() }));
            self.sent_cursor = Some(cursor);
        }
        let selected = bot.state().inventory.selected_hotbar_slot;
        if self.selected != Some(selected) {
            self.selected = Some(selected);
            out.push(ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot { slot: selected.into() }));
        }
        out
    }

    fn window(&mut self, java_id: i32) -> Option<&mut WindowSync> {
        if java_id == PLAYER_CONTAINER {
            return Some(&mut self.player);
        }
        self.open.as_mut().map(|o| &mut o.window).filter(|w| w.id == java_id)
    }

    /// Follows the Bedrock window: a newly filled one opens a Java screen, a gone one closes it.
    fn open_or_close(&mut self, bot: &Bot) -> Vec<ClientboundGamePacket> {
        let mut out = Vec::new();
        // contents follow the open in their own packet; Java's screen needs the slot count (a table has none)
        let now = bot
            .open_container()
            .filter(|c| !c.slots.is_empty() || c.window_type == WindowType::Workbench || Station::of(c.window_type).is_some());
        if let Some(open) = self.open.take_if(|o| now.is_none_or(|c| c.window_id != o.bedrock_id)) {
            out.push(ClientboundGamePacket::ContainerClose(ClientboundContainerClose { container_id: open.window.id }));
        }
        let Some(container) = now else {
            self.seen = None;
            return out;
        };
        if self.seen == Some(container.window_id) {
            return out;
        }
        self.seen = Some(container.window_id);
        let Some((menu_type, layout, title)) = layout::menu(container) else {
            tracing::debug!(window_type = ?container.window_type, slots = container.slots.len(), "container Java can't show");
            return out;
        };
        if matches!(layout, Layout::Station(Station::Stonecutter | Station::Smithing)) {
            out.push(recipes::update(bot));
        }
        self.last_java_id = self.last_java_id % 100 + 1;
        let title = match &container.title {
            Some(custom) if layout == Layout::Station(Station::Trade) => merchant::title(custom),
            Some(custom) => FormattedText::from(custom.as_str()),
            None => TranslatableComponent::new(title.to_owned(), Vec::new()).into(),
        };
        out.push(ClientboundGamePacket::OpenScreen(ClientboundOpenScreen { container_id: self.last_java_id, menu_type, title }));
        let window = WindowSync::new(self.last_java_id, layout);
        let beacon = container.position.as_ref().and_then(|at| self.beacons.get(&[at.x, at.y, at.z])).copied();
        self.open = Some(Open { bedrock_id: container.window_id, window, picks: Picks { beacon, ..Picks::default() }, offers_sent: None });
        out
    }
}
