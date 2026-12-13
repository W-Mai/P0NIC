//! Level-up overlay: four upgrade choices, pick with a click or digits 1-4.
//!
//! The overlay keeps its scrim and centred panel. Every box wears a [`Surface`]
//! and every label sits in a line box, so the four cards read as one family
//! with the rest of the menus. A card's width comes from the panel's content
//! width, never from its own content, so the panel cannot be pushed wider than
//! the viewport.

use mirui::prelude::*;
use mirui::ui::widgets::Text;
use mirui::ui::{HitTarget, IgnoreHitTest, InteractionFeedback};

use crate::data::{ItemId, Stat};
use crate::i18n;
use crate::input::InputMode;
use crate::model::{Game, GameHandle, Screen};
use crate::sim::Phase;
use crate::theme;
use crate::ui::live::{Glint, Pulse};
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CARD_NAME, CARD_NOTE, DIM, FIGURE, STAT_LABEL, STAT_VALUE, TITLE, card_width,
    choice_grant, choice_is_stat, choice_note, choice_phrase, digit_cap, digit_hint, gap,
    grid_height, is_compact, line_box, pad, pick, tier_pips, title_size, weapon_damage,
};
use crate::view::menu::{CardEntry, CardSlot, SlotEntryData, card_model_compact, card_model_wide};
use crate::view::models::EntryKind;

/// Cards per row: four abreast on a desktop viewport, two rows of two at the
/// headless size.
const PER_ROW_WIDE: i32 = 4;
const PER_ROW_COMPACT: i32 = 2;
const ROWS_COMPACT: i32 = 2;
/// Card height at each size: head, name, figure and a two-line note on a
/// desktop viewport; head-with-name and figure at the headless size.
const CARD_H_COMPACT: i32 = 56;
const CARD_H_WIDE: i32 = 138;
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
const SLOT_COMPACT: i32 = 24;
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
        left: Dimension::px(pick(width, TEXT_LEFT_COMPACT, TEXT_LEFT_WIDE)),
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
            visible: ${ game.screen() == Screen::Arena && game.hud().phase == Phase::LevelUp },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            bg_color: DIM,
            container: true
        ) [HitTarget] {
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
                width: @width { pick(width, Dimension::FULL, Dimension::px(PANEL_W_WIDE)) },
                min_width: 0,
                padding: @width { pad(width, theme::GAP_XS, theme::GAP_LG) },
                row_gap: @width { gap(width, theme::GAP_XS, theme::GAP_MD) },
                column_gap: @width { gap(width, theme::GAP_XS, theme::GAP_MD) },
                align: AlignItems::Stretch,
                container: true
            ) [
                Surface { skin: Skin::Panel, accent: ColorToken::Primary },
                Glint { game: game.clone(), period_ms: PANEL_GLINT_MS },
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
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text: ${ i18n::CHOOSE_UPGRADE }
                    )
                }
                Row (
                    width: Dimension::FULL,
                    row_gap: theme::GAP_SM,
                    column_gap: theme::GAP_SM,
                    wrap: FlexWrap::Wrap,
                    justify: JustifyContent::Center,
                    height: @width { pick(width, grid_height(ROWS_COMPACT, CARD_H_COMPACT), Dimension::px(CARD_H_WIDE)) },
                    container: true
                ) {
                    walk ${ 0..4usize } with index by index {
                        choice_card (game.clone(), index)
                    }
                }
                View (width: Dimension::FULL, align: AlignItems::Center, visible: @width { !is_compact(width) }) {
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
            width: @width { card_width(width, pick(width, PER_ROW_COMPACT, PER_ROW_WIDE)) },
            min_width: 0,
            height: @width { Dimension::px(pick(width, CARD_H_COMPACT, CARD_H_WIDE)) },
            translate_y: ${ Fixed::from_int(DEAL_RISE) * (Fixed::ONE - deal_progress(&game, index)) },
            scale_x: ${ deal_scale(&game, index) },
            scale_y: ${ deal_scale(&game, index) }
        ) [
            CardSlot { slot: index as u8, live: levelup_live },
            CardEntry { slot: index as u8, resolve: choice_slot },
        ] {
            View (
                visible: ${ game.choices()[index].tier <= 1 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[0] },
                InteractionFeedback,
            ] on Tap { game.choose_upgrade(index); } {
                choice_body (game.clone(), index)
            }
            View (
                visible: ${ game.choices()[index].tier == 2 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[1] },
                InteractionFeedback,
            ] on Tap { game.choose_upgrade(index); } {
                choice_body (game.clone(), index)
            }
            View (
                visible: ${ game.choices()[index].tier == 3 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[2] },
                Glint { game: game.clone(), period_ms: CARD_GLINT_MS + index as u32 * CARD_GLINT_STEP_MS },
                InteractionFeedback,
            ] on Tap { game.choose_upgrade(index); } {
                choice_body (game.clone(), index)
            }
            View (
                visible: ${ game.choices()[index].tier >= 4 },
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface { skin: Skin::Rarity, accent: theme::TIER[3] },
                Glint { game: game.clone(), period_ms: CARD_GLINT_MS + index as u32 * CARD_GLINT_STEP_MS },
                InteractionFeedback,
            ] on Tap { game.choose_upgrade(index); } {
                choice_body (game.clone(), index)
            }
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
            card_model_wide (
                game.clone(), index as u8, Some(choice_slot), SLOT_WIDE, SLOT_LEFT_WIDE,
                (CARD_H_WIDE - SLOT_WIDE) / 2
            )
            card_model_compact (
                game.clone(), index as u8, Some(choice_slot), SLOT_COMPACT, SLOT_LEFT_COMPACT,
                (CARD_H_COMPACT - SLOT_COMPACT) / 2
            )
        }
    }
}

/// What a choice card shows: tier pips, key cap, what it is, what it grants
/// and the definition's own flavour line. At the headless size the name shares
/// the head's line and the note is dropped.
#[compose]
fn choice_body(game: model!(Game), index: usize) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            height: Dimension::FULL,
            padding: @width { card_padding(width) },
            row_gap: @width { gap(width, theme::GAP_XS, theme::GAP_SM) },
            column_gap: @width { gap(width, theme::GAP_XS, theme::GAP_SM) },
            align: AlignItems::Stretch
        ) [IgnoreHitTest] {
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                visible: @width { !is_compact(width) }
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
                visible: @width { is_compact(width) }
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
                font_size: theme::TEXT_BODY,
                height: Dimension::px(line_box(theme::TEXT_BODY)),
                visible: @width { !is_compact(width) },
                text: ${ choice_phrase(game.choices()[index]) }
            )
            Text (
                style: FIGURE,
                visible: ${ choice_is_stat(game.choices()[index]) },
                height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                text: ${ format_args!("{}", choice_grant(game.choices()[index])) },
                capacity: 12
            )
            Row (
                width: Dimension::FULL,
                height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                align: AlignItems::Center,
                visible: ${ !choice_is_stat(game.choices()[index]) }
            ) {
                Text (
                    style: STAT_LABEL,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::phrase(Stat::Damage.meta().name) }
                )
                Text (
                    style: STAT_VALUE,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("{}", weapon_damage_of(&game, index)) },
                    capacity: 8
                )
            }
            Text (
                style: CARD_NOTE,
                visible: @width { !is_compact(width) },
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
        crate::sim::UpgradeKind::Stat(_) => 0,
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
