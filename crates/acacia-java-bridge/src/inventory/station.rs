//! Workstation screens: the Java menu and slot order of each, and what a Java client picks there that Bedrock
//! never sees as slots (anvil text, the stonecutter's and loom's selected result, the trade being made).

use acacia_bot::{
    Bot,
    items::{SlotRef, ui},
    proto::types::WindowType,
    state::ItemStack as BedrockStack,
    workstation::AnvilCost,
};
use azalea_registry::builtin::MenuKind;

use super::{beacon, brewing};
use crate::items::{components::java_enchantment_id, trims};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Station {
    Anvil,
    Enchanting,
    Smithing,
    Grindstone,
    Stonecutter,
    Loom,
    Cartography,
    Brewing,
    Beacon,
    Trade,
}

/// What the Java client chose at the open station.
#[derive(Default, Clone)]
pub struct Picks {
    /// The anvil's text box; `None` until the client sends one.
    pub rename: Option<String>,
    /// The stonecutter's recipe or the loom's pattern, as an index into the choices acacia lists; a trade's index
    /// into the Bedrock offer list.
    pub selected: Option<usize>,
    /// Whether the selected trade's goods carry NBT (they then never merge onto a cursor stack).
    pub tagged: bool,
    /// A beacon's powers as last confirmed here, for when BDS sends none.
    pub beacon: Option<beacon::Powers>,
}

/// The anvil's "too expensive" threshold: Java shows it from this cost on.
const TOO_EXPENSIVE: u16 = 40;

impl Station {
    pub fn of(window: WindowType) -> Option<Self> {
        Some(match window {
            WindowType::Anvil => Station::Anvil,
            WindowType::Enchantment => Station::Enchanting,
            WindowType::SmithingTable => Station::Smithing,
            WindowType::Grindstone => Station::Grindstone,
            WindowType::Stonecutter => Station::Stonecutter,
            WindowType::Loom => Station::Loom,
            WindowType::Cartography => Station::Cartography,
            WindowType::BrewingStand => Station::Brewing,
            WindowType::Beacon => Station::Beacon,
            WindowType::Trading => Station::Trade,
            _ => return None,
        })
    }

    pub fn menu(self) -> (MenuKind, &'static str) {
        match self {
            Station::Anvil => (MenuKind::Anvil, "container.repair"),
            Station::Enchanting => (MenuKind::Enchantment, "container.enchant"),
            Station::Smithing => (MenuKind::Smithing, "container.upgrade"),
            Station::Grindstone => (MenuKind::Grindstone, "container.grindstone_title"),
            Station::Stonecutter => (MenuKind::Stonecutter, "container.stonecutter"),
            Station::Loom => (MenuKind::Loom, "container.loom"),
            Station::Cartography => (MenuKind::CartographyTable, "container.cartography_table"),
            Station::Brewing => (MenuKind::BrewingStand, "container.brewing"),
            Station::Beacon => (MenuKind::Beacon, "block.minecraft.beacon"),
            Station::Trade => (MenuKind::Merchant, "entity.minecraft.villager"),
        }
    }

    /// The acacia slot behind each input slot, in Java's slot order.
    fn inputs(self) -> &'static [SlotRef] {
        use SlotRef::{Container, Ui};
        match self {
            Station::Anvil => &[Ui(ui::ANVIL_INPUT), Ui(ui::ANVIL_MATERIAL)],
            Station::Enchanting => &[Ui(ui::ENCHANTING_INPUT), Ui(ui::ENCHANTING_LAPIS)],
            Station::Smithing => &[Ui(ui::SMITHING_TEMPLATE), Ui(ui::SMITHING_INPUT), Ui(ui::SMITHING_MATERIAL)],
            Station::Grindstone => &[Ui(ui::GRINDSTONE_INPUT), Ui(ui::GRINDSTONE_ADDITIONAL)],
            Station::Stonecutter => &[Ui(ui::STONECUTTER_INPUT)],
            Station::Loom => &[Ui(ui::LOOM_BANNER), Ui(ui::LOOM_DYE), Ui(ui::LOOM_PATTERN)],
            Station::Cartography => &[Ui(ui::CARTOGRAPHY_INPUT), Ui(ui::CARTOGRAPHY_ADDITIONAL)],
            Station::Brewing => &[Container(1), Container(2), Container(3), Container(0), Container(4)],
            Station::Beacon => &[Ui(ui::BEACON_PAYMENT)],
            Station::Trade => &[Ui(ui::TRADE_INGREDIENT_1), Ui(ui::TRADE_INGREDIENT_2)],
        }
    }

    /// Whether the screen has a result slot, right after the inputs.
    fn has_result(self) -> bool {
        !matches!(self, Station::Enchanting | Station::Brewing | Station::Beacon)
    }

    pub fn result(self) -> Option<i16> {
        self.has_result().then_some(self.inputs().len() as i16)
    }

    /// Slots before the player's inventory.
    fn own_slots(self) -> i16 {
        self.inputs().len() as i16 + i16::from(self.has_result())
    }

    pub fn len(self) -> i16 {
        self.own_slots() + 36
    }

    /// `None` for the result slot and slots out of range.
    pub fn slot(self, java: i16) -> Option<SlotRef> {
        let own = self.own_slots();
        if let Some(&slot) = usize::try_from(java).ok().and_then(|i| self.inputs().get(i)) {
            return Some(slot);
        }
        match u8::try_from(java.checked_sub(own)?).ok()? {
            p @ 0..=26 => Some(SlotRef::Main(9 + p)),
            p @ 27..=35 => Some(SlotRef::Main(p - 27)),
            _ => None,
        }
    }

    /// Where a shift-click on an inventory stack goes: the first input slot that is free and takes it (the
    /// enchanting table's lapis slot for lapis, the smithing table's template slot for templates, a stand's
    /// bottle slots for potions and its fuel slot for blaze powder).
    pub fn quick_target(self, bot: &Bot, stack: &BedrockStack) -> Option<SlotRef> {
        let name = bot.state().items.name(stack.network_id).unwrap_or_default();
        let free = |slot: &&SlotRef| slot.stack(bot.state()).is_none_or(BedrockStack::is_empty);
        let inputs = self.inputs();
        let wanted = |slot: &&SlotRef| match self {
            Station::Enchanting => (**slot == SlotRef::Ui(ui::ENCHANTING_LAPIS)) == name.ends_with("lapis_lazuli"),
            Station::Smithing => (**slot == SlotRef::Ui(ui::SMITHING_TEMPLATE)) == name.ends_with("_smithing_template"),
            Station::Brewing => brewing::takes(inputs.iter().position(|s| s == *slot), name),
            _ => true,
        };
        inputs.iter().filter(wanted).find(free).copied()
    }

    /// What the result slot holds now; a trade's is the trade book's (`merchant::TradeBook::result`).
    pub fn result_stack(self, bot: &Bot, picks: &Picks) -> Option<BedrockStack> {
        match self {
            Station::Anvil => bot.station_result(picks.rename.as_deref()),
            Station::Smithing => smithing_result(bot),
            Station::Grindstone | Station::Cartography => bot.station_result(None),
            Station::Stonecutter => Some(bot.stonecutter_choices().get(picks.selected?)?.1.clone()),
            Station::Loom => bot.loom_result(bot.loom_choices().get(picks.selected?)?),
            Station::Enchanting | Station::Brewing | Station::Beacon | Station::Trade => None,
        }
    }

    /// Java's window properties (`DataSlot`s) of the screen.
    pub fn properties(self, bot: &Bot, picks: &Picks) -> Vec<(u16, u16)> {
        match self {
            Station::Anvil => {
                let cost = match bot.anvil_cost(picks.rename.as_deref()) {
                    // creative pays any cost, and Java's screen shows it whole (survival costs stay under 40)
                    Some(AnvilCost::Levels(n) | AnvilCost::Short(n)) => n.clamp(0, i32::from(u16::MAX)) as u16,
                    Some(AnvilCost::TooExpensive) => TOO_EXPENSIVE,
                    None => 0,
                };
                vec![(0, cost)]
            }
            Station::Stonecutter | Station::Loom => vec![(0, picks.selected.map_or(u16::MAX, |i| i as u16))],
            Station::Enchanting => enchanting_properties(bot),
            Station::Brewing => brewing::properties(&bot.state().containers.data),
            Station::Beacon => beacon::properties(bot, picks.beacon),
            _ => Vec::new(),
        }
    }
}

/// The smithing result, with the trim when the template and material make one (acacia predicts the armor unchanged).
fn smithing_result(bot: &Bot) -> Option<BedrockStack> {
    let result = bot.station_result(None)?;
    let name = |slot| SlotRef::Ui(slot).stack(bot.state()).and_then(|s| bot.state().items.name(s.network_id));
    let trimmed = || trims::trimmed(&result, name(ui::SMITHING_INPUT)?, name(ui::SMITHING_TEMPLATE)?, name(ui::SMITHING_MATERIAL)?);
    Some(trimmed().unwrap_or(result))
}

/// Costs of the three options, the table's seed, then each option's clue enchantment and level (-1 as a short
/// for none).
fn enchanting_properties(bot: &Bot) -> Vec<(u16, u16)> {
    let costs = bot.enchant_costs();
    let mut props = Vec::new();
    for i in 0..3 {
        let (cost, hint) = costs.get(i).copied().unwrap_or((0, None));
        let clue = hint.and_then(|(id, level)| Some((java_enchantment_id(i16::from(id))?, level)));
        props.push((i as u16, u16::from(cost)));
        props.push((4 + i as u16, clue.map_or(u16::MAX, |(id, _)| id as u16)));
        props.push((7 + i as u16, clue.map_or(u16::MAX, |(_, level)| u16::from(level))));
    }
    props.push((3, enchant_seed(&bot.enchant_names())));
    props
}

/// Java draws the galactic text on the options from the table's seed; Bedrock sends the words themselves, so the
/// seed is a hash of them (16 bits: a window property is a short). The same options give the same text.
fn enchant_seed(names: &[String]) -> u16 {
    let hash = names.iter().flat_map(|n| n.bytes().chain([0])).fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    ((hash >> 16) ^ hash) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_then_result_then_main_then_hotbar() {
        assert_eq!(Station::Anvil.slot(0), Some(SlotRef::Ui(ui::ANVIL_INPUT)));
        assert_eq!(Station::Anvil.slot(2), None);
        assert_eq!(Station::Anvil.slot(3), Some(SlotRef::Main(9)));
        assert_eq!(Station::Anvil.slot(38), Some(SlotRef::Main(8)));
        assert_eq!(Station::Anvil.slot(39), None);
        assert_eq!(Station::Anvil.len(), 39);
    }

    #[test]
    fn smithing_slots_follow_javas_order() {
        assert_eq!(Station::Smithing.slot(0), Some(SlotRef::Ui(ui::SMITHING_TEMPLATE)));
        assert_eq!(Station::Smithing.slot(1), Some(SlotRef::Ui(ui::SMITHING_INPUT)));
        assert_eq!(Station::Smithing.result(), Some(3));
        assert_eq!(Station::Smithing.len(), 40);
    }

    #[test]
    fn enchant_seed_follows_the_option_words() {
        let a = vec!["abc".to_owned(), "def".to_owned()];
        assert_eq!(enchant_seed(&a), enchant_seed(&a.clone()));
        assert_ne!(enchant_seed(&a), enchant_seed(&["abc".to_owned(), "deg".to_owned()]));
    }

    #[test]
    fn enchanting_has_no_result() {
        assert_eq!(Station::Enchanting.result(), None);
        assert_eq!(Station::Enchanting.slot(2), Some(SlotRef::Main(9)));
        assert_eq!(Station::Enchanting.len(), 38);
    }

    #[test]
    fn brewing_slots_are_bottles_then_ingredient_then_fuel() {
        assert_eq!(Station::Brewing.slot(0), Some(SlotRef::Container(1)));
        assert_eq!(Station::Brewing.slot(3), Some(SlotRef::Container(0)));
        assert_eq!(Station::Brewing.slot(4), Some(SlotRef::Container(4)));
        assert_eq!(Station::Brewing.slot(5), Some(SlotRef::Main(9)));
        assert_eq!(Station::Brewing.len(), 41);
    }

    #[test]
    fn beacon_and_trade_layouts() {
        assert_eq!(Station::Beacon.slot(0), Some(SlotRef::Ui(ui::BEACON_PAYMENT)));
        assert_eq!(Station::Beacon.len(), 37);
        assert_eq!(Station::Trade.result(), Some(2));
        assert_eq!(Station::Trade.slot(3), Some(SlotRef::Main(9)));
        assert_eq!(Station::Trade.len(), 39);
    }
}
