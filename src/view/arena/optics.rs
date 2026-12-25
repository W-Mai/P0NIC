//! Pixel-grid dynamic lighting, aerodynamic light refraction (heat-haze &
//! explosion pressure waves), spacetime-rift gravitational lensing, and
//! scanline pixel-glitch engine.
//!
//! Operates directly on the `640×360` (`2px` voxel-grid) `RGBA8888` floor
//! framebuffer (`FLOOR_BUF`) with zero per-frame heap allocation, plus crisp
//! 2px-grid airborne optical accents painted above `StackViewport`.

use core::cell::RefCell;

use mirui::prelude::*;
use mirui_sprite_stack::Camera;

use crate::model::{Game, fixed};
use crate::sim::{
    AiState, BossNodeKind, BossRole, FieldEvent, HazardKind, PickupKind, ProjStyle, PropKind,
    SurfaceKind,
};
use crate::view::arena::camera::{placement, project, project_camera_space, to_camera};
use crate::view::arena::paint::ArenaPainter;

thread_local! {
    /// Reusable `RGBA8888` snapshot buffer for spatial warps (gravity lensing,
    /// aerodynamic shockwaves, heat-haze shimmer, pixel glitch tearing).
    /// Sized once to `FLOOR_BUF`; zero per-frame allocation in steady state.
    static OPTICS_SCRATCH: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Classic 4×4 Bayer ordered-dither threshold matrix (`0..15`), giving dynamic
/// point lights and focal vignettes crisp 16-bit pixel-art tonal bands instead
/// of flat smooth gradients.
const BAYER4: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// 256-entry integer sine LUT (`-127..=127`) for fast zero-float heat shimmer.
const SIN256: [i16; 256] = {
    let mut t = [0i16; 256];
    let mut i = 0usize;
    while i < 256 {
        // Parabolic sine approximation accurate to <1.5 LSB across full circle.
        let q = (i as i32) & 127;
        let x = q - 64; // -64..63
        let y = 127 - (x * x * 127) / (64 * 64);
        t[i] = if i < 128 { y as i16 } else { -(y as i16) };
        i += 1;
    }
    t
};

/// Dynamic screen-space point light on `FLOOR_BUF` (`0..fw, 0..fh`).
#[derive(Clone, Copy, Default)]
pub struct PointLight {
    pub cx: i32,
    pub cy: i32,
    pub rx: i32,
    pub ry: i32,
    /// Signed RGB tint delta (`-255..+255`); negative values create void darkening.
    pub r: i16,
    pub g: i16,
    pub b: i16,
    /// Peak strength (`0..256`).
    pub intensity: i16,
}

/// Rising hot-air refraction zone (BurningOil, burning racks, fiery blasts).
#[derive(Clone, Copy, Default)]
pub struct HeatZone {
    pub cx: i32,
    pub cy: i32,
    pub rx: i32,
    pub ry: i32,
    /// Peak horizontal displacement in `FLOOR_BUF` voxel-pixels (`1..=3`).
    pub amp: i16,
    pub phase: i32,
}

/// Expanding aerodynamic shockwave light-refraction ring + chromatic dispersion.
#[derive(Clone, Copy, Default)]
pub struct ShockWarp {
    pub cx: i32,
    pub cy: i32,
    pub rx: i32,
    pub ry: i32,
    /// Crest half-width in `FLOOR_BUF` pixels (`3..10`).
    pub band: i32,
    /// Peak radial refraction displacement in `FLOOR_BUF` pixels (`2..6`).
    pub strength: i16,
    /// Subtle prismatic specular crest tint.
    pub tint: [u8; 3],
}

/// Spacetime rift / Black Hole / 404 gravitational lensing swirl & Einstein ring.
#[derive(Clone, Copy, Default)]
pub struct GravityWarp {
    pub cx: i32,
    pub cy: i32,
    pub rx: i32,
    pub ry: i32,
    /// Peak lensing displacement in `FLOOR_BUF` pixels (`3..9`).
    pub strength: i16,
    /// Inner event-horizon radius fraction (`0..256`, e.g. 64 = 25%).
    pub horizon_q8: i32,
    /// Einstein-ring chromatic highlight tint.
    pub rim: [u8; 3],
    pub spin: i32,
}

/// Screen-wide pixel-grid glitch & RGB chromatic scanline tearing state.
#[derive(Clone, Copy, Default)]
pub struct GlitchState {
    /// `0` = off, `1..=255` = severity.
    pub intensity: u8,
    /// Horizontal RGB channel split in `FLOOR_BUF` pixels (`0..=2`).
    pub chroma_px: i8,
    pub tick: u32,
}

/// Bounded zero-allocation per-frame optical field applied to `FLOOR_BUF`.
pub struct OpticsField {
    pub lights: [PointLight; 16],
    pub light_n: usize,
    pub heats: [HeatZone; 8],
    pub heat_n: usize,
    pub shocks: [ShockWarp; 8],
    pub shock_n: usize,
    pub lenses: [GravityWarp; 6],
    pub lens_n: usize,
    pub glitch: GlitchState,
    pub vignette: bool,
}

impl OpticsField {
    pub fn empty() -> Self {
        Self {
            lights: [PointLight::default(); 16],
            light_n: 0,
            heats: [HeatZone::default(); 8],
            heat_n: 0,
            shocks: [ShockWarp::default(); 8],
            shock_n: 0,
            lenses: [GravityWarp::default(); 6],
            lens_n: 0,
            glitch: GlitchState::default(),
            vignette: true,
        }
    }

    #[inline]
    pub fn is_noop(&self) -> bool {
        !self.vignette
            && self.light_n == 0
            && self.heat_n == 0
            && self.shock_n == 0
            && self.lens_n == 0
            && self.glitch.intensity == 0
    }

    #[inline]
    fn push_light(&mut self, l: PointLight) {
        if self.light_n < self.lights.len() && l.rx > 2 && l.ry > 2 && l.intensity > 0 {
            self.lights[self.light_n] = l;
            self.light_n += 1;
        }
    }

    #[inline]
    fn push_heat(&mut self, h: HeatZone) {
        if self.heat_n < self.heats.len() && h.rx > 4 && h.ry > 4 && h.amp > 0 {
            self.heats[self.heat_n] = h;
            self.heat_n += 1;
        }
    }

    #[inline]
    fn push_shock(&mut self, s: ShockWarp) {
        if self.shock_n < self.shocks.len() && s.rx > 6 && s.ry > 4 && s.strength > 0 {
            self.shocks[self.shock_n] = s;
            self.shock_n += 1;
        }
    }

    #[inline]
    fn push_lens(&mut self, g: GravityWarp) {
        if self.lens_n < self.lenses.len() && g.rx > 8 && g.ry > 5 && g.strength > 0 {
            self.lenses[self.lens_n] = g;
            self.lens_n += 1;
        }
    }

    /// Collect all live dynamic lights, heat zones, shockwave refraction rings,
    /// gravitational lensing singularities, and pixel glitch state from `Game`.
    pub fn collect(cam: Camera, view: Rect, game: &Game) -> Self {
        let mut out = Self::empty();
        let (origin, sx, sy, pixels) = placement(view);
        let fw = i32::from(pixels[0]);
        let fh = i32::from(pixels[1]);
        if fw < 2 || fh < 2 || sx <= Fixed::ZERO || sy <= Fixed::ZERO {
            return out;
        }
        let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));
        let sim = &game.sim;
        let fx = &game.fx;
        let clock = game.clock_ms;
        let shake_on = crate::settings::shake();
        let warp_scale = if shake_on { 100i32 } else { 42 };

        let to_buf =
            |wx: Fixed, wy: Fixed, wz: Fixed, world_r: Fixed| -> Option<(i32, i32, i32, i32)> {
                let base = [wx, wy, wz];
                let [right, up, depth] = to_camera(cam, base);
                let (pt, scale) = project_camera_space(cam, view, right, up, depth)?;
                let bx = ((pt.x - origin.x) / sx).to_int();
                let by = ((pt.y - origin.y) / sy).to_int();
                let rp = (world_r * scale).max(Fixed::from_int(2));
                let brx = (rp / sx).to_int().clamp(2, fw);
                let bry = ((rp * squash) / sy).to_int().clamp(2, fh);
                if bx + brx < -8 || bx - brx > fw + 8 || by + bry < -8 || by - bry > fh + 8 {
                    return None;
                }
                Some((bx, by, brx, bry))
            };

        // 1. Hero warm spotlight (shifts purple for Tainted, crimson-gold at 100% Debt).
        if sim.player.alive
            && let Some((cx, cy, rx, ry)) = to_buf(
                fixed(sim.player.x),
                Fixed::ZERO,
                fixed(sim.player.y),
                Fixed::from_int(140),
            )
        {
            let (r, g, b, inten) = if sim.debt.pct >= 100 {
                (76, 26, 62, 190)
            } else if sim.tainted {
                (48, 22, 74, 180)
            } else if sim.active.rollback_shield_timer > Fixed::ZERO {
                (26, 68, 92, 200)
            } else {
                (44, 36, 24, 175)
            };
            out.push_light(PointLight {
                cx,
                cy,
                rx,
                ry,
                r,
                g,
                b,
                intensity: inten,
            });
        }

        // 2. Volumetric explosions (`kind == 6`): intense elemental floor flash +
        //    expanding aerodynamic shockwave light refraction + fiery heat shimmer!
        let friendly_alpha = crate::settings::friendly_vfx_alpha_u8();
        let scale_friendly_i16 = |v: i16, friendly: bool| -> i16 {
            if !friendly || friendly_alpha == 255 {
                v
            } else {
                ((i32::from(v) * i32::from(friendly_alpha) + 127) / 255) as i16
            }
        };
        for (pos, radius, t, color, kind, friendly) in fx.rings() {
            if kind == 6 {
                let progress = (Fixed::ONE - t).clamp(Fixed::ZERO, Fixed::ONE);
                let flash_r =
                    radius * (Fixed::from_ratio(16, 10) + progress * Fixed::from_ratio(9, 10));
                if t > Fixed::from_ratio(20, 100)
                    && let Some((cx, cy, rx, ry)) = to_buf(pos.x, Fixed::ZERO, pos.y, flash_r)
                {
                    let strength = scale_friendly_i16(
                        ((t * Fixed::from_int(255)).to_int()).clamp(20, 255) as i16,
                        friendly,
                    );
                    let (lr, lg, lb) = if color.r > 165 && color.b > 165 {
                        (115, 36, 148)
                    } else if color.b > color.r && color.g > 205 {
                        (38, 128, 155)
                    } else if color.b > color.r {
                        (48, 118, 168)
                    } else {
                        (148, 76, 22)
                    };
                    if strength > 4 {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: lr,
                            g: lg,
                            b: lb,
                            intensity: strength,
                        });
                    }
                }
                // Expanding supersonic aerodynamic shockwave light-refraction ring!
                let wave_r =
                    radius * (Fixed::from_ratio(45, 100) + progress * Fixed::from_ratio(135, 100));
                if t > Fixed::from_ratio(12, 100)
                    && let Some((cx, cy, rx, ry)) = to_buf(pos.x, Fixed::ZERO, pos.y, wave_r)
                {
                    let str_px = scale_friendly_i16(
                        ((((t * Fixed::from_int(6)).to_int()) * warp_scale) / 100).clamp(2, 6)
                            as i16,
                        friendly,
                    );
                    let band = ((rx / 5).clamp(4, 11)).max(4);
                    if str_px > 0 {
                        out.push_shock(ShockWarp {
                            cx,
                            cy,
                            rx,
                            ry,
                            band,
                            strength: str_px,
                            tint: [color.r, color.g, color.b],
                        });
                    }
                }
                // Fire blasts leave rising hot-air shimmer above the scorch zone!
                if color.r > color.b
                    && t > Fixed::from_ratio(10, 100)
                    && let Some((cx, cy, rx, ry)) = to_buf(
                        pos.x,
                        Fixed::from_int(10),
                        pos.y,
                        radius * Fixed::from_ratio(115, 100),
                    )
                {
                    let amp = scale_friendly_i16(((2 * warp_scale) / 100).max(1) as i16, friendly);
                    if amp > 0 {
                        out.push_heat(HeatZone {
                            cx,
                            cy: cy - (ry / 2),
                            rx,
                            ry: (ry * 13 / 10).max(10),
                            amp,
                            phase: ((clock / 14) as i32) + cx * 3,
                        });
                    }
                }
            } else if kind == 5 && t > Fixed::from_ratio(20, 100) {
                // Cinematic / transformation resonance shockwave distortion + theme light flash!
                let progress = (Fixed::ONE - t).clamp(Fixed::ZERO, Fixed::ONE);
                let wave_r = radius * (Fixed::ONE + progress * Fixed::from_ratio(6, 10));
                if let Some((cx, cy, rx, ry)) = to_buf(pos.x, Fixed::ZERO, pos.y, wave_r) {
                    out.push_light(PointLight {
                        cx,
                        cy,
                        rx: (rx * 12 / 10).max(24),
                        ry: (ry * 12 / 10).max(18),
                        r: (i16::from(color.r) * 58 / 100),
                        g: (i16::from(color.g) * 58 / 100),
                        b: (i16::from(color.b) * 58 / 100),
                        intensity: scale_friendly_i16(
                            ((t * Fixed::from_int(215)).to_int()).clamp(30, 225) as i16,
                            friendly,
                        ),
                    });
                    let str_px =
                        scale_friendly_i16((((3 * warp_scale) / 100).max(1)) as i16, friendly);
                    if str_px > 0 {
                        out.push_shock(ShockWarp {
                            cx,
                            cy,
                            rx,
                            ry,
                            band: (rx / 6).clamp(3, 9),
                            strength: str_px,
                            tint: [color.r, color.g, color.b],
                        });
                    }
                }
            } else if matches!(kind, 2 | 3) && t > Fixed::from_ratio(25, 100) {
                // 退退退 / 破鼎 shockwave refraction + warm impact light!
                let progress = (Fixed::ONE - t).clamp(Fixed::ZERO, Fixed::ONE);
                let wave_r = radius * (Fixed::ONE + progress * Fixed::from_ratio(35, 100));
                if let Some((cx, cy, rx, ry)) = to_buf(pos.x, Fixed::ZERO, pos.y, wave_r) {
                    out.push_light(PointLight {
                        cx,
                        cy,
                        rx,
                        ry,
                        r: (i16::from(color.r) * 52 / 100),
                        g: (i16::from(color.g) * 52 / 100),
                        b: (i16::from(color.b) * 44 / 100),
                        intensity: scale_friendly_i16(
                            ((t * Fixed::from_int(195)).to_int()).clamp(25, 200) as i16,
                            friendly,
                        ),
                    });
                    let str_px =
                        scale_friendly_i16((((3 * warp_scale) / 100).max(1)) as i16, friendly);
                    if str_px > 0 {
                        out.push_shock(ShockWarp {
                            cx,
                            cy,
                            rx,
                            ry,
                            band: (rx / 6).clamp(3, 8),
                            strength: str_px,
                            tint: [color.r, color.g, color.b],
                        });
                    }
                }
            } else if kind == 0 && radius >= fixed(55.0) && t > Fixed::from_ratio(30, 100) {
                let progress = (Fixed::ONE - t).clamp(Fixed::ZERO, Fixed::ONE);
                let wave_r = radius * (Fixed::ONE + progress * Fixed::from_ratio(35, 100));
                if let Some((cx, cy, rx, ry)) = to_buf(pos.x, Fixed::ZERO, pos.y, wave_r) {
                    out.push_light(PointLight {
                        cx,
                        cy,
                        rx,
                        ry,
                        r: (i16::from(color.r) * 48 / 100),
                        g: (i16::from(color.g) * 48 / 100),
                        b: (i16::from(color.b) * 48 / 100),
                        intensity: scale_friendly_i16(
                            ((t * Fixed::from_int(180)).to_int()).clamp(25, 185) as i16,
                            friendly,
                        ),
                    });
                }
            }
        }

        // 2b. Active Boss Rotating Laser (Golem / Deadline / LegacyMonolith):
        //     blazing muzzle, midpoint, and impact-point dynamic lighting + impact heat haze!
        if sim.boss_arena.laser.active {
            let l = sim.boss_arena.laser;
            let len = sim.laser_occluded_length(l.origin_x, l.origin_y, l.angle, l.length);
            let caster = sim.sweep_caster();
            let is_monolith = caster.is_some_and(|e| e.boss_role == BossRole::LegacyMonolith);
            let is_golem = caster.is_some_and(|e| {
                e.boss_role == BossRole::Standard && e.kind == crate::data::EnemyId::Golem
            });
            let (lr, lg, lb) = if is_monolith {
                (28i16, 138i16, 86i16)
            } else if is_golem {
                (168i16, 94i16, 18i16)
            } else {
                (156i16, 36i16, 48i16)
            };
            let charging = l.charge_timer > Fixed::ZERO;
            let inten = if charging { 155 } else { 235 };
            let (cs, sn) = (Fixed::cos_rad(l.angle), Fixed::sin_rad(l.angle));
            for (frac_n, rad_w) in [(0, 120), (50, 110), (100, 135)] {
                let d = len * Fixed::from_ratio(frac_n, 100);
                let wx = l.origin_x + cs * d;
                let wy = l.origin_y + sn * d;
                if let Some((cx, cy, rx, ry)) =
                    to_buf(fixed(wx), Fixed::ZERO, fixed(wy), Fixed::from_int(rad_w))
                {
                    out.push_light(PointLight {
                        cx,
                        cy,
                        rx,
                        ry,
                        r: lr,
                        g: lg,
                        b: lb,
                        intensity: inten,
                    });
                    if !charging && frac_n == 100 {
                        out.push_heat(HeatZone {
                            cx,
                            cy: cy - ry / 3,
                            rx: (rx * 65 / 100).max(12),
                            ry: (ry * 75 / 100).max(14),
                            amp: ((3 * warp_scale) / 100).max(1) as i16,
                            phase: ((clock / 11) as i32) + cx * 3,
                        });
                    }
                }
            }
        }

        // 2c. Tyrant / Nasdaq KPI Checkerboard detonation flash light + heat shimmer!
        if sim.boss_arena.board.active && sim.boss_arena.board.fire_flash > Fixed::ZERO {
            let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
            let mx = rx0 + rw * Fixed::HALF;
            let my = ry0 + rh * Fixed::HALF;
            if let Some((cx, cy, rx, ry)) =
                to_buf(fixed(mx), Fixed::ZERO, fixed(my), Fixed::from_int(260))
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 128,
                    g: 46,
                    b: 18,
                    intensity: 195,
                });
            }
        }

        // 2d. Batch 3 Boss dynamic lighting & shockwave warps (MergeHell mirror phantom,
        //     ProdOutage rack-repair surge & fluorescent lights-on snap, Tyrant planted swords
        //     & golden PayRaisePack counter-wave!).
        if sim.boss_arena.merge_mirror_flash > Fixed::ZERO {
            let (mx, my) = sim.boss_arena.merge_mirror_pos;
            let t = (sim.boss_arena.merge_mirror_flash / Fixed::from_ratio(11, 20))
                .clamp(Fixed::ZERO, Fixed::ONE);
            if let Some((cx, cy, rx, ry)) =
                to_buf(fixed(mx), Fixed::ZERO, fixed(my), Fixed::from_int(110))
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 28,
                    g: 138,
                    b: 176,
                    intensity: ((t * Fixed::from_int(210)).to_int()).clamp(40, 210) as i16,
                });
            }
        }
        if sim.boss_arena.rack_repaired_flash > Fixed::ZERO {
            let (rx_o, ry_o) = sim.boss_arena.rack_repaired_origin;
            let t = (sim.boss_arena.rack_repaired_flash / crate::sim::RACK_REPAIRED_FLASH)
                .clamp(Fixed::ZERO, Fixed::ONE);
            if let Some((cx, cy, rx, ry)) =
                to_buf(fixed(rx_o), Fixed::ZERO, fixed(ry_o), Fixed::from_int(145))
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 34,
                    g: 168,
                    b: 112,
                    intensity: ((t * Fixed::from_int(235)).to_int()).clamp(48, 235) as i16,
                });
            }
        }
        if sim.boss_arena.lights_on_flash > Fixed::ZERO {
            let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
            let mx = rx0 + rw * Fixed::HALF;
            let my = ry0 + rh * Fixed::HALF;
            let t = (sim.boss_arena.lights_on_flash / crate::sim::LIGHTS_ON_FLASH)
                .clamp(Fixed::ZERO, Fixed::ONE);
            if let Some((cx, cy, rx, ry)) =
                to_buf(fixed(mx), Fixed::ZERO, fixed(my), Fixed::from_int(380))
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 108,
                    g: 152,
                    b: 168,
                    intensity: ((t * Fixed::from_int(225)).to_int()).clamp(30, 225) as i16,
                });
            }
        }
        for sw in &sim.boss_arena.planted_swords {
            if !sw.active || !sim.tower.live_at(sw.x, sw.y) {
                continue;
            }
            let warning = sw.timer <= crate::sim::PLANTED_SWORD_WARN;
            let rad_w = if warning { 82 } else { 58 };
            if let Some((cx, cy, rx, ry)) = to_buf(
                fixed(sw.x),
                Fixed::ZERO,
                fixed(sw.y),
                Fixed::from_int(rad_w),
            ) {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: if warning { 166 } else { 138 },
                    g: if warning { 58 } else { 108 },
                    b: if warning { 42 } else { 30 },
                    intensity: if warning { 205 } else { 145 },
                });
            }
        }
        if sim.boss_arena.pay_raise_blast_flash > Fixed::ZERO {
            let (ox, oy) = sim.boss_arena.pay_raise_blast_origin;
            let t = (sim.boss_arena.pay_raise_blast_flash / crate::sim::PAY_RAISE_BLAST_FLASH)
                .clamp(Fixed::ZERO, Fixed::ONE);
            let prog = Fixed::ONE - t;
            let wave_r = (crate::sim::PAY_RAISE_BLAST_RADIUS * prog).max(Fixed::from_int(28));
            if let Some((cx, cy, rx, ry)) = to_buf(fixed(ox), Fixed::ZERO, fixed(oy), wave_r) {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx: (rx * 115 / 100).max(24),
                    ry: (ry * 115 / 100).max(18),
                    r: 168,
                    g: 136,
                    b: 28,
                    intensity: ((t * Fixed::from_int(235)).to_int()).clamp(40, 235) as i16,
                });
                out.push_shock(ShockWarp {
                    cx,
                    cy,
                    rx,
                    ry,
                    band: (rx / 6).clamp(4, 10),
                    strength: (((5 * warp_scale) / 100).clamp(1, 5)) as i16,
                    tint: [255, 224, 78],
                });
            }
        }

        // 2e. Batch 4 Special/Hidden Boss optics:
        //     - DebtCollector golden-crimson chain-break flash + shockwave
        //     - NasdaqBehemoth Bull Green <-> Bear Red market-flip arena light & shockwave
        //     - Undefined404 active VoidRift abyss darkening + gravitational lensing
        //     - LegacyMonolith orthogonal SQL Table-Lock emerald matrix glow & DbShard shatter!
        let spin_tick = ((clock / 18) % 360) as i32;
        if sim.boss_arena.chain_break_flash > Fixed::ZERO {
            let (ox, oy) = sim.boss_arena.chain_break_origin;
            let t = (sim.boss_arena.chain_break_flash / crate::sim::CHAIN_BREAK_FLASH)
                .clamp(Fixed::ZERO, Fixed::ONE);
            let prog = Fixed::ONE - t;
            let wave_r = Fixed::from_int(26) + prog * Fixed::from_int(110);
            if let Some((cx, cy, rx, ry)) = to_buf(fixed(ox), Fixed::ZERO, fixed(oy), wave_r) {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx: (rx * 125 / 100).max(24),
                    ry: (ry * 125 / 100).max(18),
                    r: 172,
                    g: 132,
                    b: 28,
                    intensity: ((t * Fixed::from_int(235)).to_int()).clamp(40, 235) as i16,
                });
                out.push_shock(ShockWarp {
                    cx,
                    cy,
                    rx,
                    ry,
                    band: (rx / 6).clamp(4, 9),
                    strength: (((4 * warp_scale) / 100).clamp(1, 5)) as i16,
                    tint: [255, 214, 72],
                });
            }
        }
        if sim.boss_arena.market_flip_flash > Fixed::ZERO {
            let t = (sim.boss_arena.market_flip_flash / crate::sim::MARKET_FLIP_FLASH)
                .clamp(Fixed::ZERO, Fixed::ONE);
            let prog = Fixed::ONE - t;
            let bull = sim.boss_arena.nasdaq_bull;
            let (ox, oy) = sim
                .enemies
                .iter()
                .find(|e| {
                    e.alive
                        && e.boss_role == BossRole::NasdaqBehemoth
                        && sim.tower.live_at(e.x, e.y)
                })
                .map_or_else(
                    || {
                        let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
                        (rx0 + rw * Fixed::HALF, ry0 + rh * Fixed::HALF)
                    },
                    |b| (b.x, b.y),
                );
            let wave_r = Fixed::from_int(56) + prog * Fixed::from_int(380);
            if let Some((cx, cy, rx, ry)) = to_buf(fixed(ox), Fixed::ZERO, fixed(oy), wave_r) {
                let (lr, lg, lb, tint) = if bull {
                    (32, 168, 92, [76, 255, 152])
                } else {
                    (184, 30, 44, [255, 52, 74])
                };
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx: (rx * 115 / 100).max(36),
                    ry: (ry * 115 / 100).max(24),
                    r: lr,
                    g: lg,
                    b: lb,
                    intensity: ((t * Fixed::from_int(235)).to_int()).clamp(36, 235) as i16,
                });
                out.push_shock(ShockWarp {
                    cx,
                    cy,
                    rx,
                    ry,
                    band: (rx / 7).clamp(4, 11),
                    strength: (((5 * warp_scale) / 100).clamp(1, 5)) as i16,
                    tint,
                });
            }
        }
        for rift in &sim.boss_arena.void_rifts {
            if !rift.active
                || rift.warn_timer > Fixed::ZERO
                || rift.life <= Fixed::ZERO
                || !sim.tower.live_at(rift.x, rift.y)
            {
                continue;
            }
            if let Some((cx, cy, rx, ry)) = to_buf(
                fixed(rift.x),
                Fixed::ZERO,
                fixed(rift.y),
                fixed(rift.radius) * Fixed::from_ratio(135, 100),
            ) {
                // Negative void light carves deep abyssal contrast around each VoidRift hole!
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: -88,
                    g: -92,
                    b: -56,
                    intensity: 220,
                });
                out.push_lens(GravityWarp {
                    cx,
                    cy,
                    rx,
                    ry,
                    strength: (((5 * warp_scale) / 100).clamp(2, 6)) as i16,
                    horizon_q8: 72,
                    rim: [255, 54, 198],
                    spin: -spin_tick,
                });
            }
        }
        if sim.boss_arena.sql_grid.active && sim.boss_arena.sql_grid.lane_count > 0 {
            let g = sim.boss_arena.sql_grid;
            let (rx0, ry0, rw, rh) = sim.boss_arena_rect();
            let count = usize::from(g.lane_count).min(3);
            let firing = g.warn_timer <= Fixed::ZERO && g.fire_flash > Fixed::ZERO;
            let fire_t = if firing {
                (g.fire_flash / crate::sim::SQL_GRID_FIRE_FLASH).clamp(Fixed::ZERO, Fixed::ONE)
            } else {
                Fixed::ZERO
            };
            let (lr, lg, lb, inten, rad_w) = if firing {
                (
                    36i16,
                    174i16,
                    112i16,
                    ((fire_t * Fixed::from_int(238)).to_int()).clamp(48, 238) as i16,
                    155i32,
                )
            } else {
                let p_t = sim.sql_grid_progress();
                (
                    (28 + (p_t * Fixed::from_int(86)).to_int()) as i16,
                    138i16,
                    (78 - (p_t * Fixed::from_int(38)).to_int()) as i16,
                    (118 + (p_t * Fixed::from_int(62)).to_int()).clamp(110, 185) as i16,
                    110i32,
                )
            };
            for &lane in g.lanes.iter().take(count) {
                let sample_fracs: &[i32] = if firing { &[25, 75] } else { &[50] };
                for &f_pct in sample_fracs {
                    let frac = Fixed::from_ratio(f_pct, 100);
                    let (wx, wy) = if g.horizontal {
                        (rx0 + rw * frac, lane)
                    } else {
                        (lane, ry0 + rh * frac)
                    };
                    if let Some((cx, cy, rx, ry)) =
                        to_buf(fixed(wx), Fixed::ZERO, fixed(wy), Fixed::from_int(rad_w))
                    {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: lr,
                            g: lg,
                            b: lb,
                            intensity: inten,
                        });
                    }
                }
            }
        }
        if sim.boss_arena.shard_break_flash > Fixed::ZERO {
            let (ox, oy) = sim.boss_arena.shard_break_origin;
            let t = (sim.boss_arena.shard_break_flash / crate::sim::SHARD_BREAK_FLASH)
                .clamp(Fixed::ZERO, Fixed::ONE);
            let prog = Fixed::ONE - t;
            let wave_r = Fixed::from_int(26) + prog * Fixed::from_int(130);
            if let Some((cx, cy, rx, ry)) = to_buf(fixed(ox), Fixed::ZERO, fixed(oy), wave_r) {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx: (rx * 125 / 100).max(24),
                    ry: (ry * 125 / 100).max(18),
                    r: 32,
                    g: 176,
                    b: 118,
                    intensity: ((t * Fixed::from_int(238)).to_int()).clamp(42, 238) as i16,
                });
                out.push_shock(ShockWarp {
                    cx,
                    cy,
                    rx,
                    ry,
                    band: (rx / 6).clamp(4, 10),
                    strength: (((4 * warp_scale) / 100).clamp(1, 5)) as i16,
                    tint: [72, 254, 168],
                });
            }
        }

        // 2f. Secret-host room WallCracked violet-gold fissure point light
        //     (scans strictly the secret host room perimeter <= 40 tiles).
        if sim.tower.active
            && !sim.tower.secret_breached
            && sim.tower.current_room == sim.tower.secret_host_room
            && usize::from(sim.tower.secret_host_room) < usize::from(sim.tower.room_count)
        {
            let host = sim.tower.rooms[usize::from(sim.tower.secret_host_room)];
            if host.active {
                let mut sum_x = 0i32;
                let mut sum_y = 0i32;
                let mut count = 0i32;
                let x0 = usize::from(host.x0);
                let y0 = usize::from(host.y0);
                let x1 = x0 + usize::from(host.w) - 1;
                let y1 = y0 + usize::from(host.h) - 1;
                let mut check_tile = |c: usize, r: usize| {
                    if sim.tower.tile(c, r) == crate::sim::TileKind::WallCracked {
                        sum_x += c as i32 * crate::sim::TOWER_TILE + crate::sim::TOWER_TILE / 2;
                        sum_y += r as i32 * crate::sim::TOWER_TILE + crate::sim::TOWER_TILE / 2;
                        count += 1;
                    }
                };
                for c in x0..=x1 {
                    check_tile(c, y0);
                    check_tile(c, y1);
                }
                for r in (y0 + 1)..y1 {
                    check_tile(x0, r);
                    check_tile(x1, r);
                }
                if count > 0 {
                    let wx = Fixed::from_int(sum_x / count);
                    let wz = Fixed::from_int(sum_y / count);
                    let pulse = (((clock / 22) % 100) as i32 - 50).abs(); // 0..50
                    let inten = (145 + (50 - pulse) * 60 / 50) as i16;
                    if let Some((cx, cy, rx, ry)) =
                        to_buf(wx, Fixed::from_int(14), wz, Fixed::from_int(136))
                    {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: 112,
                            g: 58,
                            b: 156,
                            intensity: inten,
                        });
                    }
                }
            }
        }

        // 3. GC Singularity Black Holes: negative void light + swirling gravitational lensing!
        for bh in &sim.black_holes {
            if !bh.active || !sim.tower.live_at(bh.x, bh.y) {
                continue;
            }
            if let Some((cx, cy, rx, ry)) = to_buf(
                fixed(bh.x),
                Fixed::ZERO,
                fixed(bh.y),
                fixed(bh.radius) * Fixed::from_ratio(135, 100),
            ) {
                // Negative void light darkens the gravity well into deep cosmic indigo!
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: -78,
                    g: -84,
                    b: -32,
                    intensity: scale_friendly_i16(225, true),
                });
                let bh_str =
                    scale_friendly_i16((((7 * warp_scale) / 100).clamp(2, 8)) as i16, true);
                if bh_str > 0 {
                    out.push_lens(GravityWarp {
                        cx,
                        cy,
                        rx,
                        ry,
                        strength: bh_str,
                        horizon_q8: 64,
                        rim: [212, 128, 255],
                        spin: spin_tick,
                    });
                }
            }
        }

        // 4. Elemental ground puddles: BurningOil warm dancing firelight + heat-haze shimmer;
        //    Electrified Coffee crackling cyan light; Cryo cool frost glow.
        let flicker = SIN256[((clock / 22) as usize) & 255] as i32;
        for patch in &sim.world_props.patches {
            if !patch.active || !sim.tower.live_at(patch.x, patch.y) {
                continue;
            }
            match patch.kind {
                SurfaceKind::BurningOil => {
                    if let Some((cx, cy, rx, ry)) = to_buf(
                        fixed(patch.x),
                        Fixed::ZERO,
                        fixed(patch.y),
                        fixed(patch.radius) * Fixed::from_ratio(195, 100),
                    ) {
                        let f_inten = (195 + (flicker * 32) / 127).clamp(150, 240) as i16;
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: 126,
                            g: 56,
                            b: 12,
                            intensity: f_inten,
                        });
                        // Rising hot-air shimmer plume directly above the burning oil!
                        out.push_heat(HeatZone {
                            cx,
                            cy: cy - (ry / 3),
                            rx: (rx * 65 / 100).max(12),
                            ry: (ry * 75 / 100).max(14),
                            amp: ((2 * warp_scale) / 100).max(1) as i16,
                            phase: ((clock / 13) as i32) + cx * 5,
                        });
                    }
                }
                SurfaceKind::Coffee if patch.shock_flash > Fixed::ZERO => {
                    if let Some((cx, cy, rx, ry)) = to_buf(
                        fixed(patch.x),
                        Fixed::ZERO,
                        fixed(patch.y),
                        fixed(patch.radius) * Fixed::from_ratio(185, 100),
                    ) {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: 32,
                            g: 122,
                            b: 148,
                            intensity: 210,
                        });
                    }
                }
                SurfaceKind::Cryo | SurfaceKind::IcedAmericano => {
                    if let Some((cx, cy, rx, ry)) = to_buf(
                        fixed(patch.x),
                        Fixed::ZERO,
                        fixed(patch.y),
                        fixed(patch.radius) * Fixed::from_ratio(155, 100),
                    ) {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: 18,
                            g: 76,
                            b: 108,
                            intensity: 155,
                        });
                    }
                }
                _ => {}
            }
        }

        // 5. Bosses, GlitchRifts, DbShard pylons, burning ServerRacks, and OOM Supernova.
        let mut glitch_sev: u8 = 0;
        let mut glitch_chroma: i8 = 0;

        for e in &sim.enemies {
            if !sim.tower.live_at(e.x, e.y) {
                continue;
            }
            if !e.alive {
                continue;
            }
            if e.boss_role == BossRole::Undefined404 {
                let morphing = sim.boss_arena.glitch_morph_flash > Fixed::ZERO;
                glitch_sev = glitch_sev.max(if morphing { 248 } else { 195 });
                glitch_chroma = glitch_chroma.max(2);
                if let Some((cx, cy, rx, ry)) = to_buf(
                    fixed(e.x),
                    Fixed::ZERO,
                    fixed(e.y),
                    fixed(e.radius) * Fixed::from_ratio(if morphing { 30 } else { 22 }, 10),
                ) {
                    out.push_lens(GravityWarp {
                        cx,
                        cy,
                        rx,
                        ry,
                        strength: ((((if morphing { 8 } else { 6 }) * warp_scale) / 100)
                            .clamp(2, 8)) as i16,
                        horizon_q8: 44,
                        rim: if morphing {
                            [255, 52, 198]
                        } else {
                            [68, 244, 255]
                        },
                        spin: -spin_tick,
                    });
                    if morphing {
                        out.push_shock(ShockWarp {
                            cx,
                            cy,
                            rx,
                            ry,
                            band: (rx / 5).clamp(4, 10),
                            strength: (((5 * warp_scale) / 100).clamp(1, 5)) as i16,
                            tint: [68, 248, 255],
                        });
                    }
                }
            } else if e.boss_role == BossRole::DebtCollector
                && let Some((cx, cy, rx, ry)) = to_buf(
                    fixed(e.x),
                    Fixed::ZERO,
                    fixed(e.y),
                    fixed(e.radius) * Fixed::from_ratio(23, 10),
                )
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 126,
                    g: 28,
                    b: 42,
                    intensity: 195,
                });
            } else if e.boss_role == BossRole::Phantom
                && let Some((cx, cy, rx, ry)) = to_buf(
                    fixed(e.x),
                    Fixed::ZERO,
                    fixed(e.y),
                    fixed(e.radius) * Fixed::from_ratio(20, 10),
                )
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 72,
                    g: 24,
                    b: 128,
                    intensity: 175,
                });
            } else if e.boss_role == BossRole::MergeIncoming
                && let Some((cx, cy, rx, ry)) = to_buf(
                    fixed(e.x),
                    Fixed::ZERO,
                    fixed(e.y),
                    fixed(e.radius) * Fixed::from_ratio(20, 10),
                )
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 26,
                    g: 88,
                    b: 138,
                    intensity: 175,
                });
            }
            if e.stagger_timer > Fixed::ZERO {
                glitch_sev = glitch_sev.max(148);
                glitch_chroma = glitch_chroma.max(1);
                if let Some((cx, cy, rx, ry)) = to_buf(
                    fixed(e.x),
                    Fixed::ZERO,
                    fixed(e.y),
                    fixed(e.radius) * Fixed::from_ratio(24, 10),
                ) {
                    out.push_light(PointLight {
                        cx,
                        cy,
                        rx,
                        ry,
                        r: 32,
                        g: 108,
                        b: 165,
                        intensity: 220,
                    });
                }
            }
            // Boss mobility optics: fiery floor light + heat-haze shimmer along bull-rush
            // charges, and void-cyan rift lighting + gravitational spacetime lensing on blinks!
            if (e.kind.def().boss || e.boss_role != BossRole::Standard)
                && e.stagger_timer <= Fixed::ZERO
                && !e.merge_frozen()
            {
                match e.state {
                    AiState::Windup => {
                        let reach = sim.boss_charge_reach(e);
                        let prog = (e.state_time / crate::sim::enemies::BOSS_CHARGE_WINDUP)
                            .clamp(Fixed::ZERO, Fixed::ONE);
                        let pulse = (185 + (flicker * 32) / 127).clamp(150, 235) as i16;
                        if let Some((cx, cy, rx, ry)) = to_buf(
                            fixed(e.x),
                            Fixed::ZERO,
                            fixed(e.y),
                            fixed(e.radius) * Fixed::from_ratio(28, 10),
                        ) {
                            out.push_light(PointLight {
                                cx,
                                cy,
                                rx,
                                ry,
                                r: 128,
                                g: 46,
                                b: 14,
                                intensity: pulse,
                            });
                            out.push_heat(HeatZone {
                                cx,
                                cy: cy - ry / 3,
                                rx: (rx * 62 / 100).max(12),
                                ry: (ry * 72 / 100).max(14),
                                amp: ((2 * warp_scale) / 100).max(1) as i16,
                                phase: ((clock / 12) as i32) + cx * 3,
                            });
                        }
                        if reach >= Fixed::from_int(60) {
                            let front_d = (reach * prog).max(Fixed::from_int(48));
                            let fx = e.x + e.dash_x * front_d;
                            let fy = e.y + e.dash_y * front_d;
                            if let Some((cx, cy, rx, ry)) = to_buf(
                                fixed(fx),
                                Fixed::ZERO,
                                fixed(fy),
                                fixed(e.radius) * Fixed::from_ratio(25, 10),
                            ) {
                                out.push_light(PointLight {
                                    cx,
                                    cy,
                                    rx,
                                    ry,
                                    r: 132,
                                    g: 62,
                                    b: 18,
                                    intensity: 190,
                                });
                            }
                        }
                    }
                    AiState::Dash => {
                        if let Some((cx, cy, rx, ry)) = to_buf(
                            fixed(e.x),
                            Fixed::ZERO,
                            fixed(e.y),
                            fixed(e.radius) * Fixed::from_ratio(30, 10),
                        ) {
                            out.push_light(PointLight {
                                cx,
                                cy,
                                rx,
                                ry,
                                r: 142,
                                g: 64,
                                b: 16,
                                intensity: 225,
                            });
                            out.push_heat(HeatZone {
                                cx,
                                cy: cy - ry / 4,
                                rx: (rx * 70 / 100).max(14),
                                ry: (ry * 78 / 100).max(14),
                                amp: ((3 * warp_scale) / 100).max(1) as i16,
                                phase: ((clock / 11) as i32) + cx * 5,
                            });
                        }
                    }
                    AiState::Blink => {
                        let prog = (e.state_time / crate::sim::enemies::BOSS_BLINK_WINDUP)
                            .clamp(Fixed::ZERO, Fixed::ONE);
                        // Departure subtle violet drain light.
                        if let Some((cx, cy, rx, ry)) = to_buf(
                            fixed(e.x),
                            Fixed::ZERO,
                            fixed(e.y),
                            fixed(e.radius) * Fixed::from_ratio(22, 10),
                        ) {
                            out.push_light(PointLight {
                                cx,
                                cy,
                                rx,
                                ry,
                                r: 68,
                                g: 24,
                                b: 124,
                                intensity: 175,
                            });
                        }
                        // Arrival spatial rift: electric cyan-violet floor illumination +
                        // real spacetime gravitational lensing bending the steel tiles!
                        if let Some((cx, cy, rx, ry)) = to_buf(
                            fixed(e.dash_x),
                            Fixed::ZERO,
                            fixed(e.dash_y),
                            fixed(e.radius) * Fixed::from_ratio(24, 10),
                        ) {
                            out.push_light(PointLight {
                                cx,
                                cy,
                                rx,
                                ry,
                                r: 74,
                                g: 64,
                                b: 142,
                                intensity: (185 + (prog * 55).to_int()) as i16,
                            });
                            out.push_lens(GravityWarp {
                                cx,
                                cy,
                                rx: (rx * 82 / 100).max(18),
                                ry: (ry * 82 / 100).max(14),
                                strength: ((((4 + (prog * 3).to_int()) * warp_scale) / 100)
                                    .clamp(2, 7)) as i16,
                                horizon_q8: 56,
                                rim: [96, 246, 255],
                                spin: spin_tick,
                            });
                        }
                    }
                    _ => {}
                }
                // Bespoke Boss floor atmosphere lighting & heat shimmer!
                let boss_light: Option<([i16; 3], i16, bool)> = match (e.boss_role, e.kind) {
                    (crate::sim::BossRole::NasdaqBehemoth, _) => {
                        if sim.boss_arena.nasdaq_bull {
                            Some(([34, 168, 92], 220, false))
                        } else {
                            Some(([186, 30, 42], 230, true))
                        }
                    }
                    (crate::sim::BossRole::LegacyMonolith, _) => Some(([26, 148, 92], 205, false)),
                    (crate::sim::BossRole::Standard, crate::data::EnemyId::TheBurnout) => {
                        let hot = sim.boss_arena.heat_pct >= Fixed::from_int(65);
                        Some((
                            if hot { [176, 62, 18] } else { [138, 66, 20] },
                            if hot { 215 } else { 155 },
                            hot,
                        ))
                    }
                    (crate::sim::BossRole::Standard, crate::data::EnemyId::ProdOutage) => {
                        let strobe = ((clock / 220) & 1) == 0;
                        Some(([178, 28, 38], if strobe { 225 } else { 118 }, false))
                    }
                    (crate::sim::BossRole::Standard, crate::data::EnemyId::KunIdol) => {
                        let alt = ((clock / 420) & 1) == 0;
                        Some((
                            if alt { [152, 114, 28] } else { [36, 128, 158] },
                            186,
                            false,
                        ))
                    }
                    (crate::sim::BossRole::Standard, crate::data::EnemyId::MilkFrogKing) => {
                        let energetic = e.state == AiState::Laugh || sim.frog_inhale_active();
                        Some(([162, 136, 26], if energetic { 220 } else { 172 }, false))
                    }
                    (crate::sim::BossRole::Standard, crate::data::EnemyId::PieChartOverlord) => {
                        let alt = ((clock / 360) & 1) == 0;
                        Some((if alt { [36, 136, 162] } else { [152, 38, 98] }, 186, false))
                    }
                    _ => None,
                };
                let light_radius_mul = if e.boss_role == crate::sim::BossRole::NasdaqBehemoth {
                    Fixed::from_ratio(40, 10)
                } else {
                    Fixed::from_ratio(28, 10)
                };
                if let Some(([r, g, b], intensity, heat)) = boss_light
                    && let Some((cx, cy, rx, ry)) = to_buf(
                        fixed(e.x),
                        Fixed::ZERO,
                        fixed(e.y),
                        fixed(e.radius) * light_radius_mul,
                    )
                {
                    out.push_light(PointLight {
                        cx,
                        cy,
                        rx,
                        ry,
                        r,
                        g,
                        b,
                        intensity,
                    });
                    if heat {
                        out.push_heat(HeatZone {
                            cx,
                            cy: cy - ry / 3,
                            rx: (rx * 70 / 100).max(16),
                            ry: (ry * 75 / 100).max(16),
                            amp: ((2 * warp_scale) / 100).max(1) as i16,
                            phase: ((clock / 13) as i32) + cx * 3,
                        });
                    }
                }
            }
        }

        // BossNodes: emerald DbShards & burning ServerRacks.
        for node in &sim.boss_arena.nodes {
            if !node.active || !sim.tower.live_at(node.x, node.y) {
                continue;
            }
            match node.kind {
                BossNodeKind::DbShard => {
                    if let Some((cx, cy, rx, ry)) = to_buf(
                        fixed(node.x),
                        Fixed::ZERO,
                        fixed(node.y),
                        Fixed::from_int(74),
                    ) {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: 20,
                            g: 112,
                            b: 68,
                            intensity: 185,
                        });
                    }
                }
                BossNodeKind::ServerRack if node.aux < Fixed::ONE => {
                    let flicker_phase = (((clock / 55) as i32)
                        .wrapping_add(node.x.to_int() * 3)
                        .wrapping_add(node.y.to_int() * 5))
                        & 7;
                    let rad_w = Fixed::from_int(114 + (flicker_phase - 3) * 3);
                    if let Some((cx, cy, rx, ry)) =
                        to_buf(fixed(node.x), Fixed::ZERO, fixed(node.y), rad_w)
                    {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: 146,
                            g: 62,
                            b: 14,
                            intensity: (192 + (flicker_phase - 3) * 6).clamp(165, 224) as i16,
                        });
                        out.push_heat(HeatZone {
                            cx,
                            cy: cy - ry * 58 / 100,
                            rx: (rx * 58 / 100).max(12),
                            ry: (ry * 82 / 100).max(14),
                            amp: ((2 * warp_scale) / 100).max(1) as i16,
                            phase: ((clock / 11) as i32) + cx * 7,
                        });
                    }
                }
                BossNodeKind::ServerRack => {
                    if let Some((cx, cy, rx, ry)) = to_buf(
                        fixed(node.x),
                        Fixed::ZERO,
                        fixed(node.y),
                        Fixed::from_int(76),
                    ) {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: 18,
                            g: 112,
                            b: 76,
                            intensity: 148,
                        });
                    }
                }
                BossNodeKind::GoldenBall => {
                    if let Some((cx, cy, rx, ry)) = to_buf(
                        fixed(node.x),
                        Fixed::ZERO,
                        fixed(node.y),
                        Fixed::from_int(86),
                    ) {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: 162,
                            g: 96,
                            b: 22,
                            intensity: 186,
                        });
                    }
                }
                BossNodeKind::FrogTotem => {
                    if let Some((cx, cy, rx, ry)) = to_buf(
                        fixed(node.x),
                        Fixed::ZERO,
                        fixed(node.y),
                        Fixed::from_int(92),
                    ) {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: 166,
                            g: 138,
                            b: 28,
                            intensity: 182,
                        });
                    }
                }
                BossNodeKind::PieSlice => {
                    if let Some((cx, cy, rx, ry)) = to_buf(
                        fixed(node.x),
                        Fixed::ZERO,
                        fixed(node.y),
                        Fixed::from_int(88),
                    ) {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: 68,
                            g: 148,
                            b: 168,
                            intensity: 178,
                        });
                    }
                }
                BossNodeKind::StonePillar if sim.boss_arena.pillar_shatter_warn > Fixed::ZERO => {
                    let prog = (Fixed::ONE
                        - (sim.boss_arena.pillar_shatter_warn / crate::sim::PILLAR_SHATTER_WARN))
                        .clamp(Fixed::ZERO, Fixed::ONE);
                    let rad_w = Fixed::from_int(74) + prog * Fixed::from_int(44);
                    if let Some((cx, cy, rx, ry)) =
                        to_buf(fixed(node.x), Fixed::ZERO, fixed(node.y), rad_w)
                    {
                        out.push_light(PointLight {
                            cx,
                            cy,
                            rx,
                            ry,
                            r: 168,
                            g: 62,
                            b: 18,
                            intensity: (155 + (prog * Fixed::from_int(75)).to_int()).clamp(150, 235)
                                as i16,
                        });
                        out.push_heat(HeatZone {
                            cx,
                            cy: cy - ry / 3,
                            rx: (rx * 65 / 100).max(12),
                            ry: (ry * 75 / 100).max(14),
                            amp: ((2 * warp_scale) / 100).max(1) as i16,
                            phase: ((clock / 11) as i32) + cx * 3,
                        });
                    }
                }
                _ => {}
            }
        }

        // World Props: GlitchRift spacetime portals & glowing Elevators!
        for prop in &sim.world_props.props {
            if !prop.active || !sim.tower.live_at(prop.x, prop.y) {
                continue;
            }
            if prop.kind == PropKind::GlitchRift {
                if let Some((cx, cy, rx, ry)) = to_buf(
                    fixed(prop.x),
                    Fixed::ZERO,
                    fixed(prop.y),
                    Fixed::from_int(86),
                ) {
                    out.push_light(PointLight {
                        cx,
                        cy,
                        rx,
                        ry,
                        r: 84,
                        g: 24,
                        b: 122,
                        intensity: 195,
                    });
                    out.push_lens(GravityWarp {
                        cx,
                        cy,
                        rx,
                        ry,
                        strength: (((5 * warp_scale) / 100).clamp(2, 6)) as i16,
                        horizon_q8: 48,
                        rim: [248, 72, 196],
                        spin: spin_tick * 2,
                    });
                }
            } else if prop.kind == PropKind::ExplosiveBattery
                && prop.timer > Fixed::ZERO
                && let Some((cx, cy, rx, ry)) = to_buf(
                    fixed(prop.x),
                    Fixed::ZERO,
                    fixed(prop.y),
                    Fixed::from_int(145),
                )
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 136,
                    g: 48,
                    b: 18,
                    intensity: (185 + (flicker * 30) / 127).clamp(150, 225) as i16,
                });
            } else if prop.kind == PropKind::ElevatorPortal
                && let Some((cx, cy, rx, ry)) = to_buf(
                    fixed(prop.x),
                    Fixed::ZERO,
                    fixed(prop.y),
                    Fixed::from_int(78),
                )
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 26,
                    g: 108,
                    b: 92,
                    intensity: 160,
                });
            }
        }

        // FieldEvent hazards (`Relay`, `Carrier`, `Echo`) cast distinct floor illumination!
        for h in &sim.hazards {
            let HazardKind::Field(ev) = h.kind else {
                continue;
            };
            if !sim.tower.live_at(h.x, h.y) {
                continue;
            }
            let (r, g, b, rad) = match ev {
                FieldEvent::Relay(_) => (24, 128, 104, h.radius * Fixed::from_ratio(16, 10)),
                FieldEvent::Carrier(_) => (92, 32, 136, h.radius * Fixed::from_ratio(16, 10)),
                FieldEvent::Echo => (134, 52, 26, h.radius * Fixed::from_ratio(16, 10)),
                FieldEvent::Row(_, _) | FieldEvent::Column(_, _) => continue,
            };
            if let Some((cx, cy, rx, ry)) = to_buf(fixed(h.x), Fixed::ZERO, fixed(h.y), fixed(rad))
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r,
                    g,
                    b,
                    intensity: 175,
                });
            }
        }

        // Boss spell-card rings & OOM Supernova projectiles cast optical ripples + floor glow!
        for (kind, phase, t) in fx.spells() {
            if t > Fixed::from_ratio(15, 100)
                && let Some(boss) = sim.enemies.iter().find(|e| e.alive && e.kind == kind)
            {
                let wr = Fixed::from_int(66 + i32::from(phase) * 14)
                    * (Fixed::from_ratio(6, 10) + (Fixed::ONE - t) * Fixed::from_ratio(9, 10));
                if let Some((cx, cy, rx, ry)) =
                    to_buf(fixed(boss.x), Fixed::ZERO, fixed(boss.y), wr)
                {
                    out.push_light(PointLight {
                        cx,
                        cy,
                        rx: (rx * 12 / 10).max(24),
                        ry: (ry * 12 / 10).max(18),
                        r: 96,
                        g: 36,
                        b: 138,
                        intensity: ((t * Fixed::from_int(195)).to_int()).clamp(30, 200) as i16,
                    });
                    out.push_shock(ShockWarp {
                        cx,
                        cy,
                        rx,
                        ry,
                        band: (rx / 6).clamp(4, 9),
                        strength: (((4 * warp_scale) / 100).clamp(1, 5)) as i16,
                        tint: [228, 128, 255],
                    });
                }
            }
        }

        for proj in &sim.projectiles {
            if !sim.tower.live_at(proj.x, proj.y) {
                continue;
            }
            if proj.style == ProjStyle::OomSupernova
                && let Some((cx, cy, rx, ry)) = to_buf(
                    fixed(proj.x),
                    Fixed::ZERO,
                    fixed(proj.y),
                    fixed(proj.radius) * Fixed::from_int(3),
                )
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 122,
                    g: 84,
                    b: 138,
                    intensity: scale_friendly_i16(195, proj.from_player),
                });
                let oom_str = scale_friendly_i16(
                    (((5 * warp_scale) / 100).clamp(2, 6)) as i16,
                    proj.from_player,
                );
                if oom_str > 0 {
                    out.push_lens(GravityWarp {
                        cx,
                        cy,
                        rx,
                        ry,
                        strength: oom_str,
                        horizon_q8: 52,
                        rim: [255, 206, 82],
                        spin: spin_tick * 2,
                    });
                }
            }
        }

        // Up to 2 live chain-lightning arcs flash bright cyan floor illumination!
        for (a, b, life, friendly) in fx.chains().take(2) {
            let mx = (a.x + b.x) * Fixed::HALF;
            let my = (a.y + b.y) * Fixed::HALF;
            if let Some((cx, cy, rx, ry)) = to_buf(mx, Fixed::ZERO, my, Fixed::from_int(96)) {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 36,
                    g: 118,
                    b: 148,
                    intensity: scale_friendly_i16(
                        ((life * Fixed::from_int(900)).to_int()).clamp(40, 195) as i16,
                        friendly,
                    ),
                });
            }
        }

        // Time-dilation / Just-Dodge spacetime ripple around the hero!
        if sim.cam_shift_slow > Fixed::ZERO
            && let Some((cx, cy, rx, ry)) = to_buf(
                fixed(sim.player.x),
                Fixed::ZERO,
                fixed(sim.player.y),
                Fixed::from_int(72)
                    + (Fixed::ONE - sim.cam_shift_slow.clamp(Fixed::ZERO, Fixed::ONE))
                        * Fixed::from_int(140),
            )
        {
            out.push_shock(ShockWarp {
                cx,
                cy,
                rx,
                ry,
                band: (rx / 7).clamp(4, 10),
                strength: (((4 * warp_scale) / 100).clamp(1, 5)) as i16,
                tint: [92, 238, 255],
            });
        }

        // High-value Crate pickups cast warm golden treasure floor spill (bounded).
        let mut crate_lights = 0u8;
        for pickup in &sim.pickups {
            if !sim.tower.live_at(pickup.x, pickup.y) {
                continue;
            }
            if pickup.kind == PickupKind::Crate
                && crate_lights < 2
                && let Some((cx, cy, rx, ry)) = to_buf(
                    fixed(pickup.x),
                    Fixed::ZERO,
                    fixed(pickup.y),
                    Fixed::from_int(48),
                )
            {
                out.push_light(PointLight {
                    cx,
                    cy,
                    rx,
                    ry,
                    r: 82,
                    g: 62,
                    b: 16,
                    intensity: 145,
                });
                crate_lights += 1;
            }
        }

        // Tech Debt / ShopRobbed / Hurt pixel-glitch severity!
        if sim.debt.pct >= 100 {
            glitch_sev = glitch_sev.max(175);
            glitch_chroma = glitch_chroma.max(2);
        } else if sim.debt.pct >= 70 {
            glitch_sev = glitch_sev.max(68);
            glitch_chroma = glitch_chroma.max(1);
        }
        if game.shop_robbed_banner_ms > 0
            && game.clock_ms.saturating_sub(game.shop_robbed_banner_ms) < 4200
        {
            glitch_sev = glitch_sev.max(160);
            glitch_chroma = glitch_chroma.max(2);
        }
        if fx.hurt > Fixed::from_ratio(45, 100) {
            glitch_sev = glitch_sev.max(120);
            glitch_chroma = glitch_chroma.max(1);
        }
        if !shake_on {
            glitch_sev = (u16::from(glitch_sev) * 40 / 100) as u8;
            glitch_chroma = glitch_chroma.min(1);
        }
        out.glitch = GlitchState {
            intensity: glitch_sev,
            chroma_px: glitch_chroma,
            tick: (clock / 52) as u32,
        };

        // Under sustained mobile frame pressure, shed expensive full-buffer
        // floor warps and corner vignette while keeping primary dynamic lights.
        if crate::is_reduced_mobile_budget() {
            out.vignette = false;
            out.light_n = out.light_n.min(6);
            out.heat_n = 0;
            out.shock_n = 0;
            out.lens_n = 0;
            out.glitch.intensity = 0;
        }

        out
    }

    /// Apply dynamic point lighting, Bayer focal vignette, gravitational lensing,
    /// aerodynamic shockwave light refraction, heat-haze shimmer, and pixel glitch
    /// tearing directly to the `640×360` `RGBA8888` `FLOOR_BUF` slice.
    pub fn apply_to_buffer(
        &self,
        buf: &mut [u8],
        fw: usize,
        fh: usize,
        y_min: usize,
        y_max: usize,
    ) {
        let y_hi = y_max.min(fh);
        if fw == 0 || y_hi <= y_min || buf.len() < fw * fh * 4 {
            return;
        }
        let fw_i = fw as i32;
        let fh_i = fh as i32;

        // Projection keeps a margin outside the frame. Intersect in signed
        // coordinates first: a negative end cast to usize becomes a huge loop.
        let clip = |cx: i32, cy: i32, rx: i32, ry: i32| {
            let left = (cx - rx).max(0);
            let right = (cx + rx + 1).min(fw_i);
            let top = (cy - ry).max(y_min as i32);
            let bottom = (cy + ry + 1).min(y_hi as i32);
            if left >= right || top >= bottom {
                return None;
            }
            Some((left as usize..right as usize, top as usize..bottom as usize))
        };

        // Pass 1: Bayer 4×4 pixel-dithered subtle focal corner vignette (skips un-vignetted center!).
        if self.vignette {
            let cx = fw_i / 2;
            let cy = fh_i / 2;
            let inv_rx2 = ((1u64 << 24) / ((cx.max(1) as u64) * (cx.max(1) as u64))).max(1);
            let inv_ry2 = ((1u64 << 24) / ((cy.max(1) as u64) * (cy.max(1) as u64))).max(1);
            for py in y_min..y_hi {
                let dy = (py as i32 - cy).unsigned_abs() as u64;
                let dy_term = (dy * dy * inv_ry2) >> 16; // 0..256 at screen edge
                let row = &mut buf[py * fw * 4..(py + 1) * fw * 4];
                let brow = &BAYER4[py & 3];
                let skip_half = if dy_term < 168 {
                    ((((168 - dy_term) << 16) / inv_rx2).isqrt() as i32).max(0)
                } else {
                    0
                };
                let mid_lo = (cx - skip_half).clamp(0, fw_i) as usize;
                let mid_hi = (cx + skip_half + 1).clamp(0, fw_i) as usize;
                for range in [0..mid_lo, mid_hi..fw] {
                    for px in range {
                        let dst = &mut row[px * 4..px * 4 + 4];
                        if dst[3] == 0 {
                            continue;
                        }
                        let dx = (px as i32 - cx).unsigned_abs() as u64;
                        let d2 = ((dx * dx * inv_rx2) >> 16) + dy_term;
                        if d2 <= 168 {
                            continue;
                        }
                        let excess = (d2 - 168).min(340) as i32;
                        let raw = (excess * 193) >> 10;
                        let dither = (raw + ((brow[px & 3] - 7) >> 1)).clamp(0, 68);
                        let keep = 256 - ((dither & !7).max(0));
                        dst[0] = ((i32::from(dst[0]) * keep) >> 8) as u8;
                        dst[1] = ((i32::from(dst[1]) * keep) >> 8) as u8;
                        dst[2] = ((i32::from(dst[2]) * keep) >> 8) as u8;
                    }
                }
            }
        }

        // Pass 2: Dynamic World Point Lights with Bayer 4×4 pixel-art tonal quantization!
        for l in &self.lights[..self.light_n] {
            let Some((cols, rows)) = clip(l.cx, l.cy, l.rx, l.ry) else {
                continue;
            };
            let inv_rx2 = ((1u64 << 24) / ((l.rx.max(1) as u64) * (l.rx.max(1) as u64))).max(1);
            let inv_ry2 = ((1u64 << 24) / ((l.ry.max(1) as u64) * (l.ry.max(1) as u64))).max(1);
            let lr = i32::from(l.r);
            let lg = i32::from(l.g);
            let lb = i32::from(l.b);
            let inten = i32::from(l.intensity);
            for py in rows {
                let dy = (py as i32 - l.cy).unsigned_abs() as u64;
                let dy_q8 = (dy * dy * inv_ry2) >> 16;
                if dy_q8 >= 256 {
                    continue;
                }
                let row = &mut buf[py * fw * 4..(py + 1) * fw * 4];
                let brow = &BAYER4[py & 3];
                let rem_x = (((256 - dy_q8) << 16) / inv_rx2).isqrt() as i32 + 1;
                let px_lo = (l.cx - rem_x).clamp(cols.start as i32, cols.end as i32) as usize;
                let px_hi = (l.cx + rem_x + 1).clamp(cols.start as i32, cols.end as i32) as usize;
                for px in px_lo..px_hi {
                    let dx = (px as i32 - l.cx).unsigned_abs() as u64;
                    let d2 = ((dx * dx * inv_rx2) >> 16) + dy_q8;
                    if d2 >= 256 {
                        continue;
                    }
                    let dst = &mut row[px * 4..px * 4 + 4];
                    if dst[3] == 0 {
                        continue;
                    }
                    let rem = (256 - d2) as i32;
                    let fall = (rem * rem) >> 8; // 0..256 quadratic falloff
                    let raw = (fall * inten) >> 8;
                    // Bayer 4×4 quantized 16-bit light steps (step = 32 -> 8 crisp dithered tiers!).
                    let dithered = (raw + (brow[px & 3] - 7) * 2).clamp(0, 256);
                    let w = dithered & !31;
                    if w == 0 {
                        continue;
                    }
                    dst[0] = (i32::from(dst[0]) + ((lr * w) >> 8)).clamp(0, 255) as u8;
                    dst[1] = (i32::from(dst[1]) + ((lg * w) >> 8)).clamp(0, 255) as u8;
                    dst[2] = (i32::from(dst[2]) + ((lb * w) >> 8)).clamp(0, 255) as u8;
                }
            }
        }

        // Pass 3: Spatial Optical Warps (Gravity Lensing, Aerodynamic Shockwaves,
        // Heat-Haze Shimmer, and Pixel Glitch Scanline Tearing).
        let has_warp =
            self.lens_n > 0 || self.shock_n > 0 || self.heat_n > 0 || self.glitch.intensity > 0;
        if !has_warp {
            return;
        }

        let (copy_y0, copy_y1) = if self.glitch.intensity > 0 {
            (y_min, y_hi)
        } else {
            let mut wy0 = y_hi as i32;
            let mut wy1 = y_min as i32;
            for g in &self.lenses[..self.lens_n] {
                if let Some((_, rows)) = clip(g.cx, g.cy, g.rx, g.ry) {
                    wy0 = wy0.min(rows.start as i32 - 16);
                    wy1 = wy1.max(rows.end as i32 + 16);
                }
            }
            for s in &self.shocks[..self.shock_n] {
                let pad_x = s.rx + s.band + 2;
                let pad_y = s.ry + s.band + 2;
                if let Some((_, rows)) = clip(s.cx, s.cy, pad_x, pad_y) {
                    wy0 = wy0.min(rows.start as i32 - 12);
                    wy1 = wy1.max(rows.end as i32 + 12);
                }
            }
            for h in &self.heats[..self.heat_n] {
                if let Some((_, rows)) = clip(h.cx, h.cy, h.rx, h.ry) {
                    wy0 = wy0.min(rows.start as i32);
                    wy1 = wy1.max(rows.end as i32);
                }
            }
            let c0 = wy0.clamp(y_min as i32, y_hi as i32) as usize;
            let c1 = wy1.clamp(y_min as i32, y_hi as i32) as usize;
            if c0 >= c1 {
                return;
            }
            (c0, c1)
        };

        let needed = fw * fh * 4;
        OPTICS_SCRATCH.with(|cell| {
            let mut scratch = cell.borrow_mut();
            if scratch.len() < needed {
                scratch.resize(needed, 0);
            }
            let slice_start = copy_y0 * fw * 4;
            let slice_end = copy_y1 * fw * 4;
            scratch[slice_start..slice_end].copy_from_slice(&buf[slice_start..slice_end]);
            let src = &scratch[..needed];

            let sample_rgb = |sx_i: i32, sy_i: i32| -> [u8; 4] {
                let cx = sx_i.clamp(0, fw_i - 1) as usize;
                let cy = sy_i.clamp(copy_y0 as i32, copy_y1 as i32 - 1) as usize;
                let idx = (cy * fw + cx) * 4;
                [src[idx], src[idx + 1], src[idx + 2], src[idx + 3]]
            };

            // 3A. Spacetime Rift / Black Hole Gravitational Lensing (swirl + Einstein ring!).
            for g in &self.lenses[..self.lens_n] {
                let Some((cols, rows)) = clip(g.cx, g.cy, g.rx, g.ry) else {
                    continue;
                };
                let inv_rx = 1.0f32 / (g.rx.max(1) as f32);
                let inv_ry = 1.0f32 / (g.ry.max(1) as f32);
                let horizon = (g.horizon_q8 as f32) / 256.0;
                let str_f = f32::from(g.strength);
                let spin_dir = if g.spin >= 0 { 1.0f32 } else { -1.0f32 };
                for py in rows {
                    let ny = ((py as i32) - g.cy) as f32 * inv_ry;
                    let ny2 = ny * ny;
                    let row = &mut buf[py * fw * 4..(py + 1) * fw * 4];
                    for px in cols.clone() {
                        let dst = &mut row[px * 4..px * 4 + 4];
                        if dst[3] == 0 {
                            continue;
                        }
                        let nx = ((px as i32) - g.cx) as f32 * inv_rx;
                        let r2 = nx * nx + ny2;
                        if r2 >= 1.0 || r2 < 1e-4 {
                            continue;
                        }
                        let r = r2.sqrt();
                        let inv_r = 1.0 / r;
                        let ux = nx * inv_r;
                        let uy = ny * inv_r;
                        if r < horizon {
                            // Deep warped spacetime event horizon core.
                            let pull = (1.0 - r / horizon.max(0.05)) * str_f * 1.4;
                            let sp = sample_rgb(
                                px as i32 - (ux * pull) as i32,
                                py as i32 - (uy * pull) as i32,
                            );
                            if sp[3] > 0 {
                                dst[0] = (u16::from(sp[0]) * 45 / 100) as u8;
                                dst[1] = (u16::from(sp[1]) * 38 / 100) as u8;
                                dst[2] = (u16::from(sp[2]) * 68 / 100) as u8;
                            }
                            continue;
                        }
                        let t = 1.0 - r;
                        let lens_pull = t * t * str_f * 1.65;
                        let swirl = t * str_f * 1.15 * spin_dir;
                        let dx = (ux * lens_pull - uy * swirl).round() as i32;
                        let dy = (uy * lens_pull + ux * swirl).round() as i32;
                        let sp = sample_rgb(px as i32 + dx, py as i32 + dy);
                        if sp[3] == 0 {
                            continue;
                        }
                        // Einstein ring chromatic lensing halo right outside the event horizon!
                        let ring_d = (r - (horizon + 0.24)).abs();
                        if ring_d < 0.09 {
                            let sp_r = sample_rgb(px as i32 + dx + 1, py as i32 + dy);
                            let sp_b = sample_rgb(px as i32 + dx - 1, py as i32 + dy);
                            let rim_k = ((0.09 - ring_d) * 7.5).clamp(0.0, 0.55);
                            let inv_k = 1.0 - rim_k;
                            dst[0] = ((f32::from(sp_r[0]) * inv_k + f32::from(g.rim[0]) * rim_k)
                                as i32)
                                .clamp(0, 255) as u8;
                            dst[1] = ((f32::from(sp[1]) * inv_k + f32::from(g.rim[1]) * rim_k)
                                as i32)
                                .clamp(0, 255) as u8;
                            dst[2] = ((f32::from(sp_b[2]) * inv_k + f32::from(g.rim[2]) * rim_k)
                                as i32)
                                .clamp(0, 255) as u8;
                        } else {
                            dst[0] = sp[0];
                            dst[1] = sp[1];
                            dst[2] = sp[2];
                        }
                    }
                }
            }

            // 3B. Aerodynamic Explosion / Skill Shockwave Light Refraction + Chromatic Crest!
            for s in &self.shocks[..self.shock_n] {
                let pad_x = s.rx + s.band + 2;
                let pad_y = s.ry + s.band + 2;
                let Some((cols, rows)) = clip(s.cx, s.cy, pad_x, pad_y) else {
                    continue;
                };
                let inv_rx = 1.0f32 / (s.rx.max(1) as f32);
                let inv_ry = 1.0f32 / (s.ry.max(1) as f32);
                let band_norm = ((s.band as f32) * inv_rx).clamp(0.08, 0.42);
                let inner_r = (1.0 - band_norm).max(0.05);
                let outer_r = 1.0 + band_norm;
                let inner_r2 = inner_r * inner_r;
                let outer_r2 = outer_r * outer_r;
                let str_f = f32::from(s.strength);
                for py in rows {
                    let ny = ((py as i32) - s.cy) as f32 * inv_ry;
                    let ny2 = ny * ny;
                    let row = &mut buf[py * fw * 4..(py + 1) * fw * 4];
                    for px in cols.clone() {
                        let dst = &mut row[px * 4..px * 4 + 4];
                        if dst[3] == 0 {
                            continue;
                        }
                        let nx = ((px as i32) - s.cx) as f32 * inv_rx;
                        let r2 = nx * nx + ny2;
                        if r2 < inner_r2 || r2 > outer_r2 || r2 < 1e-4 {
                            continue;
                        }
                        let r = r2.sqrt();
                        let dist = (r - 1.0).abs();
                        if dist >= band_norm {
                            continue;
                        }
                        let wave = 1.0 - dist / band_norm;
                        let inv_r = 1.0 / r;
                        let ux = nx * inv_r;
                        let uy = ny * inv_r;
                        // Compress/bend background light radially across the pressure wave front!
                        let disp = wave * str_f;
                        let dx = (ux * disp).round() as i32;
                        let dy = (uy * disp).round() as i32;
                        let sx_g = px as i32 - dx;
                        let sy_g = py as i32 - dy;
                        let sp_g = sample_rgb(sx_g, sy_g);
                        if sp_g[3] == 0 {
                            continue;
                        }
                        // Prismatic 1-voxel-pixel R/B dispersion across supersonic wave crest!
                        let cdx = if ux >= 0.0 { 1 } else { -1 };
                        let sp_r = sample_rgb(sx_g - cdx, sy_g);
                        let sp_b = sample_rgb(sx_g + cdx, sy_g);
                        let glint = if wave > 0.68 {
                            ((wave - 0.68) * 105.0) as i32
                        } else {
                            0
                        };
                        dst[0] = (i32::from(sp_r[0]) + ((glint * i32::from(s.tint[0])) >> 8))
                            .clamp(0, 255) as u8;
                        dst[1] = (i32::from(sp_g[1]) + ((glint * i32::from(s.tint[1])) >> 8))
                            .clamp(0, 255) as u8;
                        dst[2] = (i32::from(sp_b[2]) + ((glint * i32::from(s.tint[2])) >> 8))
                            .clamp(0, 255) as u8;
                    }
                }
            }

            // 3C. Aerodynamic Heat-Haze Shimmer (rising sinusoidal horizontal refraction!).
            for h in &self.heats[..self.heat_n] {
                let Some((cols, rows)) = clip(h.cx, h.cy, h.rx, h.ry) else {
                    continue;
                };
                let inv_rx2 = ((1u64 << 24) / ((h.rx.max(1) as u64) * (h.rx.max(1) as u64))).max(1);
                let inv_ry2 = ((1u64 << 24) / ((h.ry.max(1) as u64) * (h.ry.max(1) as u64))).max(1);
                let amp = i32::from(h.amp);
                for py in rows {
                    let dy = (py as i32 - h.cy).unsigned_abs() as u64;
                    let dy_q8 = (dy * dy * inv_ry2) >> 16;
                    if dy_q8 >= 256 {
                        continue;
                    }
                    let wave = i32::from(SIN256[(((py as i32) * 19 + h.phase) & 255) as usize]);
                    let row = &mut buf[py * fw * 4..(py + 1) * fw * 4];
                    for px in cols.clone() {
                        let dst = &mut row[px * 4..px * 4 + 4];
                        if dst[3] == 0 {
                            continue;
                        }
                        let dx_abs = (px as i32 - h.cx).unsigned_abs() as u64;
                        let d2 = ((dx_abs * dx_abs * inv_rx2) >> 16) + dy_q8;
                        if d2 >= 256 {
                            continue;
                        }
                        let mask = (256 - d2) as i32;
                        // Horizontal rising heat ripple (`-amp..=+amp` voxel-pixels).
                        let shift = (wave * amp * mask + 16384) >> 15;
                        if shift == 0 {
                            continue;
                        }
                        let sp = sample_rgb(px as i32 + shift, py as i32);
                        if sp[3] > 0 {
                            dst[0] = sp[0].saturating_add(10);
                            dst[1] = sp[1].saturating_add(4);
                            dst[2] = sp[2].saturating_sub(4);
                        }
                    }
                }
            }

            // 3D. True Pixel Glitch Scanline Tearing & RGB Chromatic Channel Split!
            if self.glitch.intensity > 0 {
                let sev = i32::from(self.glitch.intensity);
                let strips = ((sev / 36) + 2).clamp(2, 7);
                let span_y = (y_hi - y_min).max(1) as u32;
                let chroma = i32::from(self.glitch.chroma_px).clamp(0, 2);
                for k in 0..strips {
                    let mut h = self
                        .glitch
                        .tick
                        .wrapping_mul(374_761_393)
                        .wrapping_add((k as u32).wrapping_mul(668_265_263));
                    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
                    let sy = y_min + ((h >> 8) % span_y) as usize;
                    let sh = (1 + ((h >> 20) % 4) as usize).min(y_hi.saturating_sub(sy));
                    let mag = 2 + ((h >> 16) as i32 % ((sev / 28).max(2) + 2)).clamp(1, 9);
                    let shift = if (h & 1) == 0 { mag } else { -mag };
                    for py in sy..(sy + sh) {
                        let row = &mut buf[py * fw * 4..(py + 1) * fw * 4];
                        for px in 0..fw {
                            let dst = &mut row[px * 4..px * 4 + 4];
                            if dst[3] == 0 {
                                continue;
                            }
                            let sx_base = px as i32 + shift;
                            let sp_g = sample_rgb(sx_base, py as i32);
                            if sp_g[3] == 0 {
                                continue;
                            }
                            if chroma > 0 {
                                let sp_r = sample_rgb(sx_base - chroma, py as i32);
                                let sp_b = sample_rgb(sx_base + chroma, py as i32);
                                dst[0] = sp_r[0];
                                dst[1] = sp_g[1];
                                dst[2] = sp_b[2];
                            } else {
                                dst[0] = sp_g[0];
                                dst[1] = sp_g[1];
                                dst[2] = sp_g[2];
                            }
                        }
                    }
                }
            }
        });
    }
}

/// Crisp 2px-voxel-grid airborne optical accents painted above `StackViewport`
/// so heat shimmer motes, shockwave prismatic crest arcs, spacetime rift tears,
/// and foreground glitch slivers harmonize seamlessly with the warped floor!
pub fn paint_airborne_optics(p: &mut ArenaPainter<'_, '_>, cam: Camera, view: Rect, game: &Game) {
    let sim = &game.sim;
    let fx = &game.fx;
    let clock = game.clock_ms;
    let squash = Fixed::sin_deg(cam.pitch_deg).max(Fixed::from_ratio(34, 100));

    let friendly_alpha = crate::settings::friendly_vfx_alpha_u8();
    // 1. Prismatic aerodynamic shockwave glint arcs riding above large blasts!
    for (pos, radius, t, color, kind, friendly) in fx.rings() {
        if kind != 6 || t <= Fixed::from_ratio(22, 100) {
            continue;
        }
        let progress = (Fixed::ONE - t).clamp(Fixed::ZERO, Fixed::ONE);
        let wave_r = radius * (Fixed::from_ratio(48, 100) + progress * Fixed::from_ratio(128, 100));
        let base = [pos.x, fixed(10.0), pos.y];
        let Some(c) = project(cam, view, base) else {
            continue;
        };
        let [right, up, depth] = to_camera(cam, base);
        let scale = project_camera_space(cam, view, right, up, depth)
            .map(|(_, s)| s)
            .unwrap_or(Fixed::ONE);
        let rx = (wave_r * scale).max(Fixed::from_int(8));
        let ry = rx * squash;
        let alpha = ((t * Fixed::from_int(150)).to_int()).clamp(20, 145) as u8;
        let ring_scale = if friendly { friendly_alpha } else { 255 };
        // Subtle dual chromatic dispersion crescent glints (cyan outer / warm inner)!
        p.with_alpha_scale(ring_scale, |p| {
            p.with_world_depth(cam, base, -wave_r * Fixed::from_ratio(4, 10), |p| {
                p.pixel_ring_ellipse(
                    Point::new(c.x + Fixed::from_int(2), c.y),
                    rx,
                    ry,
                    Color::rgba(92, 242, 255, alpha / 3),
                    Fixed::from_int(2),
                );
                p.pixel_ring_ellipse(
                    Point::new(c.x - Fixed::from_int(2), c.y),
                    rx,
                    ry,
                    Color {
                        a: alpha / 3,
                        ..color
                    },
                    Fixed::from_int(2),
                );
            });
        });
    }

    // 2. Rising 2px aerodynamic heat-shimmer glint bars over active BurningOil puddles!
    if !crate::is_reduced_mobile_budget() {
        let heat_tick = (clock / 32) as i32;
        for patch in &sim.world_props.patches {
            if !patch.active
                || patch.kind != SurfaceKind::BurningOil
                || !sim.tower.live_at(patch.x, patch.y)
            {
                continue;
            }
            let seed = patch.x.to_int() ^ (patch.y.to_int() * 3);
            for k in 0..3i32 {
                let phase = (heat_tick + k * 19 + seed).rem_euclid(42);
                let lift = Fixed::from_int(12 + phase);
                let sway =
                    Fixed::from_int(i32::from(SIN256[((phase * 9 + k * 70) & 255) as usize]) / 24);
                let wx = fixed(patch.x) + Fixed::from_int((k - 1) * 22) + sway;
                let wz = fixed(patch.y) + Fixed::from_int(((k * 17) % 24) - 12);
                let wpt = [wx, lift, wz];
                if let Some(pt) = project(cam, view, wpt) {
                    let a = ((42 - phase) * 3).clamp(18, 96) as u8;
                    let px = (pt.x.to_int() & !1) - 4;
                    let py = pt.y.to_int() & !1;
                    p.with_world_depth(cam, wpt, Fixed::from_int(-3), |p| {
                        p.fill(
                            Rect::new(
                                Fixed::from_int(px),
                                Fixed::from_int(py),
                                Fixed::from_int(8),
                                Fixed::from_int(2),
                            ),
                            Color::rgba(255, 224, 152, a),
                            Fixed::ZERO,
                        );
                    });
                }
            }
        }
    }

    // 3. Spacetime fracture cracks around GlitchRift portals & Black Holes!
    let rift_tick = (clock / 48) as i32;
    for bh in &sim.black_holes {
        if !bh.active || !sim.tower.live_at(bh.x, bh.y) {
            continue;
        }
        let base = [fixed(bh.x), fixed(8.0), fixed(bh.y)];
        if let Some(c) = project(cam, view, base) {
            let [right, up, depth] = to_camera(cam, base);
            let scale = project_camera_space(cam, view, right, up, depth)
                .map(|(_, s)| s)
                .unwrap_or(Fixed::ONE);
            let rx =
                (fixed(bh.radius) * scale * Fixed::from_ratio(82, 100)).max(Fixed::from_int(12));
            let ry = rx * squash;
            p.with_alpha_scale(friendly_alpha, |p| {
                p.with_world_depth(cam, base, -fixed(bh.radius) * Fixed::HALF, |p| {
                    for k in 0..2i32 {
                        let ang = Fixed::from_int((rift_tick * 29 + k * 180) % 360);
                        let a0 = Point::new(
                            c.x + Fixed::cos_deg(ang) * rx,
                            c.y + Fixed::sin_deg(ang) * ry,
                        );
                        let ang2 = ang + Fixed::from_int(38);
                        let a1 = Point::new(
                            c.x + Fixed::cos_deg(ang2) * rx * Fixed::from_ratio(112, 100),
                            c.y + Fixed::sin_deg(ang2) * ry * Fixed::from_ratio(112, 100),
                        );
                        p.line(a0, a1, Color::rgba(92, 244, 255, 175), Fixed::from_int(2));
                        p.line(
                            Point::new(a0.x - Fixed::from_int(2), a0.y),
                            Point::new(a1.x - Fixed::from_int(2), a1.y),
                            Color::rgba(248, 72, 212, 160),
                            Fixed::from_int(2),
                        );
                    }
                });
            });
        }
    }

    // 4. Crisp foreground 2px RGB glitch slivers during Debt 100%, 404 Boss, BSOD, or ShopRobbed!
    let mut fg_glitch = 0u8;
    if sim.debt.pct >= 100 {
        fg_glitch = fg_glitch.max(165);
    }
    if game.shop_robbed_banner_ms > 0
        && game.clock_ms.saturating_sub(game.shop_robbed_banner_ms) < 4200
    {
        fg_glitch = fg_glitch.max(150);
    }
    if sim.enemies.iter().any(|e| {
        e.alive && (e.boss_role == BossRole::Undefined404 || e.stagger_timer > Fixed::ZERO)
    }) {
        fg_glitch = fg_glitch.max(145);
    }
    let morph_glitch = sim.boss_arena.glitch_morph_flash > Fixed::ZERO;
    if morph_glitch {
        fg_glitch = fg_glitch.max(245);
    }
    if fg_glitch > 0 && crate::settings::shake() && !crate::is_reduced_mobile_budget() {
        let gt = (clock / if morph_glitch { 32 } else { 56 }) as u32;
        let vw = view.w.to_int().max(64);
        let vh = view.h.to_int().max(64);
        let count = if morph_glitch {
            9
        } else if fg_glitch >= 160 {
            5
        } else {
            3
        };
        for k in 0..count {
            let mut h = gt
                .wrapping_mul(265_443_576)
                .wrapping_add((k as u32).wrapping_mul(1_597_334_677));
            h = (h ^ (h >> 15)).wrapping_mul(2_246_822_519);
            let gx = view.x.to_int() + ((h & 0xFFFF) as i32 % (vw - 48).max(16));
            let gy = view.y.to_int() + (((h >> 16) & 0xFFFF) as i32 % (vh - 16).max(16));
            let gw = (24 + ((h >> 8) as i32 % if morph_glitch { 96 } else { 56 })) & !1;
            let sx = gx & !1;
            let sy = gy & !1;
            let sliver_a = if morph_glitch { 158 } else { 118 };
            p.fill(
                Rect::new(
                    Fixed::from_int(sx - 2),
                    Fixed::from_int(sy),
                    Fixed::from_int(gw),
                    Fixed::from_int(2),
                ),
                Color::rgba(255, 48, 168, sliver_a),
                Fixed::ZERO,
            );
            p.fill(
                Rect::new(
                    Fixed::from_int(sx + 2),
                    Fixed::from_int(sy + 2),
                    Fixed::from_int(gw),
                    Fixed::from_int(2),
                ),
                Color::rgba(64, 244, 255, sliver_a),
                Fixed::ZERO,
            );
            if morph_glitch && (k & 1) == 0 {
                p.fill(
                    Rect::new(
                        Fixed::from_int(sx),
                        Fixed::from_int(sy - 2),
                        Fixed::from_int((gw * 3 / 4).max(14) & !1),
                        Fixed::from_int(2),
                    ),
                    Color::rgba(116, 255, 68, 138),
                    Fixed::ZERO,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offscreen_optics_in_projection_margin_leave_floor_untouched() {
        // collect() keeps an eight-pixel margin. A light or lens can be fully
        // outside the buffer, and a shockwave can be outside even with its band.
        let original = [128u8; 32 * 32 * 4];
        for (cx, cy) in [(-18, 16), (16, -18), (49, 16), (16, 49)] {
            let mut field = OpticsField::empty();
            field.vignette = false;
            field.push_lens(GravityWarp {
                cx,
                cy,
                rx: 16,
                ry: 16,
                strength: 5,
                ..Default::default()
            });
            field.push_shock(ShockWarp {
                cx,
                cy,
                rx: 11,
                ry: 11,
                band: 3,
                strength: 4,
                ..Default::default()
            });
            field.push_light(PointLight {
                cx,
                cy,
                rx: 16,
                ry: 16,
                r: 120,
                intensity: 200,
                ..Default::default()
            });
            field.push_heat(HeatZone {
                cx,
                cy,
                rx: 16,
                ry: 16,
                amp: 2,
                phase: 17,
            });
            let mut buf = original;
            field.apply_to_buffer(&mut buf, 32, 32, 0, 32);
            assert_eq!(buf, original);
        }
    }

    #[test]
    fn partially_visible_light_only_draws_in_active_floor_rows() {
        let mut field = OpticsField::empty();
        field.vignette = false;
        field.push_light(PointLight {
            cx: -1,
            cy: 3,
            rx: 8,
            ry: 8,
            r: 100,
            intensity: 240,
            ..Default::default()
        });
        let mut buf = [128u8; 8 * 8 * 4];
        field.apply_to_buffer(&mut buf, 8, 8, 3, 5);
        assert!(buf[3 * 32] > 128);
        assert!(buf[4 * 32] > 128);
        assert!(
            buf[..3 * 32]
                .iter()
                .chain(&buf[5 * 32..])
                .all(|&v| v == 128)
        );

        // A clipped-out row range must not reach the warp scratch slice.
        field.glitch.intensity = 100;
        let before = buf;
        field.apply_to_buffer(&mut buf, 8, 8, 9, 12);
        assert_eq!(buf, before);

        // Off-left / off-right ellipse centers whose upper/lower scanline chords
        // fall completely outside [0, fw) must clamp cleanly without underflow.
        let mut edge = OpticsField::empty();
        edge.vignette = false;
        for cx in [-10, 42] {
            edge.push_light(PointLight {
                cx,
                cy: 16,
                rx: 16,
                ry: 16,
                r: 120,
                intensity: 240,
                ..Default::default()
            });
        }
        let mut wide = [128u8; 32 * 32 * 4];
        edge.apply_to_buffer(&mut wide, 32, 32, 0, 32);
        assert!(wide[16 * 32 * 4] > 128);
        assert!(wide[(16 * 32 + 31) * 4] > 128);
    }

    #[test]
    fn optics_lighting_and_warps_modify_pixels_safely() {
        let fw = 64usize;
        let fh = 48usize;
        let mut buf = vec![0u8; fw * fh * 4];
        for y in 0..fh {
            for x in 0..fw {
                let i = (y * fw + x) * 4;
                // Distinct checker stone pattern so spatial warps visibly displace texels.
                let v = if ((x / 4) + (y / 4)) & 1 == 0 {
                    110u8
                } else {
                    70u8
                };
                buf[i] = v;
                buf[i + 1] = v;
                buf[i + 2] = v + 10;
                buf[i + 3] = 255;
            }
        }
        let orig = buf.clone();
        let mut f = OpticsField::empty();
        f.push_light(PointLight {
            cx: 20,
            cy: 20,
            rx: 14,
            ry: 10,
            r: 120,
            g: 60,
            b: 10,
            intensity: 220,
        });
        f.push_shock(ShockWarp {
            cx: 32,
            cy: 24,
            rx: 16,
            ry: 12,
            band: 5,
            strength: 4,
            tint: [255, 180, 90],
        });
        f.push_lens(GravityWarp {
            cx: 48,
            cy: 24,
            rx: 14,
            ry: 10,
            strength: 5,
            horizon_q8: 64,
            rim: [210, 120, 255],
            spin: 12,
        });
        f.push_heat(HeatZone {
            cx: 18,
            cy: 30,
            rx: 12,
            ry: 10,
            amp: 2,
            phase: 17,
        });
        f.glitch = GlitchState {
            intensity: 180,
            chroma_px: 2,
            tick: 7,
        };
        f.apply_to_buffer(&mut buf, fw, fh, 0, fh);
        assert_ne!(buf, orig, "optics field should visibly light & warp buffer");
        // Lit center should be warmer than original.
        let lit_i = (20 * fw + 20) * 4;
        assert!(
            buf[lit_i] > orig[lit_i],
            "warm firelight should brighten red channel"
        );
    }
}
