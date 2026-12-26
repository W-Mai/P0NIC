//! Level-up overlay: four choices or a single-roll pass, on touch, keyboard and pad.
//!
//! The overlay keeps its scrim and centred panel. Every box wears a [`Surface`]
//! and every label sits in a line box, so the four cards read as one family
//! with the rest of the menus. A card's width comes from the panel's content
//! width, never from its own content, so the panel cannot be pushed wider than
//! the viewport.

use mirui::core::i18n::Phrase;
use mirui::prelude::*;
use mirui::ui::{HitTarget, IgnoreHitTest, InteractionFeedback};

use crate::data::{ItemId, Stat};
use crate::i18n;
use crate::input::InputMode;
use crate::model::{Game, GameHandle, Screen};
use crate::theme;
use crate::ui::live::{Glint, Pulse};
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CARD_NAME, CARD_NOTE, DIM, FIGURE, PromptKind, TITLE, card_width, choice_grant,
    choice_is_stat, choice_note, choice_phrase, digit_cap, digit_hint, gap, is_compact, line_box,
    pad, pick, prompt_cap, tier_pips, title_size, weapon_damage,
};
use crate::view::menu::{CardEntry, CardSlot, SlotEntryData, card_model_entry};
use crate::view::models::EntryKind;

/// Use the actual safe rectangle for both the grid and directional focus.
/// A tall phone has space to show a full description on every row.
pub(crate) fn columns() -> i32 {
    let area = super::safe_area::current();
    if area.content_width() < 540 && area.content_height() >= 490 {
        1
    } else if area.content_width() >= PANEL_W_WIDE && area.content_height() >= 540 {
        4
    } else {
        2
    }
}

fn card_height() -> i32 {
    let h = super::safe_area::current().content_height();
    match columns() {
        1 => ((h - 94) / 4).clamp(96, 132),
        2 => ((h - 76) / 2).clamp(64, 156),
        _ => 164,
    }
}

fn small_icon() -> bool {
    let width = super::safe_area::current()
        .content_width()
        .min(PANEL_W_WIDE);
    card_height() < 108 || (width - 24) / columns() < 214
}

fn pass_label(input: InputMode) -> Phrase {
    match input {
        InputMode::Touch => Phrase::new("Pass once", "放弃本次"),
        _ => Phrase::new("Pass", "放弃本次"),
    }
}

/// Panel width on a desktop viewport; the compact layout takes the full width.
const PANEL_W_WIDE: i32 = 920;
/// Entrance deal: milliseconds between two cards, how long one card takes to
/// settle, and how far it rises into place. The rise stays within the tightest
/// gap, so a card on its way in never touches the row below it.
const STAGGER_MS: u64 = 40;
const DEAL_MS: u64 = 300;
const DEAL_RISE: i32 = 4;
/// Glint period along the panel's top edge, and on a high-tier card: each
/// slot runs a little apart from the next.
const PANEL_GLINT_MS: u32 = 2600;
const CARD_GLINT_MS: u32 = 2400;
const CARD_GLINT_STEP_MS: u32 = 150;
/// The entry's model slot on a choice card at each size, and where it sits.
const SLOT_WIDE: i32 = 54;
const SLOT_COMPACT: i32 = 26;
const SLOT_LEFT_WIDE: i32 = 8;
const SLOT_LEFT_COMPACT: i32 = 3;
/// Where the text column starts: clear of the slot and a gap.
const TEXT_LEFT_WIDE: i32 = SLOT_LEFT_WIDE + SLOT_WIDE + 6;
const TEXT_LEFT_COMPACT: i32 = SLOT_LEFT_COMPACT + SLOT_COMPACT + 3;

/// A card's padding: the text column starts to the right of the model slot.
fn card_padding(width: Fixed) -> Padding {
    let inset = pick(width, theme::GAP_XS, theme::GAP_SM);
    Padding {
        top: Dimension::px(inset),
        right: Dimension::px(inset),
        bottom: Dimension::px(inset),
        left: Dimension::px(if small_icon() {
            TEXT_LEFT_COMPACT
        } else {
            TEXT_LEFT_WIDE
        }),
    }
}

/// Whether the choice cards are on screen.
fn levelup_live(game: &Game) -> bool {
    game.screen == Screen::Arena && game.hud.phase == crate::sim::Phase::LevelUp
}

/// Representative 3D voxel relic for each stat upgrade so stat choice cards
/// gleam inside the same 3D pedestal bay as weapon offers.
fn stat_preview_item(stat: Stat) -> ItemId {
    match stat {
        Stat::MaxHp => ItemId::LifeStone,
        Stat::HpRegen => ItemId::RegenRing,
        Stat::LifeSteal => ItemId::HitRing,
        Stat::Damage => ItemId::DamageRing,
        Stat::MeleeDamage => ItemId::MeleeRing,
        Stat::RangedDamage => ItemId::RangedRing,
        Stat::AttackSpeed => ItemId::SpeedRing,
        Stat::CritChance => ItemId::CritRing,
        Stat::Armor => ItemId::ArmorRing,
        Stat::Dodge => ItemId::DodgeRing,
        Stat::Speed => ItemId::MoveRing,
        Stat::Luck => ItemId::LuckRing,
        Stat::Harvest => ItemId::HarvestRing,
        Stat::Range => ItemId::RangeRing,
        Stat::Explosion => ItemId::BlastRing,
    }
}

/// The entry a choice card shows: either the weapon it grants or the matching
/// 3D relic for a stat upgrade, lit in the choice's rarity tier.
fn choice_slot(game: &Game, slot: u8) -> Option<SlotEntryData> {
    let choice = game.choices.get(usize::from(slot))?;
    let kind = match choice.kind {
        crate::sim::UpgradeKind::Weapon(weapon, _) => EntryKind::Weapon(weapon),
        crate::sim::UpgradeKind::Middleware(mw, _) => EntryKind::Middleware(mw),
        crate::sim::UpgradeKind::Stat(stat) => EntryKind::Item(stat_preview_item(stat)),
    };
    Some(SlotEntryData {
        kind,
        tier: choice.tier,
        met: true,
        picked: false,
    })
}

#[compose]
pub fn levelup(game: model!(Game)) -> Entity {
    ui! {
        View (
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
            levelup_content (game.clone())
        }
    }
}

#[compose]
fn levelup_content(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: ${ crate::ui::safe_area::current().top },
            left: ${ crate::ui::safe_area::current().left },
            width: ${ crate::ui::safe_area::current().width() },
            height: ${ crate::ui::safe_area::current().height() },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            padding: @width { pad(width, theme::GAP_XS, 0) },
            container: true
        ) {
            Column (
                width: @width { Dimension::px((width.to_int() - 16).clamp(1, PANEL_W_WIDE)) },
                min_width: 0,
                padding: @width { pad(width, theme::GAP_SM, theme::GAP_LG) },
                row_gap: @width { gap(width, theme::GAP_XS, theme::GAP_MD) },
                column_gap: @width { gap(width, theme::GAP_XS, theme::GAP_MD) },
                align: AlignItems::Stretch,
                container: true
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: ColorToken::Primary,
                },
                Glint {
                    game: game.clone(),
                    period_ms: PANEL_GLINT_MS,
                },
            ] {
                Row (
                    width: Dimension::FULL,
                    align: AlignItems::Center,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Text (
                        style: TITLE,
                        font_size: @width { title_size(width) },
                        height: @width { Dimension::px(line_box(title_size(width))) },
                        text: ${ i18n::LEVEL_UP }
                    )
                    Text (
                        visible: @width { width >= Fixed::from_int(420) },
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ i18n::CHOOSE_UPGRADE }
                    )
                    Row (
                        height: ${ if super::safe_area::current().content_height() < 300 { 32 } else { 40 } },
                        padding: Padding::hv_px(10, 0),
                        gap: theme::GAP_XS,
                        justify: JustifyContent::Center,
                        align: AlignItems::Center
                    ) [
                        Surface {
                            skin: Skin::Quiet,
                            accent: ColorToken::OnSurfaceVariant,
                        },
                        InteractionFeedback,
                    ] {
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::OnSurface,
                            text: ${ pass_label(game.input_mode()) }
                        )
                        prompt_cap (game.clone(), PromptKind::Lock)
                    } on Tap { game.skip_upgrade(); }
                }
                Row (
                    width: Dimension::FULL,
                    row_gap: theme::GAP_SM,
                    column_gap: theme::GAP_SM,
                    wrap: FlexWrap::Wrap,
                    justify: JustifyContent::Center,
                    container: true
                ) {
                    walk ${ 0..4usize } with index by index {
                        choice_card (game.clone(), index)
                    }
                }
                View (
                    width: Dimension::FULL,
                    align: AlignItems::Center,
                    visible: @width { !is_compact(width) }
                ) {
                    Row (
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        visible: ${ game.input_mode() == InputMode::Keyboard }
                    ) {
                        digit_hint (${ i18n::CHOOSE_UPGRADE })
                    }
                    Text (
                        visible: ${ game.input_mode() == InputMode::Gamepad },
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${ i18n::LEVELUP_PAD_HINT }
                    )
                }
            }
        }
    }
}

/// One upgrade choice. The rarity skin follows the choice's tier, so the
/// fixed-size holder carries one variant per accent; the visible one owns the
/// body and takes the tap.
#[compose]
fn choice_card(game: model!(Game), index: usize) -> Entity {
    ui! {
        View (
            width: @width { card_width(width, columns()) },
            min_width: 0,
            height: ${ Dimension::px(card_height()) },
            translate_y: ${ Fixed::from_int(DEAL_RISE) * (Fixed::ONE - deal_progress(&game, index)) },
            scale_x: ${ deal_scale(&game, index) },
            scale_y: ${ deal_scale(&game, index) }
        ) [
            CardSlot {
                slot: index as u8,
                live: levelup_live,
            },
            CardEntry {
                slot: index as u8,
                resolve: choice_slot,
            },
        ] {
            Surface (
                skin: Skin::Rarity,
                accent: ${ theme::TIER[usize::from(game.choices()[index].tier.clamp(1, 4) - 1)] },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                InteractionFeedback,
            ] on Tap { game.choose_upgrade(index); } {
                choice_body (game.clone(), index)
            }
            View (
                visible: ${ game.choices()[index].tier >= 3 },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Glint { game: game.clone(), period_ms: CARD_GLINT_MS + index as u32 * CARD_GLINT_STEP_MS },
                IgnoreHitTest,
            ]
            // Keyboard / gamepad focus halo around the highlighted upgrade card.
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.focus_index() == index as u8 && game.input_mode() != InputMode::Touch }
            ) [
                Pulse { game: game.clone(), accent: ColorToken::Primary, period_ms: 1800 },
                IgnoreHitTest,
            ]
            // The skins above paint over earlier children, so the model slots
            // come last and sit on top of whichever variant is showing.
            View (
                visible: ${ !small_icon() },
                position: Position::Absolute, left: SLOT_LEFT_WIDE,
                top: ${ (card_height() - SLOT_WIDE) / 2 },
                width: SLOT_WIDE, height: SLOT_WIDE
            ) [IgnoreHitTest] {
                card_model_entry (game.clone(), index as u8, Some(choice_slot), SLOT_WIDE, 0, 0)
            }
            View (
                visible: ${ small_icon() },
                position: Position::Absolute, left: SLOT_LEFT_COMPACT,
                top: ${ (card_height() - SLOT_COMPACT) / 2 },
                width: SLOT_COMPACT, height: SLOT_COMPACT
            ) [IgnoreHitTest] {
                card_model_entry (game.clone(), index as u8, Some(choice_slot), SLOT_COMPACT, 0, 0)
            }
        }
    }
}

/// What a choice card shows: tier pips, key cap, what it is, what it grants
/// and the definition's flavour line. Short screens reserve a row for
/// the name before making room for the description.
#[compose]
fn choice_body(game: model!(Game), index: usize) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            height: Dimension::FULL,
            padding: @width { card_padding(width) },
            row_gap: @width { gap(width, 2, 4) },
            column_gap: @width { gap(width, 2, 4) },
            align: AlignItems::Stretch
        ) [
            IgnoreHitTest,
        ] {
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                visible: ${ card_height() >= 80 }
            ) {
                tier_pips (${ game.choices()[index].tier })
                View (visible: ${ game.input_mode() == InputMode::Keyboard }) {
                    digit_cap (index as u8 + 1)
                }
            }
            Row (
                width: Dimension::FULL,
                gap: theme::GAP_XS,
                align: AlignItems::Center,
                visible: ${ card_height() < 80 }
            ) {
                tier_pips (${ game.choices()[index].tier })
                View (visible: ${ game.input_mode() == InputMode::Keyboard }) {
                    digit_cap (index as u8 + 1)
                }
                Text (
                    grow: 1,
                    min_width: 0,
                    style: CARD_NAME,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ choice_phrase(game.choices()[index]) }
                )
            }
            Text (
                style: CARD_NAME,
                font_size: ${ if card_height() < 100 { theme::TEXT_CAPTION } else { theme::TEXT_BODY } },
                height: ${
                    Dimension::px(
                        line_box(
                            if card_height() < 100 { theme::TEXT_CAPTION } else { theme::TEXT_BODY },
                        ),
                    )
                },
                visible: ${ card_height() >= 80 },
                text: ${ choice_phrase(game.choices()[index]) }
            )
            Text (
                style: FIGURE,
                visible: ${ choice_is_stat(game.choices()[index]) },
                height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                text: ${ format_args!("{}", choice_grant(game.choices() [index])) },
                capacity: 12
            )
            Row (
                width: Dimension::FULL,
                height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                gap: theme::GAP_XS,
                visible: ${ matches!(game.choices() [index].kind, crate ::sim::UpgradeKind::Weapon(..)) }
            ) {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::phrase(Stat::Damage.meta().name) }
                )
                Text (
                    style: FIGURE,
                    height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                    text: ${ format_args!("{}", weapon_damage_of(& game, index)) },
                    capacity: 8
                )
            }
            Row (
                width: Dimension::FULL,
                height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                gap: theme::GAP_XS,
                visible: ${ matches!(game.choices() [index].kind, crate ::sim::UpgradeKind::Middleware(..)) }
            ) {
                View (
                    height: Dimension::px(20),
                    padding: Padding::hv_px(6, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    shrink: 0
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: theme::TIER[2],
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::TIER[2],
                        text: ${ i18n::UPGRADE_MIDDLEWARE_TAG }
                    )
                }
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        match game.choices()[index].kind {
                            crate::sim::UpgradeKind::Middleware(id, _) => {
                                match id.def().scope {
                                    crate::data::MiddlewareScope::Downstream => i18n::SCOPE_DOWNSTREAM,
                                    crate::data::MiddlewareScope::BothNeighbors => i18n::SCOPE_BOTH,
                                }
                            }
                            _ => i18n::MIDDLEWARE_TAG,
                        }
                    }
                )
            }
            Text (
                style: CARD_NOTE,
                visible: ${ card_height() >= 114 },
                height: Dimension::px(line_box(theme::TEXT_CAPTION) * 2),
                text: ${ choice_note(game.choices()[index]) }
            )
        }
    }
}

/// Damage of the weapon a choice grants.
fn weapon_damage_of(game: &GameHandle, index: usize) -> i32 {
    let choice = game.choices()[index];
    match choice.kind {
        crate::sim::UpgradeKind::Weapon(id, tier) => weapon_damage(id, tier),
        crate::sim::UpgradeKind::Stat(_) | crate::sim::UpgradeKind::Middleware(_, _) => 0,
    }
}

/// 0.0 before a card's turn in the entrance deal, easing to 1.0 once it has
/// settled. The deal counts from the moment the phase opened.
fn deal_progress(game: &GameHandle, slot: usize) -> Fixed {
    let since = game
        .clock_ms()
        .saturating_sub(game.phase_ms())
        .saturating_sub(slot as u64 * STAGGER_MS);
    let t = Fixed::from_ratio(since.min(DEAL_MS) as i32, DEAL_MS as i32);
    let inv = Fixed::ONE - t;
    Fixed::ONE - inv * inv
}

/// Scale a card has reached in the deal: it pops from slightly small to size.
/// The surface painters ignore a widget's opacity, so the deal reads through
/// position and scale instead of a fade.
fn deal_scale(game: &GameHandle, slot: usize) -> Fixed {
    Fixed::ONE - (Fixed::ONE - deal_progress(game, slot)) * Fixed::from_ratio(14, 100)
}
