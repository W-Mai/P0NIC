//! Arena screen: the four-layer stage (ground, voxel viewport, fx, HUD) plus
//! the stats panel and the level-up / shop / pause overlays.
//!
//! The HUD keeps the battlefield centre clear: vitals and run state sit on a
//! plate along the top edge, the weapon strip along the bottom edge, and the
//! boss meter hangs under the top plate only while a boss is alive.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::widgets::{Button, ProgressBar, Text};

use crate::data::Stat;
use crate::i18n;
use crate::model::{Game, Screen};
use crate::theme;
use crate::ui::levelup::levelup;
use crate::ui::pause::pause;
use crate::ui::shop::shop;
use crate::ui::widgets::{
    BTN_QUIET, HUD_CLUSTER, HUD_FIGURE, HUD_PLATE, METER, METER_BAR, METER_LABEL, METER_VALUE,
    SECTION_LABEL, SLOT, STAT_LABEL, STAT_VALUE, is_compact, key_cap, pick, ratio, tier_pips,
};
use crate::view::arena::layers;

/// Vitals and run state share the top edge; the weapon strip takes the bottom.
const HUD_EDGE: i32 = theme::GAP_MD;

#[compose]
pub fn arena(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.screen() == Screen::Arena },
            grow: 1,
            width: Dimension::FULL,
            height: Dimension::FULL,
            clip_children: true
        ) {
            layers (game.clone())
            Column (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: Padding::px(HUD_EDGE),
                row_gap: theme::GAP_SM,
                column_gap: theme::GAP_SM,
                container: true
            ) [IgnoreHitTest] {
                hud_top (game.clone())
                boss_meter (game.clone())
                View (grow: 1)
                hud_bottom (game.clone())
            }
            stats_panel (game.clone())
            levelup (game.clone())
            shop (game.clone())
            pause (game.clone())
        }
    }
}

/// Top edge: two plates, vitals on the left and run state on the right, so
/// the middle of the edge stays free for the boss meter.
#[compose]
fn hud_top(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            align: AlignItems::FlexStart,
            justify: JustifyContent::SpaceBetween,
            shrink: 0
        ) [IgnoreHitTest] {
            Row (style: HUD_PLATE) {
                vitals (game.clone())
            }
            Row (style: HUD_PLATE) {
                run_state (game.clone())
            }
        }
    }
}

/// Health over experience, each a caption row plus a bar.
#[compose]
fn vitals(game: model!(Game)) -> Entity {
    ui! {
        Column (style: METER, width: @width { pick(width, 132, 232) }) [IgnoreHitTest] {
            Row (width: Dimension::FULL, align: AlignItems::Center) {
                Text (style: METER_LABEL, grow: 1, text: ${ i18n::HP })
                Text (
                    style: METER_VALUE,
                    text: ${ format_args!("{}/{}", game.hud().hp, game.hud().max_hp) },
                    capacity: 24
                )
            }
            ProgressBar (
                style: METER_BAR,
                track_color: theme::TRACK,
                fill_color: theme::METER_HP,
                value: ${ ratio(game.hud().hp, game.hud().max_hp) }
            )
            Row (width: Dimension::FULL, align: AlignItems::Center) {
                Text (
                    style: METER_LABEL,
                    grow: 1,
                    text: ${ format_args!("{} {}", i18n::LEVEL.get(), game.hud().level) },
                    capacity: 24
                )
                Text (
                    style: METER_VALUE,
                    text: ${ format_args!("{} {}/{}", i18n::XP.get(), game.hud().xp, game.hud().xp_next) },
                    capacity: 32
                )
            }
            ProgressBar (
                style: METER_BAR,
                height: Dimension::px(theme::METER_H_THIN),
                track_color: theme::TRACK,
                fill_color: theme::METER_XP,
                value: ${ ratio(game.hud().xp, game.hud().xp_next) }
            )
        }
    }
}

/// Wave and timer as the large read-outs, with materials and tallies after.
#[compose]
fn run_state(game: model!(Game)) -> Entity {
    ui! {
        Row (style: HUD_CLUSTER) [IgnoreHitTest] {
            Column (gap: 0, align: AlignItems::Center) {
                Text (style: METER_LABEL, text: ${ i18n::WAVE })
                Text (
                    style: HUD_FIGURE,
                    text: ${ format_args!("{}", game.hud().wave) },
                    capacity: 8
                )
            }
            Column (gap: 0, align: AlignItems::Center) {
                Text (style: METER_LABEL, text: ${ i18n::TIME })
                Text (
                    style: HUD_FIGURE,
                    text: ${
                        format_args!(
                            "{}.{}",
                            game.hud().time_left_tenths / 10,
                            game.hud().time_left_tenths % 10
                        )
                    },
                    capacity: 16
                )
            }
            Column (gap: 0, align: AlignItems::Center) {
                Text (style: METER_LABEL, text: ${ i18n::MATERIALS })
                Text (
                    style: HUD_FIGURE,
                    text_color: theme::COIN,
                    text: ${ format_args!("{}", game.hud().materials) },
                    capacity: 12
                )
            }
            Column (
                gap: 0,
                align: AlignItems::Center,
                visible: @width { !is_compact(width) }
            ) {
                Text (style: METER_LABEL, text: ${ i18n::KILLS })
                Text (
                    style: HUD_FIGURE,
                    text: ${ format_args!("{}", game.hud().kills) },
                    capacity: 12
                )
            }
            Column (
                gap: 0,
                align: AlignItems::Center,
                visible: @width { !is_compact(width) }
            ) {
                Text (style: METER_LABEL, text: ${ i18n::ENEMIES })
                Text (
                    style: HUD_FIGURE,
                    text: ${ format_args!("{}", game.hud().enemy_count) },
                    capacity: 12
                )
            }
        }
    }
}

/// Boss meter, centred under the top edge while a boss is alive.
#[compose]
fn boss_meter(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            justify: JustifyContent::Center,
            shrink: 0,
            visible: ${ game.hud().boss_name.is_some() }
        ) [IgnoreHitTest] {
            Row (
                style: HUD_PLATE,
                width: @width { pick(width, Dimension::FULL, Dimension::px(520)) },
                align: AlignItems::Center
            ) [IgnoreHitTest] {
                Text (style: METER_LABEL, shrink: 0, text: ${ i18n::BOSS })
                Text (
                    style: METER_VALUE,
                    shrink: 0,
                    text: ${ boss_name(&game) },
                    capacity: 32
                )
                ProgressBar (
                    style: METER_BAR,
                    grow: 1,
                    width: Dimension::Auto,
                    track_color: theme::TRACK,
                    fill_color: theme::METER_BOSS,
                    value: ${ (game.hud().boss_hp_pct as f32 / 100.0).clamp(0.0, 1.0) }
                )
            }
        }
    }
}

/// Bottom strip: one slot per carried weapon, with its tier and cooldown, and
/// the camera toggle at the far end.
#[compose]
fn hud_bottom(game: model!(Game)) -> Entity {
    ui! {
        Row (width: Dimension::FULL, gap: theme::GAP_SM, align: AlignItems::FlexEnd, shrink: 0) {
            Row (gap: theme::GAP_SM, align: AlignItems::FlexEnd) [IgnoreHitTest] {
                walk ${ 0..6usize } with slot by slot {
                    weapon_slot (game.clone(), slot)
                }
            }
            View (grow: 1) [IgnoreHitTest]
            camera_toggle (game.clone())
        }
    }
}

/// Camera view toggle: names the current view, and shows the turn keys while
/// the third-person view is up.
#[compose]
fn camera_toggle(game: model!(Game)) -> Entity {
    ui! {
        Row (gap: theme::GAP_XS, align: AlignItems::Center) {
            Text (
                visible: ${ { let _ = game.revision(); game.read(|g| g.fx.rig.third_person) } },
                text: "Q / E",
                font_size: theme::TEXT_CAPTION,
                height: 18,
                text_color: ColorToken::OnSurfaceVariant
            ) [IgnoreHitTest]
            Button (
                style: BTN_QUIET,
                height: @width { pick(width, 22, 26) },
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                text: ${ { let _ = game.revision(); if game.read(|g| g.fx.rig.third_person) { i18n::THIRD_PERSON } else { i18n::TOP_DOWN } } }
            ) on Tap { game.toggle_camera(); }
            key_cap ("V")
        }
    }
}

#[compose]
fn weapon_slot(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Column (
            style: SLOT,
            visible: ${ (slot as u32) < game.weapon_count() },
            border_color: ${ theme::tier(game.weapons()[slot].tier) }
        ) [IgnoreHitTest] {
            Text (
                style: SECTION_LABEL,
                text: ${ i18n::phrase(game.weapons()[slot].def.def().name) }
            )
            tier_pips (${ game.weapons()[slot].tier })
            ProgressBar (
                style: METER_BAR,
                height: Dimension::px(theme::METER_H_THIN),
                track_color: theme::TRACK,
                fill_color: theme::METER_CHARGE,
                value: ${ 1.0 - (game.weapons()[slot].cooldown_pct as f32 / 100.0).clamp(0.0, 1.0) }
            )
        }
    }
}

#[compose]
fn stats_panel(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.stats_panel() },
            position: Position::Absolute,
            top: 96,
            left: HUD_EDGE,
            width: 240,
            padding: Padding::px(theme::GAP_MD),
            gap: theme::GAP_XS,
            bg_color: ThemedColor::Token(theme::PLATE),
            border_radius: theme::RADIUS_CARD,
            border_width: 1,
            border_color: theme::EDGE
        ) [IgnoreHitTest] {
            Text (style: SECTION_LABEL, text: ${ i18n::STATS })
            walk ${ Stat::ALL.iter().enumerate() } with entry by entry.0 {
                stat_row (game.clone(), *entry.1)
            }
        }
    }
}

#[compose]
fn stat_row(game: model!(Game), stat: Stat) -> Entity {
    let meta = stat.meta();
    ui! {
        Row (width: Dimension::FULL, gap: theme::GAP_SM, align: AlignItems::Center) [IgnoreHitTest] {
            Text (style: STAT_LABEL, text: ${ i18n::phrase(meta.name) })
            Text (
                style: STAT_VALUE,
                text: ${ format_args!("{}", game.stats()[stat as usize]) },
                capacity: 12
            )
        }
    }
}

/// The boss on the field, as a phrase; empty while no boss is alive.
fn boss_name(game: &crate::model::GameHandle) -> Phrase {
    game.hud()
        .boss_name
        .map_or(i18n::BOSS, |kind| i18n::phrase(kind.def().name))
}
