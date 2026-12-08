//! Compile-time 3D voxel sculptures for the three special & hidden endgame
//! bosses:
//! - `DEBT_COLLECTOR` — 终极审计官 (100% Tech Debt hunter)
//! - `NASDAQ_BEHEMOTH` — 纳斯达克巨兽 (5F Nasdaq Trading Hall Boss)
//! - `UNDEFINED_404` — 404 未定义行为 (6F Void 404 True-Ending Shapeshifter)
//!
//! Baked at compile time into zero-alloc `PreparedSpriteStack`s so they share
//! exact depth-sorting, dual-bank lighting, hit-flash, and 1.5x boss scaling
//! with every other boss in both Top-Down and 3D Third-Person views.

use mirui_sprite_stack::{PreparedSpriteStack, SparseLevel};

use super::VoxelModel;
use super::palette::{
    ACCENT, ACCENT_HI, BODY, BODY_HI, BODY_LO, EMBER, EYE, GLOW, GOLD, INK, PUPIL, SLOTS, STEEL,
    STEEL_LO, TRIM, TRIM_HI, dark_bank, light_bank, outline_color, slots,
};
use super::sculpt::{
    CX, CY, Cells, Scratch, blank, blob, block, carve, cone, cyl, footprint_radius, limb, pack,
    paint_front, paint_top, put, ring, roof, voxel_model, window,
};
use crate::data::Palette;
use crate::sim::BossRole;

/// DebtCollector (终极审计官): towering obsidian-armored corporate auditor-reaper
/// with spiked steel pauldrons, crimson ledger lapels, blazing red visor slit,
/// golden Audit monolith + crimson-edged scythe, and levitating golden-red halo.
const fn debt_collector() -> Scratch {
    let mut g = blank();
    // Flared obsidian trenchcoat skirt & armored boots (z = 0..11)
    cone(&mut g, [CX, CY], [22, 18], [16, 13], 0, 11, BODY_LO);
    // Split front coat opening revealing crimson inner lining & dark armored legs
    carve(&mut g, [26, 17, 0], [29, 22, 9]);
    block(&mut g, [23, 21, 0], [25, 27, 9], STEEL_LO);
    block(&mut g, [30, 21, 0], [32, 27, 9], STEEL_LO);
    block(&mut g, [25, 19, 2], [25, 22, 11], TRIM);
    block(&mut g, [30, 19, 2], [30, 22, 11], TRIM);
    // Broad armored torso & crimson auditor tie/core (z = 11..21)
    block(&mut g, [20, 22, 11], [35, 34, 21], BODY);
    block(&mut g, [21, 21, 12], [34, 22, 20], BODY_HI);
    // Crisp white collar & blazing red tie/ledger reactor down chest center
    block(&mut g, [25, 20, 19], [30, 21, 20], EYE);
    block(&mut g, [27, 20, 12], [28, 21, 19], EMBER);
    block(&mut g, [27, 19, 14], [28, 20, 17], GLOW);
    // Crimson lapels flanking the chest
    block(&mut g, [23, 20, 13], [24, 21, 20], TRIM_HI);
    block(&mut g, [31, 20, 13], [32, 21, 20], TRIM_HI);
    // Heavy spiked steel pauldrons (z = 17..23)
    block(&mut g, [13, 22, 17], [20, 33, 22], STEEL_LO);
    block(&mut g, [35, 22, 17], [42, 33, 22], STEEL_LO);
    paint_top(&mut g, 14, 19, 23, 32, 0, STEEL);
    paint_top(&mut g, 36, 41, 23, 32, 0, STEEL);
    // Golden pauldron spikes
    block(&mut g, [14, 26, 23], [16, 29, 25], GOLD);
    block(&mut g, [39, 26, 23], [41, 29, 25], GOLD);
    // Hooded grim-auditor head (z = 21..27) with pitch-black shadow face & crimson visor
    blob(&mut g, [CX, CY, 48], [13, 13, 10], 4, BODY_LO);
    block(&mut g, [23, 21, 22], [32, 24, 26], INK);
    block(&mut g, [24, 20, 24], [31, 22, 25], EMBER);
    block(&mut g, [25, 20, 24], [30, 21, 24], GLOW);
    // Levitating Audit Seal Halo Crown floating cleanly above the hood (z = 29..31)
    ring(&mut g, [CX, CY], [11, 11], [15, 15], 29, 30, GOLD);
    ring(&mut g, [CX, CY], [12, 12], [14, 14], 30, 31, EMBER);
    // Left arm & chunky Golden Debt Ledger Monolith (x = 10..16)
    limb(&mut g, [CX - 22, CY, 36], [CX - 28, CY - 8, 28], 4, BODY_LO);
    block(&mut g, [10, 18, 11], [15, 25, 19], GOLD);
    block(&mut g, [11, 17, 13], [14, 18, 17], EMBER);
    // Right arm wielding towering Red Audit Scythe/Stamp (x = 40..47)
    limb(&mut g, [CX + 22, CY, 36], [CX + 28, CY - 8, 30], 4, BODY_LO);
    block(&mut g, [41, 21, 4], [43, 23, 28], STEEL);
    // Sweeping glowing crimson-gold scythe blade at the top of the shaft
    block(&mut g, [36, 17, 25], [46, 22, 27], TRIM_HI);
    block(&mut g, [34, 16, 23], [41, 20, 25], EMBER);
    block(&mut g, [33, 16, 22], [37, 18, 24], GLOW);
    block(&mut g, [42, 20, 28], [45, 23, 29], GOLD);
    g
}

/// NasdaqBehemoth (纳斯达克巨兽): hulking bronze-and-gold armored cyber-bull
/// colossus with huge sweeping golden horns, blazing market-ticker chest furnace,
/// and dual emerald-green & crimson K-line candlestick spires erupting from its back.
const fn nasdaq_behemoth() -> Scratch {
    let mut g = blank();
    // Four heavy armored piston hooves planted wide (z = 0..8)
    block(&mut g, [15, 17, 0], [21, 23, 8], STEEL_LO);
    block(&mut g, [34, 17, 0], [40, 23, 8], STEEL_LO);
    block(&mut g, [16, 32, 0], [22, 38, 8], STEEL_LO);
    block(&mut g, [33, 32, 0], [39, 38, 8], STEEL_LO);
    // Golden hoof armor cuffs
    block(&mut g, [15, 17, 0], [21, 23, 2], GOLD);
    block(&mut g, [34, 17, 0], [40, 23, 2], GOLD);
    block(&mut g, [16, 32, 0], [22, 38, 2], GOLD);
    block(&mut g, [33, 32, 0], [39, 38, 2], GOLD);
    // Massive hunched armored bull torso (z = 7..21)
    blob(&mut g, [CX, CY + 2, 28], [26, 24, 16], 4, BODY);
    block(&mut g, [16, 18, 8], [39, 37, 19], BODY);
    paint_top(&mut g, 17, 38, 19, 36, 0, BODY_HI);
    // Gold-plated hunched shoulder ridge armor (z = 16..22)
    block(&mut g, [14, 18, 15], [41, 28, 21], TRIM);
    paint_top(&mut g, 15, 40, 19, 27, 0, GOLD);
    // Market-ticker chest furnace with alternating emerald & crimson bars
    block(&mut g, [21, 17, 9], [34, 19, 15], INK);
    block(&mut g, [22, 16, 10], [24, 17, 14], ACCENT_HI);
    block(&mut g, [26, 16, 10], [28, 17, 12], EMBER);
    block(&mut g, [30, 16, 10], [33, 17, 14], GLOW);
    // Forward-jutting armored cyber-bull head (y = 10..20, z = 12..21)
    block(&mut g, [21, 11, 12], [34, 20, 20], BODY_LO);
    block(&mut g, [22, 10, 13], [33, 13, 19], BODY_HI);
    // Furious glowing emerald bull eyes & golden nose ring
    paint_front(&mut g, 23, 25, 16, 18, 1, GLOW);
    paint_front(&mut g, 30, 32, 16, 18, 1, GLOW);
    block(&mut g, [25, 9, 12], [30, 11, 13], GOLD);
    carve(&mut g, [27, 9, 12], [28, 10, 12]);
    // Massive sweeping golden bull horns curving outward & high (z = 18..29)
    limb(
        &mut g,
        [CX - 14, CY - 26, 38],
        [CX - 34, CY - 30, 44],
        4,
        GOLD,
    );
    limb(
        &mut g,
        [CX - 34, CY - 30, 44],
        [CX - 38, CY - 36, 56],
        3,
        TRIM_HI,
    );
    limb(
        &mut g,
        [CX + 14, CY - 26, 38],
        [CX + 34, CY - 30, 44],
        4,
        GOLD,
    );
    limb(
        &mut g,
        [CX + 34, CY - 30, 44],
        [CX + 38, CY - 36, 56],
        3,
        TRIM_HI,
    );
    // Twin K-Line Candlestick Spires erupting from the upper back (z = 21..31):
    // Left: tall green Bull-Market Candle; Right: fiery red-orange Bear-Market Candle
    block(&mut g, [19, 26, 21], [23, 30, 29], ACCENT_HI);
    block(&mut g, [20, 27, 23], [22, 29, 28], GLOW);
    block(&mut g, [21, 28, 29], [21, 28, 31], EYE);
    block(&mut g, [32, 26, 21], [36, 30, 27], EMBER);
    block(&mut g, [34, 28, 27], [34, 28, 30], GOLD);
    // Middle golden signal spire
    cyl(&mut g, 4, [CX, CY + 8], 5, 21, 25, STEEL);
    block(&mut g, [27, 31, 25], [28, 32, 28], GOLD);
    g
}

/// Undefined404 (404 未定义行为): levitating geometric glitch-octahedron core
/// suspended over a broken void-data anchor ring, glowing electric-cyan 404 eye,
/// neon magenta fracture equator, and four orbiting detached corruption shards.
const fn undefined_404() -> Scratch {
    let mut g = blank();
    // Subtle ground-anchor void-data corner ticks at z = 0..1 (preserves floating air gap)
    block(&mut g, [17, 17, 0], [19, 19, 1], ACCENT);
    block(&mut g, [36, 17, 0], [38, 19, 1], TRIM);
    block(&mut g, [17, 36, 0], [19, 38, 1], TRIM);
    block(&mut g, [36, 36, 0], [38, 38, 1], ACCENT);

    // Central levitating faceted Octahedron Glitch Core (z = 5..29, centered at (27.5, 27.5, 17))
    let mut z = 5i32;
    while z <= 29 {
        let dz = (z - 17).abs();
        let rad = 12 - dz;
        let mut y = 27 - rad;
        while y <= 28 + rad {
            let dy = if y <= 27 { 27 - y } else { y - 28 };
            let mut x = 27 - rad;
            while x <= 28 + rad {
                let dx = if x <= 27 { 27 - x } else { x - 28 };
                if dx + dy + dz <= 12 {
                    let shell = dx + dy + dz >= 10;
                    let col = if dz <= 1 {
                        // Blazing neon magenta equatorial fracture band
                        if shell { TRIM_HI } else { TRIM }
                    } else if shell && ((x + y + z) & 3) == 0 {
                        // Faceted cyan/indigo cyber edges
                        BODY_HI
                    } else if z > 17 {
                        BODY
                    } else {
                        BODY_LO
                    };
                    put(&mut g, x, y, z, col);
                }
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }

    // Staring electric-cyan 404 Glitch Eye recessed into front & back of the octahedron
    block(&mut g, [24, 15, 14], [31, 18, 20], INK);
    block(&mut g, [25, 15, 15], [30, 17, 19], ACCENT_HI);
    block(&mut g, [26, 15, 16], [29, 16, 18], GLOW);
    block(&mut g, [27, 15, 15], [28, 16, 19], PUPIL);
    // Back eye mirror so 3D camera rotations keep reading as a 360° anomaly
    block(&mut g, [25, 38, 15], [30, 40, 19], ACCENT_HI);
    block(&mut g, [27, 39, 16], [28, 40, 18], GLOW);

    // 4 detached orbiting floating corruption shards around the core
    // Front-left cyan shard (high)
    block(&mut g, [11, 12, 18], [14, 15, 24], ACCENT_HI);
    block(&mut g, [12, 13, 19], [13, 14, 23], GLOW);
    // Front-right magenta shard (mid-low)
    block(&mut g, [41, 12, 9], [44, 15, 15], TRIM_HI);
    block(&mut g, [42, 13, 10], [43, 14, 14], GOLD);
    // Back-left magenta-gold shard (mid)
    block(&mut g, [11, 40, 11], [14, 43, 17], TRIM);
    block(&mut g, [12, 41, 13], [13, 42, 16], EMBER);
    // Back-right cyan shard (high)
    block(&mut g, [41, 40, 19], [44, 43, 25], ACCENT);
    block(&mut g, [42, 41, 20], [43, 42, 24], GLOW);

    // Fractured levitating glitch crown ring above apex (z = 29..31)
    ring(&mut g, [CX, CY], [11, 11], [14, 14], 29, 30, ACCENT_HI);
    carve(&mut g, [25, 18, 29], [30, 23, 30]);
    carve(&mut g, [25, 32, 29], [30, 37, 30]);
    put(&mut g, 27, 27, 31, GLOW);
    put(&mut g, 28, 28, 31, GLOW);
    g
}

voxel_model!(
    DEBT_COLLECTOR,
    debt_collector(),
    256,
    slots(Palette::new([40, 26, 52], [186, 36, 58], [255, 58, 72]))
);
voxel_model!(
    NASDAQ_BEHEMOTH,
    nasdaq_behemoth(),
    256,
    slots(Palette::new([48, 38, 32], [224, 174, 52], [44, 232, 148]))
);
voxel_model!(
    UNDEFINED_404,
    undefined_404(),
    256,
    slots(Palette::new([58, 22, 108], [216, 48, 238], [58, 244, 255]))
);

/// Dedicated compile-time 3D voxel model for special/hidden Boss roles, if any.
pub fn special_boss_model(role: BossRole) -> Option<&'static VoxelModel> {
    match role {
        BossRole::DebtCollector => Some(&DEBT_COLLECTOR),
        BossRole::NasdaqBehemoth => Some(&NASDAQ_BEHEMOTH),
        BossRole::Undefined404 => Some(&UNDEFINED_404),
        BossRole::Standard | BossRole::MergeIncoming => None,
    }
}

/// Stable pool slot `0..3` for a special boss role inside the stage variant cache.
pub const fn special_boss_slot(role: BossRole) -> Option<usize> {
    match role {
        BossRole::DebtCollector => Some(0),
        BossRole::NasdaqBehemoth => Some(1),
        BossRole::Undefined404 => Some(2),
        BossRole::Standard | BossRole::MergeIncoming => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::types::Fixed;

    #[test]
    fn every_special_boss_model_fits_stage_invariants() {
        let roles = [
            BossRole::DebtCollector,
            BossRole::NasdaqBehemoth,
            BossRole::Undefined404,
        ];
        let models: Vec<&'static VoxelModel> = roles
            .iter()
            .map(|&r| special_boss_model(r).expect("special boss has dedicated model"))
            .collect();
        for (i, a) in models.iter().enumerate() {
            for b in &models[i + 1..] {
                assert!(!std::ptr::eq(*a, *b), "two special bosses share a static");
            }
            let [w, d, h] = a.stack.extent();
            assert!(w <= 64 && d <= 64 && h <= 32, "extent {w}x{d}x{h}");
            assert_eq!(a.layers, h);
            assert!(a.stack.spacing_q8() > 0);
            let pivot = a.stack.pivot_q8();
            assert_eq!(pivot[0], i32::from(w) * 128);
            assert_eq!(pivot[1], i32::from(d) * 128);
            assert_eq!(pivot[2], 0);
            let levels = a.stack.levels();
            assert_eq!(levels.len(), 1);
            assert_eq!(levels[0].step(), 1);
            let samples: usize = (0..levels[0].layer_count())
                .map(|z| levels[0].layer(z).map_or(0, <[_]>::len))
                .sum();
            assert!(samples > 0, "special boss {i} has no voxels");
            assert!(a.radius > Fixed::ZERO, "special boss {i} radius");
            let palette = a.stack.palette();
            assert!(!palette.is_empty() && palette.len() <= 64);
            assert_eq!(a.light.len(), palette.len());
            assert_eq!(a.dark.len(), palette.len());
        }
        assert!(special_boss_model(BossRole::Standard).is_none());
        assert!(special_boss_model(BossRole::MergeIncoming).is_none());
    }
}
