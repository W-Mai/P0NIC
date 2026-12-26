//! Career & Records overlay: lifetime stats, Tower best floor, Ending Seals,
//! and the full 18-hero wave progress grid — cleanly off the Title screen so
//! the live 3D showcase stays spacious at all times.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::widgets::{ParagraphStyle, Text, TextAlign, TextOverflow, TextVerticalAlign};
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::audio;
use crate::data::CharacterId;
use crate::i18n;
use crate::model::{Game, GameHandle};
use crate::sim::{
    EndingId, HIST_FLAG_DAILY, HIST_FLAG_TAINTED, HIST_FLAG_TOWER, HIST_FLAG_VICTORY, HISTORY_CAP,
    RunHistoryEntry, daily_challenge_spec, daily_day_code,
};
use crate::theme;
use crate::ui::pixel_bar::PixelBar;
use crate::ui::surface::{Backdrop, Skin, Surface, SurfaceTrim};
use crate::ui::widgets::{
    CAPTION, CAPTION_START, FIGURE, LABEL, PROMPT_BACK, TITLE, gap, is_compact, line_box, pad,
    pick, prompt_cap, ratio,
};

const FINAL_WAVE: i32 = 20;
const WIDE_PER_ROW: usize = 6;
const COMPACT_PER_PAGE: usize = 6;

const TILE_NAME: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const TILE_SUB: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurfaceVariant,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const SEAL_TITLE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_BODY),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

/// Human-readable label for the highest Tower floor reached (`1F..5F`, `404`, `B2`).
pub fn tower_floor_badge(floor: u8) -> &'static str {
    match floor {
        0 => "--",
        1 => "1F",
        2 => "2F",
        3 => "3F",
        4 => "4F",
        5 => "5F",
        6 => "404",
        _ => "B2",
    }
}

/// Dedicated Career & Records overlay opened from the Title screen (`R` or button).
#[compose]
pub fn records(game: model!(Game)) -> Entity {
    let primary = ColorToken::Primary;
    let secondary = ColorToken::Secondary;
    let tertiary = ColorToken::Tertiary;
    let end_takeover = EndingId::HostileTakeover;
    let end_drop_db = EndingId::DropDbEscape;
    let end_void = EndingId::InfiniteLap;
    let lbl_takeover = i18n::ENDING_TAKEOVER;
    let lbl_drop_db = i18n::ENDING_DROP_DB;
    let lbl_void = i18n::ENDING_VOID_LOOP;
    let tab_heroes = i18n::RECORDS_TAB_HEROES;
    let tab_history = i18n::RECORDS_TAB_HISTORY;
    ui! {
        View (width: Dimension::FULL, height: Dimension::FULL) {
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
            ]
            Column (
                position: Position::Absolute,
                top: ${ crate::ui::safe_area::current().top },
                left: ${ crate::ui::safe_area::current().left },
                width: ${ crate::ui::safe_area::current().width() },
                height: ${ crate::ui::safe_area::current().height() },
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                padding: @width {
                    if is_compact(width) && crate::ui::safe_area::current().content_height() < 250 {
                        Padding::px(2)
                    } else {
                        pad(width, 6, 20)
                    }
                },
                container: true
            ) {
                Column (
                    width: Dimension::FULL,
                    max_width: Dimension::px(940),
                    padding: @width {
                        if is_compact(width) && crate::ui::safe_area::current().content_height() < 250 {
                            Padding::px(4)
                        } else {
                            pad(width, 8, 18)
                        }
                    },
                    row_gap: @width {
                        if is_compact(width) && crate::ui::safe_area::current().content_height() < 250 {
                            Dimension::px(3)
                        } else {
                            gap(width, 6, 12)
                        }
                    },
                    column_gap: @width { gap(width, 6, 12) },
                    align: AlignItems::Stretch,
                    container: true
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: ColorToken::Primary,
                    },
                ] {
                    // Header row: Title + Back button.
                    Row (
                        width: Dimension::FULL,
                        align: AlignItems::Center,
                        justify: JustifyContent::SpaceBetween
                    ) {
                        Text (
                            style: TITLE,
                            font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                            height: @width { Dimension::px(line_box(pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE))) },
                            text: ${ i18n::CAREER_RECORDS }
                        )
                        View (
                            height: ${ Dimension::px(if is_tiny_landscape_records() { 20 } else { 28 }) },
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
                            Text (
                                style: LABEL,
                                font_size: theme::TEXT_CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: ${ i18n::BACK }
                            )
                            prompt_cap (game.clone(), PROMPT_BACK)
                        } on Tap {
                            audio::queue_ui(&game, audio::UI_MOVE);
                            game.meta_ui()
                                .update(|s| {
                                    s.open = false;
                                    s.records = false;
                                });
                        }
                    }

                    // Section 1: Lifetime telemetry strip (shows Tower Best & Tainted on desktop + tall portrait).
                    Row (
                        width: Dimension::FULL,
                        row_gap: @width { gap(width, 4, 8) },
                        column_gap: @width { gap(width, 4, 8) },
                        align: AlignItems::Stretch
                    ) {
                        stat_box (
                            ${
                                let _ = game.revision();
                                format!("{}", game.read(| g | g.save.runs().max(g.sim.meta.runs)))
                            },
                            ${ i18n::RUNS },
                            primary
                        )
                        stat_box (
                            ${
                                let _ = game.revision();
                                format!("{}", game.read(| g | g.save.victories().max(g.sim.meta.wins)))
                            },
                            ${ i18n::VICTORY },
                            secondary
                        )
                        stat_box (
                            ${
                                let _ = game.revision();
                                format!("{}", game.read(| g | g.save.total_kills()))
                            },
                            ${ i18n::TOTAL_KILLS },
                            primary
                        )
                        View (
                            grow: 1,
                            visible: @width { !is_compact(width) }
                        ) {
                            stat_box (
                                ${
                                    let _ = game.revision();
                                    tower_floor_badge(game.read(|g| g.sim.meta.tower_best_floor)).to_string()
                                },
                                ${ i18n::TOWER_BEST },
                                secondary
                            )
                        }
                        View (
                            grow: 1,
                            visible: @width { !is_compact(width) }
                        ) {
                            stat_box (
                                ${
                                    let _ = game.revision();
                                    format!("{}/{}", game.read(| g | g.sim.meta.tainted_count()), CharacterId::COUNT)
                                },
                                ${ i18n::TAINTED_AWAKENED },
                                tertiary
                            )
                        }
                    }

                    // Portrait Row 2: Tower Best + Tainted Awakened summary strip.
                    Row (
                        visible: ${ crate::ui::widgets::is_portrait() },
                        width: Dimension::FULL,
                        gap: theme::GAP_XS,
                        align: AlignItems::Stretch
                    ) {
                        stat_box (
                            ${
                                let _ = game.revision();
                                tower_floor_badge(game.read(|g| g.sim.meta.tower_best_floor)).to_string()
                            },
                            ${ i18n::TOWER_BEST },
                            secondary
                        )
                        stat_box (
                            ${
                                let _ = game.revision();
                                format!("{}/{}", game.read(| g | g.sim.meta.tainted_count()), CharacterId::COUNT)
                            },
                            ${ i18n::TAINTED_AWAKENED },
                            tertiary
                        )
                    }

                    // Section 1b: v16 Endless Overtime, KPI Heat & Peak DPS high-water marks.
                    endless_records_strip (game.clone())

                    // Section 2: 3 Signature Ending Seals + Today's Daily Tower Status (wide desktop & portrait mobile!).
                    Column (
                        visible: @width { !is_compact(width) || crate::ui::widgets::is_portrait() },
                        width: Dimension::FULL,
                        row_gap: @width { gap(width, 4, 6) },
                        column_gap: 6,
                        align: AlignItems::Stretch
                    ) {
                        Row (
                            width: Dimension::FULL,
                            align: AlignItems::Center,
                            justify: JustifyContent::SpaceBetween,
                            gap: 4
                        ) {
                            Text (
                                style: CAPTION_START,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text: ${ i18n::ENDING_SEALS }
                            )
                            Text (
                                style: CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ColorToken::Tertiary,
                                text: ${ daily_status_line(&game) },
                                capacity: 64
                            )
                        }
                        Row (
                            width: Dimension::FULL,
                            row_gap: @width { gap(width, 4, theme::GAP_SM) },
                            column_gap: @width { gap(width, 4, theme::GAP_SM) },
                            align: AlignItems::Stretch
                        ) {
                            ending_seal (game.clone(), end_takeover, lbl_takeover, primary)
                            ending_seal (game.clone(), end_drop_db, lbl_drop_db, secondary)
                            ending_seal (game.clone(), end_void, lbl_void, tertiary)
                        }
                    }

                    // Section 3: Switchable 18-Hero Dossier Grid / Recent 10 Runs Log.
                    Column (
                        width: Dimension::FULL,
                        row_gap: @width { gap(width, 4, 6) },
                        column_gap: @width { gap(width, 4, 6) },
                        align: AlignItems::Stretch
                    ) {
                        Row (
                            width: Dimension::FULL,
                            align: AlignItems::Center,
                            justify: JustifyContent::SpaceBetween
                        ) {
                            Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                                records_tab_chip (game.clone(), 0, tab_heroes)
                                records_tab_chip (game.clone(), 1, tab_history)
                            }
                            // Compact pager for 3 pages of 6 heroes.
                            Row (
                                visible: @width { is_compact(width) && game.meta_ui().get().records_tab == 0 },
                                gap: theme::GAP_XS,
                                align: AlignItems::Center
                            ) {
                                pager_btn (game.clone(), "<", -1)
                                Text (
                                    style: CAPTION,
                                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                    text: ${ format_args!("{}/3", game.meta_ui().get().page_compact + 1) },
                                    capacity: 8
                                )
                                pager_btn (game.clone(), ">", 1)
                            }
                        }

                        // Tab 0 — Wide desktop: all 18 heroes in 3 clean rows of 6.
                        Column (
                            visible: @width { !is_compact(width) && game.meta_ui().get().records_tab == 0 },
                            width: Dimension::FULL,
                            row_gap: 6,
                            column_gap: 6,
                            align: AlignItems::Stretch
                        ) {
                            walk ${ CharacterId::ALL.chunks(WIDE_PER_ROW).enumerate() } with row by row.0 {
                                Row (width: Dimension::FULL, gap: theme::GAP_SM) {
                                    walk ${ row.1.iter() } with character by character {
                                        hero_record_tile (game.clone(), *character)
                                    }
                                }
                            }
                        }

                        // Tab 0 — Compact viewport: 2 rows of 3 for the active page.
                        Column (
                            visible: @width { is_compact(width) && game.meta_ui().get().records_tab == 0 },
                            width: Dimension::FULL,
                            row_gap: 4,
                            column_gap: 4,
                            align: AlignItems::Stretch
                        ) {
                            walk ${ 0..2usize } with r by r {
                                Row (width: Dimension::FULL, gap: theme::GAP_XS) {
                                    walk ${ 0..3usize } with c by c {
                                        compact_hero_slot (game.clone(), r * 3 + c)
                                    }
                                }
                            }
                        }

                        // Tab 1 — Recent 10 Runs career log (2 columns × 5 rows on wide, 5 rows compact).
                        Column (
                            visible: ${ game.meta_ui().get().records_tab == 1 },
                            width: Dimension::FULL,
                            row_gap: @width { gap(width, 3, 5) },
                            column_gap: @width { gap(width, 3, 5) },
                            align: AlignItems::Stretch
                        ) {
                            View (
                                visible: ${ history_count(&game) == 0 },
                                width: Dimension::FULL,
                                padding: (Dimension::px(12), Dimension::px(18)),
                                align: AlignItems::Center,
                                justify: JustifyContent::Center
                            ) [
                                Surface {
                                    skin: Skin::Well,
                                    accent: ColorToken::Primary,
                                },
                            ] {
                                Text (
                                    style: CAPTION,
                                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                    text: ${ i18n::RECORDS_HISTORY_EMPTY }
                                )
                            }
                            Column (
                                visible: ${ history_count(&game) > 0 },
                                width: Dimension::FULL,
                                align: AlignItems::Stretch
                            ) {
                                Column (
                                    visible: @width { !is_compact(width) },
                                    width: Dimension::FULL,
                                    row_gap: 5,
                                    column_gap: 5,
                                    align: AlignItems::Stretch
                                ) {
                                    walk ${ 0..5usize } with r by r {
                                        Row (
                                            width: Dimension::FULL,
                                            gap: theme::GAP_SM,
                                            align: AlignItems::Stretch
                                        ) {
                                            history_run_card (game.clone(), r * 2)
                                            history_run_card (game.clone(), r * 2 + 1)
                                        }
                                    }
                                }
                                Scroll (
                                    visible: @width { is_compact(width) },
                                    width: Dimension::FULL,
                                    height: ${
                                        let h = crate::ui::safe_area::current().content_height();
                                        Dimension::px(
                                            (h - if crate::ui::widgets::is_portrait() { 340 } else { 196 }).clamp(72, 420),
                                        )
                                    },
                                    clip_children: true
                                ) {
                                    Column (
                                        width: Dimension::FULL,
                                        height: Dimension::Content,
                                        row_gap: 4,
                                        column_gap: 4,
                                        align: AlignItems::Stretch,
                                        shrink: 0
                                    ) {
                                        walk ${ 0..HISTORY_CAP } with idx by idx {
                                            history_run_card (game.clone(), idx)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn format_endless_lap(game: &GameHandle) -> String {
    let _ = game.revision();
    let lap = game.read(|g| g.sim.meta.best_endless_lap);
    if lap == 0 {
        String::from("--")
    } else {
        format!("Lap {lap}")
    }
}

fn format_endless_floors(game: &GameHandle) -> String {
    let _ = game.revision();
    format!("{}", game.read(|g| g.sim.meta.best_endless_floor))
}

fn format_peak_heat(game: &GameHandle) -> String {
    let _ = game.revision();
    format!("{}/14", game.read(|g| g.sim.meta.best_protocol_heat))
}

fn format_peak_dps(game: &GameHandle) -> String {
    let _ = game.revision();
    let dps = game.read(|g| g.sim.meta.best_peak_dps);
    if dps == 0 {
        String::from("--")
    } else {
        crate::ui::circuit::format_compact_damage(u64::from(dps))
    }
}

fn endless_compact_summary(game: &GameHandle) -> String {
    format!(
        "{} {} · {} {} · {} {} · {} {}",
        i18n::RECORDS_BEST_LAP.get(),
        format_endless_lap(game),
        i18n::RECORDS_ENDLESS_FLOORS.get(),
        format_endless_floors(game),
        i18n::RECORDS_PEAK_HEAT.get(),
        format_peak_heat(game),
        i18n::RECORDS_PEAK_DPS.get(),
        format_peak_dps(game),
    )
}

fn is_tiny_landscape_records() -> bool {
    let safe = crate::ui::safe_area::current();
    !safe.portrait() && safe.content_height() < 250
}

/// MetaState v16 Endgame Records strip (Best Endless Lap, Endless Floors, Peak KPI Heat, Peak DPS).
#[compose]
fn endless_records_strip(game: model!(Game)) -> Entity {
    let violet = theme::TIER[2];
    let cyan = ColorToken::Tertiary;
    let crimson = theme::METER_DEBT;
    let gold = theme::COIN;
    ui! {
        Column (
            width: Dimension::FULL,
            row_gap: 4,
            column_gap: 4,
            align: AlignItems::Stretch
        ) {
            Text (
                visible: @width { !is_compact(width) || crate::ui::widgets::is_portrait() },
                style: CAPTION_START,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: theme::COIN,
                text: ${ i18n::RECORDS_ENDLESS_SECTION }
            )
            // Desktop & roomy landscape (`!portrait && h >= 250`): 4-column single row.
            Row (
                visible: ${ !crate::ui::widgets::is_portrait() && !is_tiny_landscape_records() },
                width: Dimension::FULL,
                row_gap: @width { gap(width, 4, 8) },
                column_gap: @width { gap(width, 4, 8) },
                align: AlignItems::Stretch
            ) {
                endless_stat_tile (
                    ${ format_endless_lap(&game) },
                    ${ i18n::RECORDS_BEST_LAP },
                    violet
                )
                endless_stat_tile (
                    ${ format_endless_floors(&game) },
                    ${ i18n::RECORDS_ENDLESS_FLOORS },
                    cyan
                )
                endless_stat_tile (
                    ${ format_peak_heat(&game) },
                    ${ i18n::RECORDS_PEAK_HEAT },
                    crimson
                )
                endless_stat_tile (${ format_peak_dps(&game) }, ${ i18n::RECORDS_PEAK_DPS }, gold)
            }
            // Portrait phone (`390x844`): clean 2x2 grid so captions never clip horizontally.
            Column (
                visible: ${ crate::ui::widgets::is_portrait() },
                width: Dimension::FULL,
                row_gap: 4,
                column_gap: 4,
                align: AlignItems::Stretch
            ) {
                Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Stretch) {
                    endless_stat_tile (
                        ${ format_endless_lap(&game) },
                        ${ i18n::RECORDS_BEST_LAP },
                        violet
                    )
                    endless_stat_tile (
                        ${ format_endless_floors(&game) },
                        ${ i18n::RECORDS_ENDLESS_FLOORS },
                        cyan
                    )
                }
                Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Stretch) {
                    endless_stat_tile (
                        ${ format_peak_heat(&game) },
                        ${ i18n::RECORDS_PEAK_HEAT },
                        crimson
                    )
                    endless_stat_tile (
                        ${ format_peak_dps(&game) },
                        ${ i18n::RECORDS_PEAK_DPS },
                        gold
                    )
                }
            }
            // Ultra-short landscape (`400x225` / `320x240`): slim single-line summary well.
            View (
                visible: ${ is_tiny_landscape_records() },
                width: Dimension::FULL,
                height: Dimension::px(18),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Well,
                    accent: theme::TIER[2],
                },
                IgnoreHitTest,
            ] {
                Text (
                    style: TILE_SUB,
                    width: Dimension::FULL,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ endless_compact_summary(&game) },
                    capacity: 128
                )
            }
        }
    }
}

#[compose]
fn endless_stat_tile(value: prop!(String), label: prop!(Phrase), accent: ColorToken) -> Entity {
    ui! {
        Column (
            grow: 1,
            min_width: 0,
            padding: @width { if is_compact(width) { Padding::hv_px(4, 3) } else { Padding::hv_px(8, 5) } },
            align: AlignItems::Center,
            row_gap: 1,
            column_gap: 1
        ) [
            Surface {
                skin: Skin::Stat,
                accent,
            },
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
        ] {
            Text (
                style: FIGURE,
                font_size: theme::TEXT_BODY,
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                text_color: accent,
                text: ${ value.get() },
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

#[compose]
fn stat_box(value: prop!(String), label: prop!(Phrase), accent: ColorToken) -> Entity {
    ui! {
        Column (
            grow: 1,
            padding: @width { pad(width, 4, 8) },
            align: AlignItems::Center,
            row_gap: 2,
            column_gap: 2
        ) [
            Surface {
                skin: Skin::Stat,
                accent,
            },
        ] {
            Text (
                style: FIGURE,
                font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                height: @width { Dimension::px(line_box(pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE))) },
                text: ${ value.get() },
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

#[compose]
fn ending_seal(game: model!(Game), ending: EndingId, title: Phrase, accent: ColorToken) -> Entity {
    ui! {
        Row (
            grow: 1,
            min_width: 0,
            padding: @width { if is_compact(width) { Padding::hv_px(6, 5) } else { Padding::hv_px(12, 8) } },
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween,
            row_gap: @width { gap(width, 4, theme::GAP_SM) },
            column_gap: @width { gap(width, 4, theme::GAP_SM) }
        ) [
            Surface {
                skin: Skin::Stat,
                accent,
            },
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
        ] {
            Column (
                grow: 1,
                min_width: 0,
                row_gap: 2,
                column_gap: 2,
                align: AlignItems::FlexStart
            ) {
                Text (
                    style: SEAL_TITLE,
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                    text_color: ${
                        if game.read(|g| g.sim.meta.has_ending(ending)) {
                            ColorToken::OnSurface
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${ title }
                )
                Text (
                    style: TILE_SUB,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if game.read(|g| g.sim.meta.has_ending(ending)) {
                            accent
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${
                        if game.read(|g| g.sim.meta.has_ending(ending)) {
                            i18n::ENDING_CLAIMED
                        } else {
                            crate::rumors::rumor_for_ending(ending).unwrap_or(i18n::ENDING_LOCKED)
                        }
                    }
                )
            }
            View (
                width: Dimension::px(10),
                height: Dimension::px(10),
                bg_color: ${
                    if game.read(|g| g.sim.meta.has_ending(ending)) {
                        accent
                    } else {
                        ColorToken::Outline
                    }
                }
            ) [
                IgnoreHitTest,
            ]
        }
    }
}

fn best_wave_of(game: &GameHandle, character: CharacterId) -> u16 {
    let _ = game.revision();
    let idx = character as usize;
    game.read(|g| {
        let from_save = g.save.best_waves()[idx];
        let from_meta = g.sim.meta.char_best(character);
        from_save.max(from_meta)
    })
}

#[compose]
fn hero_record_tile(game: model!(Game), character: CharacterId) -> Entity {
    ui! {
        Column (
            grow: 1,
            padding: (Dimension::px(8), Dimension::px(6)),
            align: AlignItems::Stretch,
            row_gap: 3,
            column_gap: 3
        ) [
            Surface {
                skin: Skin::Stat,
                accent: ColorToken::Primary,
            },
        ] {
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                gap: 4
            ) {
                Text (
                    grow: 1,
                    style: TILE_NAME,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::phrase(character.def().name) }
                )
                View (
                    visible: ${ game.read(|g| g.sim.meta.has_tainted(character)) },
                    width: Dimension::px(6),
                    height: Dimension::px(6),
                    bg_color: ColorToken::Tertiary
                ) [
                    IgnoreHitTest,
                ]
            }
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                Text (
                    style: TILE_SUB,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("W{}", best_wave_of(& game, character)) },
                    capacity: 8
                )
                Text (
                    style: TILE_SUB,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${
                        let (runs, wins) = game
                            .read(|g| {
                                (g.sim.meta.char_runs(character), g.sim.meta.char_wins(character))
                            });
                        if runs > 0 { format!("{wins}/{runs}") } else { String::from("--") }
                    },
                    capacity: 12
                )
            }
            PixelBar (
                height: Dimension::px(4),
                border_radius: Fixed::ZERO,
                track_color: theme::TRACK,
                fill_color: theme::METER_XP,
                value: ${ ratio(i32::from(best_wave_of(&game, character)), FINAL_WAVE) }
            )
        }
    }
}

#[compose]
fn compact_hero_slot(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Column (
            grow: 1,
            padding: (Dimension::px(5), Dimension::px(4)),
            align: AlignItems::Stretch,
            row_gap: 2,
            column_gap: 2
        ) [
            Surface {
                skin: Skin::Stat,
                accent: ColorToken::Primary,
            },
        ] {
            Text (
                style: TILE_NAME,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${
                    let idx = usize::from(game.meta_ui().get().page_compact) * COMPACT_PER_PAGE + slot;
                    let ch = CharacterId::ALL[idx.min(CharacterId::COUNT - 1)];
                    i18n::phrase(ch.def().name)
                }
            )
            Text (
                style: TILE_SUB,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${
                    let idx = usize::from(game.meta_ui().get().page_compact) * COMPACT_PER_PAGE + slot;
                    let ch = CharacterId::ALL[idx.min(CharacterId::COUNT - 1)];
                    format!("W{}", best_wave_of(& game, ch))
                },
                capacity: 8
            )
            PixelBar (
                height: Dimension::px(3),
                border_radius: Fixed::ZERO,
                track_color: theme::TRACK,
                fill_color: theme::METER_XP,
                value: ${
                    let idx = usize::from(game.meta_ui().get().page_compact) * COMPACT_PER_PAGE + slot;
                    let ch = CharacterId::ALL[idx.min(CharacterId::COUNT - 1)];
                    ratio(i32::from(best_wave_of(&game, ch)), FINAL_WAVE)
                }
            )
        }
    }
}

#[compose]
fn pager_btn(game: model!(Game), label: &'static str, delta: i8) -> Entity {
    ui! {
        View (
            width: Dimension::px(22),
            height: Dimension::px(20),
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
                text: ${ label }
            )
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            game.meta_ui()
                .update(|s| {
                    if delta > 0 {
                        s.page_compact = (s.page_compact + 1).min(2);
                    } else {
                        s.page_compact = s.page_compact.saturating_sub(1);
                    }
                });
        }
    }
}

fn daily_status_line(game: &GameHandle) -> String {
    let _ = game.revision();
    let day = daily_day_code();
    let spec = daily_challenge_spec(day);
    let hero = i18n::phrase(spec.character.def().name).get();
    let (cleared, best) = game.read(|g| {
        (
            g.sim.meta.daily_cleared_on(day),
            g.sim.meta.daily_best_on(day),
        )
    });
    let status = if cleared {
        i18n::DAILY_CLEARED.get()
    } else {
        i18n::DAILY_UNCLAIMED.get()
    };
    let mm = (day / 100) % 100;
    let dd = day % 100;
    if best > 0 {
        format!(
            "{} {:02}/{:02} · {} · {} · {} {}",
            i18n::DAILY_TOWER.get(),
            mm,
            dd,
            hero,
            status,
            i18n::DAILY_SCORE.get(),
            best
        )
    } else {
        format!(
            "{} {:02}/{:02} · {} · {}",
            i18n::DAILY_TOWER.get(),
            mm,
            dd,
            hero,
            status
        )
    }
}

fn history_count(game: &GameHandle) -> usize {
    let _ = game.revision();
    game.read(|g| usize::from(g.sim.meta.history_len).min(HISTORY_CAP))
}

fn history_entry_at(game: &GameHandle, idx: usize) -> Option<RunHistoryEntry> {
    let _ = game.revision();
    game.read(|g| {
        let n = usize::from(g.sim.meta.history_len).min(HISTORY_CAP);
        (idx < n).then(|| g.sim.meta.history[idx])
    })
}

fn history_headline(entry: RunHistoryEntry) -> String {
    let ch = CharacterId::ALL
        .get(usize::from(entry.character))
        .copied()
        .unwrap_or(CharacterId::Allrounder);
    let hero = i18n::phrase(ch.def().name).get();
    let tainted = (entry.mode_flags & HIST_FLAG_TAINTED) != 0;
    let daily = (entry.mode_flags & HIST_FLAG_DAILY) != 0;
    let tower = (entry.mode_flags & HIST_FLAG_TOWER) != 0;
    let reach = if tower {
        tower_floor_badge(entry.reached as u8).to_string()
    } else {
        format!("W{}", entry.reached)
    };
    let mode_tag = if daily {
        i18n::DAILY_HUD_BADGE.get()
    } else if tower {
        i18n::MODE_TOWER.get()
    } else {
        i18n::MODE_CLASSIC.get()
    };
    if tainted {
        format!("[{hero}] · {mode_tag} {reach}")
    } else {
        format!("{hero} · {mode_tag} {reach}")
    }
}

fn history_subline(entry: RunHistoryEntry) -> String {
    format!(
        "{} {} · {} {}",
        i18n::KILLS.get(),
        entry.kills,
        i18n::DAILY_SCORE.get(),
        entry.score
    )
}

#[compose]
fn records_tab_chip(game: model!(Game), tab: u8, label: Phrase) -> Entity {
    ui! {
        Surface (
            skin: ${ if game.meta_ui().get().records_tab == tab { Skin::Secondary } else { Skin::Quiet } },
            accent: ${ if game.meta_ui().get().records_tab == tab { theme::COIN } else { theme::EDGE_SOFT } },
            height: ${
                Dimension::px(
                    if crate::ui::safe_area::current().content_height() >= 340 { 28 } else { 22 },
                )
            },
            padding: Padding::hv_px(10, 0),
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
                    if game.meta_ui().get().records_tab == tab {
                        ColorToken::Primary
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ label }
            ) [
                IgnoreHitTest,
            ]
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            game.meta_ui().update(|s| s.records_tab = tab);
        }
    }
}

#[compose]
fn history_run_card(game: model!(Game), idx: usize) -> Entity {
    ui! {
        Row (
            grow: 1,
            padding: (Dimension::px(10), Dimension::px(5)),
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween,
            gap: theme::GAP_SM
        ) [
            Surface {
                skin: Skin::Stat,
                accent: ColorToken::Primary,
            },
        ] {
            Column (
                visible: ${ history_entry_at(&game, idx).is_some() },
                grow: 1,
                row_gap: 2,
                column_gap: 2,
                align: AlignItems::FlexStart
            ) {
                Text (
                    style: TILE_NAME,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ history_entry_at(&game, idx).map(history_headline).unwrap_or_default() },
                    capacity: 48
                )
                Text (
                    style: TILE_SUB,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ history_entry_at(&game, idx).map(history_subline).unwrap_or_default() },
                    capacity: 40
                )
            }
            Text (
                visible: ${ history_entry_at(&game, idx).is_some() },
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if history_entry_at(&game, idx)
                        .is_some_and(|e| (e.mode_flags & HIST_FLAG_VICTORY) != 0)
                    {
                        ColorToken::Success
                    } else {
                        ColorToken::Error
                    }
                },
                text: ${
                    let flags = history_entry_at(&game, idx).map_or(0, |e| e.mode_flags);
                    if flags & crate::sim::meta::HIST_FLAG_CLOCK_OUT != 0 {
                        Phrase::new("Clocked", "打卡")
                    } else if flags & crate::sim::meta::HIST_FLAG_SURVIVED != 0 {
                        Phrase::new("Survived", "生存")
                    } else if flags & HIST_FLAG_VICTORY != 0 {
                        i18n::VICTORY
                    } else {
                        i18n::DEFEAT
                    }
                },
                shrink: 0
            )
            Text (
                visible: ${ history_entry_at(&game, idx).is_none() },
                grow: 1,
                style: TILE_SUB,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: "--"
            )
        }
    }
}
