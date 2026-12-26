//! Categorized 4-tab Settings overlay, opened from Title (`S`) or Pause and
//! closed with `Esc`:
//! - Tab 0 (`Audio & Display`, 6 rows): Music, SFX, Render Resolution, FPS Cap,
//!   Language, Display Mode (Fullscreen / Windowed).
//! - Tab 1 (`Combat & Clarity`, 6 rows): Screen Shake, Damage Numbers, 3D Transform
//!   Cinematic, Friendly VFX Opacity, Enemy Shot Outline, Haptics / Rumble.
//! - Tab 2 (`Controls & Touch`, 6 rows): Row 0 stable sub-mode toggle (`Touch Layout`
//!   / `Keybinds` + clickable `< 1/4 >` pager), Rows 1..=4 controls or 4 keybinds per
//!   page, Row 5 dedicated Reset row (two-step confirm-only so accidental taps or
//!   left/right never wipe binds).
//! - Tab 3 (`Save`, 3 rows): Portable backup code Export, Transfer Code input,
//!   Import with localized `SaveImportError` status feedback.
//!
//! Every tab stays `<= 6` rows so desktop (`1280x720`, `960x640`), portrait
//! (`390x844`), short landscape (`640x294`), and headless (`400x225`) viewports
//! fit cleanly with zero scrolling or clipping.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::input::event::input::{Key, PhysicalKey};
use mirui::prelude::*;
use mirui::ui::widgets::{
    ParagraphStyle, Placeholder, Text, TextAlign, TextEditing, TextOverflow, TextVerticalAlign,
};
use mirui::ui::{HitTarget, IgnoreHitTest, InteractionFeedback};

use crate::audio;
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::model::{Game, GameHandle};
use crate::save::SaveImportError;
use crate::settings;
use crate::theme;
use crate::ui::live::Pulse;
use crate::ui::safe_area;
use crate::ui::surface::{Skin, Surface, SurfaceTrim};
use crate::ui::widgets::{
    CAPTION, CAPTION_START, DIM, LABEL, PANEL_HEAD, PROMPT_BACK, PROMPT_SETTINGS, PROMPT_TAB_NEXT,
    PROMPT_TAB_PREV, ROW_LABEL, STAT_VALUE, TITLE, gap, is_compact, line_box, pad, pick,
    prompt_cap,
};

/// Number of top-level Settings tabs (`Audio & Display`, `Combat & Clarity`, `Controls & Touch`, `Save`).
pub const TAB_COUNT: u8 = 4;
/// Sub-mode indices inside Tab 2 (`Controls & Touch`).
pub const CONTROLS_SUB_TOUCH: u8 = 0;
pub const CONTROLS_SUB_KEYS: u8 = 1;
/// Number of 4-action pages covering the 16 rebindable combat actions.
pub const KEYBIND_PAGES: u8 = 4;

/// Transient status message for the Settings `Save` export/import panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SaveTransferStatus {
    #[default]
    Idle,
    Exported,
    Imported,
    Err(SaveImportError),
}

/// Tabbed Settings overlay state stored per `Game` instance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettingsUi {
    pub open: bool,
    pub tab: u8,
    pub controls_sub: u8,
    pub keybind_page: u8,
    /// When `Some(idx)`, the next physical key press binds `CombatAction[idx]` (Esc cancels).
    pub capture_action: Option<u8>,
    /// Two-step confirmation latch for destructive Reset buttons on Tab 2 Row 5.
    pub confirm_reset: bool,
}

impl SettingsUi {
    pub fn open_for(&mut self, prefer_touch: bool) {
        self.open = true;
        self.tab = 0;
        self.controls_sub = if prefer_touch {
            CONTROLS_SUB_TOUCH
        } else {
            CONTROLS_SUB_KEYS
        };
        self.keybind_page = 0;
        self.capture_action = None;
        self.confirm_reset = false;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.tab = 0;
        self.keybind_page = 0;
        self.capture_action = None;
        self.confirm_reset = false;
    }

    pub fn row_count(self) -> u8 {
        match self.tab {
            0 => 6,
            1 => 6,
            2 => 6,
            _ => 3,
        }
    }
}

/// Read the current per-`Game` Save transfer status (reactive inside `ui!`).
pub fn save_transfer_status(game: &GameHandle) -> SaveTransferStatus {
    game.read(|g| g.ui.save_transfer_status.clone()).get()
}

fn set_save_transfer_status(game: &GameHandle, status: SaveTransferStatus) {
    game.read(|g| g.ui.save_transfer_status.clone()).set(status);
}

fn set_save_transfer_status_mut(game: &Game, status: SaveTransferStatus) {
    game.ui.save_transfer_status.set(status);
}

/// Number of keyboard/gamepad navigable rows on the active tab (legacy alias kept for callers).
pub const SETTING_ROWS: u8 = 6;

/// Active row count for a `SettingsUi` snapshot.
pub fn row_count_for(state: SettingsUi) -> u8 {
    state.row_count()
}

/// Canonical 16-action combat keybind metadata (display names + defaults).
pub const COMBAT_ACTION_LABELS: [(Phrase, &str); 16] = [
    (Phrase::new("Move Up", "向上移动"), "W"),
    (Phrase::new("Move Down", "向下移动"), "S"),
    (Phrase::new("Move Left", "向左移动"), "A"),
    (Phrase::new("Move Right", "向右移动"), "D"),
    (Phrase::new("Panic Dash", "极限闪避"), "Shift"),
    (Phrase::new("Active Artifact", "主动神器"), "Space"),
    (Phrase::new("Hotfix Macro", "热修宏"), "R"),
    (Phrase::new("2D / 3D View", "切换视角"), "V"),
    (Phrase::new("3D Quick Turn", "3D 快速转身"), "X"),
    (Phrase::new("Auto / Manual Aim", "切换瞄准"), "F"),
    (Phrase::new("3D Turn Left", "3D 左转镜头"), "Q"),
    (Phrase::new("3D Turn Right", "3D 右转镜头"), "E"),
    (Phrase::new("Interact", "互动拾取"), "G"),
    (Phrase::new("Force Ship (Debt)", "挂账强买"), "H"),
    (Phrase::new("Full Map", "放大全层地图"), "M"),
    (Phrase::new("1x / 2x Speed", "战斗变速"), "T"),
];

/// One change a chip or row button makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Music(u8),
    Sfx(u8),
    Res(u8),
    Fps(u8),
    Lang(Lang),
    Fullscreen(bool),
    Shake(bool),
    Numbers(bool),
    TransformCine(bool),
    FriendlyVfx(u8),
    EnemyContrast(bool),
    Haptics(bool),
    TouchLeftHanded(bool),
    TouchScale(u8),
    TouchOpacity(u8),
    TouchFixedStick(bool),
    ResetTouch,
    ResetKeys,
    SelectTab(u8),
    SelectControlsSub(u8),
    StepKeyPage(i8),
    CaptureKey(u8),
}

/// Writes one setting and pushes the whole record into the runtime sinks.
fn apply_action(game: &GameHandle, action: Action) {
    if !matches!(action, Action::ResetTouch | Action::ResetKeys)
        && game.settings_ui().get().confirm_reset
    {
        game.settings_ui().update(|s| s.confirm_reset = false);
    }
    let save = game.read(|state| state.save.clone());
    match action {
        Action::Music(level) => save.update(|s| s.set_music(level)),
        Action::Sfx(level) => save.update(|s| s.set_sfx(level)),
        Action::Res(index) => save.update(|s| s.set_render_res(index)),
        Action::Fps(cap) => save.update(|s| s.set_fps_cap(cap)),
        Action::Lang(lang) => game.set_lang(lang),
        Action::Fullscreen(want) => {
            if game.is_fullscreen() != want {
                game.update(|g| g.toggle_fullscreen());
            }
            audio::queue_ui(game, audio::UI_MOVE);
            return;
        }
        Action::Shake(on) => save.update(|s| s.set_shake(on)),
        Action::Numbers(on) => save.update(|s| s.set_dmg_numbers(on)),
        Action::TransformCine(on) => save.update(|s| s.set_transform_cine(on)),
        Action::FriendlyVfx(pct) => save.update(|s| s.set_friendly_vfx_alpha(pct)),
        Action::EnemyContrast(on) => save.update(|s| s.set_enemy_bullet_contrast(on)),
        Action::Haptics(on) => save.update(|s| s.set_haptics(on)),
        Action::TouchLeftHanded(on) => save.update(|s| s.set_touch_left_handed(on)),
        Action::TouchScale(pct) => save.update(|s| s.set_touch_scale(pct)),
        Action::TouchOpacity(pct) => save.update(|s| s.set_touch_opacity(pct)),
        Action::TouchFixedStick(on) => save.update(|s| s.set_touch_fixed_stick(on)),
        Action::ResetTouch => {
            if !game.settings_ui().get().confirm_reset {
                game.settings_ui().update(|s| s.confirm_reset = true);
                audio::queue_ui(game, audio::UI_MOVE);
                return;
            }
            save.update(|s| s.reset_touch_defaults());
            game.settings_ui().update(|s| s.confirm_reset = false);
        }
        Action::ResetKeys => {
            if !game.settings_ui().get().confirm_reset {
                game.settings_ui().update(|s| s.confirm_reset = true);
                audio::queue_ui(game, audio::UI_MOVE);
                return;
            }
            save.update(|s| s.reset_keybinds());
            game.settings_ui().update(|s| {
                s.capture_action = None;
                s.confirm_reset = false;
            });
        }
        Action::SelectTab(tab) => {
            game.settings_ui().update(|s| {
                s.tab = tab.min(TAB_COUNT - 1);
                s.keybind_page = 0;
                s.capture_action = None;
                s.confirm_reset = false;
            });
            game.set_focus_index(0);
            audio::queue_ui(game, audio::UI_MOVE);
            return;
        }
        Action::SelectControlsSub(sub) => {
            game.settings_ui().update(|s| {
                s.controls_sub = sub.min(CONTROLS_SUB_KEYS);
                s.keybind_page = 0;
                s.capture_action = None;
                s.confirm_reset = false;
            });
            game.set_focus_index(0);
            audio::queue_ui(game, audio::UI_MOVE);
            return;
        }
        Action::StepKeyPage(delta) => {
            game.settings_ui().update(|s| {
                let len = i16::from(KEYBIND_PAGES);
                s.keybind_page =
                    (i16::from(s.keybind_page) + i16::from(delta)).rem_euclid(len) as u8;
                s.capture_action = None;
                s.confirm_reset = false;
            });
            audio::queue_ui(game, audio::UI_MOVE);
            return;
        }
        Action::CaptureKey(idx) => {
            game.settings_ui().update(|s| {
                s.confirm_reset = false;
                s.capture_action = if s.capture_action == Some(idx) {
                    None
                } else {
                    Some(idx)
                };
            });
            audio::queue_ui(game, audio::UI_MOVE);
            return;
        }
    }
    settings::apply(game);
    audio::queue_ui(game, audio::UI_MOVE);
}

fn push_save_to_runtime(game: &Game) {
    let (
        music,
        sfx,
        shake,
        transform_cine,
        fps_cap,
        render_res,
        friendly_vfx_alpha,
        enemy_bullet_contrast,
        haptics,
        touch_left_handed,
        touch_scale,
        touch_opacity,
        touch_fixed_stick,
        keybinds,
    ) = game.save.read(|s| {
        (
            s.music,
            s.sfx,
            s.shake,
            s.transform_cine,
            s.fps_cap,
            s.render_res,
            s.friendly_vfx_alpha,
            s.enemy_bullet_contrast,
            s.haptics,
            s.touch_left_handed,
            s.touch_scale,
            s.touch_opacity,
            s.touch_fixed_stick,
            s.keybinds,
        )
    });
    settings::apply_values(music, sfx, shake, fps_cap, render_res);
    settings::set_transform_cine(transform_cine);
    settings::apply_extended(
        friendly_vfx_alpha,
        enemy_bullet_contrast,
        haptics,
        touch_left_handed,
        touch_scale,
        touch_opacity,
        touch_fixed_stick,
        keybinds,
    );
}

fn cycle_slice(slice: &[u8], cur: u8, up: bool) -> u8 {
    let idx = slice.iter().position(|&v| v == cur).unwrap_or(0);
    let len = slice.len();
    let next = if up {
        (idx + 1) % len
    } else {
        (idx + len - 1) % len
    };
    slice[next]
}

/// Cycle the active Settings tab (`dir = -1 | 1`) and clamp `focus_index`.
pub fn step_tab(game: &mut Game, dir: i8) {
    game.settings_ui().update(|s| {
        let len = i16::from(TAB_COUNT);
        s.tab = (i16::from(s.tab) + i16::from(dir)).rem_euclid(len) as u8;
        s.keybind_page = 0;
        s.capture_action = None;
        s.confirm_reset = false;
    });
    game.focus_index = 0;
    game.cues.push(audio::UI_MOVE);
}

/// Step the Tab 2 Keybinds page (`dir = -1 | 1`) when on Tab 2 / Keybinds.
pub fn step_keybind_page(game: &mut Game, dir: i8) {
    let st = game.settings_ui().get();
    if st.tab != 2 || st.controls_sub != CONTROLS_SUB_KEYS {
        return;
    }
    game.settings_ui().update(|s| {
        let len = i16::from(KEYBIND_PAGES);
        s.keybind_page = (i16::from(s.keybind_page) + i16::from(dir)).rem_euclid(len) as u8;
        s.capture_action = None;
        s.confirm_reset = false;
    });
    game.cues.push(audio::UI_MOVE);
}

/// Step or toggle one setting row on the currently active Settings tab.
pub fn step_row(game: &mut Game, row: u8, dir: i8) {
    let tab = game.settings_ui().get().tab;
    step_row_in_tab(game, tab, row, dir);
}

/// Step or toggle one setting row in an explicit tab (`0..4`) via Left/Right.
/// Dedicated Reset rows (`Tab 2 Row 5`) and Save transfer rows (`Tab 3`)
/// intentionally ignore Left/Right to prevent accidental wipes; use [`confirm_row`].
pub fn step_row_in_tab(game: &mut Game, tab: u8, row: u8, dir: i8) {
    if game.settings_ui().get().confirm_reset && !(tab == 2 && row == 5) {
        game.settings_ui().update(|s| s.confirm_reset = false);
    }
    let up = dir >= 0;
    let save = game.save.clone();
    match tab {
        0 => match row {
            0 => {
                let cur = save.read(|s| s.music);
                let next = if up {
                    cur.saturating_add(10).min(100)
                } else {
                    cur.saturating_sub(10)
                };
                save.update(|s| s.set_music(next));
            }
            1 => {
                let cur = save.read(|s| s.sfx);
                let next = if up {
                    cur.saturating_add(10).min(100)
                } else {
                    cur.saturating_sub(10)
                };
                save.update(|s| s.set_sfx(next));
            }
            2 => {
                let cur = save.read(|s| s.render_res);
                let next = cycle_slice(res_offered(cur), cur, up);
                save.update(|s| s.set_render_res(next));
            }
            3 => {
                let cur = save.read(|s| s.fps_cap);
                let next = cycle_slice(&settings::FPS_CAPS, cur, up);
                save.update(|s| s.set_fps_cap(next));
            }
            4 => {
                let next = game.lang.toggle();
                game.set_lang(next);
            }
            _ => {
                game.toggle_fullscreen();
                game.cues.push(audio::UI_MOVE);
                return;
            }
        },
        1 => match row {
            0 => {
                let cur = save.read(|s| s.shake);
                save.update(|s| s.set_shake(!cur));
            }
            1 => {
                let cur = save.read(|s| s.dmg_numbers);
                save.update(|s| s.set_dmg_numbers(!cur));
            }
            2 => {
                let cur = save.read(|s| s.transform_cine);
                save.update(|s| s.set_transform_cine(!cur));
            }
            3 => {
                let cur = save.read(|s| s.friendly_vfx_alpha);
                let next = cycle_slice(&settings::FRIENDLY_VFX_ALPHAS, cur, up);
                save.update(|s| s.set_friendly_vfx_alpha(next));
            }
            4 => {
                let cur = save.read(|s| s.enemy_bullet_contrast);
                save.update(|s| s.set_enemy_bullet_contrast(!cur));
            }
            _ => {
                let cur = save.read(|s| s.haptics);
                save.update(|s| s.set_haptics(!cur));
            }
        },
        2 => {
            let sub = game.settings_ui().get().controls_sub;
            if row == 0 {
                game.settings_ui().update(|s| {
                    s.controls_sub = if s.controls_sub == CONTROLS_SUB_TOUCH {
                        CONTROLS_SUB_KEYS
                    } else {
                        CONTROLS_SUB_TOUCH
                    };
                    s.keybind_page = 0;
                    s.confirm_reset = false;
                });
                game.cues.push(audio::UI_MOVE);
                return;
            }
            if sub == CONTROLS_SUB_TOUCH {
                match row {
                    1 => {
                        let cur = save.read(|s| s.touch_left_handed);
                        save.update(|s| s.set_touch_left_handed(!cur));
                    }
                    2 => {
                        let cur = save.read(|s| s.touch_scale);
                        let next = cycle_slice(&settings::TOUCH_SCALES, cur, up);
                        save.update(|s| s.set_touch_scale(next));
                    }
                    3 => {
                        let cur = save.read(|s| s.touch_opacity);
                        let next = cycle_slice(&settings::TOUCH_OPACITIES, cur, up);
                        save.update(|s| s.set_touch_opacity(next));
                    }
                    4 => {
                        let cur = save.read(|s| s.touch_fixed_stick);
                        save.update(|s| s.set_touch_fixed_stick(!cur));
                    }
                    // Row 5 is Reset Touch Defaults: no-op on Left/Right.
                    _ => return,
                }
            } else {
                // Keybinds sub-mode: Rows 1..=4 flip pages on Left/Right; Row 5 Reset is confirm-only.
                if (1..=4).contains(&row) {
                    step_keybind_page(game, if up { 1 } else { -1 });
                }
                return;
            }
        }
        _ => return,
    }
    push_save_to_runtime(game);
    game.cues.push(audio::UI_MOVE);
}

/// Handle `Confirm` / `PrimaryConfirm` on the focused Settings row.
pub fn confirm_row(game: &mut Game, row: u8) {
    let st = game.settings_ui().get();
    if st.tab == 2 && row == 5 {
        if !st.confirm_reset {
            game.settings_ui().update(|s| s.confirm_reset = true);
            game.cues.push(audio::UI_MOVE);
            return;
        }
        let save = game.save.clone();
        if st.controls_sub == CONTROLS_SUB_TOUCH {
            save.update(|s| s.reset_touch_defaults());
        } else {
            save.update(|s| s.reset_keybinds());
        }
        game.settings_ui().update(|s| {
            s.capture_action = None;
            s.confirm_reset = false;
        });
        push_save_to_runtime(game);
        game.cues.push(audio::UI_CONFIRM);
        return;
    }
    if st.tab == 2 && st.controls_sub == CONTROLS_SUB_KEYS && (1..=4).contains(&row) {
        let idx = (st.keybind_page * 4 + (row - 1)).min(15);
        game.settings_ui().update(|s| {
            s.confirm_reset = false;
            s.capture_action = if s.capture_action == Some(idx) {
                None
            } else {
                Some(idx)
            };
        });
        game.cues.push(audio::UI_MOVE);
        return;
    }
    if st.tab == 3 && row == 0 {
        let _ = game.export_save_code();
        set_save_transfer_status_mut(game, SaveTransferStatus::Exported);
        game.cues.push(audio::UI_CONFIRM);
        return;
    }
    step_row_in_tab(game, st.tab, row, 1);
}

/// Cancels active keybind capture if armed, returning `true` when consumed.
pub fn cancel_capture(game: &mut Game) -> bool {
    if game.settings_ui().get().capture_action.is_some() {
        game.settings_ui().update(|s| s.capture_action = None);
        game.cues.push(audio::UI_MOVE);
        true
    } else {
        false
    }
}

/// Captures a physical key press while `SettingsUi::capture_action` is armed.
/// `Escape` cancels cleanly; forbidden keys keep capture armed; valid keys
/// rebind atomically (auto-swapping conflicts) and clear held combat inputs.
pub fn handle_capture_key(game: &mut Game, key: PhysicalKey) -> bool {
    let Some(idx) = game.settings_ui().get().capture_action else {
        return false;
    };
    if key == PhysicalKey::Escape {
        game.settings_ui().update(|s| s.capture_action = None);
        game.cues.push(audio::UI_MOVE);
        return true;
    }
    let action_idx = usize::from(idx);
    if action_idx >= settings::CombatAction::COUNT {
        game.settings_ui().update(|s| s.capture_action = None);
        return true;
    }
    let mut kb = game.save.read(|s| s.keybinds);
    if settings::rebind_action(&mut kb, action_idx, key) {
        game.save.update(|s| s.set_keybinds(kb));
        push_save_to_runtime(game);
        game.input.clear();
        game.settings_ui().update(|s| s.capture_action = None);
        game.cues.push(audio::UI_CONFIRM);
    } else {
        game.cues.push(audio::UI_MOVE);
    }
    true
}

/// Handles a key press while the overlay is up: `Esc` cancels capture or closes
/// Settings, and every other press is swallowed so `Enter` cannot start a run behind it.
pub fn settings_key(game: &GameHandle, key: &Key) -> bool {
    let st = game.settings_ui().get();
    if !st.open {
        return false;
    }
    if key.pressed && key.repeat != Some(true) && key.physical == Some(PhysicalKey::Escape) {
        if st.capture_action.is_some() {
            game.settings_ui().update(|s| s.capture_action = None);
            audio::queue_ui(game, audio::UI_MOVE);
        } else {
            game.close_settings();
        }
    }
    true
}

/// The whole overlay: a scrim that hides the page behind it and one 3-tab panel.
#[compose]
pub fn settings(game: model!(Game)) -> Entity {
    ui! {
        Column (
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
            settings_content (game.clone())
        }
    }
}

fn tiny_height() -> bool {
    safe_area::current().content_height() < 260
}

fn settings_row_h() -> i32 {
    let safe = safe_area::current();
    let h = safe.content_height();
    if h < 260 {
        return 20;
    }
    if !is_compact(Fixed::from_int(safe.content_width())) {
        return 34;
    }
    if h >= 480 {
        36
    } else if h >= 320 {
        28
    } else {
        22
    }
}

fn settings_ctrl_h() -> i32 {
    let safe = safe_area::current();
    let h = safe.content_height();
    if h < 260 {
        return 16;
    }
    if !is_compact(Fixed::from_int(safe.content_width())) {
        return 28;
    }
    if h >= 480 {
        30
    } else if h >= 320 {
        24
    } else {
        18
    }
}

fn vu_hit_h() -> i32 {
    let safe = safe_area::current();
    let h = safe.content_height();
    if h < 260 {
        18
    } else if h >= 320 || !is_compact(Fixed::from_int(safe.content_width())) {
        settings_ctrl_h().max(28)
    } else {
        22
    }
}

#[compose]
fn settings_content(game: model!(Game)) -> Entity {
    ui! {
        Column (
            style: ${ safe_area::inset_style() },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            padding: @width { if tiny_height() { Padding::px(4) } else { pad(width, 6, 24) } },
            container: true
        ) {
            Column (
                width: Dimension::FULL,
                max_width: Dimension::px(560),
                padding: @width { if tiny_height() { Padding::px(6) } else { pad(width, 10, 18) } },
                row_gap: @width { if tiny_height() { Dimension::px(2) } else { gap(width, 3, 5) } },
                column_gap: @width { gap(width, 3, 4) },
                align: AlignItems::Stretch
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: ColorToken::Primary,
                },
                SurfaceTrim {
                    accent_edge: Some(true),
                    ..Default::default()
                },
            ] {
                Row (style: PANEL_HEAD) {
                    Text (
                        style: TITLE,
                        font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                        height: @width {
                            pick(
                                width,
                                Dimension::px(line_box(theme::TEXT_BODY)),
                                Dimension::px(line_box(theme::TEXT_HEADLINE)),
                            )
                        },
                        text: ${ i18n::SETTINGS }
                    )
                    View (
                        height: ${ Dimension::px(settings_row_h()) },
                        padding: @width { if tiny_height() { Padding::hv_px(4, 0) } else { Padding::hv_px(10, 0) } },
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
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ i18n::BACK }
                        )
                    } on Tap {
                        audio::queue_ui(&game, audio::UI_MOVE);
                        game.close_settings();
                    }
                }
                settings_tab_bar (game.clone())
                rule ()
                // Tab 0: Audio & Display (6 rows)
                Column (
                    visible: ${ game.settings_ui().get().tab == 0 },
                    width: Dimension::FULL,
                    row_gap: @width { if tiny_height() { Dimension::px(2) } else { gap(width, 3, 5) } },
                    align: AlignItems::Stretch
                ) {
                    level_row (
                        game.clone(),
                        0,
                        ${ i18n::MUSIC },
                        ${ game.read(|g| g.save.music()) },
                        true
                    )
                    level_row (
                        game.clone(),
                        1,
                        ${ i18n::SFX },
                        ${ game.read(|g| g.save.sfx()) },
                        false
                    )
                    res_row (game.clone(), 2, ${ game.read(|g| g.save.render_res()) })
                    fps_row (game.clone(), 3, ${ game.read(|g| g.save.fps_cap()) })
                    lang_row (game.clone(), 4, ${ game.lang() })
                    fullscreen_row (game.clone(), 5, ${ game.is_fullscreen() })
                }
                // Tab 1: Combat & Clarity (6 rows)
                Column (
                    visible: ${ game.settings_ui().get().tab == 1 },
                    width: Dimension::FULL,
                    row_gap: @width { if tiny_height() { Dimension::px(2) } else { gap(width, 3, 5) } },
                    align: AlignItems::Stretch
                ) {
                    toggle_row (
                        game.clone(),
                        0,
                        ${ i18n::SCREEN_SHAKE },
                        ${ game.read(|g| g.save.shake()) },
                        0
                    )
                    toggle_row (
                        game.clone(),
                        1,
                        ${ i18n::DAMAGE_NUMBERS },
                        ${ game.read(|g| g.save.dmg_numbers()) },
                        1
                    )
                    toggle_row (
                        game.clone(),
                        2,
                        ${ i18n::TRANSFORM_CINE },
                        ${ game.read(|g| g.save.transform_cine()) },
                        2
                    )
                    friendly_vfx_row (
                        game.clone(),
                        3,
                        ${ game.read(|g| g.save.friendly_vfx_alpha()) }
                    )
                    toggle_row (
                        game.clone(),
                        4,
                        ${ i18n::ENEMY_BULLET_CONTRAST },
                        ${ game.read(|g| g.save.enemy_bullet_contrast()) },
                        3
                    )
                    toggle_row (
                        game.clone(),
                        5,
                        ${ i18n::HAPTICS },
                        ${ game.read(|g| g.save.haptics()) },
                        4
                    )
                }
                // Tab 2: Controls & Touch (Row 0 sub-toggle + pager, Rows 1..=4, Row 5 Reset)
                Column (
                    visible: ${ game.settings_ui().get().tab == 2 },
                    width: Dimension::FULL,
                    row_gap: @width { if tiny_height() { Dimension::px(2) } else { gap(width, 3, 5) } },
                    align: AlignItems::Stretch
                ) {
                    controls_sub_row (game.clone())
                    // Sub-mode A: Touch Layout (Rows 1..=5)
                    Column (
                        visible: ${ game.settings_ui().get().controls_sub == CONTROLS_SUB_TOUCH },
                        width: Dimension::FULL,
                        row_gap: @width { if tiny_height() { Dimension::px(2) } else { gap(width, 3, 5) } },
                        align: AlignItems::Stretch
                    ) {
                        toggle_row (
                            game.clone(),
                            1,
                            ${ i18n::TOUCH_LEFT_HANDED },
                            ${ game.read(|g| g.save.touch_left_handed()) },
                            5
                        )
                        touch_scale_row (
                            game.clone(),
                            2,
                            ${ game.read(|g| g.save.touch_scale()) }
                        )
                        touch_opacity_row (
                            game.clone(),
                            3,
                            ${ game.read(|g| g.save.touch_opacity()) }
                        )
                        stick_mode_row (
                            game.clone(),
                            4,
                            ${ game.read(|g| g.save.touch_fixed_stick()) }
                        )
                        reset_row (
                            game.clone(),
                            5,
                            ${ i18n::RESET_TOUCH_DEFAULTS },
                            Action::ResetTouch
                        )
                    }
                    // Sub-mode B: Keybinds (4 actions per page + dedicated Reset row)
                    Column (
                        visible: ${ game.settings_ui().get().controls_sub == CONTROLS_SUB_KEYS },
                        width: Dimension::FULL,
                        row_gap: @width { if tiny_height() { Dimension::px(2) } else { gap(width, 3, 5) } },
                        align: AlignItems::Stretch
                    ) {
                        keybind_slot_row (game.clone(), 1, 0)
                        keybind_slot_row (game.clone(), 2, 1)
                        keybind_slot_row (game.clone(), 3, 2)
                        keybind_slot_row (game.clone(), 4, 3)
                        reset_row (game.clone(), 5, ${ i18n::RESET_KEYBINDS }, Action::ResetKeys)
                    }
                }
                // Tab 3: Save Transfer (Export / Transfer Code / Import + Status)
                save_transfer_tab (game.clone())
            }
        }
    }
}

/// Top 4-tab Concept B machined switcher bar with Q/E / LB/RB visual hint on non-touch hosts.
#[compose]
fn settings_tab_bar(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            padding: Padding::px(2),
            gap: 3,
            align: AlignItems::Center
        ) [
            Surface {
                skin: Skin::Well,
                accent: ColorToken::Primary,
            },
        ] {
            View (
                visible: @width { !is_compact(width) && game.input_mode() != InputMode::Touch },
                shrink: 0
            ) {
                prompt_cap (game.clone(), PROMPT_TAB_PREV)
            }
            tab_chip (game.clone(), 0, ${ i18n::SETTINGS_TAB_AUDIO })
            tab_chip (game.clone(), 1, ${ i18n::SETTINGS_TAB_COMBAT })
            tab_chip (game.clone(), 2, ${ i18n::SETTINGS_TAB_CONTROLS })
            tab_chip (game.clone(), 3, ${ i18n::SETTINGS_TAB_SAVE })
            View (
                visible: @width { !is_compact(width) && game.input_mode() != InputMode::Touch },
                shrink: 0
            ) {
                prompt_cap (game.clone(), PROMPT_TAB_NEXT)
            }
        }
    }
}

const TAB_LABEL: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

#[compose]
fn tab_chip(game: model!(Game), tab: u8, label: prop!(Phrase)) -> Entity {
    ui! {
        SurfaceTrim (
            accent_edge: ${ Some(game.settings_ui().get().tab == tab) },
            accent_band: ${ Some(game.settings_ui().get().tab == tab) },
            grow: 1,
            min_width: 0,
            height: ${ Dimension::px(if tiny_height() { 20 } else { settings_ctrl_h() }) },
            padding: (Dimension::px(4), Dimension::px(0)),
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
                style: TAB_LABEL,
                width: Dimension::FULL,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if game.settings_ui().get().tab == tab {
                        theme::COIN
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ label }
            )
        } on Tap { apply_action(&game, Action::SelectTab(tab)); }
    }
}

/// Tab 2 Row 0: stable `[ Touch Layout | Keybinds ]` toggle on the left +
/// clickable `[ < 1/4 > ]` page switcher on the right while in Keybinds mode.
#[compose]
fn controls_sub_row(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, 0) },
            gap: theme::GAP_XS,
            align: AlignItems::Center,
            justify: JustifyContent::SpaceBetween
        ) {
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                chip (
                    game.clone(),
                    ${ Action::SelectControlsSub(CONTROLS_SUB_TOUCH) },
                    ${ i18n::SUB_TOUCH_LAYOUT },
                    ${ game.settings_ui().get().controls_sub == CONTROLS_SUB_TOUCH }
                )
                chip (
                    game.clone(),
                    ${ Action::SelectControlsSub(CONTROLS_SUB_KEYS) },
                    ${ i18n::SUB_KEYBINDS },
                    ${ game.settings_ui().get().controls_sub == CONTROLS_SUB_KEYS }
                )
            }
            Row (
                visible: ${ game.settings_ui().get().controls_sub == CONTROLS_SUB_KEYS },
                padding: Padding::px(2),
                gap: 2,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Secondary,
                },
            ] {
                chip (
                    game.clone(),
                    ${ Action::StepKeyPage(-1) },
                    ${ Phrase::new("<", "<") },
                    false
                )
                Text (
                    style: CAPTION,
                    width: Dimension::px(30),
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${ format_args!("{}/{}", game.settings_ui().get().keybind_page + 1, KEYBIND_PAGES) },
                    capacity: 8
                )
                chip (
                    game.clone(),
                    ${ Action::StepKeyPage(1) },
                    ${ Phrase::new(">", ">") },
                    false
                )
            }
        }
    }
}

#[compose]
fn keybind_slot_row(game: model!(Game), row: u8, offset: u8) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (
                ${
                    let idx = usize::from(game.settings_ui().get().keybind_page * 4 + offset)
                        .min(COMBAT_ACTION_LABELS.len() - 1);
                    COMBAT_ACTION_LABELS[idx].0
                }
            )
            Surface (
                skin: ${
                    let st = game.settings_ui().get();
                    let idx = (st.keybind_page * 4 + offset).min(15);
                    if st.capture_action == Some(idx) { Skin::Primary } else { Skin::Key }
                },
                accent: ColorToken::Primary,
                height: ${ Dimension::px(settings_ctrl_h()) },
                min_width: Dimension::px(64),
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
                        let st = game.settings_ui().get();
                        let idx = (st.keybind_page * 4 + offset).min(15);
                        if st.capture_action == Some(idx) {
                            ColorToken::OnPrimary
                        } else {
                            ColorToken::OnSurface
                        }
                    },
                    text: ${
                        let st = game.settings_ui().get();
                        let idx = usize::from(st.keybind_page * 4 + offset)
                            .min(COMBAT_ACTION_LABELS.len() - 1);
                        if st.capture_action == Some(idx as u8) {
                            i18n::KEYBIND_PRESS_KEY.get().to_string()
                        } else {
                            let kb = game.read(|g| g.save.clone()).keybinds();
                            settings::CombatAction::from_index(idx)
                                .map(|a| settings::action_key_label(&kb, a))
                                .unwrap_or(COMBAT_ACTION_LABELS[idx].1)
                                .to_string()
                        }
                    },
                    capacity: 24
                )
            } on Tap {
                let idx = (game.settings_ui().get().keybind_page * 4 + offset).min(15);
                apply_action(&game, Action::CaptureKey(idx));
            }
        }
    }
}

#[compose]
fn reset_row(game: model!(Game), row: u8, label: prop!(Phrase), action: Action) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            align: AlignItems::Center,
            justify: JustifyContent::FlexEnd
        ) {
            SurfaceTrim (
                accent_edge: Some(true),
                accent_band: ${ Some(game.settings_ui().get().confirm_reset) },
                height: ${ Dimension::px(settings_ctrl_h()) },
                padding: (Dimension::px(10), Dimension::px(0)),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Secondary,
                    accent: ColorToken::Error,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if game.settings_ui().get().confirm_reset {
                            ColorToken::OnSurface
                        } else {
                            ColorToken::Error
                        }
                    },
                    text: ${
                        if game.settings_ui().get().confirm_reset {
                            i18n::CONFIRM_RESET
                        } else {
                            label.get()
                        }
                    }
                )
            } on Tap { apply_action(&game, action); }
        }
    }
}

/// Marker identifying the Settings `Save` transfer code `TextInput`.
#[component]
pub struct SaveCodeInputField;

#[event]
fn on_save_export_tap(
    _ev: event!(Tap),
    fields: query!(SaveCodeInputField, mut TextEditing),
    game: model!(Game),
) {
    let code = game.export_save_code();
    for (_, mut ed) in fields {
        let _ = ed.set_text(&code);
    }
    set_save_transfer_status(game, SaveTransferStatus::Exported);
    audio::queue_ui(game, audio::UI_CONFIRM);
}

#[event]
fn on_save_import_tap(
    _ev: event!(Tap),
    fields: query!(SaveCodeInputField, TextEditing),
    game: model!(Game),
    commands: commands!(),
) {
    let raw = fields
        .into_iter()
        .next()
        .map(|(_, ed)| ed.read(|s| s.to_string()))
        .unwrap_or_default();
    match game.import_save_code(&raw) {
        Ok(()) => {
            set_save_transfer_status(game, SaveTransferStatus::Imported);
            audio::queue_ui(game, audio::UI_CONFIRM);
        }
        Err(err) => {
            set_save_transfer_status(game, SaveTransferStatus::Err(err));
            audio::queue_ui(game, audio::UI_MOVE);
        }
    }
    commands.blur();
}

#[event]
fn on_save_code_submit(
    node: entity!(),
    _ev: event!(mirui::ui::widgets::text_editing::Submitted),
    editors: query!(TextEditing),
    game: model!(Game),
    commands: commands!(),
) {
    let Some(ed) = editors.get(node) else {
        return;
    };
    let raw = ed.read(|s| s.to_string());
    match game.import_save_code(&raw) {
        Ok(()) => {
            set_save_transfer_status(game, SaveTransferStatus::Imported);
            audio::queue_ui(game, audio::UI_CONFIRM);
        }
        Err(err) => {
            set_save_transfer_status(game, SaveTransferStatus::Err(err));
            audio::queue_ui(game, audio::UI_MOVE);
        }
    }
    commands.blur();
}

fn save_status_phrase(status: SaveTransferStatus) -> Phrase {
    match status {
        SaveTransferStatus::Idle => i18n::SAVE_IDLE_HINT,
        SaveTransferStatus::Exported => i18n::SAVE_EXPORTED_OK,
        SaveTransferStatus::Imported => i18n::SAVE_IMPORTED_OK,
        SaveTransferStatus::Err(SaveImportError::InvalidFormat) => i18n::SAVE_ERR_FORMAT,
        SaveTransferStatus::Err(SaveImportError::BadChecksum) => i18n::SAVE_ERR_CHECKSUM,
        SaveTransferStatus::Err(SaveImportError::UnsupportedVersion) => i18n::SAVE_ERR_VERSION,
        SaveTransferStatus::Err(SaveImportError::DecodeFailed) => i18n::SAVE_ERR_DECODE,
    }
}

fn save_status_accent(status: SaveTransferStatus) -> Color {
    match status {
        SaveTransferStatus::Idle => Color::rgb(96, 114, 152),
        SaveTransferStatus::Exported | SaveTransferStatus::Imported => Color::rgb(74, 222, 128),
        SaveTransferStatus::Err(_) => Color::rgb(244, 71, 71),
    }
}

/// Tab 3: Portable Save Export / Import with live validation status feedback.
#[compose]
fn save_transfer_tab(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.settings_ui().get().tab == 3 },
            width: Dimension::FULL,
            row_gap: @width { if tiny_height() { Dimension::px(2) } else { gap(width, 4, 6) } },
            align: AlignItems::Stretch
        ) {
            Row (
                width: Dimension::FULL,
                height: ${ Dimension::px(settings_row_h().max(24)) },
                padding: (Dimension::px(6), Dimension::px(0)),
                border_radius: Fixed::from_int(theme::RADIUS_CHIP),
                bg_color: ${ row_focus_bg(&game, 0) },
                gap: theme::GAP_SM,
                align: AlignItems::Center
            ) {
                row_label (${ i18n::SAVE_EXPORT })
                View (
                    height: ${ Dimension::px(settings_ctrl_h().max(22)) },
                    padding: Padding::hv_px(12, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Primary,
                        accent: ColorToken::Primary,
                    },
                    InteractionFeedback,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnPrimary,
                        text: ${ i18n::SAVE_EXPORT_BTN }
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap(on_save_export_tap::callback(game.clone()))
            }
            Row (
                width: Dimension::FULL,
                height: ${ Dimension::px(settings_row_h().max(24)) },
                padding: (Dimension::px(6), Dimension::px(0)),
                border_radius: Fixed::from_int(theme::RADIUS_CHIP),
                bg_color: ${ row_focus_bg(&game, 1) },
                gap: theme::GAP_XS,
                align: AlignItems::Center
            ) {
                Text (
                    style: CAPTION_START,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::SAVE_CODE_LABEL }
                )
                TextInput (
                    capacity: 8192,
                    preedit_capacity: 64,
                    grow: 1,
                    min_width: 0,
                    height: ${ Dimension::px(settings_ctrl_h().max(22)) },
                    font_size: theme::TEXT_CAPTION,
                    bg_color: ColorToken::SurfaceVariant,
                    border_width: 1,
                    border_color: ${
                        if matches!(save_transfer_status(& game), SaveTransferStatus::Err(_)) {
                            ColorToken::Error
                        } else {
                            ColorToken::Outline
                        }
                    },
                    border_radius: 0
                ) [
                    SaveCodeInputField,
                    Placeholder::new("P0N1-..."),
                ] on TextEditing::Submitted(on_save_code_submit::callback(game.clone()))
                View (
                    height: ${ Dimension::px(settings_ctrl_h().max(22)) },
                    padding: Padding::hv_px(10, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Secondary,
                        accent: ColorToken::Primary,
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
                        text: ${ i18n::SAVE_IMPORT_BTN }
                    ) [
                        IgnoreHitTest,
                    ]
                } on Tap(on_save_import_tap::callback(game.clone()))
            }
            SurfaceTrim (
                left_pillar: Some(true),
                accent_edge: Some(true),
                accent_color: ${ Some(save_status_accent(save_transfer_status(&game))) },
                width: Dimension::FULL,
                min_height: ${ Dimension::px(settings_row_h()) },
                padding: Padding::hv_px(10, 4),
                align: AlignItems::Center,
                justify: JustifyContent::FlexStart
            ) [
                Surface {
                    skin: Skin::Badge,
                    accent: ColorToken::Primary,
                },
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION_START,
                    width: Dimension::FULL,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        match save_transfer_status(&game) {
                            SaveTransferStatus::Idle => ColorToken::OnSurfaceVariant,
                            SaveTransferStatus::Exported | SaveTransferStatus::Imported => {
                                ColorToken::Success
                            }
                            SaveTransferStatus::Err(_) => ColorToken::Error,
                        }
                    },
                    text: ${ save_status_phrase(save_transfer_status(&game)) }
                )
            }
        }
    }
}

/// Row background tint when focused by keyboard or gamepad navigation.
fn row_focus_bg(game: &GameHandle, row: u8) -> Color {
    if game.focus_index() == row && game.input_mode() != crate::input::InputMode::Touch {
        Color::rgba(246, 186, 66, 28)
    } else {
        Color::rgba(0, 0, 0, 0)
    }
}

/// A hairline between groups. The compact panel has no room for it.
#[compose]
fn rule() -> Entity {
    ui! {
        View (
            width: Dimension::FULL,
            height: Dimension::px(1),
            bg_color: theme::EDGE_SOFT,
            visible: @width { !is_compact(width) }
        ) [
            IgnoreHitTest,
        ]
    }
}

/// The title's settings shortcut: a quiet plate with the adaptive prompt that opens it.
#[compose]
pub fn settings_entry(game: model!(Game)) -> Entity {
    ui! {
        View (
            height: Dimension::px(28),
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
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.focus_index() == 3 && game.input_mode() != InputMode::Touch }
            ) [
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Primary,
                    period_ms: 1800,
                },
                IgnoreHitTest,
            ]
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ i18n::SETTINGS }
            )
            prompt_cap (game.clone(), PROMPT_SETTINGS)
        } on Tap {
            audio::queue_ui(&game, audio::UI_MOVE);
            game.open_settings();
        }
    }
}

/// One mix level: a label, a step down, ten segments that light up to the
/// level and set it when tapped, the value, and a step up.
#[compose]
fn level_row(
    game: model!(Game),
    row: u8,
    label: prop!(Phrase),
    value: prop!(u8),
    music: prop!(bool),
) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_XS,
            align: AlignItems::Center
        ) {
            row_label (${ label })
            step (game.clone(), ${ level_action(music.get(), value.get(), false) }, false)
            Row (
                padding: Padding::hv_px(2, 0),
                gap: Dimension::px(0),
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                walk ${ 0..10u8 } with index by index {
                    segment (
                        game.clone(),
                        ${ level_set(music.get(), (index + 1) * 10) },
                        ${ index < value.get() / 10 }
                    )
                }
            }
            Text (
                style: STAT_VALUE,
                font_size: theme::TEXT_CAPTION,
                width: Dimension::px(28),
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text: ${ format_args!("{}", value.get()) },
                capacity: 8
            )
            step (game.clone(), ${ level_action(music.get(), value.get(), true) }, true)
        }
    }
}

/// A row's label: left aligned, taking the space the control leaves.
#[compose]
fn row_label(label: prop!(Phrase)) -> Entity {
    ui! {
        Text (
            style: ROW_LABEL,
            font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
            height: @width {
                pick(
                    width,
                    Dimension::px(line_box(theme::TEXT_CAPTION)),
                    Dimension::px(line_box(theme::TEXT_BODY)),
                )
            },
            text: ${ label }
        ) [
            IgnoreHitTest,
        ]
    }
}

/// One step of a mix level: a small key cap.
#[compose]
fn step(game: model!(Game), action: prop!(Action), up: prop!(bool)) -> Entity {
    ui! {
        View (
            width: ${
                let safe = safe_area::current();
                let compact_w = is_compact(Fixed::from_int(safe.content_width()));
                Dimension::px(if !compact_w || safe.content_height() >= 320 { 28 } else { 20 })
            },
            height: ${ Dimension::px(settings_ctrl_h()) },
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
                text: ${ if up.get() { "+" } else { "-" } }
            )
        } on Tap { apply_action(&game, action.get()); }
    }
}

/// One tenth of a mix level: generous touch/click hit target (`>= 28px` tall on
/// normal viewports, zero dead gaps between segments) wrapping a crisp LED VU block.
#[compose]
fn segment(game: model!(Game), action: prop!(Action), lit: prop!(bool)) -> Entity {
    ui! {
        View (
            width: @width { pick(width, Dimension::px(13), Dimension::px(17)) },
            height: ${ Dimension::px(vu_hit_h()) },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            InteractionFeedback,
        ] {
            View (
                width: @width { pick(width, Dimension::px(10), Dimension::px(14)) },
                height: ${ Dimension::px(if tiny_height() { 10 } else { 16 }) },
                bg_color: ${ if lit.get() { ColorToken::Primary } else { theme::TRACK } }
            ) [
                IgnoreHitTest,
            ] {
                View (
                    visible: ${ lit.get() },
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::px(2),
                    bg_color: theme::COIN
                ) [
                    IgnoreHitTest,
                ]
            }
        } on Tap { apply_action(&game, action.get()); }
    }
}

/// The level a step lands on, ten at a time and never past the ends.
fn level_action(music: bool, value: u8, up: bool) -> Action {
    let next = if up {
        value.saturating_add(10).min(100)
    } else {
        value.saturating_sub(10)
    };
    level_set(music, next)
}

/// The level a tapped segment sets.
fn level_set(music: bool, value: u8) -> Action {
    let value = value.min(100);
    if music {
        Action::Music(value)
    } else {
        Action::Sfx(value)
    }
}

/// An on/off row; `kind` picks which switch it drives.
#[compose]
fn toggle_row(
    game: model!(Game),
    row: u8,
    label: prop!(Phrase),
    on: prop!(bool),
    kind: prop!(u8),
) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ label })
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                chip (
                    game.clone(),
                    ${ toggle_action(kind.get(), true) },
                    ${ i18n::ON },
                    ${ on.get() }
                )
                chip (
                    game.clone(),
                    ${ toggle_action(kind.get(), false) },
                    ${ i18n::OFF },
                    ${ !on.get() }
                )
            }
        }
    }
}

fn toggle_action(kind: u8, on: bool) -> Action {
    match kind {
        0 => Action::Shake(on),
        1 => Action::Numbers(on),
        2 => Action::TransformCine(on),
        3 => Action::EnemyContrast(on),
        4 => Action::Haptics(on),
        _ => Action::TouchLeftHanded(on),
    }
}

/// Friendly VFX opacity selector (`100% / 75% / 50% / 25%`).
#[compose]
fn friendly_vfx_row(game: model!(Game), row: u8, pct: prop!(u8)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ i18n::FRIENDLY_VFX_ALPHA })
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                walk ${ settings::FRIENDLY_VFX_ALPHAS.iter().enumerate() } with entry by entry.0 {
                    chip (
                        game.clone(),
                        ${ Action::FriendlyVfx(*entry.1) },
                        ${ pct_label(*entry.1) },
                        ${ pct.get() == *entry.1 }
                    )
                }
            }
        }
    }
}

#[compose]
fn touch_scale_row(game: model!(Game), row: u8, pct: prop!(u8)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ i18n::TOUCH_SCALE })
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                walk ${ settings::TOUCH_SCALES.iter().enumerate() } with entry by entry.0 {
                    chip (
                        game.clone(),
                        ${ Action::TouchScale(*entry.1) },
                        ${ pct_label(*entry.1) },
                        ${ pct.get() == *entry.1 }
                    )
                }
            }
        }
    }
}

#[compose]
fn touch_opacity_row(game: model!(Game), row: u8, pct: prop!(u8)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ i18n::TOUCH_OPACITY })
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                walk ${ settings::TOUCH_OPACITIES.iter().enumerate() } with entry by entry.0 {
                    chip (
                        game.clone(),
                        ${ Action::TouchOpacity(*entry.1) },
                        ${ pct_label(*entry.1) },
                        ${ pct.get() == *entry.1 }
                    )
                }
            }
        }
    }
}

#[compose]
fn stick_mode_row(game: model!(Game), row: u8, fixed: prop!(bool)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ i18n::TOUCH_STICK_MODE })
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                chip (
                    game.clone(),
                    ${ Action::TouchFixedStick(false) },
                    ${ i18n::STICK_FLOATING },
                    ${ !fixed.get() }
                )
                chip (
                    game.clone(),
                    ${ Action::TouchFixedStick(true) },
                    ${ i18n::STICK_FIXED },
                    ${ fixed.get() }
                )
            }
        }
    }
}

fn pct_label(pct: u8) -> Phrase {
    let text = match pct {
        25 => "25%",
        40 => "40%",
        50 => "50%",
        70 => "70%",
        75 => "75%",
        80 => "80%",
        120 => "120%",
        _ => "100%",
    };
    Phrase::new(text, text)
}

/// Touch hosts pace automatic mode according to measured frame cost.
#[compose]
fn fps_row(game: model!(Game), row: u8, cap: prop!(u8)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ i18n::FPS_CAP })
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                walk ${ settings::FPS_CAPS.iter().enumerate() } with entry by entry.0 {
                    chip (
                        game.clone(),
                        ${ Action::Fps(*entry.1) },
                        ${ fps_label(*entry.1) },
                        ${ cap.get() == *entry.1 }
                    )
                }
            }
        }
    }
}

fn fps_label(cap: u8) -> Phrase {
    match cap {
        0 if crate::is_mobile_host() => i18n::AUTO,
        0 => i18n::OFF,
        30 => Phrase::new("30", "30"),
        60 => Phrase::new("60", "60"),
        _ => Phrase::new("120", "120"),
    }
}

/// Changing the render target leaves the layout and hit regions in place.
#[compose]
fn res_row(game: model!(Game), row: u8, index: prop!(u8)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            min_height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(2)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ i18n::RENDER_RES })
            Row (padding: Padding::px(2), gap: 2, wrap: FlexWrap::Wrap, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                walk ${ res_offered(index.get()).iter().enumerate() } with entry by entry.0 {
                    chip (
                        game.clone(),
                        ${ Action::Res(*entry.1) },
                        ${ res_label(*entry.1) },
                        ${ index.get() == *entry.1 }
                    )
                }
            }
        }
    }
}

/// Keep the old relative option visible while it is selected.
fn res_offered(index: u8) -> &'static [u8] {
    match index {
        4 => &[0, 1, 2, 3, 4],
        5 => &[0, 1, 2, 3, 5],
        _ => &[0, 1, 2, 3],
    }
}

fn res_label(index: u8) -> Phrase {
    let text = match settings::RENDER_CHOICES[usize::from(index)] {
        settings::RenderChoice::Window => return i18n::AUTO,
        settings::RenderChoice::Scale(75) => "75%",
        settings::RenderChoice::Scale(50) => "50%",
        settings::RenderChoice::Scale(_) => "100%",
        settings::RenderChoice::Height(720) => "720p",
        settings::RenderChoice::Height(540) => "540p",
        settings::RenderChoice::Height(_) => "360p",
    };
    Phrase::new(text, text)
}

/// The language, the same switch the title and the pause panel carry.
#[compose]
fn lang_row(game: model!(Game), row: u8, lang: prop!(Lang)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ i18n::LANGUAGE })
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                chip (
                    game.clone(),
                    ${ Action::Lang(Lang::Zh) },
                    ${ i18n::LANG_ZH },
                    ${ lang.get() == Lang::Zh }
                )
                chip (
                    game.clone(),
                    ${ Action::Lang(Lang::En) },
                    ${ i18n::LANG_EN },
                    ${ lang.get() == Lang::En }
                )
            }
        }
    }
}

/// Display mode row (Windowed / Fullscreen) wired directly to `Game::toggle_fullscreen`.
#[compose]
fn fullscreen_row(game: model!(Game), row: u8, fullscreen: prop!(bool)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            height: ${ Dimension::px(settings_row_h()) },
            padding: (Dimension::px(6), Dimension::px(0)),
            border_radius: Fixed::from_int(theme::RADIUS_CHIP),
            bg_color: ${ row_focus_bg(&game, row) },
            gap: theme::GAP_SM,
            align: AlignItems::Center
        ) {
            row_label (${ i18n::FULLSCREEN })
            Row (padding: Padding::px(2), gap: 2, align: AlignItems::Center) [
                Surface {
                    skin: Skin::Well,
                    accent: ColorToken::Primary,
                },
            ] {
                chip (
                    game.clone(),
                    ${ Action::Fullscreen(false) },
                    ${ i18n::FULLSCREEN_OFF },
                    ${ !fullscreen.get() }
                )
                chip (
                    game.clone(),
                    ${ Action::Fullscreen(true) },
                    ${ i18n::FULLSCREEN_ON },
                    ${ fullscreen.get() }
                )
            }
        }
    }
}

/// One option inside a segmented control: a key cap the selection lights up
/// under its label.
#[compose]
fn chip(
    game: model!(Game),
    action: prop!(Action),
    label: prop!(Phrase),
    selected: prop!(bool),
) -> Entity {
    ui! {
        Surface (
            skin: ${ if selected.get() { Skin::Primary } else { Skin::Key } },
            accent: ColorToken::Primary,
            height: ${ Dimension::px(settings_ctrl_h()) },
            min_width: Dimension::px(30),
            padding: (Dimension::px(6), Dimension::px(0)),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            InteractionFeedback,
        ] {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${ if selected.get() { ColorToken::OnPrimary } else { ColorToken::OnSurfaceVariant } },
                text: ${ label }
            )
        } on Tap { apply_action(&game, action.get()); }
    }
}
