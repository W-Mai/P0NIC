//! Codex: everything the save has met so far, in four tabs — items, weapons,
//! enemies and heroes. Each tab is a fixed page of cards; the on-screen arrows
//! turn the page and the tab row switches tabs.
//!
//! The screen reads `MetaState` straight from the simulation, so it shows the
//! live run's discoveries as well as the settled save. Anything not yet met
//! reads as `???` and keeps its numbers hidden.
//!
//! Layout stays on `Column` / `Row` / `View` with a [`Surface`] in each bracket
//! list. A compact viewport gets its own grid — two columns of six — because
//! four columns of six rows would not fit the headless height.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::input::event::input::{Key, PhysicalKey};
use mirui::prelude::*;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::audio;
use crate::data::ACH_COUNT;
use crate::data::{
    ActiveArtifactId, CharacterId, EnemyId, HotfixMacroId, ItemId, MiddlewareId, TransformTag,
    WeaponId, item_transform_tag, weapon_transform_tag,
};
use crate::i18n::{self, Lang};
use crate::input::{InputMode, NavDir, UiAction};
use crate::model::{Game, GameHandle};
use crate::theme;
use crate::ui::pixel_bar::PixelBar;
use crate::ui::surface::{Backdrop, Skin, Surface, SurfaceTrim};
use crate::ui::widgets::{
    CAPTION, CAPTION_START, LABEL, METER_BAR, PROMPT_BACK, TechIcon, card_width, gap, is_compact,
    line_box, pad, prompt_cap, ratio,
};
use crate::view::menu::{CardSlot, card_focus, card_model, cards_compact, pin_card};
use crate::view::models::EntryKind;

/// Tabs the codex walks through, in order.
pub const TABS: usize = 5;
/// Total entries in the Tech Stack tab: 5 set combos + 16 middlewares + 6 actives + 8 hotfix macros.
pub const TECH_COUNT: usize =
    TransformTag::COUNT + MiddlewareId::COUNT + ActiveArtifactId::COUNT + HotfixMacroId::COUNT;
/// Entries per page on a desktop viewport, and on the compact one.
pub const WIDE_PER_PAGE: usize = 24;
pub const COMPACT_PER_PAGE: usize = 6;
/// Columns per row, rows per page, card height and gap at each size. The grid
/// declares its own height: the flex pass measures a wrapping row as one line.
const WIDE_COLUMNS: i32 = 4;
const COMPACT_COLUMNS: i32 = 2;
const WIDE_ROWS: i32 = 6;
const COMPACT_ROWS: i32 = 3;
const WIDE_CARD_H: i32 = 44;
const COMPACT_CARD_H: i32 = 32;
const WIDE_GAP: i32 = 6;
const COMPACT_GAP: i32 = 3;
/// The square a card gives its entry's model, at each size. The model is
/// framed inside it, so hovering grows the model without leaving the card.
const WIDE_SLOT: i32 = 34;
const COMPACT_SLOT: i32 = 24;

/// Height of a wrapping grid: its rows, their gaps and nothing else.
const fn grid_h(rows: i32, card: i32, gap: i32) -> i32 {
    rows * card + gap * (rows - 1)
}

const TAB_ITEMS: Phrase = Phrase::new("Items", "道具");
const TAB_WEAPONS: Phrase = Phrase::new("Weapons", "武器");
const TAB_ENEMIES: Phrase = Phrase::new("Enemies", "敌人");
const TAB_HEROES: Phrase = Phrase::new("Heroes", "主角");
const TAB_TECH: Phrase = Phrase::new("Tech", "技术栈");
const TECH_SET: Phrase = Phrase::new("Set", "套装");
const TECH_SET_REQ: Phrase = Phrase::new("3-pc", "3件激活");
const TECH_PLUGIN: Phrase = Phrase::new("Plugin", "插件");
const TECH_ACTIVE: Phrase = Phrase::new("Active", "主动");
const TECH_MACRO: Phrase = Phrase::new("Macro", "热修宏");
const TECH_MACRO_TAG: Phrase = Phrase::new("CLI", "命令");
const TECH_COST: Phrase = Phrase::new("Cost", "价");
const TECH_CHARGE: Phrase = Phrase::new("Chg", "充能");

#[derive(Clone, Copy)]
enum TechEntry {
    Transform(TransformTag),
    Middleware(MiddlewareId),
    Active(ActiveArtifactId),
    Macro(HotfixMacroId),
}

fn tech_entry(index: usize) -> TechEntry {
    if index < TransformTag::COUNT {
        return TechEntry::Transform(TransformTag::ALL[index]);
    }
    let i = index - TransformTag::COUNT;
    if i < MiddlewareId::COUNT {
        return TechEntry::Middleware(MiddlewareId::ALL[i]);
    }
    let i = i - MiddlewareId::COUNT;
    if i < ActiveArtifactId::COUNT {
        return TechEntry::Active(ActiveArtifactId::ALL[i]);
    }
    let i = i - ActiveArtifactId::COUNT;
    TechEntry::Macro(HotfixMacroId::ALL[i.min(HotfixMacroId::COUNT - 1)])
}
const CODEX_TITLE: Phrase = Phrase::new("Codex", "图鉴");
const UNKNOWN: Phrase = Phrase::new("???", "？？？");
const ACQUIRED: Phrase = Phrase::new("Owned", "获得");
const KILLS: Phrase = Phrase::new("Kills", "击杀");
const RUNS: Phrase = Phrase::new("Runs", "局数");
const SEEN: Phrase = Phrase::new("Seen", "见过");
const WINS: Phrase = Phrase::new("Wins", "胜场");
const BEST: Phrase = Phrase::new("Best", "最佳");
const LEVEL: Phrase = Phrase::new("Lv", "等级");
const PAGE: Phrase = Phrase::new("Page", "页");
/// Items-tab filter chips: every rarity, then one chip per tier.
const TIER_CHIP: [Phrase; 5] = [
    Phrase::new("All", "全部"),
    Phrase::new("T1", "T1"),
    Phrase::new("T2", "T2"),
    Phrase::new("T3", "T3"),
    Phrase::new("T4", "T4"),
];
const BACK: Phrase = Phrase::new("Back", "返回");
/// What the detail strip shows while no card is focused.
const NOTHING: Phrase = Phrase::new("", "");
const EXCLUSIVE: Phrase = Phrase::new("Exclusive", "专属");
const COLLECTED: Phrase = Phrase::new("Collected", "已收录");
const CODEX_IDLE_PROMPT: Phrase = Phrase::new(
    "Hover or tap a card (Space / A) to inspect full stats & set synergy",
    "悬停、点击卡片或按 Space / A 查看完整属性与套装归属",
);
const CODEX_UNMET_HINT: Phrase = Phrase::new(
    "Not yet encountered - discover in battle or tower runs to unlock record",
    "尚未遭遇 - 深入战斗或探索楼层即可解锁图鉴记录",
);
const TAB_SUB_WEAPONS: Phrase = Phrase::new(
    "Hover or tap any weapon to inspect damage, cooldown & 3-pc set tag",
    "悬停或点击武器查看基础伤害、冷却与所属三件套标签",
);
const TAB_SUB_ENEMIES: Phrase = Phrase::new(
    "Boss threats highlighted in crimson - inspect HP, speed & attack power",
    "Boss 威胁以猩红框高亮 - 点击查看生命、移速与攻击力",
);
const TAB_SUB_HEROES: Phrase = Phrase::new(
    "Career runs, victories & best wave achieved per playable engineer",
    "展示每位角色的历史局数、胜场与最高波次记录",
);
const TAB_SUB_TECH: Phrase = Phrase::new(
    "3-pc Set Forms · 6-Ring Plugins · Active Artifacts · Hotfix Macros",
    "五大三件套变身 · 6 环执行插件 · 主动神器 · 热修宏全索引",
);

/// Which meta screen is open and where it is looking. One signal drives both
/// screens and the title's two entries, so a page turn repaints at once
/// instead of waiting for the menu's 50 ms grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MetaUi {
    pub open: bool,
    /// `true` for the achievements screen, `false` for the codex.
    pub achievements: bool,
    /// `true` for the dedicated Career & Records modal (overrides codex/achievements).
    pub records: bool,
    /// Career & Records active sub-tab: `0` Hero Dossier, `1` Recent 10 Runs.
    pub records_tab: u8,
    pub tab: u8,
    /// Page index at each layout's page size; the two layouts show different
    /// counts per page, so one index cannot serve both.
    pub page: u8,
    pub page_compact: u8,
    /// Items-tab filters: `0` is every rarity, `1..=4` one tier; `exclusive`
    /// keeps only the entries a single character owns.
    pub rarity: u8,
    pub exclusive: bool,
    /// Achievements status filter: `0` All, `1` Unlocked, `2` Locked, `3` With Reward.
    pub ach_filter: u8,
    /// Count when the player last turned an achievement page. Reflow uses
    /// its first entry as an anchor, even across several rotations.
    pub ach_page_size: u8,
    /// Gamepad/keyboard card-inspection cursor on the current page.
    pub cursor: u8,
}

fn page_sizes(achievements: bool) -> (usize, usize) {
    if achievements {
        let per = crate::ui::achievements::page_size();
        (per, per)
    } else {
        (WIDE_PER_PAGE, COMPACT_PER_PAGE)
    }
}

impl MetaUi {
    pub(super) fn achievement_page(&self, per: usize) -> usize {
        let previous = if self.ach_page_size == 0 {
            per
        } else {
            usize::from(self.ach_page_size)
        };
        usize::from(self.page) * previous / per
    }

    pub(super) fn filter_achievements(&mut self, filter: u8) {
        crate::view::menu::clear_card_pin();
        self.ach_filter = filter;
        self.page = 0;
        self.page_compact = 0;
        self.cursor = 0;
    }

    /// Open Codex (`false`) or Achievements (`true`) from the title.
    pub fn show(&mut self, achievements: bool) {
        self.open = true;
        self.achievements = achievements;
        self.records = false;
        self.records_tab = 0;
        self.tab = 0;
        self.page = 0;
        self.page_compact = 0;
        self.rarity = 0;
        self.exclusive = false;
        self.ach_filter = 0;
        self.ach_page_size = 0;
        self.cursor = 0;
    }

    /// Open the dedicated Career & Records overlay from the title.
    pub fn show_records(&mut self) {
        self.open = true;
        self.achievements = false;
        self.records = true;
        self.records_tab = 0;
        self.tab = 0;
        self.page = 0;
        self.page_compact = 0;
        self.ach_filter = 0;
        self.ach_page_size = 0;
        self.cursor = 0;
    }
}

/// Unified action handler for Codex and Achievements overlays, shared by
/// keyboard and gamepad inputs.
pub fn handle_meta_action(game: &mut Game, action: UiAction) -> bool {
    let state = game.meta_ui().get();
    if !state.open {
        return false;
    }
    if state.records {
        return match action {
            UiAction::Back | UiAction::Pause => {
                game.meta_ui().update(|s| {
                    s.open = false;
                    s.records = false;
                });
                game.cues.push(crate::audio::UI_MOVE);
                true
            }
            UiAction::TabPrev | UiAction::TabNext | UiAction::Nav(NavDir::Up | NavDir::Down) => {
                game.meta_ui().update(|s| {
                    s.records_tab = if s.records_tab == 0 { 1 } else { 0 };
                });
                game.cues.push(crate::audio::UI_MOVE);
                true
            }
            UiAction::Nav(NavDir::Right) | UiAction::PageNext => {
                game.meta_ui().update(|s| {
                    s.page_compact = (s.page_compact + 1).min(2);
                });
                game.cues.push(crate::audio::UI_MOVE);
                true
            }
            UiAction::Nav(NavDir::Left) | UiAction::PagePrev => {
                game.meta_ui().update(|s| {
                    s.page_compact = s.page_compact.saturating_sub(1);
                });
                game.cues.push(crate::audio::UI_MOVE);
                true
            }
            _ => false,
        };
    }
    let achievements = state.achievements;
    let (wide_per, compact_per) = page_sizes(achievements);
    let last = |per_page: usize, total: usize| last_page_of(total, per_page) as u8;
    let total = if achievements {
        crate::ui::achievements::filtered_count(&game.sim.meta, state.ach_filter)
    } else {
        visible_len_raw(&game.meta_ui(), usize::from(state.tab))
    };
    match action {
        UiAction::Confirm => {
            let per = if cards_compact() {
                compact_per
            } else {
                wide_per
            };
            let page = if achievements {
                state.achievement_page(per).min(last_page_of(total, per))
            } else if cards_compact() {
                usize::from(state.page_compact)
            } else {
                usize::from(state.page)
            };
            let on_page = total.saturating_sub(page * per).min(per);
            if on_page > 0 {
                let slot = usize::from(state.cursor) % on_page;
                pin_card(slot as u8);
                game.meta_ui()
                    .update(|s| s.cursor = ((slot + 1) % on_page) as u8);
                game.cues.push(crate::audio::UI_MOVE);
            }
        }
        UiAction::Back | UiAction::Pause => {
            game.meta_ui().update(|s| s.open = false);
            game.cues.push(crate::audio::UI_MOVE);
        }
        UiAction::Nav(NavDir::Right) => {
            turn_page(
                &game.meta_ui(),
                true,
                last(wide_per, total),
                last(compact_per, total),
            );
            game.meta_ui().update(|s| s.cursor = 0);
            game.cues.push(crate::audio::UI_MOVE);
        }
        UiAction::Nav(NavDir::Left) => {
            turn_page(
                &game.meta_ui(),
                false,
                last(wide_per, total),
                last(compact_per, total),
            );
            game.meta_ui().update(|s| s.cursor = 0);
            game.cues.push(crate::audio::UI_MOVE);
        }
        UiAction::PageNext => {
            jump_page(
                &game.meta_ui(),
                5,
                last(wide_per, total),
                last(compact_per, total),
            );
            game.meta_ui().update(|s| s.cursor = 0);
            game.cues.push(crate::audio::UI_MOVE);
        }
        UiAction::PagePrev => {
            jump_page(
                &game.meta_ui(),
                -5,
                last(wide_per, total),
                last(compact_per, total),
            );
            game.meta_ui().update(|s| s.cursor = 0);
            game.cues.push(crate::audio::UI_MOVE);
        }
        UiAction::Reroll if !achievements && state.tab == 0 => {
            game.meta_ui().update(|s| {
                s.rarity = (s.rarity + 1) % 5;
                s.page = 0;
                s.page_compact = 0;
                s.cursor = 0;
            });
            game.cues.push(crate::audio::UI_MOVE);
        }
        UiAction::Reroll | UiAction::TabNext | UiAction::Nav(NavDir::Down) if achievements => {
            game.meta_ui()
                .update(|s| s.filter_achievements((s.ach_filter + 1) % 4));
            game.cues.push(crate::audio::UI_MOVE);
        }
        UiAction::TabPrev | UiAction::Nav(NavDir::Up) if achievements => {
            game.meta_ui()
                .update(|s| s.filter_achievements((s.ach_filter + 3) % 4));
            game.cues.push(crate::audio::UI_MOVE);
        }
        UiAction::Secondary if !achievements && state.tab == 0 => {
            game.meta_ui().update(|s| {
                s.exclusive = !s.exclusive;
                s.page = 0;
                s.page_compact = 0;
                s.cursor = 0;
            });
            game.cues.push(crate::audio::UI_MOVE);
        }
        UiAction::Nav(NavDir::Down) | UiAction::TabNext if !achievements => {
            game.meta_ui().update(|s| {
                s.tab = (s.tab + 1) % TABS as u8;
                s.page = 0;
                s.page_compact = 0;
                s.cursor = 0;
            });
            game.cues.push(crate::audio::UI_MOVE);
        }
        UiAction::Nav(NavDir::Up) | UiAction::TabPrev if !achievements => {
            game.meta_ui().update(|s| {
                s.tab = (s.tab + TABS as u8 - 1) % TABS as u8;
                s.page = 0;
                s.page_compact = 0;
                s.cursor = 0;
            });
            game.cues.push(crate::audio::UI_MOVE);
        }
        _ => return false,
    }
    true
}

/// Jump directly to the first or last page of the active collection overlay.
pub fn jump_meta_end(game: &Game, to_end: bool) {
    let signal = game.meta_ui();
    let state = signal.get();
    if !state.open {
        return;
    }
    let total = if state.achievements {
        crate::ui::achievements::filtered_count(&game.sim.meta, state.ach_filter)
    } else {
        visible_len_raw(&signal, usize::from(state.tab))
    };
    let (wide_per, compact_per) = page_sizes(state.achievements);
    jump_page(
        &signal,
        if to_end { i32::MAX } else { i32::MIN },
        last_page_of(total, wide_per) as u8,
        last_page_of(total, compact_per) as u8,
    );
    signal.update(|s| s.cursor = 0);
}

fn visible_len_raw(meta: &Signal<MetaUi>, tab: usize) -> usize {
    if tab != 0 {
        return tab_len(tab);
    }
    let state = meta.get();
    ItemId::ALL
        .iter()
        .filter(|id| item_kept(id.def(), state.rarity, state.exclusive))
        .count()
}

/// Handle one key press on a meta screen. Arrows turn the page and walk the
/// tabs, Escape closes. Returns `true` so the press is consumed rather than
/// reaching the game's own key handling.
pub fn meta_key(key: &Key, achievements: bool, game: &GameHandle) -> bool {
    if !key.pressed || key.repeat == Some(true) {
        return false;
    }
    let Some(physical) = key.physical else {
        return false;
    };
    let last = |per_page: usize, total: usize| last_page_of(total, per_page) as u8;
    let (wide_total, compact_total) = if achievements {
        let filter = game.meta_ui().get().ach_filter;
        let total = game
            .read(|g| crate::ui::achievements::filtered_count(&g.sim.meta, filter))
            .min(ACH_COUNT);
        (total, total)
    } else {
        // The bounds follow the filters: an unfiltered count would let End and
        // the arrows run past the last page the filtered tab really has.
        let total = visible_len(game, usize::from(game.meta_ui().get().tab));
        (total, total)
    };
    let (wide_per, compact_per) = page_sizes(achievements);
    let meta = game.meta_ui();
    match physical {
        PhysicalKey::Escape => meta.update(|state| state.open = false),
        PhysicalKey::ArrowRight => turn_page(
            &meta,
            true,
            last(wide_per, wide_total),
            last(compact_per, compact_total),
        ),
        PhysicalKey::ArrowLeft => turn_page(
            &meta,
            false,
            last(wide_per, wide_total),
            last(compact_per, compact_total),
        ),
        // A long list needs more than one-page steps: PageUp / PageDown jump
        // five pages, Home / End go to the ends.
        PhysicalKey::PageDown => jump_page(
            &meta,
            5,
            last(wide_per, wide_total),
            last(compact_per, compact_total),
        ),
        PhysicalKey::PageUp => jump_page(
            &meta,
            -5,
            last(wide_per, wide_total),
            last(compact_per, compact_total),
        ),
        PhysicalKey::Home => jump_page(
            &meta,
            i32::MIN,
            last(wide_per, wide_total),
            last(compact_per, compact_total),
        ),
        PhysicalKey::End => jump_page(
            &meta,
            i32::MAX,
            last(wide_per, wide_total),
            last(compact_per, compact_total),
        ),
        // `R` walks the rarity filter, `X` toggles the exclusive one; both
        // belong to the items tab.
        PhysicalKey::KeyR if !achievements => game.meta_ui().update(|state| {
            state.rarity = (state.rarity + 1) % 5;
            state.page = 0;
            state.page_compact = 0;
        }),
        PhysicalKey::KeyX if !achievements => game.meta_ui().update(|state| {
            state.exclusive = !state.exclusive;
            state.page = 0;
            state.page_compact = 0;
        }),
        PhysicalKey::ArrowDown | PhysicalKey::ArrowUp => {
            if !achievements {
                game.meta_ui().update(|state| {
                    let next = if physical == PhysicalKey::ArrowDown {
                        (state.tab + 1) % TABS as u8
                    } else {
                        (state.tab + TABS as u8 - 1) % TABS as u8
                    };
                    state.tab = next;
                    state.page = 0;
                    state.page_compact = 0;
                });
            }
        }
        _ => return false,
    }
    true
}

/// How many entries a tab holds before any filter.
pub fn tab_len(tab: usize) -> usize {
    match tab {
        0 => ItemId::COUNT,
        1 => WeaponId::COUNT,
        2 => EnemyId::COUNT,
        3 => CharacterId::COUNT,
        _ => TECH_COUNT,
    }
}

/// Whether an items-tab entry survives the rarity and exclusive filters.
fn item_kept(def: &crate::data::ItemDef, rarity: u8, exclusive: bool) -> bool {
    (rarity == 0 || def.rarity == rarity) && (!exclusive || def.owner.is_some())
}

/// How many entries a tab shows, which bounds its last page.
fn visible_len(game: &GameHandle, tab: usize) -> usize {
    if tab != 0 {
        return tab_len(tab);
    }
    let state = game.meta_ui().get();
    let _ = game.revision();
    ItemId::ALL
        .iter()
        .filter(|id| item_kept(id.def(), state.rarity, state.exclusive))
        .count()
}

/// The k-th entry a tab shows, counted through the filter.
fn visible_index(game: &GameHandle, tab: usize, k: usize) -> usize {
    if tab != 0 {
        return k;
    }
    let state = game.meta_ui().get();
    let _ = game.revision();
    ItemId::ALL
        .iter()
        .filter(|id| item_kept(id.def(), state.rarity, state.exclusive))
        .nth(k)
        .map_or(0, |id| *id as usize)
}

/// The last page index for a count of entries at a given page size.
pub fn last_page_of(total: usize, per_page: usize) -> usize {
    total.saturating_sub(1) / per_page.max(1)
}

/// Step the page, clamped to `last` so both layouts of a screen can share one
/// page index.
pub fn turn_page(meta: &Signal<MetaUi>, forward: bool, last: u8, last_compact: u8) {
    jump_page(meta, if forward { 1 } else { -1 }, last, last_compact);
}

/// Move the page by `step` pages, or to an end when `step` is `i32::MAX` /
/// `i32::MIN`. Both layouts move together so the two indices never drift.
pub fn jump_page(meta: &Signal<MetaUi>, step: i32, last: u8, last_compact: u8) {
    meta.update(|state| {
        let to = |page: u8, last: u8| match step {
            i32::MAX => last,
            i32::MIN => 0,
            step if step > 0 => page.saturating_add(step as u8).min(last),
            _ => page.saturating_sub(step.unsigned_abs() as u8),
        };
        if state.achievements {
            let per = crate::ui::achievements::page_size();
            let page = state.achievement_page(per).min(usize::from(last)) as u8;
            state.page = to(page, last);
            if state.page != page {
                crate::view::menu::clear_card_pin();
                state.cursor = 0;
            }
            state.page_compact = state.page;
            state.ach_page_size = per as u8;
        } else {
            state.page = to(state.page, last);
            state.page_compact = to(state.page_compact, last_compact);
        }
    });
}

/// The entry indices on the current page, clamped to the tab's length.
fn page_range(game: &GameHandle, per_page: usize) -> core::ops::Range<usize> {
    let state = game.meta_ui().get();
    let tab = usize::from(state.tab.min(TABS as u8 - 1));
    let index = if per_page == WIDE_PER_PAGE {
        state.page
    } else {
        state.page_compact
    };
    let total = visible_len(game, tab);
    let page = usize::from(index).min(last_page_of(total, per_page));
    let start = page * per_page;
    start..(start + per_page).min(total)
}

/// Whether the entry at `index` has been met.
fn entry_met(game: &GameHandle, index: usize) -> bool {
    let tab = usize::from(game.meta_ui().get().tab.min(TABS as u8 - 1));
    if tab == 4 {
        return index < TECH_COUNT;
    }
    figure_a(game, index).is_some()
}

/// Whether the codex is currently displaying the Tech Stack reference tab.
fn is_tech_tab(meta: &Signal<MetaUi>) -> bool {
    meta.get().tab.min(TABS as u8 - 1) == 4
}

/// Primary & secondary subtitle tags for an entry on the Tech Stack tab.
fn tech_badges(index: usize) -> (Phrase, Phrase) {
    match tech_entry(index) {
        TechEntry::Transform(_) => (TECH_SET, TECH_SET_REQ),
        TechEntry::Middleware(id) => (TECH_PLUGIN, i18n::phrase(id.def().tag.def().short)),
        TechEntry::Active(id) => (TECH_ACTIVE, i18n::phrase(id.def().tag.def().short)),
        TechEntry::Macro(_) => (TECH_MACRO, TECH_MACRO_TAG),
    }
}

/// The entry's first figure: acquisitions, sightings or runs.
fn figure_a(game: &GameHandle, index: usize) -> Option<(Phrase, u32)> {
    figure(game, index, 0)
}

/// The entry's second figure: best level, kills or wins.
fn figure_b(game: &GameHandle, index: usize) -> Option<(Phrase, u32)> {
    figure(game, index, 1)
}

/// The entry's third figure: a hero's best wave.
fn figure_c(game: &GameHandle, index: usize) -> Option<(Phrase, u32)> {
    figure(game, index, 2)
}

/// One of an entry's figures. A card outlives the page it was built for while
/// the walk reconciles a shorter tab, so an index past the end reads as "not
/// met" instead of reaching past the table.
fn figure(game: &GameHandle, index: usize, slot: u8) -> Option<(Phrase, u32)> {
    let state = game.meta_ui().get();
    let tab = usize::from(state.tab.min(TABS as u8 - 1));
    let index = visible_index(game, tab, index);
    if index >= tab_len(tab) {
        return None;
    }
    let _ = game.revision();
    game.read(|game| {
        let meta = &game.sim.meta;
        match (tab, slot) {
            (0, 0) => {
                let id = ItemId::ALL[index];
                meta.item_discovered(id)
                    .then(|| (ACQUIRED, u32::from(meta.item_acquires(id))))
            }
            (0, 1) => {
                let id = ItemId::ALL[index];
                meta.item_discovered(id)
                    .then(|| (LEVEL, u32::from(meta.item_max_level(id))))
            }
            (1, 0) => {
                let id = WeaponId::ALL[index];
                meta.weapon_discovered(id)
                    .then(|| (ACQUIRED, u32::from(meta.weapon_acquires(id))))
            }
            (1, 1) => {
                let id = WeaponId::ALL[index];
                meta.weapon_discovered(id)
                    .then(|| (LEVEL, u32::from(meta.weapon_max_level(id))))
            }
            (2, 0) => {
                let id = EnemyId::ALL[index];
                (meta.enemy_seen(id) > 0).then(|| (SEEN, u32::from(meta.enemy_seen(id))))
            }
            (2, 1) => {
                let id = EnemyId::ALL[index];
                (meta.enemy_seen(id) > 0).then(|| (KILLS, meta.enemy_kills(id)))
            }
            (3, 0) => {
                let id = CharacterId::ALL[index];
                Some((RUNS, u32::from(meta.char_runs(id))))
            }
            (3, 1) => {
                let id = CharacterId::ALL[index];
                Some((WINS, u32::from(meta.char_wins(id))))
            }
            (3, 2) => {
                let id = CharacterId::ALL[index];
                Some((BEST, u32::from(meta.char_best(id))))
            }
            (4, 2) => match tech_entry(index) {
                TechEntry::Middleware(id) => Some((TECH_COST, id.def().price[0].max(0) as u32)),
                TechEntry::Active(id) => Some((TECH_CHARGE, u32::from(id.def().charge_cost))),
                TechEntry::Transform(_) | TechEntry::Macro(_) => None,
            },
            _ => None,
        }
    })
}

/// The entry's name, or `???` while it has not been met.
fn entry_name(game: &GameHandle, index: usize) -> Phrase {
    if !entry_met(game, index) {
        return UNKNOWN;
    }
    let state = game.meta_ui().get();
    let tab = usize::from(state.tab.min(TABS as u8 - 1));
    let index = visible_index(game, tab, index);
    if index >= tab_len(tab) {
        return UNKNOWN;
    }
    match tab {
        0 => i18n::phrase(ItemId::ALL[index].def().name),
        1 => i18n::phrase(WeaponId::ALL[index].def().name),
        2 => i18n::phrase(EnemyId::ALL[index].def().name),
        3 => i18n::phrase(CharacterId::ALL[index].def().name),
        _ => match tech_entry(index) {
            TechEntry::Transform(tag) => i18n::phrase(tag.def().name),
            TechEntry::Middleware(id) => i18n::phrase(id.def().name),
            TechEntry::Active(id) => i18n::phrase(id.def().name),
            TechEntry::Macro(id) => i18n::phrase(id.def().name),
        },
    }
}

/// Whether the entry is exclusive to one character.
fn entry_exclusive(game: &GameHandle, index: usize) -> bool {
    let state = game.meta_ui().get();
    let tab = usize::from(state.tab.min(TABS as u8 - 1));
    let _ = game.revision();
    let index = visible_index(game, tab, index);
    if index >= tab_len(tab) {
        return false;
    }
    match tab {
        0 => ItemId::ALL[index].def().owner.is_some(),
        1 => WeaponId::ALL[index].def().owner.is_some(),
        _ => false,
    }
}

/// The current page and the last one at a layout's page size, counted from
/// one.
fn page_label(game: &GameHandle, per_page: usize) -> (u8, u8) {
    let state = game.meta_ui().get();
    let tab = usize::from(state.tab.min(TABS as u8 - 1));
    let last = last_page_of(visible_len(game, tab), per_page) as u8;
    let index = if per_page == WIDE_PER_PAGE {
        state.page
    } else {
        state.page_compact
    };
    (index.min(last) + 1, last + 1)
}

/// What the card in `slot` shows: the entry's model kind, and whether the
/// save has met it. `slot` counts from the start of the current page.
pub fn slot_entry(game: &GameHandle, slot: usize, compact: bool) -> (EntryKind, bool) {
    let per_page = if compact {
        COMPACT_PER_PAGE
    } else {
        WIDE_PER_PAGE
    };
    let range = page_range(game, per_page);
    let index = range.start + slot;
    let state = game.meta_ui().get();
    let tab = usize::from(state.tab.min(TABS as u8 - 1));
    let entry = visible_index(game, tab, index);
    let met = entry_met(game, index);
    let kind = match tab {
        0 => EntryKind::Item(ItemId::ALL[entry.min(ItemId::COUNT - 1)]),
        1 => EntryKind::Weapon(WeaponId::ALL[entry.min(WeaponId::COUNT - 1)]),
        2 => EntryKind::Enemy(EnemyId::ALL[entry.min(EnemyId::COUNT - 1)]),
        3 => EntryKind::Hero(CharacterId::ALL[entry.min(CharacterId::COUNT - 1)]),
        _ => match tech_entry(entry.min(TECH_COUNT - 1)) {
            TechEntry::Transform(tag) => EntryKind::Transform(tag),
            TechEntry::Middleware(id) => EntryKind::Middleware(id),
            TechEntry::Active(id) => EntryKind::Active(id),
            TechEntry::Macro(id) => EntryKind::Macro(id),
        },
    };
    (kind, met)
}

/// The page position the focused card shows, when a card is focused.
fn focused_index(game: &GameHandle) -> Option<usize> {
    let _ = game.revision();
    let slot = usize::from(card_focus()?);
    let per_page = if cards_compact() {
        COMPACT_PER_PAGE
    } else {
        WIDE_PER_PAGE
    };
    let range = page_range(game, per_page);
    let index = range.start + slot;
    (index < range.end).then_some(index)
}

/// Discovery progress `(collected, total)` for a single codex tab.
fn tab_progress(game: &GameHandle, tab: usize) -> (usize, usize) {
    let _ = game.revision();
    game.read(|g| {
        let meta = &g.sim.meta;
        match tab {
            0 => (
                ItemId::ALL
                    .iter()
                    .filter(|&&id| meta.item_discovered(id))
                    .count(),
                ItemId::COUNT,
            ),
            1 => (
                WeaponId::ALL
                    .iter()
                    .filter(|&&id| meta.weapon_discovered(id))
                    .count(),
                WeaponId::COUNT,
            ),
            2 => (
                EnemyId::ALL
                    .iter()
                    .filter(|&&id| meta.enemy_seen(id) > 0)
                    .count(),
                EnemyId::COUNT,
            ),
            3 => (
                CharacterId::ALL
                    .iter()
                    .filter(|&&id| meta.char_runs(id) > 0)
                    .count(),
                CharacterId::COUNT,
            ),
            _ => (TECH_COUNT, TECH_COUNT),
        }
    })
}

/// Rarity / semantic accent color for an entry card's top LED bar and detail title.
fn entry_accent(game: &GameHandle, index: usize) -> ColorToken {
    if !entry_met(game, index) {
        return theme::EDGE_SOFT;
    }
    let tab = usize::from(game.meta_ui().get().tab.min(TABS as u8 - 1));
    let entry = visible_index(game, tab, index);
    if entry >= tab_len(tab) {
        return theme::EDGE_SOFT;
    }
    match tab {
        0 => theme::tier(ItemId::ALL[entry].def().rarity),
        1 => {
            if WeaponId::ALL[entry].def().owner.is_some() {
                theme::COIN
            } else {
                theme::TIER[1]
            }
        }
        2 => {
            if EnemyId::ALL[entry].def().boss {
                theme::METER_BOSS
            } else {
                theme::EDGE
            }
        }
        3 => theme::METER_HP,
        _ => match tech_entry(entry) {
            TechEntry::Transform(_) => theme::COIN,
            TechEntry::Middleware(id) => theme::tier(id.def().rarity),
            TechEntry::Active(_) => theme::METER_SHIELD,
            TechEntry::Macro(_) => theme::TIER[2],
        },
    }
}

/// Card border color: bright cyan while focused/pinned, else semantic accent.
fn card_border(game: &GameHandle, index: usize, slot: u8) -> ColorToken {
    if card_focus() == Some(slot) {
        theme::METER_SHIELD
    } else {
        entry_accent(game, index)
    }
}

/// Whether the card should draw an emphasized 2px frame (focused, T4/Boss/Set).
fn card_emphasized(game: &GameHandle, index: usize, slot: u8) -> bool {
    if card_focus() == Some(slot) {
        return true;
    }
    if !entry_met(game, index) {
        return false;
    }
    let tab = usize::from(game.meta_ui().get().tab.min(TABS as u8 - 1));
    let entry = visible_index(game, tab, index);
    if entry >= tab_len(tab) {
        return false;
    }
    match tab {
        0 => ItemId::ALL[entry].def().rarity >= 4,
        1 => WeaponId::ALL[entry].def().owner.is_some(),
        2 => EnemyId::ALL[entry].def().boss,
        4 => matches!(tech_entry(entry), TechEntry::Transform(_)),
        _ => false,
    }
}

/// The focused entry's name, or nothing while no card is focused.
fn detail_name(game: &GameHandle) -> Phrase {
    focused_index(game).map_or(NOTHING, |index| entry_name(game, index))
}

fn detail_title_color(game: &GameHandle) -> ColorToken {
    focused_index(game).map_or(ColorToken::Primary, |index| entry_accent(game, index))
}

/// Context metadata string shown on the top-right of the framed Codex Inspector Well.
fn detail_badge(game: &GameHandle) -> String {
    let Some(index) = focused_index(game) else {
        let solved = game.read(|g| crate::rumors::count_solved(&g.sim.meta));
        return format!(
            "{} {solved}/{}",
            i18n::RUMORS_PROGRESS.get(),
            crate::rumors::RUMORS.len()
        );
    };
    if !entry_met(game, index) {
        return String::new();
    }
    let state = game.meta_ui().get();
    let tab = usize::from(state.tab.min(TABS as u8 - 1));
    let entry = visible_index(game, tab, index);
    if entry >= tab_len(tab) {
        return String::new();
    }
    let lang = game.lang();
    match tab {
        0 => {
            let id = ItemId::ALL[entry];
            let def = id.def();
            let set_short = item_transform_tag(id).map(|t| i18n::phrase(t.def().short).get());
            match (def.owner, set_short, lang) {
                (Some(owner), Some(s), Lang::Zh) => {
                    let owner_name = i18n::phrase(owner.def().name).get();
                    format!("T{} · 专属:{} · 套装:{}", def.rarity, owner_name, s)
                }
                (Some(owner), Some(s), Lang::En) => {
                    let owner_name = i18n::phrase(owner.def().name).get();
                    format!("T{} · {} · Set:{}", def.rarity, owner_name, s)
                }
                (Some(owner), None, Lang::Zh) => {
                    let owner_name = i18n::phrase(owner.def().name).get();
                    format!("T{} · 专属:{}", def.rarity, owner_name)
                }
                (Some(owner), None, Lang::En) => {
                    let owner_name = i18n::phrase(owner.def().name).get();
                    format!("T{} · {}", def.rarity, owner_name)
                }
                (None, Some(s), Lang::Zh) => format!("T{} · 套装:{}", def.rarity, s),
                (None, Some(s), Lang::En) => format!("T{} · Set:{}", def.rarity, s),
                (None, None, Lang::Zh) => format!("T{} · 通用组件", def.rarity),
                (None, None, Lang::En) => format!("T{} · Core Gear", def.rarity),
            }
        }
        1 => {
            let id = WeaponId::ALL[entry];
            let def = id.def();
            let dmg = def.damage[0].to_int();
            let cd10 = (def.cooldown[0].to_f32() * 10.0).round() as i32;
            let set_short = weapon_transform_tag(id).map(|t| i18n::phrase(t.def().short).get());
            match (set_short, lang) {
                (Some(s), Lang::Zh) => format!(
                    "伤 {} · 冷却 {}.{}s · 套装:{}",
                    dmg,
                    cd10 / 10,
                    cd10 % 10,
                    s
                ),
                (Some(s), Lang::En) => {
                    format!("DMG {} · CD {}.{}s · Set:{}", dmg, cd10 / 10, cd10 % 10, s)
                }
                (None, Lang::Zh) => format!("伤 {} · 冷却 {}.{}s", dmg, cd10 / 10, cd10 % 10),
                (None, Lang::En) => format!("DMG {} · CD {}.{}s", dmg, cd10 / 10, cd10 % 10),
            }
        }
        2 => {
            let def = EnemyId::ALL[entry].def();
            if let crate::data::EnemyBehavior::Clock(pattern) = def.behavior {
                let axes = match pattern {
                    crate::data::ClockPattern::Cross => "+",
                    crate::data::ClockPattern::Skew => "×",
                };
                return format!(
                    "{} {} · {} {:.1}s · {} {}",
                    i18n::ENEMY_HP.get(),
                    def.hp.to_int(),
                    axes,
                    pattern.interval().to_f32(),
                    i18n::ENEMY_DMG.get(),
                    def.damage.to_int()
                );
            }
            let prefix = if def.boss { "BOSS · " } else { "" };
            format!(
                "{prefix}{} {} · {} {} · {} {}",
                i18n::ENEMY_HP.get(),
                def.hp.to_int(),
                i18n::ENEMY_SPD.get(),
                def.speed.to_int(),
                i18n::ENEMY_DMG.get(),
                def.damage.to_int(),
            )
        }
        3 => {
            let id = CharacterId::ALL[entry];
            game.read(|g| {
                format!(
                    "{} {} · {} {} · {} {}",
                    RUNS.get(),
                    g.sim.meta.char_runs(id),
                    WINS.get(),
                    g.sim.meta.char_wins(id),
                    BEST.get(),
                    g.sim.meta.char_best(id),
                )
            })
        }
        _ => match tech_entry(entry) {
            TechEntry::Transform(_) => format!("{} · {}", TECH_SET.get(), TECH_SET_REQ.get()),
            TechEntry::Middleware(id) => format!(
                "T{} {} · {} · {} {}",
                id.def().rarity,
                TECH_PLUGIN.get(),
                i18n::phrase(id.def().tag.def().short).get(),
                TECH_COST.get(),
                id.def().price[0].max(0)
            ),
            TechEntry::Active(id) => format!(
                "{} · {} · {} {}",
                TECH_ACTIVE.get(),
                i18n::phrase(id.def().tag.def().short).get(),
                TECH_CHARGE.get(),
                id.def().charge_cost
            ),
            TechEntry::Macro(_) => format!("{} · {}", TECH_MACRO.get(), TECH_MACRO_TAG.get()),
        },
    }
}

/// Body text inside the framed Codex Inspector Well.
fn detail_body_text(game: &GameHandle) -> String {
    let Some(index) = focused_index(game) else {
        let tab = u64::from(game.meta_ui().get().tab);
        let page = u64::from(game.meta_ui().get().page);
        let rumor = game.read(|g| {
            crate::rumors::pick_rumor(
                &g.sim.meta,
                None,
                tab.wrapping_mul(17)
                    .wrapping_add(page)
                    .wrapping_add(g.sim.meta.runs as u64),
            )
        });
        if let Some(id) = rumor
            && let Some(p) = crate::rumors::rumor_phrase(id)
        {
            return p.get().to_string();
        }
        return i18n::RUMORS_ALL_SOLVED.get().to_string();
    };
    if !entry_met(game, index) {
        return CODEX_UNMET_HINT.get().to_string();
    }
    let state = game.meta_ui().get();
    let tab = usize::from(state.tab.min(TABS as u8 - 1));
    let entry = visible_index(game, tab, index);
    if entry >= tab_len(tab) {
        return CODEX_IDLE_PROMPT.get().to_string();
    }
    match tab {
        0 => i18n::phrase(ItemId::ALL[entry].def().desc)
            .get()
            .to_string(),
        1 => i18n::phrase(WeaponId::ALL[entry].def().desc)
            .get()
            .to_string(),
        2 => {
            let def = EnemyId::ALL[entry].def();
            let id = EnemyId::ALL[entry];
            game.read(|g| {
                let seen = g.sim.meta.enemy_seen(id);
                let kills = g.sim.meta.enemy_kills(id);
                let armor = def.armor.to_int();
                match game.lang() {
                    Lang::Zh => format!(
                        "{} {} · {} {} · 护甲 {} · 掉落材料 {}",
                        SEEN.get(),
                        seen,
                        KILLS.get(),
                        kills,
                        armor,
                        def.drop
                    ),
                    Lang::En => format!(
                        "{} {} · {} {} · Armor {} · Drop {}",
                        SEEN.get(),
                        seen,
                        KILLS.get(),
                        kills,
                        armor,
                        def.drop
                    ),
                }
            })
        }
        3 => i18n::phrase(CharacterId::ALL[entry].def().desc)
            .get()
            .to_string(),
        _ => match tech_entry(entry) {
            TechEntry::Transform(tag) => i18n::phrase(tag.def().desc).get().to_string(),
            TechEntry::Middleware(id) => i18n::phrase(id.def().desc).get().to_string(),
            TechEntry::Active(id) => i18n::phrase(id.def().desc).get().to_string(),
            TechEntry::Macro(id) => i18n::phrase(id.def().desc).get().to_string(),
        },
    }
}

/// The codex screen: a backdrop, a panel, and the tab's page of cards.
#[compose]
pub fn codex(game: model!(Game)) -> Entity {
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
                padding: @width { pad(width, 4, 24) },
                container: true
            ) {
                Column (
                    width: Dimension::FULL,
                    max_width: 1040,
                    padding: @width {
                        pad(
                            width,
                            if crate::ui::safe_area::current().content_height() >= 340 { 8 } else { 4 },
                            16,
                        )
                    },
                    row_gap: @width { gap(width, 3, 8) },
                    column_gap: @width { gap(width, 3, 8) },
                    align: AlignItems::Stretch,
                    container: true
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: ColorToken::Primary,
                    },
                ] {
                    codex_head (game.clone())
                    codex_filters (game.clone())
                    View (width: Dimension::FULL, visible: @width { !is_compact(width) }) {
                        codex_body_wide (game.clone())
                    }
                    View (width: Dimension::FULL, visible: @width { is_compact(width) }) {
                        codex_body_compact (game.clone())
                    }
                    codex_detail (game.clone())
                    codex_foot (game.clone())
                }
            }
        }
    }
}

/// Panel head: 2-row hierarchy with active tab completion bar + 5 equal full-width tabs.
#[compose]
fn codex_head(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            row_gap: @width { gap(width, 2, 4) },
            column_gap: 4,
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
                        height: @width {
                            Dimension::px(
                                line_box(if is_compact(width) { theme::TEXT_CAPTION } else { theme::TEXT_BODY }),
                            )
                        },
                        text_color: ColorToken::OnSurface,
                        text: ${ CODEX_TITLE }
                    )
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${
                            let tab = usize::from(game.meta_ui().get().tab.min(TABS as u8 - 1));
                            let (got, total) = tab_progress(&game, tab);
                            let pct = (got * 100) / total.max(1);
                            format_args!("{} {}/{} ({}%)", COLLECTED.get(), got, total, pct)
                        },
                        capacity: 36
                    )
                }
                Row (gap: theme::GAP_SM, align: AlignItems::Center) {
                    View (
                        visible: @width { !is_compact(width) },
                        width: Dimension::px(180),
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
                            value: ${
                                let tab = usize::from(game.meta_ui().get().tab.min(TABS as u8 - 1));
                                let (got, total) = tab_progress(&game, tab);
                                ratio(got as i32, total.max(1) as i32)
                            }
                        )
                    }
                    codex_sandbox_pill (game.clone())
                }
            }
            Row (
                width: Dimension::FULL,
                gap: theme::GAP_XS,
                align: AlignItems::Center
            ) {
                walk ${ 0..TABS } with index by index {
                    codex_tab (game.clone(), index)
                }
            }
        }
    }
}

/// Compact gold-accent Staging Sandbox entry pill in the Codex header toolbar
/// (keeps `TABS == 5` and card grid Y-offset untouched).
#[compose]
fn codex_sandbox_pill(game: model!(Game)) -> Entity {
    ui! {
        View (
            height: @width { Dimension::px(if is_compact(width) { 18 } else { 20 }) },
            padding: Padding::hv_px(8, 0),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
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
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: theme::COIN,
                text: ${ i18n::SANDBOX_ENTRY }
            ) [
                IgnoreHitTest,
            ]
        } on Tap {
            audio::queue_ui(&game, audio::UI_CONFIRM);
            game.enter_sandbox();
        }
    }
}

fn codex_btn_h(compact_w: bool) -> i32 {
    if !compact_w {
        return 26;
    }
    let h = crate::ui::safe_area::current().content_height();
    if h >= 340 {
        28
    } else if h >= 280 {
        24
    } else {
        18
    }
}

/// One full-width equal tab with bottom active highlight bar and tab count.
#[compose]
fn codex_tab(game: model!(Game), index: usize) -> Entity {
    let label = match index {
        0 => TAB_ITEMS,
        1 => TAB_WEAPONS,
        2 => TAB_ENEMIES,
        3 => TAB_HEROES,
        _ => TAB_TECH,
    };
    ui! {
        Surface (
            skin: ${ if game.meta_ui().get().tab == index as u8 { Skin::Secondary } else { Skin::Quiet } },
            accent: ${ if game.meta_ui().get().tab == index as u8 { theme::COIN } else { theme::EDGE_SOFT } },
            grow: 1,
            min_width: 0,
            height: ${
                Dimension::px(
                    codex_btn_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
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
                    if game.meta_ui().get().tab == index as u8 {
                        theme::COIN
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ label }
            )
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            game.meta_ui()
                .update(|state| {
                    state.tab = index as u8;
                    state.page = 0;
                    state.page_compact = 0;
                    state.cursor = 0;
                });
        }
    }
}

/// Fixed-height filter & tab context bar so switching between all 5 tabs causes zero layout jump.
#[compose]
fn codex_filters(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${
                Dimension::px(
                    codex_btn_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
            gap: theme::GAP_XS,
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween
        ) {
            Row (
                visible: ${ game.meta_ui().get().tab == 0 },
                gap: theme::GAP_XS,
                align: AlignItems::Center
            ) {
                walk ${ 0..5usize } with tier by tier {
                    rarity_chip (game.clone(), tier)
                }
                exclusive_chip (game.clone())
            }
            Text (
                visible: ${ game.meta_ui().get().tab != 0 },
                style: CAPTION_START,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurfaceVariant,
                text: ${
                    match game.meta_ui().get().tab {
                        1 => TAB_SUB_WEAPONS,
                        2 => TAB_SUB_ENEMIES,
                        3 => TAB_SUB_HEROES,
                        _ => TAB_SUB_TECH,
                    }
                },
                capacity: 96
            )
            Text (
                visible: @width { !is_compact(width) },
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurfaceVariant,
                text: ${
                    let tab = usize::from(game.meta_ui().get().tab.min(TABS as u8 - 1));
                    let shown = visible_len(&game, tab);
                    match game.lang() {
                        Lang::Zh => format!("共 {shown} 项"),
                        Lang::En => format!("{shown} entries"),
                    }
                },
                capacity: 24
            )
        }
    }
}

fn tier_chip_color(tier: usize) -> ColorToken {
    match tier {
        1 => theme::TIER[0],
        2 => theme::TIER[1],
        3 => theme::TIER[2],
        4 => theme::TIER[3],
        _ => theme::COIN,
    }
}

/// One color-coded rarity chip; its border and text light up in its tier color when active.
#[compose]
fn rarity_chip(game: model!(Game), tier: usize) -> Entity {
    ui! {
        Surface (
            skin: Skin::Badge,
            accent: ${
                if game.meta_ui().get().rarity == tier as u8 {
                    tier_chip_color(tier)
                } else {
                    theme::EDGE_SOFT
                }
            },
            height: ${
                Dimension::px(
                    codex_btn_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
            padding: (Dimension::px(8), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            InteractionFeedback,
        ] {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if game.meta_ui().get().rarity == tier as u8 {
                        tier_chip_color(tier)
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ TIER_CHIP[tier] }
            )
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            game.meta_ui()
                .update(|state| {
                    state.rarity = tier as u8;
                    state.page = 0;
                    state.page_compact = 0;
                    state.cursor = 0;
                });
        }
    }
}

/// The exclusive-only toggle chip.
#[compose]
fn exclusive_chip(game: model!(Game)) -> Entity {
    ui! {
        Surface (
            skin: Skin::Badge,
            accent: ${ if game.meta_ui().get().exclusive { theme::COIN } else { theme::EDGE_SOFT } },
            height: ${
                Dimension::px(
                    codex_btn_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
            padding: (Dimension::px(10), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            InteractionFeedback,
        ] {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if game.meta_ui().get().exclusive {
                        theme::COIN
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ EXCLUSIVE }
            )
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            game.meta_ui()
                .update(|state| {
                    state.exclusive = !state.exclusive;
                    state.page = 0;
                    state.page_compact = 0;
                    state.cursor = 0;
                });
        }
    }
}

/// Framed Codex Inspector Well: shows entry title + context badge on row 1,
/// and full description on desktop and mobile phones (`h >= 300`).
#[compose]
fn codex_detail(game: model!(Game)) -> Entity {
    ui! {
        Column (
            width: Dimension::FULL,
            height: ${
                let safe = crate::ui::safe_area::current();
                if !is_compact(Fixed::from_int(safe.content_width())) {
                    Dimension::px(48)
                } else if safe.content_height() >= 480 {
                    Dimension::px(64)
                } else if safe.content_height() >= 300 {
                    Dimension::px(44)
                } else {
                    Dimension::px(20)
                }
            },
            padding: @width { if is_compact(width) { Padding::hv_px(8, 4) } else { Padding::hv_px(10, 5) } },
            row_gap: 3,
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
                    text_color: ${ detail_title_color(&game) },
                    text: ${ detail_name(&game) },
                    capacity: 48
                )
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ detail_badge(&game) },
                    capacity: 96
                )
            }
            Text (
                visible: ${
                    let safe = crate::ui::safe_area::current();
                    !is_compact(Fixed::from_int(safe.content_width())) || safe.content_height() >= 300
                },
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

/// The current page of entries as a wrapping grid, four to a row.
#[compose]
fn codex_body_wide(game: model!(Game)) -> Entity {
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
            walk ${ page_range(&game, WIDE_PER_PAGE) } with index by index {
                codex_card_wide (game.clone(), index)
            }
        }
    }
}

/// The same page on the compact viewport, two to a row.
#[compose]
fn codex_body_compact(game: model!(Game)) -> Entity {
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
            walk ${ page_range(&game, COMPACT_PER_PAGE) } with index by index {
                codex_card_compact (game.clone(), index)
            }
        }
    }
}

/// Whether the codex's own cards are on screen: the meta screen is open and
/// showing a collection tab rather than the achievement list.
fn codex_live(game: &Game) -> bool {
    let state = game.meta_ui().get();
    state.open && !state.achievements && !state.records
}

/// Pixel-art `tech_icons.mirx` sprite index for Tech Stack Codex entries
/// (Middlewares, Active Artifacts, and Hotfix Macros).
fn codex_tech_icon(game: &Game, index: usize) -> Option<usize> {
    if !is_tech_tab(&game.meta_ui()) || index >= TECH_COUNT {
        return None;
    }
    match tech_entry(index) {
        TechEntry::Middleware(id) => Some(crate::materials::middleware_icon_index(id)),
        TechEntry::Active(id) => Some(crate::materials::active_icon_index(id)),
        TechEntry::Macro(id) => Some(crate::materials::macro_icon_index(id)),
        TechEntry::Transform(_) => None,
    }
}

fn codex_has_tech_icon(game: &GameHandle, index: usize) -> bool {
    is_tech_tab(&game.meta_ui())
        && index < TECH_COUNT
        && !matches!(tech_entry(index), TechEntry::Transform(_))
}

#[compose]
fn codex_card_wide(game: model!(Game), index: usize) -> Entity {
    let slot = (index - page_range(&game, WIDE_PER_PAGE).start) as u8;
    ui! {
        Surface (
            skin: ${ if card_emphasized(&game, index, slot) { Skin::CardSelected } else { Skin::Card } },
            accent: ${ card_border(&game, index, slot) },
            direction: FlexDirection::Column,
            width: @width { card_width(width, WIDE_COLUMNS) },
            height: Dimension::px(WIDE_CARD_H),
            padding: Padding {
                left: Dimension::px(8 + WIDE_SLOT + 6),
                right: Dimension::px(8),
                top: Dimension::px(6),
                bottom: Dimension::px(4),
            },
            align: AlignItems::Stretch,
            justify: JustifyContent::SpaceBetween,
            row_gap: 0,
            column_gap: 0
        ) [
            SurfaceTrim {
                accent_edge: Some(true),
                accent_band: Some(true),
                ..Default::default()
            },
            CardSlot { slot, live: codex_live },
        ] {
            card_model (game.clone(), slot, WIDE_SLOT, 8, (WIDE_CARD_H - WIDE_SLOT) / 2)
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                Row (gap: 4, align: AlignItems::Center, grow: 1, min_width: 0) {
                    View (
                        visible: ${ codex_has_tech_icon(&game, index) },
                        width: Dimension::px(16),
                        height: Dimension::px(16),
                        shrink: 0
                    ) [
                        TechIcon {
                            game: game.clone(),
                            slot: index,
                            resolve: codex_tech_icon,
                        },
                        IgnoreHitTest,
                    ]
                    Text (
                        grow: 1,
                        min_width: 0,
                        style: CAPTION_START,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            if entry_met(&game, index) {
                                ColorToken::OnSurface
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
                        text: ${ entry_name(&game, index) },
                        capacity: 48
                    )
                }
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    visible: ${ figure_c(&game, index).is_some() },
                    text: ${
                        format_args!(
                            "{} {}", figure_c(& game, index).map_or(BEST, | figure | figure.0).get(),
                            figure_c(& game, index).map_or(0, | figure | figure.1)
                        )
                    },
                    capacity: 24
                )
            }
            Text (
                style: CAPTION_START,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurfaceVariant,
                visible: ${ entry_met(&game, index) && !is_tech_tab(&game.meta_ui()) },
                text: ${
                    format_args!(
                        "{} {} · {} {}{}", figure_a(& game, index).map_or(ACQUIRED, | figure | figure.0)
                        .get(), figure_a(& game, index).map_or(0, | figure | figure.1), figure_b(& game,
                        index).map_or(LEVEL, | figure | figure.0).get(), figure_b(& game, index)
                        .map_or(0, | figure | figure.1), if entry_exclusive(& game, index) { " ★" }
                        else { "" }
                    )
                },
                capacity: 48
            )
            Text (
                style: CAPTION_START,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${ entry_accent(&game, index) },
                visible: ${ entry_met(&game, index) && is_tech_tab(&game.meta_ui()) },
                text: ${ format_args!("{} · {}", tech_badges(index).0.get(), tech_badges(index).1.get()) },
                capacity: 48
            )
        } on Tap { pin_card(slot); }
    }
}

/// The same card on the compact viewport, where a row holds two.
#[compose]
fn codex_card_compact(game: model!(Game), index: usize) -> Entity {
    let slot = (index - page_range(&game, COMPACT_PER_PAGE).start) as u8;
    ui! {
        Surface (
            skin: Skin::Card,
            accent: ${ card_border(&game, index, slot) },
            direction: FlexDirection::Column,
            width: @width { card_width(width, COMPACT_COLUMNS) },
            height: Dimension::px(COMPACT_CARD_H),
            padding: Padding {
                left: Dimension::px(6 + COMPACT_SLOT + 4),
                right: Dimension::px(6),
                top: Dimension::px(2),
                bottom: Dimension::px(2),
            },
            align: AlignItems::Stretch,
            justify: JustifyContent::Center,
            row_gap: 0,
            column_gap: 0
        ) [
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            CardSlot { slot, live: codex_live },
        ] {
            card_model (game.clone(), slot, COMPACT_SLOT, 6, (COMPACT_CARD_H - COMPACT_SLOT) / 2)
            Row (
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                Row (gap: 4, align: AlignItems::Center, grow: 1, min_width: 0) {
                    View (
                        visible: ${ codex_has_tech_icon(&game, index) },
                        width: Dimension::px(14),
                        height: Dimension::px(14),
                        shrink: 0
                    ) [
                        TechIcon {
                            game: game.clone(),
                            slot: index,
                            resolve: codex_tech_icon,
                        },
                        IgnoreHitTest,
                    ]
                    Text (
                        grow: 1,
                        min_width: 0,
                        style: CAPTION_START,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            if entry_met(&game, index) {
                                ColorToken::OnSurface
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
                        text: ${ entry_name(&game, index) },
                        capacity: 48
                    )
                }
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    visible: ${ figure_c(&game, index).is_some() },
                    text: ${
                        format_args!(
                            "{} {}", figure_c(& game, index).map_or(BEST, | figure | figure.0).get(),
                            figure_c(& game, index).map_or(0, | figure | figure.1)
                        )
                    },
                    capacity: 24
                )
            }
        } on Tap { pin_card(slot); }
    }
}

/// Panel foot: Back button, adaptive KB/Gamepad hints, and fixed-width `<< < Page X/Y > >>` pager.
#[compose]
fn codex_foot(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            gap: theme::GAP_SM,
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween
        ) {
            View (
                height: ${
                    Dimension::px(
                        codex_btn_h(
                            is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                        ),
                    )
                },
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
                prompt_cap (game.clone(), PROMPT_BACK)
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ BACK }
                )
            } on Tap {
                audio::queue_ui(&game, audio::UI_MOVE);
                game.meta_ui()
                    .update(|state| {
                        state.open = false;
                    });
            }
            View (visible: @width { !is_compact(width) }) [
                IgnoreHitTest,
            ] {
                Text (
                    visible: ${ game.input_mode() != InputMode::Touch },
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        if game.input_mode() == InputMode::Gamepad {
                            i18n::CODEX_PAD_HINT
                        } else {
                            i18n::CODEX_KB_HINT
                        }
                    }
                )
            }
            Row (gap: theme::GAP_XS, align: AlignItems::Center) {
                codex_jump_btn (game.clone(), -5)
                page_arrow (game.clone(), false)
                Text (
                    style: CAPTION,
                    visible: @width { !is_compact(width) },
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${
                        format_args!(
                            "{} {}/{}", PAGE.get(), page_label(& game, WIDE_PER_PAGE).0, page_label(& game,
                            WIDE_PER_PAGE).1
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
                            "{} {}/{}", PAGE.get(), page_label(& game, COMPACT_PER_PAGE).0, page_label(&
                            game, COMPACT_PER_PAGE).1
                        )
                    },
                    capacity: 32
                )
                page_arrow (game.clone(), true)
                codex_jump_btn (game.clone(), 5)
            }
        }
    }
}

#[compose]
fn codex_jump_btn(game: model!(Game), delta: i32) -> Entity {
    ui! {
        View (
            visible: @width { !is_compact(width) },
            width: Dimension::px(28),
            height: Dimension::px(24),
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
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurfaceVariant,
                text: ${ if delta > 0 { ">>" } else { "<<" } }
            )
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            let total = visible_len(&game, usize::from(game.meta_ui().get().tab));
            jump_page(
                &game.meta_ui(),
                delta,
                last_page_of(total, WIDE_PER_PAGE) as u8,
                last_page_of(total, COMPACT_PER_PAGE) as u8,
            );
            game.meta_ui().update(|s| s.cursor = 0);
        }
    }
}

/// Fixed-width page arrow (dims cleanly at page boundaries without jumping).
#[compose]
fn page_arrow(game: model!(Game), forward: bool) -> Entity {
    ui! {
        View (
            width: Dimension::px(32),
            height: ${
                Dimension::px(
                    codex_btn_h(
                        is_compact(Fixed::from_int(crate::ui::safe_area::current().content_width())),
                    ),
                )
            },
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
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    let per_page = if is_compact(
                        Fixed::from_int(crate::ui::safe_area::current().content_width()),
                    ) {
                        COMPACT_PER_PAGE
                    } else {
                        WIDE_PER_PAGE
                    };
                    let (cur, max_p) = page_label(&game, per_page);
                    let enabled = if forward { cur < max_p } else { cur > 1 };
                    if enabled { ColorToken::OnSurface } else { ColorToken::OnSurfaceVariant }
                },
                text: ${ if forward { ">" } else { "<" } }
            )
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            let total = visible_len(&game, usize::from(game.meta_ui().get().tab));
            turn_page(
                &game.meta_ui(),
                forward,
                last_page_of(total, WIDE_PER_PAGE) as u8,
                last_page_of(total, COMPACT_PER_PAGE) as u8,
            );
            game.meta_ui().update(|s| s.cursor = 0);
        }
    }
}
