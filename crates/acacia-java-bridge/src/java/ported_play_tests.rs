//! The container, HUD, chat and vitals packets of `java/ported.rs` against what the bridge sent before: azalea's
//! writers, frame for frame with the packet id. A text component is not byte-identical (azalea writes `{text: ..}`,
//! acacia vanilla's collapsed string tag), so those frames are compared as decoded bodies, and `legacy_text_is_the_same_runs`
//! checks that `§` codes mean the same.

use std::fmt::Debug;

use acacia_java_proto::{
    VarInt, Wire,
    item::Components,
    server::play::containers::{
        BossColor, BossEvent, BossFlags, BossOperation, BossOverlay, ClearTitles, ContainerClose, ContainerSetContent, ContainerSetData, ContainerSetSlot,
        DisplaySlot, ItemCost, MerchantOffer, MerchantOffers, NullableString, ObjectiveDisplay, ObjectiveMethod, OpenScreen, OptionalText, ResetScore,
        SetCursorItem, SetDisplayObjective, SetExperience, SetHealth, SetHeldSlot, SetObjective, SetScore, SetTitleText, SetTitlesAnimation, SystemChat,
    },
    text::{Color, Component, Content, NamedColor, NumberFormat, Style},
    types::ObjectiveRenderType,
};
use azalea_chat::{FormattedText, numbers::NumberFormat as AzaleaFormat};
use azalea_core::objectives::ObjectiveCriteria;
use azalea_protocol::packets::game::{
    ClientboundGamePacket,
    c_boss_event::{AddOperation, BossBarColor, BossBarOverlay, ClientboundBossEvent, Operation, Properties, Style as AzaleaStyle},
    c_clear_titles::ClientboundClearTitles,
    c_container_close::ClientboundContainerClose,
    c_container_set_content::ClientboundContainerSetContent,
    c_container_set_data::ClientboundContainerSetData,
    c_container_set_slot::ClientboundContainerSetSlot,
    c_merchant_offers::{ClientboundMerchantOffers, DataComponentExactPredicate, ItemCost as AzaleaCost, MerchantOffer as AzaleaOffer},
    c_open_screen::ClientboundOpenScreen,
    c_reset_score::ClientboundResetScore,
    c_set_cursor_item::ClientboundSetCursorItem,
    c_set_display_objective::{ClientboundSetDisplayObjective, DisplaySlot as AzaleaSlot},
    c_set_experience::ClientboundSetExperience,
    c_set_health::ClientboundSetHealth,
    c_set_held_slot::ClientboundSetHeldSlot,
    c_set_objective::{ClientboundSetObjective, Method},
    c_set_score::ClientboundSetScore,
    c_set_title_text::ClientboundSetTitleText,
    c_set_titles_animation::ClientboundSetTitlesAnimation,
    c_system_chat::ClientboundSystemChat,
};
use azalea_registry::{Registry, builtin::{ItemKind, MenuKind}};
use uuid::Uuid;

use super::ported_entity_tests::{azalea, frame};
use crate::{chat, items::azalea_tests::byte_identical};

/// Same id, same bytes.
fn same_bytes(old: ClientboundGamePacket, new: impl Into<super::io::Outgoing>) {
    assert_eq!(frame(new), azalea(old));
}

/// Same id, same body once decoded.
fn same_body<P: Wire + PartialEq + Debug>(old: ClientboundGamePacket, new: impl Into<super::io::Outgoing>) {
    let (old, new) = (azalea(old), frame(new));
    assert_eq!(old[0], new[0], "packet id");
    let read = |frame: &[u8]| {
        let mut body = &frame[1..];
        let packet = P::read(&mut body).unwrap();
        assert!(body.is_empty());
        packet
    };
    assert_eq!(read(&new), read(&old));
}

#[test]
fn vitals_and_window_scalars_are_unchanged() {
    same_bytes(ClientboundGamePacket::SetHealth(ClientboundSetHealth { health: 12.5, food: 17, saturation: 3.5 }), SetHealth { health: 12.5, food: VarInt(17), saturation: 3.5 });
    same_bytes(
        ClientboundGamePacket::SetExperience(ClientboundSetExperience { experience_progress: 0.25, experience_level: 130, total_experience: 0 }),
        SetExperience { progress: 0.25, level: VarInt(130), total: VarInt(0) },
    );
    same_bytes(ClientboundGamePacket::ContainerSetData(ClientboundContainerSetData { container_id: 3, id: 2, value: 200 }), ContainerSetData { container: VarInt(3), id: 2, value: 200 });
    same_bytes(ClientboundGamePacket::ContainerClose(ClientboundContainerClose { container_id: 3 }), ContainerClose { container: VarInt(3) });
    same_bytes(ClientboundGamePacket::SetHeldSlot(ClientboundSetHeldSlot { slot: 8 }), SetHeldSlot { slot: VarInt(8) });
}

#[test]
fn window_contents_are_unchanged() {
    let cases = byte_identical();
    let items: Vec<_> = cases.iter().map(|c| c.azalea.clone()).chain([azalea_inventory::ItemStack::Empty]).collect();
    let wire: Vec<_> = cases.iter().map(|c| Some(c.wire.clone())).chain([None]).collect();
    same_bytes(
        ClientboundGamePacket::ContainerSetContent(ClientboundContainerSetContent { container_id: 2, state_id: 300, items: items.clone(), carried_item: items[1].clone() }),
        ContainerSetContent { container: VarInt(2), state_id: VarInt(300), items: wire.clone(), carried: wire[1].clone() },
    );
    for (old, new) in items.into_iter().zip(wire) {
        same_bytes(
            ClientboundGamePacket::ContainerSetSlot(ClientboundContainerSetSlot { container_id: 2, state_id: 301, slot: 38, item_stack: old.clone() }),
            ContainerSetSlot { container: VarInt(2), state_id: VarInt(301), slot: 38, item: new.clone() },
        );
        same_bytes(ClientboundGamePacket::SetCursorItem(ClientboundSetCursorItem { contents: old }), SetCursorItem { item: new });
    }
}

#[test]
fn open_screen_and_offers() {
    let title = |key: &str| FormattedText::Translatable(azalea_chat::translatable_component::TranslatableComponent::new(key.to_owned(), Vec::new()));
    let menu = MenuKind::Generic9x3;
    let mut nbt = Vec::new();
    Component::translate("container.chest", Vec::new()).write(&mut nbt);
    let screen = OpenScreen { container: 4, menu: menu.to_u32() as i32, title: nbt };
    let old = azalea(ClientboundGamePacket::OpenScreen(ClientboundOpenScreen { container_id: 4, menu_type: menu, title: title("container.chest") }));
    let new = frame(screen);
    assert_eq!(old[..3], new[..3], "id, container, menu");
    assert_eq!(Component::read(&mut &old[3..]).unwrap(), Component::read(&mut &new[3..]).unwrap());

    let sword = byte_identical().into_iter().find(|c| c.label == "damage").unwrap();
    let emerald = |count| AzaleaCost { item: ItemKind::Emerald, count, components: DataComponentExactPredicate { expected: Vec::new() } };
    let wire_emerald = |count| ItemCost { item: ItemKind::Emerald.to_u32() as i32, count, components: Components::default() };
    let old_offer = |cost_b| AzaleaOffer {
        base_cost_a: emerald(7),
        result: sword.azalea.clone(),
        cost_b,
        out_of_stock: true,
        uses: 3,
        max_uses: 12,
        xp: 5,
        special_price_diff: 0,
        price_multiplier: 0.0,
        demand: 0,
    };
    let new_offer = |cost_b| MerchantOffer {
        cost_a: wire_emerald(7),
        result: Some(sword.wire.clone()),
        cost_b,
        out_of_stock: true,
        uses: 3,
        max_uses: 12,
        xp: 5,
        special_price: 0,
        price_multiplier: 0.0,
        demand: 0,
    };
    same_bytes(
        ClientboundGamePacket::MerchantOffers(ClientboundMerchantOffers {
            container_id: 4,
            offers: vec![old_offer(None), old_offer(Some(emerald(1)))],
            villager_level: 3,
            villager_xp: 70,
            show_progress: true,
            can_restock: true,
        }),
        MerchantOffers { container: 4, offers: vec![new_offer(None), new_offer(Some(wire_emerald(1)))], level: 3, xp: 70, show_progress: true, can_restock: true },
    );
}

#[test]
fn boss_bars_are_unchanged() {
    let id = Uuid::from_u128(0xacac_1a00_b055_0000_0000_0000_0000_0007);
    let old = |operation| ClientboundGamePacket::BossEvent(ClientboundBossEvent { id, operation });
    let new = |operation| BossEvent { id: id.as_u128(), operation };
    let flags = Properties { darken_screen: false, play_music: false, create_world_fog: false };
    same_body::<BossEvent>(
        old(Operation::Add(AddOperation { name: "Wither".into(), progress: 0.5, style: AzaleaStyle { color: BossBarColor::Red, overlay: BossBarOverlay::Notched10 }, properties: flags })),
        new(BossOperation::Add { name: "Wither".into(), progress: 0.5, color: BossColor::Red, overlay: BossOverlay::Notched10, flags: BossFlags::default() }),
    );
    same_bytes(old(Operation::Remove), new(BossOperation::Remove));
    same_bytes(old(Operation::UpdateProgress(0.75)), new(BossOperation::UpdateProgress(0.75)));
    same_bytes(
        old(Operation::UpdateStyle(AzaleaStyle { color: BossBarColor::Blue, overlay: BossBarOverlay::Notched20 })),
        new(BossOperation::UpdateStyle { color: BossColor::Blue, overlay: BossOverlay::Notched20 }),
    );
    same_body::<BossEvent>(old(Operation::UpdateName("Dragon".into())), new(BossOperation::UpdateName("Dragon".into())));
}

#[test]
fn titles_and_chat() {
    same_bytes(ClientboundGamePacket::SetTitlesAnimation(ClientboundSetTitlesAnimation { fade_in: 10, stay: 70, fade_out: 20 }), SetTitlesAnimation { fade_in: 10, stay: 70, fade_out: 20 });
    same_bytes(ClientboundGamePacket::ClearTitles(ClientboundClearTitles { reset_times: true }), ClearTitles { reset_times: true });
    same_body::<SetTitleText>(ClientboundGamePacket::SetTitleText(ClientboundSetTitleText { text: "Hello".into() }), SetTitleText { text: "Hello".into() });
    same_body::<SystemChat>(
        ClientboundGamePacket::SystemChat(ClientboundSystemChat { content: "<Bob> hi".into(), overlay: true }),
        SystemChat { content: "<Bob> hi".into(), overlay: true },
    );
}

#[test]
fn scoreboard_is_unchanged() {
    let objective = |method| ClientboundGamePacket::SetObjective(ClientboundSetObjective { objective_name: "kills".into(), method });
    same_body::<SetObjective>(
        objective(Method::Add { display_name: "Kills".into(), render_type: ObjectiveCriteria::Integer, number_format: AzaleaFormat::Blank }),
        SetObjective { objective: "kills".into(), method: ObjectiveMethod::Add(ObjectiveDisplay { name: "Kills".into(), render_type: ObjectiveRenderType::Integer, number_format: None }) },
    );
    same_bytes(objective(Method::Remove), SetObjective { objective: "kills".into(), method: ObjectiveMethod::Remove });
    let score = |old_format, display: Option<&str>, new_format| {
        let old = ClientboundSetScore {
            owner: "b3".into(),
            objective_name: "kills".into(),
            score: -7i32 as u32,
            display: display.map(FormattedText::from),
            number_format: old_format,
        };
        let new = SetScore { owner: "b3".into(), objective: "kills".into(), score: VarInt(-7), display: OptionalText(display.map(Component::from)), number_format: new_format };
        (old, new)
    };
    let (old, new) = score(None, None, None);
    same_bytes(ClientboundGamePacket::SetScore(old), new);
    let (old, new) = score(Some(AzaleaFormat::Fixed { value: "7".into() }), Some("Alice"), Some(NumberFormat::Fixed("7".into())));
    same_body::<SetScore>(ClientboundGamePacket::SetScore(old), new);
    same_bytes(
        ClientboundGamePacket::ResetScore(ClientboundResetScore { owner: "b3".into(), objective_name: Some("kills".into()) }),
        ResetScore { owner: "b3".into(), objective: NullableString(Some("kills".into())) },
    );
    for (old, new) in [(AzaleaSlot::Sidebar, DisplaySlot::Sidebar), (AzaleaSlot::List, DisplaySlot::List), (AzaleaSlot::BelowName, DisplaySlot::BelowName)] {
        same_bytes(
            ClientboundGamePacket::SetDisplayObjective(ClientboundSetDisplayObjective { slot: old, objective_name: "kills".into() }),
            SetDisplayObjective { slot: new, objective: "kills".into() },
        );
    }
}

type Runs = Vec<(String, Style)>;

/// Text with its inherited style, empty runs dropped: what the client draws.
fn runs(c: &Component, parent: &Style) -> Runs {
    let style = Style {
        color: c.style.color.or(parent.color),
        bold: c.style.bold.or(parent.bold),
        italic: c.style.italic.or(parent.italic),
        underlined: c.style.underlined.or(parent.underlined),
        strikethrough: c.style.strikethrough.or(parent.strikethrough),
        obfuscated: c.style.obfuscated.or(parent.obfuscated),
    };
    let mut out = Runs::new();
    match &c.content {
        Content::Text(t) if !t.is_empty() => out.push((t.clone(), style.clone())),
        Content::Text(_) => {}
        Content::Translatable { key, args, .. } => {
            out.push((format!("<{key}>"), style.clone()));
            out.extend(args.iter().flat_map(|a| runs(a, &style)));
        }
    }
    out.extend(c.extra.iter().flat_map(|e| runs(e, &style)));
    out
}

/// azalea sent `§` codes as literal text, which the client's font then formats; acacia turns them into styles. The
/// client draws the same: each run's colour and flags are what the codes before it set.
#[test]
fn legacy_codes_become_the_styles_the_client_draws() {
    let style = |color: Option<NamedColor>, bold: Option<bool>| Style { color: color.map(Color::Named), bold, ..Style::default() };
    let drawn = |text: &str| runs(&chat::coloured(text), &Style::default());
    assert_eq!(drawn("plain"), [("plain".into(), Style::default())]);
    assert_eq!(drawn("§aGreen text"), [("Green text".into(), style(Some(NamedColor::Green), None))]);
    assert_eq!(drawn("§c§lBold red"), [("Bold red".into(), style(Some(NamedColor::Red), Some(true)))]);
    assert_eq!(drawn("a§lb§rc"), [("a".into(), Style::default()), ("b".into(), style(None, Some(true))), ("c".into(), Style::default())]);
    assert_eq!(drawn("§zbad code")[0].0, "bad code", "an unknown code is dropped with its §");
    assert_eq!(drawn("§ctrailing §")[0].0, "trailing ", "a lone § at the end vanishes");
    assert!(drawn("§7§oitalic §fwhite").iter().all(|(text, _)| !text.contains('§')));
}
