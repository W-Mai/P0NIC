//! Full-resolution vector effects, painted above the voxel stage: hazards,
//! pickups, projectiles, enemy / boss health bars, hit sparks, shockwave rings,
//! chain lightning, damage numbers and screen flashes. Reads persistent entities
//! from the simulation and transient effects from `Fx`; no per-frame allocation.

use mirui::prelude::*;
use mirui::render::command::DrawCommand;
use mirui::render::font::{Font, FontManager, FontToken};
use mirui::text::{FlowPoint, GlyphId, PositionedGlyph};
use mirui_sprite_stack::Camera;

use crate::model::{Game, fixed};
use crate::sim::{HazardKind, PickupKind, ProjStyle};
use crate::view::arena::camera::{project, project_camera_space, to_camera};
use crate::view::arena::paint::ArenaPainter;
use crate::view::models::{self, ModelKind};

#[component]
pub struct ArenaEffects {
    pub game: model!(Game),
}

#[view(component = ArenaEffects, invalidation = Visual)]
pub fn paint_effects(
    game: model!(component.game, watch(revision)),
    fonts: res!(FontManager),
    paint: paint!(),
) {
    let view = paint.rect();
    let cam = game.fx.camera();
    let font = fonts.resolve(FontToken::Default.cache_key());
    let mut p = ArenaPainter::new(paint);

    hazards(&mut p, cam, view, &game.sim);
    pickups(&mut p, cam, view, &game.sim);
    projectiles(&mut p, cam, view, &game.sim);
    health_bars(&mut p, cam, view, &game.sim, &game.fx);
    sparks(&mut p, cam, view, &game.fx);
    rings(&mut p, cam, view, &game.fx);
    chains(&mut p, cam, view, &game.fx);
    numbers(&mut p, cam, view, &game.fx, &font);
    flashes(&mut p, view, &game.fx);
}

/// Widget-pixel radius of a world radius at a stage point: the scale at that
/// depth, so the size follows perspective and never the camera's heading.
fn radius_px(cam: Camera, view: Rect, base: [Fixed; 3], r: Fixed) -> Fixed {
    let [right, up, depth] = to_camera(cam, base);
    match project_camera_space(cam, view, right, up, depth) {
        Some((_, scale)) => (r * scale).max(Fixed::ONE),
        None => r.max(Fixed::ONE),
    }
}

fn on_screen(view: Rect, pt: Point) -> bool {
    let m = Fixed::from_int(96);
    pt.x >= view.x - m
        && pt.x <= view.x + view.w + m
        && pt.y >= view.y - m
        && pt.y <= view.y + view.h + m
}

fn hazards(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, sim: &crate::sim::Sim) {
    for hazard in &sim.hazards {
        let base = [fixed(hazard.x), Fixed::ZERO, fixed(hazard.y)];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let r = radius_px(cam, view, base, fixed(hazard.radius));
        let progress = if hazard.total > Fixed::ZERO {
            (Fixed::ONE - hazard.delay / hazard.total).clamp(Fixed::ZERO, Fixed::ONE)
        } else {
            Fixed::ONE
        };
        let color = match hazard.kind {
            HazardKind::Spawn(_, elite) => {
                if elite {
                    Color::rgba(220, 120, 240, 150)
                } else {
                    Color::rgba(230, 90, 80, 140)
                }
            }
            HazardKind::Explosion => Color::rgba(255, 160, 70, 160),
            HazardKind::Slam => Color::rgba(200, 160, 90, 150),
            HazardKind::Spore => Color::rgba(150, 220, 120, 140),
            HazardKind::BossRing => Color::rgba(220, 120, 240, 170),
        };
        p.ring(center, r, color, Fixed::from_int(2));
        p.disc(center, r * progress, Color { a: 50, ..color });
    }
}

fn pickups(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, sim: &crate::sim::Sim) {
    for pickup in &sim.pickups {
        let bob = Fixed::sin_rad(pickup.age * Fixed::from_int(4)) * Fixed::from_int(2);
        let base = [fixed(pickup.x), bob, fixed(pickup.y)];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let (color, r) = match pickup.kind {
            PickupKind::Material => (Color::rgb(140, 215, 250), fixed(5.0)),
            PickupKind::Health => (Color::rgb(140, 230, 150), fixed(6.0)),
            PickupKind::Crate => (Color::rgb(240, 200, 120), fixed(8.0)),
        };
        let rp = radius_px(cam, view, base, r);
        p.disc(center, rp + Fixed::ONE, Color::rgba(10, 8, 12, 120));
        p.disc(center, rp, color);
    }
}

fn projectile_color(style: ProjStyle, from_player: bool) -> Color {
    if !from_player {
        return Color::rgb(240, 110, 110);
    }
    match style {
        ProjStyle::Fireball => Color::rgb(255, 160, 70),
        ProjStyle::IceShard => Color::rgb(150, 220, 250),
        ProjStyle::Spark | ProjStyle::Bolt => Color::rgb(250, 240, 150),
        ProjStyle::Orb | ProjStyle::BossOrb => Color::rgb(200, 150, 250),
        ProjStyle::Spore | ProjStyle::Venom => Color::rgb(160, 220, 120),
        ProjStyle::Grenade => Color::rgb(220, 200, 140),
        _ => Color::rgb(255, 235, 170),
    }
}

fn projectiles(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, sim: &crate::sim::Sim) {
    for proj in &sim.projectiles {
        let base = [fixed(proj.x), fixed(6.0), fixed(proj.y)];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let color = projectile_color(proj.style, proj.from_player);
        let r = radius_px(cam, view, base, fixed(proj.radius));
        // Motion streak.
        let tail = [
            proj.x - proj.vx * Fixed::from_ratio(3, 100),
            fixed(6.0),
            proj.y - proj.vy * Fixed::from_ratio(3, 100),
        ];
        if let Some(t) = project(cam, view, tail) {
            p.line(t, center, Color { a: 130, ..color }, r);
        }
        p.disc(center, r + Fixed::ONE, Color::rgba(10, 8, 12, 140));
        p.disc(center, r, color);
        if proj.crit {
            p.ring(
                center,
                r + Fixed::from_int(2),
                Color::rgb(255, 255, 255),
                Fixed::ONE,
            );
        }
    }
}

/// Health bars for exactly the actors that have a live stage member this frame
/// (the same `fx.visible` list the ground shadows and the reconcile use), so a
/// bar never floats over an actor with no voxel.
fn health_bars(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    sim: &crate::sim::Sim,
    fx: &crate::view::arena::Fx,
) {
    for &uid in &fx.visible[..fx.visible_count] {
        if uid == crate::view::arena::stage::PLAYER_UID {
            continue;
        }
        let Some(enemy) = sim.enemies.iter().find(|e| e.uid == uid && e.alive) else {
            continue;
        };
        if enemy.hp >= enemy.max_hp {
            continue;
        }
        // Model top in world units (layers * cell size); +y projects up, so the
        // bar sits a few pixels above the projected top, clamped to the viewport.
        let model = models::model(ModelKind::Enemy(enemy.kind));
        let head = Fixed::from_int(i32::from(model.layers))
            * Fixed::from_ratio(model.stack.spacing_q8(), 256);
        let base = [fixed(enemy.x), head, fixed(enemy.y)];
        let Some(top) = project(cam, view, base) else {
            continue;
        };
        // Skip actors whose body the stage culls above the frame (no voxel).
        if top.y < view.y - Fixed::from_int(16) {
            continue;
        }
        let boss = enemy.kind.def().boss;
        let w = radius_px(cam, view, base, fixed(enemy.radius)) * 2;
        let w = if boss {
            w * 2
        } else {
            w.max(Fixed::from_int(18))
        };
        let h = if boss {
            Fixed::from_int(6)
        } else {
            Fixed::from_int(3)
        };
        let frac = (enemy.hp / enemy.max_hp).clamp(Fixed::ZERO, Fixed::ONE);
        let gap = Fixed::from_int(4);
        let y = (top.y - gap - h).max(view.y + Fixed::from_int(2));
        let x = (top.x - w / 2)
            .max(view.x + Fixed::from_int(2))
            .min(view.x + view.w - w - Fixed::from_int(2));
        let area = Rect::new(x, y, w, h);
        p.fill(area, Color::rgba(12, 10, 14, 200), Fixed::ONE);
        p.fill(
            Rect::new(area.x, area.y, w * frac, h),
            if boss {
                Color::rgb(220, 120, 240)
            } else {
                Color::rgb(230, 90, 80)
            },
            Fixed::ONE,
        );
    }
}

fn sparks(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    for (pos, t, color) in fx.sparks() {
        let base = [pos.x, fixed(4.0), pos.y];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let alpha = (t * 255).to_int().clamp(0, 255) as u8;
        p.disc(
            center,
            Fixed::from_int(2) * t + Fixed::ONE,
            Color { a: alpha, ..color },
        );
    }
}

fn rings(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    for (pos, radius, t, color) in fx.rings() {
        let base = [pos.x, Fixed::ZERO, pos.y];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let rp = radius_px(cam, view, base, radius);
        let grow = Fixed::ONE + (Fixed::ONE - t) * Fixed::from_ratio(3, 10);
        let alpha = (t * 220).to_int().clamp(0, 255) as u8;
        p.ring(
            center,
            rp * grow,
            Color { a: alpha, ..color },
            Fixed::from_int(2),
        );
    }
}

fn chains(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, fx: &crate::view::arena::Fx) {
    for (a, b, life) in fx.chains() {
        let (Some(a), Some(b)) = (
            project(cam, view, [a.x, fixed(8.0), a.y]),
            project(cam, view, [b.x, fixed(8.0), b.y]),
        ) else {
            continue;
        };
        let alpha = (life * 5 * 255).to_int().clamp(0, 255) as u8;
        p.line(a, b, Color::rgba(180, 220, 255, alpha), Fixed::from_int(2));
    }
}

fn numbers(
    p: &mut ArenaPainter<'_, '_>,
    cam: Camera,
    view: Rect,
    fx: &crate::view::arena::Fx,
    font: &Font,
) {
    for number in fx.numbers() {
        let base = [number.x, fixed(20.0), number.y];
        let Some(center) = project(cam, view, base) else {
            continue;
        };
        if !on_screen(view, center) {
            continue;
        }
        let t = number.life / number.total;
        let alpha = (t * 255).to_int().clamp(0, 255) as u8;
        let color = if number.heal {
            Color::rgb(150, 235, 160)
        } else if number.crit {
            Color::rgb(255, 210, 90)
        } else {
            Color::rgb(245, 240, 235)
        };
        let mut buf = [0u8; 12];
        let len = fmt_int(number.value, &mut buf);
        let text = core::str::from_utf8(&buf[..len]).unwrap_or("0");
        let mut glyphs = [PositionedGlyph::new(GlyphId::new(0), FlowPoint { x: 0, y: 0 }); 8];
        let mut count = 0;
        let mut width = Fixed::ZERO;
        for ch in text.chars() {
            let Some(id) = font.map_char(ch) else {
                continue;
            };
            let advance = font.glyph_advance(id, font.size).unwrap_or(Fixed::ZERO);
            if count == glyphs.len() {
                break;
            }
            glyphs[count] = PositionedGlyph::new(
                id,
                FlowPoint {
                    x: width.to_bits(),
                    y: 0,
                },
            );
            count += 1;
            width += advance;
        }
        if count > 0 {
            p.draw(&DrawCommand::GlyphRun {
                pos: Point::new(center.x - width / 2, center.y),
                transform: p.transform(),
                glyphs: &glyphs[..count],
                font,
                color: Color { a: alpha, ..color },
                opa: alpha,
            });
        }
    }
}

fn flashes(p: &mut ArenaPainter<'_, '_>, view: Rect, fx: &crate::view::arena::Fx) {
    if fx.hurt > Fixed::ZERO {
        let a = (fx.hurt * 90).to_int().clamp(0, 255) as u8;
        p.fill(view, Color::rgba(200, 40, 40, a), Fixed::ZERO);
    }
    if fx.level > Fixed::ZERO {
        let a = (fx.level * 70).to_int().clamp(0, 255) as u8;
        p.fill(view, Color::rgba(250, 220, 120, a), Fixed::ZERO);
    }
}

fn fmt_int(mut value: i32, buf: &mut [u8; 12]) -> usize {
    let neg = value < 0;
    if neg {
        value = value.saturating_neg();
    }
    let mut tmp = [0u8; 12];
    let mut n = 0;
    if value == 0 {
        tmp[0] = b'0';
        n = 1;
    }
    while value > 0 && n < 12 {
        tmp[n] = b'0' + (value % 10) as u8;
        value /= 10;
        n += 1;
    }
    let mut len = 0;
    if neg {
        buf[0] = b'-';
        len = 1;
    }
    for i in (0..n).rev() {
        buf[len] = tmp[i];
        len += 1;
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::arena::camera::camera;

    fn view() -> Rect {
        Rect::new(
            Fixed::ZERO,
            Fixed::ZERO,
            Fixed::from_int(1280),
            Fixed::from_int(720),
        )
    }

    fn third_person(yaw: i32) -> Camera {
        Camera {
            center: [Fixed::ZERO, Fixed::from_int(60), Fixed::ZERO],
            yaw: Fixed::from_int(yaw),
            pitch: Fixed::from_int(40),
            scale: Fixed::from_int(2),
            focal_distance: Some(Fixed::from_int(400)),
            range: Fixed::from_int(460),
        }
    }

    /// A pickup a fixed distance ahead of the camera, wherever it is turned.
    fn ahead(yaw: i32, reach: i32) -> [Fixed; 3] {
        let (s, c) = (
            Fixed::sin_deg(Fixed::from_int(yaw)),
            Fixed::cos_deg(Fixed::from_int(yaw)),
        );
        [
            s * Fixed::from_int(reach),
            Fixed::ZERO,
            c * Fixed::from_int(reach),
        ]
    }

    #[test]
    fn radius_follows_depth_not_heading() {
        let r = fixed(5.0);
        let mut sizes = [Fixed::ZERO; 4];
        for (slot, yaw) in [0, 45, 90, 135].into_iter().enumerate() {
            sizes[slot] = radius_px(third_person(yaw), view(), ahead(yaw, 100), r);
        }
        for size in sizes {
            assert!(
                (size - sizes[0]).abs() <= Fixed::from_ratio(1, 16),
                "a pickup at one depth changed size with the heading: {sizes:?}"
            );
        }
        assert!(sizes[0] > Fixed::from_int(2), "collapsed to a dot");
    }

    #[test]
    fn nearer_pickups_are_larger() {
        let r = fixed(5.0);
        let cam = third_person(30);
        let near = radius_px(cam, view(), ahead(30, 60), r);
        let far = radius_px(cam, view(), ahead(30, 220), r);
        assert!(near > far, "near {near} should exceed far {far}");
    }

    #[test]
    fn top_down_radius_is_the_projected_width() {
        let cam = camera([Fixed::ZERO, Fixed::ZERO, Fixed::ZERO]);
        let base = [Fixed::from_int(120), Fixed::ZERO, Fixed::from_int(-80)];
        let r = fixed(6.0);
        let a = project(cam, view(), base).expect("base on screen");
        let b = project(cam, view(), [base[0] + r, base[1], base[2]]).expect("edge on screen");
        let width = (b.x - a.x).abs();
        assert!((radius_px(cam, view(), base, r) - width).abs() <= Fixed::from_ratio(1, 16));
    }
}
