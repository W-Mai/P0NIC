//! Pause overlay: a scrim plus one centred panel — resume (primary, Esc cap
//! inside), abandon, the language switch and a footer hint. Every box wears a
//! [`Surface`]; every text sits in an explicit line box.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::{HitTarget, IgnoreHitTest, InteractionFeedback};

use crate::audio;
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::model::Game;
use crate::theme;
use crate::ui::circuit::{execution_ring_strip, ring_archetype_phrase};
use crate::ui::live::{Glint, Pulse};
use crate::ui::safe_area;
use crate::ui::surface::{Skin, Surface, SurfaceTrim};
use crate::ui::widgets::{
    DIM, LABEL, PROMPT_AIM, PROMPT_BACK, PROMPT_CONFIRM, TITLE, control_height, gap, is_compact,
    line_box, pad, pick, prompt_cap, prompt_cap_on_primary, title_size,
};

/// Width of the language switch's segments, and the gap between them.
const SEGMENT_W: i32 = 96;
const SEGMENT_GAP: i32 = 3;
/// Width of the two action buttons.
const ACTION_W: i32 = 200;

fn compact_tab_height() -> Dimension {
    Dimension::px(if safe_area::current().content_height() >= 340 {
        32
    } else {
        24
    })
}

fn action_height(portrait_h: i32) -> Dimension {
    Dimension::px(if crate::ui::widgets::is_portrait() {
        portrait_h
    } else {
        control_height(Fixed::from_int(safe_area::current().content_width()))
    })
}

fn abandon_armed(game: &crate::model::GameHandle) -> bool {
    game.paused() && game.read(|g| g.ui.pause_abandon_armed.get())
}

fn clear_abandon_arm(game: &crate::model::GameHandle) {
    game.read(|g| g.ui.pause_abandon_armed.set(false));
}

#[compose]
fn pause_run_chips(game: model!(Game)) -> Entity {
    ui! {
        Row (
            gap: theme::GAP_XS,
            wrap: FlexWrap::Wrap,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            IgnoreHitTest,
        ] {
            Surface (
                skin: Skin::Badge,
                accent: theme::COIN,
                height: Dimension::px(20),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ ring_archetype_phrase(game.hud().ring_archetype) }
                )
            }
            Surface (
                visible: ${ !game.hud().sandbox_active && game.hud().kpi_protocol.0 != 0 },
                skin: Skin::Badge,
                accent: ColorToken::Error,
                height: Dimension::px(20),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${
                        let p = game.hud().kpi_protocol;
                        let bonus = p.score_mult_pct().saturating_sub(100);
                        let heat = p.heat_points();
                        match game.lang() {
                            Lang::Zh => format!("KPI +{bonus}% · 热{heat}"),
                            Lang::En => format!("KPI +{bonus}% · H{heat}"),
                        }
                    },
                    capacity: 24
                )
            }
            Surface (
                visible: ${ game.hud().endless_mutator.is_some() },
                skin: Skin::Badge,
                accent: theme::TIER[2],
                height: Dimension::px(20),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::TIER[2],
                    text: ${
                        if let Some(m) = game.hud().endless_mutator {
                            let (en, zh) = m.name();
                            format!("LAP {} · {}", game.hud().tower_lap, Phrase::new(en, zh).get())
                        } else {
                            String::new()
                        }
                    },
                    capacity: 32
                )
            }
        }
    }
}

#[compose]
fn compact_pause_tabs(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: @width { is_compact(width) },
            gap: theme::GAP_XS,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) {
            Surface (
                skin: ${ if game.pause_compact_tab().get() == 0 { Skin::Secondary } else { Skin::Quiet } },
                accent: ${ if game.pause_compact_tab().get() == 0 { theme::COIN } else { theme::EDGE_SOFT } },
                width: Dimension::px(92),
                height: ${ compact_tab_height() },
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
                    text_color: ${
                        if game.pause_compact_tab().get() == 0 {
                            theme::COIN
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ i18n::PAUSE_TAB_MENU }
                )
            } on Tap {
                clear_abandon_arm(&game);
                audio::queue_ui(&game, audio::UI_MOVE);
                game.pause_compact_tab().set(0);
            }
            Surface (
                skin: ${ if game.pause_compact_tab().get() == 1 { Skin::Secondary } else { Skin::Quiet } },
                accent: ${
                    if game.pause_compact_tab().get() == 1 {
                        theme::METER_SHIELD
                    } else {
                        theme::EDGE_SOFT
                    }
                },
                width: Dimension::px(104),
                height: ${ compact_tab_height() },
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
                    text_color: ${
                        if game.pause_compact_tab().get() == 1 {
                            theme::METER_SHIELD
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ i18n::RING_CIRCUIT }
                )
            } on Tap {
                clear_abandon_arm(&game);
                audio::queue_ui(&game, audio::UI_MOVE);
                game.pause_compact_tab().set(1);
            }
        }
    }
}

#[compose]
pub fn pause(game: model!(Game)) -> Entity {
    ui! {
        Column (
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
            pause_content (game.clone())
        }
    }
}

#[compose]
fn pause_content(game: model!(Game)) -> Entity {
    ui! {
        Column (
            style: ${ safe_area::inset_style() },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            padding: @width { pad(width, 12, 24) },
            container: true
        ) {
            Column (
                width: Dimension::FULL,
                max_width: Dimension::px(800),
                padding: @width { pad(width, 8, 22) },
                row_gap: @width { gap(width, 4, 12) },
                column_gap: @width { gap(width, 4, 12) },
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: ColorToken::Primary,
                },
                Glint {
                    game: game.clone(),
                    period_ms: 5200,
                },
            ] {
                Text (
                    style: TITLE,
                    font_size: @width { title_size(width) },
                    height: @width {
                        pick(
                            width,
                            Dimension::px(line_box(theme::TEXT_BODY)),
                            Dimension::px(line_box(theme::TEXT_HEADLINE)),
                        )
                    },
                    text: ${ i18n::PAUSE }
                )
                // Active run seed badge + one-click Copy Seed pill (authoritative `sim.config.seed`).
                Row (
                    gap: theme::GAP_XS,
                    wrap: FlexWrap::Wrap,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ if game.hud().custom_seed { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                        text: ${
                            format!(
                                "{} {}", i18n::SEED_LABEL.get(), crate ::sim::seed::format_seed_code(game.hud()
                                .seed)
                            )
                        },
                        capacity: 32
                    )
                    View (
                        height: Dimension::px(20),
                        padding: Padding::hv_px(7, 0),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Quiet,
                            accent: ColorToken::Secondary,
                        },
                        InteractionFeedback,
                    ] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                let _ = game.clock_ms();
                                if game.read(Game::copy_feedback_active) {
                                    ColorToken::Success
                                } else {
                                    ColorToken::Secondary
                                }
                            },
                            text: ${
                                let _ = game.clock_ms();
                                if game.read(Game::copy_feedback_active) { i18n::COPIED_OK } else { i18n::COPY_SEED }
                            }
                        ) [
                            IgnoreHitTest,
                        ]
                    } on Tap { game.request_copy_seed(); }
                    pause_run_chips (game.clone())
                }
                compact_pause_tabs (game.clone())
                Column (
                    visible: @width { !is_compact(width) || game.pause_compact_tab().get() == 0 },
                    width: Dimension::FULL,
                    row_gap: @width { gap(width, 4, 12) },
                    column_gap: @width { gap(width, 4, 12) },
                    align: AlignItems::Center
                ) {
                    View (
                        width: Dimension::px(ACTION_W),
                        height: ${ action_height(40) },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Primary, accent: ColorToken::Primary },
                        Glint { game: game.clone(), period_ms: 3200 },
                        InteractionFeedback,
                    ] on Tap {
                        clear_abandon_arm(&game);
                        game.toggle_pause();
                    } {
                        View (
                            position: Position::Absolute,
                            top: 0,
                            left: 0,
                            width: Dimension::FULL,
                            height: Dimension::FULL,
                            visible: ${ game.focus_index() == 0 && game.input_mode() != InputMode::Touch }
                        ) [
                            Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 2000 },
                            IgnoreHitTest,
                        ]
                        Row (width: Dimension::FULL, height: Dimension::FULL, align: AlignItems::Center) {
                            View (
                                visible: ${ game.input_mode() != InputMode::Touch },
                                width: Dimension::px(46),
                                height: Dimension::px(1)
                            )
                            Text (
                                grow: 1,
                                style: LABEL,
                                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                                height: Dimension::px(line_box(theme::TEXT_BODY)),
                                text_color: ColorToken::OnPrimary,
                                text: ${ i18n::RESUME }
                            )
                            View (
                                width: Dimension::px(46),
                                height: Dimension::px(20),
                                align: AlignItems::Center,
                                justify: JustifyContent::Center,
                                visible: ${ game.input_mode() != InputMode::Touch && game.focus_index() == 0 }
                            ) {
                                prompt_cap_on_primary (game.clone(), PROMPT_CONFIRM)
                            }
                        }
                    }
                    View (
                        width: Dimension::px(ACTION_W),
                        height: ${ action_height(38) },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
                        InteractionFeedback,
                    ] on Tap {
                        clear_abandon_arm(&game);
                        audio::queue_ui(&game, audio::UI_MOVE);
                        game.open_settings();
                    } {
                        View (
                            position: Position::Absolute,
                            top: 0,
                            left: 0,
                            width: Dimension::FULL,
                            height: Dimension::FULL,
                            visible: ${ game.focus_index() == 1 && game.input_mode() != InputMode::Touch }
                        ) [
                            Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1800 },
                            IgnoreHitTest,
                        ]
                        Text (
                            style: LABEL,
                            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text: ${ i18n::SETTINGS }
                        )
                    }
                    Row (width: Dimension::px(ACTION_W), gap: 6, align: AlignItems::Center) {
                        View (
                            visible: ${ game.can_resume() },
                            grow: 1,
                            height: ${ action_height(38) },
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
                            InteractionFeedback,
                        ] on Tap {
                            clear_abandon_arm(&game);
                            game.save_to_title();
                        } {
                            View (
                                position: Position::Absolute,
                                top: 0,
                                left: 0,
                                width: Dimension::FULL,
                                height: Dimension::FULL,
                                visible: ${ game.focus_index() == 2 && game.input_mode() != InputMode::Touch }
                            ) [
                                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1800 },
                                IgnoreHitTest,
                            ]
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_BODY)),
                                text_color: ${ if game.checkpoint_failed() { ColorToken::Error } else { ColorToken::OnSurface } },
                                text: ${ if game.checkpoint_failed() { i18n::RETRY_SAVE } else { i18n::SAVE_RETURN } }
                            )
                        }
                        SurfaceTrim (
                            accent_edge: Some(true),
                            accent_band: ${ Some(abandon_armed(&game)) },
                            grow: 1,
                            height: ${ action_height(38) },
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            Surface { skin: Skin::Secondary, accent: ColorToken::Error },
                            InteractionFeedback,
                        ] on Tap {
                            if !game.can_resume() && !abandon_armed(&game) {
                                game.read(|g| g.ui.pause_abandon_armed.set(true));
                                audio::queue_ui(&game, audio::UI_MOVE);
                            } else {
                                clear_abandon_arm(&game);
                                game.request_run_change(crate::model::RunChange::Abandon);
                            }
                        } {
                            View (
                                position: Position::Absolute,
                                top: 0,
                                left: 0,
                                width: Dimension::FULL,
                                height: Dimension::FULL,
                                visible: ${
                                    abandon_armed(&game)
                                        || (game.focus_index() == (if game.can_resume() { 5 } else { 2 })
                                            && game.input_mode() != InputMode::Touch)
                                }
                            ) [
                                Pulse { game: game.clone(), accent: ColorToken::Error, period_ms: 1400 },
                                IgnoreHitTest,
                            ]
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_BODY)),
                                text_color: ColorToken::Error,
                                text: ${ if abandon_armed(&game) { i18n::CONFIRM_ABANDON } else { i18n::ABANDON } }
                            )
                        }
                    }
                    Row (
                        width: Dimension::FULL,
                        gap: theme::GAP_SM,
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) {
                        language_switch (game.clone())
                        // 1x / 2x combat speed toggle (accessible on Gamepad/Touch too!).
                        Surface (
                            skin: Skin::Secondary,
                            accent: ${ if game.fast_speed() { theme::COIN } else { theme::EDGE_SOFT } },
                            width: Dimension::px(110),
                            height: Dimension::px(34),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center
                        ) [
                            SurfaceTrim {
                                accent_edge: Some(true),
                                ..Default::default()
                            },
                            InteractionFeedback,
                        ] on Tap {
                            clear_abandon_arm(&game);
                            game.toggle_speed();
                        } {
                            View (
                                position: Position::Absolute,
                                top: 0,
                                left: 0,
                                width: Dimension::FULL,
                                height: Dimension::FULL,
                                visible: ${ game.focus_index() == 4 && game.input_mode() != InputMode::Touch }
                            ) [
                                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1800 },
                                IgnoreHitTest,
                            ]
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ${ if game.fast_speed() { theme::COIN } else { ColorToken::OnSurface } },
                                text: ${ if game.fast_speed() { i18n::COMBAT_SPEED_2X } else { i18n::COMBAT_SPEED_1X } }
                            )
                        }
                    }
                }
                // Interactive 6-Ring Execution Circuit inspector & swapper
                // (always visible on wide desktop; on compact/mobile via the [6-Ring] tab!).
                View (
                    visible: @width { !is_compact(width) },
                    width: Dimension::FULL,
                    height: Dimension::px(1),
                    bg_color: theme::EDGE_SOFT
                )
                Column (
                    visible: @width { !is_compact(width) || game.pause_compact_tab().get() == 1 },
                    width: Dimension::FULL,
                    align: AlignItems::Stretch
                ) {
                    execution_ring_strip (game.clone())
                }
                View (visible: @width { !is_compact(width) }) [
                    IgnoreHitTest,
                ] {
                    Row (
                        gap: theme::GAP_XS,
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        visible: ${ game.input_mode() != InputMode::Touch }
                    ) [
                        IgnoreHitTest,
                    ] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            text_color: ColorToken::OnSurfaceVariant,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ if game.input_mode() == InputMode::Gamepad { i18n::AIM_PAD } else { i18n::AIM_KEYS } }
                        )
                        prompt_cap (game.clone(), PROMPT_AIM)
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            text_color: ColorToken::OnSurfaceVariant,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ i18n::AIM_TOGGLE }
                        )
                        prompt_cap (game.clone(), PROMPT_BACK)
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            text_color: ColorToken::OnSurfaceVariant,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ i18n::RESUME }
                        )
                    }
                }
            }
        }
    }
}

/// Language switch: a well, two key-cap segment bodies, a sliding thumb and a
/// label layer above it — the same three layers as the title screen.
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
                height: Dimension::px(28)
            ) {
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
                Row (width: Dimension::FULL, height: Dimension::FULL, gap: SEGMENT_GAP) {
                    segment_body (game.clone(), ${ Lang::Zh })
                    segment_body (game.clone(), ${ Lang::En })
                }
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: ${ game.lang_thumb() * Fixed::from_int(SEGMENT_W + SEGMENT_GAP) },
                    width: Dimension::px(SEGMENT_W),
                    height: Dimension::px(28)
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

/// One segment's body: the key cap the thumb rests on.
#[compose]
fn segment_body(game: model!(Game), lang: prop!(Lang)) -> Entity {
    ui! {
        View (width: Dimension::px(SEGMENT_W), height: Dimension::px(28)) [
            Surface {
                skin: Skin::Key,
                accent: ColorToken::Primary,
            },
            InteractionFeedback,
        ] on Tap { game.set_lang(lang.get()); }
    }
}

/// One segment's label, above the thumb so it never covers it.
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

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::core::model::ModelHandle;
    use mirui::core::time::mock;
    use mirui::ui::{ComputedRect, Parent, branch::is_hidden_in_tree, widgets::Text};

    #[test]
    fn pause_speed_button_sits_beside_language_switch_and_clears_circuit_strip() {
        let _clock = mock::install();
        for lang in [Lang::Zh, Lang::En] {
            for (w, h, wide) in [(1280, 720, true), (960, 600, true), (390, 844, false)] {
                mock::set_ms(0);
                let mut app = App::headless(w, h);
                let game = crate::install(&mut app);
                game.update(|g| {
                    g.set_lang(lang);
                    g.set_mode(crate::sim::RunMode::Tower);
                    g.start_run();
                    g.skip_cine();
                    g.toggle_pause();
                });
                for _ in 0..4 {
                    mock::advance_ms(16);
                    app.tick();
                }
                let find = |needle: &str| {
                    app.world
                        .query::<Text>()
                        .iter()
                        .find_map(|(e, t)| {
                            if is_hidden_in_tree(&app.world, e) {
                                return None;
                            }
                            let rect = app.world.get::<ComputedRect>(e)?.0;
                            (rect.w > Fixed::ZERO
                                && rect.h > Fixed::ZERO
                                && t.resolve(None).contains(needle))
                            .then_some((e, rect))
                        })
                        .unwrap_or_else(|| panic!("{lang:?} {w}x{h}: missing text {needle:?}"))
                };
                let (_, lang_en) = find(if lang == Lang::Zh { "EN" } else { "English" });
                let (speed_e, speed) = find(if lang == Lang::Zh {
                    "速度: 1x"
                } else {
                    "Speed: 1x"
                });
                let speed_box = app
                    .world
                    .get::<Parent>(speed_e)
                    .and_then(|p| app.world.get::<ComputedRect>(p.0))
                    .map(|r| r.0)
                    .unwrap_or(speed);
                // Language switch and Speed toggle share one horizontal row cleanly.
                assert!(
                    (lang_en.y - speed.y).abs() <= Fixed::from_int(8),
                    "{lang:?} {w}x{h}: speed {speed:?} should align on same row as {lang_en:?}"
                );
                assert!(
                    lang_en.x + lang_en.w <= speed_box.x,
                    "{lang:?} {w}x{h}: speed box {speed_box:?} overlaps language switch {lang_en:?}"
                );
                assert!(
                    speed_box.x + speed_box.w <= Fixed::from_int(w as i32),
                    "{lang:?} {w}x{h}: speed box {speed_box:?} overflows right edge"
                );
                if wide {
                    let (_, circuit) = find(if lang == Lang::Zh {
                        "6环电路"
                    } else {
                        "6-Ring"
                    });
                    assert!(
                        speed_box.y + speed_box.h + Fixed::from_int(10) <= circuit.y,
                        "{lang:?} {w}x{h}: speed box {speed_box:?} overlaps/crowds circuit strip {circuit:?}"
                    );
                }
            }
        }
    }
}
