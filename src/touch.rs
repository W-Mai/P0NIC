//! Multi-touch floating virtual-joystick and 3D look-swipe router.
//!
//! Playfield `PointerDown`/`PointerMove`/`PointerUp`/`PointerCancel` handlers
//! feed logical-pixel touch samples directly into [`apply_sample`], relying on
//! `mirui`'s native hit-testing and per-pointer `RawPointerCapture` to keep
//! HUD buttons and multi-touch thumbs cleanly isolated.

use mirui::types::Fixed;

use crate::input::{InputMode, combat_input_enabled};
use crate::model::Game;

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
/// Pixels of horizontal right-half drag that equal full turn speed for legacy callers.
const LOOK_SENSITIVITY_PX: i32 = 12;
/// Direct 1:1 touch look-swipe sensitivity in degrees per logical pixel.
/// Portrait/compact phones (~180px right-half width) turn ~110° in one swipe;
/// landscape/wide screens turn ~90° across ~200px without dt throttling.
const LOOK_DEG_PER_PX_COMPACT: (i32, i32) = (62, 100);
const LOOK_DEG_PER_PX_WIDE: (i32, i32) = (45, 100);
/// Per-tick cap on direct touch look degrees so synthetic jumps stay smooth.
const LOOK_MAX_STEP_DEG: i32 = 45;
/// Extra ergonomic hit margin around the cyan aim joystick anchor in 3D mode.
const AIM_HIT_PAD_PX: i32 = 16;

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

/// Resting centre and ring radius `(cx, cy, radius)` of the right-side 360°
/// cyan Aim Joystick in canvas coordinates (matching `VirtualJoystick`).
/// Shared by rendering (`ui::touch_hud`) and 3D hit-testing (`touch::apply_sample`)
/// so the visual anchor and touch zone stay pixel-identical across every screen size.
pub fn aim_anchor(rect: mirui::types::Rect, has_active_artifact: bool) -> (Fixed, Fixed, Fixed) {
    let compact = crate::ui::widgets::is_compact(rect.w);
    let portrait = rect.h > rect.w;
    let short_land = !portrait && rect.h < Fixed::from_int(500);
    let r = Fixed::from_int(if compact || short_land { 28 } else { 36 });
    let right_inset = if compact {
        62
    } else if short_land {
        68
    } else {
        92
    };
    let ax = rect.x + rect.w - Fixed::from_int(right_inset);
    let bottom_offset = if portrait {
        if has_active_artifact { 238 } else { 182 }
    } else if short_land {
        if compact { 180 } else { 204 }
    } else if compact {
        156
    } else {
        210
    };
    let top_min = rect.y + Fixed::from_int(if compact || short_land { 84 } else { 120 });
    let ay = (rect.y + rect.h - Fixed::from_int(bottom_offset)).max(top_min);
    (ax, ay, r)
}

/// Whether a canvas-space touch lands on the dedicated 360° Aim Joystick anchor
/// in 3D mode (generous ergonomic hit circle, staying well clear of open look-swipe).
pub fn in_aim_anchor(
    px: Fixed,
    py: Fixed,
    rect: mirui::types::Rect,
    has_active_artifact: bool,
) -> bool {
    let (ax, ay, r) = aim_anchor(rect, has_active_artifact);
    let hit_r = r + Fixed::from_int(AIM_HIT_PAD_PX);
    let dx = px - ax;
    let dy = py - ay;
    dx * dx + dy * dy <= hit_r * hit_r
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
            if x < Fixed::ZERO || x >= vw {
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
            if game.fx.rig.third_person {
                // Dedicated 360° cyan aim stick on the right side lets 3D mobile
                // players force-aim in ANY direction without hijacking camera look.
                if game.input.stick.aim_pointer_id.is_none()
                    && in_aim_anchor(sample.x, sample.y, rect, game.hud.active_artifact.is_some())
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
                if game.input.stick.look_pointer_id.is_none() && in_look_zone(x, y, vw, vh) {
                    game.input.stick.look_pointer_id = Some(sample.id);
                    game.input.stick.look_last_x = sample.x;
                    game.input.stick.look_pos = [sample.x, sample.y];
                    game.input.stick.look_dragging = false;
                    return true;
                }
            } else if game.input.stick.aim_pointer_id.is_none() && in_look_zone(x, y, vw, vh) {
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
                game.input.stick.look_pos = [sample.x, sample.y];
                let deg_per_px = if compact {
                    Fixed::from_ratio(LOOK_DEG_PER_PX_COMPACT.0, LOOK_DEG_PER_PX_COMPACT.1)
                } else {
                    Fixed::from_ratio(LOOK_DEG_PER_PX_WIDE.0, LOOK_DEG_PER_PX_WIDE.1)
                };
                let max_step = Fixed::from_int(LOOK_MAX_STEP_DEG);
                game.input.stick.look_delta_deg = (game.input.stick.look_delta_deg
                    + delta * deg_per_px)
                    .clamp(-max_step, max_step);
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
                game.input.stick.look_delta_deg = Fixed::ZERO;
                game.input.stick.look_dragging = false;
                claimed = true;
            }
            claimed
        }
    }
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
        assert!(!apply_sample(&mut game, down, 100));
        let inside = TouchSample {
            x: Fixed::from_int(90),
            ..down
        };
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
    fn third_person_right_swipe_turns_camera_directly_and_aim_stick_steers_360() {
        let mut game = test_game();
        game.cine = crate::model::Cine::None;
        game.fx.rig.restore(true, Fixed::ZERO);
        let f = Fixed::from_int;

        // 1. Swiping the open right playfield produces direct 1:1 angular turn
        // without hijacking auto-aim (`held_aim()` stays `None`).
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Down,
                id: 7,
                x: f(960),
                y: f(360)
            },
            100,
        ));
        assert!(game.input.stick.look_pointer_id == Some(7));
        assert!(game.held_aim().is_none());
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Move,
                id: 7,
                x: f(1040),
                y: f(360)
            },
            120,
        ));
        // 80px * 0.45 deg/px = 36° direct turn in one swipe (not 2.3°/frame!).
        assert!(
            game.input.stick.look_delta_deg >= f(30),
            "expected smooth 1:1 3D camera turn, got {} deg",
            game.input.stick.look_delta_deg
        );
        assert!(
            game.held_aim().is_none(),
            "3D camera look swipe must not hijack auto-aim"
        );
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Up,
                id: 7,
                x: f(1040),
                y: f(360)
            },
            160,
        ));
        assert!(game.input.stick.look_pointer_id.is_none());

        // 2. Touching the dedicated cyan Aim Joystick anchor in 3D gives independent
        // 360° manual aim without rotating the camera.
        let rect = controls(&game);
        let (ax, ay, _) = aim_anchor(rect, game.hud.active_artifact.is_some());
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Down,
                id: 8,
                x: ax,
                y: ay,
            },
            200,
        ));
        assert!(game.input.stick.aim_active);
        assert!(game.input.stick.look_pointer_id.is_none());
        // Drag left-down on the 3D aim stick: steers independently in 360°.
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Move,
                id: 8,
                x: ax - f(40),
                y: ay + f(20),
            },
            220,
        ));
        let aim = game
            .held_aim()
            .expect("3D aim joystick should produce 360° held_aim");
        assert!(aim.x < Fixed::ZERO && aim.y < Fixed::ZERO);
        assert_eq!(game.input.stick.look_delta_deg, Fixed::ZERO);
        assert!(apply_sample(
            &mut game,
            TouchSample {
                phase: TouchPhase::Up,
                id: 8,
                x: ax - f(40),
                y: ay + f(20),
            },
            260,
        ));
        assert!(!game.input.stick.aim_active);
        assert!(game.held_aim().is_none());
    }
}
