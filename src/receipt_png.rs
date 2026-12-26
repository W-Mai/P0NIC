//! Offscreen 480x760 Thermal Exit Receipt PNG renderer (zero extra crates).

use std::cell::OnceCell;

use mirui::render::font::{Font, GlyphKind};
use mirui::types::Fixed;
use mirui_sprite_stack::raster::{
    Frame as VoxelFrame, Workspace,
    sprites::{ProjectedStack, StackTransform, VoxelScratch, draw_steep_faces, should_use_steep},
};
use mirui_sprite_stack::{Camera, ViewProjection};

use crate::data::{CharacterId, MiddlewareId, WeaponId};
use crate::i18n::Lang;
use crate::sim::{EndingId, KpiProtocol, RingArchetype, RunMode};
use crate::view::models::{ModelKind, model};

pub const RECEIPT_W: u32 = 480;
pub const RECEIPT_H: u32 = 760;

const W: usize = RECEIPT_W as usize;
const H: usize = RECEIPT_H as usize;
const PAD_X: i32 = 24;
const CONTENT_R: i32 = 456;

// Thermal paper & dot-matrix ink palette.
const BG_NIGHT: [u8; 4] = [15, 13, 28, 255]; // #0F0D1C
const PAPER: [u8; 4] = [244, 238, 223, 255]; // #F4EEDF
const PAPER_SHADE: [u8; 4] = [232, 225, 207, 255];
const PAPER_INSET: [u8; 4] = [236, 229, 212, 255];
const PAPER_BORDER: [u8; 4] = [194, 184, 162, 255];
const INK: [u8; 4] = [24, 26, 36, 255]; // #181A24
const INK_SOFT: [u8; 4] = [84, 80, 72, 255];
const INK_MUTE: [u8; 4] = [132, 126, 114, 255];

const GOLD_DARK: [u8; 4] = [164, 106, 10, 255];
const GOLD: [u8; 4] = [206, 140, 20, 255];
const GOLD_HI: [u8; 4] = [248, 206, 86, 255];
const GOLD_TINT: [u8; 4] = [251, 242, 214, 255];

const CYAN_DARK: [u8; 4] = [18, 122, 156, 255];
const CYAN: [u8; 4] = [32, 154, 192, 255];
const CYAN_TINT: [u8; 4] = [218, 240, 248, 255];

const GREEN_STAMP: [u8; 4] = [20, 122, 75, 255];
const GREEN_TINT: [u8; 4] = [224, 242, 231, 255];

const RED_STAMP: [u8; 4] = [184, 38, 52, 255];
const RED_TINT: [u8; 4] = [248, 226, 226, 255];

const BAR_WEAPON: [u8; 4] = [44, 56, 84, 255];
const BAR_WEAPON_HI: [u8; 4] = [74, 90, 126, 255];
const TRACK_BG: [u8; 4] = [226, 218, 199, 255];

const PORTRAIT_BG: [u8; 4] = [25, 28, 43, 255];
const PORTRAIT_GRID: [u8; 4] = [36, 40, 62, 255];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReceiptRingSlot {
    pub kind: u8, // 0 = empty, 1 = weapon, 2 = middleware
    pub tier: u8,
    pub weapon: Option<WeaponId>,
    pub middleware: Option<MiddlewareId>,
    pub damage: u64,
    pub share_pct: u8,
}

#[derive(Clone, Debug)]
pub struct ReceiptPngInput {
    pub lang: Lang,
    pub version: &'static str,
    pub character: CharacterId,
    pub tainted: bool,
    pub mode: RunMode,
    pub victory: bool,
    pub clocked_out: bool,
    pub ending: EndingId,
    pub floor: u8,
    pub wave: u32,
    pub lap: u8,
    pub kills: u32,
    pub materials: i32,
    pub peak_debt: u8,
    pub damage_dealt: u64,
    pub duration_secs: u32,
    pub score: u32,
    pub seed_code: String,
    pub seed_bits: u64,
    pub archetype: RingArchetype,
    pub protocol: KpiProtocol,
    pub closed_loop: bool,
    pub slots: [ReceiptRingSlot; 6],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiptShareOutcome {
    Downloaded,
    Shared,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReceiptPngStatus {
    #[default]
    Idle,
    Saved,
    Shared,
    Failed,
}

struct ReceiptFonts {
    primary: Font,
    patch: Font,
}

thread_local! {
    static FONTS: OnceCell<ReceiptFonts> = const { OnceCell::new() };
}

fn with_fonts<R>(f: impl FnOnce(&ReceiptFonts) -> R) -> R {
    FONTS.with(|cell| {
        let fonts = cell.get_or_init(|| {
            let primary = Font::from_mirx("ArkPixel", 12, crate::ui_font_bytes())
                .expect("decode receipt primary font");
            let patch = Font::from_mirx("ArkPixelPatch", 12, crate::patch_font_bytes())
                .expect("decode receipt patch font");
            ReceiptFonts { primary, patch }
        });
        f(fonts)
    })
}

/// Render a 480x760 RGBA Thermal Exit Receipt PNG into standard PNG bytes.
pub fn render_receipt_png(input: &ReceiptPngInput) -> Vec<u8> {
    let mut canvas = Canvas::new(W, H);
    draw_paper_and_edges(&mut canvas);
    with_fonts(|fonts| {
        draw_header(&mut canvas, fonts, input);
        draw_hero_stamp(&mut canvas, fonts, input);
        draw_ring_topology(&mut canvas, fonts, input);
        draw_dps_bars(&mut canvas, fonts, input);
        draw_kpi_rows(&mut canvas, fonts, input);
        draw_barcode(&mut canvas, fonts, input);
    });
    encode_png_rgba(&canvas.pixels, RECEIPT_W, RECEIPT_H)
}

// ---------------------------------------------------------------------------
// Band 0: Thermal Paper Grain + Top/Bottom 10px Serrated Tear Edges
// ---------------------------------------------------------------------------

#[inline(never)]
fn draw_paper_and_edges(c: &mut Canvas) {
    // Fill dark backdrop first so serrated tear valleys reveal #0F0D1C cleanly.
    c.fill_all(BG_NIGHT);

    // Fill warm ivory paper across y = 10..750 with subtle horizontal thermal scanlines & grain.
    for y in 10..(H - 10) {
        let band_delta: i16 = if (y & 3) == 0 {
            -3
        } else if (y & 3) == 2 {
            1
        } else {
            0
        };
        let row_off = y * W * 4;
        for x in 0..W {
            let hash = ((x as u32).wrapping_mul(374_761_393)
                ^ (y as u32).wrapping_mul(668_265_263))
            .rotate_left(13)
            .wrapping_mul(1_274_126_177);
            let grain: i16 = match hash & 15 {
                0 => -4,
                1 => 3,
                _ => 0,
            };
            let edge_shade: i16 = if !(3..W - 3).contains(&x) {
                -10
            } else if !(6..W - 6).contains(&x) {
                -4
            } else {
                0
            };
            let d = band_delta + grain + edge_shade;
            let idx = row_off + x * 4;
            c.pixels[idx] = (i16::from(PAPER[0]) + d).clamp(0, 255) as u8;
            c.pixels[idx + 1] = (i16::from(PAPER[1]) + d).clamp(0, 255) as u8;
            c.pixels[idx + 2] = (i16::from(PAPER[2]) + d).clamp(0, 255) as u8;
            c.pixels[idx + 3] = 255;
        }
    }

    // Top 10px serrated tear edge (30 symmetric triangular teeth, 16px period).
    const TOOTH_W: i32 = 16;
    const HALF_T: i32 = 8;
    for x in 0..(W as i32) {
        let local = x % TOOTH_W;
        let dist = (local - HALF_T).abs(); // 0 at peak, 8 at valley
        let top_y = 2 + dist; // 2..=10
        for y in top_y..10 {
            let col = if y == top_y { PAPER_SHADE } else { PAPER };
            c.put_px(x, y, col);
        }
    }

    // Bottom 10px serrated tear edge (y = 750..760).
    for x in 0..(W as i32) {
        let local = x % TOOTH_W;
        let dist = (local - HALF_T).abs();
        let bot_y = (H as i32 - 2) - dist; // 758 down to 750
        for y in (H as i32 - 10)..bot_y {
            let col = if y + 1 == bot_y { PAPER_SHADE } else { PAPER };
            c.put_px(x, y, col);
        }
    }
}

// ---------------------------------------------------------------------------
// Band 1 (y = 0..108): Header Title, Subtitle & Optional KPI Protocol Stamp
// ---------------------------------------------------------------------------

#[inline(never)]
fn draw_header(c: &mut Canvas, fonts: &ReceiptFonts, input: &ReceiptPngInput) {
    let zh = input.lang == Lang::Zh;
    let title = if zh {
        "P0NIC // 离职结算单"
    } else {
        "P0NIC // EXIT RECEIPT"
    };

    // Optional red-framed KPI protocol stamp on top-right when protocol is active.
    let mut title_max_w = CONTENT_R - PAD_X;
    if input.protocol.0 != 0 {
        let bonus = input.protocol.score_mult_pct().saturating_sub(100);
        let stamp_txt = format!("[KPI +{bonus}%]");
        let tw = measure_text(fonts, &stamp_txt, 12);
        let sw = (tw + 14).max(86);
        let sx = CONTENT_R - sw;
        let sy = 24;
        let sh = 24;
        c.fill_rect(sx, sy, sw, sh, RED_TINT);
        c.stroke_rect(sx, sy, sw, sh, 2, RED_STAMP);
        c.stroke_rect(sx + 3, sy + 3, sw - 6, sh - 6, 1, RED_STAMP);
        let tx = sx + (sw - tw) / 2;
        draw_text(c, fonts, &stamp_txt, tx, sy + 6, 12, RED_STAMP);
        title_max_w = (sx - PAD_X - 8).max(160);
    }

    // 24px pixel title.
    draw_text_clipped(c, fonts, title, PAD_X, 24, 24, INK, title_max_w);

    // 12px subtitle: v{version} · <mode> · SEED {seed_code}
    let mode_label = format_mode_label(input);
    let ver = input.version.trim_start_matches('v');
    let sub = format!(
        "v{} \u{00B7} {} \u{00B7} SEED {}",
        ver, mode_label, input.seed_code
    );
    draw_text_clipped(c, fonts, &sub, PAD_X, 58, 12, INK_SOFT, CONTENT_R - PAD_X);

    // Secondary receipt slip line: thermal voucher tag on left, protocol heat on right.
    let slip_left = if zh {
        "离职战报单 // 仅限本人核对"
    } else {
        "EXIT VOUCHER // THERMAL COPY"
    };
    draw_text(c, fonts, slip_left, PAD_X, 76, 12, INK_MUTE);
    let slip_right = if input.protocol.0 != 0 {
        let heat = input.protocol.heat_points();
        if zh {
            format!("高热 KPI {heat}/14")
        } else {
            format!("HEAT {heat}/14")
        }
    } else if zh {
        "标准协议".to_string()
    } else {
        "STANDARD".to_string()
    };
    draw_text_right(c, fonts, &slip_right, CONTENT_R, 76, 12, INK_MUTE);

    // Double thermal divider closing Band 1.
    c.fill_rect(PAD_X, 96, CONTENT_R - PAD_X, 2, INK);
    c.dotted_hline(PAD_X, CONTENT_R, 102, 4, 2, INK_MUTE);
}

// ---------------------------------------------------------------------------
// Band 2 (y = 112..252): Offscreen 104x104 Hero Portrait + Stamp + Archetype
// ---------------------------------------------------------------------------

#[inline(never)]
fn rasterize_hero_portrait(character: CharacterId, size: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    let vm = model(ModelKind::Player(character));
    let spacing = Fixed::from_ratio(vm.stack.spacing_q8(), 256);
    let height = Fixed::from_int(i32::from(vm.layers)) * spacing;
    let center_y = height / 2;
    let reach = (vm.radius + Fixed::from_int(6)).max(height / 2 + Fixed::from_int(6));

    let cam = Camera {
        center: [Fixed::ZERO, center_y, Fixed::ZERO],
        yaw_deg: Fixed::ZERO,
        pitch_deg: Fixed::from_int(32),
        roll_deg: Fixed::ZERO,
        scale: Fixed::from_int((size as i32).saturating_sub(14).max(16)) / (reach * 2),
        focal_distance: None,
        range: Fixed::from_int(128),
    };

    let Ok(vp) = ViewProjection::from_camera(cam, [size, size]) else {
        return rgba;
    };
    let basis_cam = Camera {
        center: [Fixed::ZERO; 3],
        ..cam
    };
    let Ok(basis_vp) = ViewProjection::from_camera(basis_cam, [size, size]) else {
        return rgba;
    };
    let proj = vp.projection();

    // 3/4 isometric hero pose facing down-right toward the camera.
    let yaw = Fixed::from_int(-28);
    let (sy, cy) = (Fixed::sin_deg(yaw), Fixed::cos_deg(yaw));
    let local_axes = [
        [Fixed::ONE, Fixed::ZERO, Fixed::ZERO],
        [Fixed::ZERO, Fixed::ZERO, Fixed::ONE],
        [Fixed::ZERO, Fixed::ONE, Fixed::ZERO],
    ];
    let axes = local_axes.map(|[x, y, z]| [x * cy + z * sy, y, z * cy - x * sy]);
    let offset = [Fixed::ZERO, -center_y, Fixed::ZERO];
    let mut transform = StackTransform::from_basis(offset, axes, |v| {
        let cp = basis_vp.world_to_camera(v);
        [cp.right, cp.depth, cp.up]
    });
    transform.layer_spacing = spacing;
    let pivots = vm.stack.pivot_q8().map(|p| Fixed::from_ratio(p, 256));
    for (i, n) in vm.stack.extent().into_iter().enumerate() {
        let pivot = pivots[i];
        let len = Fixed::from(if i == 2 { n.saturating_sub(1) } else { n });
        let mut radius = pivot.abs().max((len - pivot).abs());
        if i == 2 {
            radius = radius * transform.layer_spacing + Fixed::HALF;
        }
        transform.depth_radius += transform.axes[i][1].abs() * radius;
    }

    let mut lut = [0u32; 256];
    let pal = vm.stack.palette();
    let count = pal.len().min(lut.len());
    for i in 0..count {
        let [r, g, b, a] = pal[i];
        lut[i] = u32::from_le_bytes([r, g, b, a]);
    }
    let colors = &lut[..count];

    let Ok(mut frame) = VoxelFrame::new(size, size) else {
        return rgba;
    };
    let Ok(mut work) = Workspace::new(size, size) else {
        return rgba;
    };
    let ext = vm.stack.extent().map(|v| v.clamp(1, 64));
    let scratch_opt =
        VoxelScratch::required_bytes(ext).and_then(|b| VoxelScratch::new(ext, b).ok());

    work.with_canvas(&mut frame, |tile| {
        tile.color.bytes.fill(0);
        tile.depth.fill(Fixed::MAX);
        if let Some(mut scratch) = scratch_opt {
            if should_use_steep(&transform, &proj)
                && draw_steep_faces(vm.stack, transform, &proj, tile, &mut scratch, |i| {
                    colors[usize::from(i)]
                })
            {
                rgba.copy_from_slice(tile.color.bytes);
                return;
            }
            if let Some(mut stack) =
                ProjectedStack::<128>::new(vm.stack, transform, &proj, Fixed::ONE, |_, _| {
                    Some(Fixed::ZERO)
                })
            {
                stack.prepare_regions(&proj);
                stack
                    .view()
                    .draw_with_scratch(tile, &proj, &mut scratch, |s| colors[usize::from(s.color)]);
            }
        } else if let Some(mut stack) =
            ProjectedStack::<128>::new(vm.stack, transform, &proj, Fixed::ONE, |_, _| {
                Some(Fixed::ZERO)
            })
        {
            stack.prepare_regions(&proj);
            stack
                .view()
                .draw(tile, &proj, |s| colors[usize::from(s.color)]);
        }
        rgba.copy_from_slice(tile.color.bytes);
    });
    rgba
}

#[inline(never)]
fn draw_hero_stamp(c: &mut Canvas, fonts: &ReceiptFonts, input: &ReceiptPngInput) {
    let zh = input.lang == Lang::Zh;

    // Left 104x104 dark-ink portrait frame at exact Spec coordinates (x=24..128, y=120..224).
    const PX: i32 = 24;
    const PY: i32 = 120;
    const PS: i32 = 104;

    c.fill_rect(PX, PY, PS, PS, PORTRAIT_BG);
    // Subtle 8px studio blueprint grid inside portrait backdrop.
    for gx in (PX + 8..PX + PS - 4).step_by(8) {
        c.fill_rect(gx, PY + 4, 1, PS - 8, PORTRAIT_GRID);
    }
    for gy in (PY + 8..PY + PS - 4).step_by(8) {
        c.fill_rect(PX + 4, gy, PS - 8, 1, PORTRAIT_GRID);
    }
    // Subtle ground pedestal disc shadow beneath hero feet.
    c.fill_ellipse(PX + PS / 2, PY + PS - 16, 26, 8, [12, 14, 24, 185]);

    // Composite offscreen voxel hero portrait with 1px dark silhouette rim.
    let portrait = rasterize_hero_portrait(input.character, PS as usize);
    let inner_lo = 3usize;
    let inner_hi = (PS as usize) - 3;
    // Pass 1: subtle warm-ivory/dark rim halo around opaque hero silhouette for extra pop.
    for y in inner_lo..inner_hi {
        for x in inner_lo..inner_hi {
            if portrait[(y * PS as usize + x) * 4 + 3] > 0 {
                continue;
            }
            let neighbor_opaque = portrait[((y - 1) * PS as usize + x) * 4 + 3] > 0
                || portrait[((y + 1) * PS as usize + x) * 4 + 3] > 0
                || portrait[(y * PS as usize + x - 1) * 4 + 3] > 0
                || portrait[(y * PS as usize + x + 1) * 4 + 3] > 0;
            if neighbor_opaque {
                c.blend_px(PX + x as i32, PY + y as i32, [10, 12, 20, 210]);
            }
        }
    }
    // Pass 2: hero voxel pixels.
    for y in inner_lo..inner_hi {
        for x in inner_lo..inner_hi {
            let off = (y * PS as usize + x) * 4;
            let a = portrait[off + 3];
            if a > 0 {
                let mut col = [portrait[off], portrait[off + 1], portrait[off + 2], a];
                if input.tainted {
                    // Subtle crimson-violet aura shift on tainted heroes.
                    col[0] = col[0].saturating_add(10);
                    col[2] = col[2].saturating_add(14);
                }
                c.blend_px(PX + x as i32, PY + y as i32, col);
            }
        }
    }

    // Outer charcoal frame + inner gold rim + corner pixel ticks.
    c.stroke_rect(PX, PY, PS, PS, 2, INK);
    c.stroke_rect(
        PX + 2,
        PY + 2,
        PS - 4,
        PS - 4,
        1,
        if input.tainted { RED_STAMP } else { GOLD },
    );
    // Tiny label bar under portrait (y = 228..242).
    let id_tag = if input.tainted {
        if zh {
            "员工档案 [里]"
        } else {
            "ID: TAINTED"
        }
    } else if zh {
        "员工档案"
    } else {
        "HERO FILE"
    };
    let tag_w = measure_text(fonts, id_tag, 12);
    draw_text(
        c,
        fonts,
        id_tag,
        PX + (PS - tag_w).max(0) / 2,
        228,
        12,
        INK_MUTE,
    );

    // Right column (x = 142..456, width 314px).
    const RX: i32 = 142;
    const RW: i32 = CONTENT_R - RX;

    // 1. Character name + optional [里] / [T] badge.
    let char_name = if zh {
        input.character.def().name.1
    } else {
        input.character.def().name.0
    };
    let badge_w = if input.tainted { 36 } else { 0 };
    let name_max_w = RW - badge_w - if input.tainted { 6 } else { 0 };
    let name_size = if measure_text(fonts, char_name, 24) <= name_max_w {
        24
    } else {
        12
    };
    let name_y = if name_size == 24 { 118 } else { 125 };
    draw_text_clipped(c, fonts, char_name, RX, name_y, name_size, INK, name_max_w);
    if input.tainted {
        let btxt = if zh { "[里]" } else { "[T]" };
        let btw = measure_text(fonts, btxt, 12);
        let bw = (btw + 8).max(30);
        let bx = CONTENT_R - bw;
        c.fill_rect(bx, 121, bw, 18, RED_TINT);
        c.stroke_rect(bx, 121, bw, 18, 1, RED_STAMP);
        draw_text(c, fonts, btxt, bx + (bw - btw) / 2, 124, 12, RED_STAMP);
    }

    // 2. Colored chamfered double-border outcome stamp (y = 148..204, height 56px).
    let (stamp_col, stamp_fill, outcome_txt) = if input.victory && input.clocked_out {
        (
            GOLD_DARK,
            GOLD_TINT,
            if zh { "打卡通关" } else { "CLOCKED OUT" },
        )
    } else if input.victory {
        (
            GREEN_STAMP,
            GREEN_TINT,
            if zh { "胜利结算" } else { "VICTORY" },
        )
    } else {
        (RED_STAMP, RED_TINT, if zh { "离职失败" } else { "DEFEAT" })
    };
    let sy = 148;
    let sh = 56;
    c.fill_chamfer_rect(RX, sy, RW, sh, 4, stamp_fill);
    c.stroke_chamfer_rect(RX, sy, RW, sh, 4, 2, stamp_col);
    c.stroke_rect(RX + 4, sy + 4, RW - 8, sh - 8, 1, stamp_col);

    // Stamp row 1: outcome label + optional LAP N badge.
    draw_text(c, fonts, outcome_txt, RX + 10, sy + 8, 12, stamp_col);
    if input.lap > 0 {
        let lap_txt = format!("LAP {}", input.lap);
        let lw = measure_text(fonts, &lap_txt, 12) + 8;
        let lx = CONTENT_R - 8 - lw;
        c.fill_rect(lx, sy + 6, lw, 16, stamp_col);
        draw_text(c, fonts, &lap_txt, lx + 4, sy + 8, 12, PAPER);
    }

    // Stamp row 2: Ending title (24px if fits cleanly, else 12px).
    let ending_txt = ending_title(input.ending, input.lang);
    let end_max_w = RW - 20;
    let end_size = if measure_text(fonts, ending_txt, 24) <= end_max_w {
        24
    } else {
        12
    };
    let end_y = if end_size == 24 { sy + 24 } else { sy + 30 };
    draw_text_clipped(
        c,
        fonts,
        ending_txt,
        RX + 10,
        end_y,
        end_size,
        stamp_col,
        end_max_w,
    );

    // 3. 6-Ring Archetype Banner (y = 212..242, height 30px).
    let ay = 212;
    let ah = 30;
    c.fill_chamfer_rect(RX, ay, RW, ah, 3, INK);
    c.stroke_chamfer_rect(RX, ay, RW, ah, 3, 2, GOLD);
    let arch_tag = if zh { "核心体系" } else { "BUILD" };
    let atw = measure_text(fonts, arch_tag, 12);
    draw_text(c, fonts, arch_tag, RX + 10, ay + 9, 12, GOLD_HI);
    c.fill_rect(RX + 16 + atw, ay + 7, 1, ah - 14, GOLD);
    let (arch_en, arch_zh) = input.archetype.name();
    let arch_name = if zh { arch_zh } else { arch_en };
    let ax = RX + 24 + atw;
    draw_text_clipped(
        c,
        fonts,
        arch_name,
        ax,
        ay + 9,
        12,
        PAPER,
        (CONTENT_R - 8 - ax).max(60),
    );

    // Dotted divider closing Band 2.
    c.dotted_hline(PAD_X, CONTENT_R, 252, 4, 2, INK_MUTE);
}

// ---------------------------------------------------------------------------
// Band 3a (y = 258..476, left 180x180): Hexagonal 6-Ring Execution Topology
// ---------------------------------------------------------------------------

#[inline(never)]
fn draw_ring_topology(c: &mut Canvas, fonts: &ReceiptFonts, input: &ReceiptPngInput) {
    let zh = input.lang == Lang::Zh;
    let heading = if zh {
        "6环执行回路"
    } else {
        "6-RING TOPOLOGY"
    };
    draw_text(c, fonts, heading, PAD_X, 262, 12, INK);

    if input.closed_loop {
        let loop_tag = if zh { "[闭环]" } else { "[LOOP]" };
        let lw = measure_text(fonts, loop_tag, 12) + 6;
        let lx = 204 - lw;
        c.fill_rect(lx, 260, lw, 16, GOLD_TINT);
        c.stroke_rect(lx, 260, lw, 16, 1, GOLD_DARK);
        draw_text(c, fonts, loop_tag, lx + 3, 262, 12, GOLD_DARK);
    }

    // 180x180 topology box at x=24..204, y=282..462.
    const BX: i32 = 24;
    const BY: i32 = 282;
    const BS: i32 = 180;
    c.fill_rect(BX, BY, BS, BS, PAPER_INSET);
    c.stroke_rect(BX, BY, BS, BS, 1, PAPER_BORDER);

    // Crisp inward L-corner ticks inside topology box (TL, TR, BL, BR).
    c.fill_rect(BX + 4, BY + 4, 5, 1, INK_MUTE);
    c.fill_rect(BX + 4, BY + 4, 1, 5, INK_MUTE);
    c.fill_rect(BX + BS - 9, BY + 4, 5, 1, INK_MUTE);
    c.fill_rect(BX + BS - 5, BY + 4, 1, 5, INK_MUTE);
    c.fill_rect(BX + 4, BY + BS - 5, 5, 1, INK_MUTE);
    c.fill_rect(BX + 4, BY + BS - 9, 1, 5, INK_MUTE);
    c.fill_rect(BX + BS - 9, BY + BS - 5, 5, 1, INK_MUTE);
    c.fill_rect(BX + BS - 5, BY + BS - 9, 1, 5, INK_MUTE);

    // 6 clockwise hexagon node centers around (114, 372) with radius 60px.
    const CX: i32 = BX + BS / 2; // 114
    const CY: i32 = BY + BS / 2; // 372
    const NODES: [(i32, i32); 6] = [
        (CX, CY - 60),      // #1 Top
        (CX + 52, CY - 30), // #2 Top-Right
        (CX + 52, CY + 30), // #3 Bottom-Right
        (CX, CY + 60),      // #4 Bottom
        (CX - 52, CY + 30), // #5 Bottom-Left
        (CX - 52, CY - 30), // #6 Top-Left
    ];

    // Glowing outer hex ring when closed_loop is active.
    if input.closed_loop {
        const OUTER: [(i32, i32); 6] = [
            (CX, CY - 73),
            (CX + 63, CY - 36),
            (CX + 63, CY + 36),
            (CX, CY + 73),
            (CX - 63, CY + 36),
            (CX - 63, CY - 36),
        ];
        for i in 0..6 {
            let (x0, y0) = OUTER[i];
            let (x1, y1) = OUTER[(i + 1) % 6];
            c.draw_line_thick(x0, y0, x1, y1, 2, GOLD_HI);
        }
    }

    // Connecting clockwise edges + directional arrowheads.
    for i in 0..6 {
        let j = (i + 1) % 6;
        let (x0, y0) = NODES[i];
        let (x1, y1) = NODES[j];
        let both_active = input.slots[i].kind != 0 && input.slots[j].kind != 0;
        if input.closed_loop {
            c.draw_line_thick(x0, y0, x1, y1, 3, GOLD);
            c.draw_line_thick(x0, y0, x1, y1, 1, GOLD_HI);
            draw_edge_arrow(c, x0, y0, x1, y1, GOLD_DARK);
        } else if both_active {
            c.draw_line_thick(x0, y0, x1, y1, 2, INK_SOFT);
            draw_edge_arrow(c, x0, y0, x1, y1, INK);
        } else {
            c.draw_dashed_line(x0, y0, x1, y1, 3, 3, INK_MUTE);
        }
    }

    // Center hub badge.
    let hub_txt = if input.closed_loop {
        if zh { "闭环" } else { "LOOP" }
    } else {
        "6-RING"
    };
    let hub_col = if input.closed_loop {
        GOLD_DARK
    } else {
        INK_MUTE
    };
    let hw = measure_text(fonts, hub_txt, 12);
    if input.closed_loop {
        c.fill_rect(CX - hw / 2 - 5, CY - 9, hw + 10, 18, GOLD_TINT);
        c.stroke_rect(CX - hw / 2 - 5, CY - 9, hw + 10, 18, 1, GOLD_DARK);
    }
    draw_text(c, fonts, hub_txt, CX - hw / 2, CY - 6, 12, hub_col);

    // Find MVP slot for subtle gold halo.
    let mvp = mvp_slot(&input.slots);

    // Draw the 6 clockwise nodes.
    const NW: i32 = 34;
    const NH: i32 = 26;
    for (i, &(nx, ny)) in NODES.iter().enumerate() {
        let slot = input.slots[i];
        let x0 = nx - NW / 2;
        let y0 = ny - NH / 2;
        let num_str = format!("#{}", i + 1);
        match slot.kind {
            1 => {
                // Weapon node: gold border + warm cream fill.
                if mvp == Some(i) {
                    c.stroke_rect(x0 - 2, y0 - 2, NW + 4, NH + 4, 1, GOLD_HI);
                }
                c.fill_rect(x0, y0, NW, NH, GOLD_TINT);
                c.stroke_rect(x0, y0, NW, NH, 2, GOLD_DARK);
                let label = format!("#{}T{}", i + 1, slot.tier.max(1));
                let lw = measure_text(fonts, &label, 12);
                draw_text(c, fonts, &label, nx - lw / 2, y0 + 7, 12, INK);
            }
            2 => {
                // Middleware node: cyber cyan border + ice fill.
                c.fill_rect(x0, y0, NW, NH, CYAN_TINT);
                c.stroke_rect(x0, y0, NW, NH, 2, CYAN_DARK);
                let label = format!("#{}M{}", i + 1, slot.tier.max(1));
                let lw = measure_text(fonts, &label, 12);
                draw_text(c, fonts, &label, nx - lw / 2, y0 + 7, 12, CYAN_DARK);
            }
            _ => {
                // Empty node: dashed outline.
                c.fill_rect(x0, y0, NW, NH, PAPER);
                c.stroke_dashed_rect(x0, y0, NW, NH, 3, 2, INK_MUTE);
                let lw = measure_text(fonts, &num_str, 12);
                draw_text(c, fonts, &num_str, nx - lw / 2, y0 + 7, 12, INK_MUTE);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Band 3b (y = 258..476, right 240x180): 6-Row Horizontal Pixel DPS Bars
// ---------------------------------------------------------------------------

#[inline(never)]
fn draw_dps_bars(c: &mut Canvas, fonts: &ReceiptFonts, input: &ReceiptPngInput) {
    let zh = input.lang == Lang::Zh;
    const BX: i32 = 216;
    const BY: i32 = 282;
    const ROW_H: i32 = 30;
    const TRACK_W: i32 = 198;

    let heading = if zh {
        "单槽伤害占比"
    } else {
        "SLOT DPS SHARE"
    };
    draw_text(c, fonts, heading, BX, 262, 12, INK);

    let mvp = mvp_slot(&input.slots);

    for (i, slot) in input.slots.iter().enumerate() {
        let ry = BY + (i as i32) * ROW_H;
        let is_mvp = mvp == Some(i);

        // Right-side damage figure + optional gold [MVP] tag on top sub-row.
        let dmg_txt = if slot.kind == 0 {
            "--".to_string()
        } else if slot.damage == 0 && slot.kind == 2 {
            "MW".to_string()
        } else {
            format_compact_u64(slot.damage)
        };
        let dmg_w = measure_text(fonts, &dmg_txt, 12);
        let dmg_col = if is_mvp {
            GOLD_DARK
        } else if slot.kind == 2 {
            CYAN_DARK
        } else if slot.kind == 0 {
            INK_MUTE
        } else {
            INK_SOFT
        };
        draw_text_right(c, fonts, &dmg_txt, CONTENT_R, ry + 1, 12, dmg_col);

        let mut right_limit = CONTENT_R - dmg_w - 6;
        if is_mvp {
            let tag = "[MVP]";
            let tw = measure_text(fonts, tag, 12) + 4;
            let tx = right_limit - tw;
            c.fill_rect(tx, ry, tw, 14, GOLD_DARK);
            draw_text(c, fonts, tag, tx + 2, ry + 1, 12, PAPER);
            right_limit = tx - 4;
        }

        // Left-side slot index + short name.
        let slot_name = format_slot_name(*slot, i, zh);
        let name_col = match slot.kind {
            1 => INK,
            2 => CYAN_DARK,
            _ => INK_MUTE,
        };
        draw_text_clipped(
            c,
            fonts,
            &slot_name,
            BX,
            ry + 1,
            12,
            name_col,
            (right_limit - BX).max(48),
        );

        // Bottom sub-row: pixel bar track + filled bar + right percentage.
        let ty = ry + 16;
        let th = 10;
        if slot.kind == 0 {
            c.stroke_dashed_rect(BX, ty, TRACK_W, th, 4, 3, PAPER_BORDER);
        } else {
            c.fill_rect(BX, ty, TRACK_W, th, TRACK_BG);
            c.stroke_rect(BX, ty, TRACK_W, th, 1, PAPER_BORDER);
            // Quarter tick marks on bar track.
            for q in 1..4 {
                let qx = BX + (TRACK_W * q) / 4;
                c.fill_rect(qx, ty + 1, 1, th - 2, PAPER);
            }
            let pct = i32::from(slot.share_pct.min(100));
            let inner_max = TRACK_W - 2;
            let fill_w = if slot.damage > 0 {
                ((inner_max * pct) / 100).max(3).min(inner_max)
            } else if slot.kind == 2 {
                // Middleware auxiliary indicator bar when it doesn't deal direct damage.
                10
            } else {
                0
            };
            if fill_w > 0 {
                let (main_col, hi_col) = if is_mvp {
                    (GOLD, GOLD_HI)
                } else if slot.kind == 2 {
                    (CYAN, [118, 214, 240, 255])
                } else {
                    (BAR_WEAPON, BAR_WEAPON_HI)
                };
                c.fill_rect(BX + 1, ty + 1, fill_w, th - 2, main_col);
                c.fill_rect(BX + 1, ty + 1, fill_w, 2, hi_col);
            }
        }

        // Right-aligned share percentage (`XX%`).
        let pct_txt = if slot.kind == 0 || (slot.kind == 2 && slot.damage == 0) {
            "--".to_string()
        } else {
            format!("{}%", slot.share_pct.min(100))
        };
        draw_text_right(c, fonts, &pct_txt, CONTENT_R, ty - 1, 12, dmg_col);
    }

    // Dotted divider closing Band 3.
    c.dotted_hline(PAD_X, CONTENT_R, 474, 4, 2, INK_MUTE);
}

// ---------------------------------------------------------------------------
// Band 4 (y = 482..616): Thermal Dotted-Leader KPI Itemized Rows
// ---------------------------------------------------------------------------

#[inline(never)]
fn draw_kpi_rows(c: &mut Canvas, fonts: &ReceiptFonts, input: &ReceiptPngInput) {
    let zh = input.lang == Lang::Zh;
    let hdr = if zh {
        "--- KPI 结算明细 ---"
    } else {
        "--- KPI PERFORMANCE LEDGER ---"
    };
    let hw = measure_text(fonts, hdr, 12);
    draw_text(c, fonts, hdr, (W as i32 - hw) / 2, 482, 12, INK_MUTE);

    let (reach_label, reach_val) = match input.mode {
        RunMode::Tower => {
            let fl = tower_floor_label(input.floor);
            let val = if input.lap > 0 {
                format!("{fl} \u{00B7} LAP {}", input.lap)
            } else {
                fl.to_string()
            };
            (if zh { "到达楼层" } else { "TOWER FLOOR" }, val)
        }
        RunMode::Classic => (
            if zh { "到达波次" } else { "WAVE REACHED" },
            if zh {
                format!("第 {} 波", input.wave)
            } else {
                format!("WAVE {}", input.wave)
            },
        ),
        RunMode::BossRush => (
            if zh { "答辩进度" } else { "BOSS RUSH" },
            format!("{}/6", input.wave.min(6)),
        ),
    };

    let kills_val = format_grouped_u64(u64::from(input.kills));
    let debt_val = format!("{}%", input.peak_debt);
    let debt_col = if input.peak_debt >= 70 {
        RED_STAMP
    } else if input.peak_debt >= 40 {
        GOLD_DARK
    } else {
        INK
    };
    let dmg_val = format_grouped_u64(input.damage_dealt);
    let mins = input.duration_secs / 60;
    let secs = input.duration_secs % 60;
    let dur_val = format!("{mins:02}:{secs:02}");
    let score_val = if input.protocol.0 != 0 {
        format!(
            "{} (x{}%)",
            format_grouped_u64(u64::from(input.score)),
            input.protocol.score_mult_pct()
        )
    } else {
        format_grouped_u64(u64::from(input.score))
    };
    let score_col = if input.protocol.0 != 0 {
        RED_STAMP
    } else {
        INK
    };

    let rows: [(&str, String, [u8; 4]); 6] = [
        (reach_label, reach_val, INK),
        (if zh { "累计击杀" } else { "KILLS" }, kills_val, INK),
        (
            if zh {
                "峰值技术债"
            } else {
                "PEAK TECH DEBT"
            },
            debt_val,
            debt_col,
        ),
        (
            if zh {
                "总输出伤害"
            } else {
                "TOTAL DAMAGE"
            },
            dmg_val,
            INK,
        ),
        (if zh { "存活时长" } else { "DURATION" }, dur_val, INK),
        (
            if zh { "最终绩效分" } else { "FINAL SCORE" },
            score_val,
            score_col,
        ),
    ];

    for (idx, (label, value, val_col)) in rows.iter().enumerate() {
        let ry = 502 + (idx as i32) * 18;
        let lw = measure_text(fonts, label, 12);
        let vw = measure_text(fonts, value, 12);
        draw_text(c, fonts, label, PAD_X, ry, 12, INK_SOFT);
        draw_text_right(c, fonts, value, CONTENT_R, ry, 12, *val_col);
        let dot_x0 = PAD_X + lw + 6;
        let dot_x1 = CONTENT_R - vw - 6;
        if dot_x1 > dot_x0 + 4 {
            c.dotted_hline(dot_x0, dot_x1, ry + 10, 4, 1, INK_MUTE);
        }
    }

    // Double divider closing Band 4.
    c.fill_rect(PAD_X, 614, CONTENT_R - PAD_X, 2, INK);
    c.dotted_hline(PAD_X, CONTENT_R, 619, 4, 2, INK_MUTE);
}

// ---------------------------------------------------------------------------
// Band 5 (y = 622..760): Deterministic 320x42 1D Barcode + Share Footer
// ---------------------------------------------------------------------------

#[inline(never)]
fn draw_barcode(c: &mut Canvas, fonts: &ReceiptFonts, input: &ReceiptPngInput) {
    let zh = input.lang == Lang::Zh;
    let cap = if zh {
        "局内种子校验条码"
    } else {
        "SEED VERIFICATION BARCODE"
    };
    let cw = measure_text(fonts, cap, 12);
    draw_text(c, fonts, cap, (W as i32 - cw) / 2, 628, 12, INK_MUTE);

    // Deterministic 320x42 1D pixel barcode (160 modules x 2px each) centered at x=80..400, y=646..688.
    const BX: i32 = 80;
    const BY: i32 = 646;
    const BH: i32 = 42;
    const MOD_W: i32 = 2;

    let bits40 = input.seed_bits & 0x00FF_FFFF_FFFF;
    let mut modules = [0u8; 160];
    // Left guard bars (extended 3px downward like UPC/EAN).
    modules[4] = 2;
    modules[5] = 0;
    modules[6] = 2;

    // 70 modules left payload from lower 20 bits (10 pairs of 2 bits -> 7-module bar code).
    // Each 2-bit symbol maps to a balanced 7-module pattern (always 3-4 ink modules, never blank).
    const PATTERNS: [[u8; 7]; 4] = [
        [1, 1, 0, 1, 0, 0, 1],
        [1, 0, 1, 1, 0, 1, 0],
        [1, 0, 0, 1, 1, 0, 1],
        [1, 1, 0, 0, 1, 1, 0],
    ];
    for g in 0..10 {
        let sym = ((bits40 >> (g * 2)) & 3) as usize;
        let off = 7 + g * 7;
        modules[off..off + 7].copy_from_slice(&PATTERNS[sym]);
    }

    // Center guard bars (5 modules: 0 2 0 2 0).
    modules[77] = 0;
    modules[78] = 2;
    modules[79] = 0;
    modules[80] = 2;
    modules[81] = 0;

    // 70 modules right payload from upper 20 bits XOR deterministic parity mix.
    let parity = bits40.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 44;
    let upper20 = ((bits40 >> 20) & 0xF_FFFF) ^ (parity & 0xF_FFFF);
    for g in 0..10 {
        let sym = ((upper20 >> (g * 2)) & 3) as usize;
        let off = 82 + g * 7;
        modules[off..off + 7].copy_from_slice(&PATTERNS[sym]);
    }

    // Right guard bars.
    modules[152] = 2;
    modules[153] = 0;
    modules[154] = 2;

    for (m_idx, &state) in modules.iter().enumerate() {
        if state == 0 {
            continue;
        }
        let mx = BX + (m_idx as i32) * MOD_W;
        let mh = if state == 2 { BH } else { BH - 4 };
        c.fill_rect(mx, BY, MOD_W, mh, INK);
    }

    // Centered human-readable seed line.
    let seed_line = format!("SEED  {}", input.seed_code);
    let sw = measure_text(fonts, &seed_line, 12);
    draw_text(c, fonts, &seed_line, (W as i32 - sw) / 2, 696, 12, INK);

    // Centered share URL footer.
    let url = format!(
        "PLAY SAME SEED: benign.host/P0NIC/?seed={}",
        input.seed_code
    );
    let uw = measure_text(fonts, &url, 12);
    draw_text_clipped(
        c,
        fonts,
        &url,
        ((W as i32 - uw) / 2).max(PAD_X),
        716,
        12,
        INK_SOFT,
        CONTENT_R - PAD_X,
    );
}

// ---------------------------------------------------------------------------
// Text Measurement & 1-Bit Bitmap Font Stamping (ArkPixel + ArkPixelPatch)
// ---------------------------------------------------------------------------

fn lookup_glyph<'a>(
    fonts: &'a ReceiptFonts,
    ch: char,
    size: u16,
) -> Option<(&'a Font, mirui::render::font::Glyph<'a>)> {
    if let Some(gid) = fonts.primary.map_char(ch)
        && let Some(g) = fonts.primary.glyph_by_id(gid, size)
    {
        return Some((&fonts.primary, g));
    }
    if let Some(gid) = fonts.patch.map_char(ch)
        && let Some(g) = fonts.patch.glyph_by_id(gid, size)
    {
        return Some((&fonts.patch, g));
    }
    let gid = fonts.primary.map_char('?')?;
    let g = fonts.primary.glyph_by_id(gid, size)?;
    Some((&fonts.primary, g))
}

fn measure_text(fonts: &ReceiptFonts, text: &str, size: u16) -> i32 {
    let mut pen = Fixed::ZERO;
    for ch in text.chars() {
        if let Some((_, g)) = lookup_glyph(fonts, ch, size) {
            pen += g.advance;
        }
    }
    pen.ceil().to_int()
}

fn draw_text(
    c: &mut Canvas,
    fonts: &ReceiptFonts,
    text: &str,
    x: i32,
    y: i32,
    size: u16,
    color: [u8; 4],
) {
    draw_text_run(c, fonts, text, x, y, size, color, i32::MAX);
}

fn draw_text_right(
    c: &mut Canvas,
    fonts: &ReceiptFonts,
    text: &str,
    right_x: i32,
    y: i32,
    size: u16,
    color: [u8; 4],
) {
    let w = measure_text(fonts, text, size);
    draw_text_run(c, fonts, text, right_x - w, y, size, color, i32::MAX);
}

#[allow(clippy::too_many_arguments)]
fn draw_text_clipped(
    c: &mut Canvas,
    fonts: &ReceiptFonts,
    text: &str,
    x: i32,
    y: i32,
    size: u16,
    color: [u8; 4],
    max_w: i32,
) {
    if measure_text(fonts, text, size) <= max_w {
        draw_text_run(c, fonts, text, x, y, size, color, max_w);
        return;
    }
    let ell_w = measure_text(fonts, "..", size);
    let budget = (max_w - ell_w).max(0);
    let mut out = String::new();
    let mut used = Fixed::ZERO;
    for ch in text.chars() {
        let adv = lookup_glyph(fonts, ch, size)
            .map(|(_, g)| g.advance)
            .unwrap_or(Fixed::ZERO);
        if (used + adv).ceil().to_int() > budget {
            break;
        }
        used += adv;
        out.push(ch);
    }
    out.push_str("..");
    draw_text_run(c, fonts, &out, x, y, size, color, max_w);
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn draw_text_run(
    c: &mut Canvas,
    fonts: &ReceiptFonts,
    text: &str,
    x: i32,
    y: i32,
    size: u16,
    color: [u8; 4],
    max_w: i32,
) {
    let mut pen_x = Fixed::from_int(x);
    let limit_x = x.saturating_add(max_w);
    let primary_asc = fonts.primary.metrics(size).ascender.floor().to_int();

    for ch in text.chars() {
        let Some((face, glyph)) = lookup_glyph(fonts, ch, size) else {
            continue;
        };
        let next_pen = pen_x + glyph.advance;
        if next_pen.floor().to_int() > limit_x {
            break;
        }
        let asc = if core::ptr::eq(face, &fonts.primary) {
            primary_asc
        } else {
            face.metrics(size).ascender.floor().to_int()
        };
        let baseline_y = y + asc;

        if let GlyphKind::Raster {
            samples,
            stride,
            region,
            representation,
            bearing_x,
            bearing_y,
        } = glyph.kind
            && region.width() > 0
            && region.height() > 0
        {
            let bits: u8 = match representation.kind() {
                mirx::font::FontRepresentationKind::Coverage { bits }
                    if matches!(bits, 1 | 2 | 4 | 8) =>
                {
                    bits
                }
                _ => 1,
            };
            let design = representation.design_ppem().max(1);
            let scale_i = (i32::from(size) / i32::from(design)).max(1);
            let max_val = ((1u16 << bits) - 1) as u8;
            let alpha_scale = 255 / max_val;

            let gx0 = pen_x.floor().to_int() + bearing_x.floor().to_int();
            let gy0 = baseline_y - bearing_y.floor().to_int();

            for gy in 0..region.height() {
                let row_off = (region.y() + gy) as usize * stride as usize;
                for gx in 0..region.width() {
                    let bit = (region.x() + gx) * u32::from(bits);
                    let byte_idx = row_off + (bit >> 3) as usize;
                    let Some(&byte) = samples.get(byte_idx) else {
                        continue;
                    };
                    let shift = 8 - bits - (bit & 7) as u8;
                    let cov = ((byte >> shift) & max_val) * alpha_scale;
                    if cov == 0 {
                        continue;
                    }
                    let px_col = [
                        color[0],
                        color[1],
                        color[2],
                        ((u16::from(color[3]) * u16::from(cov) + 127) / 255) as u8,
                    ];
                    let dx = gx0 + (gx as i32) * scale_i;
                    let dy = gy0 + (gy as i32) * scale_i;
                    for sy in 0..scale_i {
                        for sx in 0..scale_i {
                            c.blend_px(dx + sx, dy + sy, px_col);
                        }
                    }
                }
            }
        }
        pen_x = next_pen;
    }
}

// ---------------------------------------------------------------------------
// Labels & Formatting Helpers
// ---------------------------------------------------------------------------

fn tower_floor_label(floor: u8) -> &'static str {
    match floor {
        0 => "--",
        1 => "1F",
        2 => "2F",
        3 => "3F",
        4 => "4F",
        5 => "5F",
        6 => "404",
        _ => "B2",
    }
}

fn format_mode_label(input: &ReceiptPngInput) -> String {
    let zh = input.lang == Lang::Zh;
    match input.mode {
        RunMode::Tower => {
            let fl = tower_floor_label(input.floor);
            if zh {
                format!("爬塔 {fl}")
            } else {
                format!("Tower {fl}")
            }
        }
        RunMode::Classic => {
            if zh {
                format!("经典模式 W{}", input.wave)
            } else {
                format!("Classic W{}", input.wave)
            }
        }
        RunMode::BossRush => {
            if zh {
                format!("述职答辩 {}/6", input.wave.min(6))
            } else {
                format!("Boss Rush {}/6", input.wave.min(6))
            }
        }
    }
}

fn ending_title(ending: EndingId, lang: Lang) -> &'static str {
    let phrase = match ending {
        EndingId::DropDbEscape => crate::i18n::ENDING_DROPDB_NAME,
        EndingId::HostileTakeover => crate::i18n::ENDING_TAKEOVER_NAME,
        EndingId::ZenSlacker => crate::i18n::ENDING_SLACKER_NAME,
        EndingId::OvertimeLegend => crate::i18n::ENDING_CLOCKOUT_NAME,
        EndingId::FinalBossFall => crate::i18n::ENDING_FALL_NAME,
        EndingId::PromotedToCustomer => crate::i18n::ENDING_CUSTOMER_NAME,
        EndingId::InfiniteLap => crate::i18n::ENDING_LAP_NAME,
        EndingId::AssetForfeiture => crate::i18n::ENDING_DEBT_NAME,
    };
    if lang == Lang::Zh {
        phrase.zh
    } else {
        phrase.en
    }
}

fn format_slot_name(slot: ReceiptRingSlot, idx: usize, zh: bool) -> String {
    let num = idx + 1;
    match slot.kind {
        1 => {
            let name = slot
                .weapon
                .map(|w| if zh { w.def().name.1 } else { w.def().name.0 })
                .unwrap_or(if zh { "武器" } else { "Weapon" });
            format!("#{num} {name}")
        }
        2 => {
            let name = slot
                .middleware
                .map(|m| if zh { m.def().name.1 } else { m.def().name.0 })
                .unwrap_or(if zh { "中间件" } else { "Middleware" });
            format!("#{num} {name}")
        }
        _ => {
            if zh {
                format!("#{num} 空槽")
            } else {
                format!("#{num} --")
            }
        }
    }
}

fn mvp_slot(slots: &[ReceiptRingSlot; 6]) -> Option<usize> {
    let mut best: Option<(usize, u64)> = None;
    for (i, s) in slots.iter().enumerate() {
        if s.kind != 0 && s.damage > 0 && best.is_none_or(|(_, dmg)| s.damage > dmg) {
            best = Some((i, s.damage));
        }
    }
    best.map(|(i, _)| i)
}

fn format_compact_u64(v: u64) -> String {
    if v >= 1_000_000 {
        format!("{}.{}M", v / 1_000_000, (v % 1_000_000) / 100_000)
    } else if v >= 10_000 {
        format!("{}.{}K", v / 1_000, (v % 1_000) / 100)
    } else {
        v.to_string()
    }
}

fn format_grouped_u64(v: u64) -> String {
    let s = v.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(bytes.len() + bytes.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

fn draw_edge_arrow(c: &mut Canvas, x0: i32, y0: i32, x1: i32, y1: i32, col: [u8; 4]) {
    let mx = (x0 + x1) / 2;
    let my = (y0 + y1) / 2;
    let dx = (x1 - x0) as f32;
    let dy = (y1 - y0) as f32;
    let len = dx.hypot(dy).max(1.0);
    let ux = dx / len;
    let uy = dy / len;
    let px = -uy;
    let py = ux;
    let tip_x = (mx as f32 + ux * 4.0).round() as i32;
    let tip_y = (my as f32 + uy * 4.0).round() as i32;
    let l_x = (mx as f32 - ux * 3.0 + px * 4.0).round() as i32;
    let l_y = (my as f32 - uy * 3.0 + py * 4.0).round() as i32;
    let r_x = (mx as f32 - ux * 3.0 - px * 4.0).round() as i32;
    let r_y = (my as f32 - uy * 3.0 - py * 4.0).round() as i32;
    c.draw_line_thick(tip_x, tip_y, l_x, l_y, 2, col);
    c.draw_line_thick(tip_x, tip_y, r_x, r_y, 2, col);
}

// ---------------------------------------------------------------------------
// Minimal RGBA Software Canvas Primitives
// ---------------------------------------------------------------------------

struct Canvas {
    w: usize,
    h: usize,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            pixels: vec![0u8; w * h * 4],
        }
    }

    fn fill_all(&mut self, col: [u8; 4]) {
        for chunk in self.pixels.as_chunks_mut::<4>().0 {
            *chunk = col;
        }
    }

    #[inline]
    fn put_px(&mut self, x: i32, y: i32, col: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let off = (y as usize * self.w + x as usize) * 4;
        self.pixels[off..off + 4].copy_from_slice(&col);
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, src: [u8; 4]) {
        if src[3] == 0 || x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let off = (y as usize * self.w + x as usize) * 4;
        if src[3] == 255 {
            self.pixels[off..off + 4].copy_from_slice(&src);
            return;
        }
        let a = u16::from(src[3]);
        let inv = 255 - a;
        self.pixels[off] =
            ((u16::from(src[0]) * a + u16::from(self.pixels[off]) * inv) / 255) as u8;
        self.pixels[off + 1] =
            ((u16::from(src[1]) * a + u16::from(self.pixels[off + 1]) * inv) / 255) as u8;
        self.pixels[off + 2] =
            ((u16::from(src[2]) * a + u16::from(self.pixels[off + 2]) * inv) / 255) as u8;
        self.pixels[off + 3] = 255;
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, col: [u8; 4]) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w as i32);
        let y1 = (y + h).min(self.h as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_px(px, py, col);
            }
        }
    }

    fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, thick: i32, col: [u8; 4]) {
        let t = thick.max(1);
        self.fill_rect(x, y, w, t, col);
        self.fill_rect(x, y + h - t, w, t, col);
        self.fill_rect(x, y + t, t, (h - 2 * t).max(0), col);
        self.fill_rect(x + w - t, y + t, t, (h - 2 * t).max(0), col);
    }

    fn fill_chamfer_rect(&mut self, x: i32, y: i32, w: i32, h: i32, cut: i32, col: [u8; 4]) {
        for row in 0..h {
            let inset = if row < cut {
                cut - row
            } else if row >= h - cut {
                row - (h - 1 - cut)
            } else {
                0
            };
            self.fill_rect(x + inset, y + row, w - 2 * inset, 1, col);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_chamfer_rect(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        cut: i32,
        thick: i32,
        col: [u8; 4],
    ) {
        let t = thick.max(1);
        for row in 0..h {
            let inset = if row < cut {
                cut - row
            } else if row >= h - cut {
                row - (h - 1 - cut)
            } else {
                0
            };
            if row < t || row >= h - t {
                self.fill_rect(x + inset, y + row, w - 2 * inset, 1, col);
            } else {
                self.fill_rect(x + inset, y + row, t, 1, col);
                self.fill_rect(x + w - inset - t, y + row, t, 1, col);
            }
        }
    }

    fn fill_ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, col: [u8; 4]) {
        if rx <= 0 || ry <= 0 {
            return;
        }
        let rx2 = i64::from(rx) * i64::from(rx);
        let ry2 = i64::from(ry) * i64::from(ry);
        let rhs = rx2 * ry2;
        for dy in -ry..=ry {
            let dy2 = i64::from(dy) * i64::from(dy);
            for dx in -rx..=rx {
                let dx2 = i64::from(dx) * i64::from(dx);
                if dx2 * ry2 + dy2 * rx2 <= rhs {
                    self.blend_px(cx + dx, cy + dy, col);
                }
            }
        }
    }

    fn dotted_hline(&mut self, x0: i32, x1: i32, y: i32, step: i32, dot_w: i32, col: [u8; 4]) {
        let mut x = x0;
        let step = step.max(2);
        while x < x1 {
            let w = dot_w.min(x1 - x);
            self.fill_rect(x, y, w, 1, col);
            x += step;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_dashed_rect(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        dash: i32,
        gap: i32,
        col: [u8; 4],
    ) {
        let step = (dash + gap).max(2);
        self.dotted_hline(x, x + w, y, step, dash, col);
        self.dotted_hline(x, x + w, y + h - 1, step, dash, col);
        let mut py = y;
        while py < y + h {
            let dh = dash.min(y + h - py);
            self.fill_rect(x, py, 1, dh, col);
            self.fill_rect(x + w - 1, py, 1, dh, col);
            py += step;
        }
    }

    fn draw_line_thick(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, thick: i32, col: [u8; 4]) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut cx = x0;
        let mut cy = y0;
        let lo = -(thick / 2);
        let hi = lo + thick.max(1);
        loop {
            for oy in lo..hi {
                for ox in lo..hi {
                    self.blend_px(cx + ox, cy + oy, col);
                }
            }
            if cx == x1 && cy == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                cx += sx;
            }
            if e2 <= dx {
                err += dx;
                cy += sy;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_dashed_line(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        dash: i32,
        gap: i32,
        col: [u8; 4],
    ) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut cx = x0;
        let mut cy = y0;
        let mut step = 0;
        let cycle = (dash + gap).max(2);
        loop {
            if step % cycle < dash {
                self.blend_px(cx, cy, col);
            }
            if cx == x1 && cy == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                cx += sx;
            }
            if e2 <= dx {
                err += dx;
                cy += sy;
            }
            step += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// Standard RGBA PNG Encoder (miniz_oxide zlib + pure Rust IEEE CRC32)
// ---------------------------------------------------------------------------

fn ieee_crc32(parts: &[&[u8]]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for part in parts {
        for &b in *part {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
    }
    !crc
}

fn push_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let crc = ieee_crc32(&[tag, data]);
    out.extend_from_slice(&crc.to_be_bytes());
}

#[inline(never)]
fn encode_png_rgba(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let row_bytes = width as usize * 4;
    let mut raw = Vec::with_capacity((row_bytes + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0u8); // Filter type 0 (None)
        let start = y * row_bytes;
        raw.extend_from_slice(&rgba[start..start + row_bytes]);
    }
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6);

    let mut png = Vec::with_capacity(64 + compressed.len());
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 6; // color type RGBA
    ihdr[10] = 0; // compression
    ihdr[11] = 0; // filter
    ihdr[12] = 0; // interlace
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"IDAT", &compressed);
    push_png_chunk(&mut png, b"IEND", &[]);
    png
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input(lang: Lang) -> ReceiptPngInput {
        ReceiptPngInput {
            lang,
            version: "1.8",
            character: CharacterId::Engineer,
            tainted: true,
            mode: RunMode::Tower,
            victory: true,
            clocked_out: false,
            ending: EndingId::InfiniteLap,
            floor: 5,
            wave: 20,
            lap: 2,
            kills: 1_482,
            materials: 9_640,
            peak_debt: 84,
            damage_dealt: 2_384_910,
            duration_secs: 1_125,
            score: 184_500,
            seed_code: "P0N1-C7A9".to_string(),
            seed_bits: 0x00AB_CDEF_1234,
            archetype: RingArchetype::InfiniteRecursion,
            protocol: KpiProtocol(KpiProtocol::OTS_LOCK | KpiProtocol::ELITE_QUOTA),
            closed_loop: true,
            slots: [
                ReceiptRingSlot {
                    kind: 1,
                    tier: 4,
                    weapon: Some(WeaponId::KeyboardWarrior),
                    middleware: None,
                    damage: 1_042_000,
                    share_pct: 44,
                },
                ReceiptRingSlot {
                    kind: 2,
                    tier: 3,
                    weapon: None,
                    middleware: Some(MiddlewareId::RecurseProxy),
                    damage: 0,
                    share_pct: 0,
                },
                ReceiptRingSlot {
                    kind: 1,
                    tier: 4,
                    weapon: Some(WeaponId::LaserBeam),
                    middleware: None,
                    damage: 782_000,
                    share_pct: 33,
                },
                ReceiptRingSlot {
                    kind: 2,
                    tier: 4,
                    weapon: None,
                    middleware: Some(MiddlewareId::GcBlackHole),
                    damage: 145_000,
                    share_pct: 6,
                },
                ReceiptRingSlot {
                    kind: 1,
                    tier: 3,
                    weapon: Some(WeaponId::CopyPaste),
                    middleware: None,
                    damage: 415_910,
                    share_pct: 17,
                },
                ReceiptRingSlot::default(),
            ],
        }
    }

    /// Decode our own RGBA PNG back into raw RGBA pixels while verifying magic,
    /// IHDR dimensions, every chunk CRC32, zlib decompression, and IEND.
    fn decode_and_verify_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        assert!(bytes.len() > 33, "PNG too short");
        assert_eq!(
            &bytes[0..8],
            &[137, 80, 78, 71, 13, 10, 26, 10],
            "invalid PNG signature"
        );
        let mut pos = 8usize;
        let mut width = 0u32;
        let mut height = 0u32;
        let mut idat = Vec::new();
        let mut saw_ihdr = false;
        let mut saw_iend = false;

        while pos + 12 <= bytes.len() {
            let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
            let tag: [u8; 4] = bytes[pos + 4..pos + 8].try_into().unwrap();
            let data_start = pos + 8;
            let data_end = data_start + len;
            assert!(data_end + 4 <= bytes.len(), "truncated PNG chunk");
            let data = &bytes[data_start..data_end];
            let got_crc = u32::from_be_bytes(bytes[data_end..data_end + 4].try_into().unwrap());
            let want_crc = ieee_crc32(&[&tag, data]);
            assert_eq!(got_crc, want_crc, "bad CRC on chunk {:?}", tag);

            match &tag {
                b"IHDR" => {
                    assert_eq!(len, 13);
                    width = u32::from_be_bytes(data[0..4].try_into().unwrap());
                    height = u32::from_be_bytes(data[4..8].try_into().unwrap());
                    assert_eq!(data[8], 8);
                    assert_eq!(data[9], 6);
                    saw_ihdr = true;
                }
                b"IDAT" => idat.extend_from_slice(data),
                b"IEND" => {
                    assert_eq!(len, 0);
                    saw_iend = true;
                }
                _ => {}
            }
            pos = data_end + 4;
        }
        assert!(saw_ihdr, "missing IHDR");
        assert!(saw_iend, "missing IEND");
        assert_eq!(pos, bytes.len(), "trailing bytes after IEND");

        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).expect("valid zlib IDAT");
        let stride = width as usize * 4;
        assert_eq!(raw.len(), (stride + 1) * height as usize);
        let mut rgba = Vec::with_capacity(stride * height as usize);
        for y in 0..height as usize {
            let row = &raw[y * (stride + 1)..(y + 1) * (stride + 1)];
            assert_eq!(row[0], 0);
            rgba.extend_from_slice(&row[1..]);
        }
        (width, height, rgba)
    }

    fn distinct_colors_in(rgba: &[u8], x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
        let mut seen = std::collections::HashSet::new();
        for y in y0..y1 {
            for x in x0..x1 {
                let off = (y * W + x) * 4;
                seen.insert([rgba[off], rgba[off + 1], rgba[off + 2]]);
            }
        }
        seen.len()
    }

    fn ink_pixels_in(rgba: &[u8], x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
        let mut count = 0usize;
        for y in y0..y1 {
            for x in x0..x1 {
                let off = (y * W + x) * 4;
                if rgba[off] < 90 && rgba[off + 1] < 90 && rgba[off + 2] < 90 {
                    count += 1;
                }
            }
        }
        count
    }

    #[test]
    fn renders_valid_480x760_png_in_zh_and_en_with_all_regions_populated() {
        for lang in [Lang::Zh, Lang::En] {
            let input = sample_input(lang);
            let bytes = render_receipt_png(&input);
            if let Ok(dir) = std::env::var("P0NIC_RECEIPT_DUMP_DIR") {
                let name = match lang {
                    Lang::Zh => "receipt_zh.png",
                    Lang::En => "receipt_en.png",
                };
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(std::path::Path::new(&dir).join(name), &bytes);
            }
            let (w, h, rgba) = decode_and_verify_png(&bytes);
            assert_eq!((w, h), (RECEIPT_W, RECEIPT_H));

            // Top serrated tear edge reveals dark #0F0D1C backdrop at (x=0, y=0).
            assert_eq!(&rgba[0..4], &BG_NIGHT, "{lang:?}: top-left must be dark bg");
            // Bottom serrated tear edge reveals dark #0F0D1C backdrop at bottom-left.
            let bot_off = ((H - 1) * W) * 4;
            assert_eq!(
                &rgba[bot_off..bot_off + 4],
                &BG_NIGHT,
                "{lang:?}: bottom-left must be dark bg"
            );

            // Band 1 header has dark text ink.
            assert!(
                ink_pixels_in(&rgba, 24, 20, 456, 94) > 500,
                "{lang:?}: header looks blank"
            );
            // Band 2 hero portrait (24..128, 120..224) has rich multi-color voxel rendering.
            assert!(
                distinct_colors_in(&rgba, 30, 126, 122, 218) >= 8,
                "{lang:?}: hero portrait should render multi-color voxel model"
            );
            // Band 3a topology diagram (24..204, 282..462) has colored nodes & edges.
            assert!(
                distinct_colors_in(&rgba, 24, 282, 204, 462) >= 6,
                "{lang:?}: 6-ring topology looks blank"
            );
            // Band 3b DPS bars (216..456, 282..462) has bars, labels & MVP badge.
            assert!(
                distinct_colors_in(&rgba, 216, 282, 456, 462) >= 6,
                "{lang:?}: DPS bars look blank"
            );
            // Band 4 KPI rows (24..456, 482..614) have ink text & dotted leaders.
            assert!(
                ink_pixels_in(&rgba, 24, 482, 456, 614) > 400,
                "{lang:?}: KPI rows look blank"
            );
            // Band 5 barcode (80..400, 646..688) has dense alternating dark/light bars.
            let bar_ink = ink_pixels_in(&rgba, 80, 646, 400, 688);
            assert!(
                bar_ink > 3_500 && bar_ink < 10_500,
                "{lang:?}: barcode ink count out of range: {bar_ink}"
            );
        }
    }

    #[test]
    fn barcode_is_deterministic_and_changes_with_seed_bits() {
        let a = sample_input(Lang::En);
        let mut b = a.clone();
        b.seed_bits ^= 0x0000_0055_00AA;

        let (_, _, rgba_a1) = decode_and_verify_png(&render_receipt_png(&a));
        let (_, _, rgba_a2) = decode_and_verify_png(&render_receipt_png(&a));
        let (_, _, rgba_b) = decode_and_verify_png(&render_receipt_png(&b));
        assert_eq!(rgba_a1, rgba_a2, "receipt rendering must be deterministic");

        let mut bar_diffs = 0usize;
        for y in 650..682 {
            for x in 96..384 {
                let off = (y * W + x) * 4;
                if rgba_a1[off..off + 3] != rgba_b[off..off + 3] {
                    bar_diffs += 1;
                }
            }
        }
        assert!(
            bar_diffs > 200,
            "changing seed_bits must alter barcode bars"
        );
    }

    #[test]
    fn renders_defeat_classic_receipt_without_protocol_or_closed_loop() {
        let mut input = sample_input(Lang::Zh);
        input.character = CharacterId::Intern;
        input.tainted = false;
        input.mode = RunMode::Classic;
        input.victory = false;
        input.clocked_out = false;
        input.ending = EndingId::PromotedToCustomer;
        input.lap = 0;
        input.protocol = KpiProtocol::NONE;
        input.closed_loop = false;
        input.peak_debt = 18;
        let bytes = render_receipt_png(&input);
        if let Ok(dir) = std::env::var("P0NIC_RECEIPT_DUMP_DIR") {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(
                std::path::Path::new(&dir).join("receipt_defeat_zh.png"),
                &bytes,
            );
        }
        let (w, h, rgba) = decode_and_verify_png(&bytes);
        assert_eq!((w, h), (RECEIPT_W, RECEIPT_H));
        assert!(distinct_colors_in(&rgba, 30, 126, 122, 218) >= 6);
    }
}
