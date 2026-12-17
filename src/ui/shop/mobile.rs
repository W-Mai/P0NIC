//! Compact shop studio. The six-slot board and inspector share a row on
//! phones in landscape and stack in portrait. Only the description scrolls.
use super::*;
use crate::data::weapon_transform_tag;
use crate::ui::circuit::drag::{self, Board, RingCell, drag_outline};
use crate::ui::circuit::{
    SYNERGY_PILLS, ring_slot_phrase, slot_linked_to_selected, slot_telemetry_line,
};
use mirui::ui::layout::FlexDirection;

const fn paragraph() -> ParagraphStyle {
    let mut style = ParagraphStyle::new().with_align(TextAlign::Start);
    style.line_height = Some(Fixed::from_int(15));
    style
}
const DETAIL: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: paragraph(),
};

fn tab(game: &GameHandle, gear: bool) {
    if gear {
        if item(game).is_none() && item_count(game) > 0 {
            game.select_owned_item(0);
        }
    } else if item(game).is_some() {
        game.tap_ring_slot(0);
    }
}

fn sell_current(game: &GameHandle, gear: bool) {
    if gear {
        game.sell_selected_item();
    } else {
        game.sell_ring_slot(selected(game));
    }
}

pub(super) fn toast(game: &GameHandle) -> String {
    let (badge, name, details, _) =
        crate::ui::arena::toast_parts(game.toasts()[0], game.lang(), game.input_mode());
    format!("{badge}  {name}  {details}")
}

fn flow(game: &GameHandle) -> String {
    if let Some(i) = item(game) {
        return item_stats_line_at(game, i).replace(" | ", "\n");
    }
    let s = selected(game);
    let (text, _) = ring_slot_signal_flow(game, s);
    text.replace(" | ", "\n")
        .replace("  +  ", "\n")
        .replace(" <- ", "\n")
}

fn is_selected(game: &GameHandle, slot: usize) -> bool {
    item(game).map_or(selected(game) == slot, |i| {
        i % ITEMS_PER_PAGE_COMPACT == slot
    })
}

pub(super) struct Metrics {
    pub(super) header: i32,
    pub(super) workbench: i32,
    pub(super) card: i32,
    pub(super) action: i32,
    pub(super) route: i32,
    pub(super) footer: i32,
    studio: i32,
}

/// Both tabs use the same outer margins. Give extra vertical room to the
/// touch targets first, then to each offer's stats and set progress.
pub(super) fn metrics() -> Metrics {
    let available = crate::ui::safe_area::current().content_height();
    let (header, workbench, action, route, footer) = if available >= 320 {
        (32, 28, 28, 30, 34)
    } else {
        (20, 20, 20, 22, 24)
    };
    // Two nested 4px insets at both ends, plus two gaps between the three bands.
    let studio = available - 6 * theme::GAP_XS - header - footer;
    let grid = studio - workbench - route - 2 * theme::GAP_XS;
    let card = ((grid - theme::GAP_SM) / 2).clamp(48, 220);
    Metrics {
        header,
        workbench,
        card,
        action,
        route,
        footer,
        studio: studio.clamp(138, 560),
    }
}

pub(super) fn narrow() -> bool {
    crate::ui::safe_area::current().content_width() < 380
}

pub(super) fn large_art() -> bool {
    metrics().card >= 148
}

pub(super) fn title_font() -> u16 {
    if large_art() && crate::ui::safe_area::current().content_width() >= 500 {
        theme::TEXT_BODY
    } else {
        theme::TEXT_CAPTION
    }
}

pub(super) fn offer_frame() -> [i32; 3] {
    if !large_art() {
        return [SLOT_COMPACT, 3, 3];
    }
    let width = crate::ui::safe_area::current().content_width();
    let card = (width - 4 * theme::GAP_XS - theme::GAP_SM) / COMPACT_COLS;
    let side = (metrics().card - 118).clamp(30, 84);
    [side, (card - side) / 2, 31]
}

fn side_by_side() -> bool {
    let safe = crate::ui::safe_area::current();
    metrics().studio < 340
        || (safe.content_width() >= 600 && safe.content_width() >= safe.content_height())
}

pub(super) fn small_inspector() -> bool {
    side_by_side() && crate::ui::safe_area::current().content_width() < 440
}

fn tile_width() -> i32 {
    let width = crate::ui::safe_area::current().content_width() - 4 * theme::GAP_XS;
    let board = if side_by_side() {
        (width - 6) / 2
    } else {
        width
    };
    (board - 4) / 2
}

fn tile_height() -> i32 {
    let h = if side_by_side() {
        metrics().studio
    } else {
        (metrics().studio - 6) / 2
    };
    (h - 26 - 3 * theme::GAP_XS) / 3
}

fn tile_art() -> i32 {
    let tile = tile_height();
    if tile_width() < 116 {
        18
    } else {
        (tile - 12).clamp(22, 52).min(tile_width() / 4)
    }
}

pub(super) fn offer_tags(game: &GameHandle, index: usize) -> String {
    let tier = offer_tier(game.offers()[index]).max(1);
    let set = offer_set_badge(game, index).0;
    let meta = offer_meta_badge(game, index).0;
    if meta.is_empty() {
        format!("T{tier} · {set}")
    } else {
        format!("T{tier} · {set} · {meta}")
    }
}

fn item(game: &GameHandle) -> Option<usize> {
    game.selected_item_index().filter(|&i| i < item_count(game))
}

fn selected(game: &GameHandle) -> usize {
    usize::from(game.selected_ring_slot().unwrap_or(0)).min(5)
}

fn page_start(index: usize) -> usize {
    index / ITEMS_PER_PAGE_COMPACT * ITEMS_PER_PAGE_COMPACT
}

fn gear_index(game: &GameHandle, slot: usize) -> Option<usize> {
    let i = page_start(item(game)?) + slot;
    (i < item_count(game)).then_some(i)
}

fn step_page(game: &GameHandle, forward: bool) {
    let Some(i) = item(game) else { return };
    let count = item_page_count(game, ITEMS_PER_PAGE_COMPACT);
    let page = i / ITEMS_PER_PAGE_COMPACT;
    let next = (page + if forward { 1 } else { count - 1 }) % count;
    game.select_owned_item(next * ITEMS_PER_PAGE_COMPACT);
}

fn art_live(g: &Game) -> bool {
    g.screen == Screen::Arena
        && g.hud.phase == Phase::Shop
        && g.route_picker.is_none()
        && shop_tab() == 1
        && compact()
}

fn art(g: &Game, slot: u8) -> Option<SlotEntryData> {
    let s = usize::from(slot);
    let (kind, tier) = if let Some(i) = g.selected_item_index {
        let it = g.items.get(page_start(i) + s)?;
        (EntryKind::Item(it.def), it.tier)
    } else {
        let r = g.ring_slots[s];
        let kind = match r.kind {
            RingSlotKind::Middleware(id) => EntryKind::Middleware(id),
            RingSlotKind::Weapon(id) => EntryKind::Weapon(id),
            RingSlotKind::Empty => return None,
        };
        (kind, r.tier)
    };
    Some(SlotEntryData {
        kind,
        tier,
        met: true,
        picked: false,
    })
}

fn links(game: &GameHandle) -> String {
    let hud = game.hud();
    let mut out = if hud.ring_closed_loop {
        i18n::CLOSED_LOOP.get().to_string()
    } else {
        format!(
            "{} {}/4",
            i18n::RING_LINKS_PROGRESS.get(),
            hud.ring_link_count.min(4)
        )
    };
    let idle = unlinked_middleware_count(game);
    if idle > 0 {
        out.push_str(&format!("  ·  {} {idle}", i18n::RING_UNLINKED.get()));
    }
    if hud.oom_disaster_resonance {
        out.push_str("  ·  ");
        out.push_str(i18n::SYN_OOM_160.get());
    }
    for &(bit, label, _) in SYNERGY_PILLS {
        if hud.ring_active_flags & bit != 0 {
            out.push_str("  ·  ");
            out.push_str(label.get());
        }
    }
    out
}

// The focused module and owned gear both participate in three-piece
// transformations. Keep the effect readable even on a one-line tile.
fn set_detail(game: &GameHandle) -> String {
    let tag = if let Some(i) = item(game) {
        let Some(it) = game.items().get(i).copied() else {
            return String::new();
        };
        item_transform_tag(it.def)
    } else {
        match game.ring_slots()[selected(game)].kind {
            RingSlotKind::Weapon(id) => weapon_transform_tag(id),
            RingSlotKind::Middleware(id) => Some(id.def().tag),
            RingSlotKind::Empty => return String::new(),
        }
    };
    let Some(tag) = tag else {
        return String::new();
    };
    let hud = game.hud();
    let count = if hud.transformations & tag.bit() != 0 {
        3
    } else {
        hud.tag_counts[tag as usize].min(3)
    };
    let def = tag.def();
    format!(
        "{} {count}/3\n{}",
        i18n::phrase(def.name).get(),
        i18n::phrase(def.desc).get()
    )
}

fn stats(game: &GameHandle) -> String {
    let s = selected(game);
    let core = ring_slot_core_stats(game, s);
    if !ring_slot_occupied(game, s) {
        return core;
    }
    let tag = ring_slot_tag_phrase(game, s).get();
    if ring_slot_is_middleware(game, s) {
        format!(
            "{tag}  ·  {}  ·  {core}",
            ring_slot_scope_phrase(game, s).get()
        )
    } else {
        format!("{tag}  ·  {core}")
    }
}

#[compose]
pub(super) fn mobile_studio(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(metrics().studio) },
            direction: ${ if side_by_side() { FlexDirection::Row } else { FlexDirection::Column } },
            gap: 6,
            align: AlignItems::Stretch
        ) {
            Column (grow: 1, min_width: 0, min_height: 0, gap: 4, align: AlignItems::Stretch) {
                board_header (game.clone())
                walk ${ 0..3usize } with row by row {
                    Row (
                        width: Dimension::FULL,
                        grow: 1,
                        min_height: 0,
                        gap: 4,
                        align: AlignItems::Stretch
                    ) {
                        module_card (game.clone(), row * 2)
                        module_card (game.clone(), row * 2 + 1)
                    }
                }
            }
            inspector (game.clone())
        }
    }
}

#[compose]
fn board_header(game: model!(Game)) -> Entity {
    ui! {
        Row (
            height: Dimension::px(26),
            width: Dimension::FULL,
            gap: 4,
            shrink: 0,
            align: AlignItems::Stretch
        ) {
            View (
                width: Dimension::px(46),
                justify: JustifyContent::Center,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Quiet,
                    accent: theme::METER_SHIELD,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: OFFER_ACTION,
                    text_color: theme::METER_SHIELD,
                    text: ${ Phrase::new("Try", "试排") }
                )
            } on Tap { game.update(|g| g.plan_open(None)); }
            View (
                width: Dimension::px(40),
                visible: ${ game.undo_order().is_some() },
                justify: JustifyContent::Center,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Quiet,
                    accent: theme::COIN,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: OFFER_ACTION,
                    text_color: theme::COIN,
                    text: ${ Phrase::new("Undo", "撤销") }
                )
            } on Tap { game.update(Game::undo_swap); }
            View (
                grow: 1,
                min_width: 0,
                justify: JustifyContent::Center,
                align: AlignItems::Center,
                border_width: 1,
                border_color: ${ if item(&game).is_none() { theme::METER_SHIELD } else { theme::EDGE_SOFT } }
            ) [
                Surface {
                    skin: Skin::Quiet,
                    accent: theme::METER_SHIELD,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: OFFER_ACTION,
                    text_color: ${
                        if item(&game).is_none() {
                            theme::METER_SHIELD
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ format!("{} {}/6", i18n::RING_CIRCUIT.get(), occupied_ring_count(& game)) },
                    capacity: 40
                )
            } on Tap { tab(&game, false); }
            View (
                grow: 1,
                min_width: 0,
                justify: JustifyContent::Center,
                align: AlignItems::Center,
                border_width: 1,
                border_color: ${ if item(&game).is_some() { theme::COIN } else { theme::EDGE_SOFT } }
            ) [
                Surface {
                    skin: Skin::Quiet,
                    accent: theme::COIN,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: OFFER_ACTION,
                    text_color: ${ if item(&game).is_some() { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                    text: ${ format!("{} {}", i18n::OWNED_ITEMS_LABEL.get(), item_count(& game)) },
                    capacity: 36
                )
            } on Tap { tab(&game, true); }
        }
    }
}

fn accent(game: &GameHandle, s: usize) -> ColorToken {
    if let Some(i) = item(game) {
        return match gear_index(game, s) {
            Some(idx) if idx == i => theme::COIN,
            Some(idx) => theme::tier(item_tier_at(game, idx)),
            None => theme::EDGE_SOFT,
        };
    }
    if selected(game) == s {
        theme::COIN
    } else if slot_linked_to_selected(game, s) {
        theme::METER_SHIELD
    } else if ring_slot_occupied(game, s) {
        theme::tier(game.ring_slots()[s].tier)
    } else {
        theme::EDGE_SOFT
    }
}

fn title(game: &GameHandle, s: usize) -> String {
    if item(game).is_some() {
        return gear_index(game, s)
            .and_then(|i| game.items().get(i).copied())
            .map(|it| i18n::phrase(it.def.def().name).get().to_string())
            .unwrap_or_default();
    }
    format!(
        "#{} {}",
        s + 1,
        ring_slot_phrase(game.ring_slots()[s]).get()
    )
}

fn readout(game: &GameHandle, s: usize) -> (String, ColorToken) {
    if item(game).is_some() {
        return gear_index(game, s).map_or((String::new(), theme::EDGE), |i| {
            item_primary_stat_at(game, i)
        });
    }
    slot_telemetry_line(game, s)
}

#[compose]
fn module_card(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Row (
            grow: 1,
            min_width: 0,
            min_height: 0,
            padding: 3,
            direction: ${ if tile_width() < 116 { FlexDirection::Column } else { FlexDirection::Row } },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            gap: 2
        ) [
            Surface {
                skin: Skin::Card,
                accent: ColorToken::Primary,
            },
            CardSlot {
                slot: slot as u8,
                live: art_live,
            },
            CardEntry {
                slot: slot as u8,
                resolve: art,
            },
            InteractionFeedback,
            RingCell {
                board: Board::Cards,
                slot: slot as u8,
            },
        ] {
            View (
                visible: ${ is_selected(&game, slot) },
                position: Position::Absolute,
                left: 0,
                top: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface {
                    skin: Skin::CardSelected,
                    accent: theme::COIN,
                },
                IgnoreHitTest,
            ]
            View (
                visible: ${ tile_width() >= 116 },
                width: Dimension::px(3),
                height: Dimension::FULL,
                shrink: 0,
                bg_color: ${ accent(&game, slot) }
            ) [
                IgnoreHitTest,
            ]
            View (
                width: ${ Dimension::px(tile_art()) },
                height: ${ Dimension::px(tile_art()) },
                shrink: 0,
                visible: ${
                    gear_index(&game, slot).is_some()
                        || (item(&game).is_none() && ring_slot_occupied(&game, slot))
                }
            ) [
                IgnoreHitTest,
            ] {
                card_model_fitted (game.clone(), slot as u8, Some(art), ${ [tile_art(), 0, 0] })
            }
            Text (
                visible: ${ tile_width() < 116 },
                style: OFFER_ACTION,
                width: Dimension::FULL,
                height: 16,
                text: ${ title(&game, slot) },
                capacity: 128
            )
            Column (
                visible: ${ tile_width() >= 116 },
                grow: 1,
                min_width: 0,
                justify: JustifyContent::Center,
                align: AlignItems::Stretch
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    style: OFFER_ACTION,
                    height: Dimension::px(16),
                    text: ${ title(&game, slot) },
                    capacity: 128
                )
                Text (
                    style: OFFER_NOTE_3LINE,
                    height: ${ Dimension::px(((tile_height() - 24) / 16).clamp(1, 3) * 16) },
                    text_color: ${ readout(&game, slot).1 },
                    text: ${ readout(&game, slot).0 },
                    capacity: 512
                )
            }
            drag_outline (game.clone(), slot, true)
        }
            on DragStart(drag::begin::callback(game.clone()))
            on DragMove(drag::preview::callback(game.clone()))
            on DragEnd(drag::drop_slot::callback(game.clone()))
            on DragCancel { game.update(|g| g.ring_drag = None); }
            on Tap {
                if let Some(i) = gear_index(&game, slot) {
                    game.select_owned_item(i);
                } else if item(&game).is_none() {
                    game.tap_ring_slot(slot);
                }
            }
    }
}

fn heading(game: &GameHandle) -> String {
    if let Some(i) = item(game) {
        item_header_at(game, i)
    } else {
        ring_slot_header(game, selected(game))
    }
}

#[compose]
fn inspector(game: model!(Game)) -> Entity {
    ui! {
        Column (
            grow: 1,
            min_width: 0,
            min_height: 0,
            padding: 6,
            gap: 3,
            align: AlignItems::Stretch,
            container: true
        ) [
            Surface {
                skin: Skin::Card,
                accent: theme::METER_SHIELD,
            },
        ] {
            Row (
                height: Dimension::px(24),
                shrink: 0,
                gap: 4,
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                visible: ${ item(&game).is_some() && item_page_count(&game, ITEMS_PER_PAGE_COMPACT) > 1 }
            ) {
                View (
                    width: Dimension::px(42),
                    height: Dimension::FULL,
                    justify: JustifyContent::Center,
                    align: AlignItems::Center
                ) [
                    Surface {
                        skin: Skin::Quiet,
                        accent: theme::COIN,
                    },
                    InteractionFeedback,
                ] {
                    Text (style: OFFER_ACTION, text: "<")
                } on Tap { step_page(&game, false); }
                Text (
                    style: OFFER_ACTION,
                    text_color: theme::COIN,
                    text: ${
                        format!(
                            "{} / {}", item(& game).unwrap_or(0) / ITEMS_PER_PAGE_COMPACT + 1,
                            item_page_count(& game, ITEMS_PER_PAGE_COMPACT)
                        )
                    },
                    capacity: 20
                )
                View (
                    width: Dimension::px(42),
                    height: Dimension::FULL,
                    justify: JustifyContent::Center,
                    align: AlignItems::Center
                ) [
                    Surface {
                        skin: Skin::Quiet,
                        accent: theme::COIN,
                    },
                    InteractionFeedback,
                ] {
                    Text (style: OFFER_ACTION, text: ">")
                } on Tap { step_page(&game, true); }
            }
            Scroll (grow: 1, min_height: 0, width: Dimension::FULL, clip_children: true) {
                Column (
                    width: Dimension::FULL,
                    height: Dimension::Content,
                    gap: 2,
                    align: AlignItems::Stretch,
                    shrink: 0
                ) {
                    Text (
                        style: CAPTION_START,
                        font_size: theme::TEXT_BODY,
                        text_color: theme::COIN,
                        text: ${ heading(&game) },
                        capacity: 192
                    )
                    Text (
                        style: CAPTION_START,
                        visible: ${ item(&game).is_none() && ring_slot_occupied(&game, selected(&game)) },
                        text_color: ColorToken::OnSurface,
                        text: ${ stats(&game) },
                        capacity: 256
                    )
                    View (
                        width: Dimension::FULL,
                        height: Dimension::px(1),
                        bg_color: theme::EDGE_SOFT
                    )
                    Text (
                        style: DETAIL,
                        visible: ${ crate::ui::arena::toast_live(game.toasts()[0], game.clock_ms()) },
                        text_color: ColorToken::Success,
                        text: ${ toast(&game) },
                        capacity: 512
                    )
                    Text (
                        style: DETAIL,
                        text_color: ${
                            if item(&game).is_some() {
                                ColorToken::OnSurface
                            } else {
                                ring_slot_signal_flow(&game, selected(&game)).1
                            }
                        },
                        text: ${ flow(&game) },
                        capacity: 1536
                    )
                    View (
                        width: Dimension::FULL,
                        height: Dimension::px(1),
                        bg_color: theme::EDGE_SOFT
                    )
                    Text (
                        style: DETAIL,
                        text_color: theme::COIN,
                        text: ${ links(&game) },
                        capacity: 768
                    )
                    Text (
                        style: DETAIL,
                        text_color: theme::METER_SHIELD,
                        text: ${ set_detail(&game) },
                        capacity: 512
                    )
                    Text (
                        style: CAPTION_START,
                        visible: ${ game.ring_swap_armed() },
                        text_color: theme::COIN,
                        text: ${ i18n::RING_SWAP_ARMED }
                    )
                }
            }
            View (
                visible: ${ item(&game).is_none() && ring_slot_can_unsafe_cast(&game, selected(&game)) },
                width: Dimension::FULL,
                height: Dimension::px(26),
                shrink: 0,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Quiet,
                    accent: ColorToken::Error,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: OFFER_ACTION,
                    text_color: ColorToken::Error,
                    text: ${ ring_slot_unsafe_cast_label(&game, selected(&game)) },
                    capacity: 128
                )
            } on Tap { game.unsafe_cast_ring_slot(selected(&game)); }
            Row (
                visible: ${ item(&game).is_none() && ring_slot_occupied(&game, selected(&game)) },
                height: Dimension::px(28),
                width: Dimension::FULL,
                shrink: 0,
                gap: 3,
                align: AlignItems::Stretch
            ) {
                walk ${ 0..2usize } with i by i {
                    View (
                        grow: 1,
                        min_width: 0,
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Quiet,
                            accent: ColorToken::Primary,
                        },
                        InteractionFeedback,
                    ] {
                        Text (
                            style: OFFER_ACTION,
                            visible: @width { width < Fixed::from_int(216) },
                            text: ${ if i == 0 { "<" } else { ">" } }
                        )
                        Text (
                            style: OFFER_ACTION,
                            visible: @width { width >= Fixed::from_int(216) },
                            text: ${ if i == 0 { i18n::RING_MOVE_LEFT } else { i18n::RING_MOVE_RIGHT } }
                        )
                    } on Tap { game.move_ring_slot_at(selected(&game), if i == 0 { -1 } else { 1 }); }
                }
                View (
                    grow: 1,
                    min_width: 36,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Quiet,
                        accent: theme::COIN,
                    },
                    InteractionFeedback,
                ] {
                    Text (
                        style: OFFER_ACTION,
                        text_color: theme::COIN,
                        text: ${
                            if game.ring_swap_armed() && small_inspector() {
                                Phrase::new("X", "取消")
                            } else if game.ring_swap_armed() {
                                Phrase::new("Cancel", "取消")
                            } else {
                                i18n::RING_SWAP_BTN
                            }
                        }
                    )
                } on Tap { game.arm_ring_swap_at(selected(&game)); }
                sell (game.clone(), false)
            }
            Row (
                visible: ${ item(&game).is_some() },
                height: Dimension::px(28),
                width: Dimension::FULL,
                shrink: 0,
                gap: 4,
                align: AlignItems::Stretch
            ) {
                View (
                    visible: ${ game.hud().debt_pct > 0 },
                    grow: 2,
                    min_width: 0,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Quiet,
                        accent: theme::METER_SHIELD,
                    },
                    InteractionFeedback,
                ] {
                    Text (
                        style: OFFER_ACTION,
                        text_color: theme::METER_SHIELD,
                        text: ${ item(&game).map_or_else(String::new, |i| item_melt_label_at(&game, i)) },
                        capacity: 80
                    )
                } on Tap { game.melt_selected_item(); }
                sell (game.clone(), true)
            }
        }
    }
}

#[compose]
fn sell(game: model!(Game), gear: bool) -> Entity {
    ui! {
        View (
            visible: ${ gear || ring_slot_can_sell(&game, selected(&game)) },
            width: ${ Dimension::px(if small_inspector() { 54 } else { 69 }) },
            shrink: 0,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::Quiet,
                accent: ColorToken::Error,
            },
            InteractionFeedback,
        ] {
            Text (
                style: OFFER_ACTION,
                text_color: ColorToken::Error,
                text: ${
                    if gear {
                        item(&game).map_or_else(String::new, |i| item_sell_label_at(&game, i))
                    } else {
                        ring_slot_sell_label(&game, selected(&game))
                    }
                },
                capacity: 64
            )
        } on Tap { sell_current(&game, gear); }
    }
}
