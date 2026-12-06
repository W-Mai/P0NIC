//! Results overlay: a scrim plus one centred panel — the victory / defeat
//! headline, four stat tiles, the character / best-wave and lifetime rows, and
//! a centred footer with restart (primary, Enter cap inside) and back-to-title.

use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::InteractionFeedback;
use mirui::ui::widgets::Text;

use crate::audio;
use crate::i18n;
use crate::model::{Game, Screen, fixed};
use crate::sim::{UNLOCKS_SHOWN, Unlock};
use crate::theme;
use crate::ui::live::Pulse;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, DIM, FIGURE, LABEL, TITLE, control_height, gap, key_cap, key_cap_on_primary, line_box,
    pad, pick,
};

/// A summary field as a whole number, whatever numeric type the simulation uses.
fn count<T: Into<Fixed>>(value: T) -> i32 {
    fixed(value).to_int()
}

/// Entrance count-up: tiles roll from 0 to their value over 600ms.
const COUNT_UP_MS: u64 = 600;

fn rolled(value: i32, elapsed: u64) -> i32 {
    let t = elapsed.min(COUNT_UP_MS) as i64;
    (i64::from(value) * t / COUNT_UP_MS as i64) as i32
}

#[compose]
pub fn results(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.screen() == Screen::Results },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            bg_color: DIM,
            padding: @width { pad(width, 12, 24) },
            container: true
        ) {
            Column (
                width: @width { pick(width, Dimension::FULL, Dimension::px(420)) },
                padding: @width { pad(width, 8, 24) },
                row_gap: @width { gap(width, 4, 12) },
                column_gap: @width { gap(width, 4, 12) },
                align: AlignItems::Center
            ) [
                Surface { skin: Skin::Panel, accent: ColorToken::Primary },
            ] {
                Text (
                    style: TITLE,
                    font_size: theme::TEXT_HEADLINE,
                    height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                    text_color: ${
                        if game.summary().map(|s| s.victory).unwrap_or(false) {
                            ColorToken::Success
                        } else {
                            ColorToken::Error
                        }
                    },
                    text: ${
                        if game.summary().map(|s| s.victory).unwrap_or(false) {
                            i18n::VICTORY
                        } else {
                            i18n::DEFEAT
                        }
                    }
                )
                Row (width: Dimension::FULL, gap: theme::GAP_SM, align: AlignItems::Stretch) {
                    stat_tile (
                        game.clone(),
                        ${ game.summary().map(|s| count(s.wave)).unwrap_or(0) },
                        ${ i18n::WAVE },
                        ${ ColorToken::Primary }
                    )
                    stat_tile (
                        game.clone(),
                        ${ game.summary().map(|s| count(s.kills)).unwrap_or(0) },
                        ${ i18n::KILLS },
                        ${ ColorToken::Primary }
                    )
                    stat_tile (
                        game.clone(),
                        ${ game.summary().map(|s| count(s.level)).unwrap_or(0) },
                        ${ i18n::LEVEL },
                        ${ ColorToken::Primary }
                    )
                    stat_tile (
                        game.clone(),
                        ${ game.summary().map(|s| count(s.materials)).unwrap_or(0) },
                        ${ i18n::MATERIALS },
                        ${ theme::COIN }
                    )
                }
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("{} · {} {}", game.summary().map(|s| i18n::phrase(s.character.def().name)).unwrap_or(i18n::CHARACTER), i18n::WAVE.get(), game.summary().and_then(|s| game.read(|g| g.save.best_waves().get(s.character as usize).copied())).unwrap_or(0)) },
                    capacity: 48
                )
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("{} {} · {} {} · {} {}", i18n::TOTAL_KILLS.get(), game.read(|g| g.save.total_kills()), i18n::RUNS, game.read(|g| g.save.runs()), i18n::VICTORY.get(), game.read(|g| g.save.victories())) },
                    capacity: 64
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
                Row (
                    width: Dimension::FULL,
                    gap: theme::GAP_SM,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    View (
                        width: @width { pick(width, 160, 200) },
                        height: @width { control_height(width) },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Primary, accent: ColorToken::Primary },
                        Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 2400 },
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
                                text: ${ i18n::RESTART }
                            )
                            View (
                                width: Dimension::px(46),
                                height: Dimension::px(20),
                                align: AlignItems::Center,
                                justify: JustifyContent::Center
                            ) {
                                key_cap_on_primary ("Enter")
                            }
                        }
                    }
                    View (
                        height: @width { control_height(width) },
                        padding: (Dimension::px(theme::GAP_MD), Dimension::px(0)),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface { skin: Skin::Secondary, accent: ColorToken::Primary },
                        InteractionFeedback,
                    ] on Tap { audio::queue_ui(&game, audio::UI_MOVE); game.back_to_title(); } {
                        Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                            Text (
                                style: LABEL,
                                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                                height: Dimension::px(line_box(theme::TEXT_BODY)),
                                text: ${ i18n::TO_TITLE }
                            )
                            key_cap ("Esc")
                        }
                    }
                }
            }
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.summary().map(|s| s.victory).unwrap_or(false) }
            ) [IgnoreHitTest] {
                walk ${ 0..24usize } with index by index {
                    confetti_bit (game.clone(), index)
                }
            }
        }
    }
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
fn stat_tile(
    game: model!(Game),
    value: prop!(i32),
    label: prop!(mirui::core::i18n::Phrase),
    ink: prop!(ColorToken),
) -> Entity {
    ui! {
        Column (
            grow: 1,
            padding: (Dimension::px(theme::GAP_SM), Dimension::px(6)),
            align: AlignItems::Center,
            row_gap: 2,
            column_gap: 2
        ) [
            Surface { skin: Skin::Stat, accent: ColorToken::Primary },
        ] {
            Text (
                style: FIGURE,
                height: Dimension::px(line_box(theme::TEXT_TITLE)),
                text_color: ${ ink.get() },
                text: ${ format_args!("{}", rolled(value.get(), game.clock_ms().saturating_sub(game.screen_ms()))) },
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
            top: ${ Dimension::Percent(confetti_y(game.clock_ms().saturating_sub(game.screen_ms()), seed)) },
            width: Dimension::px(size),
            height: Dimension::px(size),
            border_radius: 1,
            bg_color: ink,
            opacity: ${ confetti_alpha(game.clock_ms().saturating_sub(game.screen_ms()), seed) }
        )
    }
}
