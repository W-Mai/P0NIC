//! Achievements: the sixty-four goals, reached ones first and lit, each with
//! its progress against its target and what it unlocks. The same page arrows
//! as the codex turn the list.
//!
//! This module also owns the unlock banner: a plate that drops in at the top
//! of whatever screen is up for a couple of seconds when an achievement
//! completes. `SimEvent::AchievementUnlocked` never reaches the view layer, so
//! the banner watches the meta state's done bits for a fresh one instead.

use core::cell::RefCell;

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::widgets::Text;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::audio;
use crate::data::{ACH_COUNT, ACHIEVEMENTS, AchCond, AchReward, AchievementDef};
use crate::i18n;
use crate::input::InputMode;
use crate::model::{Game, GameHandle, Screen};
use crate::sim::MetaState;
use crate::theme;
use crate::ui::codex::{last_page_of, meta_ui, turn_page};
use crate::ui::surface::{Backdrop, Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CAPTION_START, LABEL, PROMPT_BACK, card_width, gap, is_compact, line_box, pad, pick,
    prompt_cap,
};
use crate::view::menu::{CardSlot, card_focus, card_model, cards_compact, pin_card};
use crate::view::models::EntryKind;

/// Achievements per page: two columns of six on a desktop viewport, one column
/// of four on the compact one.
pub(crate) const WIDE_PER_PAGE: usize = 12;
pub(crate) const COMPACT_PER_PAGE: usize = 4;
/// Columns per row, rows per page, card height and gap at each size. The grid
/// declares its own height: the flex pass measures a wrapping row as one line.
const WIDE_COLUMNS: i32 = 2;
const COMPACT_COLUMNS: i32 = 1;
const WIDE_ROWS: i32 = 6;
const COMPACT_ROWS: i32 = 4;
const WIDE_CARD_H: i32 = 46;
const COMPACT_CARD_H: i32 = 26;
const WIDE_GAP: i32 = 6;
const COMPACT_GAP: i32 = 3;
/// The square a card gives its trophy or model, at each size.
const WIDE_SLOT: i32 = 38;
const COMPACT_SLOT: i32 = 20;
/// What the detail strip shows while no card is focused.
const NOTHING: Phrase = Phrase::new("", "");

/// Height of a wrapping grid: its rows, their gaps and nothing else.
const fn grid_h(rows: i32, card: i32, gap: i32) -> i32 {
    rows * card + gap * (rows - 1)
}
/// How long the unlock banner stays up.
const BANNER_MS: u64 = 4_500;

const ACHIEVEMENTS_TITLE: Phrase = Phrase::new("Achievements", "成就");
const UNLOCKED: Phrase = Phrase::new("Achievement unlocked", "成就达成");
const DONE: Phrase = Phrase::new("Done", "达成");
const BACK: Phrase = Phrase::new("Back", "返回");
const PAGE: Phrase = Phrase::new("Page", "页");

/// The banner's memory: which done bits it has already shown, and the one it
/// is showing now with the time it comes down.
struct Banner {
    primed: bool,
    /// Room for 512 achievements; the meta state brings however many words it
    /// needs and `copy_words` copies the overlap.
    seen: [u64; 8],
    current: Option<(u16, u64)>,
    pending: [u16; 16],
    pending_len: usize,
}

thread_local! {
    static BANNER: RefCell<Banner> = const {
        RefCell::new(Banner {
            primed: false,
            seen: [0; 8],
            current: None,
            pending: [0; 16],
            pending_len: 0,
        })
    };
    /// The settled save's bytes the banner last baselined against, so a save
    /// that arrives or settles after the first paint re-baselines it instead
    /// of firing for everything it holds.
    static BASELINE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Queue a newly settled achievement unlock for sequential toast display.
pub fn enqueue_unlocked(id: u16) {
    BANNER.with(|cell| {
        let mut banner = cell.borrow_mut();
        let word = usize::from(id) / 64;
        let bit = 1u64 << (usize::from(id) % 64);
        if word < banner.seen.len() {
            banner.seen[word] |= bit;
        }
        let idx = banner.pending_len;
        if idx < banner.pending.len() && !banner.pending[..idx].contains(&id) {
            banner.pending[idx] = id;
            banner.pending_len = idx + 1;
        }
    });
}

fn pop_pending(banner: &mut Banner) -> Option<u16> {
    if banner.pending_len == 0 {
        return None;
    }
    let id = banner.pending[0];
    for i in 1..banner.pending_len {
        banner.pending[i - 1] = banner.pending[i];
    }
    banner.pending_len -= 1;
    Some(id)
}

/// The achievement the banner should be showing right now, if any. The first
/// look only records what is already done, so a loaded save does not fire a
/// banner for everything it has ever earned.
fn banner_id(game: &GameHandle) -> Option<u16> {
    let _ = game.revision();
    let (ach, now) = game.read(|game| (game.sim.meta.ach, game.clock_ms));
    // Comparing the saved bytes costs nothing per frame; decoding them only
    // happens when the save actually changed.
    let rebased = BASELINE.with(|cell| {
        let mut stored = cell.borrow_mut();
        game.read(|game| {
            game.save.read(|save| {
                if stored.as_slice() == save.meta_bytes.as_slice() {
                    return false;
                }
                stored.clear();
                stored.extend_from_slice(&save.meta_bytes);
                true
            })
        })
    });
    BANNER.with(|cell| {
        let mut banner = cell.borrow_mut();
        if rebased || !banner.primed {
            banner.primed = true;
            let saved = game.read(|game| {
                game.save
                    .read(|save| MetaState::decode(&save.meta_bytes).map(|meta| meta.ach))
            });
            copy_words(&mut banner.seen, saved.as_ref().unwrap_or(&ach));
            if let Some((id, until)) = banner.current
                && now < until
            {
                return Some(id);
            }
            if let Some(next) = pop_pending(&mut banner) {
                banner.current = Some((next, now + BANNER_MS));
                return Some(next);
            }
            banner.current = None;
            return None;
        }
        if banner.current.is_some_and(|(_, until)| now < until) {
            return banner.current.map(|(id, _)| id);
        }
        if let Some(next) = pop_pending(&mut banner) {
            banner.current = Some((next, now + BANNER_MS));
            return Some(next);
        }
        let mut fresh = None;
        for (index, word) in ach.iter().enumerate() {
            let mut bits = word & !banner.seen.get(index).copied().unwrap_or(0);
            while bits != 0 && fresh.is_none() {
                fresh = Some((index * 64 + bits.trailing_zeros() as usize) as u16);
                bits &= bits - 1;
            }
        }
        copy_words(&mut banner.seen, &ach);
        banner.current = fresh.map(|id| (id, now + BANNER_MS));
        fresh
    })
}

/// Copy the meta state's done words into the banner's memory. The two are
/// sized independently — the banner keeps room for 128 achievements — so this
/// copies what exists and leaves the rest alone.
fn copy_words(into: &mut [u64; 8], from: &[u64]) {
    for (slot, word) in into.iter_mut().zip(from.iter()) {
        *slot = *word;
    }
}

/// The achievement the banner is showing right now, if any, without driving
/// it. Tests read this to assert the banner came up and came down.
pub fn banner_showing() -> Option<u16> {
    BANNER.with(|cell| cell.borrow().current.map(|(id, _)| id))
}

/// The name of the achievement the banner is showing.
fn banner_name(game: &GameHandle) -> Phrase {
    banner_id(game)
        .map(|id| i18n::phrase(ACHIEVEMENTS[usize::from(id)].name))
        .unwrap_or(UNLOCKED)
}

/// How many achievements have been reached, which is where the pending ones
/// start in the sorted list.
fn done_count(meta: &MetaState) -> usize {
    (0..ACH_COUNT).filter(|&a| meta.ach_done(a as u16)).count()
}

/// The k-th reached achievement in id order.
fn nth_done(meta: &MetaState, k: usize) -> Option<u16> {
    (0..ACH_COUNT)
        .filter(|&a| meta.ach_done(a as u16))
        .nth(k)
        .map(|a| a as u16)
}

/// The k-th unreached achievement in id order.
fn nth_pending(meta: &MetaState, k: usize) -> Option<u16> {
    (0..ACH_COUNT)
        .filter(|&a| !meta.ach_done(a as u16))
        .nth(k)
        .map(|a| a as u16)
}

/// The achievement sitting in `slot` of the sorted list: reached ones first,
/// then the rest, each in id order.
fn slot_achievement(game: &GameHandle, slot: usize) -> Option<u16> {
    let _ = game.revision();
    game.read(|game| {
        let meta = &game.sim.meta;
        let done = done_count(meta);
        if slot < done {
            nth_done(meta, slot)
        } else {
            nth_pending(meta, slot - done)
        }
    })
}

/// The slots on the current page.
fn slot_range(per_page: usize) -> core::ops::Range<usize> {
    let state = meta_ui().get();
    let index = if per_page == WIDE_PER_PAGE {
        state.page
    } else {
        state.page_compact
    };
    let page = usize::from(index).min(last_page_of(ACH_COUNT, per_page));
    let start = page * per_page;
    start..(start + per_page).min(ACH_COUNT)
}

/// The reward an achievement grants, as a phrase, or `None` when it grants
/// nothing.
fn reward_phrase(reward: AchReward) -> Option<Phrase> {
    match reward {
        AchReward::None => None,
        AchReward::Item(id) => Some(i18n::phrase(id.def().name)),
        AchReward::Weapon(id) => Some(i18n::phrase(id.def().name)),
        AchReward::Character(id) => Some(i18n::phrase(id.def().name)),
    }
}

fn slot_reached(game: &GameHandle, slot: usize) -> bool {
    let _ = game.revision();
    slot_achievement(game, slot).is_some_and(|id| game.read(|game| game.sim.meta.ach_done(id)))
}

fn slot_name(game: &GameHandle, slot: usize) -> Phrase {
    slot_achievement(game, slot)
        .map(|id| i18n::phrase(ACHIEVEMENTS[usize::from(id)].name))
        .unwrap_or(DONE)
}

fn slot_desc(game: &GameHandle, slot: usize) -> Phrase {
    slot_achievement(game, slot)
        .map(|id| i18n::phrase(ACHIEVEMENTS[usize::from(id)].desc))
        .unwrap_or(DONE)
}

/// Progress against target, clamped to the target so a reached one reads full.
fn slot_progress(game: &GameHandle, slot: usize) -> (u32, u32) {
    let Some(id) = slot_achievement(game, slot) else {
        return (0, 0);
    };
    let _ = game.revision();
    let (current, target) = game.read(|game| game.sim.meta.ach_progress(id));
    (current.min(target), target)
}

fn slot_reward(game: &GameHandle, slot: usize) -> Option<Phrase> {
    slot_achievement(game, slot).and_then(|id| reward_phrase(ACHIEVEMENTS[usize::from(id)].reward))
}

/// The current page and the last one at a layout's page size, counted from
/// one.
fn page_number(per_page: usize) -> (u8, u8) {
    let state = meta_ui().get();
    let last = last_page_of(ACH_COUNT, per_page) as u8;
    let index = if per_page == WIDE_PER_PAGE {
        state.page
    } else {
        state.page_compact
    };
    (index.min(last) + 1, last + 1)
}

/// What the card in `slot` shows: the item a combo condition names, else a
/// trophy in the metal its reward earns. Achievements are never hidden, so a
/// card always shows its real colours. `slot` counts from the page start.
pub fn slot_entry(game: &GameHandle, slot: usize, compact: bool) -> (EntryKind, bool) {
    let per_page = if compact {
        COMPACT_PER_PAGE
    } else {
        WIDE_PER_PAGE
    };
    let range = slot_range(per_page);
    let Some(id) = slot_achievement(game, range.start + slot) else {
        return (EntryKind::Trophy(0), true);
    };
    (achievement_kind(&ACHIEVEMENTS[usize::from(id)]), true)
}

/// An achievement's model: the item its combo condition names, else a trophy —
/// bronze for no reward, silver for an item, gold for a weapon and the gem cup
/// for a character.
fn achievement_kind(def: &AchievementDef) -> EntryKind {
    if let AchCond::Combo(first, _) = def.cond {
        return EntryKind::Item(first);
    }
    EntryKind::Trophy(match def.reward {
        AchReward::None => 0,
        AchReward::Item(_) => 1,
        AchReward::Weapon(_) => 2,
        AchReward::Character(_) => 3,
    })
}

/// The unlock banner: a plate at the top of the screen, over whatever is up.
#[compose]
pub fn achievement_banner(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ banner_id(&game).is_some() },
            position: Position::Absolute,
            top: @width { pick(width, 14, 12) },
            left: 0,
            width: Dimension::FULL,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [IgnoreHitTest] {
            Row (
                padding: @width { banner_pad(width) },
                gap: theme::GAP_SM,
                align: AlignItems::Center
            ) [
                Surface { skin: Skin::Primary, accent: ColorToken::Primary },
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnPrimary,
                    text: ${ UNLOCKED }
                )
                Text (
                    style: LABEL,
                    height: Dimension::px(line_box(theme::TEXT_BODY)),
                    text_color: ColorToken::OnPrimary,
                    text: ${ banner_name(&game) },
                    capacity: 64
                )
            }
        }
    }
}

/// The banner's padding. A compact screen puts the results panel's headline
/// right under the banner, so there the plate sits flush with the top edge
/// and is thinner.
fn banner_pad(width: Fixed) -> Padding {
    Padding::hv_px(14, pick(width, 2, 8))
}

/// The achievements screen: a backdrop, a panel, and a page of the sorted list.
#[compose]
pub fn achievements(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.screen() == Screen::Title && meta_ui().get().open && meta_ui().get().achievements && !meta_ui().get().records },
            width: Dimension::FULL,
            height: Dimension::FULL
        ) {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Backdrop { glow: true, game: game.clone() },
            ]
            Column (
                width: Dimension::FULL,
                height: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                padding: @width { pad(width, 6, 24) },
                container: true
            ) {
                Column (
                    width: Dimension::FULL,
                    max_width: 1040,
                    padding: @width { pad(width, 6, 16) },
                    row_gap: @width { gap(width, 4, 8) },
                    column_gap: @width { gap(width, 4, 8) },
                    align: AlignItems::Stretch,
                    container: true
                ) [
                    Surface { skin: Skin::Panel, accent: ColorToken::Primary },
                ] {
                    achievements_head (game.clone())
                    View (width: Dimension::FULL, visible: @width { !is_compact(width) }) {
                        achievements_body_wide (game.clone())
                    }
                    View (width: Dimension::FULL, visible: @width { is_compact(width) }) {
                        achievements_body_compact (game.clone())
                    }
                    achievements_detail (game.clone())
                    achievements_foot (game.clone())
                }
            }
        }
    }
}

/// Panel head: the screen's name and how many are reached.
#[compose]
fn achievements_head(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            gap: theme::GAP_SM,
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween
        ) {
            Text (
                style: CAPTION_START,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ ACHIEVEMENTS_TITLE }
            )
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurfaceVariant,
                text: ${
                    format_args!(
                        "{} {}/{}",
                        DONE.get(),
                        game.read(|game| done_count(&game.sim.meta)),
                        ACH_COUNT
                    )
                },
                capacity: 32
            )
        }
    }
}

/// The current page of the sorted list, two to a row.
#[compose]
fn achievements_body_wide(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            wrap: FlexWrap::Wrap,
            container: true,
            height: Dimension::px(grid_h(WIDE_ROWS, WIDE_CARD_H, WIDE_GAP)),
            row_gap: Dimension::px(WIDE_GAP),
            column_gap: Dimension::px(WIDE_GAP),
            align: AlignItems::Stretch,
            justify: JustifyContent::Center
        ) {
            walk ${ slot_range(WIDE_PER_PAGE) } with slot by slot {
                achievement_card_wide (game.clone(), slot)
            }
        }
    }
}

/// The achievement the pointer is over, or the one a tap pinned: its name and
/// what it asks for. The strip keeps its height either way, so a description
/// never moves the list or covers a card.
#[compose]
fn achievements_detail(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
            align: AlignItems::Center,
            gap: theme::GAP_SM
        ) {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::Primary,
                text: ${ detail_name(&game) },
                capacity: 48
            )
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurfaceVariant,
                text: ${ detail_desc(&game) },
                capacity: 160
            )
        }
    }
}

/// The sorted slot the focused card shows, when a card is focused.
fn focused_slot(game: &GameHandle) -> Option<usize> {
    let _ = game.revision();
    let slot = usize::from(card_focus()?);
    let per_page = if cards_compact() {
        COMPACT_PER_PAGE
    } else {
        WIDE_PER_PAGE
    };
    let range = slot_range(per_page);
    let slot = range.start + slot;
    (slot < range.end).then_some(slot)
}

/// The focused achievement's name, or nothing while no card is focused.
fn detail_name(game: &GameHandle) -> Phrase {
    focused_slot(game).map_or(NOTHING, |slot| slot_name(game, slot))
}

/// The focused achievement's description.
fn detail_desc(game: &GameHandle) -> Phrase {
    focused_slot(game).map_or(NOTHING, |slot| slot_desc(game, slot))
}

/// The same page on the compact viewport, one to a row.
#[compose]
fn achievements_body_compact(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            wrap: FlexWrap::Wrap,
            container: true,
            height: Dimension::px(grid_h(COMPACT_ROWS, COMPACT_CARD_H, COMPACT_GAP)),
            row_gap: Dimension::px(COMPACT_GAP),
            column_gap: Dimension::px(COMPACT_GAP),
            align: AlignItems::Stretch,
            justify: JustifyContent::Center
        ) {
            walk ${ slot_range(COMPACT_PER_PAGE) } with slot by slot {
                achievement_card_compact (game.clone(), slot)
            }
        }
    }
}

/// Whether the achievement cards are on screen: the meta screen is open on
/// the achievement list rather than a collection tab.
fn achievements_live(game: &Game) -> bool {
    let state = meta_ui().get();
    game.screen == Screen::Title && state.open && state.achievements && !state.records
}

/// One achievement on a desktop viewport: reached ones wear the selected card,
/// the rest a plain one.
#[compose]
fn achievement_card_wide(game: model!(Game), slot: usize) -> Entity {
    let page_slot = (slot - slot_range(WIDE_PER_PAGE).start) as u8;
    ui! {
        Column (
            width: @width { card_width(width, WIDE_COLUMNS) },
            height: Dimension::px(WIDE_CARD_H),
            align: AlignItems::Stretch
        ) [
            CardSlot { slot: page_slot, live: achievements_live },
        ] on Tap {
            pin_card(page_slot);
        } {
            View (
                visible: ${ slot_reached(&game, slot) },
                width: Dimension::FULL,
                padding: Padding {
                    left: Dimension::px(8 + WIDE_SLOT + 6),
                    right: Dimension::px(8),
                    top: Dimension::px(4),
                    bottom: Dimension::px(4)
                },
                align: AlignItems::Stretch
            ) [
                Surface { skin: Skin::CardSelected, accent: ColorToken::Primary },
            ] {
                card_lines (game.clone(), slot, true)
            }
            View (
                visible: ${ !slot_reached(&game, slot) },
                width: Dimension::FULL,
                padding: Padding {
                    left: Dimension::px(8 + WIDE_SLOT + 6),
                    right: Dimension::px(8),
                    top: Dimension::px(4),
                    bottom: Dimension::px(4)
                },
                align: AlignItems::Stretch
            ) [
                Surface { skin: Skin::Card, accent: ColorToken::Primary },
            ] {
                card_lines (game.clone(), slot, false)
            }
            card_model (game.clone(), page_slot, WIDE_SLOT, 8, (WIDE_CARD_H - WIDE_SLOT) / 2)
        }
    }
}

/// The same card on the compact viewport, one to a row.
#[compose]
fn achievement_card_compact(game: model!(Game), slot: usize) -> Entity {
    let page_slot = (slot - slot_range(COMPACT_PER_PAGE).start) as u8;
    ui! {
        Column (
            width: @width { card_width(width, COMPACT_COLUMNS) },
            height: Dimension::px(COMPACT_CARD_H),
            align: AlignItems::Stretch
        ) [
            CardSlot { slot: page_slot, live: achievements_live },
        ] on Tap {
            pin_card(page_slot);
        } {
            View (
                visible: ${ slot_reached(&game, slot) },
                width: Dimension::FULL,
                padding: Padding {
                    left: Dimension::px(6 + COMPACT_SLOT + 4),
                    right: Dimension::px(6),
                    top: Dimension::px(3),
                    bottom: Dimension::px(3)
                },
                align: AlignItems::Stretch
            ) [
                Surface { skin: Skin::CardSelected, accent: ColorToken::Primary },
            ] {
                card_lines (game.clone(), slot, true)
            }
            View (
                visible: ${ !slot_reached(&game, slot) },
                width: Dimension::FULL,
                padding: Padding {
                    left: Dimension::px(6 + COMPACT_SLOT + 4),
                    right: Dimension::px(6),
                    top: Dimension::px(3),
                    bottom: Dimension::px(3)
                },
                align: AlignItems::Stretch
            ) [
                Surface { skin: Skin::Card, accent: ColorToken::Primary },
            ] {
                card_lines (game.clone(), slot, false)
            }
            card_model (game.clone(), page_slot, COMPACT_SLOT, 6, (COMPACT_CARD_H - COMPACT_SLOT) / 2)
        }
    }
}

/// The two lines of an achievement card: name with its progress, then the
/// description with what it unlocks.
#[compose]
fn card_lines(game: model!(Game), slot: usize, reached: bool) -> Entity {
    ui! {
        Column (width: Dimension::FULL, align: AlignItems::Stretch, row_gap: 0, column_gap: 0) {
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if reached { ColorToken::Primary } else { ColorToken::OnSurface }
                    },
                    text: ${ slot_name(&game, slot) },
                    capacity: 48
                )
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        format_args!(
                            "{}/{}",
                            slot_progress(&game, slot).0,
                            slot_progress(&game, slot).1
                        )
                    },
                    capacity: 32
                )
            }
            Row (
                width: Dimension::FULL,
                visible: @width { !is_compact(width) },
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ slot_desc(&game, slot) },
                    capacity: 96
                )
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::Primary,
                    visible: ${ slot_reward(&game, slot).is_some() },
                    text: ${ slot_reward(&game, slot).unwrap_or(DONE) },
                    capacity: 48
                )
            }
        }
    }
}

/// Panel foot: the way back and the page turner.
#[compose]
fn achievements_foot(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            gap: theme::GAP_SM,
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween
        ) {
            View (
                height: Dimension::px(22),
                padding: (Dimension::px(8), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                gap: theme::GAP_XS
            ) [
                Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
                InteractionFeedback,
            ] on Tap {
                audio::queue_ui(&game, audio::UI_MOVE);
                meta_ui().update(|state| { state.open = false; });
            } {
                prompt_cap (game.clone(), PROMPT_BACK)
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ BACK }
                )
            }
            View (visible: @width { !is_compact(width) }) [IgnoreHitTest] {
                Text (
                    visible: ${ game.input_mode() == InputMode::Gamepad },
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ i18n::CODEX_PAD_HINT }
                )
            }
            Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                page_arrow (game.clone(), false)
                Text (
                    style: CAPTION,
                    visible: @width { !is_compact(width) },
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${
                        format_args!(
                            "{} {}/{}",
                            PAGE.get(),
                            page_number(WIDE_PER_PAGE).0,
                            page_number(WIDE_PER_PAGE).1
                        )
                    },
                    capacity: 32
                )
                Text (
                    style: CAPTION,
                    visible: @width { is_compact(width) },
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${
                        format_args!(
                            "{} {}/{}",
                            PAGE.get(),
                            page_number(COMPACT_PER_PAGE).0,
                            page_number(COMPACT_PER_PAGE).1
                        )
                    },
                    capacity: 32
                )
                page_arrow (game.clone(), true)
            }
        }
    }
}

/// One page arrow; the left one is hidden on the first page.
#[compose]
fn page_arrow(game: model!(Game), forward: bool) -> Entity {
    ui! {
        View (
            visible: ${ forward || meta_ui().get().page > 0 || meta_ui().get().page_compact > 0 },
            width: Dimension::px(28),
            height: Dimension::px(22),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface { skin: Skin::Quiet, accent: ColorToken::Primary },
            InteractionFeedback,
        ] on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            turn_page(
                forward,
                last_page_of(ACH_COUNT, WIDE_PER_PAGE) as u8,
                last_page_of(ACH_COUNT, COMPACT_PER_PAGE) as u8,
            );
        } {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ if forward { ">" } else { "<" } }
            )
        }
    }
}
