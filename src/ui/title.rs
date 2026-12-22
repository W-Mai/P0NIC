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

use core::cell::RefCell;

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::input::event::PointerCursor;
use mirui::input::event::input::{Key, PhysicalKey};
use mirui::prelude::*;
use mirui::render::command::{CompositeMode, DrawCommand};
use mirui::ui::widgets::{ParagraphStyle, Text, TextAlign, TextOverflow, TextVerticalAlign};
use mirui::ui::{ComputedRect, IgnoreHitTest, InteractionFeedback};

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
use crate::ui::codex::meta_ui;
use crate::ui::live::{Glint, Pulse};
use crate::ui::records::tower_floor_badge;
use crate::ui::settings::{settings_key, settings_ui};
use crate::ui::surface::{Backdrop, Skin, Surface, alpha, fill, fill_linear};
use crate::ui::widgets::{
    CAPTION, LABEL, PROMPT_CONFIRM, is_compact, is_portrait, line_box, prompt_cap_on_primary,
};
use crate::view::menu::{menu_stage, slot_banter, stage_bubble};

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
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const CODEX_ENTRY: Phrase = Phrase::new("Codex", "图鉴");
const AWARDS_ENTRY: Phrase = Phrase::new("Awards", "成就");
const ACHIEVEMENTS_ENTRY: Phrase = Phrase::new("Achievements", "成就");
const SETTINGS_ENTRY: Phrase = Phrase::new("Settings", "设置");
const RECORDS_ENTRY: Phrase = i18n::RECORDS;
const LOGO: [&str; 5] = ["P", "0", "N", "I", "C"];
const PANIC_MARK_INDEX: usize = 1;

/// Tag component marking one Title menu focus row so pointer hover syncs `focus_index`.
#[component]
pub struct TitleMenuItem {
    pub slot: u8,
    pub compact: bool,
}

/// Tag component marking an individual Mode selector card so hovering highlights
/// that exact card without hijacking focus or falsely pulsing the other mode.
#[component]
pub struct TitleModeCard {
    pub mode: RunMode,
    pub portrait: bool,
}

thread_local! {
    static LAST_HOVER_POS: RefCell<[Fixed; 2]> = const { RefCell::new([Fixed::ZERO; 2]) };
    static HOVER_DRIVEN_QUIT: RefCell<bool> = const { RefCell::new(false) };
    static TITLE_MODE_HOVER: Signal<Option<RunMode>> = Signal::new(None);
    static TITLE_ROW_SLIDE: Signal<[Fixed; 9]> = Signal::new([Fixed::ZERO; 9]);
}

fn title_mode_hover() -> Option<RunMode> {
    TITLE_MODE_HOVER.with(Signal::get)
}

fn set_title_mode_hover(mode: Option<RunMode>) {
    TITLE_MODE_HOVER.with(|s| {
        if s.get_untracked() != mode {
            s.set(mode);
        }
    });
}

fn title_row_slide(slot: u8) -> Fixed {
    TITLE_ROW_SLIDE.with(|s| s.get()[usize::from(slot.min(8))])
}

/// Clear Title mouse-hover state when keyboard or gamepad takes over navigation.
pub fn clear_title_hover() {
    set_title_mode_hover(None);
    HOVER_DRIVEN_QUIT.with(|flag| *flag.borrow_mut() = false);
}

/// Syncs mouse hover over Title menu items into `Game::focus_index` only when
/// the pointer actually moves, smoothly eases vertical focus slide, and tracks
/// per-card Mode hover so hovering the unselected mode highlights that exact card.
#[system(order = Normal)]
pub fn sync_title_hover(
    game: model!(Game),
    cursor: res!(PointerCursor),
    items: query!(TitleMenuItem, ComputedRect),
    mode_cards: query!(TitleModeCard, ComputedRect),
) {
    let overlay_open = meta_ui().get().open || settings_ui().get().open;
    let active =
        !overlay_open && game.pending_run_change().is_none() && game.screen() == Screen::Title;
    if !active {
        if cursor.present {
            LAST_HOVER_POS.with(|last| *last.borrow_mut() = [cursor.x, cursor.y]);
        }
        clear_title_hover();
        TITLE_ROW_SLIDE.with(|s| {
            let cur = s.get_untracked();
            if cur.iter().any(|v| !v.is_zero()) {
                s.set([Fixed::ZERO; 9]);
            }
        });
        return;
    }

    // Smoothly ease each vertical row's focus nudge (0 <-> 4px) so hovering or
    // stepping with arrows glides instead of snapping 6px in a single frame.
    let focus_slot = usize::from(game.focus_index().min(8));
    let show_nudge = game.input_mode() != InputMode::Touch;
    TITLE_ROW_SLIDE.with(|s| {
        let cur = s.get_untracked();
        let mut next = cur;
        let mut changed = false;
        for (slot, val) in next.iter_mut().enumerate() {
            let target =
                if show_nudge && slot != usize::from(TITLE_FOCUS_MODE) && slot == focus_slot {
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
            s.set(next);
        }
    });

    if !cursor.present {
        return;
    }
    let pos = [cursor.x, cursor.y];
    let moved = LAST_HOVER_POS.with(|last| {
        let mut prev = last.borrow_mut();
        let diff = (pos[0] - prev[0]).abs() + (pos[1] - prev[1]).abs();
        if diff > Fixed::from_ratio(1, 2) {
            *prev = pos;
            true
        } else {
            false
        }
    });
    if !moved {
        return;
    }

    let safe_w = Fixed::from_int(crate::ui::safe_area::current().content_width());
    let portrait = is_portrait();
    let compact_layout = is_compact(safe_w);

    // 1. Check individual Mode selector cards first so hovering the unselected
    //    card highlights that card cleanly without trapping Enter on Mode toggle.
    let mut hovered_mode = None;
    for (card, rect) in mode_cards {
        if card.portrait != portrait || (!portrait && compact_layout) {
            continue;
        }
        let r = rect.0;
        if r.w > Fixed::ZERO
            && r.h > Fixed::ZERO
            && pos[0] >= r.x
            && pos[0] <= r.x + r.w
            && pos[1] >= r.y
            && pos[1] <= r.y + r.h
        {
            hovered_mode = Some(card.mode);
            break;
        }
    }
    set_title_mode_hover(hovered_mode);
    if hovered_mode.is_some() {
        HOVER_DRIVEN_QUIT.with(|flag| {
            if *flag.borrow() && game.focus_index() == TITLE_FOCUS_QUIT {
                game.reset_title_focus_to_default();
                *flag.borrow_mut() = false;
            }
        });
        return;
    }

    // 2. Check active-layout vertical menu rows using unshifted left bounds so
    //    the subtle focus glide never shifts a row out from under the cursor.
    let slides = TITLE_ROW_SLIDE.with(Signal::get_untracked);
    let mut hit_slot = None;
    for (item, rect) in items {
        if item.compact != compact_layout || portrait {
            continue;
        }
        let r = rect.0;
        let slide = slides[usize::from(item.slot.min(8))];
        if r.w > Fixed::ZERO
            && r.h > Fixed::ZERO
            && pos[0] >= r.x - slide - Fixed::from_int(2)
            && pos[0] <= r.x + r.w
            && pos[1] >= r.y
            && pos[1] <= r.y + r.h
        {
            hit_slot = Some(item.slot);
            break;
        }
    }
    if let Some(slot) = hit_slot {
        game.set_title_focus(slot);
        HOVER_DRIVEN_QUIT.with(|flag| *flag.borrow_mut() = slot == TITLE_FOCUS_QUIT);
    } else {
        // Leaving the menu column after grazing Quit restores default focus so
        // pressing Enter never unexpectedly exits the game.
        HOVER_DRIVEN_QUIT.with(|flag| {
            if *flag.borrow() && game.focus_index() == TITLE_FOCUS_QUIT {
                game.reset_title_focus_to_default();
                *flag.borrow_mut() = false;
            }
        });
    }
}

/// Subtle dark horizontal vignette scrim behind the left menu column so the
/// menu reads with razor-sharp contrast while keeping the right 62% 3D stage wide open.
#[component]
pub struct TitleScrim {
    pub game: model!(Game),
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
        let top_strips = 8i32;
        let tsh = (top_h / Fixed::from_int(top_strips)).ceil();
        for i in 0..top_strips {
            let u = Fixed::from_ratio(i, top_strips);
            let fade = (Fixed::ONE - u) * (Fixed::ONE - u);
            let a = (fade * Fixed::from_int(176)).to_int().clamp(0, 255) as u8;
            if a == 0 {
                continue;
            }
            fill(
                &mut *paint,
                transform,
                Rect::new(
                    rect.x,
                    rect.y + tsh * Fixed::from_int(i),
                    rect.w,
                    tsh + Fixed::ONE,
                ),
                Color::rgba(7, 8, 16, a),
                Fixed::ZERO,
            );
        }
        // Smooth bottom studio gradient scrim behind the thumb-friendly action deck.
        let deck_h = Fixed::from_int(356).min(rect.h * Fixed::from_ratio(48, 100));
        let deck_top = rect.y + rect.h - deck_h;
        let bot_strips = 12i32;
        let bsh = (deck_h / Fixed::from_int(bot_strips)).ceil();
        for i in 0..bot_strips {
            let u = Fixed::from_ratio(i + 1, bot_strips);
            let fade = (u * Fixed::from_ratio(13, 10)).min(Fixed::ONE);
            let a = (fade * fade * Fixed::from_int(228)).to_int().clamp(0, 255) as u8;
            if a == 0 {
                continue;
            }
            fill(
                &mut *paint,
                transform,
                Rect::new(
                    rect.x,
                    deck_top + bsh * Fixed::from_int(i),
                    rect.w,
                    bsh + Fixed::ONE,
                ),
                Color::rgba(7, 8, 16, a),
                Fixed::ZERO,
            );
        }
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
    let strips = 12i32;
    let sw = (scrim_w / Fixed::from_int(strips)).ceil();
    for i in 0..strips {
        let u = Fixed::from_ratio(i, strips);
        let fade = (Fixed::ONE - u) * (Fixed::ONE - u);
        let a = (fade * Fixed::from_int(208)).to_int().clamp(0, 255) as u8;
        if a == 0 {
            continue;
        }
        let x = rect.x + sw * Fixed::from_int(i);
        fill(
            &mut *paint,
            transform,
            Rect::new(x, rect.y, sw + Fixed::ONE, rect.h),
            Color::rgba(7, 8, 16, a),
            Fixed::ZERO,
        );
    }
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
            fill_linear(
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
                fill_linear(
                    &mut *paint,
                    transform,
                    Rect::new(sx, sy, sz, sz),
                    col,
                    Fixed::ZERO,
                );
            }
        }
    }

    let bx = rect.x.round();
    let by = rect.y.round();
    let bw = rect.w.round().max(Fixed::ONE);
    let bh = rect.h.round().max(Fixed::ONE);
    let blit = |tex: &mirui::render::texture::Texture<'_>| {
        paint.draw(&DrawCommand::Blit {
            pos: Point::new(bx, by),
            size: Point::new(bw, bh),
            transform,
            quad: None,
            texture: tex,
            src_rect: None,
            opa: 255,
            radius: Fixed::ZERO,
            composite: CompositeMode::SourceOver,
        });
    };
    if palette_boost > 0 {
        materials::with_logo_glyph_pulsed(glyph.index, palette_boost, blit);
    } else {
        materials::with_logo_glyph(glyph.index, blit);
    }
}

/// Legacy exported component kept registered for compatibility.
#[component]
pub struct PanicMark {
    pub game: model!(Game),
}

const PANIC_GLYPH: [[u8; 8]; 8] = [
    [0, 1, 1, 1, 1, 1, 1, 0],
    [1, 1, 3, 3, 3, 3, 1, 1],
    [1, 3, 2, 3, 3, 2, 3, 1],
    [1, 3, 3, 2, 2, 3, 3, 1],
    [1, 3, 3, 2, 2, 3, 3, 1],
    [1, 3, 2, 3, 3, 2, 3, 1],
    [1, 1, 3, 3, 3, 3, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 0],
];

#[view(component = PanicMark, name = "PanicMark", priority = 62)]
pub fn paint_panic_mark(
    mark: component!(),
    game: model!(component.game, watch(revision)),
    paint: paint!(),
) {
    let _ = mark;
    let rect = paint.rect();
    let transform = paint.transform();
    let clock = game.clock_ms;
    let phase = Fixed::from_ratio((clock % 1_100) as i32, 1_100);
    let pulse = (Fixed::sin_rad(phase * Fixed::PI * 2) + Fixed::ONE) / 2;
    let wide = rect.h >= Fixed::from_int(40);
    let cell = if wide {
        Fixed::from_int(4)
    } else {
        Fixed::from_ratio(3, 2)
    };
    let span = cell * Fixed::from_int(8);
    let x0 = rect.x + (rect.w - span) / 2;
    let y0 = rect.y + (rect.h - span) / 2;
    let ring = Color::rgb(244, 58, 72);
    let halo_a = (Fixed::from_int(36) + Fixed::from_int(90) * pulse)
        .to_int()
        .clamp(0, 255) as u8;
    fill(
        &mut *paint,
        transform,
        Rect::new(x0 - cell, y0, span + cell * 2, span),
        alpha(ring, halo_a),
        Fixed::ZERO,
    );
    for (row_idx, row) in PANIC_GLYPH.iter().enumerate() {
        let py = y0 + cell * Fixed::from_int(row_idx as i32);
        for (col_idx, &pixel) in row.iter().enumerate() {
            if pixel == 0 {
                continue;
            }
            let px = x0 + cell * Fixed::from_int(col_idx as i32);
            let color = match pixel {
                1 => ring,
                2 => Color::rgb(255, 224, 212),
                _ => Color::rgba(44, 8, 16, 238),
            };
            fill(
                &mut *paint,
                transform,
                Rect::new(px, py, cell, cell),
                color,
                Fixed::ZERO,
            );
        }
    }
}

/// Staggered left slide-in + smoothly damped focus glide in logical pixels.
fn row_shift_x(clock_ms: u64, screen_ms: u64, order: u64, slot: u8) -> Fixed {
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
        title_row_slide(slot)
    };
    entrance + nudge
}

#[compose]
pub fn title(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.screen() == Screen::Title && !meta_ui().get().open },
            width: Dimension::FULL,
            height: Dimension::FULL
        ) {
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
                View (
                    height: Dimension::px(28),
                    padding: (Dimension::px(10), Dimension::px(0)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Secondary,
                        accent: ColorToken::Primary,
                    },
                    InteractionFeedback,
                ] {
                    View (
                        visible: ${ !returning_player(&game) },
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::FULL
                    ) [
                        Surface {
                            skin: Skin::Primary,
                            accent: ColorToken::Primary,
                        },
                        IgnoreHitTest,
                    ]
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
                        TitleMenuItem {
                            slot: TITLE_FOCUS_DAILY,
                            compact: true,
                        },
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
                    } on Tap { game.request_run_change(crate::model::RunChange::Daily); }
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
                            meta_ui().update(|s| s.show_records());
                        }
                        View (grow: 1, height: Dimension::px(1)) [
                            IgnoreHitTest,
                        ]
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
                    View (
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
                        Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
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
                            Surface { skin: Skin::Primary, accent: ColorToken::Primary },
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
            // 4. Wide Desktop Top-Right Utility Strip (Profile Pill + Language Toggle).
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
                    meta_ui().update(|s| s.show_records());
                }
                language_switch (game.clone())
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
                        Fixed::from_int(
                            (stage_bubble().get().x - area.left)
                                .clamp(0, (area.content_width() - 196).max(0)),
                        )
                    },
                    top: ${
                        let area = crate::ui::safe_area::current();
                        Fixed::from_int(
                            (stage_bubble().get().y - area.top).clamp(0, (area.content_height() - 28).max(0)),
                        )
                    },
                    width: Dimension::px(196),
                    height: Dimension::px(28),
                    padding: (Dimension::px(10), Dimension::px(0)),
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
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${
                            let b = stage_bubble().get();
                            slot_banter(b.slot, b.tower_mode)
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
            translate_x: ${ row_shift_x(game.clock_ms(), game.screen_ms(), 0, TITLE_FOCUS_MODE) }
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
            TitleModeCard { mode, portrait },
            Surface {
                skin: Skin::Quiet,
                accent,
            },
            InteractionFeedback,
        ] {
            View (
                visible: ${ game.selected_mode() != mode && title_mode_hover() == Some(mode) },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface {
                    skin: Skin::Card,
                    accent,
                },
                IgnoreHitTest,
            ]
            View (
                visible: ${ game.selected_mode() == mode },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface {
                    skin: Skin::Secondary,
                    accent,
                },
                IgnoreHitTest,
            ]
            View (
                visible: ${
                    game.focus_index() == TITLE_FOCUS_MODE && game.selected_mode() == mode
                        && title_mode_hover().is_none() && game.input_mode() != InputMode::Touch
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
                        if game.selected_mode() == mode || title_mode_hover() == Some(mode) {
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
        } on Tap {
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
                accent,
            },
            InteractionFeedback,
        ] {
            View (
                visible: ${ game.selected_mode() == mode },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface {
                    skin: Skin::Secondary,
                    accent,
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
            height: Dimension::px(60),
            padding: Padding {
                top: Dimension::px(4),
                right: Dimension::px(14),
                bottom: Dimension::px(9),
                left: Dimension::px(14),
            },
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween,
            translate_x: ${ row_shift_x(game.clock_ms(), game.screen_ms(), 1, TITLE_FOCUS_QUICK) }
        ) [
            TitleMenuItem {
                slot: TITLE_FOCUS_QUICK,
                compact: false,
            },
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
                View (
                    visible: ${ game.focus_index() == TITLE_FOCUS_QUICK && game.input_mode() != InputMode::Touch }
                ) {
                    prompt_cap_on_primary (game.clone(), PROMPT_CONFIRM)
                }
            }
        } on Tap { game.quick_deploy(); }
    }
}

/// Start Game (fresh save: primary gold CTA) or Select Hero & Gear (returning: prominent secondary).
#[compose]
fn start_or_loadout_row(game: model!(Game)) -> Entity {
    ui! {
        View (
            width: Dimension::FULL,
            height: ${
                if returning_player(&game) {
                    Dimension::px(38)
                } else {
                    Dimension::px(50)
                }
            },
            padding: (Dimension::px(14), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            translate_x: ${ row_shift_x(game.clock_ms(), game.screen_ms(), 2, TITLE_FOCUS_START) }
        ) [
            TitleMenuItem { slot: TITLE_FOCUS_START, compact: false },
            Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
            InteractionFeedback,
        ] on Tap {
            audio::queue_ui(&game, audio::UI_CONFIRM);
            game.confirm();
        } {
            // Fresh save wears the glowing Primary gold skin directly on Start Game.
            View (
                visible: ${ !returning_player(&game) },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Primary, accent: ColorToken::Primary },
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 2200 },
                Glint { game: game.clone(), period_ms: 3400 },
                IgnoreHitTest,
            ]
            View (
                visible: ${ returning_player(&game) && game.focus_index() == TITLE_FOCUS_START && game.input_mode() != InputMode::Touch },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1700 },
                IgnoreHitTest,
            ]
            Row (
                width: Dimension::FULL,
                height: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                gap: 8
            ) [IgnoreHitTest] {
                Row (grow: 1, gap: 6, align: AlignItems::Center) {
                    View (
                        width: Dimension::px(10),
                        height: Dimension::px(12),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [IgnoreHitTest] {
                        Text (
                            visible: ${ game.focus_index() == TITLE_FOCUS_START && game.input_mode() != InputMode::Touch },
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                if returning_player(&game) {
                                    ColorToken::Primary
                                } else {
                                    ColorToken::OnPrimary
                                }
                            },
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
                    )
                }
                View (
                    visible: ${ !returning_player(&game) && game.focus_index() == TITLE_FOCUS_START && game.input_mode() != InputMode::Touch }
                ) {
                    prompt_cap_on_primary (game.clone(), PROMPT_CONFIRM)
                }
            }
        }
    }
}

#[compose]
fn nav_row_records(game: model!(Game)) -> Entity {
    let accent = ColorToken::Secondary;
    ui! {
        View (
            width: Dimension::FULL,
            height: Dimension::px(34),
            padding: (Dimension::px(14), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            translate_x: ${ row_shift_x(game.clock_ms(), game.screen_ms(), 3, TITLE_FOCUS_RECORDS) }
        ) [
            TitleMenuItem {
                slot: TITLE_FOCUS_RECORDS,
                compact: false,
            },
            Surface {
                skin: Skin::Quiet,
                accent: ColorToken::Secondary,
            },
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
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            meta_ui().update(|s| s.show_records());
        }
    }
}

#[compose]
fn nav_row_codex(game: model!(Game)) -> Entity {
    let accent = ColorToken::Primary;
    ui! {
        View (
            width: Dimension::FULL,
            height: Dimension::px(34),
            padding: (Dimension::px(14), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            translate_x: ${ row_shift_x(game.clock_ms(), game.screen_ms(), 4, TITLE_FOCUS_CODEX) }
        ) [
            TitleMenuItem {
                slot: TITLE_FOCUS_CODEX,
                compact: false,
            },
            Surface {
                skin: Skin::Quiet,
                accent: ColorToken::Primary,
            },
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
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            meta_ui().update(|s| s.show(false));
        }
    }
}

#[compose]
fn nav_row_achievements(game: model!(Game)) -> Entity {
    let accent = ColorToken::Primary;
    ui! {
        View (
            width: Dimension::FULL,
            height: Dimension::px(34),
            padding: (Dimension::px(14), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            translate_x: ${ row_shift_x(game.clock_ms(), game.screen_ms(), 5, TITLE_FOCUS_ACH) }
        ) [
            TitleMenuItem {
                slot: TITLE_FOCUS_ACH,
                compact: false,
            },
            Surface {
                skin: Skin::Quiet,
                accent: ColorToken::Primary,
            },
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
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            meta_ui().update(|s| s.show(true));
        }
    }
}

#[compose]
fn nav_row_settings(game: model!(Game)) -> Entity {
    let accent = ColorToken::Primary;
    ui! {
        View (
            width: Dimension::FULL,
            height: Dimension::px(34),
            padding: (Dimension::px(14), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            translate_x: ${ row_shift_x(game.clock_ms(), game.screen_ms(), 6, TITLE_FOCUS_SETTINGS) }
        ) [
            TitleMenuItem {
                slot: TITLE_FOCUS_SETTINGS,
                compact: false,
            },
            Surface {
                skin: Skin::Quiet,
                accent: ColorToken::Primary,
            },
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
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            game.set_focus_index(0);
            settings_ui().update(|s| s.open = true);
        }
    }
}

#[compose]
fn nav_row_daily(game: model!(Game)) -> Entity {
    let accent = ColorToken::Tertiary;
    ui! {
        View (
            width: Dimension::FULL,
            height: Dimension::px(36),
            padding: (Dimension::px(14), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            translate_x: ${ row_shift_x(game.clock_ms(), game.screen_ms(), 7, TITLE_FOCUS_DAILY) }
        ) [
            TitleMenuItem {
                slot: TITLE_FOCUS_DAILY,
                compact: false,
            },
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
        } on Tap { game.request_run_change(crate::model::RunChange::Daily); }
    }
}

#[cfg(not(any(target_arch = "wasm32", target_os = "ios")))]
#[compose]
fn nav_row_quit(game: model!(Game)) -> Entity {
    let accent = ColorToken::Error;
    ui! {
        View (
            width: Dimension::FULL,
            height: Dimension::px(34),
            padding: (Dimension::px(14), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            translate_x: ${ row_shift_x(game.clock_ms(), game.screen_ms(), 8, TITLE_FOCUS_QUIT) }
        ) [
            TitleMenuItem {
                slot: TITLE_FOCUS_QUIT,
                compact: false,
            },
            Surface {
                skin: Skin::Quiet,
                accent: ColorToken::Error,
            },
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
        } on Tap {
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

/// Active highlight backing + pulse border shared by secondary vertical rows.
#[compose]
fn row_focus_chrome(game: model!(Game), slot: u8, accent: ColorToken) -> Entity {
    ui! {
        View (
            visible: ${ game.focus_index() == slot && game.input_mode() != InputMode::Touch },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL
        ) [
            Surface {
                skin: Skin::Secondary,
                accent,
            },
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
                0 => meta_ui().update(|s| s.show_records()),
                1 => meta_ui().update(|s| s.show(false)),
                2 => meta_ui().update(|s| s.show(true)),
                _ => {
                    game.set_focus_index(0);
                    settings_ui().update(|s| s.open = true);
                }
            }
        }
    }
}

/// Title-screen direct collection shortcuts.
pub fn title_key(key: &Key) -> bool {
    if !key.pressed || key.repeat == Some(true) {
        return false;
    }
    let Some(physical) = key.physical else {
        return false;
    };
    if settings_key(key) {
        return true;
    }
    match physical {
        PhysicalKey::KeyC => meta_ui().update(|state| state.show(false)),
        PhysicalKey::KeyA => meta_ui().update(|state| state.show(true)),
        PhysicalKey::KeyR => meta_ui().update(|state| state.show_records()),
        PhysicalKey::KeyS => settings_ui().update(|state| state.open = true),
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
                0 => meta_ui().update(|s| s.show_records()),
                1 => meta_ui().update(|s| s.show(false)),
                2 => meta_ui().update(|s| s.show(true)),
                _ => {
                    game.set_focus_index(0);
                    settings_ui().update(|s| s.open = true);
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
