//! Multi-touch queue and floating virtual-joystick router.
//!
//! Platform hosts (Web DOM touch/pointer listeners, desktop touch surfaces)
//! push logical-pixel touch samples here. Before each simulation step,
//! [`drain_into`] converts active left-half combat drags into a smooth floating
//! virtual joystick vector and right-half third-person drags into camera yaw.

use std::cell::RefCell;

use mirui::types::Fixed;

use crate::input::{InputMode, combat_input_enabled};
use crate::model::Game;

/// Maximum queued touch events between two frames (fixed ring, zero alloc).
const QUEUE_CAP: usize = 32;
/// Inner deadzone fraction of the joystick radius.
const DEADZONE_RATIO: (i32, i32) = (12, 100);
/// Floating base follows the finger once it stretches beyond this radius ratio.
const FOLLOW_RATIO: (i32, i32) = (135, 100);
/// Outer ring radius in logical pixels on wide and compact viewports.
const RADIUS_WIDE: i32 = 54;
const RADIUS_COMPACT: i32 = 36;
/// Safe margin keeping the floating base away from viewport edges.
const EDGE_MARGIN_WIDE: i32 = 64;
const EDGE_MARGIN_COMPACT: i32 = 42;
/// Pixels of horizontal right-half drag that equal full turn speed for a frame.
const LOOK_SENSITIVITY_PX: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchSample {
    pub phase: TouchPhase,
    pub id: i32,
    pub x: Fixed,
    pub y: Fixed,
}

struct TouchQueue {
    buf: [Option<TouchSample>; QUEUE_CAP],
    head: usize,
    len: usize,
    seen_touch: bool,
}

impl TouchQueue {
    const fn new() -> Self {
        Self {
            buf: [None; QUEUE_CAP],
            head: 0,
            len: 0,
            seen_touch: false,
        }
    }

    fn push(&mut self, sample: TouchSample) {
        self.seen_touch = true;
        if self.len == QUEUE_CAP {
            // Drop oldest move sample to keep up-to-date release events.
            self.head = (self.head + 1) % QUEUE_CAP;
            self.len -= 1;
        }
        let idx = (self.head + self.len) % QUEUE_CAP;
        self.buf[idx] = Some(sample);
        self.len += 1;
    }

    fn pop(&mut self) -> Option<TouchSample> {
        if self.len == 0 {
            return None;
        }
        let item = self.buf[self.head].take();
        self.head = (self.head + 1) % QUEUE_CAP;
        self.len -= 1;
        item
    }
}

thread_local! {
    static QUEUE: RefCell<TouchQueue> = const { RefCell::new(TouchQueue::new()) };
}

/// Record a touch sample from a host (web DOM or desktop surface).
pub fn push_touch(phase: TouchPhase, id: i32, x: Fixed, y: Fixed) {
    QUEUE.with(|cell| {
        cell.borrow_mut().push(TouchSample { phase, id, x, y });
    });
}

/// Mark that the user interacted with a non-touch pointer or touch device.
pub fn mark_touch_detected() {
    QUEUE.with(|cell| {
        cell.borrow_mut().seen_touch = true;
    });
}

/// Whether the current viewport point lies in the left combat playfield where
/// the floating virtual movement joystick may spawn (clear of top/bottom HUD).
pub fn in_joystick_zone(x: Fixed, y: Fixed, vw: Fixed, vh: Fixed) -> bool {
    let compact = vw < Fixed::from_int(560) || vh < Fixed::from_int(540);
    let top_clear = Fixed::from_int(if compact { 60 } else { 96 });
    let bottom_clear = Fixed::from_int(if compact { 52 } else { 72 });
    let x_frac = if vh > vw { 52 } else { 50 };
    x < vw * Fixed::from_ratio(x_frac, 100) && y > top_clear && y < vh - bottom_clear
}

/// Whether the point lies in the right-side playfield (clear of HUD buttons)
/// for twin-stick bullet aiming (2D top-down) or camera look + forward aim (3D).
pub fn in_look_zone(x: Fixed, y: Fixed, vw: Fixed, vh: Fixed) -> bool {
    let compact = vw < Fixed::from_int(560) || vh < Fixed::from_int(540);
    let top_clear = Fixed::from_int(if compact { 60 } else { 96 });
    let bottom_clear = Fixed::from_int(if compact { 52 } else { 76 });
    let x_frac = if vh > vw { 52 } else { 50 };
    x >= vw * Fixed::from_ratio(x_frac, 100) && y > top_clear && y < vh - bottom_clear
}

/// Keep samples and stick positions in full-canvas coordinates. Only the
/// thumb zones and the limits of the floating base move with the HUD.
fn controls(game: &Game) -> mirui::types::Rect {
    let area = crate::ui::safe_area::current();
    mirui::types::Rect::new(
        Fixed::from_int(area.left),
        Fixed::from_int(area.top),
        (game.input.viewport[0] - Fixed::from_int(area.left + area.right)).max(Fixed::ONE),
        (game.input.viewport[1] - Fixed::from_int(area.top + area.bottom)).max(Fixed::ONE),
    )
}

pub(crate) fn over_button(game: &Game, x: Fixed, y: Fixed) -> bool {
    game.input
        .touch_buttons
        .iter()
        .any(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h)
}

/// Apply one touch sample to `game`. Returns `true` when claimed by a cinematic,
/// the virtual joystick or the look-swipe control.
pub fn apply_sample(game: &mut Game, sample: TouchSample, now_ms: u64) -> bool {
    use crate::input::target::Tap;
    game.set_input_mode(InputMode::Touch);
    if sample.phase == TouchPhase::Down {
        game.skip_cine();
    }

    if !combat_input_enabled(game) {
        game.input.stick.tap = None;
        let had_move = game.input.stick.active;
        let had_aim = game.input.stick.aim_active;
        if had_move || had_aim || game.input.stick.look_pointer_id.is_some() {
            game.input.stick.clear();
            if had_move {
                game.input.stick.fade_ms = now_ms;
            }
            if had_aim {
                game.input.stick.aim_fade_ms = now_ms;
            }
        }
        return false;
    }

    let rect = controls(game);
    let (vw, vh) = (rect.w, rect.h);
    let compact = vw < Fixed::from_int(560) || vh < Fixed::from_int(540);
    let radius = Fixed::from_int(if compact { RADIUS_COMPACT } else { RADIUS_WIDE });
    let margin = Fixed::from_int(if compact {
        EDGE_MARGIN_COMPACT
    } else {
        EDGE_MARGIN_WIDE
    });

    let clamp_x = |x: Fixed| x.clamp(rect.x + margin, rect.x + (vw - margin).max(margin));
    let clamp_y = |y: Fixed| y.clamp(rect.y + margin, rect.y + (vh - margin).max(margin));
    match sample.phase {
        TouchPhase::Down => {
            // Skip taps must not start a hidden stick or look swipe. Keep
            // routing moves and releases for a thumb already on the screen.
            if game.cine.hides_hud() {
                return true;
            }
            let (x, y) = (sample.x - rect.x, sample.y - rect.y);
            if x < Fixed::ZERO || x >= vw || over_button(game, sample.x, sample.y) {
                return false;
            }
            if y >= Fixed::ZERO && y < vh {
                game.input.stick.tap = Some(Tap::begin(sample.id, sample.x, sample.y, now_ms));
            }
            if game.input.stick.pointer_id.is_none() && in_joystick_zone(x, y, vw, vh) {
                let ox = clamp_x(sample.x);
                let oy = clamp_y(sample.y);
                game.input.stick.active = true;
                game.input.stick.pointer_id = Some(sample.id);
                game.input.stick.origin = [ox, oy];
                game.input.stick.current = [ox, oy];
                game.input.stick.radius = radius;
                game.input.stick.axis = [Fixed::ZERO; 2];
                return true;
            }
            if game.fx.rig.third_person
                && game.input.stick.look_pointer_id.is_none()
                && in_look_zone(x, y, vw, vh)
            {
                game.input.stick.look_pointer_id = Some(sample.id);
                game.input.stick.look_last_x = sample.x;
                game.input.stick.look_dragging = false;
                return true;
            }
            if !game.fx.rig.third_person
                && game.input.stick.aim_pointer_id.is_none()
                && in_look_zone(x, y, vw, vh)
            {
                let ox = clamp_x(sample.x);
                let oy = clamp_y(sample.y);
                game.input.stick.aim_active = true;
                game.input.stick.aim_pointer_id = Some(sample.id);
                game.input.stick.aim_origin = [ox, oy];
                game.input.stick.aim_current = [ox, oy];
                game.input.stick.aim_radius = radius;
                game.input.stick.aim_axis = [Fixed::ZERO; 2];
                return true;
            }
            false
        }
        TouchPhase::Move => {
            Tap::cancel_drag(&mut game.input.stick.tap, sample.id, sample.x, sample.y);
            if game.input.stick.pointer_id == Some(sample.id) {
                let mut ox = game.input.stick.origin[0];
                let mut oy = game.input.stick.origin[1];
                let dx = sample.x - ox;
                let dy = sample.y - oy;
                let dist = (dx * dx + dy * dy).sqrt();
                let follow = radius * Fixed::from_ratio(FOLLOW_RATIO.0, FOLLOW_RATIO.1);
                if dist > follow && dist > Fixed::ZERO {
                    // Gently pull the floating base toward the dragging thumb.
                    let shift = dist - follow;
                    ox = clamp_x(ox + dx * shift / dist);
                    oy = clamp_y(oy + dy * shift / dist);
                    game.input.stick.origin = [ox, oy];
                }
                let dx = sample.x - ox;
                let dy = sample.y - oy;
                let dist = (dx * dx + dy * dy).sqrt();
                let deadzone = radius * Fixed::from_ratio(DEADZONE_RATIO.0, DEADZONE_RATIO.1);
                if dist > radius && dist > Fixed::ZERO {
                    game.input.stick.current = [ox + dx * radius / dist, oy + dy * radius / dist];
                } else {
                    game.input.stick.current = [sample.x, sample.y];
                }
                if dist <= deadzone || dist.is_zero() {
                    game.input.stick.axis = [Fixed::ZERO; 2];
                } else {
                    let span = (radius - deadzone).max(Fixed::ONE);
                    let mag = ((dist - deadzone) / span).clamp(Fixed::ZERO, Fixed::ONE);
                    // Screen +y is down; sim +y is up, so invert dy.
                    game.input.stick.axis = [dx * mag / dist, -(dy * mag / dist)];
                }
                return true;
            }
            if game.input.stick.aim_pointer_id == Some(sample.id) {
                let mut ox = game.input.stick.aim_origin[0];
                let mut oy = game.input.stick.aim_origin[1];
                let dx = sample.x - ox;
                let dy = sample.y - oy;
                let dist = (dx * dx + dy * dy).sqrt();
                let follow = radius * Fixed::from_ratio(FOLLOW_RATIO.0, FOLLOW_RATIO.1);
                if dist > follow && dist > Fixed::ZERO {
                    let shift = dist - follow;
                    ox = clamp_x(ox + dx * shift / dist);
                    oy = clamp_y(oy + dy * shift / dist);
                    game.input.stick.aim_origin = [ox, oy];
                }
                let dx = sample.x - ox;
                let dy = sample.y - oy;
                let dist = (dx * dx + dy * dy).sqrt();
                let deadzone = radius * Fixed::from_ratio(DEADZONE_RATIO.0, DEADZONE_RATIO.1);
                if dist > radius && dist > Fixed::ZERO {
                    game.input.stick.aim_current =
                        [ox + dx * radius / dist, oy + dy * radius / dist];
                } else {
                    game.input.stick.aim_current = [sample.x, sample.y];
                }
                if dist <= deadzone || dist.is_zero() {
                    game.input.stick.aim_axis = [Fixed::ZERO; 2];
                } else {
                    // Normalize to a crisp unit aim direction once past deadzone.
                    game.input.stick.aim_axis = [dx / dist, -(dy / dist)];
                }
                return true;
            }
            if game.input.stick.look_pointer_id == Some(sample.id) {
                let delta = sample.x - game.input.stick.look_last_x;
                game.input.stick.look_last_x = sample.x;
                let turn =
                    (delta / Fixed::from_int(LOOK_SENSITIVITY_PX)).clamp(-Fixed::ONE, Fixed::ONE);
                game.input.stick.look_turn =
                    (game.input.stick.look_turn + turn).clamp(-Fixed::ONE, Fixed::ONE);
                if game.input.stick.tap.is_none() || delta.abs() >= Fixed::from_int(4) {
                    game.input.stick.look_dragging = true;
                }
                return true;
            }
            false
        }
        TouchPhase::Up | TouchPhase::Cancel => {
            let tap = Tap::end(
                &mut game.input.stick.tap,
                sample.id,
                sample.x,
                sample.y,
                now_ms,
            );
            let mut claimed = sample.phase == TouchPhase::Up
                && tap.is_some()
                && !over_button(game, sample.x, sample.y)
                && crate::input::target::select(game, tap);
            if game.input.stick.pointer_id == Some(sample.id) {
                game.input.stick.active = false;
                game.input.stick.pointer_id = None;
                game.input.stick.axis = [Fixed::ZERO; 2];
                game.input.stick.fade_ms = now_ms;
                claimed = true;
            }
            if game.input.stick.aim_pointer_id == Some(sample.id) {
                game.input.stick.aim_active = false;
                game.input.stick.aim_pointer_id = None;
                game.input.stick.aim_axis = [Fixed::ZERO; 2];
                game.input.stick.aim_fade_ms = now_ms;
                claimed = true;
            }
            if game.input.stick.look_pointer_id == Some(sample.id) {
                game.input.stick.look_pointer_id = None;
                game.input.stick.look_turn = Fixed::ZERO;
                game.input.stick.look_dragging = false;
                claimed = true;
            }
            claimed
        }
    }
}

/// Drain all queued platform touch samples into `game`.
pub fn drain_into(game: &mut Game, now_ms: u64) {
    let mut had_touch_flag = false;
    QUEUE.with(|cell| {
        let mut q = cell.borrow_mut();
        if q.seen_touch {
            had_touch_flag = true;
            q.seen_touch = false;
        }
        while let Some(sample) = q.pop() {
            apply_sample(game, sample, now_ms);
        }
    });
    if had_touch_flag {
        game.set_input_mode(InputMode::Touch);
    }
}

/// Hint for whether a touch at `(x, y)` on a viewport `(vw, vh)` during live
/// combat should prevent browser default gestures / click synthesis.
pub fn should_capture_combat_touch(game: &Game, x: Fixed, y: Fixed) -> bool {
    if !combat_input_enabled(game) || over_button(game, x, y) {
        return false;
    }
    let rect = controls(game);
    let (vw, vh) = (rect.w, rect.h);
    let (x, y) = (x - rect.x, y - rect.y);
    x >= Fixed::ZERO && x < vw && (in_joystick_zone(x, y, vw, vh) || in_look_zone(x, y, vw, vh))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::core::i18n::Locale;
    use mirui::core::reactive::Signal;
    use mirui::prelude::App;

    fn test_game() -> Game {
        let mut app = App::headless(1280, 720);
        let save = crate::save::install(&mut app, None);
        let mut game = Game::new(Signal::new(Locale::ZhCn), save);
        game.start_run();
        game.input.viewport = [Fixed::from_int(1280), Fixed::from_int(720)];
        game
    }

    #[test]
    fn tap_selects_on_both_cameras_without_stealing_a_stick_or_hud_press() {
        use crate::sim::{BossNode, BossNodeKind, RunMode};
        use mirui::types::Rect;
        let mut app = App::headless(1280, 720);
        let save = crate::save::install(&mut app, None);
        let mut g = Game::new(Signal::new(Locale::ZhCn), save);
        g.set_mode(RunMode::Classic);
        g.start_run();
        g.cine = crate::model::Cine::None;
        let f = Fixed::from_int;
        let (x, y) = (g.sim.player.x, g.sim.player.y);
        let n = BossNode {
            active: true,
            kind: BossNodeKind::GoldStickyNote,
            x: x + f(115),
            y: y + f(128),
            radius: f(20),
            hp: f(1),
            max_hp: f(1),
            ..BossNode::default()
        };
        g.sim.boss_arena.nodes[0] = n;
        g.fx.view_rect = Rect::new(f(0), f(0), f(1280), f(720));
        g.fx.follow([x, f(0), y], [f(300), f(200)], [f(1600), f(1000)], 16);
        for third in [false, true] {
            g.fx.rig.restore(third, Fixed::PI / 2);
            let p = crate::view::arena::camera::project(
                g.fx.camera(),
                g.fx.view_rect,
                [n.x, n.radius, n.y],
            )
            .unwrap();
            let thumb = TouchSample {
                phase: TouchPhase::Down,
                id: 1,
                x: f(155),
                y: f(400),
            };
            assert!(apply_sample(&mut g, thumb, 0));
            let down = TouchSample {
                phase: TouchPhase::Down,
                id: 2,
                x: p.x,
                y: p.y,
            };
            let up = TouchSample {
                phase: TouchPhase::Up,
                ..down
            };
            for swipe in [true, false] {
                apply_sample(&mut g, down, 100);
                if swipe {
                    apply_sample(
                        &mut g,
                        TouchSample {
                            phase: TouchPhase::Move,
                            x: p.x + f(30),
                            ..down
                        },
                        130,
                    );
                }
                apply_sample(&mut g, up, 175);
                assert_eq!(
                    g.sim.focus_spot().is_some(),
                    !swipe,
                    "camera={third} target={p:?}"
                );
                assert_eq!(g.input.stick.pointer_id, Some(1));
            }
            g.sim.focus = None;
            g.input.touch_buttons[0] = Rect::new(p.x - f(10), p.y - f(10), f(20), f(20));
            apply_sample(&mut g, down, 300);
            apply_sample(&mut g, up, 350);
            assert!(g.sim.focus.is_none());
            g.input.touch_buttons[0] = Rect::ZERO;
            apply_sample(&mut g, down, 400);
            apply_sample(&mut g, up, 800);
            assert!(g.sim.focus.is_none());
            apply_sample(
                &mut g,
                TouchSample {
                    phase: TouchPhase::Up,
                    ..thumb
                },
                920,
            );
        }
    }

    #[test]
    fn tapping_a_visible_shutter_only_marks_it_and_a_swipe_does_nothing() {
        use crate::sim::{RunMode, TOWER_TILE, focus::Target};
        use mirui::types::Rect;
        let mut app = App::headless(852, 393);
        let save = crate::save::install(&mut app, None);
        let mut g = Game::new(Signal::new(Locale::ZhCn), save);
        g.set_mode(RunMode::Tower);
        g.start_run();
        g.cine = crate::model::Cine::None;
        let f = Fixed::from_int;
        let ctr = |i: usize| f(i as i32 * TOWER_TILE + TOWER_TILE / 2);
        let (host, (c, r), (a, b)) = g.sim.tower.vault_entrance().unwrap();
        let room = &mut g.sim.tower.rooms[usize::from(host)];
        room.cleared = true;
        room.entered = true;
        room.discovered = true;
        g.sim.tower.current_room = host;
        let (x, z) = (ctr(a), ctr(b));
        (g.sim.player.x, g.sim.player.y) = (x, z);
        let facing = Fixed::atan2(ctr(r) - z, ctr(c) - x);
        g.input.viewport = [f(852), f(393)];
        g.fx.view_rect = Rect::new(f(0), f(0), f(852), f(393));
        let (w, h) = g.sim.world_bounds();
        g.fx.follow([x, f(0), z], [f(300), f(180)], [w, h], 16);
        for third in [false, true] {
            g.fx.rig.restore(third, facing);
            let p = crate::view::arena::camera::project(
                g.fx.camera(),
                g.fx.view_rect,
                [ctr(c), f(if third { 22 } else { 12 }), ctr(r)],
            )
            .unwrap();
            let down = TouchSample {
                phase: TouchPhase::Down,
                id: 2,
                x: p.x,
                y: p.y,
            };
            for dx in [36, 0] {
                g.sim.focus = None;
                apply_sample(&mut g, down, 100);
                apply_sample(
                    &mut g,
                    TouchSample {
                        phase: TouchPhase::Up,
                        x: p.x + f(dx),
                        ..down
                    },
                    165,
                );
                assert_eq!(
                    g.sim.focus.map(|m| m.target),
                    (dx == 0).then_some(Target::Gate(c, r)),
                    "3D={third} at {p:?}"
                );
                assert!(!g.sim.tower.vault_unlocked);
                assert!(g.sim.tower.vault_lockdown_timer.is_zero());
            }
        }
    }

    #[test]
    fn skip_taps_do_not_steer_and_cutscenes_still_accept_releases() {
        use crate::data::EnemyId;
        use crate::model::Cine;
        let mut game = test_game();
        let down = TouchSample {
            phase: TouchPhase::Down,
            id: 1,
            x: Fixed::from_int(220),
            y: Fixed::from_int(400),
        };
        let boss = EnemyId::Butcher;
        game.cine = Cine::BossIntro { boss, major: true };
        game.cine_ms = 0;
        game.cine_len_ms = 1000;
        assert!(apply_sample(&mut game, down, 100));
        assert!(game.cine_ms > 0);
        assert!(!game.input.stick.active);
        game.cine = Cine::PhaseBeat { boss, phase: 2 };
        assert!(apply_sample(&mut game, down, 200));
        assert!(game.input.stick.active);
        game.cine = Cine::BossDeath { boss };
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Up,
                ..down
            },
            300
        ));
        assert!(!game.input.stick.active);
        assert!(apply_sample(&mut game, down, 400));
        assert!(!game.input.stick.active);
    }

    #[test]
    fn floating_joystick_tracks_drag_and_releases_cleanly() {
        let mut game = test_game();
        let down = TouchSample {
            phase: TouchPhase::Down,
            id: 1,
            x: Fixed::from_int(220),
            y: Fixed::from_int(400),
        };
        assert!(apply_sample(&mut game, down, 100));
        assert!(game.input.stick.active);
        assert_eq!(game.input_mode, InputMode::Touch);

        // Drag up-right: screen -y becomes sim +y.
        let drag = TouchSample {
            phase: TouchPhase::Move,
            id: 1,
            x: Fixed::from_int(260),
            y: Fixed::from_int(360),
        };
        assert!(apply_sample(&mut game, drag, 116));
        let mv = game.input.move_input();
        assert!(mv.x > Fixed::ZERO && mv.y > Fixed::ZERO);

        let up = TouchSample {
            phase: TouchPhase::Up,
            id: 1,
            x: Fixed::from_int(260),
            y: Fixed::from_int(360),
        };
        assert!(apply_sample(&mut game, up, 150));
        assert!(!game.input.stick.active);
        assert_eq!(game.input.move_input().x, Fixed::ZERO);
        assert_eq!(game.input.move_input().y, Fixed::ZERO);
    }

    #[test]
    fn cutout_rejects_new_drags_and_clamps_stick_in_canvas_coordinates() {
        let mut game = test_game();
        crate::ui::safe_area::publish((1280, 720), [0, 0, 32, 80]);
        let down = TouchSample {
            phase: TouchPhase::Down,
            id: 1,
            x: Fixed::from_int(60),
            y: Fixed::from_int(400),
        };
        assert!(!should_capture_combat_touch(&game, down.x, down.y));
        assert!(!apply_sample(&mut game, down, 100));
        let inside = TouchSample {
            x: Fixed::from_int(90),
            ..down
        };
        assert!(should_capture_combat_touch(&game, inside.x, inside.y));
        assert!(apply_sample(&mut game, inside, 110));
        assert_eq!(
            game.input.stick.origin[0],
            Fixed::from_int(80 + EDGE_MARGIN_WIDE)
        );
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Up,
                ..down
            },
            120
        ));
        assert!(!game.input.stick.active);
        crate::ui::safe_area::publish((1280, 720), [0; 4]);
    }

    #[test]
    fn top_hud_touches_pass_through_to_buttons() {
        let mut game = test_game();
        let hud_tap = TouchSample {
            phase: TouchPhase::Down,
            id: 2,
            x: Fixed::from_int(100),
            y: Fixed::from_int(30),
        };
        assert!(!apply_sample(&mut game, hud_tap, 100));
        assert!(!game.input.stick.active);
    }

    #[test]
    fn right_half_floating_aim_stick_steers_bullets_independently_of_move_stick() {
        use crate::data::{EnemyId, WeaponId};
        use crate::sim::{AiState, RunMode};
        let mut app = App::headless(1280, 720);
        let save = crate::save::install(&mut app, None);
        let mut game = Game::new(Signal::new(Locale::ZhCn), save);
        game.set_mode(RunMode::Classic);
        game.select_weapon(WeaponId::ShortArrow);
        game.start_run();
        game.cine = crate::model::Cine::None;
        game.input.viewport = [Fixed::from_int(1280), Fixed::from_int(720)];

        let f = Fixed::from_int;
        // Put an enemy WEST of the player while we manually steer bullets EAST!
        game.sim.enemies.clear();
        let (px, py) = (game.sim.player.x, game.sim.player.y);
        game.sim.spawn_enemy(EnemyId::Tank, px - f(120), py, false);
        game.sim.enemies[0].state = AiState::Chase;
        game.sim.weapons[0].cooldown = Fixed::ZERO;
        game.sim.projectiles.clear();

        // Touch 1 on left half walks left; Touch 2 on right half aims right (+x) & slightly up (+y).
        assert!(should_capture_combat_touch(&game, f(960), f(400)));
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Down,
                id: 1,
                x: f(220),
                y: f(400)
            },
            100,
        ));
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Move,
                id: 1,
                x: f(170),
                y: f(400)
            },
            110,
        ));
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Down,
                id: 2,
                x: f(960),
                y: f(400)
            },
            115,
        ));
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Move,
                id: 2,
                x: f(1010),
                y: f(385)
            },
            125,
        ));
        assert!(game.input.stick.active);
        assert!(game.input.stick.aim_active);
        assert!(game.input.move_input().x < Fixed::ZERO);
        let aim = game
            .held_aim()
            .expect("touch right stick should produce held_aim");
        assert!(aim.x > Fixed::ZERO && aim.y > Fixed::ZERO);

        // Fire one sim step: bullets MUST fly eastward along the manual aim vector, NOT backward at the west enemy!
        let aim_in = crate::sim::AimInput::Steer(aim);
        game.sim.update_weapons(crate::sim::FIXED_DT, aim_in);
        let shot = game
            .sim
            .projectiles
            .iter()
            .find(|p| p.from_player)
            .expect("twin-stick aim should free-fire along dragged vector");
        assert!(
            shot.vx > Fixed::ZERO && shot.vy > Fixed::ZERO,
            "shot should follow right-stick east-up vector, got ({}, {})",
            shot.vx,
            shot.vy
        );

        // Releasing right stick clears manual aim cleanly while keeping left move stick alive.
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Up,
                id: 2,
                x: f(1010),
                y: f(385)
            },
            150,
        ));
        assert!(!game.input.stick.aim_active);
        assert!(game.held_aim().is_none());
        assert!(game.input.stick.active);
    }

    #[test]
    fn third_person_right_swipe_turns_camera_and_steers_forward() {
        let mut game = test_game();
        game.cine = crate::model::Cine::None;
        game.fx.rig.restore(true, Fixed::ZERO);
        let f = Fixed::from_int;
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Down,
                id: 7,
                x: f(960),
                y: f(400)
            },
            100,
        ));
        assert!(
            game.held_aim().is_none(),
            "initial touch down before drag should not fire"
        );
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Move,
                id: 7,
                x: f(992),
                y: f(400)
            },
            120,
        ));
        assert!(game.input.stick.look_turn > Fixed::ZERO);
        let aim = game
            .held_aim()
            .expect("active 3D look drag should steer forward");
        assert_eq!((aim.x, aim.y), (Fixed::ZERO, Fixed::ONE));
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Up,
                id: 7,
                x: f(992),
                y: f(400)
            },
            160,
        ));
        assert!(game.held_aim().is_none());
    }
}
