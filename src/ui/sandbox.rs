//! 6-Ring Staging Sandbox floating telemetry HUD & compact hot-swap drawer (Spec 02 §2.4).
//!
//! Mounted above Arena HUD only while `game.screen() == Screen::Arena && game.hud().sandbox_active
//! && !game.paused()`. Split into small `#[compose]` sub-components to stay well below Safari's
//! 100 KB WASM JIT ceiling.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::layout::FlexDirection;
use mirui::ui::widgets::{ParagraphStyle, Text, TextAlign, TextOverflow, TextVerticalAlign};
use mirui::ui::{HitTarget, IgnoreHitTest, InteractionFeedback};

use crate::data::{MiddlewareId, WeaponId, WeaponKind};
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::model::{Game, GameHandle, RingSlotKind};
use crate::sim::SandboxDpsSnapshot;
use crate::theme;
use crate::ui::circuit::{format_compact_damage, ring_archetype_phrase, ring_slot_accent};
use crate::ui::pixel_bar::PixelBar;
use crate::ui::safe_area;
use crate::ui::surface::{Skin, Surface, SurfaceTrim};
use crate::ui::widgets::{
    CAPTION, CARD_NAME, LABEL, is_compact, is_portrait, line_box, pick, ratio, viewport_is_short,
};

/// Per-`Game` UI state for the Staging Sandbox hot-swap drawer (stored in `UiState`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SandboxDrawerUi {
    pub(crate) mode_middleware: bool,
    pub(crate) tier: u8,
    pub(crate) page: usize,
}

impl Default for SandboxDrawerUi {
    fn default() -> Self {
        Self {
            mode_middleware: false,
            tier: 2,
            page: 0,
        }
    }
}

/// Layout marker on the floating Sandbox telemetry bar for headless viewport tests.
#[component]
pub struct SandboxTelemetryBar;

/// Layout marker on the Sandbox 6-Ring hot-swap drawer for headless viewport tests.
#[component]
pub struct SandboxHotSwapDrawer;

const ONE_LINE_START: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const ONE_LINE_CENTER: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

#[derive(Clone, Copy)]
struct BarRect {
    left: i32,
    top: i32,
    width: i32,
    avail_h: i32,
}

fn bar_rect() -> BarRect {
    let area = safe_area::current();
    let cw = area.content_width().max(240);
    let ch = area.content_height().max(200);
    if !is_compact(Fixed::from_int(cw)) {
        let width = 376.min(cw - 24);
        let top = 50;
        BarRect {
            left: (cw - width - 12).max(12),
            top,
            width,
            avail_h: (ch - top).max(80),
        }
    } else if area.portrait() {
        let width = (cw - 12).max(228);
        let top = 76;
        BarRect {
            left: 6,
            top,
            width,
            avail_h: (ch - top).max(80),
        }
    } else {
        let width = (cw - 144).clamp(242, 344);
        let top = 38;
        BarRect {
            left: (cw - width - 6).max(6),
            top,
            width,
            avail_h: (ch - top).max(80),
        }
    }
}

fn drawer_rect() -> BarRect {
    let area = safe_area::current();
    let cw = area.content_width().max(240);
    let ch = area.content_height().max(200);
    if !is_compact(Fixed::from_int(cw)) {
        let width = 640.min(cw - 24);
        let top = 166.min((ch - 290).max(52));
        BarRect {
            left: (cw - width) / 2,
            top,
            width,
            avail_h: (ch - top).max(120),
        }
    } else if area.portrait() {
        let width = (cw - 16).clamp(260, 440);
        let top = 204.min((ch - 360).max(76));
        BarRect {
            left: (cw - width) / 2,
            top,
            width,
            avail_h: (ch - top).max(120),
        }
    } else {
        let width = (cw - 16).clamp(320, 600);
        let top = ((ch - 196) / 2).max(6);
        BarRect {
            left: (cw - width) / 2,
            top,
            width,
            avail_h: (ch - top).max(120),
        }
    }
}

fn drawer_ui(game: &GameHandle) -> SandboxDrawerUi {
    game.read(|g| g.ui.sandbox_drawer_ui.clone()).get()
}

fn update_drawer_ui(game: &GameHandle, f: impl FnOnce(&mut SandboxDrawerUi)) {
    let signal = game.read(|g| g.ui.sandbox_drawer_ui.clone());
    signal.update(f);
}

fn drawer_cols() -> usize {
    let area = safe_area::current();
    let cw = area.content_width();
    if !is_compact(Fixed::from_int(cw)) {
        4
    } else if area.portrait() {
        2
    } else {
        3
    }
}

fn drawer_per_page() -> usize {
    match drawer_cols() {
        4 => 12,
        2 => 8,
        _ => 6,
    }
}

fn catalog_len(mode_middleware: bool) -> usize {
    if mode_middleware {
        MiddlewareId::ALL.len()
    } else {
        WeaponId::ALL.len()
    }
}

fn drawer_page_count(ui: SandboxDrawerUi) -> usize {
    catalog_len(ui.mode_middleware)
        .div_ceil(drawer_per_page())
        .max(1)
}

fn catalog_index(ui: SandboxDrawerUi, card_slot: usize) -> Option<usize> {
    let per_page = drawer_per_page();
    if card_slot >= per_page {
        return None;
    }
    let pages = drawer_page_count(ui);
    let page = ui.page.min(pages - 1);
    let idx = page * per_page + card_slot;
    (idx < catalog_len(ui.mode_middleware)).then_some(idx)
}

fn slot_share_pct(snap: SandboxDpsSnapshot, slot: usize) -> i32 {
    let slot_dps = snap.slot_5s_dps[slot];
    let sum: u64 = snap.slot_5s_dps.iter().map(|&v| u64::from(v)).sum();
    let denom = sum.max(u64::from(snap.rolling_5s_dps));
    if denom == 0 || slot_dps == 0 {
        0
    } else {
        ((u64::from(slot_dps) * 100 + denom / 2) / denom).min(100) as i32
    }
}

fn slot_tab_width(avail: Fixed) -> Dimension {
    let cols = if avail < Fixed::from_int(460) { 3 } else { 6 };
    let w = ((avail.to_int() - 4 * (cols - 1)) / cols).max(48);
    Dimension::px(w)
}

fn catalog_card_width(avail: Fixed) -> Dimension {
    let cols = drawer_cols() as i32;
    let w = ((avail.to_int() - 4 * (cols - 1)) / cols).max(60);
    Dimension::px(w)
}

fn slot_brief_label(game: &GameHandle, slot: usize) -> String {
    let _ = game.revision();
    let entry = game.ring_slots()[slot];
    match entry.kind {
        RingSlotKind::Weapon(id) => format!(
            "#{} {} T{}",
            slot + 1,
            i18n::phrase(id.def().name).get(),
            entry.tier.max(1)
        ),
        RingSlotKind::Middleware(id) => format!(
            "#{} {} T{}",
            slot + 1,
            i18n::phrase(id.def().name).get(),
            entry.tier.max(1)
        ),
        RingSlotKind::Empty => format!("#{} {}", slot + 1, Phrase::new("Empty", "空").get()),
    }
}

fn catalog_card_title(game: &GameHandle, card_slot: usize) -> String {
    let _ = game.lang();
    let ui = drawer_ui(game);
    let Some(idx) = catalog_index(ui, card_slot) else {
        return String::new();
    };
    if ui.mode_middleware {
        i18n::phrase(MiddlewareId::ALL[idx].def().name)
            .get()
            .to_owned()
    } else {
        i18n::phrase(WeaponId::ALL[idx].def().name).get().to_owned()
    }
}

fn catalog_card_sub(game: &GameHandle, card_slot: usize) -> String {
    let lang = game.lang();
    let ui = drawer_ui(game);
    let Some(idx) = catalog_index(ui, card_slot) else {
        return String::new();
    };
    if ui.mode_middleware {
        i18n::phrase(MiddlewareId::ALL[idx].def().short)
            .get()
            .to_owned()
    } else {
        let def = WeaponId::ALL[idx].def();
        let kind_lbl = match (def.kind, lang) {
            (WeaponKind::Melee, Lang::Zh) => "近战",
            (WeaponKind::Melee, Lang::En) => "Melee",
            (WeaponKind::Ranged, Lang::Zh) => "远程",
            (WeaponKind::Ranged, Lang::En) => "Ranged",
        };
        let t_idx = usize::from(ui.tier.clamp(1, 4) - 1);
        let dmg = def.damage[t_idx].to_int();
        format!("{kind_lbl} · {dmg}")
    }
}

fn catalog_card_equipped(game: &GameHandle, card_slot: usize) -> bool {
    let _ = game.revision();
    let ui = drawer_ui(game);
    let Some(idx) = catalog_index(ui, card_slot) else {
        return false;
    };
    let sel = game.sandbox_selected_slot().min(5);
    match (ui.mode_middleware, game.ring_slots()[sel].kind) {
        (false, RingSlotKind::Weapon(id)) => id == WeaponId::ALL[idx],
        (true, RingSlotKind::Middleware(id)) => id == MiddlewareId::ALL[idx],
        _ => false,
    }
}

fn apply_catalog_card(game: &GameHandle, card_slot: usize) {
    let ui = drawer_ui(game);
    let Some(idx) = catalog_index(ui, card_slot) else {
        return;
    };
    let slot = game.sandbox_selected_slot().min(5);
    let tier = ui.tier.clamp(1, 4);
    if ui.mode_middleware {
        game.sandbox_set_slot_middleware(slot, MiddlewareId::ALL[idx], tier);
    } else {
        game.sandbox_set_slot_weapon(slot, WeaponId::ALL[idx], tier);
    }
}

fn step_catalog_page(game: &GameHandle, delta: isize) {
    update_drawer_ui(game, |ui| {
        let pages = drawer_page_count(*ui);
        let cur = ui.page.min(pages - 1) as isize;
        ui.page = (cur + delta).rem_euclid(pages as isize) as usize;
    });
}

fn cycle_dummies(game: &GameHandle) {
    let cur = game.sandbox_dps().dummy_count;
    let next = match cur {
        1 => 2,
        2 => 3,
        _ => 1,
    };
    game.sandbox_set_dummy_count(next);
}

fn cycle_debt(game: &GameHandle) {
    let cur = game.sandbox_dps().debt_pct;
    let next = match cur {
        0..=24 => 50,
        25..=69 => 80,
        _ => 0,
    };
    game.sandbox_set_debt(next);
}

/// Top-level Sandbox overlay mounted inside `src/ui/mod.rs`.
#[compose]
pub fn overlay(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: ${ safe_area::current().top },
            left: ${ safe_area::current().left },
            width: ${ safe_area::current().width() },
            height: ${ safe_area::current().height() },
            container: true
        ) [
            IgnoreHitTest,
        ] {
            sandbox_telemetry_bar (game.clone())
            sandbox_drawer (game.clone())
        }
    }
}

/// Compact floating telemetry card: live 5s DPS, Peak DPS, Archetype badge,
/// 6 mini per-slot share bars, and quick action strip.
#[compose]
fn sandbox_telemetry_bar(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ !game.sandbox_drawer_open() || !viewport_is_short() },
            position: Position::Absolute,
            left: ${ bar_rect().left },
            top: ${ bar_rect().top },
            width: ${ Dimension::px(bar_rect().width) },
            height: ${ Dimension::px(bar_rect().avail_h) },
            align: AlignItems::Stretch,
            justify: JustifyContent::FlexStart,
            container: true
        ) [
            IgnoreHitTest,
        ] {
            Column (
                width: Dimension::FULL,
                padding: @width { Padding::hv_px(pick(width, 6, 8), pick(width, 5, 7)) },
                row_gap: 4,
                column_gap: 4,
                align: AlignItems::Stretch,
                container: true
            ) [
                SandboxTelemetryBar,
                Surface {
                    skin: Skin::Plate,
                    accent: theme::METER_SHIELD,
                },
                SurfaceTrim {
                    accent_edge: Some(true),
                    accent_band: Some(true),
                    ..Default::default()
                },
                HitTarget,
            ] {
                sandbox_telemetry_header (game.clone())
                sandbox_dps_bars (game.clone())
                sandbox_quick_actions (game.clone())
            }
        }
    }
}

#[compose]
fn sandbox_telemetry_header(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            gap: 6,
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween
        ) [
            IgnoreHitTest,
        ] {
            Row (gap: 8, align: AlignItems::Center, shrink: 0) [
                IgnoreHitTest,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::METER_SHIELD,
                    text: ${
                        let dps = game.sandbox_dps().rolling_5s_dps;
                        format!("5s DPS {}", format_compact_damage(u64::from(dps)))
                    },
                    capacity: 24
                )
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        let peak = game.sandbox_dps().peak_5s_dps;
                        format!(
                            "{} {}", Phrase::new("Peak", "峰值").get(),
                            format_compact_damage(u64::from(peak))
                        )
                    },
                    capacity: 24
                )
            }
            Surface (
                skin: Skin::Badge,
                accent: theme::COIN,
                height: Dimension::px(18),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                min_width: 0
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    style: ONE_LINE_CENTER,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ ring_archetype_phrase(game.hud().ring_archetype) }
                )
            }
        }
    }
}

#[compose]
fn sandbox_dps_bars(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            gap: 4,
            align: AlignItems::Center
        ) [
            IgnoreHitTest,
        ] {
            walk ${ 0..6usize } with slot by slot {
                sandbox_slot_bar (game.clone(), slot)
            }
        }
    }
}

#[compose]
fn sandbox_slot_bar(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Surface (
            skin: Skin::Quiet,
            accent: ${
                if game.ring_slots()[slot].kind == RingSlotKind::Empty {
                    theme::EDGE_SOFT
                } else {
                    ring_slot_accent(game.ring_slots()[slot])
                }
            },
            direction: FlexDirection::Column,
            grow: 1,
            min_width: 0,
            padding: Padding::hv_px(4, 2),
            row_gap: 2,
            column_gap: 0,
            align: AlignItems::Stretch
        ) [
            IgnoreHitTest,
        ] {
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(12),
                    text_color: ${
                        if game.ring_slots()[slot].kind == RingSlotKind::Empty {
                            ColorToken::OnSurfaceVariant
                        } else {
                            ring_slot_accent(game.ring_slots()[slot])
                        }
                    },
                    text: ${ format_args!("#{}", slot + 1) },
                    capacity: 4
                )
                Text (
                    style: CAPTION,
                    height: Dimension::px(12),
                    text_color: ${
                        if slot_share_pct(game.sandbox_dps(), slot) > 0 {
                            ColorToken::OnSurface
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ format_args!("{}%", slot_share_pct(game.sandbox_dps(), slot)) },
                    capacity: 6
                )
            }
            PixelBar (
                width: Dimension::FULL,
                height: Dimension::px(4),
                border_radius: Fixed::ZERO,
                track_color: theme::EDGE_SOFT,
                fill_color: ${
                    if game.ring_slots()[slot].kind == RingSlotKind::Empty {
                        theme::TRACK
                    } else {
                        ring_slot_accent(game.ring_slots()[slot])
                    }
                },
                value: ${ ratio(slot_share_pct(game.sandbox_dps(), slot), 100) }
            )
        }
    }
}

#[compose]
fn sandbox_quick_actions(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            wrap: FlexWrap::Wrap,
            row_gap: 3,
            column_gap: 4,
            align: AlignItems::Center
        ) {
            Surface (
                skin: ${ if game.sandbox_drawer_open() { Skin::Secondary } else { Skin::Quiet } },
                accent: ${ if game.sandbox_drawer_open() { theme::COIN } else { theme::METER_SHIELD } },
                height: Dimension::px(22),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                InteractionFeedback,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${ if game.sandbox_drawer_open() { theme::COIN } else { theme::METER_SHIELD } },
                    text: ${
                        if game.input_mode() == InputMode::Touch {
                            Phrase::new("Config", "配置6环")
                        } else {
                            Phrase::new("Config Tab", "配置6环 Tab")
                        }
                    }
                ) [
                    IgnoreHitTest,
                ]
            } on Tap { game.toggle_sandbox_drawer(); }
            Surface (
                skin: Skin::Quiet,
                accent: theme::EDGE,
                height: Dimension::px(22),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                InteractionFeedback,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${
                        format!(
                            "{} {}", Phrase::new("Dummy", "木桩").get(), game.sandbox_dps().dummy_count
                        )
                    },
                    capacity: 16
                ) [
                    IgnoreHitTest,
                ]
            } on Tap { cycle_dummies(&game); }
            Surface (
                skin: Skin::Quiet,
                accent: ${ if game.sandbox_dps().debt_pct >= 50 { ColorToken::Error } else { theme::EDGE } },
                height: Dimension::px(22),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                InteractionFeedback,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if game.sandbox_dps().debt_pct >= 50 {
                            ColorToken::Error
                        } else {
                            ColorToken::OnSurface
                        }
                    },
                    text: ${ format!("{} {}%", Phrase::new("Debt", "债").get(), game.sandbox_dps().debt_pct) },
                    capacity: 16
                ) [
                    IgnoreHitTest,
                ]
            } on Tap { cycle_debt(&game); }
            Surface (
                skin: Skin::Quiet,
                accent: theme::EDGE_SOFT,
                height: Dimension::px(22),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                InteractionFeedback,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ Phrase::new("Reset", "重置DPS") }
                ) [
                    IgnoreHitTest,
                ]
            } on Tap { game.sandbox_reset_dps(); }
            Surface (
                skin: Skin::Quiet,
                accent: ColorToken::Error,
                height: Dimension::px(22),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                InteractionFeedback,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::Error,
                    text: ${
                        if game.input_mode() == InputMode::Touch {
                            Phrase::new("Exit", "退出")
                        } else {
                            Phrase::new("Exit Esc", "退出 Esc")
                        }
                    }
                ) [
                    IgnoreHitTest,
                ]
            } on Tap { game.exit_sandbox(); }
        }
    }
}

/// Compact 6-Ring hot-swap drawer (visible only while `game.sandbox_drawer_open()`).
#[compose]
fn sandbox_drawer(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.sandbox_drawer_open() },
            position: Position::Absolute,
            left: ${ drawer_rect().left },
            top: ${ drawer_rect().top },
            width: ${ Dimension::px(drawer_rect().width) },
            height: ${ Dimension::px(drawer_rect().avail_h) },
            align: AlignItems::Stretch,
            justify: JustifyContent::FlexStart,
            container: true
        ) [
            IgnoreHitTest,
        ] {
            Column (
                width: Dimension::FULL,
                padding: @width { Padding::hv_px(pick(width, 6, 10), pick(width, 6, 10)) },
                row_gap: @width { Dimension::px(pick(width, 4, 8)) },
                column_gap: @width { Dimension::px(pick(width, 4, 8)) },
                align: AlignItems::Stretch,
                container: true
            ) [
                SandboxHotSwapDrawer,
                Surface {
                    skin: Skin::Panel,
                    accent: theme::COIN,
                },
                SurfaceTrim {
                    accent_edge: Some(true),
                    accent_band: Some(true),
                    ..Default::default()
                },
                HitTarget,
            ] {
                sandbox_drawer_header (game.clone())
                sandbox_drawer_slots (game.clone())
                sandbox_drawer_controls (game.clone())
                sandbox_drawer_grid (game.clone())
            }
        }
    }
}

#[compose]
fn sandbox_drawer_header(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            gap: 6,
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween
        ) {
            Row (gap: 6, align: AlignItems::Center, grow: 1, min_width: 0) [
                IgnoreHitTest,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ Phrase::new("6-Ring Sandbox Config", "6环靶场配置") }
                )
                Surface (
                    skin: Skin::Badge,
                    accent: theme::COIN,
                    height: Dimension::px(18),
                    padding: Padding::hv_px(6, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    min_width: 0
                ) [
                    IgnoreHitTest,
                ] {
                    Text (
                        style: ONE_LINE_CENTER,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${ ring_archetype_phrase(game.hud().ring_archetype) }
                    )
                }
            }
            Surface (
                skin: Skin::Quiet,
                accent: theme::EDGE,
                height: Dimension::px(20),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                InteractionFeedback,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${ Phrase::new("Done", "完成") }
                ) [
                    IgnoreHitTest,
                ]
            } on Tap { game.toggle_sandbox_drawer(); }
        }
    }
}

#[compose]
fn sandbox_drawer_slots(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            wrap: FlexWrap::Wrap,
            row_gap: 4,
            column_gap: 4,
            align: AlignItems::Center,
            container: true
        ) {
            walk ${ 0..6usize } with slot by slot {
                sandbox_drawer_slot_tab (game.clone(), slot)
            }
        }
    }
}

#[compose]
fn sandbox_drawer_slot_tab(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Surface (
            skin: ${ if game.sandbox_selected_slot() == slot { Skin::CardSelected } else { Skin::Quiet } },
            accent: ${
                if game.sandbox_selected_slot() == slot {
                    theme::COIN
                } else {
                    ring_slot_accent(game.ring_slots()[slot])
                }
            },
            width: @width { slot_tab_width(width) },
            height: ${ Dimension::px(if viewport_is_short() { 22 } else { 28 }) },
            padding: Padding::hv_px(5, 0),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            InteractionFeedback,
        ] {
            Text (
                width: Dimension::FULL,
                style: ONE_LINE_CENTER,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if game.sandbox_selected_slot() == slot {
                        theme::COIN
                    } else if game.ring_slots()[slot].kind == RingSlotKind::Empty {
                        ColorToken::OnSurfaceVariant
                    } else {
                        ColorToken::OnSurface
                    }
                },
                text: ${ slot_brief_label(&game, slot) },
                capacity: 40
            ) [
                IgnoreHitTest,
            ]
        } on Tap { game.sandbox_select_slot(slot); }
    }
}

#[compose]
fn sandbox_drawer_controls(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            wrap: FlexWrap::Wrap,
            row_gap: 4,
            column_gap: 6,
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween
        ) {
            Row (gap: 4, align: AlignItems::Center, shrink: 0) {
                Surface (
                    skin: ${ if !drawer_ui(&game).mode_middleware { Skin::Secondary } else { Skin::Quiet } },
                    accent: ${ if !drawer_ui(&game).mode_middleware { theme::COIN } else { theme::EDGE_SOFT } },
                    height: Dimension::px(22),
                    padding: Padding::hv_px(7, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    InteractionFeedback,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            if !drawer_ui(&game).mode_middleware {
                                theme::COIN
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
                        text: ${ Phrase::new("Weapons", "武器") }
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap {
                    update_drawer_ui(
                        &game,
                        |u| {
                            u.mode_middleware = false;
                            u.page = 0;
                        },
                    );
                }
                Surface (
                    skin: ${ if drawer_ui(&game).mode_middleware { Skin::Secondary } else { Skin::Quiet } },
                    accent: ${ if drawer_ui(&game).mode_middleware { theme::TIER[2] } else { theme::EDGE_SOFT } },
                    height: Dimension::px(22),
                    padding: Padding::hv_px(7, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    InteractionFeedback,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            if drawer_ui(&game).mode_middleware {
                                theme::TIER[2]
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
                        text: ${ Phrase::new("Middlewares", "中间件") }
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap {
                    update_drawer_ui(
                        &game,
                        |u| {
                            u.mode_middleware = true;
                            u.page = 0;
                        },
                    );
                }
            }
            Row (gap: 3, align: AlignItems::Center, shrink: 0) {
                walk ${ 1..=4u8 } with tier by tier {
                    sandbox_tier_pill (game.clone(), tier)
                }
                Surface (
                    skin: Skin::Quiet,
                    accent: ColorToken::Error,
                    height: Dimension::px(22),
                    padding: Padding::hv_px(6, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    InteractionFeedback,
                ] {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::Error,
                        text: ${
                            if viewport_is_short() || is_portrait() {
                                Phrase::new("Clear", "清空")
                            } else {
                                Phrase::new("Clear Slot", "清空槽位")
                            }
                        }
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap { game.sandbox_clear_slot(game.sandbox_selected_slot()); }
            }
            Row (gap: 4, align: AlignItems::Center, shrink: 0) {
                Surface (
                    skin: Skin::Quiet,
                    accent: theme::EDGE,
                    width: Dimension::px(22),
                    height: Dimension::px(22),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    InteractionFeedback,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: "<"
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap { step_catalog_page(&game, -1); }
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        let u = drawer_ui(&game);
                        let pages = drawer_page_count(u);
                        format!("{}/{}", u.page.min(pages - 1) + 1, pages)
                    },
                    capacity: 12
                )
                Surface (
                    skin: Skin::Quiet,
                    accent: theme::EDGE,
                    width: Dimension::px(22),
                    height: Dimension::px(22),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    InteractionFeedback,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ">"
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap { step_catalog_page(&game, 1); }
            }
        }
    }
}

#[compose]
fn sandbox_tier_pill(game: model!(Game), tier: u8) -> Entity {
    ui! {
        Surface (
            skin: ${ if drawer_ui(&game).tier == tier { Skin::Secondary } else { Skin::Quiet } },
            accent: ${ if drawer_ui(&game).tier == tier { theme::tier(tier) } else { theme::EDGE_SOFT } },
            width: Dimension::px(24),
            height: Dimension::px(22),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            InteractionFeedback,
        ] {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if drawer_ui(&game).tier == tier {
                        theme::tier(tier)
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ format_args!("T{tier}") },
                capacity: 4
            ) [
                IgnoreHitTest,
            ]
        } on Tap { update_drawer_ui(&game, |u| u.tier = tier); }
    }
}

#[compose]
fn sandbox_drawer_grid(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            wrap: FlexWrap::Wrap,
            row_gap: 4,
            column_gap: 4,
            align: AlignItems::Stretch,
            container: true
        ) {
            walk ${ 0..12usize } with idx by idx {
                sandbox_catalog_card (game.clone(), idx)
            }
        }
    }
}

#[compose]
fn sandbox_catalog_card(game: model!(Game), card_slot: usize) -> Entity {
    ui! {
        Surface (
            visible: ${ catalog_index(drawer_ui(&game), card_slot).is_some() },
            skin: ${ if catalog_card_equipped(&game, card_slot) { Skin::CardSelected } else { Skin::Card } },
            accent: ${
                let u = drawer_ui(&game);
                if catalog_card_equipped(&game, card_slot) {
                    theme::COIN
                } else if u.mode_middleware {
                    theme::TIER[2]
                } else {
                    theme::tier(u.tier)
                }
            },
            direction: FlexDirection::Column,
            width: @width { catalog_card_width(width) },
            height: ${ Dimension::px(if viewport_is_short() { 30 } else { 40 }) },
            padding: Padding::hv_px(6, 3),
            row_gap: 2,
            align: AlignItems::Stretch,
            justify: JustifyContent::Center
        ) [
            InteractionFeedback,
        ] {
            Text (
                width: Dimension::FULL,
                style: CARD_NAME,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if catalog_card_equipped(&game, card_slot) {
                        theme::COIN
                    } else {
                        ColorToken::OnSurface
                    }
                },
                text: ${ catalog_card_title(&game, card_slot) },
                capacity: 36
            ) [
                IgnoreHitTest,
            ]
            Text (
                visible: ${ !viewport_is_short() },
                width: Dimension::FULL,
                style: ONE_LINE_START,
                height: Dimension::px(14),
                text_color: ColorToken::OnSurfaceVariant,
                text: ${ catalog_card_sub(&game, card_slot) },
                capacity: 36
            ) [
                IgnoreHitTest,
            ]
        } on Tap { apply_catalog_card(&game, card_slot); }
    }
}
