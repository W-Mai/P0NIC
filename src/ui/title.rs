//! Title screen: studio-grade asymmetric layout with a crisp left-hand arcade
//! menu column and a wide-open right-hand interactive 3D voxel showcase stage.
//!
//! - Keyboard, gamepad, and mouse share a single vertical focus spine (moving
//!   the mouse over any menu row syncs `focus_index` with a subtle chime, pixel
//!   chevron indicator, and +6px right nudge; a stationary mouse never fights
//!   arrow keys or D-pad navigation).
//! - Fresh saves (`runs == 0`) highlight `Play`; returning saves (`runs > 0`)
//!   promote 1-click `Quick Deploy` with the remembered loadout summary right
//!   inside the primary button.
//! - The 18-hero wave table lives cleanly in the dedicated Career & Records
//!   overlay (`ui::records`), keeping the Title composition rock-solid at all
//!   progression stages.

use std::borrow::Cow;

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::input::event::input::{Key, PhysicalKey};
use mirui::prelude::*;
use mirui::render::command::DrawCommand;
use mirui::render::path::Path;
use mirui::render::{FillRule, GradientStop, GradientUnits, LinearGradient, Paint, SpreadMode};
use mirui::types::Transform;
use mirui::ui::widgets::{ParagraphStyle, Text, TextAlign, TextOverflow, TextVerticalAlign};
use mirui::ui::{HitTarget, IgnoreHitTest, InteractionFeedback};

use crate::audio;
use crate::data::ACH_COUNT;
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::materials;
use crate::model::{
    Game, GameHandle, Screen, TITLE_FOCUS_ACH, TITLE_FOCUS_CODEX, TITLE_FOCUS_DAILY,
    TITLE_FOCUS_MODE, TITLE_FOCUS_QUICK, TITLE_FOCUS_QUIT, TITLE_FOCUS_RECORDS,
    TITLE_FOCUS_SETTINGS, TITLE_FOCUS_START, logo_lift_at,
};
use crate::sim::RunMode;
use crate::theme;
use crate::ui::live::{Glint, Pulse};
use crate::ui::records::tower_floor_badge;
use crate::ui::settings::settings_key;
use crate::ui::surface::{Backdrop, Skin, Surface, SurfaceTrim, fill};
use crate::ui::widgets::{
    CAPTION, LABEL, PROMPT_CONFIRM, is_compact, is_portrait, line_box, prompt_cap_on_primary,
};
use crate::view::menu::{bubble_phrase, menu_stage, stage_bubble};

// Reading the save directly doesn't subscribe the menu to the first run.
// Refresh both button skins and layout when returning from a run or results.
fn returning_player(game: &GameHandle) -> bool {
    game.screen() == Screen::Title && (game.can_resume() || game.read(Game::has_quick_deploy))
}

fn saved_stage(run: crate::save::run::Preview, lang: Lang) -> String {
    let n = run.reached;
    if run.daily {
        return format!(
            "{} {}",
            i18n::DAILY_HUD_BADGE.get(),
            tower_floor_badge(n as u8)
        );
    }
    match (run.mode, lang) {
        (RunMode::Tower, _) => tower_floor_badge(n as u8).to_owned(),
        (_, Lang::Zh) => format!("第 {n} 波"),
        (_, Lang::En) => format!("Wave {n}"),
    }
}

const SEGMENT_W: i32 = 58;
const SEGMENT_GAP: i32 = 3;
const LOGO_HEADROOM: i32 = 12;
const LOGO_H_WIDE: i32 = 84;
const LOGO_H_PORTRAIT: i32 = 54;
const LOGO_H_COMPACT: i32 = 40;
const LEFT_COL_W: i32 = 406;
const LEFT_MARGIN: i32 = 34;

const MENU_LABEL: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_BODY),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const MENU_BADGE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::End)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const PRIMARY_TITLE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_HEADLINE),
    text_color: ColorToken::OnPrimary,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const PRIMARY_SUB: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnPrimary,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const MODE_TITLE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_BODY),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const MODE_SUB: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const TAGLINE_LEFT: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_BODY),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const FOOTER_LEFT: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center),
};

const FOOTER_RIGHT: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::End)
        .with_vertical_align(TextVerticalAlign::Center),
};

const BUBBLE_TEXT: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(2)
        .with_overflow(TextOverflow::Ellipsis),
};

const CODEX_ENTRY: Phrase = Phrase::new("Codex", "图鉴");
const AWARDS_ENTRY: Phrase = Phrase::new("Awards", "成就");
const ACHIEVEMENTS_ENTRY: Phrase = Phrase::new("Achievements", "成就");
const SETTINGS_ENTRY: Phrase = Phrase::new("Settings", "设置");
const RECORDS_ENTRY: Phrase = i18n::RECORDS;
const LOGO: [&str; 5] = ["P", "0", "N", "I", "C"];
const PANIC_MARK_INDEX: usize = 1;

fn title_mode_hover(game: &GameHandle) -> Option<RunMode> {
    game.read(|g| g.ui.title_mode_hover.clone()).get()
}

fn set_title_mode_hover(game: &GameHandle, mode: Option<RunMode>) {
    let signal = game.read(|g| g.ui.title_mode_hover.clone());
    if signal.get_untracked() != mode {
        signal.set(mode);
    }
}

fn title_row_slide(game: &GameHandle, slot: u8) -> Fixed {
    game.read(|g| g.ui.title_row_slide.clone()).get()[usize::from(slot.min(8))]
}

fn title_hover_active(game: &GameHandle) -> bool {
    game.screen() == Screen::Title
        && !game.meta_ui().get().open
        && !game.settings_ui().get().open
        && game.pending_run_change().is_none()
}

fn row_focused(game: &GameHandle, slot: u8) -> bool {
    game.focus_index() == slot && game.input_mode() != InputMode::Touch
}

fn restore_hover_driven_quit(game: &GameHandle) {
    let was_hover = game.read(|g| g.ui.title_hover_driven_quit.get());
    if was_hover && game.focus_index() == TITLE_FOCUS_QUIT {
        game.reset_title_focus_to_default();
        game.read(|g| g.ui.title_hover_driven_quit.set(false));
    }
}

#[event]
fn on_title_row_hover(event: event!(HoverChanged), game: model!(Game), slot: u8) {
    if !title_hover_active(game) {
        return;
    }
    if event.hovered {
        set_title_mode_hover(game, None);
        game.set_title_focus(slot);
        game.read(|g| g.ui.title_hover_driven_quit.set(slot == TITLE_FOCUS_QUIT));
    } else if slot == TITLE_FOCUS_QUIT {
        // Leaving Quit after grazing it restores default focus so pressing Enter
        // never unexpectedly exits the game.
        restore_hover_driven_quit(game);
    }
}

#[event]
fn on_mode_card_hover(event: event!(HoverChanged), game: model!(Game), mode: RunMode) {
    if !title_hover_active(game) {
        if !event.hovered && title_mode_hover(game) == Some(mode) {
            set_title_mode_hover(game, None);
        }
        return;
    }
    if event.hovered {
        set_title_mode_hover(game, Some(mode));
        restore_hover_driven_quit(game);
    } else if title_mode_hover(game) == Some(mode) {
        set_title_mode_hover(game, None);
    }
}

/// Smoothly eases each vertical Title row's focus nudge (`0 <-> 4px`) and resets
/// hover/slide state whenever Title is inactive.
#[system(order = Normal)]
pub fn step_title_slide(game: model!(Game)) {
    let slide_signal = game.read(|g| g.ui.title_row_slide.clone());
    if !title_hover_active(game) {
        game.clear_title_hover();
        let cur = slide_signal.get_untracked();
        if cur.iter().any(|v| !v.is_zero()) {
            slide_signal.set([Fixed::ZERO; 9]);
        }
        return;
    }

    let focus_slot = usize::from(game.focus_index().min(8));
    let show_nudge = game.input_mode() != InputMode::Touch;
    let cur = slide_signal.get_untracked();
    let mut next = cur;
    let mut changed = false;
    for (slot, val) in next.iter_mut().enumerate() {
        let target = if show_nudge && slot != usize::from(TITLE_FOCUS_MODE) && slot == focus_slot {
            Fixed::from_int(4)
        } else {
            Fixed::ZERO
        };
        let diff = target - *val;
        if !diff.is_zero() {
            *val = if diff.abs() <= Fixed::from_ratio(1, 5) {
                target
            } else {
                *val + diff * Fixed::from_ratio(35, 100)
            };
            changed = true;
        }
    }
    if changed {
        slide_signal.set(next);
    }
}

/// Subtle dark horizontal vignette scrim behind the left menu column so the
/// menu reads with razor-sharp contrast while keeping the right 62% 3D stage wide open.
#[component]
pub struct TitleScrim {
    pub game: model!(Game),
}

static UNIT_RECT: Path = mirui::path!(M 0 0 L 1 0 L 1 1 L 0 1 Z);

const PORTRAIT_TOP_STOPS: &[GradientStop] = &[
    GradientStop::new(Fixed::ZERO, Color::rgba(7, 8, 16, 176)),
    GradientStop::new(Fixed::from_ratio(1, 2), Color::rgba(7, 8, 16, 44)),
    GradientStop::new(Fixed::ONE, Color::rgba(7, 8, 16, 0)),
];
const PORTRAIT_BOT_STOPS: &[GradientStop] = &[
    GradientStop::new(Fixed::ZERO, Color::rgba(7, 8, 16, 0)),
    GradientStop::new(Fixed::from_ratio(4, 10), Color::rgba(7, 8, 16, 62)),
    GradientStop::new(Fixed::from_ratio(77, 100), Color::rgba(7, 8, 16, 228)),
    GradientStop::new(Fixed::ONE, Color::rgba(7, 8, 16, 228)),
];
const WIDE_LEFT_STOPS: &[GradientStop] = &[
    GradientStop::new(Fixed::ZERO, Color::rgba(7, 8, 16, 208)),
    GradientStop::new(Fixed::from_ratio(35, 100), Color::rgba(7, 8, 16, 88)),
    GradientStop::new(Fixed::from_ratio(70, 100), Color::rgba(7, 8, 16, 19)),
    GradientStop::new(Fixed::ONE, Color::rgba(7, 8, 16, 0)),
];

fn fill_gradient(
    paint: &mut mirui::ui::view::PaintCtx<'_>,
    transform: Transform,
    area: Rect,
    end: Point,
    stops: &'static [GradientStop],
) {
    if area.w <= Fixed::ZERO || area.h <= Fixed::ZERO {
        return;
    }
    let path_transform = transform
        .compose(&Transform::translate(area.x, area.y))
        .compose(&Transform::scale(area.w, area.h));
    let gradient = Paint::LinearGradient(LinearGradient {
        start: Point::new(Fixed::ZERO, Fixed::ZERO),
        end,
        stops: Cow::Borrowed(stops),
        spread: SpreadMode::Pad,
        units: GradientUnits::ObjectBoundingBox,
        transform: Transform::IDENTITY,
    });
    paint.draw(&DrawCommand::FillPath {
        path: &UNIT_RECT,
        transform: path_transform,
        paint: &gradient,
        opa: 255,
        fill_rule: FillRule::NonZero,
    });
}

#[view(component = TitleScrim, name = "TitleScrim", priority = 58)]
pub fn paint_title_scrim(
    scrim: component!(),
    game: model!(component.game, watch(revision)),
    paint: paint!(),
) {
    let _ = scrim;
    let rect = paint.rect();
    let transform = paint.transform();
    let tower = game.selected_mode == RunMode::Tower;
    let accent = if game.selected_tainted {
        Color::rgba(192, 112, 255, 195)
    } else if tower {
        Color::rgba(76, 236, 184, 185)
    } else {
        Color::rgba(255, 178, 76, 185)
    };
    let portrait =
        rect.w < Fixed::from_int(560) && rect.h >= Fixed::from_int(480) && rect.h > rect.w;
    if portrait {
        // Top atmospheric header veil behind the centered logo.
        let top_h = Fixed::from_int(148).min(rect.h * Fixed::from_ratio(22, 100));
        fill_gradient(
            &mut *paint,
            transform,
            Rect::new(rect.x, rect.y, rect.w, top_h),
            Point::new(Fixed::ZERO, Fixed::ONE),
            PORTRAIT_TOP_STOPS,
        );
        // Smooth bottom studio gradient scrim behind the thumb-friendly action deck.
        let deck_h = Fixed::from_int(356).min(rect.h * Fixed::from_ratio(48, 100));
        let deck_top = rect.y + rect.h - deck_h;
        fill_gradient(
            &mut *paint,
            transform,
            Rect::new(rect.x, deck_top, rect.w, deck_h),
            Point::new(Fixed::ZERO, Fixed::ONE),
            PORTRAIT_BOT_STOPS,
        );
        // Crisp 3px mode accent bar along the top edge.
        fill(
            &mut *paint,
            transform,
            Rect::new(rect.x, rect.y, rect.w, Fixed::from_int(3)),
            accent,
            Fixed::ZERO,
        );
        return;
    }
    if is_compact(rect.w) {
        let band_w = (rect.w * Fixed::from_ratio(62, 100)).round();
        fill(
            &mut *paint,
            transform,
            Rect::new(rect.x, rect.y, band_w, rect.h),
            Color::rgba(8, 7, 16, 150),
            Fixed::ZERO,
        );
        return;
    }
    let scrim_w = Fixed::from_int(520).min(rect.w * Fixed::from_ratio(52, 100));
    fill_gradient(
        &mut *paint,
        transform,
        Rect::new(rect.x, rect.y, scrim_w, rect.h),
        Point::new(Fixed::ONE, Fixed::ZERO),
        WIDE_LEFT_STOPS,
    );
    // Crisp 3px vertical accent rule on the far left edge matching active Mode.
    fill(
        &mut *paint,
        transform,
        Rect::new(rect.x, rect.y, Fixed::from_int(3), rect.h),
        accent,
        Fixed::ZERO,
    );
}

fn glyph_width(index: usize, h: i32) -> i32 {
    let (w, gh) = materials::logo_glyph_size(index);
    (i32::from(w) * h / i32::from(gh).max(1)).max(10)
}

/// One baked 3D pixel-extruded glyph of the `P⊗NIC` emblem.
#[component]
pub struct LogoGlyph {
    pub game: model!(Game),
    pub index: usize,
}

#[view(component = LogoGlyph, name = "LogoGlyph", priority = 62)]
pub fn paint_logo_glyph(
    glyph: component!(),
    game: model!(component.game, watch(revision)),
    paint: paint!(),
) {
    let rect = paint.rect();
    let transform = paint.transform();
    let clock = game.clock_ms;

    let mut palette_boost = 0i32;
    if glyph.index == PANIC_MARK_INDEX {
        let phase = Fixed::from_ratio((clock % 1_200) as i32, 1_200);
        let pulse = (Fixed::sin_rad(phase * Fixed::PI * 2) + Fixed::ONE) / 2;
        palette_boost = (pulse * Fixed::from_int(100)).to_int().clamp(0, 100);
        let cx = rect.x + rect.w / 2;
        let cy = rect.y + rect.h / 2;
        let base_r = (rect.w.max(rect.h) / 2).max(Fixed::from_int(14));
        for (mul, lo, hi) in [(130i32, 10i32, 24i32), (105, 18, 42), (78, 28, 60)] {
            let r = base_r * Fixed::from_ratio(mul, 100);
            let a = (Fixed::from_int(lo) + Fixed::from_int(hi - lo) * pulse)
                .to_int()
                .clamp(0, 255) as u8;
            fill(
                &mut *paint,
                transform,
                Rect::new(cx - r, cy - r, r * 2, r * 2),
                Color::rgba(244, 58, 72, a),
                r,
            );
        }
        let wide = rect.h >= Fixed::from_int(60);
        if wide {
            for i in 0..5i32 {
                let p = Fixed::from_ratio(((clock + i as u64 * 260) % 1600) as i32, 1600);
                let rise = p * Fixed::from_int(20);
                let sx = cx + Fixed::from_int((i * 37 - 74) % 64);
                let sy = rect.y + Fixed::from_int(10 - (i % 3) * 8) - rise;
                let fade = ((Fixed::ONE - p) * Fixed::from_int(210))
                    .to_int()
                    .clamp(0, 255) as u8;
                let sz = Fixed::from_int(if i % 2 == 0 { 3 } else { 2 });
                let col = if i % 2 == 0 {
                    Color::rgba(255, 198, 86, fade)
                } else {
                    Color::rgba(255, 86, 98, fade)
                };
                fill(
                    &mut *paint,
                    transform,
                    Rect::new(sx, sy, sz, sz),
                    col,
                    Fixed::ZERO,
                );
            }
        }
    }

    let dst = Rect::new(
        rect.x.round(),
        rect.y.round(),
        rect.w.round().max(Fixed::ONE),
        rect.h.round().max(Fixed::ONE),
    );
    let blit = |tex: &mirui::render::texture::Texture<'_>| {
        paint.blit(tex, dst, 255);
    };
    if palette_boost > 0 {
        materials::with_logo_glyph_pulsed(glyph.index, palette_boost, blit);
    } else {
        materials::with_logo_glyph(glyph.index, blit);
    }
}

/// Staggered left slide-in + smoothly damped focus glide in logical pixels.
fn row_shift_x(game: &GameHandle, clock_ms: u64, screen_ms: u64, order: u64, slot: u8) -> Fixed {
    let since = clock_ms.saturating_sub(screen_ms);
    let delay = order * 35;
    let entrance = if since < delay {
        Fixed::from_int(-20)
    } else if since < delay + 260 {
        let t = Fixed::from_ratio((since - delay) as i32, 260);
        let inv = Fixed::ONE - t;
        Fixed::from_int(-20) * inv * inv
    } else {
        Fixed::ZERO
    };
    let nudge = if slot == TITLE_FOCUS_MODE {
        Fixed::ZERO
    } else {
        title_row_slide(game, slot)
    };
    entrance + nudge
}

#[compose]
pub fn title(game: model!(Game)) -> Entity {
    ui! {
        View (width: Dimension::FULL, height: Dimension::FULL) {
            // 1. Atmospheric backdrop + full-bleed interactive 3D showcase stage.
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Backdrop {
                    glow: true,
                    game: game.clone(),
                },
                IgnoreHitTest,
            ]
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                IgnoreHitTest,
            ] {
                menu_stage (game.clone())
            }
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                TitleScrim { game: game.clone() },
                IgnoreHitTest,
            ]
            title_controls (game.clone())
        }
    }
}

#[compose]
fn title_controls(game: model!(Game)) -> Entity {
    let daily_color = ColorToken::Tertiary;
    ui! {
        View (
            position: Position::Absolute,
            top: ${ crate::ui::safe_area::current().top },
            left: ${ crate::ui::safe_area::current().left },
            width: ${ crate::ui::safe_area::current().width() },
            height: ${ crate::ui::safe_area::current().height() },
            container: true
        ) [
            IgnoreHitTest,
        ] {
            // 2. Wide Desktop Left Menu Column (38% safe band).
            Column (
                visible: @width { !is_compact(width) },
                position: Position::Absolute,
                top: 0,
                left: LEFT_MARGIN,
                width: Dimension::px(LEFT_COL_W),
                height: Dimension::FULL,
                align: AlignItems::Stretch,
                justify: JustifyContent::Center,
                padding: Padding {
                    top: Dimension::px(18),
                    right: Dimension::px(0),
                    bottom: Dimension::px(38),
                    left: Dimension::px(0),
                },
                row_gap: 10,
                column_gap: 10
            ) {
                // Iconic baked 3D pixel P⊗NIC emblem (clickable hop easter egg).
                Column (align: AlignItems::FlexStart, row_gap: 2, column_gap: 2) {
                    View (
                        height: Dimension::px(LOGO_H_WIDE + LOGO_HEADROOM),
                        align: AlignItems::FlexStart,
                        justify: JustifyContent::Center
                    ) {
                        Row (gap: 8, align: AlignItems::FlexStart) {
                            walk ${ 0..LOGO.len() } with index by index {
                                logo_letter (game.clone(), index)
                            }
                        }
                    } on Tap {
                        audio::queue_ui(&game, audio::UI_MOVE);
                        game.kick_logo();
                    }
                    Row (gap: 8, align: AlignItems::Center) {
                        Text (
                            style: TAGLINE_LEFT,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text: ${ i18n::TAGLINE }
                        )
                        View (
                            padding: (Dimension::px(6), Dimension::px(1)),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface {
                                skin: Skin::Key,
                                accent: ColorToken::Primary,
                            },
                            IgnoreHitTest,
                        ] {
                            Text (
                                style: CAPTION,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: concat!("v", env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"))
                            )
                        }
                    }
                }

                // Zone A: Dual-Mode Selector Cards (focus slot 0, Left/Right or Q/E switches).
                mode_selector_wide (game.clone())

                // Zone B: Vertical Arcade Menu Stack (hover & arrow/D-pad unified).
                Column (
                    width: Dimension::FULL,
                    align: AlignItems::Stretch,
                    row_gap: 6,
                    column_gap: 6
                ) {
                    // Returning-player 1-click Quick Deploy CTA.
                    quick_deploy_row (game.clone())

                    // Primary "Play" (fresh) or secondary "Select Hero & Gear" (returning).
                    start_or_loadout_row (game.clone())

                    // Utility navigation spine.
                    nav_row_records (game.clone())
                    nav_row_codex (game.clone())
                    nav_row_achievements (game.clone())
                    nav_row_settings (game.clone())
                    nav_row_daily (game.clone())
                    nav_row_quit (game.clone())
                }
            }

            // 3. Compact Landscape / Headless Layout (left compact menu, right live 3D Hero).
            Column (
                visible: @width { is_compact(width) && !is_portrait() },
                position: Position::Absolute,
                top: 0,
                left: 8,
                width: ${
                    Dimension::px(
                        if crate::ui::safe_area::current().content_width() >= 600 { 264 } else { 228 },
                    )
                },
                height: Dimension::FULL,
                align: AlignItems::Stretch,
                justify: JustifyContent::Center,
                padding: Padding::px(4),
                row_gap: 4,
                column_gap: 4,
                container: true
            ) {
                View (
                    height: Dimension::px(LOGO_H_COMPACT + 6),
                    align: AlignItems::FlexStart,
                    justify: JustifyContent::Center
                ) {
                    Row (gap: 4, align: AlignItems::FlexStart) {
                        walk ${ 0..LOGO.len() } with index by index {
                            logo_letter (game.clone(), index)
                        }
                    }
                } on Tap {
                    audio::queue_ui(&game, audio::UI_MOVE);
                    game.kick_logo();
                }
                mode_selector_compact (game.clone())
                View (
                    visible: ${ returning_player(&game) },
                    height: Dimension::px(28),
                    padding: (Dimension::px(10), Dimension::px(0)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Primary,
                        accent: ColorToken::Primary,
                    },
                    InteractionFeedback,
                ] {
                    View (
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::FULL,
                        visible: ${ game.focus_index() == TITLE_FOCUS_QUICK && game.input_mode() != InputMode::Touch }
                    ) [
                        Pulse {
                            game: game.clone(),
                            accent: ColorToken::Primary,
                            period_ms: 1400,
                        },
                        IgnoreHitTest,
                    ]
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnPrimary,
                        text: ${
                            let _ = (game.screen(), game.can_resume());
                            let lang = game.lang();
                            game.read(|g| match g.checkpoints.preview {
                                Some(run) => {
                                    format!(
                                        "{} · {} · Lv.{}", i18n::CONTINUE_RUN.get(), saved_stage(run, lang),
                                        run.level
                                    )
                                }
                                None => i18n::QUICK_DEPLOY.get().to_string(),
                            })
                        },
                        capacity: 48
                    )
                } on Tap { game.quick_deploy(); }
                Surface (
                    skin: ${ if returning_player(&game) { Skin::Secondary } else { Skin::Primary } },
                    accent: ColorToken::Primary,
                    height: Dimension::px(28),
                    padding: (Dimension::px(10), Dimension::px(0)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    InteractionFeedback,
                ] {
                    View (
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::FULL,
                        visible: ${ game.focus_index() == TITLE_FOCUS_START && game.input_mode() != InputMode::Touch }
                    ) [
                        Pulse {
                            game: game.clone(),
                            accent: ColorToken::Primary,
                            period_ms: 1400,
                        },
                        IgnoreHitTest,
                    ]
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ if returning_player(&game) { ColorToken::OnSurface } else { ColorToken::OnPrimary } },
                        text: ${ if returning_player(&game) { i18n::NEW_LOADOUT } else { i18n::START_GAME } }
                    )
                } on Tap {
                    audio::queue_ui(&game, audio::UI_CONFIRM);
                    game.confirm();
                }
                Row (width: Dimension::FULL, gap: 4, align: AlignItems::Center) {
                    compact_util_btn (game.clone(), RECORDS_ENTRY, 0)
                    compact_util_btn (game.clone(), CODEX_ENTRY, 1)
                    compact_util_btn (game.clone(), AWARDS_ENTRY, 2)
                    compact_util_btn (game.clone(), SETTINGS_ENTRY, 3)
                }
                Row (width: Dimension::FULL, gap: 4, align: AlignItems::Center) {
                    language_switch (game.clone())
                    View (
                        grow: 1,
                        height: Dimension::px(30),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Secondary,
                            accent: ColorToken::Tertiary,
                        },
                        InteractionFeedback,
                    ] {
                        row_focus_chrome (game.clone(), TITLE_FOCUS_DAILY, daily_color)
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            text_color: ColorToken::Tertiary,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ i18n::DAILY_TOWER }
                        )
                    }
                        on HoverChanged(on_title_row_hover::callback(game.clone(), TITLE_FOCUS_DAILY))
                        on Tap { game.request_run_change(crate::model::RunChange::Daily); }
                }
            }

            // 3b. Tall Portrait Mobile Layout: top centered Logo, wide-open center 3D stage,
            //     bottom centered thumb-friendly action deck.
            Column (
                visible: ${ is_portrait() },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                align: AlignItems::Stretch,
                justify: JustifyContent::SpaceBetween,
                padding: Padding {
                    top: Dimension::px(12),
                    right: Dimension::px(14),
                    bottom: Dimension::px(12),
                    left: Dimension::px(14),
                },
                row_gap: 6,
                column_gap: 6
            ) [
                IgnoreHitTest,
            ] {
                // Top Header: utility bar (career badge + language toggle) & centered P⊗NIC logo.
                Column (
                    width: Dimension::FULL,
                    align: AlignItems::Center,
                    row_gap: 4,
                    column_gap: 4
                ) [
                    IgnoreHitTest,
                ] {
                    Row (
                        width: Dimension::FULL,
                        align: AlignItems::Center,
                        justify: JustifyContent::SpaceBetween,
                        gap: 8
                    ) [
                        IgnoreHitTest,
                    ] {
                        View (
                            visible: ${ game.revision() > 0 && returning_player(&game) },
                            height: Dimension::px(30),
                            padding: (Dimension::px(10), Dimension::px(0)),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface {
                                skin: Skin::Stat,
                                accent: ColorToken::Secondary,
                            },
                            InteractionFeedback,
                        ] {
                            Text (
                                style: CAPTION,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: ${
                                    let _ = game.revision();
                                    game.read(|g| {
                                        let runs = g.save.runs().max(g.sim.meta.runs);
                                        let wins = g.save.victories().max(g.sim.meta.wins);
                                        let floor = tower_floor_badge(g.sim.meta.tower_best_floor);
                                        if g.lang == Lang::Zh {
                                            format!("局 {runs} · 胜 {wins} · {floor}")
                                        } else {
                                            format!("{runs}R · {wins}W · {floor}")
                                        }
                                    })
                                },
                                capacity: 32
                            )
                        } on Tap {
                            audio::queue_ui(&game, audio::UI_MOVE);
                            game.meta_ui().update(|s| s.show_records());
                        }
                        View (grow: 1, height: Dimension::px(1)) [
                            IgnoreHitTest,
                        ]
                        sandbox_entry_pill (game.clone(), 30, 10)
                        language_switch (game.clone())
                    }
                    View (
                        height: Dimension::px(LOGO_H_PORTRAIT + LOGO_HEADROOM),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) {
                        Row (gap: 6, align: AlignItems::FlexStart) {
                            walk ${ 0..LOGO.len() } with index by index {
                                logo_letter_portrait (game.clone(), index)
                            }
                        }
                    } on Tap {
                        audio::queue_ui(&game, audio::UI_MOVE);
                        game.kick_logo();
                    }
                    Row (gap: 8, align: AlignItems::Center, justify: JustifyContent::Center) [
                        IgnoreHitTest,
                    ] {
                        Text (
                            style: CAPTION,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ i18n::TAGLINE }
                        )
                        View (
                            padding: (Dimension::px(6), Dimension::px(1)),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface {
                                skin: Skin::Key,
                                accent: ColorToken::Primary,
                            },
                            IgnoreHitTest,
                        ] {
                            Text (
                                style: CAPTION,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: concat!("v", env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"))
                            )
                        }
                    }
                }

                // Unobstructed center 3D hero showcase window.
                View (grow: 1, width: Dimension::FULL) [
                    IgnoreHitTest,
                ]

                // Bottom Centered Thumb-Friendly Action Deck.
                Column (
                    width: Dimension::FULL,
                    align: AlignItems::Stretch,
                    row_gap: 8,
                    column_gap: 8
                ) {
                    // Dual Mode Cards (Tower of Crunch | Classic 20-Wave).
                    mode_selector_portrait (game.clone())

                    // Returning-player Quick Deploy / Continue primary CTA.
                    View (
                        visible: ${ returning_player(&game) },
                        width: Dimension::FULL,
                        height: Dimension::px(54),
                        padding: Padding {
                            top: Dimension::px(4),
                            right: Dimension::px(14),
                            bottom: Dimension::px(6),
                            left: Dimension::px(14),
                        },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Primary, accent: ColorToken::Primary },
                        Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 2200 },
                        Glint { game: game.clone(), period_ms: 3400 },
                        InteractionFeedback,
                    ] on Tap { game.quick_deploy(); } {
                        Column (
                            width: Dimension::FULL,
                            align: AlignItems::Center,
                            justify: JustifyContent::Center,
                            row_gap: 2,
                            column_gap: 2
                        ) [IgnoreHitTest] {
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_HEADLINE,
                                height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                                text_color: ColorToken::OnPrimary,
                                text: ${ if game.can_resume() { i18n::CONTINUE_RUN } else { i18n::QUICK_DEPLOY } }
                            )
                            Text (
                                style: CAPTION,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ColorToken::OnPrimary,
                                text: ${
                                    let _ = game.revision();
                                    game.read(|g| {
                                        if let Some(run) = g.checkpoints.preview {
                                            let ch = i18n::phrase(run.character.def().name).get();
                                            let stage = saved_stage(run, g.lang);
                                            return format!("{stage} · {ch} · Lv.{}", run.level);
                                        }
                                        let ch = i18n::phrase(g.selected_character.def().name).get();
                                        let wp = i18n::phrase(g.selected_weapon.def().name).get();
                                        format!("{ch} · {wp} · D{}", g.danger)
                                    })
                                },
                                capacity: 64
                            )
                        }
                    }

                    // Primary Start Game (fresh save) or New Loadout (returning save).
                    Surface (
                        skin: ${ if returning_player(&game) { Skin::Secondary } else { Skin::Primary } },
                        accent: ColorToken::Primary,
                        width: Dimension::FULL,
                        height: ${
                            if returning_player(&game) {
                                Dimension::px(40)
                            } else {
                                Dimension::px(52)
                            }
                        },
                        padding: (Dimension::px(14), Dimension::px(0)),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        InteractionFeedback,
                    ] on Tap {
                        audio::queue_ui(&game, audio::UI_CONFIRM);
                        game.confirm();
                    } {
                        View (
                            visible: ${ !returning_player(&game) },
                            position: Position::Absolute,
                            top: 0,
                            left: 0,
                            width: Dimension::FULL,
                            height: Dimension::FULL
                        ) [
                            Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 2200 },
                            Glint { game: game.clone(), period_ms: 3400 },
                            IgnoreHitTest,
                        ]
                        Text (
                            style: LABEL,
                            font_size: ${
                                if returning_player(&game) {
                                    FontSize::pixels(theme::TEXT_BODY)
                                } else {
                                    FontSize::pixels(theme::TEXT_HEADLINE)
                                }
                            },
                            height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                            text_color: ${
                                if returning_player(&game) {
                                    ColorToken::OnSurface
                                } else {
                                    ColorToken::OnPrimary
                                }
                            },
                            text: ${
                                if returning_player(&game) {
                                    i18n::NEW_LOADOUT
                                } else {
                                    i18n::START_GAME
                                }
                            }
                        ) [IgnoreHitTest]
                    }

                    // Four equal thumb-friendly utility buttons.
                    Row (width: Dimension::FULL, gap: 6, align: AlignItems::Center) {
                        portrait_util_btn (game.clone(), RECORDS_ENTRY, 0)
                        portrait_util_btn (game.clone(), CODEX_ENTRY, 1)
                        portrait_util_btn (game.clone(), AWARDS_ENTRY, 2)
                        portrait_util_btn (game.clone(), SETTINGS_ENTRY, 3)
                    }

                    // Daily Tower Challenge banner.
                    View (
                        width: Dimension::FULL,
                        height: Dimension::px(38),
                        padding: (Dimension::px(12), Dimension::px(0)),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Secondary, accent: ColorToken::Tertiary },
                        InteractionFeedback,
                    ] on Tap {
                        game.request_run_change(crate::model::RunChange::Daily);
                    } {
                        Row (
                            width: Dimension::FULL,
                            height: Dimension::FULL,
                            align: AlignItems::Center,
                            justify: JustifyContent::SpaceBetween,
                            gap: 8
                        ) [IgnoreHitTest] {
                            Text (
                                style: MENU_LABEL,
                                height: Dimension::px(line_box(theme::TEXT_BODY)),
                                text_color: ColorToken::Tertiary,
                                text: ${ i18n::DAILY_TOWER }
                            )
                            Text (
                                style: MENU_BADGE,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ${
                                    let _ = game.revision();
                                    let day = crate::sim::daily_day_code();
                                    if game.read(|g| g.sim.meta.daily_cleared_on(day)) {
                                        ColorToken::Success
                                    } else {
                                        theme::COIN
                                    }
                                },
                                text: ${
                                    let _ = game.revision();
                                    let day = crate::sim::daily_day_code();
                                    let spec = crate::sim::daily_challenge_spec(day);
                                    let hero = i18n::phrase(spec.character.def().name).get();
                                    let (cleared, best) = game.read(|g| {
                                        (
                                            g.sim.meta.daily_cleared_on(day),
                                            g.sim.meta.daily_best_on(day),
                                        )
                                    });
                                    if cleared {
                                        format!("{} · {}", i18n::DAILY_CLEARED.get(), best)
                                    } else if best > 0 {
                                        format!("{hero} · {best}")
                                    } else {
                                        format!("{hero} · {:02}/{:02}", (day / 100) % 100, day % 100)
                                    }
                                },
                                capacity: 32
                            )
                        }
                    }

                    Text (
                        style: CAPTION,
                        width: Dimension::FULL,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ i18n::ENGINE_FOOTER }
                    ) [IgnoreHitTest]
                }
            }
            // 4. Wide Desktop Top-Right Utility Strip (Shared Seed Pill + Profile Pill + Language Toggle).
            Row (
                visible: @width { !is_compact(width) },
                position: Position::Absolute,
                top: 14,
                left: 0,
                width: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(20),
                    bottom: Dimension::px(0),
                    left: Dimension::px(0),
                },
                gap: 10,
                justify: JustifyContent::FlexEnd,
                align: AlignItems::Center
            ) [
                IgnoreHitTest,
            ] {
                View (
                    visible: ${ game.pending_url_challenge().is_some() },
                    height: Dimension::px(34),
                    padding: (Dimension::px(12), Dimension::px(0)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Secondary,
                        accent: theme::COIN,
                    },
                    Pulse {
                        game: game.clone(),
                        accent: theme::COIN,
                        period_ms: 1800,
                    },
                    InteractionFeedback,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${
                            match game.pending_url_challenge() {
                                Some(ch) => {
                                    format!(
                                        "{} {}", i18n::SEED_SHARED_PLAY.get(), crate
                                        ::sim::seed::format_seed_code(ch.seed)
                                    )
                                }
                                None => String::new(),
                            }
                        },
                        capacity: 40
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap { game.start_url_challenge(); }
                View (
                    visible: ${ game.revision() > 0 && returning_player(&game) },
                    height: Dimension::px(34),
                    padding: (Dimension::px(12), Dimension::px(0)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Stat,
                        accent: ColorToken::Secondary,
                    },
                    InteractionFeedback,
                ] {
                    Text (
                        style: CAPTION,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${
                            let _ = game.revision();
                            game.read(|g| {
                                let runs = g.save.runs().max(g.sim.meta.runs);
                                let wins = g.save.victories().max(g.sim.meta.wins);
                                let floor = tower_floor_badge(g.sim.meta.tower_best_floor);
                                if g.lang == Lang::Zh {
                                    format!("局 {runs} · 胜 {wins} · 塔 {floor}")
                                } else {
                                    format!("{runs}R · {wins}W · {floor}")
                                }
                            })
                        },
                        capacity: 32
                    )
                } on Tap {
                    audio::queue_ui(&game, audio::UI_MOVE);
                    game.meta_ui().update(|s| s.show_records());
                }
                sandbox_entry_pill (game.clone(), 34, 12)
                language_switch (game.clone())
            }

            // Compact landscape top-right Staging Sandbox pill (zero touch to TITLE_FOCUS 0..=8).
            Row (
                visible: @width { is_compact(width) && !is_portrait() },
                position: Position::Absolute,
                top: 6,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::px(24),
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(8),
                    bottom: Dimension::px(0),
                    left: Dimension::px(0),
                },
                justify: JustifyContent::FlexEnd,
                align: AlignItems::Center
            ) [
                IgnoreHitTest,
            ] {
                sandbox_entry_pill (game.clone(), 24, 8)
            }

            // Compact & Portrait shared-seed challenge pill (only visible when ?seed= URL was provided).
            Row (
                visible: @width { is_compact(width) && game.pending_url_challenge().is_some() },
                position: Position::Absolute,
                top: 6,
                left: 0,
                width: Dimension::FULL,
                justify: JustifyContent::Center,
                align: AlignItems::Center
            ) [
                IgnoreHitTest,
            ] {
                View (
                    height: Dimension::px(26),
                    padding: Padding::hv_px(10, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Secondary,
                        accent: theme::COIN,
                    },
                    InteractionFeedback,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${
                            match game.pending_url_challenge() {
                                Some(ch) => {
                                    format!(
                                        "{} {}", i18n::SEED_SHARED_PLAY.get(), crate
                                        ::sim::seed::format_seed_code(ch.seed)
                                    )
                                }
                                None => String::new(),
                            }
                        },
                        capacity: 40
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap { game.start_url_challenge(); }
            }

            // 5. Projected Pixel Speech Bubble (desktop right stage & portrait center stage).
            View (
                visible: @width { !is_compact(width) || is_portrait() },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                IgnoreHitTest,
            ] {
                View (
                    visible: ${ stage_bubble().get().visible },
                    position: Position::Absolute,
                    left: ${
                        let area = crate::ui::safe_area::current();
                        let bw = if stage_bubble().get().rumor_id.is_some() { 268 } else { 196 };
                        Fixed::from_int(
                            (stage_bubble().get().x - area.left).clamp(0, (area.content_width() - bw).max(0)),
                        )
                    },
                    top: ${
                        let area = crate::ui::safe_area::current();
                        let bh = if stage_bubble().get().rumor_id.is_some() { 40 } else { 28 };
                        Fixed::from_int(
                            (stage_bubble().get().y - area.top).clamp(0, (area.content_height() - bh).max(0)),
                        )
                    },
                    width: ${ Dimension::px(if stage_bubble().get().rumor_id.is_some() { 268 } else { 196 }) },
                    height: ${ Dimension::px(if stage_bubble().get().rumor_id.is_some() { 40 } else { 28 }) },
                    padding: (Dimension::px(10), Dimension::px(2)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: ColorToken::Primary,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: BUBBLE_TEXT,
                        width: Dimension::FULL,
                        height: ${
                            Dimension::px(
                                if stage_bubble().get().rumor_id.is_some() {
                                    34
                                } else {
                                    line_box(theme::TEXT_CAPTION)
                                },
                            )
                        },
                        text_color: ${
                            if stage_bubble().get().rumor_id.is_some() {
                                theme::COIN
                            } else {
                                ColorToken::OnSurface
                            }
                        },
                        text: ${
                            let b = stage_bubble().get();
                            bubble_phrase(b)
                        }
                    )
                }
            }

            // 6. Subtle right-stage interactive hint above the bottom bar.
            Column (
                visible: @width { !is_compact(width) },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(22),
                    bottom: Dimension::px(36),
                    left: Dimension::px(0),
                },
                align: AlignItems::FlexEnd,
                justify: JustifyContent::FlexEnd
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    visible: ${ game.input_mode() != InputMode::Touch },
                    style: FOOTER_RIGHT,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${
                        if game.input_mode() == InputMode::Gamepad {
                            i18n::STAGE_DRAG_HINT_PAD
                        } else {
                            i18n::STAGE_DRAG_HINT
                        }
                    }
                )
            }

            // 7. Wide Desktop Bottom Adaptive Footer Bar.
            Column (
                visible: @width { !is_compact(width) },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(0),
                    right: Dimension::px(22),
                    bottom: Dimension::px(12),
                    left: Dimension::px(LEFT_MARGIN),
                },
                align: AlignItems::Stretch,
                justify: JustifyContent::FlexEnd
            ) [
                IgnoreHitTest,
            ] {
                Row (
                    width: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Text (
                        style: FOOTER_LEFT,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ i18n::ENGINE_FOOTER }
                    )
                    View (visible: ${ game.input_mode() != InputMode::Touch }) {
                        Text (
                            style: FOOTER_RIGHT,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${
                                if game.input_mode() == InputMode::Gamepad {
                                    i18n::TITLE_HINT_PAD
                                } else {
                                    i18n::TITLE_HINT_KB
                                }
                            }
                        )
                    }
                }
            }
        }
    }
}

/// Wide tri-mode selector cards (Tower of Crunch, Classic 20-Wave, Boss Rush).
#[compose]
fn mode_selector_wide(game: model!(Game)) -> Entity {
    let tower = RunMode::Tower;
    let classic = RunMode::Classic;
    let rush = RunMode::BossRush;
    let t_title = i18n::MODE_TOWER;
    let t_sub = i18n::MODE_TOWER_SHORT;
    let c_title = i18n::MODE_CLASSIC;
    let c_sub = i18n::MODE_CLASSIC_SHORT;
    let r_title = i18n::MODE_BOSS_RUSH;
    let r_sub = i18n::MODE_BOSS_RUSH_SHORT;
    let secondary = ColorToken::Secondary;
    let primary = ColorToken::Primary;
    let tertiary = ColorToken::Tertiary;
    ui! {
        Row (
            width: Dimension::FULL,
            gap: 6,
            align: AlignItems::Stretch,
            translate_x: ${ row_shift_x(&game, game.clock_ms(), game.screen_ms(), 0, TITLE_FOCUS_MODE) }
        ) {
            // Card 1: Tower of Crunch (featured 2.0 mode).
            mode_card (game.clone(), tower, t_title, t_sub, secondary, true, false)
            // Card 2: Classic 20-Wave Arena.
            mode_card (game.clone(), classic, c_title, c_sub, primary, false, false)
            // Card 3: 6-Round Boss Rush Gauntlet.
            mode_card (game.clone(), rush, r_title, r_sub, tertiary, false, false)
        }
    }
}

#[compose]
fn mode_card(
    game: model!(Game),
    mode: RunMode,
    title: Phrase,
    subtitle: Phrase,
    accent: ColorToken,
    featured: bool,
    portrait: bool,
) -> Entity {
    ui! {
        Column (
            grow: 1,
            height: Dimension::px(54),
            padding: (Dimension::px(if portrait { 6 } else { 8 }), Dimension::px(6)),
            align: AlignItems::Stretch,
            justify: JustifyContent::Center,
            row_gap: 3,
            column_gap: 3
        ) [
            InteractionFeedback,
        ] {
            Surface (
                skin: ${
                    if game.selected_mode() == mode {
                        Skin::Secondary
                    } else if title_mode_hover(&game) == Some(mode) {
                        Skin::Card
                    } else {
                        Skin::Quiet
                    }
                },
                accent: ${
                    if game.selected_mode() == mode || title_mode_hover(&game) == Some(mode) {
                        accent
                    } else {
                        theme::EDGE_SOFT
                    }
                },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                SurfaceTrim {
                    accent_edge: Some(true),
                    accent_band: Some(true),
                    ..Default::default()
                },
                IgnoreHitTest,
            ]
            View (
                visible: ${
                    game.focus_index() == TITLE_FOCUS_MODE && game.selected_mode() == mode
                        && title_mode_hover(&game).is_none() && game.input_mode() != InputMode::Touch
                },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Pulse {
                    game: game.clone(),
                    accent,
                    period_ms: 1700,
                },
                IgnoreHitTest,
            ]
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                gap: 4
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    grow: 1,
                    style: MODE_TITLE,
                    height: Dimension::px(line_box(theme::TEXT_BODY)),
                    text_color: ${
                        if game.selected_mode() == mode || title_mode_hover(&game) == Some(mode) {
                            ColorToken::OnSurface
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ title }
                )
                View (
                    visible: ${ featured && !portrait },
                    height: Dimension::px(18),
                    padding: Padding::hv_px(5, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    shrink: 0
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: CAPTION,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ if game.selected_mode() == mode { accent } else { ColorToken::OnSurfaceVariant } },
                        text: ${ i18n::MODE_BADGE_MAIN },
                        shrink: 0
                    )
                }
            }
            Text (
                style: MODE_SUB,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ subtitle }
            )
        }
            on HoverChanged(on_mode_card_hover::callback(game.clone(), mode))
            on Tap {
                game.set_mode(mode);
                game.reset_title_focus_to_default();
            }
    }
}

#[compose]
fn mode_selector_compact(game: model!(Game)) -> Entity {
    let tower = RunMode::Tower;
    let classic = RunMode::Classic;
    let rush = RunMode::BossRush;
    let t_title = i18n::MODE_TOWER;
    let c_title = i18n::MODE_CLASSIC;
    let r_title = i18n::MODE_BOSS_RUSH;
    let secondary = ColorToken::Secondary;
    let primary = ColorToken::Primary;
    let tertiary = ColorToken::Tertiary;
    ui! {
        Row (
            width: Dimension::FULL,
            gap: 3,
            padding: Padding::px(2),
            align: AlignItems::Center
        ) [
            Surface {
                skin: Skin::Well,
                accent: ColorToken::Secondary,
            },
        ] {
            compact_mode_tab (game.clone(), tower, t_title, secondary)
            compact_mode_tab (game.clone(), classic, c_title, primary)
            compact_mode_tab (game.clone(), rush, r_title, tertiary)
        }
    }
}

#[compose]
fn compact_mode_tab(
    game: model!(Game),
    mode: RunMode,
    label: Phrase,
    accent: ColorToken,
) -> Entity {
    ui! {
        Surface (
            skin: ${ if game.selected_mode() == mode { Skin::Secondary } else { Skin::Quiet } },
            accent: ${ if game.selected_mode() == mode { accent } else { theme::EDGE_SOFT } },
            grow: 1,
            min_width: 0,
            height: ${
                Dimension::px(
                    if crate::ui::safe_area::current().content_height() >= 300 { 28 } else { 22 },
                )
            },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            SurfaceTrim {
                accent_edge: Some(true),
                accent_band: Some(true),
                ..Default::default()
            },
            InteractionFeedback,
        ] {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ label }
            )
        } on Tap {
            game.set_mode(mode);
            game.reset_title_focus_to_default();
        }
    }
}

/// Returning-player 1-click Quick Deploy button with live remembered loadout sub-line.
#[compose]
fn quick_deploy_row(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ returning_player(&game) },
            width: Dimension::FULL,
            height: Dimension::px(60)
        ) {
            View (
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: Padding {
                    top: Dimension::px(4),
                    right: Dimension::px(14),
                    bottom: Dimension::px(9),
                    left: Dimension::px(14),
                },
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                translate_x: ${ row_shift_x(&game, game.clock_ms(), game.screen_ms(), 1, TITLE_FOCUS_QUICK) }
            ) [
                HitTarget,
                Surface {
                    skin: Skin::Primary,
                    accent: ColorToken::Primary,
                },
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Primary,
                    period_ms: 2200,
                },
                Glint {
                    game: game.clone(),
                    period_ms: 3400,
                },
                InteractionFeedback,
            ] {
                Row (
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween,
                    gap: 8
                ) [
                    IgnoreHitTest,
                ] {
                    Column (grow: 1, row_gap: 2, column_gap: 2, align: AlignItems::FlexStart) {
                        Row (gap: 6, align: AlignItems::Center) {
                            focus_chevron_primary (game.clone(), TITLE_FOCUS_QUICK)
                            Text (
                                style: PRIMARY_TITLE,
                                height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                                text: ${ if game.can_resume() { i18n::CONTINUE_RUN } else { i18n::QUICK_DEPLOY } }
                            )
                        }
                        Text (
                            style: PRIMARY_SUB,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${
                                let _ = game.revision();
                                game.read(|g| {
                                    if let Some(run) = g.checkpoints.preview {
                                        let ch = i18n::phrase(run.character.def().name).get();
                                        let stage = saved_stage(run, g.lang);
                                        return format!("{stage} · {ch} · Lv.{}", run.level);
                                    }
                                    let ch = i18n::phrase(g.selected_character.def().name).get();
                                    let wp = i18n::phrase(g.selected_weapon.def().name).get();
                                    let mode = match g.selected_mode {
                                        RunMode::Tower => i18n::MODE_TOWER.get(),
                                        RunMode::Classic => i18n::MODE_CLASSIC.get(),
                                        RunMode::BossRush => i18n::MODE_BOSS_RUSH.get(),
                                    };
                                    let d = g.danger;
                                    if g.selected_tainted {
                                        format!("{mode} · [{ch}] · {wp} · D{d}")
                                    } else {
                                        format!("{mode} · {ch} · {wp} · D{d}")
                                    }
                                })
                            },
                            capacity: 64
                        )
                    }
                    View (visible: ${ row_focused(&game, TITLE_FOCUS_QUICK) }) {
                        prompt_cap_on_primary (game.clone(), PROMPT_CONFIRM)
                    }
                }
            }
        }
            on HoverChanged(on_title_row_hover::callback(game.clone(), TITLE_FOCUS_QUICK))
            on Tap { game.quick_deploy(); }
    }
}

/// Start Game (fresh save: primary gold CTA) or Select Hero & Gear (returning: prominent secondary).
#[compose]
fn start_or_loadout_row(game: model!(Game)) -> Entity {
    ui! {
        View (
            width: Dimension::FULL,
            height: ${ if returning_player(&game) { Dimension::px(38) } else { Dimension::px(50) } }
        ) {
            Surface (
                skin: ${ if returning_player(&game) { Skin::Secondary } else { Skin::Primary } },
                accent: ColorToken::Primary,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: (Dimension::px(14), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                translate_x: ${ row_shift_x(&game, game.clock_ms(), game.screen_ms(), 2, TITLE_FOCUS_START) }
            ) [
                HitTarget,
                InteractionFeedback,
            ] {
                // Fresh save adds the glowing Pulse + Glint overlay on Start Game.
                View (
                    visible: ${ !returning_player(&game) },
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL
                ) [
                    Pulse {
                        game: game.clone(),
                        accent: ColorToken::Primary,
                        period_ms: 2200,
                    },
                    Glint {
                        game: game.clone(),
                        period_ms: 3400,
                    },
                    IgnoreHitTest,
                ]
                View (
                    visible: ${ returning_player(&game) && row_focused(&game, TITLE_FOCUS_START) },
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL
                ) [
                    Pulse {
                        game: game.clone(),
                        accent: ColorToken::Primary,
                        period_ms: 1700,
                    },
                    IgnoreHitTest,
                ]
                Row (
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween,
                    gap: 8
                ) [
                    IgnoreHitTest,
                ] {
                    Row (grow: 1, gap: 6, align: AlignItems::Center) {
                        View (
                            width: Dimension::px(10),
                            height: Dimension::px(12),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            IgnoreHitTest,
                        ] {
                            Text (
                                visible: ${ row_focused(&game, TITLE_FOCUS_START) },
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ${ if returning_player(&game) { ColorToken::Primary } else { ColorToken::OnPrimary } },
                                text: ">"
                            )
                        }
                        Text (
                            style: PRIMARY_TITLE,
                            font_size: ${
                                if returning_player(&game) {
                                    FontSize::pixels(theme::TEXT_BODY)
                                } else {
                                    FontSize::pixels(theme::TEXT_HEADLINE)
                                }
                            },
                            height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                            text_color: ${ if returning_player(&game) { ColorToken::OnSurface } else { ColorToken::OnPrimary } },
                            text: ${ if returning_player(&game) { i18n::NEW_LOADOUT } else { i18n::START_GAME } }
                        )
                    }
                    View (
                        visible: ${ !returning_player(&game) && row_focused(&game, TITLE_FOCUS_START) }
                    ) {
                        prompt_cap_on_primary (game.clone(), PROMPT_CONFIRM)
                    }
                }
            }
        }
            on HoverChanged(on_title_row_hover::callback(game.clone(), TITLE_FOCUS_START))
            on Tap {
                audio::queue_ui(&game, audio::UI_CONFIRM);
                game.confirm();
            }
    }
}

#[compose]
fn nav_row_records(game: model!(Game)) -> Entity {
    let accent = ColorToken::Secondary;
    ui! {
        View (width: Dimension::FULL, height: Dimension::px(34)) {
            Surface (
                skin: ${ if row_focused(&game, TITLE_FOCUS_RECORDS) { Skin::Secondary } else { Skin::Quiet } },
                accent: accent,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: (Dimension::px(14), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                translate_x: ${ row_shift_x(&game, game.clock_ms(), game.screen_ms(), 3, TITLE_FOCUS_RECORDS) }
            ) [
                HitTarget,
                InteractionFeedback,
            ] {
                row_focus_chrome (game.clone(), TITLE_FOCUS_RECORDS, accent)
                Row (
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween,
                    gap: 8
                ) [
                    IgnoreHitTest,
                ] {
                    Row (grow: 1, gap: 6, align: AlignItems::Center) {
                        focus_chevron (game.clone(), TITLE_FOCUS_RECORDS)
                        Text (
                            style: MENU_LABEL,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text: ${ i18n::CAREER_RECORDS }
                        )
                    }
                    Row (gap: 6, align: AlignItems::Center) {
                        Text (
                            style: MENU_BADGE,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${
                                let _ = game.revision();
                                game.read(|g| {
                                    let fl = tower_floor_badge(g.sim.meta.tower_best_floor);
                                    if g.sim.meta.tower_best_floor > 0 {
                                        format!("{fl} · W{}", g.sim.meta.best_wave)
                                    } else if g.save.runs() > 0 {
                                        format!("W{}", g.sim.meta.best_wave)
                                    } else {
                                        String::new()
                                    }
                                })
                            },
                            capacity: 18
                        )
                        key_hint_pill (game.clone(), "R")
                    }
                }
            }
        }
            on HoverChanged(on_title_row_hover::callback(game.clone(), TITLE_FOCUS_RECORDS))
            on Tap {
                audio::queue_ui(&game, audio::UI_MOVE);
                game.meta_ui().update(|s| s.show_records());
            }
    }
}

#[compose]
fn nav_row_codex(game: model!(Game)) -> Entity {
    let accent = ColorToken::Primary;
    ui! {
        View (width: Dimension::FULL, height: Dimension::px(34)) {
            Surface (
                skin: ${ if row_focused(&game, TITLE_FOCUS_CODEX) { Skin::Secondary } else { Skin::Quiet } },
                accent: accent,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: (Dimension::px(14), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                translate_x: ${ row_shift_x(&game, game.clock_ms(), game.screen_ms(), 4, TITLE_FOCUS_CODEX) }
            ) [
                HitTarget,
                InteractionFeedback,
            ] {
                row_focus_chrome (game.clone(), TITLE_FOCUS_CODEX, accent)
                Row (
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween,
                    gap: 8
                ) [
                    IgnoreHitTest,
                ] {
                    Row (grow: 1, gap: 6, align: AlignItems::Center) {
                        focus_chevron (game.clone(), TITLE_FOCUS_CODEX)
                        Text (
                            style: MENU_LABEL,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text: ${ CODEX_ENTRY }
                        )
                    }
                    Row (gap: 6, align: AlignItems::Center) {
                        Text (
                            style: MENU_BADGE,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${
                                let _ = game.revision();
                                format!("{}%", game.read(| g | g.sim.meta.codex_pct()))
                            },
                            capacity: 8
                        )
                        key_hint_pill (game.clone(), "C")
                    }
                }
            }
        }
            on HoverChanged(on_title_row_hover::callback(game.clone(), TITLE_FOCUS_CODEX))
            on Tap {
                audio::queue_ui(&game, audio::UI_MOVE);
                game.meta_ui().update(|s| s.show(false));
            }
    }
}

#[compose]
fn nav_row_achievements(game: model!(Game)) -> Entity {
    let accent = ColorToken::Primary;
    ui! {
        View (width: Dimension::FULL, height: Dimension::px(34)) {
            Surface (
                skin: ${ if row_focused(&game, TITLE_FOCUS_ACH) { Skin::Secondary } else { Skin::Quiet } },
                accent: accent,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: (Dimension::px(14), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                translate_x: ${ row_shift_x(&game, game.clock_ms(), game.screen_ms(), 5, TITLE_FOCUS_ACH) }
            ) [
                HitTarget,
                InteractionFeedback,
            ] {
                row_focus_chrome (game.clone(), TITLE_FOCUS_ACH, accent)
                Row (
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween,
                    gap: 8
                ) [
                    IgnoreHitTest,
                ] {
                    Row (grow: 1, gap: 6, align: AlignItems::Center) {
                        focus_chevron (game.clone(), TITLE_FOCUS_ACH)
                        Text (
                            style: MENU_LABEL,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text: ${ ACHIEVEMENTS_ENTRY }
                        )
                    }
                    Row (gap: 6, align: AlignItems::Center) {
                        Text (
                            style: MENU_BADGE,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${
                                let _ = game.revision();
                                format!("{}/{ACH_COUNT}", game.read(| g | g.sim.meta.ach_done_count()))
                            },
                            capacity: 12
                        )
                        key_hint_pill (game.clone(), "A")
                    }
                }
            }
        }
            on HoverChanged(on_title_row_hover::callback(game.clone(), TITLE_FOCUS_ACH))
            on Tap {
                audio::queue_ui(&game, audio::UI_MOVE);
                game.meta_ui().update(|s| s.show(true));
            }
    }
}

#[compose]
fn nav_row_settings(game: model!(Game)) -> Entity {
    let accent = ColorToken::Primary;
    ui! {
        View (width: Dimension::FULL, height: Dimension::px(34)) {
            Surface (
                skin: ${ if row_focused(&game, TITLE_FOCUS_SETTINGS) { Skin::Secondary } else { Skin::Quiet } },
                accent: accent,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: (Dimension::px(14), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                translate_x: ${ row_shift_x(&game, game.clock_ms(), game.screen_ms(), 6, TITLE_FOCUS_SETTINGS) }
            ) [
                HitTarget,
                InteractionFeedback,
            ] {
                row_focus_chrome (game.clone(), TITLE_FOCUS_SETTINGS, accent)
                Row (
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween,
                    gap: 8
                ) [
                    IgnoreHitTest,
                ] {
                    Row (grow: 1, gap: 6, align: AlignItems::Center) {
                        focus_chevron (game.clone(), TITLE_FOCUS_SETTINGS)
                        Text (
                            style: MENU_LABEL,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text: ${ SETTINGS_ENTRY }
                        )
                    }
                    key_hint_pill (game.clone(), "S")
                }
            }
        }
            on HoverChanged(on_title_row_hover::callback(game.clone(), TITLE_FOCUS_SETTINGS))
            on Tap {
                audio::queue_ui(&game, audio::UI_MOVE);
                game.open_settings();
            }
    }
}

#[compose]
fn nav_row_daily(game: model!(Game)) -> Entity {
    let accent = ColorToken::Tertiary;
    ui! {
        View (width: Dimension::FULL, height: Dimension::px(36)) {
            View (
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: (Dimension::px(14), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                translate_x: ${ row_shift_x(&game, game.clock_ms(), game.screen_ms(), 7, TITLE_FOCUS_DAILY) }
            ) [
                HitTarget,
                Surface {
                    skin: Skin::Secondary,
                    accent: ColorToken::Tertiary,
                },
                InteractionFeedback,
            ] {
                row_focus_chrome (game.clone(), TITLE_FOCUS_DAILY, accent)
                Row (
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween,
                    gap: 8
                ) [
                    IgnoreHitTest,
                ] {
                    Row (grow: 1, gap: 6, align: AlignItems::Center) {
                        focus_chevron (game.clone(), TITLE_FOCUS_DAILY)
                        Text (
                            style: MENU_LABEL,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ColorToken::Tertiary,
                            text: ${ i18n::DAILY_TOWER }
                        )
                    }
                    Row (gap: 6, align: AlignItems::Center) {
                        Text (
                            style: MENU_BADGE,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                let _ = game.revision();
                                let day = crate::sim::daily_day_code();
                                if game.read(|g| g.sim.meta.daily_cleared_on(day)) {
                                    ColorToken::Success
                                } else {
                                    theme::COIN
                                }
                            },
                            text: ${
                                let _ = game.revision();
                                let day = crate::sim::daily_day_code();
                                let spec = crate::sim::daily_challenge_spec(day);
                                let hero = i18n::phrase(spec.character.def().name).get();
                                let (cleared, best) = game
                                    .read(|g| { (g.sim.meta.daily_cleared_on(day), g.sim.meta.daily_best_on(day)) });
                                if cleared {
                                    format!("{} · {}", i18n::DAILY_CLEARED.get(), best)
                                } else if best > 0 {
                                    format!("{hero} · {best}")
                                } else {
                                    format!("{hero} · {:02}/{:02}", (day / 100) % 100, day % 100)
                                }
                            },
                            capacity: 32
                        )
                        key_hint_pill (game.clone(), "D")
                    }
                }
            }
        }
            on HoverChanged(on_title_row_hover::callback(game.clone(), TITLE_FOCUS_DAILY))
            on Tap { game.request_run_change(crate::model::RunChange::Daily); }
    }
}

#[cfg(not(any(target_arch = "wasm32", target_os = "ios")))]
#[compose]
fn nav_row_quit(game: model!(Game)) -> Entity {
    let accent = ColorToken::Error;
    ui! {
        View (width: Dimension::FULL, height: Dimension::px(34)) {
            Surface (
                skin: ${ if row_focused(&game, TITLE_FOCUS_QUIT) { Skin::Secondary } else { Skin::Quiet } },
                accent: accent,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: (Dimension::px(14), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                translate_x: ${ row_shift_x(&game, game.clock_ms(), game.screen_ms(), 8, TITLE_FOCUS_QUIT) }
            ) [
                HitTarget,
                InteractionFeedback,
            ] {
                row_focus_chrome (game.clone(), TITLE_FOCUS_QUIT, accent)
                Row (
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween,
                    gap: 8
                ) [
                    IgnoreHitTest,
                ] {
                    Row (grow: 1, gap: 6, align: AlignItems::Center) {
                        focus_chevron (game.clone(), TITLE_FOCUS_QUIT)
                        Text (
                            style: MENU_LABEL,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ${
                                if game.focus_index() == TITLE_FOCUS_QUIT {
                                    ColorToken::Error
                                } else {
                                    ColorToken::OnSurfaceVariant
                                }
                            },
                            text: ${ i18n::QUIT_GAME }
                        )
                    }
                }
            }
        }
            on HoverChanged(on_title_row_hover::callback(game.clone(), TITLE_FOCUS_QUIT))
            on Tap {
                audio::queue_ui(&game, audio::UI_MOVE);
                game.request_quit();
            }
    }
}

#[cfg(any(target_arch = "wasm32", target_os = "ios"))]
#[compose]
fn nav_row_quit(_game: model!(Game)) -> Entity {
    ui! {
        View (visible: ${ false }, width: Dimension::px(0), height: Dimension::px(0))
    }
}

/// Active focus pulse border shared by secondary vertical rows.
#[compose]
fn row_focus_chrome(game: model!(Game), slot: u8, accent: ColorToken) -> Entity {
    ui! {
        View (
            visible: ${ row_focused(&game, slot) },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL
        ) [
            Pulse {
                game: game.clone(),
                accent,
                period_ms: 1700,
            },
            IgnoreHitTest,
        ]
    }
}

/// Crisp arcade pixel cursor chevron shown on the active focused row.
#[compose]
fn focus_chevron(game: model!(Game), slot: u8) -> Entity {
    ui! {
        View (
            width: Dimension::px(10),
            height: Dimension::px(12),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            IgnoreHitTest,
        ] {
            Text (
                visible: ${ game.focus_index() == slot && game.input_mode() != InputMode::Touch },
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::Primary,
                text: ">"
            )
        }
    }
}

#[compose]
fn focus_chevron_primary(game: model!(Game), slot: u8) -> Entity {
    ui! {
        View (
            width: Dimension::px(10),
            height: Dimension::px(12),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            IgnoreHitTest,
        ] {
            Text (
                visible: ${ game.focus_index() == slot && game.input_mode() != InputMode::Touch },
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnPrimary,
                text: ">"
            )
        }
    }
}

#[compose]
fn key_hint_pill(game: model!(Game), key: &'static str) -> Entity {
    ui! {
        View (
            visible: ${ game.input_mode() == InputMode::Keyboard },
            min_width: Dimension::px(20),
            height: Dimension::px(18),
            padding: (Dimension::px(4), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::Key,
                accent: ColorToken::Primary,
            },
            IgnoreHitTest,
        ] {
            Text (
                style: CAPTION,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ key }
            )
        }
    }
}

#[compose]
fn compact_util_btn(game: model!(Game), label: Phrase, kind: u8) -> Entity {
    let focus_slot = match kind {
        0 => TITLE_FOCUS_RECORDS,
        1 => TITLE_FOCUS_CODEX,
        2 => TITLE_FOCUS_ACH,
        _ => TITLE_FOCUS_SETTINGS,
    };
    ui! {
        View (
            grow: 1,
            min_width: 0,
            height: ${
                Dimension::px(
                    if crate::ui::safe_area::current().content_height() >= 300 { 28 } else { 22 },
                )
            },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::Quiet,
                accent: ColorToken::Primary,
            },
            InteractionFeedback,
        ] {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.focus_index() == focus_slot && game.input_mode() != InputMode::Touch }
            ) [
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Primary,
                    period_ms: 1400,
                },
                IgnoreHitTest,
            ]
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ label }
            )
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            match kind {
                0 => game.meta_ui().update(|s| s.show_records()),
                1 => game.meta_ui().update(|s| s.show(false)),
                2 => game.meta_ui().update(|s| s.show(true)),
                _ => {
                    game.open_settings();
                }
            }
        }
    }
}

/// Title-screen direct collection shortcuts.
pub fn title_key(game: &GameHandle, key: &Key) -> bool {
    if !key.pressed || key.repeat == Some(true) {
        return false;
    }
    let Some(physical) = key.physical else {
        return false;
    };
    if settings_key(game, key) {
        return true;
    }
    match physical {
        PhysicalKey::KeyC => game.meta_ui().update(|state| state.show(false)),
        PhysicalKey::KeyA => game.meta_ui().update(|state| state.show(true)),
        PhysicalKey::KeyR => game.meta_ui().update(|state| state.show_records()),
        PhysicalKey::KeyS => game.open_settings(),
        _ => return false,
    }
    true
}

#[compose]
fn mode_selector_portrait(game: model!(Game)) -> Entity {
    let tower = RunMode::Tower;
    let classic = RunMode::Classic;
    let rush = RunMode::BossRush;
    let t_title = i18n::MODE_TOWER;
    let t_sub = i18n::MODE_TOWER_SHORT;
    let c_title = i18n::MODE_CLASSIC;
    let c_sub = i18n::MODE_CLASSIC_SHORT;
    let r_title = i18n::MODE_BOSS_RUSH;
    let r_sub = i18n::MODE_BOSS_RUSH_SHORT;
    let secondary = ColorToken::Secondary;
    let primary = ColorToken::Primary;
    let tertiary = ColorToken::Tertiary;
    ui! {
        Row (width: Dimension::FULL, gap: 6, align: AlignItems::Stretch) {
            mode_card (game.clone(), tower, t_title, t_sub, secondary, true, true)
            mode_card (game.clone(), classic, c_title, c_sub, primary, false, true)
            mode_card (game.clone(), rush, r_title, r_sub, tertiary, false, true)
        }
    }
}

#[compose]
fn portrait_util_btn(game: model!(Game), label: Phrase, kind: u8) -> Entity {
    ui! {
        View (
            grow: 1,
            height: Dimension::px(38),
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
                style: LABEL,
                font_size: theme::TEXT_BODY,
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                text: ${ label }
            ) [
                IgnoreHitTest,
            ]
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            match kind {
                0 => game.meta_ui().update(|s| s.show_records()),
                1 => game.meta_ui().update(|s| s.show(false)),
                2 => game.meta_ui().update(|s| s.show(true)),
                _ => {
                    game.open_settings();
                }
            }
        }
    }
}

#[compose]
fn logo_letter_portrait(game: model!(Game), index: usize) -> Entity {
    let w_portrait = glyph_width(index, LOGO_H_PORTRAIT);
    ui! {
        Column (
            align: AlignItems::Center,
            row_gap: 0,
            column_gap: 0,
            translate_y: ${ logo_lift_at(game.clock_ms(), game.logo_kick_ms(), index) }
        ) {
            View (
                width: Dimension::px(1),
                height: Dimension::px(LOGO_HEADROOM)
            )
            View (
                width: Dimension::px(w_portrait),
                height: Dimension::px(LOGO_H_PORTRAIT)
            ) [
                LogoGlyph {
                    game: game.clone(),
                    index,
                },
                IgnoreHitTest,
            ]
        }
    }
}

#[compose]
fn logo_letter(game: model!(Game), index: usize) -> Entity {
    let w_compact = glyph_width(index, LOGO_H_COMPACT);
    let w_wide = glyph_width(index, LOGO_H_WIDE);
    ui! {
        Column (
            align: AlignItems::Center,
            row_gap: 0,
            column_gap: 0,
            translate_y: ${ logo_lift_at(game.clock_ms(), game.logo_kick_ms(), index) }
        ) {
            View (
                width: Dimension::px(1),
                height: Dimension::px(LOGO_HEADROOM)
            )
            View (
                visible: @width { !is_compact(width) },
                width: Dimension::px(w_wide),
                height: Dimension::px(LOGO_H_WIDE)
            ) [
                LogoGlyph {
                    game: game.clone(),
                    index,
                },
                IgnoreHitTest,
            ]
            View (
                visible: @width { is_compact(width) },
                width: Dimension::px(w_compact),
                height: Dimension::px(LOGO_H_COMPACT)
            ) [
                LogoGlyph {
                    game: game.clone(),
                    index,
                },
                IgnoreHitTest,
            ]
        }
    }
}

/// Compact gold-accent Staging Sandbox entry pill mounted in the Title utility strip
/// (leaves `TITLE_FOCUS 0..=8` and `title_row_slide: [Fixed; 9]` completely untouched).
#[compose]
fn sandbox_entry_pill(game: model!(Game), height: i32, pad_x: i32) -> Entity {
    ui! {
        View (
            height: Dimension::px(height),
            padding: Padding::hv_px(pad_x, 0),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
        ) [
            Surface {
                skin: Skin::Secondary,
                accent: theme::COIN,
            },
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            InteractionFeedback,
        ] {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: theme::COIN,
                text: ${ i18n::SANDBOX_ENTRY }
            ) [
                IgnoreHitTest,
            ]
        } on Tap {
            audio::queue_ui(&game, audio::UI_CONFIRM);
            game.enter_sandbox();
        }
    }
}

/// Sleek top-right language toggle with sliding thumb.
#[compose]
fn language_switch(game: model!(Game)) -> Entity {
    ui! {
        View (padding: Padding::px(3)) [
            Surface {
                skin: Skin::Well,
                accent: ColorToken::Primary,
            },
        ] {
            View (
                width: Dimension::px(SEGMENT_W * 2 + SEGMENT_GAP),
                height: Dimension::px(26)
            ) {
                Row (width: Dimension::FULL, height: Dimension::FULL, gap: SEGMENT_GAP) {
                    segment (game.clone(), ${ Lang::Zh })
                    segment (game.clone(), ${ Lang::En })
                }
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: ${ game.lang_thumb() * Fixed::from_int(SEGMENT_W + SEGMENT_GAP) },
                    width: Dimension::px(SEGMENT_W),
                    height: Dimension::px(26)
                ) [
                    Surface {
                        skin: Skin::Primary,
                        accent: ColorToken::Primary,
                    },
                    IgnoreHitTest,
                ]
                Row (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    gap: SEGMENT_GAP
                ) [
                    IgnoreHitTest,
                ] {
                    segment_label (game.clone(), ${ Lang::Zh }, ${ i18n::LANG_ZH })
                    segment_label (game.clone(), ${ Lang::En }, ${ i18n::LANG_EN })
                }
            }
        }
    }
}

#[compose]
fn segment(game: model!(Game), lang: prop!(Lang)) -> Entity {
    ui! {
        View (width: Dimension::px(SEGMENT_W), height: Dimension::px(26)) [
            Surface {
                skin: Skin::Key,
                accent: ColorToken::Primary,
            },
            InteractionFeedback,
        ] on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            game.set_lang(lang.get());
        }
    }
}

#[compose]
fn segment_label(game: model!(Game), lang: prop!(Lang), label: prop!(Phrase)) -> Entity {
    ui! {
        View (
            width: Dimension::px(SEGMENT_W),
            height: Dimension::px(26),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if game.lang() == lang.get() {
                        ColorToken::OnPrimary
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ label }
            )
        }
    }
}
