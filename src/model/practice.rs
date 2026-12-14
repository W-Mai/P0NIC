//! Temporary fights borrow the existing renderer and controls. The live
//! simulation is moved out, never reloaded or re-rolled. In particular the
//! last good checkpoint and the results screen outlive every practice run.
use super::*;
use crate::view::arena::camera::CameraRig;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exercise {
    Loadout,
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
}

impl Game {
    pub(super) fn begin_practice(&mut self, mut trial: Sim, kind: Exercise, seconds: i32) {
        if self.practice.is_some() {
            return;
        }
        trial.cinematic = false;
        trial.focus = None;
        let until = trial.time + Fixed::from_int(seconds);
        let start_damage = trial.damage_dealt;
        let start_kills = trial.kills;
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
            tab: crate::ui::shop::shop_tab(),
            start_kills,
            start_damage,
            until,
        }));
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
        if let Some(plan) = &mut self.plan {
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
        self.sim = origin.sim;
        self.practice = None;
        self.practice_seconds = 0;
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
        crate::ui::shop::set_shop_tab(origin.tab);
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
        let turn = self.input.camera_turn(manual);
        if !turn.is_zero() {
            self.fx.rig.turn(turn * Fixed::from_int(TURN_RATE) * dt);
        }
        self.input.consume_touch_turn();
        if manual {
            self.update_manual_aim()
        }
        self.sync_camera();
        self.sim
            .step_with_focus(dt, self.player_move(), self.input_mode == InputMode::Touch);
        let lost_hp = self.sim.hp_hit_pending;
        let hero = self.sim.config.character;
        for (event, contact) in self.sim.drain_with_contacts() {
            self.fx.ingest_contact(&event, contact);
            if matches!(event, SimEvent::PlayerHit { .. }) {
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
        let until = self.origin.as_ref().map_or(Fixed::ZERO, |o| o.until);
        self.practice_seconds = (until - self.sim.time).ceil().to_int().max(0);
        if self.practice_seconds == 0 || self.sim.phase != Phase::Arena {
            self.finish_practice();
        } else {
            self.sync_hud();
            self.sync_menus();
        }
    }
}
