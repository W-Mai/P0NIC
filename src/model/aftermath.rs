//! The simulation commits rewards and the final score on the deciding tick.
//! Only the presentation waits. A checkpoint therefore never contains a
//! partial payout, a dead player waiting to settle, or an animation timer.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    None,
    Room,
    Wave,
    Exit,
    Victory,
    Defeat,
    Practice,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Aftermath {
    pub outcome: Outcome,
    pub elapsed_ms: u32,
    pub cut_ms: u32,
    pub boss: bool,
    pub blocking: bool,
    pub(super) achievement: bool,
    skipping: bool,
}

impl Aftermath {
    pub(crate) const FALL_MS: u32 = 480;

    pub fn holding(self) -> bool {
        self.blocking && self.elapsed_ms < self.cut_ms
    }

    pub(crate) fn falling(self) -> bool {
        self.outcome == Outcome::Defeat && self.elapsed_ms < Self::FALL_MS
    }

    pub(crate) fn reveal_ms(self) -> u32 {
        match self.outcome {
            Outcome::Victory | Outcome::Defeat => 300,
            _ => 180,
        }
    }
}

impl Game {
    pub(super) fn begin_aftermath(&mut self) {
        let (outcome, duration) = match self.sim.phase {
            Phase::Defeat => (Outcome::Defeat, 1_520),
            Phase::Victory if self.practice.is_none() => (Outcome::Victory, 1_320),
            _ if self.practice.is_some() => (Outcome::Practice, 620),
            _ if self.sim.tower.active && self.sim.room_task.beat == crate::sim::RoomBeat::Left => {
                (Outcome::Exit, 680)
            }
            _ if self.sim.tower.active => (Outcome::Room, 920),
            _ => (Outcome::Wave, 820),
        };
        let blocking = self.sim.phase != Phase::Arena || self.practice.is_some();
        // A door opening on its own is just a notification. Never take control
        // from the player, especially if a collector has just arrived.
        if !blocking && (self.cine != Cine::None || !self.sim.enemies.is_empty()) {
            return;
        }
        let boss = matches!(self.cine, Cine::BossDeath { .. }) && outcome != Outcome::Defeat;
        if blocking {
            if !boss {
                self.clear_cine();
            }
            self.stats_panel = false;
            self.full_map_open = false;
            self.input.clear();
        }
        let duration = if self.fast_speed
            && matches!(outcome, Outcome::Wave | Outcome::Room | Outcome::Exit)
        {
            duration * 3 / 4
        } else {
            duration
        };
        // The boss shot IS the pause. Don't queue another celebration behind it.
        self.aftermath = Aftermath {
            outcome,
            elapsed_ms: 0,
            cut_ms: duration.max(self.cine_len_ms.saturating_sub(self.cine_ms)),
            boss,
            blocking,
            ..Default::default()
        };
    }

    /// Consume a fresh confirm/tap, never the killing blow or a held button.
    /// Leave enough of the fade to keep this input out of the next menu.
    pub fn skip_aftermath(&mut self) {
        let a = &mut self.aftermath;
        if a.holding() && a.elapsed_ms >= 260 {
            a.skipping = true;
        }
    }

    /// Return true while this frame belongs exclusively to the outgoing scene.
    pub(super) fn tick_aftermath(&mut self, ms: u32) -> bool {
        let mut a = self.aftermath;
        if a.outcome == Outcome::None {
            return false;
        }
        if !self.input.focused || self.input.suspended || self.paused {
            return a.holding();
        }
        let before = a.elapsed_ms;
        let advance = if a.skipping && a.holding() {
            ms * 6
        } else {
            ms
        };
        a.elapsed_ms += advance;
        if !self.aftermath.holding() {
            if a.elapsed_ms >= a.cut_ms + a.reveal_ms()
                || (!a.blocking
                    && (self.sim.phase != Phase::Arena
                        || self.sim.tower.active_combat_room.is_some()
                        || self.cine != Cine::None))
            {
                a = Aftermath::default();
            }
            self.aftermath = a;
            return false;
        }
        a.elapsed_ms = a.elapsed_ms.min(a.cut_ms);
        self.frame = self.frame.wrapping_add(1);
        self.revision = self.revision.wrapping_add(1);
        self.aftermath = a;

        // Let the hit breathe, then let sparks and debris drift to rest. Use
        // differences of cumulative times so sub-frame rounding doesn't depend
        // on a 30, 60 or 120 Hz display.
        let fx_time = |age: u32| age - age.min(300) / 2;
        self.fx
            .tick_scaled(fx_time(a.elapsed_ms) - fx_time(before), ms);
        if a.boss {
            self.cine_ms = (self.cine_ms + advance).min(self.cine_len_ms);
            self.sync_cine_camera();
        } else {
            let [x, y] = self.player_pos().map(fixed);
            if a.outcome == Outcome::Defeat {
                if before < Aftermath::FALL_MS && !a.falling() {
                    self.fx.hero_fell(x, y);
                    self.cues
                        .push_front(crate::audio::scaled_sfx(crate::audio::PLAYER_DEATH));
                }
            } else if before < 160 && a.elapsed_ms >= 160 {
                if matches!(a.outcome, Outcome::Room | Outcome::Wave | Outcome::Victory) {
                    self.fx.clear_pulse(x, y);
                }
                let cue = match a.outcome {
                    Outcome::Victory => Some(crate::audio::VICTORY),
                    Outcome::Room | Outcome::Wave | Outcome::Exit => Some(crate::audio::CLEAR),
                    _ => None,
                };
                if let Some(cue) = cue {
                    self.cues.push(crate::audio::scaled_sfx(cue));
                }
            }
            if self.save.read(|s| s.shake) {
                let p = Fixed::from_ratio(a.elapsed_ms.min(a.cut_ms) as i32, a.cut_ms as i32);
                let push = (p * 2).min(Fixed::ONE);
                let ease = push * push * (Fixed::from_int(3) - push * 2);
                let weight = if a.outcome == Outcome::Defeat {
                    ease
                } else {
                    ease * ((Fixed::ONE - p) * 3).min(Fixed::ONE)
                };
                self.fx.cine_w = weight;
                self.fx.cine_focus = Some([x, Fixed::ZERO, y]);
                self.fx.cine_zoom =
                    Fixed::ONE + weight / if a.outcome == Outcome::Defeat { 5 } else { 12 };
                self.fx.rig.set_zoom_target(self.fx.cine_zoom);
            }
        }
        if !a.holding() {
            self.clear_cine();
            self.input.clear();
            if self.practice.is_some() {
                self.finish_practice();
            } else {
                self.phase_ms = self.clock_ms;
                self.sync_hud();
                self.sync_menus();
                if matches!(self.sim.phase, Phase::Defeat | Phase::Victory) {
                    self.screen = Screen::Results;
                    self.screen_ms = self.clock_ms;
                    self.focus_index = 0;
                    if a.achievement {
                        self.cues
                            .push_front(crate::audio::scaled_sfx(crate::audio::MEDAL));
                    }
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::core::time::mock;
    use mirui::prelude::App;

    #[test]
    fn an_end_of_run_unlock_leaves_the_results_melody_clear() {
        let _time = mock::install();
        let mut app = App::headless(710, 363);
        let game = crate::install(&mut app);
        game.update(|g| {
            g.sim.phase = Phase::Defeat;
            g.begin_aftermath();
            g.aftermath.achievement = true;
            g.aftermath.elapsed_ms = g.aftermath.cut_ms - 10;
            g.take_cues();
            assert!(g.tick_aftermath(16));
            assert_eq!(g.screen, Screen::Results);
            let mut cues = g.take_cues().into_iter().flatten();
            assert_eq!(
                cues.next(),
                Some(crate::audio::scaled_sfx(crate::audio::MEDAL))
            );
            assert!(cues.next().is_none());
        });
    }
}
