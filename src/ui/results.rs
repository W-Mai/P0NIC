//! Results overlay: a scrim, the hero as the run left it — every mutation its
//! items gave it, on a plate of its own — and a panel with the victory /
//! defeat headline, four stat tiles, the character / best-wave and lifetime
//! rows, everything the run collected, and a centred footer with restart
//! (primary, Enter cap inside) and back-to-title.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::InteractionFeedback;
use mirui::ui::widgets::{ParagraphStyle, Text, TextAlign, TextOverflow, TextVerticalAlign};
use mirui_sprite_stack::{Resolution, StackViewport};

use crate::audio;
use crate::i18n;
use crate::input::InputMode;
use crate::model::{Game, GameHandle, ResultsTab, RingSlotKind, Screen};
use crate::receipt_png::ReceiptPngStatus;
use crate::sim::{EndingId, Phase, UNLOCKS_SHOWN, Unlock};
use crate::theme;
use crate::ui::live::Pulse;
use crate::ui::safe_area;
use crate::ui::surface::{Skin, Surface, SurfaceTrim};
use crate::ui::widgets::{
    CAPTION, DIM, FIGURE, LABEL, PROMPT_BACK, PROMPT_CONFIRM, PROMPT_REROLL, TITLE, TechIcon,
    control_height, gap, is_compact, key_cap, line_box, pad, pick, prompt_cap,
    prompt_cap_on_primary,
};
use crate::view::arena::stage::{PortraitPlate, portrait_camera, portrait_stage};
use crate::view::menu::{
    CardEntry, CardSlot, SlotEntryData, card_focus, card_model_fitted, pin_card,
};
use crate::view::models::EntryKind;

mod mobile;
mod review;
use mobile::small_results;
use review::{receipt, review as exercise_page};

// The desktop portrait, margins and panel need almost 960 logical pixels.
// An inset window can fall short even if the outer canvas is large enough.
pub(crate) fn compact() -> bool {
    let safe = safe_area::current();
    safe.content_width() < 960 || safe.content_height() < 680
}

pub(crate) fn last_gear_page(count: usize) -> u16 {
    count
        .saturating_sub(1)
        .div_euclid(COMPACT_ITEM_CELLS)
        .min(u16::MAX as usize) as u16
}

fn finished(game: &GameHandle) -> bool {
    matches!(game.hud().phase, Phase::Victory | Phase::Defeat)
}

fn can_revive(game: &GameHandle) -> bool {
    game.screen() == Screen::Results
        && game.hud().phase == Phase::Defeat
        && game.read(|g| g.sim.can_hotfix_revive())
}

pub(super) fn can_continue_endless(game: &GameHandle) -> bool {
    game.screen() == Screen::Results && game.hud().can_continue_endless
}

pub(super) fn endless_continue_label(game: &GameHandle, short_btn: bool) -> String {
    let _ = game.revision();
    let next_lap = game.read(|g| g.sim.tower.lap).saturating_add(1);
    let prefix = if short_btn {
        i18n::ENDLESS_CONTINUE_SHORT.get()
    } else {
        i18n::ENDLESS_CONTINUE.get()
    };
    format!("{prefix} Lap {next_lap}")
}

pub(super) fn receipt_png_button_text(game: &GameHandle) -> Phrase {
    match game.receipt_png_status() {
        ReceiptPngStatus::Idle => i18n::RECEIPT_PNG,
        ReceiptPngStatus::Saved => i18n::RECEIPT_PNG_SAVED,
        ReceiptPngStatus::Shared => i18n::RECEIPT_PNG_SHARED,
        ReceiptPngStatus::Failed => i18n::RECEIPT_PNG_FAILED,
    }
}

pub(super) fn receipt_png_button_color(game: &GameHandle) -> ColorToken {
    match game.receipt_png_status() {
        ReceiptPngStatus::Idle => theme::COIN,
        ReceiptPngStatus::Saved | ReceiptPngStatus::Shared => ColorToken::Success,
        ReceiptPngStatus::Failed => ColorToken::Error,
    }
}

pub(super) fn archetype_badge_text(game: &GameHandle) -> String {
    let name = i18n::phrase(game.hud().ring_archetype.name());
    format!("{}: {}", i18n::RING_ARCHETYPE_LABEL.get(), name.get())
}

pub(super) fn kpi_protocol_badge_text(game: &GameHandle) -> String {
    let proto = game.hud().kpi_protocol;
    if proto.0 == 0 {
        return String::new();
    }
    let bonus = proto.score_mult_pct().saturating_sub(100);
    let heat = proto.heat_points();
    format!("KPI +{bonus}% · {} {heat}", i18n::KPI_HEAT.get())
}

fn revive_label(game: &GameHandle, small: bool) -> String {
    if !can_revive(game) {
        return String::new();
    }
    let add = game.read(|g| g.sim.revive_cost());
    if add == 0 {
        return if small {
            Phrase::new("Revive +0% (pass)", "复活 +0% 消耗免单")
                .get()
                .to_string()
        } else {
            Phrase::new(
                "Hotfix Revive +0% (use debt pass)",
                "热修复复活 +0% (消耗本波免单)",
            )
            .get()
            .to_string()
        };
    }
    if small {
        return match game.lang() {
            i18n::Lang::En => format!("Revive +{add}% debt"),
            i18n::Lang::Zh => format!("复活 +{add}% 债"),
        };
    }
    format!(
        "{} (+{add}% {})",
        i18n::HOTFIX_REVIVE.get(),
        i18n::TECH_DEBT.get()
    )
}

fn outcome(game: &GameHandle) -> (Phrase, ColorToken) {
    match game.hud().phase {
        Phase::Victory if game.summary().is_some_and(|s| s.clocked_out) => {
            (Phrase::new("Clocked out", "打卡通关"), ColorToken::Success)
        }
        Phase::Victory if !game.hud().tower_active && !game.hud().daily_run => {
            (Phrase::new("Survived", "生存通关"), ColorToken::Success)
        }
        Phase::Victory => (i18n::VICTORY, ColorToken::Success),
        Phase::Defeat => (i18n::DEFEAT, theme::ROUTE_TWINS),
        _ => (
            Phrase::new("Retired", "已放弃"),
            ColorToken::OnSurfaceVariant,
        ),
    }
}

/// Card slots the results screen fills: the weapon slots, then the items.
const WEAPON_SLOTS: usize = 6;
const ITEM_SLOTS: usize = 18;
/// Item cells per row on a desktop viewport, and the rows they fill (9x2 = 18
/// keeps the panel compact vertically so it never collides with top banners).
const ITEM_COLUMNS: i32 = 9;
const ITEM_ROWS: i32 = 2;
/// Compact results page through six items at a time.
const COMPACT_ITEM_CELLS: usize = 6;
/// Cells per row and the cell size at each viewport width.
const WIDE_CELL: i32 = 46;
const WIDE_CELL_GAP: i32 = 5;
/// The portrait's square at each width, and the desktop panel's width.
const WIDE_PORTRAIT: i32 = 300;
const WIDE_PANEL: i32 = 580;

/// Shown in place of a name while no collected cell is focused.
const HOVER_HINT: Phrase = Phrase::new("Hover or tap a cell to read it", "悬停或点击格子查看");
/// An empty caption.
const NOTHING: Phrase = Phrase::new("", "");

const RUMOR_BODY: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(3)
        .with_overflow(TextOverflow::Ellipsis),
};

fn results_rumor_phrase(game: &GameHandle) -> Phrase {
    game.results_rumor()
        .and_then(crate::rumors::rumor_phrase)
        .unwrap_or(NOTHING)
}

fn copy_receipt_button_text(game: &GameHandle, short_btn: bool) -> String {
    let _ = game.clock_ms();
    if game.read(Game::copy_feedback_active) {
        return i18n::COPIED_OK.get().to_string();
    }
    if short_btn {
        i18n::COPY_RECEIPT_SHORT.get().to_string()
    } else {
        i18n::COPY_RECEIPT.get().to_string()
    }
}

fn copy_receipt_button_color(game: &GameHandle) -> ColorToken {
    let _ = game.clock_ms();
    if game.read(Game::copy_feedback_active) {
        ColorToken::Success
    } else {
        theme::COIN
    }
}

fn ending_meta(ending: EndingId) -> (Phrase, Phrase, Phrase, ColorToken) {
    match ending {
        EndingId::DropDbEscape => (
            i18n::ENDING_TAG_SECRET,
            i18n::ENDING_DROPDB_NAME,
            i18n::ENDING_DROPDB_DESC,
            ColorToken::Tertiary,
        ),
        EndingId::HostileTakeover => (
            i18n::ENDING_TAG_TRUE,
            i18n::ENDING_TAKEOVER_NAME,
            i18n::ENDING_TAKEOVER_DESC,
            theme::COIN,
        ),
        EndingId::ZenSlacker => (
            i18n::ENDING_TAG_SPECIAL,
            i18n::ENDING_SLACKER_NAME,
            i18n::ENDING_SLACKER_DESC,
            ColorToken::Secondary,
        ),
        EndingId::OvertimeLegend => (
            i18n::ENDING_TAG_NORMAL,
            i18n::ENDING_CLOCKOUT_NAME,
            i18n::ENDING_CLOCKOUT_DESC,
            ColorToken::Success,
        ),
        EndingId::FinalBossFall => (
            i18n::ENDING_TAG_FALL,
            i18n::ENDING_FALL_NAME,
            i18n::ENDING_FALL_DESC,
            ColorToken::Primary,
        ),
        EndingId::PromotedToCustomer => (
            i18n::ENDING_TAG_DEFEAT,
            i18n::ENDING_CUSTOMER_NAME,
            i18n::ENDING_CUSTOMER_DESC,
            ColorToken::Error,
        ),
        EndingId::InfiniteLap => (
            i18n::ENDING_TAG_LAP,
            i18n::ENDING_LAP_NAME,
            i18n::ENDING_LAP_DESC,
            ColorToken::Secondary,
        ),
        EndingId::AssetForfeiture => (
            i18n::ENDING_TAG_DEBT,
            i18n::ENDING_DEBT_NAME,
            i18n::ENDING_DEBT_DESC,
            ColorToken::Error,
        ),
    }
}

/// A summary field as a whole number, whatever numeric type the simulation uses.
/// Keep the eight existing ending IDs, but tell the right story for the mode.
fn ending_copy(game: &GameHandle) -> (Phrase, Phrase) {
    let Some(s) = game.summary() else {
        return (NOTHING, NOTHING);
    };
    if game.read(|g| g.sim.tower.active) {
        match s.ending {
            EndingId::ZenSlacker => {
                return (
                    Phrase::new("Zen Slacker", "禅系摆烂王"),
                    Phrase::new(
                        "Debt stayed below 30% all the way to 4F. You left before the tea went cold.",
                        "直到打通 4F，技术债都没到 30%。电梯到站，手里的茶还热着。",
                    ),
                );
            }
            EndingId::OvertimeLegend => {
                return (
                    i18n::ENDING_CLOCKOUT_NAME,
                    Phrase::new(
                        "The lift doors close on 4F. Someone else can take the night shift.",
                        "4F 的电梯门缓缓合上。今晚的值班表上没有你的名字。",
                    ),
                );
            }
            _ => {}
        }
    }
    let (_, name, desc, _) = ending_meta(s.ending);
    (name, desc)
}

fn debt_report(game: &GameHandle) -> String {
    let (current, peak) = game.read(|g| {
        (
            g.sim.debt.pct,
            g.sim.debt_history_complete().then(|| g.sim.peak_debt()),
        )
    });
    let label = Phrase::new("Peak", "峰值").get();
    match peak {
        Some(p) => format!("{} {current}%  {label} {p}%", i18n::TECH_DEBT.get()),
        None => format!("{} {current}%  {label} --", i18n::TECH_DEBT.get()),
    }
}

// Keep each number and its caption in the same column. The shortest view
// needs enough width even for the English caption under a five-digit score.
fn metric(game: &GameHandle, i: usize, profile: bool) -> (Phrase, u32) {
    let Some(s) = game.summary() else {
        return (NOTHING, 0);
    };
    if profile {
        return game.read(|g| match i {
            0 if g.sim.tower.active => (
                Phrase::new("Best floor", "最高楼层"),
                u32::from(g.sim.meta.tower_best_floor),
            ),
            0 => (
                Phrase::new("Best wave", "最高波次"),
                u32::from(g.save.best_waves()[s.character as usize]),
            ),
            1 => (i18n::TOTAL_KILLS, g.save.total_kills()),
            2 => (i18n::RUNS, g.save.runs()),
            _ => (Phrase::new("Wins", "胜场"), g.save.victories()),
        });
    }
    match i {
        0 if game.hud().tower_active => (
            Phrase::new("Floor", "楼层"),
            u32::from(game.hud().tower_floor),
        ),
        0 => (i18n::WAVE, s.wave),
        1 => (i18n::KILLS, s.kills),
        2 => (i18n::LEVEL, s.level),
        _ => (
            if safe_area::current().content_width() < 440 {
                Phrase::new("Mats", "材料")
            } else {
                i18n::MATERIALS
            },
            s.materials.max(0) as u32,
        ),
    }
}

// Hidden floors have names (404 and B2), never present their array indices
// or animate through intermediate floor numbers.
enum Figure {
    Count(u32),
    Floor(u8),
}

impl core::fmt::Display for Figure {
    fn fmt(&self, out: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match *self {
            Figure::Count(n) => write!(out, "{n}"),
            Figure::Floor(n) => out.write_str(super::records::tower_floor_badge(n)),
        }
    }
}

fn figure(game: &GameHandle, i: usize, profile: bool, animate: bool) -> Figure {
    let value = metric(game, i, profile).1;
    if i == 0 && game.hud().tower_active {
        return Figure::Floor(value as u8);
    }
    if animate {
        let elapsed = game.clock_ms().saturating_sub(game.screen_ms()).min(600);
        Figure::Count((u64::from(value) * elapsed / 600) as u32)
    } else {
        Figure::Count(value)
    }
}

#[compose]
pub fn results(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            bg_color: DIM,
            container: true
        ) {
            results_content (game.clone())
            exercise_page (game.clone())
        }
    }
}

#[compose]
fn results_content(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ !game.review_open() },
            style: ${ safe_area::inset_style() },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            padding: @width { Padding::px(if compact() { 4 } else { 20 }) },
            container: true
        ) {
            Row (
                visible: ${ !compact() },
                gap: theme::GAP_XL,
                align: AlignItems::Center
            ) {
                Column (
                    width: Dimension::px(WIDE_PORTRAIT),
                    align: AlignItems::Center,
                    row_gap: theme::GAP_SM,
                    column_gap: theme::GAP_SM
                ) {
                    portrait (game.clone(), WIDE_PORTRAIT, true)
                    Text (
                        style: LABEL,
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text: ${ hero_name(&game) }
                    )
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${
                            format_args!(
                                "{} {}", metric(& game, 0, false).0.get(), figure(& game, 0, false, false)
                            )
                        },
                        capacity: 32
                    )
                    award (game.clone())
                    // Pinned seed quick-unpin capsule (desktop results left column).
                    Row (
                        visible: ${ game.pinned_seed().is_some() },
                        gap: 6,
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) {
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: ${
                                format!(
                                    "{} {}", i18n::SEED_PINNED.get(), game.pinned_seed().map(crate
                                    ::sim::seed::format_seed_code).unwrap_or_default()
                                )
                            },
                            capacity: 36
                        )
                        View (
                            height: Dimension::px(22),
                            padding: Padding::hv_px(7, 0),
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
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::COIN,
                                text: ${ i18n::SEED_CLEAR }
                            ) [
                                IgnoreHitTest,
                            ]
                        } on Tap { game.clear_pinned_seed(); }
                    }
                    // Contextual Office Rumor card mounted cleanly under the left 3D portrait
                    // (0px height impact on the right results panel!).
                    Column (
                        visible: ${ game.results_rumor().is_some() },
                        width: Dimension::FULL,
                        padding: (Dimension::px(10), Dimension::px(6)),
                        row_gap: 2,
                        column_gap: 2,
                        align: AlignItems::Center
                    ) [
                        Surface {
                            skin: Skin::Well,
                            accent: theme::COIN,
                        },
                        SurfaceTrim {
                            left_pillar: Some(true),
                            accent_edge: Some(true),
                            ..Default::default()
                        },
                        IgnoreHitTest,
                    ] {
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: ${ i18n::RUMORS_TITLE }
                        )
                        Text (
                            style: RUMOR_BODY,
                            width: Dimension::FULL,
                            height: Dimension::px(42),
                            text: ${ results_rumor_phrase(&game) }
                        )
                    }
                }
                panel (game.clone())
            }
            small_results (game.clone())
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.summary().map(|s| s.victory).unwrap_or(false) }
            ) [
                IgnoreHitTest,
            ] {
                walk ${ 0..24usize } with index by index {
                    confetti_bit (game.clone(), index)
                }
            }
        }
    }
}

/// The results panel: the headline, the stat tiles, the lifetime rows and
/// everything the run collected, over the footer.
#[compose]
fn panel(game: model!(Game)) -> Entity {
    ui! {
        Column (
            grow: 1,
            min_width: 0,
            width: @width { pick(width, Dimension::Auto, Dimension::px(WIDE_PANEL)) },
            padding: @width { pad(width, 6, 16) },
            row_gap: @width { gap(width, 3, 6) },
            column_gap: @width { gap(width, 3, 6) },
            align: AlignItems::Center
        ) [
            Surface {
                skin: Skin::Panel,
                accent: ColorToken::Primary,
            },
        ] {
                receipt(game.clone(),false)
                results_build_badges (game.clone())
                Column (
                    visible: ${ finished(&game) },
                    width: Dimension::FULL,
                    padding: (Dimension::px(14), Dimension::px(8)),
                    align: AlignItems::Center,
                    row_gap: 3,
                    column_gap: 3
                ) [
                    Surface { skin: Skin::Well, accent: ColorToken::Primary },
                    SurfaceTrim {
                        left_pillar: Some(true),
                        ..Default::default()
                    },
                ] {
                    Row (gap: theme::GAP_SM, align: AlignItems::Center, justify: JustifyContent::Center) {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                game.summary()
                                    .map(|s| ending_meta(s.ending).3)
                                    .unwrap_or(ColorToken::Primary)
                            },
                            text: ${
                                game.summary()
                                    .map(|s| ending_meta(s.ending).0)
                                    .unwrap_or(i18n::ENDING_TAG_NORMAL)
                            }
                        )
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_BODY,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ColorToken::OnSurface,
                            text: ${
                                ending_copy(&game).0
                            }
                        )
                        Text (
                            visible: ${ game.summary().map(|s| s.new_ending).unwrap_or(false) },
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: ${ i18n::ENDING_NEW }
                        )
                    }
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${
                            ending_copy(&game).1
                        },
                        capacity: 192
                    )
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${
                            format_args!(
                                "{} {}/{}   ·   {}   ·   {} {}",
                                i18n::ENDINGS_LABEL.get(),
                                game.summary().map(|s| s.endings_unlocked).unwrap_or(0),
                                EndingId::COUNT,
                                debt_report(&game),
                                i18n::SEED_LABEL.get(),
                                crate::sim::seed::format_seed_code(game.hud().seed)
                            )
                        },
                        capacity: 144
                    )
                }
                Row (width: Dimension::FULL, gap: theme::GAP_SM, align: AlignItems::Stretch) {
                    walk ${ 0..4usize } with i by i {
                        stat_tile (game.clone(), i)
                    }
                }
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("{} · {} {} · {} {} · {} {} · {} {}", game.summary().map(|s| i18n::phrase(s.character.def().name)).unwrap_or(i18n::CHARACTER), metric(&game,0,true).0.get(), figure(&game,0,true,false), i18n::TOTAL_KILLS.get(), game.read(|g| g.save.total_kills()), i18n::RUNS, game.read(|g| g.save.runs()), i18n::VICTORY.get(), game.read(|g| g.save.victories())) },
                    capacity: 128
                )
                Row (
                    visible: ${ game.unlocks().total > 0 },
                    gap: theme::GAP_XS,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::Primary,
                        text: ${ i18n::UNLOCKED }
                    )
                    walk ${ 0..3usize } with slot by slot {
                        unlock_name (game.clone(), slot)
                    }
                    Text (
                        visible: ${ game.unlocks().total > UNLOCKS_SHOWN as u16 },
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ format_args!("+{}", game.unlocks().total.saturating_sub(UNLOCKS_SHOWN as u16)) },
                        capacity: 8
                    )
                }
                collected (game.clone())
                endless_continue_banner (game.clone())
                // Dedicated full-width crimson Hotfix Revive row on Defeat while debt < 100%,
                // so the primary Restart / Back-to-Title row below never crowds or wraps.
                View (
                    visible: ${ can_revive(&game) },
                    width: @width { pick(width, Dimension::FULL, Dimension::px(448)) },
                    height: @width { Dimension::px(pick(width, 24, 34)) },
                    padding: (Dimension::px(theme::GAP_MD), Dimension::px(0)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface { skin: Skin::Quiet, accent: ColorToken::Error },
                    SurfaceTrim {
                        accent_edge: Some(true),
                        ..Default::default()
                    },
                    InteractionFeedback,
                ] on Tap { game.hotfix_revive(); } {
                    View (
                        position: Position::Absolute,
                        top: 0,
                        left: 0,
                        width: Dimension::FULL,
                        height: Dimension::FULL,
                        visible: ${ game.focus_index() == 2 && game.input_mode() != InputMode::Touch }
                    ) [
                        Pulse { game: game.clone(), accent: ColorToken::Error, period_ms: 1400 },
                        IgnoreHitTest,
                    ]
                    Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                        Text (
                            style: LABEL,
                            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ColorToken::Error,
                            text: ${ revive_label(&game, false) }, capacity: 96
                        )
                        View (visible: @width { !is_compact(width) }) {
                            prompt_cap (game.clone(), PROMPT_REROLL)
                        }
                    }
                }
                desktop_footer_actions (game.clone())
            }
    }
}

/// Compact 6-Ring Archetype & KPI Heat Protocol summary badges shared across
/// desktop Results, mobile Results, and the Review / Overtime overlay.
#[compose]
pub(super) fn results_build_badges(game: model!(Game)) -> Entity {
    ui! {
        Row (
            gap: 6,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
        ) [
            IgnoreHitTest,
        ] {
            View (
                height: Dimension::px(20),
                padding: Padding::hv_px(8, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Badge,
                    accent: ColorToken::Tertiary,
                },
                SurfaceTrim {
                    accent_edge: Some(true),
                    ..Default::default()
                },
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::Tertiary,
                    text: ${ archetype_badge_text(&game) },
                    capacity: 48
                )
            }
            View (
                visible: ${ game.hud().kpi_protocol.0 != 0 },
                height: Dimension::px(20),
                padding: Padding::hv_px(8, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Badge,
                    accent: theme::METER_DEBT,
                },
                SurfaceTrim {
                    accent_edge: Some(true),
                    ..Default::default()
                },
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ kpi_protocol_badge_text(&game) },
                    capacity: 36
                )
            }
        }
    }
}

/// Prominent violet-gold True Endless Overtime (`Victory Lap++`) action row on desktop Results.
#[compose]
fn endless_continue_banner(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ can_continue_endless(&game) },
            width: @width { pick(width, Dimension::FULL, Dimension::px(448)) },
            height: @width { Dimension::px(pick(width, 24, 34)) },
            padding: Padding::hv_px(theme::GAP_MD, 0),
            align: AlignItems::Center,
            justify: JustifyContent::Center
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
            Pulse {
                game: game.clone(),
                accent: theme::TIER[2],
                period_ms: 1800,
            },
            InteractionFeedback,
        ] {
            Text (
                style: LABEL,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                text_color: theme::COIN,
                text: ${ endless_continue_label(&game, false) },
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

/// Desktop gold-trimmed chamfered Thermal Exit Receipt PNG export button.
#[compose]
fn receipt_png_desktop_btn(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: @width { !is_compact(width) },
            width: Dimension::px(116),
            height: @width { control_height(width) },
            padding: Padding::hv_px(6, 0),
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
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                text_color: ${ receipt_png_button_color(&game) },
                text: ${ receipt_png_button_text(&game) },
                capacity: 32
            ) [
                IgnoreHitTest,
            ]
        } on Tap {
            audio::queue_ui(&game, audio::UI_CONFIRM);
            game.export_receipt_png();
        }
    }
}

/// Desktop footer actions: Restart, Copy Receipt, Receipt PNG, and Back to Title.
#[compose]
fn desktop_footer_actions(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            gap: 5,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) {
            View (
                width: @width { pick(width, 112, 142) },
                height: @width { control_height(width) },
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Primary,
                    accent: ColorToken::Primary,
                },
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Primary,
                    period_ms: 2400,
                },
                InteractionFeedback,
            ] {
                Row (
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    align: AlignItems::Center
                ) {
                    View (width: @width { pick(width, 0, 14) }, height: Dimension::px(1))
                    Text (
                        grow: 1,
                        style: LABEL,
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text_color: ColorToken::OnPrimary,
                        text: ${ i18n::RESTART }
                    )
                    View (
                        width: @width { pick(width, 36, 36) },
                        height: Dimension::px(20),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        shrink: 0,
                        visible: ${ game.input_mode() != InputMode::Gamepad || game.focus_index() == 0 }
                    ) {
                        prompt_cap_on_primary (game.clone(), PROMPT_CONFIRM)
                    }
                }
            } on Tap {
                audio::queue_ui(&game, audio::UI_CONFIRM);
                game.confirm();
            }
            View (
                visible: @width { !is_compact(width) },
                width: Dimension::px(120),
                height: @width { control_height(width) },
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
                Row (
                    gap: theme::GAP_XS,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text_color: ${ copy_receipt_button_color(&game) },
                        text: ${ copy_receipt_button_text(&game, false) },
                        capacity: 32
                    ) [
                        IgnoreHitTest,
                    ]
                    View (
                        visible: ${ game.input_mode() == InputMode::Keyboard && !game.read(Game::copy_feedback_active) },
                        shrink: 0
                    ) {
                        key_cap ("C")
                    }
                }
            } on Tap { game.request_copy_receipt(); }
            receipt_png_desktop_btn (game.clone())
            View (
                width: @width { pick(width, 100, 155) },
                height: @width { control_height(width) },
                padding: Padding::hv_px(6, 0),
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
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    visible: ${ game.focus_index() == 1 && game.input_mode() != InputMode::Touch }
                ) [
                    Pulse {
                        game: game.clone(),
                        accent: ColorToken::Primary,
                        period_ms: 1800,
                    },
                    IgnoreHitTest,
                ]
                Row (
                    gap: 4,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    Text (
                        style: LABEL,
                        shrink: 0,
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text: ${ i18n::TO_TITLE }
                    )
                    View (shrink: 0) {
                        prompt_cap (game.clone(), PROMPT_BACK)
                    }
                }
            } on Tap {
                audio::queue_ui(&game, audio::UI_MOVE);
                game.back_to_title();
            }
        }
    }
}

/// The hero as the run left it: the body and every part its items gave it, in
/// a riveted brushed-steel trophy showcase case lit by Victory gold or Defeat crimson.
#[compose]
fn portrait(game: model!(Game), size: i32, wide: bool) -> Entity {
    let inset = if wide { 8 } else { 3 };
    ui! {
        View (width: Dimension::px(size), height: Dimension::px(size), clip_children: true) [
            PortraitPlate { wide },
        ] {
            Surface (
                skin: Skin::Hero,
                accent: ${
                    if game.summary().map(|s| s.victory).unwrap_or(false) {
                        ColorToken::Primary
                    } else {
                        ColorToken::Error
                    }
                },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                IgnoreHitTest,
            ]
            View (
                position: Position::Absolute,
                top: Dimension::px(inset),
                left: Dimension::px(inset),
                width: Dimension::px(size - inset * 2),
                height: Dimension::px(size - inset * 2)
            ) [
                Surface {
                    skin: Skin::Well,
                    accent: theme::EDGE_SOFT,
                },
                IgnoreHitTest,
            ]
            StackViewport (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                stage: ${ portrait_stage(&game) },
                camera: ${ portrait_camera(&game, size) },
                resolution: Resolution::Native
            ) [
                IgnoreHitTest,
            ]
        }
    }
}

/// Everything the run collected: the weapons it carried, then the items it
/// picked up, one model per cell, in the order they were taken.
#[compose]
fn collected(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            row_gap: Dimension::px(theme::GAP_XS),
            column_gap: Dimension::px(theme::GAP_XS),
            align: AlignItems::Center
        ) {
            Text (
                visible: @width { !is_compact(width) },
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${
                    format_args!(
                        "{} {}/{}", i18n::RING_CIRCUIT.get(), results_ring_count(& game), WEAPON_SLOTS
                    )
                },
                capacity: 32
            )
            Row (
                width: Dimension::FULL,
                gap: Dimension::px(theme::GAP_XS),
                justify: JustifyContent::Center
            ) {
                walk ${ cell_range(0, WEAPON_SLOTS) } with slot by slot {
                    cell_wide (game.clone(), slot)
                }
            }
            Row (
                visible: @width { !is_compact(width) },
                gap: theme::GAP_SM,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ items_label(&game) },
                    capacity: 32
                )
                Row (
                    visible: ${ results_item_pages(&game) > 1 },
                    gap: 4,
                    align: AlignItems::Center
                ) {
                    View (
                        width: Dimension::px(22),
                        height: Dimension::px(20),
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
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::OnSurface,
                            text: "<"
                        ) [
                            IgnoreHitTest,
                        ]
                    } on Tap { game.step_item_page(-1, ITEM_SLOTS); }
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${
                            let pages = results_item_pages(&game);
                            let page = game.item_page().min(pages - 1) + 1;
                            format!("{page}/{pages}")
                        },
                        capacity: 12
                    )
                    View (
                        width: Dimension::px(22),
                        height: Dimension::px(20),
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
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::OnSurface,
                            text: ">"
                        ) [
                            IgnoreHitTest,
                        ]
                    } on Tap { game.step_item_page(1, ITEM_SLOTS); }
                }
            }
            Row (
                visible: @width { !is_compact(width) },
                width: Dimension::px(ITEM_COLUMNS * WIDE_CELL + (ITEM_COLUMNS - 1) * WIDE_CELL_GAP),
                wrap: FlexWrap::Wrap,
                height: Dimension::px(ITEM_ROWS * WIDE_CELL + (ITEM_ROWS - 1) * WIDE_CELL_GAP),
                row_gap: Dimension::px(WIDE_CELL_GAP),
                column_gap: Dimension::px(WIDE_CELL_GAP),
                justify: JustifyContent::Center
            ) {
                walk ${ cell_range(WEAPON_SLOTS, ITEM_SLOTS) } with slot by slot {
                    cell_wide (game.clone(), slot)
                }
            }
            Text (
                visible: @width { !is_compact(width) },
                style: LABEL,
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                text: ${ focused_name(&game) }
            )
            Text (
                visible: @width { !is_compact(width) },
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ focused_desc(&game) },
                capacity: 220
            )
        }
    }
}

/// One collected cell at the desktop size.
#[compose]
fn cell_wide(game: model!(Game), slot: usize) -> Entity {
    ui! {
        cell_at (game.clone(), slot, WIDE_CELL)
    }
}

/// Keep the grid geometry fixed. Hidden results cells receive inventory
/// changes during combat, so changing tiers must only invalidate paint.
/// The model sits between the well and its LEDs.
#[component]
pub(crate) struct ResultsCell {
    game: model!(Game),
    slot: usize,
    pips: bool,
}

#[view(component = ResultsCell, invalidation = Visual, priority = 60)]
pub(crate) fn paint_results_cell(
    cell: component!(),
    game: model!(component.game, watch(revision)),
    theme: res!(Theme),
    paint: paint!(),
) {
    let tier = cell_tier(game, cell.slot);
    if cell.pips {
        let rect = paint.rect();
        if rect.w < Fixed::from_int(WIDE_CELL) || tier == 0 {
            return;
        }
        let transform = paint.transform();
        let color = theme.resolve(theme::tier(tier));
        let is_weapon_ring = cell.slot < WEAPON_SLOTS;
        let tel = if is_weapon_ring {
            game.ring_telemetry[cell.slot]
        } else {
            crate::model::SlotTelemetry::default()
        };
        let is_mvp = is_weapon_ring
            && tel.total > 0
            && crate::ui::circuit::mvp_ring_slot(&game.ring_telemetry) == Some(cell.slot);
        let pip_offset = if is_weapon_ring && tel.total > 0 {
            10
        } else {
            7
        };
        for index in 0..i32::from(tier) {
            crate::ui::surface::fill(
                paint,
                transform,
                Rect::new(
                    rect.x + Fixed::from_int(4 + 6 * index),
                    rect.y + rect.h - Fixed::from_int(pip_offset),
                    Fixed::from_int(4),
                    Fixed::from_int(2),
                ),
                color,
                Fixed::ZERO,
            );
        }
        if is_weapon_ring && tel.total > 0 {
            let bar_w = (rect.w - Fixed::from_int(4)).max(Fixed::ONE);
            let bar_y = rect.y + rect.h - Fixed::from_int(5);
            crate::ui::surface::fill(
                paint,
                transform,
                Rect::new(
                    rect.x + Fixed::from_int(2),
                    bar_y,
                    bar_w,
                    Fixed::from_int(4),
                ),
                Color::rgba(10, 12, 22, 200),
                Fixed::ZERO,
            );
            let fill_w = (bar_w * Fixed::from_ratio(i32::from(tel.share_pct), 100))
                .max(Fixed::from_int(2))
                .min(bar_w);
            let bar_col = theme.resolve(if is_mvp {
                theme::COIN
            } else {
                theme::METER_SHIELD
            });
            crate::ui::surface::fill(
                paint,
                transform,
                Rect::new(
                    rect.x + Fixed::from_int(2),
                    bar_y,
                    fill_w,
                    Fixed::from_int(4),
                ),
                bar_col,
                Fixed::ZERO,
            );
            if is_mvp {
                let gold = theme.resolve(theme::COIN);
                let px1 = Fixed::ONE;
                // Crisp 1px gold MVP rim around the highest-damage weapon slot.
                crate::ui::surface::fill(
                    paint,
                    transform,
                    Rect::new(rect.x, rect.y, rect.w, px1),
                    gold,
                    Fixed::ZERO,
                );
                crate::ui::surface::fill(
                    paint,
                    transform,
                    Rect::new(rect.x, rect.y + rect.h - px1, rect.w, px1),
                    gold,
                    Fixed::ZERO,
                );
                crate::ui::surface::fill(
                    paint,
                    transform,
                    Rect::new(rect.x, rect.y, px1, rect.h),
                    gold,
                    Fixed::ZERO,
                );
                crate::ui::surface::fill(
                    paint,
                    transform,
                    Rect::new(rect.x + rect.w - px1, rect.y, px1, rect.h),
                    gold,
                    Fixed::ZERO,
                );
            }
        }
    } else {
        let well = if tier == 0 {
            Surface {
                skin: Skin::CardMuted,
                accent: theme::EDGE_SOFT,
            }
        } else {
            Surface {
                skin: Skin::Slot,
                accent: theme::tier(tier),
            }
        };
        crate::ui::surface::paint_skin(&well, &theme, paint);
    }
}

/// A single resizable model per cell, with a tap to pin its description.
#[compose]
fn cell_at(game: model!(Game), slot: usize, size: prop!(i32)) -> Entity {
    ui! {
        View (width: ${ size.get() }, height: ${ size.get() }) [
            CardSlot {
                slot: slot as u8,
                live: results_live,
            },
            CardEntry {
                slot: slot as u8,
                resolve: results_slot,
            },
        ] {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                ResultsCell {
                    game: game.clone(),
                    slot,
                    pips: false,
                },
                IgnoreHitTest,
            ]
            card_model_fitted (
                game.clone(),
                slot as u8,
                Some(results_slot),
                ${ [size.get(), 0, 0] }
            )
            View (
                visible: ${ slot < WEAPON_SLOTS },
                position: Position::Absolute,
                top: ${ (size.get() - (size.get() * 65 / 100)).max(2) / 2 },
                left: ${ (size.get() - (size.get() * 65 / 100)).max(2) / 2 },
                width: ${ (size.get() * 65 / 100).max(12) },
                height: ${ (size.get() * 65 / 100).max(12) }
            ) [
                TechIcon {
                    game: game.clone(),
                    slot,
                    resolve: results_ring_tech_icon,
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
                ResultsCell {
                    game: game.clone(),
                    slot,
                    pips: true,
                },
                IgnoreHitTest,
            ]
            View (
                visible: ${ results_cell_focused(&game, slot) },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Primary,
                    period_ms: 1400,
                },
                IgnoreHitTest,
            ]
        } on Tap { pin_card(slot as u8); }
    }
}

/// Total non-empty slots in the 6-Ring Execution Circuit (weapons + middlewares).
fn results_ring_count(game: &GameHandle) -> usize {
    game.ring_slots()
        .iter()
        .filter(|s| s.kind != RingSlotKind::Empty)
        .count()
}

/// Number of desktop item pages (`18` items per page, minimum `1`).
fn results_item_pages(game: &GameHandle) -> usize {
    let _ = game.revision();
    game.read(|g| g.sim.items.len().div_ceil(ITEM_SLOTS).max(1))
}

/// Pixel-art `TechIcon` resolver for Middleware plugins mounted in the 6-Ring.
fn results_ring_tech_icon(game: &Game, slot: usize) -> Option<usize> {
    match game.ring_slots.get(slot)?.kind {
        RingSlotKind::Middleware(id) => Some(crate::materials::middleware_icon_index(id)),
        _ => None,
    }
}

/// The rarity tier (`1..=4`) of a results cell, or `0` when the slot is empty.
fn cell_tier(game: &Game, slot: usize) -> u8 {
    if slot < WEAPON_SLOTS {
        game.ring_slots
            .get(slot)
            .filter(|r| r.kind != RingSlotKind::Empty)
            .map_or(0, |r| r.tier.clamp(1, 4))
    } else {
        results_slot(game, slot as u8).map_or(0, |data| data.tier)
    }
}

fn results_tier(game: &GameHandle, slot: usize) -> u8 {
    let _ = game.revision();
    game.read(|g| cell_tier(g, slot))
}

/// Whether this occupied results cell is currently hovered or pinned.
fn results_cell_focused(game: &GameHandle, slot: usize) -> bool {
    let _ = game.revision();
    card_focus() == Some(slot as u8) && results_tier(game, slot) > 0
}

/// The cells `count` slots from `first`.
fn cell_range(first: usize, count: usize) -> core::ops::Range<usize> {
    first..first + count
}

/// Whether the results screen's cells are up.
fn results_live(game: &Game) -> bool {
    game.screen == Screen::Results && !game.review_open
}

/// The 3D model entry a results cell shows: 6-Ring weapons first (middlewares
/// render via `TechIcon`), then the visible group of collected items.
fn results_slot(game: &Game, slot: u8) -> Option<SlotEntryData> {
    let slot = usize::from(slot);
    let (kind, tier) = if slot < WEAPON_SLOTS {
        let r = game.ring_slots.get(slot)?;
        match r.kind {
            RingSlotKind::Weapon(id) => (EntryKind::Weapon(id), r.tier),
            _ => return None,
        }
    } else {
        let start = if compact() {
            let ResultsTab::Gear(page) = game.results_tab else {
                return None;
            };
            usize::from(page) * COMPACT_ITEM_CELLS
        } else {
            let pages = game.sim.items.len().div_ceil(ITEM_SLOTS).max(1);
            game.item_page.min(pages - 1) * ITEM_SLOTS
        };
        let idx = start + (slot - WEAPON_SLOTS);
        let item = game.sim.items.get(idx)?;
        (EntryKind::Item(item.def), item.tier)
    };
    Some(SlotEntryData {
        kind,
        tier: tier.clamp(1, 4),
        met: true,
        picked: false,
    })
}

/// The focused cell's `(name, desc)` — supports Weapons, Middlewares, and paged Items.
fn focused_phrases(game: &GameHandle) -> (Phrase, Phrase) {
    let _ = game.revision();
    let Some(slot) = card_focus() else {
        return (HOVER_HINT, NOTHING);
    };
    game.read(|g| {
        let idx = usize::from(slot);
        if idx < WEAPON_SLOTS
            && let Some(r) = g.ring_slots.get(idx)
        {
            return match r.kind {
                RingSlotKind::Weapon(id) => {
                    (i18n::phrase(id.def().name), i18n::phrase(id.def().desc))
                }
                RingSlotKind::Middleware(id) => {
                    (i18n::phrase(id.def().name), i18n::phrase(id.def().desc))
                }
                RingSlotKind::Empty => (HOVER_HINT, NOTHING),
            };
        }
        results_slot(g, slot).map_or((HOVER_HINT, NOTHING), |data| {
            (
                entry_phrase(data.kind, false),
                entry_phrase(data.kind, true),
            )
        })
    })
}

fn focused_name(game: &GameHandle) -> Phrase {
    focused_phrases(game).0
}

fn focused_desc(game: &GameHandle) -> String {
    let base = focused_phrases(game).1.get();
    let Some(slot) = card_focus().map(usize::from).filter(|&s| s < WEAPON_SLOTS) else {
        return base.to_string();
    };
    let tel = game.ring_telemetry()[slot];
    if tel.total == 0 {
        return base.to_string();
    }
    let total_s = crate::ui::circuit::format_compact_damage(tel.total);
    let dps_s = crate::ui::circuit::format_compact_damage(u64::from(tel.encounter_dps));
    let mvp = if crate::ui::circuit::mvp_ring_slot(&game.ring_telemetry()) == Some(slot) {
        "MVP "
    } else {
        ""
    };
    match game.lang() {
        i18n::Lang::Zh => {
            if tel.encounter_dps > 0 {
                format!(
                    "[{mvp}本局 {total_s} ({}%) · 秒伤 {dps_s}/s] {base}",
                    tel.share_pct
                )
            } else {
                format!("[{mvp}本局 {total_s} ({}%)] {base}", tel.share_pct)
            }
        }
        i18n::Lang::En => {
            if tel.encounter_dps > 0 {
                format!(
                    "[{mvp}Run {total_s} ({}%) · {dps_s}/s] {base}",
                    tel.share_pct
                )
            } else {
                format!("[{mvp}Run {total_s} ({}%)] {base}", tel.share_pct)
            }
        }
    }
}

/// An entry's name, or its description.
fn entry_phrase(kind: EntryKind, desc: bool) -> Phrase {
    match (kind, desc) {
        (EntryKind::Weapon(id), false) => i18n::phrase(id.def().name),
        (EntryKind::Weapon(id), true) => i18n::phrase(id.def().desc),
        (EntryKind::Item(id), false) => i18n::phrase(id.def().name),
        (EntryKind::Item(id), true) => i18n::phrase(id.def().desc),
        _ => NOTHING,
    }
}

/// The items label: total items collected during the run (paginated at 18/page).
fn items_label(game: &GameHandle) -> String {
    let _ = game.revision();
    let items = game.read(|g| g.sim.items.len());
    format!("{} {}", i18n::ITEM.get(), items)
}

#[compose]
fn award(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: ${ crate::ui::achievements::results_unlock(&game).is_some() },
            width: Dimension::FULL,
            height: 24,
            gap: 6,
            padding: Padding::hv_px(6, 0),
            justify: JustifyContent::Center,
            align: AlignItems::Center
        ) [
            Surface {
                skin: Skin::Well,
                accent: theme::COIN,
            },
            IgnoreHitTest,
        ] {
            Text (
                style: CAPTION,
                height: 18,
                shrink: 0,
                text_color: theme::COIN,
                text: ${ Phrase::new("Achievement", "成就达成") }
            )
            Text (
                style: CAPTION,
                height: 18,
                min_width: 0,
                text_color: ColorToken::OnSurface,
                text: ${ crate::ui::achievements::results_unlock(&game).unwrap_or(NOTHING) }
            )
        }
    }
}

/// The hero the run was played with.
fn hero_name(game: &GameHandle) -> Phrase {
    let _ = game.revision();
    game.read(|g| i18n::phrase(g.sim.config.character.def().name))
}

/// The name of one unlock a run opened, with the separator before it. An
/// empty slot draws nothing.
#[compose]
fn unlock_name(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Row (visible: ${ game.unlocks().shown[slot].is_some() }, align: AlignItems::Center) {
            Text (
                visible: ${ slot > 0 },
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::LIST_SEP }
            )
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ unlock_phrase(game.unlocks().shown[slot]) }
            )
        }
    }
}

/// The name of one unlock, or an empty phrase for an unused slot.
fn unlock_phrase(unlock: Option<Unlock>) -> mirui::core::i18n::Phrase {
    match unlock {
        Some(Unlock::Hero(hero)) => i18n::phrase(hero.def().name),
        Some(Unlock::Weapon(weapon)) => i18n::phrase(weapon.def().name),
        Some(Unlock::Item(item)) => i18n::phrase(item.def().name),
        None => mirui::core::i18n::Phrase::new("", ""),
    }
}

/// One run summary tile: the figure over its caption on a stat surface.
#[compose]
fn stat_tile(game: model!(Game), index: usize) -> Entity {
    ui! {
        Column (
            grow: 1,
            padding: (Dimension::px(theme::GAP_SM), Dimension::px(8)),
            align: AlignItems::Center,
            row_gap: 2,
            column_gap: 2
        ) [
            Surface {
                skin: Skin::Stat,
                accent: ColorToken::Primary,
            },
        ] {
            Text (
                style: FIGURE,
                font_size: theme::TEXT_HEADLINE,
                height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                text_color: ${ if index == 3 { theme::COIN } else { ColorToken::Primary } },
                text: ${ format_args!("{}", figure(& game, index, false, true)) },
                capacity: 16
            )
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ metric(&game, index, false).0 }
            )
        }
    }
}

/// Victory confetti: deterministic squares falling on a parabola and fading,
/// driven by `clock_ms - screen_ms`. Compose-level reactive bindings (a new
/// registered `#[view]` would need a shared-file edit), no per-frame allocation.
const CONFETTI_LIFE: u64 = 1800;

fn confetti_seed(index: usize) -> u32 {
    (index as u32).wrapping_mul(2654435761)
}

/// Horizontal start, as a percentage of the panel width.
fn confetti_x(seed: u32) -> Fixed {
    Fixed::from_ratio((seed % 1000) as i32, 10)
}

/// Vertical fall, as a percentage: parabola in `p`.
fn confetti_y(elapsed: u64, seed: u32) -> Fixed {
    let t = elapsed.saturating_sub(u64::from(seed % 500));
    let p = Fixed::from_ratio(t.min(CONFETTI_LIFE) as i32, CONFETTI_LIFE as i32);
    p * p * Fixed::from_int(100)
}

fn confetti_alpha(elapsed: u64, seed: u32) -> u8 {
    let t = elapsed.saturating_sub(u64::from(seed % 500));
    if t > CONFETTI_LIFE {
        return 0;
    }
    let p = Fixed::from_ratio(t as i32, CONFETTI_LIFE as i32);
    ((Fixed::ONE - p) * Fixed::from_int(230))
        .to_int()
        .clamp(0, 255) as u8
}

#[compose]
fn confetti_bit(game: model!(Game), index: usize) -> Entity {
    let seed = confetti_seed(index);
    let ink = [
        ColorToken::Primary,
        ColorToken::Secondary,
        ColorToken::Tertiary,
        theme::COIN,
    ][index % 4];
    let size = 3 + (seed % 3) as i32;
    ui! {
        View (
            position: Position::Absolute,
            left: ${ Dimension::Percent(confetti_x(seed)) },
            top: ${
                Dimension::Percent(
                    confetti_y(game.clock_ms().saturating_sub(game.screen_ms()), seed),
                )
            },
            width: Dimension::px(size),
            height: Dimension::px(size),
            border_radius: 0,
            bg_color: ink,
            opacity: ${ confetti_alpha(game.clock_ms().saturating_sub(game.screen_ms()), seed) }
        )
    }
}
