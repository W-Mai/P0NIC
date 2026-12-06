//! Settings overlay, opened from the title with `S` or its button and closed
//! with `Esc`: the two mix levels, screen shake, damage numbers, the frame-rate
//! cap, the render resolution and the language. Every chip writes the save and
//! re-applies it, so the change reaches audio, pacing and the surface at once.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::input::event::input::{Key, PhysicalKey};
use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::InteractionFeedback;
use mirui::ui::widgets::Text;

use crate::audio;
use crate::i18n::{self, Lang};
use crate::model::{Game, GameHandle, Screen};
use crate::settings;
use crate::theme;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    DIM, LABEL, TITLE, gap, is_compact, key_cap, key_hint, line_box, pad, pick,
};

/// Whether the overlay is up. One signal, like the collection screens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettingsUi {
    pub open: bool,
}

thread_local! {
    static SETTINGS_UI: Signal<SettingsUi> = Signal::new(SettingsUi::default());
}

/// The shared settings signal. Take a fresh handle per binding: the `ui!` macro
/// moves whatever a closure captures.
pub fn settings_ui() -> Signal<SettingsUi> {
    SETTINGS_UI.with(|signal| signal.clone())
}

/// One change a chip makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Music(u8),
    Sfx(u8),
    Shake(bool),
    Numbers(bool),
    Fps(u8),
    Res(u8),
    Lang(Lang),
}

/// Writes one setting and pushes the whole record into the runtime sinks.
fn apply_action(game: &GameHandle, action: Action) {
    let save = game.read(|state| state.save.clone());
    match action {
        Action::Music(level) => save.update(|s| s.set_music(level)),
        Action::Sfx(level) => save.update(|s| s.set_sfx(level)),
        Action::Shake(on) => save.update(|s| s.set_shake(on)),
        Action::Numbers(on) => save.update(|s| s.set_dmg_numbers(on)),
        Action::Fps(cap) => save.update(|s| s.set_fps_cap(cap)),
        Action::Res(index) => save.update(|s| s.set_render_res(index)),
        Action::Lang(lang) => game.set_lang(lang),
    }
    settings::apply(game);
    audio::queue_ui(game, audio::UI_MOVE);
}

/// Handles a key press while the overlay is up: `Esc` closes it and every
/// other press is swallowed, so `Enter` cannot start a run behind it.
pub fn settings_key(key: &Key) -> bool {
    if !settings_ui().get().open {
        return false;
    }
    if key.pressed && key.repeat != Some(true) && key.physical == Some(PhysicalKey::Escape) {
        settings_ui().update(|state| state.open = false);
    }
    true
}

/// The whole overlay: a scrim and one panel of rows, each a label with its
/// chips beside it so the compact 400x225 layout still fits all seven.
#[compose]
pub fn settings(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.screen() == Screen::Title && settings_ui().get().open },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            bg_color: DIM,
            padding: @width { pad(width, 6, 24) },
            container: true
        ) {
            Column (
                width: @width { pick(width, Dimension::FULL, Dimension::px(460)) },
                padding: @width { pad(width, 6, 20) },
                row_gap: @width { gap(width, 2, 8) },
                column_gap: @width { gap(width, 2, 8) },
                align: AlignItems::Stretch
            ) [
                Surface { skin: Skin::Panel, accent: ColorToken::Primary },
            ] {
                Text (
                    style: TITLE,
                    font_size: @width { pick(width, theme::TEXT_TITLE, theme::TEXT_HEADLINE) },
                    height: @width { pick(width, Dimension::px(line_box(theme::TEXT_TITLE)), Dimension::px(line_box(theme::TEXT_HEADLINE))) },
                    text: ${ i18n::SETTINGS }
                )
                level_row (game.clone(), ${ i18n::MUSIC }, ${ game.read(|g| g.save.music()) }, true)
                level_row (game.clone(), ${ i18n::SFX }, ${ game.read(|g| g.save.sfx()) }, false)
                toggle_row (game.clone(), ${ i18n::SCREEN_SHAKE }, ${ game.read(|g| g.save.shake()) }, 0)
                toggle_row (game.clone(), ${ i18n::DAMAGE_NUMBERS }, ${ game.read(|g| g.save.dmg_numbers()) }, 1)
                fps_row (game.clone(), ${ game.read(|g| g.save.fps_cap()) })
                res_row (game.clone(), ${ game.read(|g| g.save.render_res()) })
                lang_row (game.clone(), ${ game.lang() })
                Row (
                    justify: JustifyContent::Center,
                    visible: @width { !is_compact(width) }
                ) [IgnoreHitTest] {
                    key_hint ("Esc", ${ i18n::BACK })
                }
            }
        }
    }
}

/// The title's settings shortcut: a quiet plate with the key that opens it.
#[compose]
pub fn settings_entry(game: model!(Game)) -> Entity {
    ui! {
        View (
            height: Dimension::px(24),
            padding: (Dimension::px(10), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            gap: theme::GAP_XS
        ) [
            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
            InteractionFeedback,
        ] on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            settings_ui().update(|state| state.open = true);
        } {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::SETTINGS }
            )
            key_cap ("S")
        }
    }
}

/// One mix level: a label, a step down, the value and a step up.
#[compose]
fn level_row(
    game: model!(Game),
    label: prop!(Phrase),
    value: prop!(u8),
    music: prop!(bool),
) -> Entity {
    ui! {
        Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) {
            Text (
                style: LABEL,
                grow: 1,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ label }
            )
            chip (
                game.clone(),
                ${ level_action(music.get(), value.get(), false) },
                ${ Phrase::new("-10", "-10") },
                false
            )
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                width: Dimension::px(28),
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ format_args!("{}", value.get()) },
                capacity: 8
            )
            chip (
                game.clone(),
                ${ level_action(music.get(), value.get(), true) },
                ${ Phrase::new("+10", "+10") },
                false
            )
        }
    }
}

/// The level a step lands on, ten at a time and never past the ends.
fn level_action(music: bool, value: u8, up: bool) -> Action {
    let next = if up {
        value.saturating_add(10).min(100)
    } else {
        value.saturating_sub(10)
    };
    if music {
        Action::Music(next)
    } else {
        Action::Sfx(next)
    }
}

/// An on/off row; `kind` picks which of the two switches it drives.
#[compose]
fn toggle_row(
    game: model!(Game),
    label: prop!(Phrase),
    on: prop!(bool),
    kind: prop!(u8),
) -> Entity {
    ui! {
        Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) {
            Text (
                style: LABEL,
                grow: 1,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ label }
            )
            chip (game.clone(), ${ toggle_action(kind.get(), true) }, ${ i18n::ON }, ${ on.get() })
            chip (game.clone(), ${ toggle_action(kind.get(), false) }, ${ i18n::OFF }, ${ !on.get() })
        }
    }
}

fn toggle_action(kind: u8, on: bool) -> Action {
    if kind == 0 {
        Action::Shake(on)
    } else {
        Action::Numbers(on)
    }
}

/// The frame-rate cap: off, 60 or 120.
#[compose]
fn fps_row(game: model!(Game), cap: prop!(u8)) -> Entity {
    ui! {
        Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) {
            Text (
                style: LABEL,
                grow: 1,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::FPS_CAP }
            )
            walk ${ settings::FPS_CAPS.iter().enumerate() } with entry by entry.0 {
                chip (
                    game.clone(),
                    ${ Action::Fps(*entry.1) },
                    ${ fps_label(*entry.1) },
                    ${ cap.get() == *entry.1 }
                )
            }
        }
    }
}

fn fps_label(cap: u8) -> Phrase {
    match cap {
        0 => i18n::OFF,
        60 => Phrase::new("60", "60"),
        _ => Phrase::new("120", "120"),
    }
}

/// The internal render resolution: follow the window, or a fixed height.
#[compose]
fn res_row(game: model!(Game), index: prop!(u8)) -> Entity {
    ui! {
        Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) {
            Text (
                style: LABEL,
                grow: 1,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::RENDER_RES }
            )
            walk ${ settings::RENDER_HEIGHTS.iter().enumerate() } with entry by entry.0 {
                chip (
                    game.clone(),
                    ${ Action::Res(entry.0 as u8) },
                    ${ res_label(entry.0) },
                    ${ index.get() == entry.0 as u8 }
                )
            }
        }
    }
}

fn res_label(index: usize) -> Phrase {
    match settings::RENDER_HEIGHTS[index] {
        0 => i18n::AUTO,
        720 => Phrase::new("720p", "720p"),
        540 => Phrase::new("540p", "540p"),
        _ => Phrase::new("360p", "360p"),
    }
}

/// The language, the same switch the title and the pause panel carry.
#[compose]
fn lang_row(game: model!(Game), lang: prop!(Lang)) -> Entity {
    ui! {
        Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) {
            Text (
                style: LABEL,
                grow: 1,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::LANGUAGE }
            )
            chip (game.clone(), ${ Action::Lang(Lang::Zh) }, ${ i18n::LANG_ZH }, ${ lang.get() == Lang::Zh })
            chip (game.clone(), ${ Action::Lang(Lang::En) }, ${ i18n::LANG_EN }, ${ lang.get() == Lang::En })
        }
    }
}

/// One option: a key cap the selection lights up under its label.
#[compose]
fn chip(
    game: model!(Game),
    action: prop!(Action),
    label: prop!(Phrase),
    selected: prop!(bool),
) -> Entity {
    ui! {
        View (
            height: Dimension::px(22),
            padding: (Dimension::px(7), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface { skin: Skin::Key, accent: ColorToken::Primary },
            InteractionFeedback,
        ] on Tap { apply_action(&game, action.get()); } {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ selected.get() }
            ) [
                Surface { skin: Skin::Primary, accent: ColorToken::Primary },
                IgnoreHitTest,
            ]
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if selected.get() {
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
