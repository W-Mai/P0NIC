//! Application state. The UI observes the `#[observe]` fields; every mutation
//! goes through a `#[model] impl Game` method so snapshot comparison publishes
//! changes. The simulation is a non-observed field driven only inside `tick`.

use mirui::core::i18n::Locale;
use mirui::core::model::{ModelHandle, ModelList};
use mirui::core::reactive::Signal;
use mirui::core::time::clock_now_ns;
use mirui::input::event::input::PhysicalKey;
use mirui::prelude::*;
use mirui::types::Fixed64;
use mirui_sprite_stack::StackStage;

use crate::audio::CueId;
use crate::data::{CharacterId, EnemyId, ItemId, STAT_COUNT, WeaponId};
use crate::i18n::Lang;
use crate::input::{self, InputState};
use crate::save::SaveHandle;
use crate::sim::{MetaState, OfferKind, Phase, RunConfig, RunSummary, Sim, UpgradeKind};
use crate::view::Fx;
use crate::view::arena::camera::Threat;

const RUN_SEED: u64 = 0x504F_5441_544F_4252;
const MAX_ITEMS: usize = 64;
/// Fixed number of sprite-stack stage members the arena may show at once.
pub const STAGE_CAPACITY: usize = 192;

/// Cards per row in the character-select grid. The arrow keys move by one row
/// at a time, so the model and the screen share this.
pub const CHAR_SELECT_PER_ROW: usize = 6;

/// Longest step one frame may advance the simulation, in milliseconds.
const MAX_STEP_MS: u64 = 33;
/// How often a menu screen repaints. `revision` invalidates every watching
/// view, so bumping it costs a full-screen repaint; menus only drift, so they
/// take it at 20 Hz and the frames in between are free.
const MENU_TICK_MS: u64 = 50;
/// Camera turn rate in degrees per second while Q / E is held.
const TURN_RATE: i32 = 140;

/// Presentation boundary: the arena view converts simulation numbers to mirui's
/// `Fixed` here. The simulation already speaks `Fixed`, so this is an identity
/// for sim values and stays generic for the `f32` a caller may still hold.
pub fn fixed<T: Into<Fixed>>(value: T) -> Fixed {
    value.into()
}

/// Sound cues raised by one tick, drained by the step system.
#[derive(Clone, Copy, Debug, Default)]
pub struct CueQueue {
    slots: [Option<CueId>; CUE_SLOTS],
    len: usize,
}

pub const CUE_SLOTS: usize = 8;

impl CueQueue {
    pub fn push(&mut self, cue: CueId) {
        if self.len < CUE_SLOTS {
            self.slots[self.len] = Some(cue);
            self.len += 1;
        }
    }

    pub fn take(&mut self) -> [Option<CueId>; CUE_SLOTS] {
        let out = self.slots;
        self.slots = [None; CUE_SLOTS];
        self.len = 0;
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    CharSelect,
    WeaponSelect,
    Arena,
    Results,
}

/// Who drives the potato. `Move` lets the built-in bot steer while menus stay
/// under player control; `All` also lets it pick upgrades, shop and start waves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Autoplay {
    Off,
    Move,
    All,
}

/// Plain read-only HUD mirror of the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudView {
    pub hp: i32,
    pub max_hp: i32,
    pub level: u32,
    pub xp: i32,
    pub xp_next: i32,
    pub materials: i32,
    pub wave: u32,
    pub time_left_tenths: i32,
    pub phase: Phase,
    pub boss_hp_pct: i32,
    pub boss_name: Option<EnemyId>,
    pub enemy_count: u32,
    pub kills: u32,
}

impl Default for HudView {
    fn default() -> Self {
        Self {
            hp: 0,
            max_hp: 0,
            level: 0,
            xp: 0,
            xp_next: 0,
            materials: 0,
            wave: 0,
            time_left_tenths: 0,
            phase: Phase::Arena,
            boss_hp_pct: 0,
            boss_name: None,
            enemy_count: 0,
            kills: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChoiceView {
    pub kind: UpgradeKind,
    pub tier: u8,
    pub delta: i32,
}

impl Default for ChoiceView {
    fn default() -> Self {
        Self {
            kind: UpgradeKind::Stat(crate::data::Stat::MaxHp),
            tier: 0,
            delta: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OfferView {
    pub kind: OfferKind,
    pub price: i32,
    pub locked: bool,
    pub sold: bool,
}

impl Default for OfferView {
    fn default() -> Self {
        Self {
            kind: OfferKind::Item(ItemId::LifeStone, 1),
            price: 0,
            locked: false,
            sold: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponView {
    pub def: WeaponId,
    pub tier: u8,
    pub cooldown_pct: i32,
}

impl Default for WeaponView {
    fn default() -> Self {
        Self {
            def: WeaponId::ShortClub,
            tier: 0,
            cooldown_pct: 0,
        }
    }
}

/// Item mirror. A `#[model]` so it can live in the owned `ModelList`.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemView {
    #[observe]
    pub def: ItemId,
    #[observe]
    pub tier: u8,
}

#[model]
impl ItemView {}

#[model]
pub struct Game {
    #[observe]
    pub screen: Screen,
    #[observe]
    pub lang: Lang,
    #[observe]
    pub paused: bool,
    #[observe]
    pub stats_panel: bool,
    #[observe]
    pub frame: u32,
    /// Wall clock of the last tick: the time source every animated view reads.
    #[observe]
    pub clock_ms: u64,
    /// Language-switch thumb, eased toward the selected segment each tick.
    #[observe]
    pub lang_thumb: Fixed,
    /// When the logo was last kicked, for its hop.
    #[observe]
    pub logo_kick_ms: u64,
    /// When the current screen, and the arena phase under it, was entered:
    /// entrance animations count from here.
    #[observe]
    pub screen_ms: u64,
    #[observe]
    pub phase_ms: u64,
    /// When the shop was last rerolled: its offers deal in again from here.
    #[observe]
    pub reroll_ms: u64,
    last_screen: Option<Screen>,
    last_phase: Option<Phase>,
    #[observe]
    pub revision: u64,
    #[observe]
    pub selected_character: CharacterId,
    #[observe]
    pub selected_weapon: WeaponId,
    #[observe]
    pub danger: u8,
    /// RNG seed the next run starts from. Fixed by default so a replay is
    /// reproducible; tests set it to play other seeds.
    pub run_seed: u64,
    #[observe]
    pub hud: HudView,
    #[observe]
    pub choices: [ChoiceView; 4],
    #[observe]
    pub offers: [OfferView; 4],
    #[observe]
    pub weapons: [WeaponView; 6],
    #[observe]
    pub weapon_count: u32,
    pub items: model!(owned ModelList<ItemView>),
    #[observe]
    pub stats: [i32; STAT_COUNT],
    #[observe]
    pub reroll_cost: i32,
    #[observe]
    pub summary: Option<RunSummary>,
    #[observe]
    pub autoplay: Autoplay,
    pub sim: Sim,
    pub input: InputState,
    pub fx: Fx,
    pub cues: CueQueue,
    /// Persistent records and settings.
    pub save: SaveHandle,
    /// Shared with the installed `I18n` resource; `set_lang` flips it.
    pub locale: Signal<Locale>,
    /// Voxel stage for the arena `StackViewport` (empty in the shell).
    pub stage: model!(owned StackStage),
    last_ms: u64,
    /// Sub-step remainder of the frame delta. `ms / 1000` is below one Q24.8
    /// step at high refresh rates, so carrying the remainder keeps game speed
    /// independent of the frame rate.
    dt_frac: Fixed64,
}

impl Game {
    pub fn new(locale: Signal<Locale>, save: SaveHandle) -> Self {
        let lang = Lang::from_locale(locale.get_untracked());
        let selected_character = CharacterId::ALL[0];
        let selected_weapon = selected_character.def().start_weapons[0];
        let mut sim = Sim::new(RunConfig {
            character: selected_character,
            weapon: selected_weapon,
            danger: 0,
            seed: RUN_SEED,
        });
        // The collection screens read the live meta on the title screen, so the
        // save's snapshot has to be in place before the first paint — starting
        // a run is not what loads it.
        if let Some(meta) = save.read(|s| MetaState::decode(&s.meta_bytes)) {
            sim.set_meta(meta);
        }
        let mut game = Self {
            screen: Screen::Title,
            lang,
            paused: false,
            stats_panel: false,
            frame: 0,
            clock_ms: 0,
            lang_thumb: Fixed::ZERO,
            logo_kick_ms: 0,
            screen_ms: 0,
            phase_ms: 0,
            reroll_ms: 0,
            last_screen: None,
            last_phase: None,
            revision: 1,
            selected_character,
            selected_weapon,
            danger: 0,
            run_seed: RUN_SEED,
            hud: HudView::default(),
            choices: [ChoiceView::default(); 4],
            offers: [OfferView::default(); 4],
            weapons: [WeaponView::default(); 6],
            weapon_count: 0,
            items: ModelList::bounded(MAX_ITEMS).into(),
            stats: sim.stats.values,
            reroll_cost: sim.reroll_cost(),
            summary: None,
            autoplay: Autoplay::Off,
            sim,
            input: InputState::default(),
            fx: Fx::new(),
            cues: CueQueue::default(),
            save,
            locale,
            stage: StackStage::bounded(STAGE_CAPACITY).into(),
            last_ms: 0,
            dt_frac: Fixed64::ZERO,
        };
        game.sync_hud();
        game.sync_menus();
        game
    }
}

#[model]
impl Game {
    /// Per-frame advance. `dt` is derived from the millisecond clock and clamped
    /// to 1/30 s. The simulation only steps while fighting in the arena.
    pub fn tick(&mut self, now_ms: u64) {
        let menu_tick = now_ms / MENU_TICK_MS != self.last_ms / MENU_TICK_MS;
        let elapsed_ms = now_ms.saturating_sub(self.last_ms).min(MAX_STEP_MS) as u32;
        let delta = Fixed64::from_int(elapsed_ms as i64) / Fixed64::from_int(1000) + self.dt_frac;
        let dt = delta.to_fixed();
        self.dt_frac = delta - Fixed64::from_fixed(dt);
        self.last_ms = now_ms;
        self.clock_ms = now_ms;
        let screen_changed = self.last_screen != Some(self.screen);
        if screen_changed {
            self.last_screen = Some(self.screen);
            self.screen_ms = now_ms;
        }
        if self.last_phase != Some(self.hud.phase) {
            self.last_phase = Some(self.hud.phase);
            self.phase_ms = now_ms;
        }
        let goal = if self.lang == Lang::En {
            Fixed::ONE
        } else {
            Fixed::ZERO
        };
        let slide = Fixed::from_ratio(elapsed_ms as i32, 140);
        self.lang_thumb = if self.lang_thumb < goal {
            (self.lang_thumb + slide).min(goal)
        } else {
            (self.lang_thumb - slide).max(goal)
        };
        self.frame = self.frame.wrapping_add(1);
        // `revision` is what invalidates every watching view, so bumping it
        // repaints the whole screen. The fight moves every frame and needs
        // that; a menu only drifts — embers, sway, breathing, the logo wave —
        // so it repaints on a coarse grid instead and the frames in between
        // cost nothing at all.
        if self.screen == Screen::Arena || menu_tick || screen_changed {
            self.revision = self.revision.wrapping_add(1);
        }
        self.fx.tick(elapsed_ms);
        if self.screen == Screen::Arena {
            let turn = self.input.turn_input();
            if turn != 0 {
                self.fx
                    .rig
                    .turn(Fixed::from_int(i32::from(turn)) * Fixed::from_int(TURN_RATE) * dt);
            }
        }
        if self.screen == Screen::Arena
            && !self.paused
            && self.input.focused
            && !self.input.suspended
        {
            if self.sim.phase == Phase::Arena {
                let move_input = match self.autoplay {
                    Autoplay::Off => self.input.move_input(),
                    Autoplay::Move | Autoplay::All => crate::sim::bot_move(&self.sim),
                };
                // Third person steers relative to the camera heading, as a 3D
                // game would; the top-down view keeps its screen axes.
                let move_input = if self.fx.rig.third_person {
                    Self::camera_relative(move_input, self.fx.rig.yaw())
                } else {
                    move_input
                };
                self.sim.step(dt, move_input);
            } else if self.autoplay == Autoplay::All {
                crate::sim::bot_menu(&mut self.sim);
            }
            // Left alone, the camera turns toward wherever the fight is.
            let threat = self.threat();
            self.fx.rig.drift(elapsed_ms, threat);
            for event in self.sim.drain_events() {
                if let Some(cue) = crate::audio::cue_for(&event) {
                    self.cues.push(cue);
                }
                self.fx.ingest(&event);
            }
            if !self.save.read(|s| s.shake) {
                self.fx.shake = 0.0;
            }
            self.sync_hud();
            if let Some(cue) =
                crate::audio::low_hp_warning(self.hud.hp, self.hud.max_hp, self.frame)
            {
                self.cues.push(cue);
            }
            self.sync_menus();
            self.check_run_end();
        }
    }

    /// Hands steering (and, with `All`, menu decisions) to the built-in bot.
    pub fn set_autoplay(&mut self, mode: Autoplay) {
        self.autoplay = mode;
    }

    /// Swap between the top-down and the third-person camera.
    pub fn toggle_camera(&mut self) {
        let facing = self.sim.player.facing * Fixed::from_int(180) / Fixed::PI;
        self.fx.rig.toggle(facing);
        self.cues.push(crate::audio::UI_MOVE);
    }

    /// Rotate a screen-relative move (right, forward) into world axes for a
    /// camera heading `yaw`: right is (cos, -sin) and forward (sin, cos).
    fn camera_relative(input: crate::sim::MoveInput, yaw: Fixed) -> crate::sim::MoveInput {
        let (s, c) = (Fixed::sin_deg(yaw), Fixed::cos_deg(yaw));
        crate::sim::MoveInput {
            x: input.x * c + input.y * s,
            y: -input.x * s + input.y * c,
        }
    }

    /// Where the fight is: the 30° sector around the player that holds the most
    /// enemies (a boss counts for four), refined to the mean direction of that
    /// sector and its neighbours. `None` while nothing is alive.
    fn threat(&self) -> Option<Threat> {
        const SECTORS: usize = 12;
        let (px, pz) = (self.sim.player.x, self.sim.player.y);
        let mut dirs = [(Fixed::ZERO, Fixed::ZERO); SECTORS];
        for (i, dir) in dirs.iter_mut().enumerate() {
            let degrees = Fixed::from_int(i as i32 * 30);
            *dir = (Fixed::cos_deg(degrees), Fixed::sin_deg(degrees));
        }
        let mut weight = [Fixed::ZERO; SECTORS];
        let mut sum = [(Fixed::ZERO, Fixed::ZERO); SECTORS];
        for enemy in &self.sim.enemies {
            if !enemy.alive {
                continue;
            }
            let (dx, dz) = (enemy.x - px, enemy.y - pz);
            if dx * dx + dz * dz < Fixed::from_int(256) {
                continue;
            }
            let mut sector = 0;
            let mut best = Fixed::MIN;
            for (i, dir) in dirs.iter().enumerate() {
                let dot = dx * dir.0 + dz * dir.1;
                if dot > best {
                    best = dot;
                    sector = i;
                }
            }
            let w = if enemy.kind.def().boss {
                Fixed::from_int(4)
            } else {
                Fixed::ONE
            };
            weight[sector] += w;
            sum[sector] = (sum[sector].0 + dx * w, sum[sector].1 + dz * w);
        }
        let mut top = 0;
        for i in 1..SECTORS {
            if weight[i] > weight[top] {
                top = i;
            }
        }
        if weight[top].is_zero() {
            return None;
        }
        let (mut sx, mut sz) = (Fixed::ZERO, Fixed::ZERO);
        for offset in [SECTORS - 1, 0, 1] {
            let i = (top + offset) % SECTORS;
            sx += sum[i].0;
            sz += sum[i].1;
        }
        // The camera looks along (sin yaw, cos yaw) in (x, z).
        let heading = Fixed::atan2(sx, sz) * Fixed::from_int(180) / Fixed::PI;
        Some(Threat {
            sector: top as u8,
            heading,
        })
    }

    /// Sound cues raised by the last tick.
    #[model(local)]
    pub fn take_cues(&mut self) -> [Option<CueId>; CUE_SLOTS] {
        self.cues.take()
    }

    #[model(local)]
    pub fn on_key(&mut self, key: PhysicalKey, pressed: bool, repeat: bool) -> bool {
        // The roster outgrew the digit keys, so the arrows walk its grid: one
        // card across, one row up or down. This runs ahead of the movement
        // mapping below, which would otherwise take the arrows for the stick.
        if self.screen == Screen::CharSelect && pressed && !repeat {
            let step = match key {
                PhysicalKey::ArrowLeft => Some(-1),
                PhysicalKey::ArrowRight => Some(1),
                PhysicalKey::ArrowUp => Some(-(CHAR_SELECT_PER_ROW as isize)),
                PhysicalKey::ArrowDown => Some(CHAR_SELECT_PER_ROW as isize),
                _ => None,
            };
            if let Some(step) = step {
                self.char_select_step(step);
                return true;
            }
        }
        if let Some(control) = input::move_control(key) {
            self.input.set_move(control, pressed);
            return true;
        }
        if let Some(turn) = input::turn_control(key) {
            self.input.set_turn(turn, pressed);
            return true;
        }
        if repeat || !pressed {
            return false;
        }
        match key {
            PhysicalKey::KeyV => {
                if self.screen == Screen::Arena {
                    self.toggle_camera();
                }
                true
            }
            PhysicalKey::Escape => {
                match self.screen {
                    Screen::Arena => self.toggle_pause(),
                    Screen::CharSelect => self.screen = Screen::Title,
                    Screen::WeaponSelect => self.screen = Screen::CharSelect,
                    Screen::Results => self.back_to_title(),
                    Screen::Title => {}
                }
                true
            }
            PhysicalKey::KeyP => {
                if self.screen == Screen::Arena {
                    self.toggle_pause();
                }
                true
            }
            PhysicalKey::Tab => {
                self.stats_panel = !self.stats_panel;
                true
            }
            PhysicalKey::Enter => {
                self.confirm();
                self.cues.push(crate::audio::UI_CONFIRM);
                true
            }
            PhysicalKey::Digit1 | PhysicalKey::Numpad1 => {
                self.key_select(0);
                true
            }
            PhysicalKey::Digit2 | PhysicalKey::Numpad2 => {
                self.key_select(1);
                true
            }
            PhysicalKey::Digit3 | PhysicalKey::Numpad3 => {
                self.key_select(2);
                true
            }
            PhysicalKey::Digit4 | PhysicalKey::Numpad4 => {
                self.key_select(3);
                true
            }
            PhysicalKey::Digit5 | PhysicalKey::Numpad5 => {
                self.key_select(4);
                true
            }
            PhysicalKey::Digit6 | PhysicalKey::Numpad6 => {
                self.key_select(5);
                true
            }
            PhysicalKey::Digit7 | PhysicalKey::Numpad7 => {
                self.key_select(6);
                true
            }
            PhysicalKey::Digit8 | PhysicalKey::Numpad8 => {
                self.key_select(7);
                true
            }
            PhysicalKey::Digit9 | PhysicalKey::Numpad9 => {
                self.key_select(8);
                true
            }
            PhysicalKey::Digit0 | PhysicalKey::Numpad0 => {
                self.key_select(9);
                true
            }
            _ => false,
        }
    }

    pub fn start_run(&mut self) {
        self.sim = Sim::new(RunConfig {
            character: self.selected_character,
            weapon: self.selected_weapon,
            danger: self.danger,
            seed: self.run_seed,
        });
        let meta = self
            .save
            .read(|s| MetaState::decode(&s.meta_bytes).unwrap_or_default());
        self.sim.set_meta(meta);
        self.items.clear();
        self.summary = None;
        self.paused = false;
        self.screen = Screen::Arena;
        self.input.clear();
        self.last_ms = clock_now_ns() / 1_000_000;
        self.refresh();
    }

    pub fn choose_upgrade(&mut self, index: usize) {
        if self.sim.choose_upgrade(index) {
            self.refresh();
        }
    }

    pub fn buy(&mut self, offer: usize) {
        if self.sim.buy(offer) {
            self.sync_items();
            self.refresh();
        }
    }

    pub fn sell_weapon(&mut self, slot: usize) {
        if self.sim.sell_weapon(slot) {
            self.refresh();
        }
    }

    pub fn sell_item(&mut self, index: usize) {
        if self.sim.sell_item(index) {
            self.sync_items();
            self.refresh();
        }
    }

    pub fn reroll(&mut self) {
        if self.sim.reroll() {
            self.reroll_ms = self.clock_ms;
            self.refresh();
        }
    }

    pub fn toggle_lock(&mut self, offer: usize) {
        if self.sim.toggle_lock(offer) {
            self.refresh();
        }
    }

    pub fn next_wave(&mut self) {
        if self.sim.next_wave() {
            self.refresh();
            self.check_run_end();
        }
    }

    pub fn toggle_pause(&mut self) {
        if self.screen == Screen::Arena {
            self.paused = !self.paused;
            self.input.clear();
            self.last_ms = clock_now_ns() / 1_000_000;
        }
    }

    /// Vertical offset of the logo's `index`-th letter in pixels: an idle
    /// wave, plus a damped hop for a moment after the logo is kicked.
    pub fn logo_lift(&self, index: usize) -> Fixed {
        let wave = Fixed::sin_rad(
            Fixed::PI * 2 * Fixed::from_ratio((self.clock_ms % 2600) as i32, 2600)
                + Fixed::from_ratio(index as i32 * 9, 10),
        ) * Fixed::from_ratio(3, 2);
        let since = self.clock_ms.saturating_sub(self.logo_kick_ms);
        let hop = if since < 720 {
            let t = Fixed::from_ratio(since as i32, 720);
            Fixed::sin_rad(t * Fixed::PI * 3) * (Fixed::ONE - t) * Fixed::from_int(6)
        } else {
            Fixed::ZERO
        };
        wave - hop
    }

    /// Kick the logo: its letters hop for a moment.
    pub fn kick_logo(&mut self) {
        self.logo_kick_ms = self.clock_ms;
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        self.locale.set(lang.locale());
        self.save.set_lang(lang as u8);
    }

    pub fn select_character(&mut self, character: CharacterId) {
        self.selected_character = character;
        let pool = character.def().start_weapons;
        if !pool.contains(&self.selected_weapon) {
            self.selected_weapon = pool.first().copied().unwrap_or(WeaponId::ALL[0]);
        }
    }

    pub fn select_weapon(&mut self, weapon: WeaponId) {
        self.selected_weapon = weapon;
    }

    pub fn set_danger(&mut self, danger: u8) {
        self.danger = danger.min(5);
    }

    /// Seed the next run starts from; the run in progress keeps its own.
    pub fn set_run_seed(&mut self, seed: u64) {
        self.run_seed = seed;
    }

    pub fn abandon(&mut self) {
        if self.screen == Screen::Arena {
            self.summary = Some(self.sim.summary());
            self.screen = Screen::Results;
            self.paused = false;
            self.input.clear();
        }
    }

    pub fn back_to_title(&mut self) {
        self.screen = Screen::Title;
        self.paused = false;
        self.summary = None;
        self.input.clear();
    }

    pub fn back(&mut self) {
        match self.screen {
            Screen::CharSelect => self.screen = Screen::Title,
            Screen::WeaponSelect => self.screen = Screen::CharSelect,
            Screen::Results => self.back_to_title(),
            _ => {}
        }
    }

    pub fn set_focus(&mut self, focused: bool) {
        self.input.focused = focused;
        if !focused {
            self.input.clear();
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.input.suspended = !visible;
        if !visible {
            self.input.clear();
        }
    }

    pub fn confirm(&mut self) {
        match self.screen {
            Screen::Title => self.screen = Screen::CharSelect,
            Screen::CharSelect => self.screen = Screen::WeaponSelect,
            Screen::WeaponSelect => self.start_run(),
            Screen::Arena => {
                if self.paused {
                    self.toggle_pause();
                } else if self.sim.phase == Phase::Shop {
                    self.next_wave();
                }
            }
            Screen::Results => self.start_run(),
        }
    }

    /// Move the character selection `step` cards through the roster, clamped
    /// at both ends: the grid does not wrap.
    fn char_select_step(&mut self, step: isize) {
        let Some(index) = CharacterId::ALL
            .iter()
            .position(|character| *character == self.selected_character)
        else {
            return;
        };
        let last = CharacterId::ALL.len() as isize - 1;
        let next = (index as isize + step).clamp(0, last) as usize;
        if next == index {
            return;
        }
        if let Some(&character) = CharacterId::ALL.get(next) {
            self.select_character(character);
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    /// Keyboard selection. The selection screens raise `UI_MOVE` here only: their
    /// tap handlers drive `select_character` / `select_weapon` directly and the
    /// title / results taps queue their own cues.
    fn key_select(&mut self, index: usize) {
        let selecting = matches!(self.screen, Screen::CharSelect | Screen::WeaponSelect);
        self.choose_index(index);
        if selecting {
            self.cues.push(crate::audio::UI_MOVE);
        }
    }

    fn choose_index(&mut self, index: usize) {
        match self.screen {
            Screen::CharSelect => {
                if let Some(&character) = CharacterId::ALL.get(index) {
                    self.select_character(character);
                }
            }
            Screen::WeaponSelect => {
                if let Some(&weapon) = self.selected_character.def().start_weapons.get(index) {
                    self.select_weapon(weapon);
                }
            }
            Screen::Arena => match self.sim.phase {
                Phase::LevelUp => self.choose_upgrade(index),
                Phase::Shop => self.buy(index),
                _ => {}
            },
            _ => {}
        }
    }

    fn check_run_end(&mut self) {
        if self.screen == Screen::Arena && matches!(self.sim.phase, Phase::Victory | Phase::Defeat)
        {
            let summary = self.sim.summary();
            self.sim.settle_meta();
            let meta_bytes = self.sim.meta.encode();
            self.save.update(|s| s.meta_bytes = meta_bytes);
            self.save.record_run(
                summary.character,
                summary.wave,
                summary.kills,
                summary.victory,
            );
            self.summary = Some(summary);
            self.screen = Screen::Results;
            self.paused = false;
            self.input.clear();
        }
    }

    fn refresh(&mut self) {
        // Title/collection screens read the live meta; refresh it from the save
        // so a restored archive is reflected without starting a run.
        if self.screen == Screen::Title
            && let Some(meta) = self.save.read(|s| MetaState::decode(&s.meta_bytes))
            && (meta.runs != self.sim.meta.runs || meta.ach != self.sim.meta.ach)
        {
            self.sim.set_meta(meta);
        }

        self.sync_hud();
        self.sync_menus();
        self.revision = self.revision.wrapping_add(1);
    }

    fn sync_hud(&mut self) {
        let player = &self.sim.player;
        let boss = self
            .sim
            .boss_uid
            .and_then(|uid| self.sim.enemies.iter().find(|enemy| enemy.uid == uid));
        self.hud = HudView {
            hp: player.hp.round().to_int(),
            max_hp: player.max_hp.round().to_int(),
            level: player.level,
            xp: player.xp,
            xp_next: player.xp_next,
            materials: player.materials,
            wave: self.sim.wave,
            time_left_tenths: (self.sim.wave_time_left() * 10).round().to_int(),
            phase: self.sim.phase,
            boss_hp_pct: boss
                .map(|b| {
                    (b.hp / b.max_hp.max(Fixed::from_ratio(1, 256)) * 100)
                        .round()
                        .to_int()
                })
                .unwrap_or(0),
            boss_name: boss.map(|b| b.kind),
            enemy_count: self.sim.enemies.len() as u32,
            kills: self.sim.kills,
        };
    }

    fn sync_menus(&mut self) {
        let mut choices = [ChoiceView::default(); 4];
        for (slot, choice) in self.sim.choices.iter().take(4).enumerate() {
            choices[slot] = ChoiceView {
                kind: choice.kind,
                tier: choice.tier,
                delta: choice.delta,
            };
        }
        self.choices = choices;

        let mut offers = [OfferView::default(); 4];
        for (slot, offer) in self.sim.offers.iter().take(4).enumerate() {
            offers[slot] = OfferView {
                kind: offer.kind,
                price: offer.price,
                locked: offer.locked,
                sold: offer.sold,
            };
        }
        self.offers = offers;

        let mut weapons = [WeaponView::default(); 6];
        for (slot, weapon) in self.sim.weapons.iter().take(6).enumerate() {
            let cooldown_pct = if weapon.cooldown_total > Fixed::ZERO {
                (weapon.cooldown / weapon.cooldown_total * 100)
                    .round()
                    .to_int()
            } else {
                0
            };
            weapons[slot] = WeaponView {
                def: weapon.def,
                tier: weapon.tier,
                cooldown_pct,
            };
        }
        self.weapons = weapons;
        self.weapon_count = self.sim.weapons.len() as u32;
        self.stats = self.sim.stats.values;
        self.reroll_cost = self.sim.reroll_cost();
    }

    fn sync_items(&mut self) {
        self.items.clear();
        for inst in &self.sim.items {
            let _ = self.items.try_push(ItemView {
                def: inst.def,
                tier: inst.tier,
            });
        }
    }
}
