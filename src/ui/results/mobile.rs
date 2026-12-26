//! Keep actions and notifications stationary while inspecting a compact run.
use super::*;
use mirui::ui::layout::FlexDirection;
use mirui::ui::widgets::{ParagraphStyle, TextAlign, TextVerticalAlign};

const REPORT: Phrase = Phrase::new("Report", "战报");
const GEAR: Phrase = Phrase::new("Build", "构型");
const TITLE_BUTTON: Phrase = Phrase::new("Title", "返回标题");
const RETIRED: Phrase = Phrase::new(
    "Run abandoned. No ending was added.",
    "本局已放弃，未计入结局收集。",
);
const EMPTY: Phrase = Phrase::new("No new unlocks", "本局未解锁新内容");
const HINT: Phrase = Phrase::new("Tap an item to inspect it", "点选格子查看详情");

const fn paragraph() -> ParagraphStyle {
    let mut s = ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center);
    s.line_height = Some(Fixed::from_int(14));
    s
}

const BODY: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: paragraph(),
};

fn tall() -> bool {
    let a = safe_area::current();
    a.content_height() >= 442 && a.content_width() < 540
}

fn short() -> bool {
    safe_area::current().content_height() < 272
}

fn detailed() -> bool {
    safe_area::current().content_height() >= if tall() { 514 } else { 344 }
}

fn panel_width() -> i32 {
    (safe_area::current().content_width() - 8).clamp(1, 796)
}

fn has_middle_action(game: &GameHandle) -> bool {
    can_revive(game) || can_continue_endless(game)
}

// A fixed-width child doesn't participate in MirUI's grow distribution.
// Account for both six-pixel insets and the four-pixel gaps, giving the
// actual cost or endless-lap label a little more space than either navigation action.
fn action_width(game: &GameHandle, slot: u8) -> i32 {
    let inner = panel_width() - 12;
    if !has_middle_action(game) {
        return ((inner - 4) / 2).max(1);
    }
    let side = ((inner - 8 - 36) / 3).max(1);
    if slot == 2 {
        (inner - 8 - 2 * side).max(1)
    } else {
        side
    }
}

fn tab(game: &GameHandle) -> usize {
    match game.results_tab() {
        ResultsTab::Report => 0,
        ResultsTab::Gear(_) => 1,
        ResultsTab::Records => 2,
    }
}

fn page(game: &GameHandle) -> u16 {
    match game.results_tab() {
        ResultsTab::Gear(page) => page,
        _ => 0,
    }
}

fn last(game: &GameHandle) -> u16 {
    let _ = game.revision();
    game.read(|g| last_gear_page(g.sim.items.len()))
}

fn report_line(game: &GameHandle) -> String {
    let Some(s) = game.summary() else {
        return String::new();
    };
    let secs = s.time.to_int().max(0);
    let debt = debt_report(game);
    let seed = crate::sim::seed::format_seed_code(game.hud().seed);
    if panel_width() < 366 {
        return format!(
            "D{}  {:02}:{:02}  ·  {debt}  ·  {seed}",
            s.danger,
            secs / 60,
            secs % 60
        );
    }
    format!(
        "{} · D{} {:02}:{:02} · {debt} · {seed}",
        hero_name(game).get(),
        s.danger,
        secs / 60,
        secs % 60
    )
}

fn combat_line(game: &GameHandle) -> String {
    let Some(s) = game.summary() else {
        return String::new();
    };
    format!(
        "{} {}   ·   {} {}   ·   {} {}",
        Phrase::new("Dealt", "造成伤害").get(),
        s.damage_dealt.to_int(),
        Phrase::new("Taken", "承受伤害").get(),
        s.damage_taken.to_int(),
        Phrase::new("Revives", "复活").get(),
        game.read(|g| g.sim.revives_used)
    )
}

fn status(game: &GameHandle) -> String {
    match game.results_tab() {
        ResultsTab::Report if detailed() && finished(game) => ending_type(game),
        ResultsTab::Report => report_line(game),
        ResultsTab::Gear(_) => format!(
            "{}  {}/6   ·   {}",
            i18n::RING_CIRCUIT.get(),
            results_ring_count(game),
            items_label(game)
        ),
        ResultsTab::Records => format!(
            "{}   {}/{}",
            i18n::ENDINGS_LABEL.get(),
            game.read(|g| g.sim.meta.endings.count_ones()),
            EndingId::COUNT
        ),
    }
}

#[compose]
pub(super) fn small_results(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ compact() },
            width: ${ Dimension::px(panel_width()) },
            height: ${
                Dimension::px(
                    (safe_area::current().content_height() - 8)
                        .clamp(1, if tall() { 608 } else { 378 }),
                )
            },
            padding: Padding::px(6),
            gap: 4,
            align: AlignItems::Stretch
        ) [
            Surface {
                skin: Skin::Panel,
                accent: ColorToken::Primary,
            },
        ] {
            // Portrait mobile keeps a dedicated bold Victory / Defeat headline row
            // above the tabs & Review/Overtime card so outcome is never hidden!
            Text (
                visible: ${ tall() },
                style: TITLE,
                width: Dimension::FULL,
                font_size: theme::TEXT_HEADLINE,
                height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                text_color: ${ outcome(&game).1 },
                text: ${ outcome(&game).0 }
            )
            Row (
                gap: 4,
                align: AlignItems::Stretch,
                shrink: 0,
                height: ${ if short() { 26 } else { 36 } }
            ) {
                receipt (game.clone(), true)
                walk ${ 0..3usize } with i by i {
                    section (game.clone(), i)
                }
            }
            report (game.clone())
            equipment (game.clone())
            records (game.clone())
            View (width: Dimension::FULL, height: 24, shrink: 0, justify: JustifyContent::Center) [
                IgnoreHitTest,
            ] {
                award (game.clone())
                Text (
                    visible: ${ crate::ui::achievements::results_unlock(&game).is_none() },
                    style: CAPTION,
                    width: Dimension::FULL,
                    height: 20,
                    text: ${ status(&game) },
                    capacity: 160
                )
            }
            Row (
                height: ${ if short() { 30 } else { 40 } },
                shrink: 0,
                gap: 4,
                align: AlignItems::Stretch
            ) {
                action (game.clone(), 0)
                action (game.clone(), 2)
                endless_action (game.clone())
                action (game.clone(), 1)
            }
        }
    }
}

#[compose]
fn section(game: model!(Game), i: usize) -> Entity {
    ui! {
        Surface (
            skin: ${ if tab(&game) == i { Skin::CardSelected } else { Skin::Secondary } },
            accent: ${ if tab(&game) == i { theme::COIN } else { ColorToken::Primary } },
            grow: 1,
            min_width: 0,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            InteractionFeedback,
        ] {
            Text (
                style: CAPTION,
                width: Dimension::FULL,
                height: 20,
                text_color: ${ if tab(&game) == i { theme::COIN } else { ColorToken::OnSurface } },
                text: ${ [REPORT, GEAR, i18n::RECORDS][i] }
            ) [
                IgnoreHitTest,
            ]
        } on Tap {
            game.show_results_tab(
                [ResultsTab::Report, ResultsTab::Gear(0), ResultsTab::Records][i],
            );
        }
    }
}

#[compose]
fn action(game: model!(Game), slot: u8) -> Entity {
    let primary = slot == 0;
    let skin = if primary {
        Skin::Primary
    } else {
        Skin::Secondary
    };
    let accent = if slot == 2 {
        theme::ROUTE_TWINS
    } else {
        ColorToken::Primary
    };
    ui! {
        View (
            visible: ${ slot != 2 || can_revive(&game) },
            shrink: 0,
            width: ${ action_width(&game, slot) },
            justify: JustifyContent::Center,
            align: AlignItems::Center
        ) [
            Surface { skin, accent },
            InteractionFeedback,
        ] {
            View (
                visible: ${ game.focus_index() == slot && game.input_mode() != InputMode::Touch },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Pulse {
                    game: game.clone(),
                    accent,
                    period_ms: 1600,
                },
                IgnoreHitTest,
            ]
            Text (
                style: LABEL,
                width: Dimension::FULL,
                height: 20,
                font_size: ${
                    if safe_area::current().content_width() < 530 {
                        theme::TEXT_CAPTION
                    } else {
                        theme::TEXT_BODY
                    }
                },
                text_color: ${
                    match slot {
                        0 => ColorToken::OnPrimary,
                        1 => ColorToken::OnSurface,
                        _ => theme::ROUTE_TWINS,
                    }
                },
                text: ${
                    match slot {
                        0 => i18n::RESTART.get().to_string(),
                        1 => TITLE_BUTTON.get().to_string(),
                        _ => revive_label(&game, true),
                    }
                },
                capacity: 64
            ) [
                IgnoreHitTest,
            ]
        } on Tap {
            match slot {
                0 => {
                    audio::queue_ui(&game, audio::UI_CONFIRM);
                    game.confirm();
                }
                1 => {
                    audio::queue_ui(&game, audio::UI_MOVE);
                    game.back_to_title();
                }
                _ => game.hotfix_revive(),
            }
        }
    }
}

/// Violet-gold Endless Overtime action button occupying the middle footer slot on
/// Tower Victory (mutually exclusive with Defeat's Hotfix Revive).
#[compose]
fn endless_action(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ can_continue_endless(&game) },
            shrink: 0,
            width: ${ action_width(&game, 2) },
            justify: JustifyContent::Center,
            align: AlignItems::Center
        ) [
            Surface {
                skin: Skin::Secondary,
                accent: theme::TIER[2],
            },
            SurfaceTrim {
                accent_edge: Some(true),
                accent_band: Some(true),
                ..Default::default()
            },
            InteractionFeedback,
        ] {
            Text (
                style: LABEL,
                width: Dimension::FULL,
                height: 20,
                font_size: ${
                    if safe_area::current().content_width() < 530 {
                        theme::TEXT_CAPTION
                    } else {
                        theme::TEXT_BODY
                    }
                },
                text_color: theme::COIN,
                text: ${ endless_continue_label(&game, safe_area::current().content_width() < 530) },
                capacity: 48
            ) [
                IgnoreHitTest,
            ]
        } on Tap {
            audio::queue_ui(&game, audio::UI_CONFIRM);
            game.continue_endless_lap();
        }
    }
}

#[compose]
fn stats(game: model!(Game), profile: bool) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ if short() { 40 } else { 58 } },
            gap: 3,
            shrink: 0,
            align: AlignItems::Stretch
        ) {
            walk ${ 0..4usize } with i by i {
                tile (game.clone(), i, profile)
            }
        }
    }
}

#[compose]
fn tile(game: model!(Game), i: usize, profile: bool) -> Entity {
    ui! {
        Column (
            grow: 1,
            min_width: 0,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::Stat,
                accent: ColorToken::Primary,
            },
        ] {
            Text (
                style: FIGURE,
                font_size: ${
                    if metric(&game, i, profile).1 >= 100_000 || short() {
                        theme::TEXT_BODY
                    } else {
                        theme::TEXT_HEADLINE
                    }
                },
                height: ${
                    Dimension::px(
                        line_box(
                            if metric(&game, i, profile).1 >= 100_000 || short() {
                                theme::TEXT_BODY
                            } else {
                                theme::TEXT_HEADLINE
                            },
                        ),
                    )
                },
                text_color: ${ [theme::COIN, theme::ROUTE_TWINS, theme::METER_SHIELD, ColorToken::Secondary][i] },
                text: ${ format_args!("{}", figure(& game, i, profile, false)) },
                capacity: 16
            )
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ metric(&game, i, profile).0 }
            )
        }
    }
}

fn mini_hero() -> bool {
    short() || (!tall() && safe_area::current().content_width() < 454)
}

#[compose]
fn report(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: ${ tab(&game) == 0 },
            width: Dimension::FULL,
            min_height: 0,
            direction: @width { if tall() { FlexDirection::Column } else { FlexDirection::Row } },
            grow: 1,
            gap: 6,
            align: AlignItems::Center
        ) {
            Column (shrink: 0, gap: 2, align: AlignItems::Center) {
                View (visible: ${ mini_hero() }, width: 68, height: 68, shrink: 0) {
                    portrait (game.clone(), 68, false)
                }
                View (visible: ${ !mini_hero() }, width: 132, height: 132, shrink: 0) {
                    portrait (game.clone(), 132, false)
                }
                mobile_receipt_actions_landscape (game.clone())
            }
            Column (
                grow: 1,
                min_width: 0,
                min_height: 0,
                align: AlignItems::Center,
                width: ${ if tall() { Dimension::FULL } else { Dimension::Auto } },
                height: ${ if tall() { Dimension::Auto } else { Dimension::FULL } },
                justify: JustifyContent::Center,
                row_gap: @width { if short() { 2 } else { 5 } }
            ) {
                Text (
                    visible: ${ detailed() && finished(&game) },
                    style: CAPTION,
                    width: Dimension::FULL,
                    height: 20,
                    text_color: ColorToken::OnSurface,
                    text: ${ report_line(&game) },
                    capacity: 160
                )
                stats (game.clone(), false)
                View (visible: ${ tall() || detailed() }, shrink: 0) {
                    results_build_badges (game.clone())
                }
                Text (
                    visible: ${ detailed() },
                    style: CAPTION,
                    width: Dimension::FULL,
                    height: 20,
                    text: ${ combat_line(&game) },
                    capacity: 160
                )
                Text (
                    visible: ${ finished(&game) },
                    width: Dimension::FULL,
                    height: ${ Dimension::px(line_box(if short() { theme::TEXT_CAPTION } else { theme::TEXT_BODY })) },
                    style: LABEL,
                    font_size: ${ if short() { theme::TEXT_CAPTION } else { theme::TEXT_BODY } },
                    text_color: ${ game.summary().map(|s| ending_meta(s.ending).3).unwrap_or(theme::COIN) },
                    text: ${ ending_copy(&game).0 }
                )
                Text (
                    style: BODY,
                    width: Dimension::FULL,
                    height: ${
                        if short() {
                            46
                        } else if tall() {
                            48
                        } else if game.results_rumor().is_some() {
                            40
                        } else {
                            54
                        }
                    },
                    text: ${ if finished(&game) { ending_copy(&game).1 } else { RETIRED } },
                    capacity: 256
                )
                mobile_portrait_receipt_row (game.clone())
                // Contextual Office Rumor: 2-line wrap on tall portrait (34px), 1 line on
                // roomy landscape (!short() && !tall()), hidden on short() (320x240 / 400x225).
                Text (
                    visible: ${ !short() && game.results_rumor().is_some() },
                    style: BODY,
                    width: Dimension::FULL,
                    height: ${ if tall() { 34 } else { 20 } },
                    text_color: theme::COIN,
                    text: ${ results_rumor_phrase(&game) },
                    capacity: 192
                )
            }
        }
    }
}

/// Landscape/short mobile Copy Receipt + Receipt PNG controls directly beneath the left portrait.
#[compose]
fn mobile_receipt_actions_landscape(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ !tall() },
            gap: 2,
            align: AlignItems::Center,
            shrink: 0
        ) {
            // Roomy landscape (`!mini_hero()`, e.g. 640x294, 844x390, 960x640): side-by-side row
            // keeps left column height locked at 132 + 2 + 24 = 158px (fits 640x294 cleanly!).
            Row (
                visible: ${ !mini_hero() },
                gap: 4,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) {
                View (
                    height: Dimension::px(24),
                    padding: Padding::hv_px(8, 0),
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
                        style: CAPTION,
                        height: Dimension::px(18),
                        text_color: ${ copy_receipt_button_color(&game) },
                        text: ${ copy_receipt_button_text(&game, true) },
                        capacity: 24
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap { game.request_copy_receipt(); }
                View (
                    height: Dimension::px(24),
                    padding: Padding::hv_px(8, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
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
                        style: CAPTION,
                        height: Dimension::px(18),
                        text_color: ${ receipt_png_button_color(&game) },
                        text: ${ receipt_png_button_text(&game) },
                        capacity: 24
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap {
                    audio::queue_ui(&game, audio::UI_CONFIRM);
                    game.export_receipt_png();
                }
            }
            // Ultra-compact landscape (`mini_hero()`, e.g. 400x225 / 320x240): slim stacked pair
            // under the 68x68 portrait (68 + 2 + 18 + 2 + 18 = 108px).
            Column (
                visible: ${ mini_hero() },
                gap: 2,
                align: AlignItems::Center
            ) {
                View (
                    width: Dimension::px(94),
                    height: Dimension::px(18),
                    padding: Padding::hv_px(4, 0),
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
                        style: CAPTION,
                        height: Dimension::px(16),
                        text_color: ${ copy_receipt_button_color(&game) },
                        text: ${ copy_receipt_button_text(&game, true) },
                        capacity: 24
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap { game.request_copy_receipt(); }
                View (
                    width: Dimension::px(94),
                    height: Dimension::px(18),
                    padding: Padding::hv_px(4, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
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
                        style: CAPTION,
                        height: Dimension::px(16),
                        text_color: ${ receipt_png_button_color(&game) },
                        text: ${ receipt_png_button_text(&game) },
                        capacity: 24
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap {
                    audio::queue_ui(&game, audio::UI_CONFIRM);
                    game.export_receipt_png();
                }
            }
        }
    }
}

/// Portrait mobile (`tall()`) Copy Receipt + Receipt PNG + Unpin action row.
#[compose]
fn mobile_portrait_receipt_row(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: ${ tall() },
            gap: 6,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
        ) {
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
                    height: Dimension::px(18),
                    text_color: ${ copy_receipt_button_color(&game) },
                    text: ${ copy_receipt_button_text(&game, true) },
                    capacity: 24
                ) [
                    IgnoreHitTest,
                ]
            } on Tap { game.request_copy_receipt(); }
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
                SurfaceTrim {
                    accent_edge: Some(true),
                    ..Default::default()
                },
                InteractionFeedback,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(18),
                    text_color: ${ receipt_png_button_color(&game) },
                    text: ${ receipt_png_button_text(&game) },
                    capacity: 24
                ) [
                    IgnoreHitTest,
                ]
            } on Tap {
                audio::queue_ui(&game, audio::UI_CONFIRM);
                game.export_receipt_png();
            }
            View (
                visible: ${ game.pinned_seed().is_some() },
                height: Dimension::px(26),
                padding: Padding::hv_px(10, 0),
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
                    style: CAPTION,
                    height: Dimension::px(18),
                    text_color: theme::COIN,
                    text: ${ i18n::SEED_CLEAR }
                ) [
                    IgnoreHitTest,
                ]
            } on Tap { game.clear_pinned_seed(); }
        }
    }
}

fn opens(game: &GameHandle) -> String {
    let unlocks = game.unlocks();
    if unlocks.total == 0 {
        return EMPTY.get().to_string();
    }
    let mut names = format!("{}  ", i18n::UNLOCKED.get());
    for (i, u) in unlocks.shown.into_iter().flatten().enumerate() {
        if i > 0 {
            names.push_str(" · ");
        }
        names.push_str(unlock_phrase(Some(u)).get());
    }
    if unlocks.total > UNLOCKS_SHOWN as u16 {
        names.push_str(&format!("  +{}", unlocks.total - UNLOCKS_SHOWN as u16));
    }
    names
}

fn ending_type(game: &GameHandle) -> String {
    let Some(s) = game.summary().filter(|_| finished(game)) else {
        return String::new();
    };
    let tag = ending_meta(s.ending).0.get();
    if s.new_ending {
        format!("{tag}  ·  {}", i18n::ENDING_NEW.get())
    } else {
        tag.to_string()
    }
}

#[compose]
fn records(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ tab(&game) == 2 },
            grow: 1,
            min_height: 0,
            width: Dimension::FULL,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            row_gap: @width { if short() { 2 } else { 8 } }
        ) {
            stats (game.clone(), true)
            Text (
                style: CAPTION,
                height: 18,
                text_color: theme::COIN,
                text: ${ ending_type(&game) },
                capacity: 128
            )
            Text (
                style: BODY,
                width: Dimension::FULL,
                height: 42,
                text_color: ColorToken::OnSurface,
                text: ${ opens(&game) },
                capacity: 320
            )
            Column (
                visible: ${ tall() && detailed() },
                width: Dimension::FULL,
                padding: Padding::px(6),
                gap: 2,
                align: AlignItems::Stretch
            ) [
                Surface {
                    skin: Skin::Well,
                    accent: theme::COIN,
                },
            ] {
                Text (
                    style: LABEL,
                    height: 20,
                    text: ${ i18n::ENDING_SEALS },
                    text_color: theme::COIN
                )
                walk ${ 0..EndingId::COUNT } with i by i {
                    seal (game.clone(), i)
                }
            }
        }
    }
}

#[compose]
fn seal(game: model!(Game), i: usize) -> Entity {
    let ending = EndingId::ALL[i];
    ui! {
        Row (height: 20, gap: 8, align: AlignItems::Center) {
            Text (
                style: CAPTION,
                width: 32,
                height: 18,
                text_color: theme::COIN,
                text: ${ format_args!("{:02}", i + 1) },
                capacity: 4
            )
            Text (
                style: CAPTION,
                grow: 1,
                height: 18,
                text_color: ${
                    if unlocked(&game, ending) {
                        ending_meta(ending).3
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ if unlocked(&game, ending) { ending_meta(ending).1 } else { i18n::ENDING_LOCKED } }
            )
            View (width: 32)
        }
    }
}

fn unlocked(game: &GameHandle, ending: EndingId) -> bool {
    let _ = game.summary();
    game.read(|g| g.sim.meta.has_ending(ending))
}

#[compose]
fn equipment(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ tab(&game) == 1 },
            grow: 1,
            min_height: 0,
            width: Dimension::FULL,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            row_gap: @width { if short() { 2 } else { 6 } }
        ) {
            Column (
                visible: ${ tall() && detailed() },
                gap: 4,
                align: AlignItems::Center,
                shrink: 0
            ) {
                portrait (game.clone(), 132, false)
                Text (style: CAPTION, height: 18, text: ${ hero_name(&game) })
            }
            Text (
                visible: ${ tall() },
                style: LABEL,
                height: 22,
                text_color: theme::COIN,
                text: ${ format_args!("{}   {}/6", i18n::RING_CIRCUIT.get(), results_ring_count(& game)) },
                capacity: 48
            )
            Row (gap: 3, justify: JustifyContent::Center, align: AlignItems::Center, shrink: 0) {
                walk ${ cell_range(0, WEAPON_SLOTS) } with slot by slot {
                    gear_cell (game.clone(), slot)
                }
            }
            Text (
                visible: ${ tall() },
                style: LABEL,
                height: 22,
                text_color: theme::COIN,
                text: ${ items_label(&game) },
                capacity: 48
            )
            Row (gap: 3, justify: JustifyContent::Center, align: AlignItems::Center, shrink: 0) {
                page_button (game.clone(), false)
                walk ${ cell_range(WEAPON_SLOTS, COMPACT_ITEM_CELLS) } with slot by slot {
                    gear_cell (game.clone(), slot)
                }
                page_button (game.clone(), true)
            }
            Column (
                width: Dimension::FULL,
                height: ${ if short() { 54 } else { 72 } },
                padding: Padding::px(3),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                Row (width: Dimension::FULL, height: 16, align: AlignItems::Center, gap: 2) {
                    Text (
                        style: CAPTION,
                        width: 42,
                        height: 16,
                        shrink: 0,
                        text: ${ format_args!("{}/{}", page(& game) + 1, last(& game) + 1) },
                        capacity: 16
                    )
                    Text (
                        style: CAPTION,
                        grow: 1,
                        min_width: 0,
                        height: 16,
                        text_color: theme::COIN,
                        text: ${ if focused_name(&game) == HOVER_HINT { HINT } else { focused_name(&game) } }
                    )
                    Text (
                        style: CAPTION,
                        width: 42,
                        height: 16,
                        shrink: 0,
                        text_color: theme::COIN,
                        text: ${ focused_tier(&game) },
                        capacity: 8
                    )
                }
                Text (
                    style: BODY,
                    width: Dimension::FULL,
                    height: ${ if short() { 30 } else { 46 } },
                    text: ${ focused_desc(&game) },
                    capacity: 320
                )
            }
        }
    }
}

fn focused_tier(game: &GameHandle) -> String {
    let _ = game.revision();
    let tier = card_focus().map_or(0, |slot| results_tier(game, usize::from(slot)));
    if tier > 0 {
        format!("T{tier}")
    } else {
        String::new()
    }
}

fn big_cells() -> bool {
    detailed() && safe_area::current().content_width() >= 384
}

#[compose]
fn gear_cell(game: model!(Game), slot: usize) -> Entity {
    ui! {
        cell_at (
            game.clone(),
            slot,
            ${ if short() { 24 } else if big_cells() { WIDE_CELL } else { 34 } }
        )
    }
}

#[compose]
fn page_button(game: model!(Game), next: bool) -> Entity {
    ui! {
        View (
            visible: ${ last(&game) > 0 },
            width: 30,
            height: ${ if short() { 24 } else if big_cells() { WIDE_CELL } else { 34 } },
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
                height: 18,
                text_color: ${
                    if (next && page(&game) < last(&game)) || (!next && page(&game) > 0) {
                        theme::COIN
                    } else {
                        theme::EDGE
                    }
                },
                text: ${ if next { ">" } else { "<" } }
            ) [
                IgnoreHitTest,
            ]
        } on Tap {
            let current = page(&game);
            game.show_results_tab(
                ResultsTab::Gear(
                    if next { current.saturating_add(1) } else { current.saturating_sub(1) },
                ),
            );
        }
    }
}
