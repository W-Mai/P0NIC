//! Temporary fights borrow the existing renderer and controls. The live
//! simulation is moved out, never reloaded or re-rolled. In particular the
//! last good checkpoint and the results screen outlive every practice run.
use super::*;
use crate::view::arena::camera::CameraRig;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exercise {
    Loadout,
    Overtime,
    Retry,
    Sandbox,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryResult {
    Avoided,
    Hit,
    Exited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shift {
    pub kills: u32,
    pub survived: bool,
    pub posted: bool,
    pub saved: bool,
}

pub(super) struct Origin {
    sim: Sim,
    rig: CameraRig,
    screen: Screen,
    focus: u8,
    selected: Option<u8>,
    item: Option<usize>,
    page: usize,
    fast: bool,
    tab: u8,
    start_kills: u32,
    start_damage: Fixed,
    until: Fixed,
    dt_frac: Fixed64,
    meta_ui: crate::ui::codex::MetaUi,
}

impl Game {
    pub(crate) fn battle_kills(&self) -> u32 {
        self.sim
            .kills
            .saturating_sub(self.origin.as_ref().map_or(0, |o| o.start_kills))
    }

    pub fn has_review(&self) -> bool {
        self.screen == Screen::Results
            && (self.sim.final_hit().is_some()
                || (!self.sim.daily_run
                    && self.sim.clocked_out
                    && self.sim.phase == Phase::Victory))
    }
    pub fn open_review(&mut self) {
        if self.has_review() {
            self.review_open = true;
            self.cues.push(crate::audio::UI_MOVE);
        }
    }
    pub fn close_review(&mut self) {
        self.review_open = false;
    }
    pub fn start_exercise(&mut self) {
        if !self.review_open || !self.has_review() {
            return;
        }
        if self.sim.phase == Phase::Defeat {
            if self.retry_result.is_none()
                && let Some(next) = self.sim.rehearse()
            {
                self.begin_practice(next, Exercise::Retry, 3);
            } else {
                self.close_review();
            }
            return;
        }
        if self.shift.is_some() {
            self.close_review();
            return;
        }
        if let Some(next) = self.sim.overtime() {
            self.begin_practice(next, Exercise::Overtime, Sim::OVERTIME_SECS);
        }
    }

    pub(super) fn begin_sandbox(&mut self, character: CharacterId) {
        if self.practice.is_some() {
            return;
        }
        let trial = Sim::new_sandbox(character, self.sim.meta);
        self.begin_practice(trial, Exercise::Sandbox, 0);
    }

    pub(super) fn begin_practice(&mut self, mut trial: Sim, kind: Exercise, seconds: i32) {
        if self.practice.is_some() {
            return;
        }
        trial.cinematic = false;
        trial.focus = None;
        let until = trial.time + Fixed::from_int(seconds);
        let start_damage = trial.damage_dealt;
        let start_kills = trial.kills;
        let meta_ui = self.meta_ui().get_untracked();
        let sim = core::mem::replace(&mut self.sim, trial);
        self.origin = Some(Box::new(Origin {
            sim,
            rig: self.fx.rig,
            screen: self.screen,
            focus: self.focus_index,
            selected: self.selected_ring_slot,
            item: self.selected_item_index,
            page: self.item_page,
            fast: self.fast_speed,
            tab: self.shop_tab(),
            start_kills,
            start_damage,
            until,
            dt_frac: self.dt_frac,
            meta_ui,
        }));
        self.dt_frac = Fixed64::ZERO;
        self.review_open = false;
        self.work_order_open = false;
        self.sandbox_drawer_open = false;
        self.sandbox_selected_slot = 0;
        self.close_settings();
        self.meta_ui().update(|s| s.open = false);
        self.aftermath = Aftermath::default();
        self.practice = Some(kind);
        self.practice_seconds = seconds;
        self.input.clear();
        self.clear_cine();
        self.fx.reset_run();
        self.fx
            .rig
            .restore(self.sim.in_third_person, self.sim.cam_yaw_rad);
        self.fast_speed = false;
        self.screen = Screen::Arena;
        self.last_screen = Some(self.screen);
        self.last_phase = Some(Phase::Arena);
        self.phase_ms = self.clock_ms;
        self.paused = false;
        self.stats_panel = false;
        self.full_map_open = false;
        self.combat_audio = Default::default();
        self.cues = Default::default();
        self.cues.push(crate::audio::WAVE_START);
        self.sync_hud();
        self.sync_menus();
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn finish_practice(&mut self) {
        let Some(origin) = self.origin.take() else {
            return;
        };
        let is_sandbox = self.practice == Some(Exercise::Sandbox);
        if !is_sandbox && let Some(plan) = &mut self.plan {
            plan.trial = Some(planner::TrialScore {
                kills: self.sim.kills.saturating_sub(origin.start_kills),
                damage: (self.sim.damage_dealt - origin.start_damage).to_int(),
                triggers: self
                    .sim
                    .loadout
                    .tally
                    .iter()
                    .map(|v| u32::from(v.heat) + u32::from(v.shock) + u32::from(v.crit))
                    .sum(),
            });
        }
        let overtime = self.practice == Some(Exercise::Overtime);
        let kills = self.sim.kills.saturating_sub(origin.start_kills);
        let survived = self.sim.phase == Phase::Victory;
        if self.practice == Some(Exercise::Retry) {
            self.retry_result = Some(match self.sim.drill.and_then(|d| d.avoided) {
                Some(true) => RetryResult::Avoided,
                Some(false) => RetryResult::Hit,
                None => RetryResult::Exited,
            });
            self.review_open = true;
        }
        self.sim = origin.sim;
        self.dt_frac = origin.dt_frac;
        if overtime && !is_sandbox {
            // Only the leaderboard changes. Do not settle, increment totals,
            // append another run, or copy the shift's inventory into the save.
            let posted = survived && self.sim.meta.bank_overtime(kills);
            let mut saved = true;
            if posted {
                let bytes = self.sim.meta.encode();
                self.save.update(|s| s.meta_bytes = bytes);
                saved = self.checkpoints.flush_profile(&self.save);
            }
            self.shift = Some(Shift {
                kills,
                survived,
                posted,
                saved,
            });
            self.review_open = true;
        }
        self.practice = None;
        self.practice_seconds = 0;
        self.work_order_open = false;
        self.sandbox_drawer_open = false;
        self.sandbox_selected_slot = 0;
        self.meta_ui().set(origin.meta_ui);
        self.screen = origin.screen;
        self.last_screen = Some(origin.screen);
        self.last_phase = Some(self.sim.phase);
        self.phase_ms = self.clock_ms;
        self.focus_index = origin.focus;
        self.selected_ring_slot = origin.selected;
        self.selected_item_index = origin.item;
        self.item_page = origin.page;
        self.fast_speed = origin.fast;
        self.stats_panel = false;
        self.full_map_open = false;
        self.paused = false;
        self.input.clear();
        self.clear_cine();
        self.fx.reset_run();
        self.fx.rig = origin.rig;
        self.cues = Default::default();
        self.combat_audio = Default::default();
        self.set_shop_tab(origin.tab);
        self.hud.transformations = self.sim.transformations;
        self.sync_hud();
        self.sync_menus();
        self.revision = self.revision.wrapping_add(1);
    }

    pub(super) fn practice_tick(&mut self, dt: Fixed, ms: u32) {
        if !self.input.focused || self.input.suspended {
            return;
        }
        self.frame = self.frame.wrapping_add(1);
        self.revision = self.revision.wrapping_add(1);
        self.fx.tick(ms);
        if self.input_mode == InputMode::Touch {
            self.sim.active.aim_mode = AimMode::Auto
        }
        let manual = self.sim.active.aim_mode == AimMode::Manual;
        let look_delta = self.input.touch_look_delta_deg();
        if !look_delta.is_zero() {
            self.fx.rig.turn_direct(look_delta);
        } else if self.input.stick.look_pointer_id.is_some() {
            self.fx.rig.hold_drift();
        }
        let turn = self.input.camera_turn_rate(manual);
        if !turn.is_zero() {
            self.fx.rig.turn(turn * Fixed::from_int(TURN_RATE) * dt);
        }
        self.input.consume_touch_turn();
        if manual {
            self.update_manual_aim()
        }
        self.sync_camera();
        let movement = self.player_move();
        if self.practice == Some(Exercise::Retry) {
            self.sim.rehearse_tick(dt, movement);
        } else {
            self.sim.step_with_focus(dt, movement, self.aim_input());
        }
        let lost_hp = self.sim.hp_hit_pending || self.practice == Some(Exercise::Retry);
        let hero = self.sim.config.character;
        for (event, contact) in self.sim.drain_with_contacts() {
            self.fx.ingest_contact(&event, contact);
            if let SimEvent::PlayerHit { amount, x, y } = event {
                self.fx
                    .player_hit_number(amount.round().to_int().max(1), x, y, !lost_hp);
                self.cues
                    .push_front(crate::audio::player_hurt_cue(hero, !lost_hp));
            } else if !self.combat_audio.collect(&event, contact)
                && matches!(
                    event,
                    SimEvent::MeleeSwing { .. }
                        | SimEvent::ShotFired { .. }
                        | SimEvent::ActiveUsed { .. }
                        | SimEvent::MacroUsed { .. }
                        | SimEvent::Pickup { .. }
                )
                && let Some(cue) = crate::audio::cue_for(&event)
            {
                self.cues.push(cue);
            }
        }
        self.combat_audio.flush(self.clock_ms, &mut self.cues);
        let is_sandbox = self.practice == Some(Exercise::Sandbox);
        let until = self.origin.as_ref().map_or(Fixed::ZERO, |o| o.until);
        self.practice_seconds = if is_sandbox {
            0
        } else {
            (until - self.sim.time).ceil().to_int().max(0)
        };
        // Overtime settles on wave_time so long runs cannot lose a frame
        // from subtracting two large timestamps at the end of a shift.
        // Staging Sandbox never auto-exits; the player exits explicitly.
        if !is_sandbox
            && ((self.practice_seconds == 0 && self.practice != Some(Exercise::Overtime))
                || self.sim.phase != Phase::Arena)
        {
            self.begin_aftermath();
        }
        self.sync_hud();
        self.sync_menus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::core::time::mock;
    use mirui::prelude::App;
    #[test]
    fn retry_is_once_only_and_preserves_the_original_revive_and_profile() {
        let _time = mock::install();
        mock::set_ms(0);
        for exit in [true, false] {
            let mut app = App::headless(710, 363);
            let game = crate::install(&mut app);
            game.set_mode(RunMode::Classic);
            game.start_run();
            game.update(|g| {
                g.clear_cine();
                g.sim.player.hp = Fixed::ONE;
                g.sim.player.invuln = Fixed::ZERO;
                g.sim.spawn_enemy_shot(
                    g.sim.player.x,
                    g.sim.player.y,
                    Fixed::ZERO,
                    Fixed::from_int(180),
                    Fixed::from_int(8),
                    crate::sim::ProjStyle::Bullet,
                );
                g.tick(17);
                assert!(g.aftermath.holding());
                for _ in 0..50 {
                    g.tick(g.clock_ms + 33);
                }
                assert!(g.screen == Screen::Results && g.has_review());
                let summary = g.summary;
                let price = g.sim.revive_cost();
                let original = g.save.read(|s| s.meta_bytes.clone());
                let fatal = g.sim.final_hit().unwrap();
                assert!(g.on_key(PhysicalKey::KeyT, true, false));
                assert!(g.review_open);
                g.start_exercise();
                assert_eq!(g.practice, Some(Exercise::Retry));
                g.save_progress();
                if exit {
                    g.dispatch_action(UiAction::Back);
                } else {
                    for _ in 0..300 {
                        g.tick(g.clock_ms + 17);
                        if g.practice.is_none() {
                            break;
                        }
                    }
                }
                assert_eq!(
                    g.retry_result,
                    Some(if exit {
                        RetryResult::Exited
                    } else {
                        RetryResult::Hit
                    })
                );
                assert_eq!(g.screen, Screen::Results);
                assert_eq!(g.summary, summary);
                assert_eq!(g.sim.final_hit().unwrap(), fatal);
                assert_eq!(g.sim.revive_cost(), price);
                assert_eq!(original, g.save.read(|s| s.meta_bytes.clone()));
                g.start_exercise();
                assert!(!g.review_open && g.practice.is_none());
                g.hotfix_revive();
                assert_eq!(g.screen, Screen::Arena);
                assert!(g.sim.player.alive && g.sim.debt.pct > 0 && !g.has_review());
                assert_eq!(g.sim.meta.runs, 0);
            });
        }
    }

    #[test]
    fn voluntary_shift_never_resettles_or_rolls_back_a_win() {
        let _time = mock::install();
        mock::set_ms(0);
        for outcome in 0..3 {
            let mut app = App::headless(710, 363);
            let game = crate::install(&mut app);
            game.set_mode(RunMode::Classic);
            game.start_run();
            game.update(|g| {
                g.clear_cine();
                g.sim.wave = crate::sim::WAVE_COUNT;
                g.sim.phase = Phase::Victory;
                g.sim.clocked_out = true;
                g.sim.kills = 90;
                g.check_run_end();
                let original = g.summary;
                let profile = g.save.read(|s| s.meta_bytes.clone());
                let before = g.sim.meta;
                assert!(g.dispatch_action(UiAction::Secondary));
                assert!(g.review_open);
                assert!(g.dispatch_action(UiAction::Confirm));
                assert_eq!(g.practice, Some(Exercise::Overtime));
                assert_eq!(g.hud.kills, 0);
                g.sim.kills += 53;
                assert_eq!(g.battle_kills(), 53);
                g.sim.pending_levelups = 7;
                g.sim.player.materials = 999;
                g.save_progress();
                assert_eq!(profile, g.save.read(|s| s.meta_bytes.clone()));
                match outcome {
                    0 => {
                        g.toggle_pause();
                    }
                    1 => {
                        g.sim.player.hp = Fixed::ZERO;
                        g.tick(32);
                    }
                    _ => {
                        g.sim.wave_time = g.sim.wave_len;
                        g.tick(32);
                    }
                }
                if outcome != 0 {
                    assert!(g.aftermath.holding());
                    for _ in 0..50 {
                        g.tick(g.clock_ms + 33);
                    }
                }
                assert!(g.review_open && g.practice.is_none());
                assert_eq!(g.screen, Screen::Results);
                assert_eq!(g.summary, original);
                assert_eq!(g.sim.phase, Phase::Victory);
                assert_ne!(g.sim.player.materials, 999);
                assert_eq!(g.shift.unwrap().survived, outcome == 2);
                let mut expected = before;
                if outcome == 2 {
                    assert!(expected.bank_overtime(53));
                }
                assert_eq!(expected.encode(), g.save.read(|s| s.meta_bytes.clone()));
                g.start_exercise();
                assert!(!g.review_open && g.practice.is_none());
                g.open_review();
                g.start_exercise();
                assert!(!g.review_open && g.practice.is_none());
            });
        }
    }
}
