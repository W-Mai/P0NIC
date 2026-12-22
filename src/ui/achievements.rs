//! Achievements: reached goals first and lit, each with
//! its progress against its target and what it unlocks. The same page arrows
//! as the codex turn the list.
//!
//! This module also owns the unlock banner: a plate that drops in at the top
//! of whatever screen is up for a couple of seconds when an achievement
//! completes. Settlement queues the new IDs, while a loaded profile is
//! baselined silently.

use core::cell::RefCell;

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::audio;
use crate::data::{ACH_COUNT, ACHIEVEMENTS, AchCond, AchReward, AchievementDef, RunStat};
use crate::i18n;
use crate::input::InputMode;
use crate::model::{Game, GameHandle, Screen};
use crate::sim::MetaState;
use crate::theme;
use crate::ui::codex::{jump_page, last_page_of, meta_ui};
use crate::ui::pixel_bar::PixelBar;
use crate::ui::surface::{Backdrop, Skin, Surface};
use crate::ui::widgets::{
    CAPTION, CAPTION_START, LABEL, METER_BAR, PROMPT_BACK, is_compact, line_box, pick, prompt_cap,
    ratio,
};
use crate::view::menu::{CardSlot, card_focus, card_model, pin_card};
use crate::view::models::EntryKind;

/// Measure the controls first. Only the remaining safe height is available
/// for trophies, including the last row of a partially filled page.
#[derive(Clone, Copy, Debug)]
struct Layout {
    outer: i32,
    inner: i32,
    gap: i32,
    filter: i32,
    detail: i32,
    footer: i32,
    columns: i32,
    rows: i32,
    card: i32,
    width: i32,
}

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let wide = w >= 840 && h >= 580;
        let short = h < 308;
        let (outer, inner, gap, filter, footer) = if short {
            (4, 6, 3, 24, 26)
        } else if wide {
            (20, 16, 8, 34, 36)
        } else {
            (6, 8, 4, 32, 36)
        };
        let width = ((w - 2 * outer).min(1040) - 2 * inner).max(1);
        let columns = if width >= 516 { 2 } else { 1 };
        let detail = if short { 44 } else { 50 };
        let controls = 2 * (outer + inner) + 22 + 4 + filter + footer + detail + 3 * gap;
        let available = h - controls;
        // Prefer two lines and a meter per card on tall screens. Keep the
        // inspector on short screens, where the cards become single rows.
        let target = if short {
            28
        } else if h < 420 {
            40
        } else {
            50
        };
        let limit = if columns == 1 { 12 } else { 6 };
        let rows = ((available + gap) / (target + gap)).clamp(1, limit);
        let card = ((available + gap) / rows - gap).clamp(24, 64);
        Self {
            outer,
            inner,
            gap,
            filter,
            detail,
            footer,
            columns,
            rows,
            card,
            width,
        }
    }

    fn height(self) -> i32 {
        self.rows * self.card + (self.rows - 1) * self.gap
    }

    fn show_condition(self) -> bool {
        self.card >= 40 && self.card_width() >= 300
    }

    fn card_width(self) -> i32 {
        (self.width - self.gap * (self.columns - 1)) / self.columns
    }
}

fn layout() -> Layout {
    let safe = super::safe_area::current();
    Layout::new(safe.content_width(), safe.content_height())
}

pub(crate) fn page_size() -> usize {
    let grid = layout();
    (grid.rows * grid.columns) as usize
}

/// What the detail strip shows while no card is focused.
const NOTHING: Phrase = Phrase::new("", "");

const ACH_FILTER_LABELS: [Phrase; 4] = [
    Phrase::new("All", "全部"),
    Phrase::new("Unlocked", "已达成"),
    Phrase::new("Locked", "未解锁"),
    Phrase::new("Rewards", "含奖励"),
];
const ACH_REWARD_PREFIX: Phrase = Phrase::new("Unlock", "解锁");
const NO_MATCHES: Phrase = Phrase::new(
    "No achievements match this filter.",
    "没有符合筛选条件的成就。",
);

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
    pending: [u16; ACH_COUNT],
    pending_len: usize,
    settlement: bool,
}

thread_local! {
    static BANNER: RefCell<Banner> = const {
        RefCell::new(Banner {
            primed: false,
            seen: [0; 8],
            current: None,
            pending: [0; ACH_COUNT],
            pending_len: 0,
            settlement: false,
        })
    };
    /// The settled save's bytes the banner last baselined against, so a save
    /// that arrives or settles after the first paint re-baselines it instead
    /// of firing for everything it holds.
    static BASELINE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Queue a newly settled achievement unlock for sequential toast display.
pub fn enqueue_unlocked(id: u16) {
    let Some(def) = ACHIEVEMENTS.get(usize::from(id)) else {
        return;
    };
    BANNER.with(|cell| {
        let mut banner = cell.borrow_mut();
        if !banner.settlement {
            banner.current = None;
            banner.settlement = true;
        }
        let word = usize::from(id) / 64;
        let bit = 1u64 << (usize::from(id) % 64);
        if word < banner.seen.len() {
            banner.seen[word] |= bit;
        }
        let idx = banner.pending_len;
        if idx < banner.pending.len() && !banner.pending[..idx].contains(&id) {
            // The hidden certification should appear on its own result,
            // even when a new profile unlocks dozens of goals in one run.
            if matches!(def.cond, AchCond::Run(RunStat::CleanTower, _)) {
                banner.pending.copy_within(..idx, 1);
                banner.pending[0] = id;
            } else {
                banner.pending[idx] = id;
            }
            banner.pending_len = idx + 1;
        }
    });
}

/// Reviving rolls back the provisional result. Drop only its announcements,
/// including any still waiting behind the currently visible achievement.
pub(crate) fn restore_unlocks(meta: &MetaState) {
    BANNER.with(|cell| {
        let mut banner = cell.borrow_mut();
        copy_words(&mut banner.seen, &meta.ach);
        banner.current = banner.current.filter(|(id, _)| meta.ach_done(*id));
        let mut keep = 0;
        for i in 0..banner.pending_len {
            let id = banner.pending[i];
            if meta.ach_done(id) {
                banner.pending[keep] = id;
                keep += 1;
            }
        }
        banner.pending_len = keep;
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

/// Advances the achievement unlock banner state machine once per animation
/// step so UI `visible:` / `text:` bindings stay pure reads with zero side effects.
#[system(order = Animation)]
pub(crate) fn sync_achievement_banner(game: model!(Game)) {
    if game.aftermath().holding() {
        return;
    }
    let (ach, now, screen) = game.read(|game| (game.sim.meta.ach, game.clock_ms, game.screen));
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
        // Settlement already persisted these goals. A quick restart or
        // return to the title must not replay them over the next screen.
        if banner.settlement && screen != Screen::Results {
            banner.settlement = false;
            banner.current = None;
            banner.pending_len = 0;
            copy_words(&mut banner.seen, &ach);
        }
        if rebased || !banner.primed {
            banner.primed = true;
            let saved = game.read(|game| {
                game.save
                    .read(|save| MetaState::decode(&save.meta_bytes).map(|meta| meta.ach))
            });
            copy_words(&mut banner.seen, saved.as_ref().unwrap_or(&ach));
            if banner.current.is_some_and(|(_, until)| now < until) {
                return;
            }
            if let Some(next) = pop_pending(&mut banner) {
                banner.current = Some((next, now + BANNER_MS));
                return;
            }
            banner.current = None;
            return;
        }
        if banner.current.is_some_and(|(_, until)| now < until) {
            return;
        }
        if let Some(next) = pop_pending(&mut banner) {
            banner.current = Some((next, now + BANNER_MS));
            return;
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
    });
}

/// The achievement the banner is showing right now, if any (pure read).
fn banner_id(game: &GameHandle) -> Option<u16> {
    if game.aftermath().holding() {
        return None;
    }
    let _ = game.revision();
    let now = game.clock_ms();
    BANNER.with(|cell| {
        cell.borrow()
            .current
            .filter(|&(_, until)| now < until)
            .map(|(id, _)| id)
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

/// Results host the same notification in their layout so it cannot overlap
/// the ending, stats or actions on short screens.
pub(super) fn results_unlock(game: &GameHandle) -> Option<Phrase> {
    if game.screen() != Screen::Results {
        return None;
    }
    let id = banner_id(game)?;
    if super::results::compact() {
        // The action strip is shared with run details. Reserve two seconds
        // between trophies for the report, even on a long streak of unlocks.
        let now = game.read(|g| g.clock_ms);
        let show = BANNER.with(|cell| {
            cell.borrow()
                .current
                .is_some_and(|(_, until)| until.saturating_sub(now) > 2_000)
        });
        if !show || game.results_tab() != crate::model::ResultsTab::Report {
            return None;
        }
    }
    Some(i18n::phrase(ACHIEVEMENTS[usize::from(id)].name))
}

/// The name of the achievement the banner is showing.
fn banner_name(game: &GameHandle) -> Phrase {
    banner_id(game)
        .map(|id| i18n::phrase(ACHIEVEMENTS[usize::from(id)].name))
        .unwrap_or(UNLOCKED)
}

/// Whether achievement `id` passes status filter `0..=3` (All / Done / Locked / With Reward).
fn ach_matches_filter(meta: &MetaState, id: usize, filter: u8) -> bool {
    let done = meta.ach_done(id as u16);
    match filter {
        1 => done,
        2 => !done,
        3 => !matches!(ACHIEVEMENTS[id].reward, AchReward::None),
        _ => true,
    }
}

/// How many achievements match the active status filter.
pub(crate) fn filtered_count(meta: &MetaState, filter: u8) -> usize {
    (0..ACH_COUNT)
        .filter(|&a| ach_matches_filter(meta, a, filter))
        .count()
}

/// How many achievements have been reached.
fn done_count(meta: &MetaState) -> usize {
    (0..ACH_COUNT).filter(|&a| meta.ach_done(a as u16)).count()
}

/// The achievement in this page-local slot. Reached goals sort first.
fn slot_achievement(game: &GameHandle, slot: usize) -> Option<u16> {
    let _ = game.revision();
    let state = meta_ui().get();
    let per = page_size();
    let index = state.achievement_page(per) * per + slot;
    game.read(|game| {
        let meta = &game.sim.meta;
        [true, false]
            .into_iter()
            .flat_map(|done| {
                (0..ACH_COUNT).filter(move |&a| {
                    meta.ach_done(a as u16) == done && ach_matches_filter(meta, a, state.ach_filter)
                })
            })
            .nth(index)
            .map(|a| a as u16)
    })
}

/// Key the mounted 3D viewport by slot and card height. Its camera is
/// sized at composition time and must be rebuilt after a rotation.
fn page_slots(game: &GameHandle) -> impl Iterator<Item = (usize, i32)> {
    let _ = game.revision();
    let state = meta_ui().get();
    let total = game.read(|g| filtered_count(&g.sim.meta, state.ach_filter));
    let per = page_size();
    let start = state.achievement_page(per) * per;
    let h = layout().card;
    (0..total.saturating_sub(start).min(per)).map(move |slot| (slot, h))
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
fn page_number(game: &GameHandle) -> (u8, u8) {
    let _ = game.revision();
    let state = meta_ui().get();
    let total = game.read(|g| filtered_count(&g.sim.meta, state.ach_filter));
    let per = page_size();
    let last = last_page_of(total, per);
    (
        state.achievement_page(per).min(last) as u8 + 1,
        last as u8 + 1,
    )
}

/// What the card in `slot` shows: the item a combo condition names, else a
/// trophy in the metal its reward earns. Locked trophies render subtly dimmed (`met = reached`).
pub fn slot_entry(game: &GameHandle, slot: usize, _compact: bool) -> (EntryKind, bool) {
    let Some(id) = slot_achievement(game, slot) else {
        return (EntryKind::Trophy(0), false);
    };
    (
        achievement_kind(&ACHIEVEMENTS[usize::from(id)]),
        game.read(|g| g.sim.meta.ach_done(id)),
    )
}

/// An achievement's model: the item its combo condition names, else a trophy —
/// bronze for no reward, silver for an item, gold for a weapon and the gem cup
/// for a character.
fn achievement_kind(def: &AchievementDef) -> EntryKind {
    match def.cond {
        AchCond::Combo(first, _) | AchCond::WinWith(first) => return EntryKind::Item(first),
        AchCond::Run(RunStat::CleanTower, _) => return EntryKind::Trophy(3),
        _ => {}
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
            visible: ${
                game.screen() != Screen::Results && banner_id(&game).is_some()
                    && !meta_ui().get().open
            },
            position: Position::Absolute,
            top: ${
                let top = crate::ui::safe_area::current().top;
                if game.screen() == Screen::Arena && game.hud().phase == crate::sim::Phase::Arena {
                    top + crate::ui::arena::arena_overlay_banner_top(&game)
                } else {
                    top + 14
                }
            },
            left: ${ crate::ui::safe_area::current().left },
            width: ${ crate::ui::safe_area::current().width() },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            IgnoreHitTest,
        ] {
            Row (
                padding: @width { banner_pad(width) },
                gap: theme::GAP_SM,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Primary,
                    accent: ColorToken::Primary,
                },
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
            visible: ${
                game.screen() == Screen::Title && meta_ui().get().open
                    && meta_ui().get().achievements && !meta_ui().get().records
            },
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
                padding: @width { Padding::px(layout().outer) },
                container: true
            ) {
                Column (
                    width: Dimension::FULL,
                    max_width: 1040,
                    padding: @width { Padding::px(layout().inner) },
                    row_gap: ${ layout().gap },
                    column_gap: ${ layout().gap },
                    align: AlignItems::Stretch,
                    container: true
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: ColorToken::Primary,
                    },
                ] {
                    achievements_head (game.clone())
                    achievements_body (game.clone())
                    achievements_detail (game.clone())
                    achievements_foot (game.clone())
                }
            }
        }
    }
}

/// Panel head: completion percentage + glowing golden progress bar + 4 status filter chips.
#[compose]
fn achievements_head(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            gap: 4,
            align: AlignItems::Stretch
        ) {
            Row (
                width: Dimension::FULL,
                gap: theme::GAP_SM,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                    Text (
                        style: LABEL,
                        font_size: @width { if is_compact(width) { theme::TEXT_CAPTION } else { theme::TEXT_BODY } },
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text_color: ColorToken::OnSurface,
                        text: ${ ACHIEVEMENTS_TITLE }
                    )
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${
                            let done = game.read(|game| done_count(&game.sim.meta));
                            let pct = (done * 100) / ACH_COUNT.max(1);
                            format_args!("{} {}/{} ({}%)", DONE.get(), done, ACH_COUNT, pct)
                        },
                        capacity: 36
                    )
                }
                View (
                    visible: ${ layout().width >= 282 },
                    width: ${ (layout().width - 224).clamp(48, 200) },
                    height: Dimension::px(8),
                    align: AlignItems::Stretch
                ) [
                    IgnoreHitTest,
                ] {
                    PixelBar (
                        style: METER_BAR,
                        height: Dimension::px(8),
                        track_color: theme::TRACK,
                        fill_color: theme::COIN,
                        value: ${ ratio(game.read(|g| done_count(&g.sim.meta)) as i32, ACH_COUNT as i32) }
                    )
                }
            }
            Row (
                width: Dimension::FULL,
                gap: theme::GAP_XS,
                align: AlignItems::Center
            ) {
                walk ${ 0..4usize } with f by f {
                    ach_filter_chip (game.clone(), f)
                }
            }
        }
    }
}

#[compose]
fn ach_filter_chip(game: model!(Game), filter: usize) -> Entity {
    ui! {
        View (
            height: ${ layout().filter },
            grow: 1,
            padding: (Dimension::px(5), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            border_width: 1,
            border_color: ${
                if meta_ui().get().ach_filter == filter as u8 {
                    theme::COIN
                } else {
                    theme::EDGE_SOFT
                }
            }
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
                text_color: ${
                    if meta_ui().get().ach_filter == filter as u8 {
                        theme::COIN
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ ACH_FILTER_LABELS[filter] }
            )
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            meta_ui().update(|s| s.filter_achievements(filter as u8));
        }
    }
}

/// Keep the last page at the same height so the pager stays under the thumb.
#[compose]
fn achievements_body(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            wrap: FlexWrap::Wrap,
            height: ${ layout().height() },
            row_gap: ${ layout().gap },
            column_gap: ${ layout().gap },
            align: AlignItems::FlexStart,
            justify: JustifyContent::FlexStart
        ) {
            Text (
                visible: ${ page_slots(&game).next().is_none() },
                style: CAPTION,
                width: Dimension::FULL,
                height: Dimension::FULL,
                text: ${ NO_MATCHES }
            ) [
                IgnoreHitTest,
            ]
            walk ${ page_slots(&game) } with cell by cell {
                achievement_card (game.clone(), cell.0, cell.1)
            }
        }
    }
}

fn detail_meta(game: &GameHandle) -> (String, ColorToken) {
    let Some(slot) = focused_slot(game) else {
        return (String::new(), ColorToken::OnSurfaceVariant);
    };
    let reached = slot_reached(game, slot);
    let (cur, tgt) = slot_progress(game, slot);
    let status = if reached {
        DONE.get().to_string()
    } else {
        format!("{cur}/{tgt}")
    };
    let reward =
        slot_reward(game, slot).map(|p| format!("{}: {}", ACH_REWARD_PREFIX.get(), p.get()));
    let txt = match reward {
        Some(r) if layout().width < 420 => r,
        Some(r) => format!("{status} · {r}"),
        None => status,
    };
    (
        txt,
        if reached {
            theme::COIN
        } else {
            ColorToken::OnSurfaceVariant
        },
    )
}

fn detail_body_text(game: &GameHandle) -> String {
    if let Some(slot) = focused_slot(game) {
        slot_desc(game, slot).get().to_string()
    } else {
        Phrase::new(
            "Change the filter to see other goals.",
            "切换筛选条件以查看其他目标。",
        )
        .get()
        .to_string()
    }
}

/// Framed 2-line Achievement Inspector Well showing name, progress, labeled reward, and full condition.
#[compose]
fn achievements_detail(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            height: ${ layout().detail },
            padding: (Dimension::px(8), Dimension::px(4)),
            row_gap: 4,
            column_gap: 4,
            align: AlignItems::Stretch,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::Well,
                accent: ColorToken::Primary,
            },
        ] {
            Row (
                width: Dimension::FULL,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                gap: theme::GAP_SM
            ) {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ detail_name(&game) },
                    capacity: 48
                )
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${ detail_meta(&game).1 },
                    text: ${ detail_meta(&game).0 },
                    capacity: 72
                )
            }
            Text (
                width: Dimension::FULL,
                paragraph: mirui::ui::widgets::ParagraphStyle::new()
                    .with_align(mirui::ui::widgets::TextAlign::Start)
                    .with_max_lines(2)
                    .with_overflow(mirui::ui::widgets::TextOverflow::Ellipsis),
                font_size: theme::TEXT_CAPTION,
                text_color: ColorToken::OnSurface,
                text: ${ detail_body_text(&game) },
                capacity: 220
            )
        }
    }
}

/// Keep a useful inspection target even on touch devices without hover.
fn focused_slot(game: &GameHandle) -> Option<usize> {
    let count = page_slots(game).count();
    if count == 0 {
        return None;
    }
    Some(
        card_focus()
            .map(usize::from)
            .filter(|&slot| slot < count)
            .unwrap_or(0),
    )
}

/// The focused achievement's name, or nothing while no card is focused.
fn detail_name(game: &GameHandle) -> Phrase {
    focused_slot(game).map_or(NOTHING, |slot| slot_name(game, slot))
}

fn achievements_live(game: &Game) -> bool {
    let state = meta_ui().get();
    game.screen == Screen::Title && state.open && state.achievements && !state.records
}

fn ach_card_border(game: &GameHandle, slot: usize) -> ColorToken {
    if focused_slot(game) == Some(slot) {
        theme::METER_SHIELD
    } else if slot_reached(game, slot) {
        theme::COIN
    } else {
        theme::EDGE_SOFT
    }
}

#[compose]
fn achievement_card(game: model!(Game), slot: usize, height: i32) -> Entity {
    let icon = (height - 8).clamp(18, 38);
    ui! {
        Column (
            width: ${ layout().card_width() },
            height: Dimension::px(height),
            padding: Padding {
                left: Dimension::px(12 + icon),
                right: Dimension::px(8),
                top: Dimension::px(3),
                bottom: Dimension::px(3),
            },
            align: AlignItems::Stretch,
            justify: JustifyContent::Center,
            border_width: ${ if focused_slot(&game) == Some(slot) { 2 } else { 1 } },
            border_color: ${ ach_card_border(&game, slot) }
        ) [
            Surface {
                skin: Skin::Card,
                accent: ColorToken::Primary,
            },
            CardSlot {
                slot: slot as u8,
                live: achievements_live,
            },
        ] {
            View (
                visible: ${ focused_slot(&game) == Some(slot) },
                position: Position::Absolute,
                left: 2,
                top: 5,
                width: 3,
                height: Dimension::px(height - 10),
                bg_color: theme::METER_SHIELD
            ) [
                IgnoreHitTest,
            ]
            card_model (game.clone(), slot as u8, icon, 6, (height - icon) / 2)
            card_lines (game.clone(), slot)
        } on Tap { pin_card(slot as u8); }
    }
}

#[compose]
fn card_lines(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Column (width: Dimension::FULL, align: AlignItems::Stretch, row_gap: 2, column_gap: 2) {
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                gap: theme::GAP_XS
            ) {
                Text (
                    grow: 1,
                    min_width: 0,
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${ if slot_reached(&game, slot) { theme::COIN } else { ColorToken::OnSurface } },
                    text: ${ slot_name(&game, slot) },
                    capacity: 48
                )
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${ if slot_reached(&game, slot) { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                    text: ${
                        if slot_reached(&game, slot) {
                            DONE.get().to_string()
                        } else {
                            let (c, t) = slot_progress(&game, slot);
                            format!("{c}/{t}")
                        }
                    },
                    capacity: 24
                )
            }
            Row (
                width: Dimension::FULL,
                visible: ${ layout().show_condition() },
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween,
                gap: theme::GAP_XS
            ) {
                Text (
                    grow: 1,
                    min_width: 0,
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ slot_desc(&game, slot) },
                    capacity: 96
                )
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    visible: ${ layout().card_width() >= 472 && slot_reward(&game, slot).is_some() },
                    text: ${
                        slot_reward(&game, slot)
                            .map(|p| format!("{}: {}", ACH_REWARD_PREFIX.get(), p.get()))
                            .unwrap_or_default()
                    },
                    capacity: 56
                )
            }
            View (
                visible: ${
                    let l = layout();
                    l.card >= 50 || (l.card >= 32 && !l.show_condition())
                },
                width: Dimension::FULL,
                height: Dimension::px(4),
                align: AlignItems::Stretch
            ) [
                IgnoreHitTest,
            ] {
                PixelBar (
                    style: METER_BAR,
                    height: Dimension::px(4),
                    track_color: theme::TRACK,
                    fill_color: ${ if slot_reached(&game, slot) { theme::COIN } else { theme::METER_XP } },
                    value: ${
                        if slot_reached(&game, slot) {
                            1.0
                        } else {
                            let (c, t) = slot_progress(&game, slot);
                            ratio(c as i32, t.max(1) as i32)
                        }
                    }
                )
            }
        }
    }
}

/// Panel foot: the way back, accurate Achievements hints, and fixed-width pager (`<< < Page X/Y > >>`).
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
                height: ${ layout().footer },
                padding: (Dimension::px(8), Dimension::px(0)),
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
                prompt_cap (game.clone(), PROMPT_BACK)
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ BACK }
                )
            } on Tap {
                audio::queue_ui(&game, audio::UI_MOVE);
                meta_ui()
                    .update(|state| {
                        state.open = false;
                    });
            }
            View (visible: ${ layout().width >= 790 }) [
                IgnoreHitTest,
            ] {
                Text (
                    visible: ${ game.input_mode() != InputMode::Touch },
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        if game.input_mode() == InputMode::Gamepad {
                            i18n::ACH_PAD_HINT
                        } else {
                            i18n::ACH_KB_HINT
                        }
                    }
                )
            }
            Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                page_button (game.clone(), -5)
                page_button (game.clone(), -1)
                Text (
                    style: CAPTION,
                    width: Dimension::px(68),
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${
                        let (page, total) = page_number(&game);
                        format_args!("{} {}/{}", PAGE.get(), page, total)
                    },
                    capacity: 32
                )
                page_button (game.clone(), 1)
                page_button (game.clone(), 5)
            }
        }
    }
}

#[compose]
fn page_button(game: model!(Game), delta: i32) -> Entity {
    ui! {
        View (
            visible: ${ delta.abs() == 1 || layout().width >= 284 },
            width: ${
                let l = layout();
                (l.footer + 4).min(((l.width - 172) / 4).max(26))
            },
            height: ${ layout().footer },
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
                text_color: ${
                    let (cur, last) = page_number(&game);
                    let enabled = if delta > 0 { cur < last } else { cur > 1 };
                    if enabled { ColorToken::OnSurface } else { theme::EDGE_SOFT }
                },
                text: ${
                    match delta {
                        -5 => "<<",
                        -1 => "<",
                        1 => ">",
                        _ => ">>",
                    }
                }
            )
        } on Tap {
            let (page, total) = page_number(&game);
            if (delta > 0 && page < total) || (delta < 0 && page > 1) {
                audio::queue_ui(&game, audio::UI_MOVE);
                jump_page(delta, total - 1, total - 1);
            }
        }
    }
}
