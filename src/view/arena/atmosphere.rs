//! Lightweight 36-mote zero-alloc per-floor ambient particle system (8 biomes).

use mirui::prelude::*;
use mirui_sprite_stack::Camera;

use crate::view::arena::paint::ArenaPainter;

pub const AMBIENT_MOTES: usize = 36;
pub const CLASSIC_MOTES: usize = 20;
pub const MAX_ALPHA: u8 = 96;
pub const CLASSIC_MAX_ALPHA: u8 = 60;
pub const WRAP_SPAN: i32 = 1024;
const SPAN_BITS: i32 = WRAP_SPAN << 8;

pub const BIOME_CLASSIC: u8 = 0;
pub const BIOME_OFFICE_1F: u8 = 1;
pub const BIOME_SERVER_2F: u8 = 2;
pub const BIOME_PANTRY_3F: u8 = 3;
pub const BIOME_PENTHOUSE_4F: u8 = 4;
pub const BIOME_NASDAQ_5F: u8 = 5;
pub const BIOME_VOID_404: u8 = 6;
pub const BIOME_MONOLITH_B2: u8 = 7;
pub const BIOME_COUNT: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AmbientMote {
    /// Wrapped position in `[0, WRAP_SPAN)` mapped cleanly across the arena viewport.
    pub x: Fixed,
    pub y: Fixed,
    /// Drift velocity in wrap-space units per second.
    pub vx: Fixed,
    pub vy: Fixed,
    /// Animation phase (`0..360` deg) for sway, steam curl, and glitch flicker.
    pub phase: u16,
    /// Deterministic per-mote variant (`0..4`) choosing tint & size.
    pub variant: u8,
}

const EMPTY_MOTE: AmbientMote = AmbientMote {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    vx: Fixed::ZERO,
    vy: Fixed::ZERO,
    phase: 0,
    variant: 0,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiomeStyle {
    pub active_count: usize,
    pub primary: Color,
    pub secondary: Color,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy)]
pub struct Atmosphere {
    motes: [AmbientMote; AMBIENT_MOTES],
    biome: u8,
    rng: u32,
    elapsed_ms: u32,
    last_center: [Fixed; 2],
    seeded: bool,
}

impl Default for Atmosphere {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn wrap_span(v: Fixed) -> Fixed {
    Fixed::from_bits(v.to_bits().rem_euclid(SPAN_BITS))
}

#[inline]
fn next_u32(state: &mut u32) -> u32 {
    let mut x = if *state == 0 { 0x18A7_5F13 } else { *state };
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}

impl Atmosphere {
    pub fn new() -> Self {
        let mut atmo = Self {
            motes: [EMPTY_MOTE; AMBIENT_MOTES],
            biome: BIOME_CLASSIC,
            rng: 0x18A7_5F13,
            elapsed_ms: 0,
            last_center: [Fixed::ZERO; 2],
            seeded: false,
        };
        atmo.seed_positions();
        atmo.seed_motion(BIOME_CLASSIC);
        atmo
    }

    /// Map a Tower floor index (`1..=5`, `6` = 404 Void, `7+` = B2 Monolith) to its biome id.
    pub const fn biome_for_tower_floor(floor: u8) -> u8 {
        match floor {
            0 | 1 => BIOME_OFFICE_1F,
            2 => BIOME_SERVER_2F,
            3 => BIOME_PANTRY_3F,
            4 => BIOME_PENTHOUSE_4F,
            5 => BIOME_NASDAQ_5F,
            6 => BIOME_VOID_404,
            _ => BIOME_MONOLITH_B2,
        }
    }

    /// Determine the authoritative biome id for the active simulation state.
    pub fn biome_for_sim(sim: &crate::sim::Sim) -> u8 {
        if sim.mode == crate::sim::RunMode::Tower && sim.tower.active {
            Self::biome_for_tower_floor(sim.tower.floor)
        } else {
            BIOME_CLASSIC
        }
    }

    pub const fn biome(&self) -> u8 {
        self.biome
    }

    pub fn set_biome(&mut self, biome: u8) {
        let b = biome.min(BIOME_MONOLITH_B2);
        if self.biome != b {
            self.biome = b;
            self.seed_motion(b);
        }
    }

    /// Fixed style recipe (palette + active count + base pixel size) for each of the 8 biomes.
    pub const fn style_for(biome: u8) -> BiomeStyle {
        match biome {
            BIOME_OFFICE_1F => BiomeStyle {
                active_count: AMBIENT_MOTES,
                primary: Color::rgba(232, 222, 194, 40),
                secondary: Color::rgba(218, 194, 140, 44),
                width: 2,
                height: 2,
            },
            BIOME_SERVER_2F => BiomeStyle {
                active_count: AMBIENT_MOTES,
                primary: Color::rgba(68, 232, 255, 88),
                secondary: Color::rgba(138, 206, 255, 74),
                width: 1,
                height: 3,
            },
            BIOME_PANTRY_3F => BiomeStyle {
                active_count: AMBIENT_MOTES,
                primary: Color::rgba(244, 184, 104, 78),
                secondary: Color::rgba(255, 244, 222, 68),
                width: 2,
                height: 2,
            },
            BIOME_PENTHOUSE_4F => BiomeStyle {
                active_count: AMBIENT_MOTES,
                primary: Color::rgba(232, 206, 138, 80),
                secondary: Color::rgba(242, 96, 208, 90),
                width: 1,
                height: 6,
            },
            BIOME_NASDAQ_5F => BiomeStyle {
                active_count: AMBIENT_MOTES,
                primary: Color::rgba(255, 214, 76, 90),
                secondary: Color::rgba(68, 238, 150, 82),
                width: 2,
                height: 2,
            },
            BIOME_VOID_404 => BiomeStyle {
                active_count: AMBIENT_MOTES,
                primary: Color::rgba(72, 246, 255, 92),
                secondary: Color::rgba(255, 72, 188, 92),
                width: 3,
                height: 1,
            },
            BIOME_MONOLITH_B2 => BiomeStyle {
                active_count: AMBIENT_MOTES,
                primary: Color::rgba(58, 232, 136, 90),
                secondary: Color::rgba(148, 255, 170, 76),
                width: 2,
                height: 2,
            },
            _ => BiomeStyle {
                active_count: CLASSIC_MOTES,
                primary: Color::rgba(150, 170, 196, 48),
                secondary: Color::rgba(206, 174, 114, 58),
                width: 2,
                height: 2,
            },
        }
    }

    pub fn motes(&self) -> &[AmbientMote; AMBIENT_MOTES] {
        &self.motes
    }

    pub fn tick(&mut self, dt_ms: u32, biome: u8, center_x: Fixed, center_y: Fixed) {
        let b = biome.min(BIOME_MONOLITH_B2);
        if self.biome != b {
            self.biome = b;
            self.seed_motion(b);
        }
        let step_ms = dt_ms.min(250);
        self.elapsed_ms = self.elapsed_ms.wrapping_add(step_ms);

        let (px_shift, py_shift) = if self.seeded {
            let dx = center_x - self.last_center[0];
            let dy = center_y - self.last_center[1];
            if dx.abs() + dy.abs() <= Fixed::from_int(160) {
                (
                    -dx * Fixed::from_ratio(28, 100),
                    dy * Fixed::from_ratio(22, 100),
                )
            } else {
                (Fixed::ZERO, Fixed::ZERO)
            }
        } else {
            (Fixed::ZERO, Fixed::ZERO)
        };
        self.last_center = [center_x, center_y];
        self.seeded = true;

        if step_ms == 0 {
            return;
        }
        let dt = Fixed::from_ratio(step_ms as i32, 1000);
        let phase_step = ((step_ms * 90) / 1000).max(1) as u16;
        let active = Self::style_for(b).active_count;

        for (i, m) in self.motes.iter_mut().enumerate().take(active) {
            m.phase = (m.phase.wrapping_add(phase_step)) % 360;
            let (extra_vx, extra_vy) = match b {
                BIOME_OFFICE_1F => {
                    let sway = Fixed::sin_deg(Fixed::from_int(i32::from(m.phase))) * 8;
                    (sway, Fixed::ZERO)
                }
                BIOME_PANTRY_3F => {
                    let curl = Fixed::sin_deg(Fixed::from_int(i32::from(m.phase) * 2 % 360)) * 22;
                    (curl, Fixed::ZERO)
                }
                BIOME_VOID_404 => {
                    // Occasional deterministic horizontal glitch jitter snap.
                    let tick_slot = (self.elapsed_ms / 180).wrapping_add(i as u32 * 7);
                    if tick_slot.is_multiple_of(11) {
                        let jump = Fixed::from_int(((next_u32(&mut self.rng) % 41) as i32) - 20);
                        m.x = wrap_span(m.x + jump);
                    }
                    (Fixed::ZERO, Fixed::ZERO)
                }
                BIOME_NASDAQ_5F | BIOME_MONOLITH_B2 => {
                    let sway = Fixed::sin_deg(Fixed::from_int(i32::from(m.phase))) * 10;
                    (sway, Fixed::ZERO)
                }
                _ => (Fixed::ZERO, Fixed::ZERO),
            };
            m.x = wrap_span(m.x + (m.vx + extra_vx) * dt + px_shift);
            m.y = wrap_span(m.y + (m.vy + extra_vy) * dt + py_shift);
        }
    }

    pub fn reset(&mut self) {
        self.biome = BIOME_CLASSIC;
        self.elapsed_ms = 0;
        self.last_center = [Fixed::ZERO; 2];
        self.seeded = false;
        self.rng = 0x18A7_5F13;
        self.seed_positions();
        self.seed_motion(BIOME_CLASSIC);
    }

    /// Paint ambient floor motes cleanly above the floor and strictly below 3D actors/bullets.
    /// Works seamlessly in both 2D top-down and 3D over-the-shoulder perspectives.
    pub fn paint(
        &self,
        p: &mut ArenaPainter<'_, '_>,
        cam: Camera,
        view: Rect,
        biome: u8,
        clock_ms: u64,
    ) {
        if view.w <= Fixed::ZERO || view.h <= Fixed::ZERO {
            return;
        }
        let b = biome.min(BIOME_MONOLITH_B2);
        let style = Self::style_for(b);
        let w_bits = i64::from(view.w.to_bits());
        // In 3D OTS, smoothly lower motes below the top sky/horizon strip based on
        // perspective strength (`260 / focal_distance` in `0..=1`) so transitioning
        // 3D <-> 2D never suffers a single-frame snap when `focal_distance` clears.
        let persp_weight = match cam.focal_distance {
            Some(d) if d > Fixed::ZERO => (Fixed::from_int(260) / d).clamp(Fixed::ZERO, Fixed::ONE),
            _ => Fixed::ZERO,
        };
        let top_pad = view.h * Fixed::from_ratio(18, 100) * persp_weight;
        let y_origin = view.y + top_pad;
        let y_scale_bits = i64::from((view.h - top_pad).to_bits());
        let desynced = self.biome != b;
        let t_sec = ((clock_ms % 60_000) as i32) * 256 / 1000;

        for (i, m) in self.motes.iter().enumerate().take(style.active_count) {
            // If `biome` changed on frame 0 (e.g. checkpoint resume before FloorEntered),
            // apply a lightweight deterministic drift so the target biome still animates immediately.
            let (mx, my) = if desynced {
                let (vx, vy) = Self::velocity_for(b, m.variant, i);
                (
                    wrap_span(
                        m.x + Fixed::from_bits(
                            ((i64::from(vx.to_bits()) * i64::from(t_sec)) >> 8) as i32,
                        ),
                    ),
                    wrap_span(
                        m.y + Fixed::from_bits(
                            ((i64::from(vy.to_bits()) * i64::from(t_sec)) >> 8) as i32,
                        ),
                    ),
                )
            } else {
                (m.x, m.y)
            };

            let sx = view.x + Fixed::from_bits(((i64::from(mx.to_bits()) * w_bits) >> 18) as i32);
            let sy = y_origin
                + Fixed::from_bits(((i64::from(my.to_bits()) * y_scale_bits) >> 18) as i32);

            let base_col = if (m.variant & 1) == 0 {
                style.primary
            } else {
                style.secondary
            };

            match b {
                BIOME_CLASSIC => {
                    let sz = if (m.variant & 2) == 0 { 1 } else { 2 };
                    let alpha = base_col.a.min(CLASSIC_MAX_ALPHA);
                    p.fill(
                        Rect::new(sx, sy, Fixed::from_int(sz), Fixed::from_int(sz)),
                        Color {
                            a: alpha,
                            ..base_col
                        },
                        Fixed::ZERO,
                    );
                }
                BIOME_OFFICE_1F => {
                    let sz = if (m.variant & 2) == 0 { 1 } else { 2 };
                    let pulse = ((clock_ms / 140 + i as u64 * 5) % 16) as i32;
                    let delta = (8 - (pulse - 8).abs()) * 2;
                    let alpha = (i32::from(base_col.a) - 10 + delta).clamp(20, 48) as u8;
                    p.fill(
                        Rect::new(sx, sy, Fixed::from_int(sz), Fixed::from_int(sz)),
                        Color {
                            a: alpha,
                            ..base_col
                        },
                        Fixed::ZERO,
                    );
                }
                BIOME_SERVER_2F => {
                    // Crisp 1x3 vertical data raindrop.
                    let alpha = base_col.a.min(MAX_ALPHA);
                    p.fill(
                        Rect::new(sx, sy, Fixed::ONE, Fixed::from_int(3)),
                        Color {
                            a: alpha,
                            ..base_col
                        },
                        Fixed::ZERO,
                    );
                }
                BIOME_PANTRY_3F => {
                    // Curling 2x2 warm coffee steam puff with soft rise fade.
                    let fade = (i32::from(base_col.a) - ((my.to_int() * 20) / WRAP_SPAN))
                        .clamp(22, i32::from(MAX_ALPHA)) as u8;
                    p.fill(
                        Rect::new(sx, sy, Fixed::from_int(2), Fixed::from_int(2)),
                        Color {
                            a: fade,
                            ..base_col
                        },
                        Fixed::ZERO,
                    );
                }
                BIOME_PENTHOUSE_4F => {
                    // 72-degree slanted 1x6 rain streak: two stepped 1x3 segments (-1px X, +3px Y).
                    let tail_a = (u16::from(base_col.a) * 2 / 3) as u8;
                    let head_a = base_col.a.min(MAX_ALPHA);
                    p.fill(
                        Rect::new(sx, sy, Fixed::ONE, Fixed::from_int(3)),
                        Color {
                            a: tail_a,
                            ..base_col
                        },
                        Fixed::ZERO,
                    );
                    p.fill(
                        Rect::new(
                            sx - Fixed::ONE,
                            sy + Fixed::from_int(3),
                            Fixed::ONE,
                            Fixed::from_int(3),
                        ),
                        Color {
                            a: head_a,
                            ..base_col
                        },
                        Fixed::ZERO,
                    );
                }
                BIOME_NASDAQ_5F => {
                    // Gently rising 2x2 ticker sparks with subtle gold/emerald twinkle.
                    let twinkle = ((clock_ms / 95 + i as u64 * 11) % 10) as i32;
                    let boost = if twinkle < 3 { 8 } else { -10 };
                    let alpha =
                        (i32::from(base_col.a) + boost).clamp(32, i32::from(MAX_ALPHA)) as u8;
                    p.fill(
                        Rect::new(sx, sy, Fixed::from_int(2), Fixed::from_int(2)),
                        Color {
                            a: alpha,
                            ..base_col
                        },
                        Fixed::ZERO,
                    );
                }
                BIOME_VOID_404 => {
                    // Flickering 2x1 / 3x1 cyan-magenta glitch pixel blocks.
                    let blink = (clock_ms / 110 + i as u64 * 13) % 7;
                    if blink == 0 {
                        continue;
                    }
                    let bw = if (m.variant & 2) == 0 { 2 } else { 3 };
                    let alpha = base_col.a.min(MAX_ALPHA);
                    p.fill(
                        Rect::new(sx, sy, Fixed::from_int(bw), Fixed::ONE),
                        Color {
                            a: alpha,
                            ..base_col
                        },
                        Fixed::ZERO,
                    );
                }
                _ => {
                    // B2 Legacy Monolith: rising 2x2 CRT industrial emerald embers.
                    let pulse = ((clock_ms / 120 + i as u64 * 7) % 12) as i32;
                    let delta = (6 - (pulse - 6).abs()) * 2;
                    let alpha =
                        (i32::from(base_col.a) - 10 + delta).clamp(28, i32::from(MAX_ALPHA)) as u8;
                    p.fill(
                        Rect::new(sx, sy, Fixed::from_int(2), Fixed::from_int(2)),
                        Color {
                            a: alpha,
                            ..base_col
                        },
                        Fixed::ZERO,
                    );
                }
            }
        }
    }

    fn seed_positions(&mut self) {
        for (i, m) in self.motes.iter_mut().enumerate() {
            let rx = next_u32(&mut self.rng);
            let ry = next_u32(&mut self.rng);
            m.x = wrap_span(Fixed::from_int((rx % WRAP_SPAN as u32) as i32));
            m.y = wrap_span(Fixed::from_int((ry % WRAP_SPAN as u32) as i32));
            m.phase = ((rx >> 16) % 360) as u16;
            m.variant = ((i as u32).wrapping_add(ry >> 24) & 3) as u8;
        }
    }

    fn seed_motion(&mut self, biome: u8) {
        for (i, m) in self.motes.iter_mut().enumerate() {
            let (vx, vy) = Self::velocity_for(biome, m.variant, i);
            m.vx = vx;
            m.vy = vy;
        }
    }

    fn velocity_for(biome: u8, variant: u8, idx: usize) -> (Fixed, Fixed) {
        let speed_jitter = Fixed::from_int(i32::from(variant) * 5 + (idx as i32 % 4) * 3);
        match biome {
            BIOME_OFFICE_1F => (
                Fixed::from_int(10) + speed_jitter * Fixed::from_ratio(1, 2),
                Fixed::from_int(4) + Fixed::from_int((idx as i32 % 3) - 1) * 3,
            ),
            BIOME_SERVER_2F => (Fixed::ZERO, Fixed::from_int(128) + speed_jitter * 3),
            BIOME_PANTRY_3F => (Fixed::ZERO, -(Fixed::from_int(32) + speed_jitter)),
            BIOME_PENTHOUSE_4F => {
                // 72-degree slant: tan(18 deg) ~= 0.325 -> vx = -vy * 325 / 1000.
                let vy = Fixed::from_int(210) + speed_jitter * 4;
                let vx = -vy * Fixed::from_ratio(325, 1000);
                (vx, vy)
            }
            BIOME_NASDAQ_5F => (Fixed::from_int(4), -(Fixed::from_int(40) + speed_jitter)),
            BIOME_VOID_404 => (
                if (idx & 1) == 0 {
                    Fixed::from_int(18)
                } else {
                    Fixed::from_int(-18)
                },
                Fixed::from_int(((idx as i32 % 5) - 2) * 6),
            ),
            BIOME_MONOLITH_B2 => (Fixed::from_int(6), -(Fixed::from_int(46) + speed_jitter)),
            _ => (
                Fixed::from_int(8) + speed_jitter * Fixed::from_ratio(1, 3),
                Fixed::from_int(3),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_biomes_have_distinct_palettes_and_respect_alpha_caps() {
        let mut primaries = std::collections::HashSet::new();
        for b in 0..BIOME_COUNT {
            let s = Atmosphere::style_for(b);
            assert!(
                s.primary.a <= MAX_ALPHA && s.secondary.a <= MAX_ALPHA,
                "biome {b} exceeded MAX_ALPHA={MAX_ALPHA}: {:?}, {:?}",
                s.primary,
                s.secondary
            );
            if b == BIOME_CLASSIC {
                assert_eq!(s.active_count, CLASSIC_MOTES);
                assert!(s.primary.a <= CLASSIC_MAX_ALPHA);
                assert!(s.secondary.a <= CLASSIC_MAX_ALPHA);
            } else {
                assert_eq!(s.active_count, AMBIENT_MOTES);
            }
            assert!(
                primaries.insert((s.primary.r, s.primary.g, s.primary.b)),
                "biome {b} shares primary RGB with another biome"
            );
        }
        assert_eq!(primaries.len(), usize::from(BIOME_COUNT));
    }

    #[test]
    fn motes_stay_within_wrap_bounds_and_move_in_every_biome() {
        let span = Fixed::from_int(WRAP_SPAN);
        for b in 0..BIOME_COUNT {
            let mut atmo = Atmosphere::new();
            atmo.set_biome(b);
            let before = *atmo.motes();
            for step in 0..60 {
                let cx = Fixed::from_int(400 + step * 3);
                let cy = Fixed::from_int(300 + step * 2);
                atmo.tick(16, b, cx, cy);
            }
            let after = atmo.motes();
            let active = Atmosphere::style_for(b).active_count;
            let mut moved = 0usize;
            for i in 0..active {
                assert!(
                    after[i].x >= Fixed::ZERO && after[i].x < span,
                    "biome {b} mote {i} x out of wrap bounds: {:?}",
                    after[i].x
                );
                assert!(
                    after[i].y >= Fixed::ZERO && after[i].y < span,
                    "biome {b} mote {i} y out of wrap bounds: {:?}",
                    after[i].y
                );
                if after[i].x != before[i].x || after[i].y != before[i].y {
                    moved += 1;
                }
            }
            assert_eq!(moved, active, "biome {b}: all active motes should move");
        }
    }

    #[test]
    fn tower_floor_mapping_covers_all_seven_floors() {
        assert_eq!(Atmosphere::biome_for_tower_floor(1), BIOME_OFFICE_1F);
        assert_eq!(Atmosphere::biome_for_tower_floor(2), BIOME_SERVER_2F);
        assert_eq!(Atmosphere::biome_for_tower_floor(3), BIOME_PANTRY_3F);
        assert_eq!(Atmosphere::biome_for_tower_floor(4), BIOME_PENTHOUSE_4F);
        assert_eq!(Atmosphere::biome_for_tower_floor(5), BIOME_NASDAQ_5F);
        assert_eq!(Atmosphere::biome_for_tower_floor(6), BIOME_VOID_404);
        assert_eq!(Atmosphere::biome_for_tower_floor(7), BIOME_MONOLITH_B2);
    }

    #[test]
    fn atmosphere_is_copy_and_reset_restores_classic_biome() {
        let mut atmo = Atmosphere::new();
        atmo.tick(
            32,
            BIOME_PENTHOUSE_4F,
            Fixed::from_int(100),
            Fixed::from_int(200),
        );
        let copy = atmo;
        assert_eq!(copy.biome(), BIOME_PENTHOUSE_4F);
        atmo.reset();
        assert_eq!(atmo.biome(), BIOME_CLASSIC);
    }
}
