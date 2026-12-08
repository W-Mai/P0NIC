//! Title screen: the hero (logo, tagline, start), the language switch and the
//! saved records, over a backdrop that moves.
//!
//! Layout stays on `Column` / `Row` / `View`; every box wears a [`Surface`] in
//! its bracket list, so what a thing is (hero, button, well, tile) decides how
//! it is lit and nothing here writes a colour or a shadow. What moves comes
//! from the game clock: the logo's letters ride a wave and hop when kicked, the
//! start button breathes, a glint crosses the hero, and the language thumb
//! slides to the chosen segment.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::input::event::input::{Key, PhysicalKey};
use mirui::prelude::*;
use mirui::ui::widgets::{
    ParagraphStyle, ProgressBar, Text, TextAlign, TextOverflow, TextVerticalAlign,
};
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::audio;
use crate::data::CharacterId;
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::model::{Game, Screen};
use crate::save::Save;
use crate::theme;
use crate::ui::codex::meta_ui;
use crate::ui::live::{Glint, Pulse};
use crate::ui::settings::{settings_entry, settings_key, settings_ui};
use crate::ui::surface::{Backdrop, Skin, Surface, alpha, fill};
use crate::ui::widgets::{
    CAPTION, CAPTION_START, FIGURE, LABEL, PROMPT_ACHIEVEMENTS, PROMPT_CODEX, PROMPT_CONFIRM,
    PromptKind, SUBTITLE, TITLE, gap, is_compact, line_box, pad, pick, prompt_cap,
    prompt_cap_on_primary, ratio,
};
use crate::view::menu::menu_stage;

/// Waves a run can reach: a record tile's bar is full at this wave.
const FINAL_WAVE: i32 = 20;
/// Record tiles per row. Three rows hold the whole roster.
const RECORDS_PER_ROW: usize = 6;
/// The caption and label presets held to one line: a second line would draw
/// over the first in a tile this narrow.
const TILE_CAPTION: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};
const TILE_LABEL: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_BODY),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};
/// Width of the language switch's segments, and the gap between them.
const SEGMENT_W: i32 = 96;
const SEGMENT_GAP: i32 = 3;
/// Room above the logo's letters for their wave and hop, in pixels.
const LOGO_HEADROOM: i32 = 8;

/// The two collection screens the title opens.
const CODEX_ENTRY: Phrase = Phrase::new("Codex", "图鉴");
const ACHIEVEMENTS_ENTRY: Phrase = Phrase::new("Achievements", "成就");

const LOGO: [&str; 5] = ["P", "0", "N", "I", "C"];
/// Index of the warning glyph that replaces the `A`/`0` in `PANIC`.
const PANIC_MARK_INDEX: usize = 1;

/// Pixel-stepped crimson crossed-circle warning glyph standing in for the
/// `A` / `0` of `PANIC`. Built on the same 8×8 grid as the Ark Pixel cap height
/// (one cell = 4 px at 48 pt, 2 px on compact screens), with 1-cell chamfered
/// corners so it reads as a pixel-art circle beside `P`, `N`, `I`, `C`.
#[component]
pub struct PanicMark {
    pub game: model!(Game),
}

/// 8×8 pixel glyph for the crossed warning circle (`1` = outer ring,
/// `2` = diagonal cross, `3` = dark interior well, `0` = transparent corner).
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
    let beat = pulse > Fixed::from_ratio(55, 100);

    // Match Ark Pixel's cap grid: 4 px per pixel block on wide screens (32×32
    // cap height at 48 pt), 1.5 px per block on compact screens (12×12 cap
    // height at 18 pt).
    let wide = rect.h >= Fixed::from_int(40);
    let cell = if wide {
        Fixed::from_int(4)
    } else {
        Fixed::from_ratio(3, 2)
    };
    let span = cell * Fixed::from_int(8);
    let x0 = rect.x + (rect.w - span) / 2;
    // Align the 8-row glyph with the cap top of the neighbouring Ark letters.
    let y0 = rect.y
        + (rect.h - span) / 2
        + if wide {
            Fixed::from_int(2)
        } else {
            Fixed::ZERO
        };
    let drop = if wide {
        Fixed::from_int(3)
    } else {
        Fixed::from_int(2)
    };

    let ring = if beat {
        Color::rgb(255, 76, 88)
    } else {
        Color::rgb(232, 42, 58)
    };
    let ring_hi = Color::rgb(255, 156, 162);
    let cross = if beat {
        Color::rgb(255, 224, 212)
    } else {
        Color::rgb(255, 168, 160)
    };
    let well = Color::rgba(44, 8, 16, 238);

    // Stepped pixel halo around the chamfered silhouette.
    let halo_a = (Fixed::from_int(36) + Fixed::from_int(110) * pulse)
        .to_int()
        .clamp(0, 255) as u8;
    fill(
        &mut *paint,
        transform,
        Rect::new(x0 - cell, y0, span + cell * 2, span),
        alpha(ring, halo_a),
        Fixed::ZERO,
    );
    fill(
        &mut *paint,
        transform,
        Rect::new(x0, y0 - cell, span, span + cell * 2),
        alpha(ring, halo_a),
        Fixed::ZERO,
    );

    // Pass 1: pixel drop shadow matching the `top: 3` shadow of `P`, `N`, `I`, `C`.
    for (row_idx, row) in PANIC_GLYPH.iter().enumerate() {
        let py = y0 + cell * Fixed::from_int(row_idx as i32) + drop;
        for (col_idx, &pixel) in row.iter().enumerate() {
            if pixel == 0 {
                continue;
            }
            let px = x0 + cell * Fixed::from_int(col_idx as i32);
            fill(
                &mut *paint,
                transform,
                Rect::new(px, py, cell, cell),
                theme::INK_SHADOW,
                Fixed::ZERO,
            );
        }
    }

    // Pass 2: crisp 8×8 pixel blocks (chamfered crimson ring, dark well, bold X).
    for (row_idx, row) in PANIC_GLYPH.iter().enumerate() {
        let py = y0 + cell * Fixed::from_int(row_idx as i32);
        for (col_idx, &pixel) in row.iter().enumerate() {
            if pixel == 0 {
                continue;
            }
            let px = x0 + cell * Fixed::from_int(col_idx as i32);
            let color = match pixel {
                1 if row_idx == 0 || (row_idx == 1 && (col_idx == 1 || col_idx == 6)) => ring_hi,
                1 => ring,
                2 => cross,
                _ => well,
            };
            fill(
                &mut *paint,
                transform,
                Rect::new(px, py, cell, cell),
                color,
                Fixed::ZERO,
            );
            // A 1-cell crimson shoulder around each X block so the cross has weight.
            if pixel == 2 {
                let inset = (cell / Fixed::from_int(4)).max(Fixed::ONE);
                fill(
                    &mut *paint,
                    transform,
                    Rect::new(px + inset, py + inset, cell - inset * 2, cell - inset * 2),
                    Color::rgb(255, 232, 224),
                    Fixed::ZERO,
                );
            }
        }
    }
}

#[compose]
pub fn title(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.screen() == Screen::Title && !meta_ui().get().open },
            width: Dimension::FULL,
            height: Dimension::FULL
        ) {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Backdrop { glow: true, game: game.clone() },
            ]
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: @width { !is_compact(width) }
            ) {
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL
                ) {
                    menu_stage (game.clone())
                }
            }
            Column (
                width: Dimension::FULL,
                height: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                padding: @width { pad(width, 6, 24) },
                row_gap: @width { gap(width, 6, 14) },
                column_gap: @width { gap(width, 6, 14) },
                container: true
            ) {
                hero (game.clone())
                language_switch (game.clone())
                records (game.read(|state| state.save.clone()))
            }
        }
    }
}

/// The hero: accent rule, the logo, tagline, and the start button with its key
/// cap inside, so the button stays on the panel's axis.
#[compose]
fn hero(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: @width { pick(width, Dimension::FULL, Dimension::px(600)) },
            padding: @width { pad(width, 10, 32) },
            align: AlignItems::Center,
            row_gap: @width { gap(width, 6, 10) },
            column_gap: @width { gap(width, 6, 10) },
            container: true
        ) [
            Surface { skin: Skin::Hero, accent: ColorToken::Primary },
            Glint { game: game.clone(), period_ms: 5200 },
        ] {
            View (
                width: Dimension::px(64),
                height: Dimension::px(4),
                border_radius: 2,
                bg_color: ColorToken::Primary
            )
            View (
                width: Dimension::FULL,
                height: @width {
                    pick(
                        width,
                        Dimension::px(line_box(theme::TEXT_TITLE) + LOGO_HEADROOM),
                        Dimension::px(line_box(theme::TEXT_DISPLAY) + LOGO_HEADROOM)
                    )
                },
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) on Tap { audio::queue_ui(&game, audio::UI_MOVE); game.kick_logo(); } {
                Row (align: AlignItems::FlexStart) {
                    walk ${ 0..LOGO.len() } with index by index {
                        logo_letter (game.clone(), index)
                    }
                }
            }
            Text (
                style: SUBTITLE,
                visible: @width { !is_compact(width) },
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                text: ${ i18n::TAGLINE }
            )
            Text (
                style: CAPTION,
                visible: @width { !is_compact(width) },
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ meme_line(game.clock_ms()) },
                capacity: 96
            )
            View (
                width: @width { pick(width, 140, 260) },
                height: @width { pick(width, 30, 48) },
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface { skin: Skin::Primary, accent: ColorToken::Primary },
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 2400 },
                Glint { game: game.clone(), period_ms: 3200 },
                InteractionFeedback,
            ] on Tap { audio::queue_ui(&game, audio::UI_CONFIRM); game.confirm(); } {
                Row (width: Dimension::FULL, height: Dimension::FULL, align: AlignItems::Center) {
                    View (width: Dimension::px(46), height: Dimension::px(1))
                    Text (
                        grow: 1,
                        style: LABEL,
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text_color: ColorToken::OnPrimary,
                        text: ${ i18n::START }
                    )
                    View (
                        width: Dimension::px(46),
                        height: Dimension::px(20),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) {
                        prompt_cap_on_primary (game.clone(), PROMPT_CONFIRM)
                    }
                }
            }
            Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                meta_entry (game.clone(), false, CODEX_ENTRY, PROMPT_CODEX, 1)
                meta_entry (game.clone(), true, ACHIEVEMENTS_ENTRY, PROMPT_ACHIEVEMENTS, 2)
                settings_entry (game.clone())
            }
        }
    }
}

/// The title's two collection shortcuts. Returns `true` so the press is
/// consumed rather than reaching the game's own key handling.
pub fn title_key(key: &Key) -> bool {
    if !key.pressed || key.repeat == Some(true) {
        return false;
    }
    let Some(physical) = key.physical else {
        return false;
    };
    // The settings overlay owns every press while it is up, so `Enter` cannot
    // start a run behind it.
    if settings_key(key) {
        return true;
    }
    match physical {
        PhysicalKey::KeyC => meta_ui().update(|state| state.show(false)),
        PhysicalKey::KeyA => meta_ui().update(|state| state.show(true)),
        PhysicalKey::KeyS => settings_ui().update(|state| state.open = true),
        _ => return false,
    }
    true
}

/// One collection entry: a quiet plate with the adaptive prompt that opens it.
#[compose]
fn meta_entry(
    game: model!(Game),
    achievements: bool,
    label: Phrase,
    prompt: PromptKind,
    focus_slot: u8,
) -> Entity {
    ui! {
        View (
            height: Dimension::px(28),
            padding: (Dimension::px(10), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            gap: theme::GAP_XS
        ) [
            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
            InteractionFeedback,
        ] on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            meta_ui().update(|state| state.show(achievements));
        } {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.focus_index() == focus_slot && game.input_mode() != InputMode::Touch }
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1800 },
                IgnoreHitTest,
            ]
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ label }
            )
            prompt_cap (game.clone(), prompt)
        }
    }
}

/// One logo letter: rides a wave and hops when the logo is kicked. Slot 1
/// (`A`/`0` in `PANIC`) is drawn as a crimson crossed-circle warning badge
/// instead of a plain glyph.
#[compose]
fn logo_letter(game: model!(Game), index: usize) -> Entity {
    ui! {
        Column (
            align: AlignItems::Center,
            row_gap: 0,
            column_gap: 0,
            translate_y: ${ game.logo_lift(index) }
        ) {
            View (
                width: Dimension::px(1),
                height: Dimension::px(LOGO_HEADROOM)
            )
            View (
                visible: ${ index == PANIC_MARK_INDEX },
                width: @width {
                    pick(
                        width,
                        Dimension::px(14),
                        Dimension::px(36)
                    )
                },
                height: @width {
                    pick(
                        width,
                        Dimension::px(line_box(theme::TEXT_TITLE)),
                        Dimension::px(line_box(theme::TEXT_DISPLAY))
                    )
                }
            ) [
                PanicMark { game: game.clone() },
            ]
            View (visible: ${ index != PANIC_MARK_INDEX }) {
                Text (
                    position: Position::Absolute,
                    top: 3,
                    style: TITLE,
                    font_size: @width { pick(width, theme::TEXT_TITLE, theme::TEXT_DISPLAY) },
                    height: @width {
                        pick(
                            width,
                            Dimension::px(line_box(theme::TEXT_TITLE)),
                            Dimension::px(line_box(theme::TEXT_DISPLAY))
                        )
                    },
                    text_color: theme::INK_SHADOW,
                    text: ${ LOGO[index] }
                )
                Text (
                    style: TITLE,
                    font_size: @width { pick(width, theme::TEXT_TITLE, theme::TEXT_DISPLAY) },
                    height: @width {
                        pick(
                            width,
                            Dimension::px(line_box(theme::TEXT_TITLE)),
                            Dimension::px(line_box(theme::TEXT_DISPLAY))
                        )
                    },
                    text: ${ LOGO[index] }
                )
            }
        }
    }
}

/// Language switch: a well, two segments, and a thumb that slides to the
/// chosen one.
#[compose]
fn language_switch(game: model!(Game)) -> Entity {
    ui! {
        View (padding: Padding::px(3)) [
            Surface { skin: Skin::Well, accent: ColorToken::Primary },
        ] {
            View (
                width: Dimension::px(SEGMENT_W * 2 + SEGMENT_GAP),
                height: Dimension::px(28)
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
                    height: Dimension::px(28)
                ) [
                    Surface { skin: Skin::Primary, accent: ColorToken::Primary },
                    IgnoreHitTest,
                ]
                Row (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    gap: SEGMENT_GAP
                ) [IgnoreHitTest] {
                    segment_label (game.clone(), ${ Lang::Zh }, ${ i18n::LANG_ZH })
                    segment_label (game.clone(), ${ Lang::En }, ${ i18n::LANG_EN })
                }
            }
        }
    }
}

/// One segment's body: the key cap the thumb rests on. The labels sit above
/// the thumb in their own layer, so they never cover it.
#[compose]
fn segment(game: model!(Game), lang: prop!(Lang)) -> Entity {
    ui! {
        View (width: Dimension::px(SEGMENT_W), height: Dimension::px(28)) [
            Surface { skin: Skin::Key, accent: ColorToken::Primary },
            InteractionFeedback,
        ] on Tap { audio::queue_ui(&game, audio::UI_MOVE); game.set_lang(lang.get()); } {}
    }
}

#[compose]
fn segment_label(game: model!(Game), lang: prop!(Lang), label: prop!(Phrase)) -> Entity {
    ui! {
        View (
            width: Dimension::px(SEGMENT_W),
            height: Dimension::px(28),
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

/// Saved records: the best wave per character and the lifetime totals, hidden
/// until a run has been recorded.
#[compose]
fn records(save: model!(Save)) -> Entity {
    ui! {
        Column (
            visible: ${ save.runs() > 0 },
            width: @width { pick(width, Dimension::FULL, Dimension::px(600)) },
            padding: @width { pad(width, 6, 16) },
            row_gap: @width { gap(width, 6, 10) },
            column_gap: @width { gap(width, 6, 10) },
            align: AlignItems::Stretch,
            container: true
        ) [
            Surface { skin: Skin::Panel, accent: ColorToken::Primary },
        ] {
            Text (
                style: CAPTION_START,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::RECORDS }
            )
            walk ${ CharacterId::ALL.chunks(RECORDS_PER_ROW).enumerate() } with row by row.0 {
                Row (
                    width: Dimension::FULL,
                    gap: theme::GAP_SM,
                    visible: @width { !is_compact(width) }
                ) {
                    walk ${ row.1.iter() } with character by character {
                        best_wave_tile (save.clone(), *character)
                    }
                }
            }
            Row (width: Dimension::FULL, gap: theme::GAP_SM) {
                total_tile (${ save.total_kills() }, ${ i18n::TOTAL_KILLS })
                total_tile (${ save.runs() }, ${ i18n::RUNS })
                total_tile (${ save.victories() }, ${ i18n::VICTORY })
            }
        }
    }
}

/// One character's best wave, with a bar against the final wave.
#[compose]
fn best_wave_tile(save: model!(Save), character: CharacterId) -> Entity {
    let index = character as usize;
    ui! {
        Column (
            grow: 1,
            max_width: 104,
            padding: (Dimension::px(8), Dimension::px(6)),
            align: AlignItems::Stretch,
            row_gap: 2,
            column_gap: 2
        ) [
            Surface { skin: Skin::Stat, accent: ColorToken::Primary },
        ] {
            Text (
                style: TILE_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::phrase(character.def().name) }
            )
            Text (
                style: TILE_LABEL,
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                text: ${ format_args!("{} {}", i18n::WAVE.get(), save.best_waves()[index]) },
                capacity: 16
            )
            ProgressBar (
                height: Dimension::px(3),
                border_radius: Fixed::from_int(2),
                track_color: theme::TRACK,
                fill_color: theme::METER_XP,
                value: ${ ratio(i32::from(save.best_waves()[index]), FINAL_WAVE) }
            )
        }
    }
}

/// One lifetime total: the figure over its caption.
#[compose]
fn total_tile(value: prop!(u32), label: prop!(Phrase)) -> Entity {
    ui! {
        Column (grow: 1, align: AlignItems::Center) {
            Text (
                style: FIGURE,
                height: Dimension::px(line_box(theme::TEXT_TITLE)),
                text: ${ format_args!("{}", value.get()) },
                capacity: 16
            )
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ label }
            )
        }
    }
}

/// The meme crew's rotating one-liner: one intro per few seconds, so the six
/// mobs on the stage each get their moment in the copy.
fn meme_line(clock_ms: u64) -> Phrase {
    const LINES: [Phrase; 6] = [
        i18n::MEME_HAKIMI,
        i18n::MEME_MAO_DIE,
        i18n::MEME_MILK_FROG,
        i18n::MEME_CAPYBARA,
        i18n::MEME_MALOU,
        i18n::MEME_MAMBO,
    ];
    LINES[((clock_ms / 3_500) % 6) as usize]
}
