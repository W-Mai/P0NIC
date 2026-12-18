//! Settings overlay, opened from the title with `S` or its button and closed
//! with `Esc`: the two mix levels, screen shake, damage numbers, the frame-rate
//! cap, the render resolution and the language. Every chip writes the save and
//! re-applies it, so the change reaches audio, pacing and the surface at once.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::input::event::input::{Key, PhysicalKey};
use mirui::prelude::*;
use mirui::ui::{HitTarget, IgnoreHitTest, InteractionFeedback};

use crate::audio;
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::model::{Game, GameHandle, Screen};
use crate::settings;
use crate::theme;
use crate::ui::live::Pulse;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    DIM, LABEL, PANEL_HEAD, PROMPT_BACK, PROMPT_SETTINGS, ROW_LABEL, SECTION_LABEL, STAT_VALUE,
    TITLE, gap, is_compact, line_box, pad, pick, prompt_cap,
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
    TransformCine(bool),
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
        Action::TransformCine(on) => save.update(|s| s.set_transform_cine(on)),
        Action::Fps(cap) => save.update(|s| s.set_fps_cap(cap)),
        Action::Res(index) => save.update(|s| s.set_render_res(index)),
        Action::Lang(lang) => game.set_lang(lang),
    }
    settings::apply(game);
    audio::queue_ui(game, audio::UI_MOVE);
}

/// Number of keyboard/gamepad navigable rows in the settings panel.
pub const SETTING_ROWS: u8 = 8;

/// Step or toggle one setting row from keyboard or gamepad navigation.
pub fn step_row(game: &mut Game, row: u8, dir: i8) {
    let up = dir >= 0;
    let save = game.save.clone();
    match row {
        0 => {
            let cur = save.read(|s| s.music);
            let next = if up {
                cur.saturating_add(10).min(100)
            } else {
                cur.saturating_sub(10)
            };
            save.update(|s| s.set_music(next));
        }
        1 => {
            let cur = save.read(|s| s.sfx);
            let next = if up {
                cur.saturating_add(10).min(100)
            } else {
                cur.saturating_sub(10)
            };
            save.update(|s| s.set_sfx(next));
        }
        2 => {
            let cur = save.read(|s| s.shake);
            save.update(|s| s.set_shake(!cur));
        }
        3 => {
            let cur = save.read(|s| s.dmg_numbers);
            save.update(|s| s.set_dmg_numbers(!cur));
        }
        4 => {
            let cur = save.read(|s| s.transform_cine);
            save.update(|s| s.set_transform_cine(!cur));
        }
        5 => {
            let cur = save.read(|s| s.fps_cap);
            let idx = settings::FPS_CAPS
                .iter()
                .position(|&c| c == cur)
                .unwrap_or(0);
            let len = settings::FPS_CAPS.len();
            let next = if up {
                (idx + 1) % len
            } else {
                (idx + len - 1) % len
            };
            save.update(|s| s.set_fps_cap(settings::FPS_CAPS[next]));
        }
        6 => {
            let cur = save.read(|s| s.render_res);
            let offered = res_offered(cur);
            let idx = offered.iter().position(|&v| v == cur).unwrap_or(0);
            let len = offered.len();
            let next = if up {
                (idx + 1) % len
            } else {
                (idx + len - 1) % len
            };
            save.update(|s| s.set_render_res(offered[next]));
        }
        _ => {
            let next = game.lang.toggle();
            game.set_lang(next);
        }
    }
    let (music, sfx, shake, transform_cine, fps_cap, render_res) = save.read(|s| {
        (
            s.music,
            s.sfx,
            s.shake,
            s.transform_cine,
            s.fps_cap,
            s.render_res,
        )
    });
    settings::apply_values(music, sfx, shake, fps_cap, render_res);
    settings::set_transform_cine(transform_cine);
    game.cues.push(audio::UI_MOVE);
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

/// The whole overlay: a scrim that hides the page behind it and one panel —
/// a head with the way out, then the settings grouped under small headings,
/// each row a left-aligned label with its control on the right.
#[compose]
pub fn settings(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${
                settings_ui().get().open
                    && (game.screen() == Screen::Title
                        || (game.screen() == Screen::Arena && game.paused()))
            },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            bg_color: DIM,
            container: true
        ) [
            HitTarget,
        ] {
            settings_content (game.clone())
        }
    }
}

fn settings_row_h(compact_w: bool) -> i32 {
    if !compact_w {
        return 32;
    }
    let h = crate::ui::safe_area::current().content_height();
    if h >= 480 {
        34
    } else if h >= 320 {
        28
    } else {
        22
    }
}

fn settings_ctrl_h(compact_w: bool) -> i32 {
    if !compact_w {
        return 24;
    }
    let h = crate::ui::safe_area::current().content_height();
    if h >= 480 {
        28
    } else if h >= 320 {
        24
    } else {
        17
    }
}

#[compose]
fn settings_content(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: ${ crate::ui::safe_area::current().top },
            left: ${ crate::ui::safe_area::current().left },
            width: ${ crate::ui::safe_area::current().width() },
            height: ${ crate::ui::safe_area::current().height() },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            padding: @width { pad(width, 6, 24) },
            container: true
        ) {
            Column (
                width: @width { pick(width, Dimension::FULL, Dimension::px(540)) },
                padding: @width { pad(width, 10, 18) },
                row_gap: @width { gap(width, 3, 4) },
                column_gap: @width { gap(width, 3, 4) },
                align: AlignItems::Stretch
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: ColorToken::Primary,
                },
            ] {
                Row (style: PANEL_HEAD) {
                    Text (
                        style: TITLE,
                        font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                        height: @width {
                            pick(
                                width,
                                Dimension::px(line_box(theme::TEXT_BODY)),
                                Dimension::px(line_box(theme::TEXT_HEADLINE)),
                            )
                        },
                        text: ${ i18n::SETTINGS }
                    )
                    View (
                        height: ${
                            Dimension::px(
                                settings_row_h(
                                    is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                                ),
                            )
                        },
                        padding: (Dimension::px(10), Dimension::px(0)),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        gap: theme::GAP_XS
                    ) [
                        Surface {
                            skin: Skin::Quiet,
                            accent: ColorToken::Primary,
                        },
                        InteractionFeedback,
                    ] {
                        prompt_cap (game.clone(), PROMPT_BACK)
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ i18n::BACK }
                        )
                    } on Tap {
                        audio::queue_ui(&game, audio::UI_MOVE);
                        settings_ui().update(|state| state.open = false);
                    }
                }
                rule ()
                heading (${ i18n::SECTION_AUDIO })
                level_row (
                    game.clone(),
                    0,
                    ${ i18n::MUSIC },
                    ${ game.read(|g| g.save.music()) },
                    true
                )
                level_row (
                    game.clone(),
                    1,
                    ${ i18n::SFX },
                    ${ game.read(|g| g.save.sfx()) },
                    false
                )
                heading (${ i18n::SECTION_DISPLAY })
                toggle_row (
                    game.clone(),
                    2,
                    ${ i18n::SCREEN_SHAKE },
                    ${ game.read(|g| g.save.shake()) },
                    0
                )
                toggle_row (
                    game.clone(),
                    3,
                    ${ i18n::DAMAGE_NUMBERS },
                    ${ game.read(|g| g.save.dmg_numbers()) },
                    1
                )
                toggle_row (
                    game.clone(),
                    4,
                    ${ i18n::TRANSFORM_CINE },
                    ${ game.read(|g| g.save.transform_cine()) },
                    2
                )
                fps_row (game.clone(), 5, ${ game.read(|g| g.save.fps_cap()) })
                res_row (game.clone(), 6, ${ game.read(|g| g.save.render_res()) })
                rule ()
                lang_row (game.clone(), 7, ${ game.lang() })
            }
        }
    }
}

/// Row background tint when focused by keyboard or gamepad navigation.
fn row_focus_bg(game: &GameHandle, row: u8) -> Color {
    if game.focus_index() == row && game.input_mode() != crate::input::InputMode::Touch {
        Color::rgba(246, 186, 66, 28)
    } else {
        Color::rgba(0, 0, 0, 0)
    }
}

/// A hairline between groups. The compact panel has no room for it.
#[compose]
fn rule() -> Entity {
    ui! {
        View (
            width: Dimension::FULL,
            height: Dimension::px(1),
            bg_color: theme::EDGE_SOFT,
            visible: @width { !is_compact(width) }
        ) [
            IgnoreHitTest,
        ]
    }
}

/// A group heading: small, gold, start aligned, wide layout only.
#[compose]
fn heading(label: prop!(Phrase)) -> Entity {
    ui! {
        Text (
            style: SECTION_LABEL,
            font_size: theme::TEXT_CAPTION,
            text_color: ColorToken::Primary,
            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
            text: ${ label },
            visible: @width { !is_compact(width) }
        ) [
            IgnoreHitTest,
        ]
    }
}

/// The title's settings shortcut: a quiet plate with the adaptive prompt that opens it.
#[compose]
pub fn settings_entry(game: model!(Game)) -> Entity {
    ui! {
        View (
            height: Dimension::px(28),
            padding: (Dimension::px(10), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            gap: theme::GAP_XS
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
                visible: ${ game.focus_index() == 3 && game.input_mode() != InputMode::Touch }
            ) [
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Primary,
                    period_ms: 1800,
                },
                IgnoreHitTest,
            ]
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::SETTINGS }
            )
            prompt_cap (game.clone(), PROMPT_SETTINGS)
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            game.set_focus_index(0);
            settings_ui().update(|state| state.open = true);
        }
    }
}

/// One mix level: a label, a step down, ten segments that light up to the
/// level and set it when tapped, the value, and a step up.
#[compose]
fn level_row(
    game: model!(Game),
    row: u8,
    label: prop!(Phrase),
    value: prop!(u8),
    music: prop!(bool),
) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${
                Dimension::px(
                    settings_row_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_XS,
            align: AlignItems::Center
        ) {
            row_label (${ label })
            step (game.clone(), ${ level_action(music.get(), value.get(), false) }, false)
            Row (gap: Dimension::px(2), align: AlignItems::Center) {
                walk ${ 0..10u8 } with index by index {
                    segment (
                        game.clone(),
                        ${ level_set(music.get(), (index + 1) * 10) },
                        ${ index < value.get() / 10 }
                    )
                }
            }
            Text (
                style: STAT_VALUE,
                font_size: theme::TEXT_CAPTION,
                width: Dimension::px(28),
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ format_args!("{}", value.get()) },
                capacity: 8
            )
            step (game.clone(), ${ level_action(music.get(), value.get(), true) }, true)
        }
    }
}

/// A row's label: left aligned, taking the space the control leaves.
#[compose]
fn row_label(label: prop!(Phrase)) -> Entity {
    ui! {
        Text (
            style: ROW_LABEL,
            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
            height: @width {
                pick(
                    width,
                    Dimension::px(line_box(theme::TEXT_CAPTION)),
                    Dimension::px(line_box(theme::TEXT_BODY)),
                )
            },
            text: ${ label }
        ) [
            IgnoreHitTest,
        ]
    }
}

/// One step of a mix level: a small key cap.
#[compose]
fn step(game: model!(Game), action: prop!(Action), up: prop!(bool)) -> Entity {
    ui! {
        View (
            width: ${
                let compact_w = is_compact(
                    Fixed::from_int(crate::ui::safe_area::current().content_width()),
                );
                Dimension::px(
                    if !compact_w || crate::ui::safe_area::current().content_height() >= 320 {
                        28
                    } else {
                        20
                    },
                )
            },
            height: ${
                Dimension::px(
                    settings_ctrl_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::Key,
                accent: ColorToken::Primary,
            },
            InteractionFeedback,
        ] {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ if up.get() { "+" } else { "-" } }
            )
        } on Tap { apply_action(&game, action.get()); }
    }
}

/// One tenth of a mix level: machined LED VU-meter block with crisp frame and
/// specular top highlight while lit.
#[compose]
fn segment(game: model!(Game), action: prop!(Action), lit: prop!(bool)) -> Entity {
    ui! {
        View (
            width: @width { pick(width, Dimension::px(8), Dimension::px(13)) },
            height: @width { pick(width, Dimension::px(10), Dimension::px(16)) },
            border_width: 1,
            border_color: ${ if lit.get() { theme::COIN } else { theme::EDGE_SOFT } },
            bg_color: ${ if lit.get() { ColorToken::Primary } else { theme::TRACK } }
        ) [
            InteractionFeedback,
        ] {
            View (
                visible: ${ lit.get() },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::px(2),
                bg_color: theme::COIN
            ) [
                IgnoreHitTest,
            ]
        } on Tap { apply_action(&game, action.get()); }
    }
}

/// The level a step lands on, ten at a time and never past the ends.
fn level_action(music: bool, value: u8, up: bool) -> Action {
    let next = if up {
        value.saturating_add(10).min(100)
    } else {
        value.saturating_sub(10)
    };
    level_set(music, next)
}

/// The level a tapped segment sets.
fn level_set(music: bool, value: u8) -> Action {
    let value = value.min(100);
    if music {
        Action::Music(value)
    } else {
        Action::Sfx(value)
    }
}

/// An on/off row; `kind` picks which of the two switches it drives.
#[compose]
fn toggle_row(
    game: model!(Game),
    row: u8,
    label: prop!(Phrase),
    on: prop!(bool),
    kind: prop!(u8),
) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${
                Dimension::px(
                    settings_row_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ label })
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                chip (
                    game.clone(),
                    ${ toggle_action(kind.get(), true) },
                    ${ i18n::ON },
                    ${ on.get() }
                )
                chip (
                    game.clone(),
                    ${ toggle_action(kind.get(), false) },
                    ${ i18n::OFF },
                    ${ !on.get() }
                )
            }
        }
    }
}

fn toggle_action(kind: u8, on: bool) -> Action {
    match kind {
        0 => Action::Shake(on),
        1 => Action::Numbers(on),
        _ => Action::TransformCine(on),
    }
}

/// Touch hosts pace automatic mode according to measured frame cost.
#[compose]
fn fps_row(game: model!(Game), row: u8, cap: prop!(u8)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${
                Dimension::px(
                    settings_row_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ i18n::FPS_CAP })
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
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
}

fn fps_label(cap: u8) -> Phrase {
    match cap {
        0 if crate::is_mobile_host() => i18n::AUTO,
        0 => i18n::OFF,
        30 => Phrase::new("30", "30"),
        60 => Phrase::new("60", "60"),
        _ => Phrase::new("120", "120"),
    }
}

/// Changing the render target leaves the layout and hit regions in place.
#[compose]
fn res_row(game: model!(Game), row: u8, index: prop!(u8)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            min_height: ${
                Dimension::px(
                    settings_row_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
            padding: (Dimension::px(6), Dimension::px(2)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ i18n::RENDER_RES })
            Row (padding: Padding::px(2), gap: 2, wrap: FlexWrap::Wrap, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                walk ${ res_offered(index.get()).iter().enumerate() } with entry by entry.0 {
                    chip (
                        game.clone(),
                        ${ Action::Res(*entry.1) },
                        ${ res_label(*entry.1) },
                        ${ index.get() == *entry.1 }
                    )
                }
            }
        }
    }
}

/// Keep the old relative option visible while it is selected.
fn res_offered(index: u8) -> &'static [u8] {
    match index {
        4 => &[0, 1, 2, 3, 4],
        5 => &[0, 1, 2, 3, 5],
        _ => &[0, 1, 2, 3],
    }
}

fn res_label(index: u8) -> Phrase {
    let text = match settings::RENDER_CHOICES[usize::from(index)] {
        settings::RenderChoice::Window => return i18n::AUTO,
        settings::RenderChoice::Scale(75) => "75%",
        settings::RenderChoice::Scale(50) => "50%",
        settings::RenderChoice::Scale(_) => "100%",
        settings::RenderChoice::Height(720) => "720p",
        settings::RenderChoice::Height(540) => "540p",
        settings::RenderChoice::Height(_) => "360p",
    };
    Phrase::new(text, text)
}

/// The language, the same switch the title and the pause panel carry.
#[compose]
fn lang_row(game: model!(Game), row: u8, lang: prop!(Lang)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${
                Dimension::px(
                    settings_row_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ i18n::LANGUAGE })
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                chip (
                    game.clone(),
                    ${ Action::Lang(Lang::Zh) },
                    ${ i18n::LANG_ZH },
                    ${ lang.get() == Lang::Zh }
                )
                chip (
                    game.clone(),
                    ${ Action::Lang(Lang::En) },
                    ${ i18n::LANG_EN },
                    ${ lang.get() == Lang::En }
                )
            }
        }
    }
}

/// One option inside a segmented control: a key cap the selection lights up
/// under its label.
#[compose]
fn chip(
    game: model!(Game),
    action: prop!(Action),
    label: prop!(Phrase),
    selected: prop!(bool),
) -> Entity {
    ui! {
        View (
            height: ${
                Dimension::px(
                    settings_ctrl_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
            min_width: Dimension::px(34),
            padding: (Dimension::px(7), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::Key,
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
                visible: ${ selected.get() }
            ) [
                Surface {
                    skin: Skin::Primary,
                    accent: ColorToken::Primary,
                },
                IgnoreHitTest,
            ]
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${ if selected.get() { ColorToken::OnPrimary } else { ColorToken::OnSurfaceVariant } },
                text: ${ label }
            )
        } on Tap { apply_action(&game, action.get()); }
    }
}
