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
use mirui::ui::InteractionFeedback;
use mirui::ui::widgets::{
    ParagraphStyle, ProgressBar, Text, TextAlign, TextOverflow, TextVerticalAlign,
};

use crate::data::{EnemyId, SPELL_CARDS, SpellCard, Stat};
use crate::i18n;
use crate::model::{Game, Screen};
use crate::sim::Phase;
use crate::theme;
use crate::ui::levelup::levelup;
use crate::ui::live::{Glint, Pulse};
use crate::ui::pause::pause;
use crate::ui::shop::shop;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CAPTION_START, FIGURE, LABEL, METER, METER_BAR, TITLE, is_compact, key_cap, line_box,
    pad, pick, ratio, tier_pips,
};
use crate::view::arena::layers;

/// Vitals and run state share the top edge; the weapon strip takes the bottom.
const HUD_EDGE: i32 = theme::GAP_MD;
/// How long the opening wave banner stays up, and its fade ramps.
const BANNER_MS: u64 = 1400;
const BANNER_FADE_IN: u64 = 200;
const BANNER_FADE_OUT: u64 = 300;

/// Banner opacity: ramp in, hold, ramp out across [`BANNER_MS`].
fn banner_alpha(elapsed: u64) -> u8 {
    let elapsed = elapsed.min(BANNER_MS);
    let a = if elapsed < BANNER_FADE_IN {
        (elapsed * 255 / BANNER_FADE_IN) as i32
    } else if elapsed > BANNER_MS - BANNER_FADE_OUT {
        ((BANNER_MS - elapsed) * 255 / BANNER_FADE_OUT) as i32
    } else {
        255
    };
    a.clamp(0, 255) as u8
}

/// The opening banner's wording, per language.
fn wave_banner_text(lang: crate::i18n::Lang, wave: u32) -> String {
    match lang {
        crate::i18n::Lang::Zh => format!("第 {wave} 波"),
        crate::i18n::Lang::En => format!("Wave {wave}"),
    }
}

/// Opening wave banner: under the HUD plates and above the fight, fading, and
/// never intercepting input.
#[compose]
fn wave_banner(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::Center,
            justify: JustifyContent::FlexStart,
            padding: @width { Padding::px(pick(width, 46, 124)) },
            visible: ${ game.hud().phase == Phase::Arena && game.clock_ms().saturating_sub(game.phase_ms()) < BANNER_MS },
            opacity: ${ banner_alpha(game.clock_ms().saturating_sub(game.phase_ms())) }
        ) [IgnoreHitTest] {
            Text (
                style: TITLE,
                font_size: @width { pick(width, theme::TEXT_TITLE, theme::TEXT_HEADLINE) },
                height: @width { pick(width, Dimension::px(line_box(theme::TEXT_TITLE)), Dimension::px(line_box(theme::TEXT_HEADLINE))) },
                text: ${ wave_banner_text(game.lang(), game.hud().wave) },
                capacity: 24
            )
        }
    }
}

#[compose]
pub fn arena(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.screen() == Screen::Arena },
            grow: 1,
            width: Dimension::FULL,
            height: Dimension::FULL,
            clip_children: true,
            container: true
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
            wave_banner (game.clone())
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
            View (
                padding: (Dimension::px(theme::GAP_MD), Dimension::px(theme::GAP_SM)),
                gap: theme::GAP_LG,
                align: AlignItems::Center
            ) [
                Surface { skin: Skin::Plate, accent: ColorToken::Primary },
            ] {
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    visible: ${ game.hud().max_hp > 0 && game.hud().hp * 10 < game.hud().max_hp * 3 }
                ) [
                    Pulse { game: game.clone(), accent: ColorToken::Error, period_ms: 700 },
                    IgnoreHitTest,
                ]
                vitals (game.clone())
            }
            View (
                padding: (Dimension::px(theme::GAP_MD), Dimension::px(theme::GAP_SM)),
                gap: theme::GAP_LG,
                align: AlignItems::Center
            ) [
                Surface { skin: Skin::Plate, accent: ColorToken::Primary },
            ] {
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
                Text (
                    style: CAPTION_START,
                    grow: 1,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::HP }
                )
                Text (
                    style: LABEL,
                    shrink: 0,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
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
                    style: CAPTION_START,
                    grow: 1,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("{} {}", i18n::LEVEL.get(), game.hud().level) },
                    capacity: 24
                )
                Text (
                    style: LABEL,
                    shrink: 0,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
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
        Row (gap: theme::GAP_SM, align: AlignItems::Center) [IgnoreHitTest] {
            Column (gap: 0, align: AlignItems::Center) {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::WAVE }
                )
                Text (
                    style: FIGURE,
                    height: Dimension::px(line_box(theme::TEXT_TITLE)),
                    text: ${ format_args!("{}", game.hud().wave) },
                    capacity: 8
                )
            }
            Column (gap: 0, align: AlignItems::Center) {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::TIME }
                )
                Text (
                    style: FIGURE,
                    height: Dimension::px(line_box(theme::TEXT_TITLE)),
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
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::MATERIALS }
                )
                Text (
                    style: FIGURE,
                    height: Dimension::px(line_box(theme::TEXT_TITLE)),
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
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::KILLS }
                )
                Text (
                    style: FIGURE,
                    height: Dimension::px(line_box(theme::TEXT_TITLE)),
                    text: ${ format_args!("{}", game.hud().kills) },
                    capacity: 12
                )
            }
            Column (
                gap: 0,
                align: AlignItems::Center,
                visible: @width { !is_compact(width) }
            ) {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::ENEMIES }
                )
                Text (
                    style: FIGURE,
                    height: Dimension::px(line_box(theme::TEXT_TITLE)),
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
            boss_plate (game.clone())
        }
    }
}

/// The boss plate itself: the boss and its current spell card on the top line,
/// and under them a health bar cut into one segment per spell card, so the
/// fight reads as phases instead of one draining line.
#[compose]
fn boss_plate(game: model!(Game)) -> Entity {
    ui! {
        View (
            padding: (Dimension::px(theme::GAP_MD), Dimension::px(theme::GAP_SM)),
            width: @width { pick(width, 220, 520) }
        ) [
            Surface { skin: Skin::Plate, accent: ColorToken::Primary },
            Pulse { game: game.clone(), accent: ColorToken::Error, period_ms: 900 },
            IgnoreHitTest,
        ] {
            Column (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Stretch) {
                Row (width: Dimension::FULL, gap: theme::GAP_SM, align: AlignItems::Center) {
                    Text (
                        style: CAPTION_START,
                        shrink: 0,
                        visible: @width { !is_compact(width) },
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ i18n::BOSS }
                    )
                    Text (
                        style: LABEL,
                        shrink: 0,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ boss_name(&game) },
                        capacity: 32
                    )
                    Text (
                        style: CARD_NAME,
                        grow: 1,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ active_card_name(&game) },
                        capacity: 32
                    )
                    Text (
                        style: CAPTION,
                        shrink: 0,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ format_args!("{}/{}", active_segment(&game) + 1, boss_segments(&game)) },
                        capacity: 8
                    )
                }
                Row (width: Dimension::FULL, gap: 2, align: AlignItems::Center) {
                    walk ${ 0..boss_segments(&game) } with slot by slot {
                        boss_segment (game.clone(), slot)
                    }
                }
            }
        }
    }
}

/// One phase of the boss's health: the band its spell card is up in. A phase
/// behind the fight is empty, the one being fought is partly drained, and the
/// ones ahead are full.
#[compose]
fn boss_segment(game: model!(Game), slot: usize) -> Entity {
    ui! {
        ProgressBar (
            style: METER_BAR,
            grow: 1,
            width: Dimension::Auto,
            track_color: theme::TRACK,
            fill_color: theme::METER_BOSS,
            value: ${ segment_fill(&game, slot) }
        )
    }
}

/// A single-line caption for the spell card's name, end aligned: the plate is
/// narrow and the name must never wrap.
const CARD_NAME: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::Primary,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::End)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

/// Most spell cards one boss has.
const MAX_BOSS_CARDS: usize = 4;

/// The spell cards of `kind`, strongest phase first, and how many there are.
fn boss_cards(kind: EnemyId) -> ([Option<&'static SpellCard>; MAX_BOSS_CARDS], usize) {
    let id = kind.roster_id().unwrap_or(kind as u16);
    let mut out: [Option<&'static SpellCard>; MAX_BOSS_CARDS] = [None; MAX_BOSS_CARDS];
    let mut count = 0;
    for card in SPELL_CARDS.iter() {
        if card.boss != id || count == MAX_BOSS_CARDS {
            continue;
        }
        let mut at = count;
        while at > 0 && out[at - 1].is_some_and(|prev| prev.threshold < card.threshold) {
            out[at] = out[at - 1];
            at -= 1;
        }
        out[at] = Some(card);
        count += 1;
    }
    (out, count)
}

/// A card's threshold as a percentage of the boss's health.
fn threshold_pct(card: &SpellCard) -> u8 {
    (card.threshold * Fixed::from_int(100))
        .to_int()
        .clamp(0, 100) as u8
}

/// The boss on the field, if any.
fn boss_kind(game: &crate::model::GameHandle) -> Option<EnemyId> {
    game.hud().boss_name
}

/// How many segments the bar has: one per spell card, or one for a boss that
/// has none.
fn boss_segments(game: &crate::model::GameHandle) -> usize {
    boss_kind(game).map_or(1, |kind| boss_cards(kind).1.max(1))
}

/// The health band segment `slot` covers, as percentages: `(top, bottom)`.
fn segment_band(kind: Option<EnemyId>, slot: usize) -> (u8, u8) {
    let Some(kind) = kind else {
        return (100, 0);
    };
    let (cards, count) = boss_cards(kind);
    if count == 0 {
        return (100, 0);
    }
    let top = cards[slot].map_or(100, threshold_pct);
    let bottom = if slot + 1 < count {
        cards[slot + 1].map_or(0, threshold_pct)
    } else {
        0
    };
    (top, bottom)
}

/// How full segment `slot` is.
fn segment_fill(game: &crate::model::GameHandle, slot: usize) -> f32 {
    let (top, bottom) = segment_band(boss_kind(game), slot);
    let span = f32::from(top.saturating_sub(bottom)).max(1.0);
    (game.hud().boss_hp_pct as f32 - f32::from(bottom)).clamp(0.0, span) / span
}

/// The phase the fight is in: the last card whose threshold the boss has
/// dropped to.
fn active_segment(game: &crate::model::GameHandle) -> usize {
    let Some(kind) = boss_kind(game) else {
        return 0;
    };
    let (cards, count) = boss_cards(kind);
    let hp = game.hud().boss_hp_pct;
    let mut active = 0;
    for (slot, card) in cards.iter().enumerate().take(count) {
        if card.is_some_and(|card| hp <= i32::from(threshold_pct(card))) {
            active = slot;
        }
    }
    active
}

/// The name of the spell card the fight is in, or nothing for a boss without
/// cards.
fn active_card_name(game: &crate::model::GameHandle) -> Phrase {
    let Some(kind) = boss_kind(game) else {
        return Phrase::new("", "");
    };
    let (cards, _) = boss_cards(kind);
    cards[active_segment(game)].map_or(Phrase::new("", ""), |card| i18n::phrase(card.name))
}

/// Bottom strip: one slot per carried weapon, with its tier and cooldown, and
/// the camera toggle at the far end.
#[compose]
fn hud_bottom(game: model!(Game)) -> Entity {
    ui! {
        Row (width: Dimension::FULL, gap: theme::GAP_SM, align: AlignItems::FlexEnd, shrink: 0) {
            Row (column_gap: @width { pick(width, theme::GAP_XS, theme::GAP_SM) }, align: AlignItems::FlexEnd) [IgnoreHitTest] {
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
            View (visible: @width { !is_compact(width) }) {
                Text (
                    visible: ${ { let _ = game.revision(); game.read(|g| g.fx.rig.third_person) } },
                    style: CAPTION,
                    text: "Q / E",
                    height: Dimension::px(line_box(theme::TEXT_CAPTION))
                ) [IgnoreHitTest]
            }
            View (
                height: @width { pick(width, 22, 26) },
                padding: @width { pad(width, theme::GAP_XS, theme::GAP_SM) },
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                Glint { game: game.clone(), period_ms: 2600 },
                InteractionFeedback,
            ] on Tap { game.toggle_camera(); } {
                Text (
                    style: LABEL,
                    font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    height: Dimension::px(line_box(theme::TEXT_BODY)),
                    text: ${ { let _ = game.revision(); if game.read(|g| g.fx.rig.third_person) { i18n::THIRD_PERSON } else { i18n::TOP_DOWN } } }
                )
            }
            View (visible: @width { !is_compact(width) }) {
                key_cap ("V")
            }
        }
    }
}

#[compose]
fn weapon_slot(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Column (
            width: @width { pick(width, 48, 88) },
            gap: theme::GAP_XS,
            padding: Padding::px(theme::GAP_XS),
            visible: ${ (slot as u32) < game.weapon_count() }
        ) [
            Surface { skin: Skin::Slot, accent: theme::tier(game.weapons()[slot].tier) },
            IgnoreHitTest,
        ] {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.weapons()[slot].cooldown_pct > 0 }
            ) [
                Glint { game: game.clone(), period_ms: 1800 },
                IgnoreHitTest,
            ]
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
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
            top: @width { pick(width, 108, 96) },
            left: HUD_EDGE,
            width: @width { pick(width, 190, 240) },
            padding: @width { pad(width, 6, theme::GAP_MD) },
            row_gap: @width { pick(width, 2, theme::GAP_XS) },
            column_gap: @width { pick(width, 2, theme::GAP_XS) }
        ) [
            Surface { skin: Skin::Panel, accent: ColorToken::Primary },
            IgnoreHitTest,
        ] {
            Text (
                style: CAPTION_START,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::STATS }
            )
            Column (
                visible: @width { !is_compact(width) },
                width: Dimension::FULL,
                row_gap: @width { pick(width, 2, theme::GAP_XS) },
                column_gap: @width { pick(width, 2, theme::GAP_XS) }
            ) {
                walk ${ Stat::ALL.iter().enumerate() } with entry by entry.0 {
                    stat_row (game.clone(), *entry.1)
                }
            }
            Column (
                visible: @width { is_compact(width) },
                width: Dimension::FULL,
                row_gap: 2,
                column_gap: 2
            ) {
                walk ${ Stat::ALL[..2].iter().enumerate() } with entry by entry.0 {
                    stat_row (game.clone(), *entry.1)
                }
            }
        }
    }
}

#[compose]
fn stat_row(game: model!(Game), stat: Stat) -> Entity {
    let meta = stat.meta();
    ui! {
        Row (width: Dimension::FULL, gap: theme::GAP_SM, align: AlignItems::Center) [IgnoreHitTest] {
            Text (
                style: CAPTION_START,
                grow: 1,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::phrase(meta.name) }
            )
            Text (
                style: LABEL,
                shrink: 0,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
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
