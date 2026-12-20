//! The original enemies and stationary clock sentries.
//!
//! Every foe is its own sculpt. The normal cast shares one voxel size (one
//! world unit) and reads by silhouette: horns, snouts, shells, wings, robes.
//! Bosses use a coarser voxel (two world units) so their grids stay small
//! while they still fill their collision circle.

use super::palette::{
    ACCENT, ACCENT_HI, BODY, BODY_HI, BODY_LO, BONE, EMBER, EYE, GLOW, GOLD, INK, PUPIL, STEEL,
    STEEL_LO, TRIM, slots,
};
use super::sculpt::{
    CX, CY, H, Scratch, bands, blank, blob, blob_z, block, brow, carve, cell, cone, cyl, eyes,
    front_of, limb, paint_front, paint_top, put, resample_boxed, ring, voxel_model,
    voxel_model_boxed, window,
};
use crate::data::{EnemyId, EnemyLook};

/// Resampled boss grid: 52x34x50 cells at one world unit per cell (towering butcher).
type ButcherGrid = [[[u8; 52]; 34]; 50];
/// Resampled boss grid: 56x40x38 cells at one world unit per cell (menacing broodmother).
type BroodGrid = [[[u8; 56]; 40]; 38];
/// Resampled boss grid: 54x34x54 cells at one world unit per cell (towering stone colossus).
type GolemGrid = [[[u8; 54]; 34]; 54];
/// Resampled boss grid: 60x38x56 cells at one world unit per cell (towering crowned tyrant).
type TyrantGrid = [[[u8; 60]; 38]; 56];

/// Compile-time `EnemyId` to `EnemyLook`. The data table is a `static`, which a
/// const context cannot read, so the mapping is repeated here and
/// `tests::baked_looks_match_the_data_tables` keeps it honest.
pub(super) const fn look(id: EnemyId) -> EnemyLook {
    match id {
        EnemyId::Chaser => EnemyLook::Chaser,
        EnemyId::Runner => EnemyLook::Runner,
        EnemyId::Tank => EnemyLook::Tank,
        EnemyId::Shooter => EnemyLook::Shooter,
        EnemyId::Charger => EnemyLook::Charger,
        EnemyId::Exploder => EnemyLook::Exploder,
        EnemyId::Splitter => EnemyLook::Splitter,
        EnemyId::Healer => EnemyLook::Healer,
        EnemyId::Burrower => EnemyLook::Burrower,
        EnemyId::Wraith => EnemyLook::Wraith,
        EnemyId::Turret => EnemyLook::Turret,
        EnemyId::Swarm => EnemyLook::Swarm,
        EnemyId::BigSwarm => EnemyLook::BigSwarm,
        EnemyId::HeavyChaser => EnemyLook::HeavyChaser,
        EnemyId::Butcher => EnemyLook::Butcher,
        EnemyId::Brood => EnemyLook::Brood,
        EnemyId::Golem => EnemyLook::Golem,
        EnemyId::Tyrant => EnemyLook::Tyrant,
        EnemyId::Hakimi => EnemyLook::Hakimi,
        EnemyId::MaoDie => EnemyLook::MaoDie,
        EnemyId::MilkFrog => EnemyLook::MilkFrog,
        EnemyId::Capybara => EnemyLook::Capybara,
        EnemyId::Malou => EnemyLook::Malou,
        EnemyId::Mambo => EnemyLook::Mambo,
        EnemyId::Deadline => EnemyLook::Chaser,
        EnemyId::Meeting => EnemyLook::Runner,
        EnemyId::Inbox => EnemyLook::Shooter,
        EnemyId::Ticket => EnemyLook::Charger,
        EnemyId::Ping => EnemyLook::Swarm,
        EnemyId::Lag => EnemyLook::Tank,
        EnemyId::Cache => EnemyLook::Exploder,
        EnemyId::Leak => EnemyLook::Splitter,
        EnemyId::Fragment => EnemyLook::Healer,
        EnemyId::Daemon => EnemyLook::Burrower,
        EnemyId::ZombieProc => EnemyLook::Wraith,
        EnemyId::OrphanProc => EnemyLook::Turret,
        EnemyId::Semaphore => EnemyLook::Runner,
        EnemyId::Mutex => EnemyLook::Chaser,
        EnemyId::RaceCondition => EnemyLook::Shooter,
        EnemyId::Overflow => EnemyLook::Tank,
        EnemyId::Underflow => EnemyLook::Wraith,
        EnemyId::Segfault => EnemyLook::Chaser,
        EnemyId::Panic => EnemyLook::Runner,
        EnemyId::Assert => EnemyLook::Shooter,
        EnemyId::Todo => EnemyLook::Charger,
        EnemyId::Fixme => EnemyLook::Swarm,
        EnemyId::Deprecated => EnemyLook::Tank,
        EnemyId::Legacy => EnemyLook::Exploder,
        EnemyId::TheDeadline => EnemyLook::Butcher,
        EnemyId::ScopeCreep => EnemyLook::Brood,
        EnemyId::TheBurnout => EnemyLook::Golem,
        EnemyId::MergeHell => EnemyLook::Tyrant,
        EnemyId::ProdOutage => EnemyLook::Butcher,
        EnemyId::CrossClock => EnemyLook::CrossClock,
        EnemyId::SkewClock => EnemyLook::SkewClock,
        EnemyId::KunIdol => EnemyLook::Butcher,
        EnemyId::MilkFrogKing => EnemyLook::MilkFrog,
        EnemyId::PieChartOverlord => EnemyLook::Tyrant,
    }
}

/// Two stubby feet where the lower front of a body is widest, so they read as
/// feet under the body rather than floating in front of it.
const fn feet(g: &mut Scratch, body: [i32; 3], spread: i32, r: i32, col: u8) {
    let mut side = -1;
    while side <= 1 {
        blob(
            g,
            [CX + side * spread, CY - body[1] * 7 / 10, r],
            [r, r, r + 1],
            2,
            col,
        );
        side += 2;
    }
}

/// Six legs, three per side, with a raised knee and a foot on the ground.
/// `phase == 0` is neutral; `phase == ±1` lifts and swings alternating spider
/// tripods forward/back.
const fn legs6_posed(g: &mut Scratch, z: i32, reach: i32, r: i32, col: u8, phase: i32) {
    const DIRS: [[i32; 2]; 6] = [[10, -7], [10, 0], [10, 7], [-10, -7], [-10, 0], [-10, 7]];
    let mut i = 0;
    while i < 6 {
        let tripod = if matches!(i, 0 | 2 | 4) { 1 } else { -1 };
        let stride = tripod * phase;
        let dx = DIRS[i][0] * reach / 10;
        let dy = DIRS[i][1] * reach / 10 - stride * 6;
        let lift = if stride > 0 { 6 } else { 0 };
        let root = [CX + dx / 2, CY + DIRS[i][1] * reach / 20, 2 * z];
        let knee = [CX + dx * 3 / 4, CY + dy * 3 / 4, 2 * z + 8 + lift];
        let foot = [CX + dx, CY + dy, 2 + lift];
        limb(g, root, knee, r, col);
        limb(g, knee, foot, r, col);
        i += 1;
    }
}

/// Chaser: the baseline melee blob. Round, horned, fanged.
const fn chaser() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 18], [24, 22, 16], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 13, 4);
    limb(
        &mut g,
        [CX - 14, CY - 8, 34],
        [CX - 20, CY - 12, 46],
        3,
        BONE,
    );
    limb(
        &mut g,
        [CX + 14, CY - 8, 34],
        [CX + 20, CY - 12, 46],
        3,
        BONE,
    );
    feet(&mut g, [24, 22, 16], 11, 4, TRIM);
    let plane = eyes(&mut g, 10, 3, 4, 4, 1);
    brow(&mut g, 14, 3, 5, TRIM, plane);
    paint_front(&mut g, 24, 31, 5, 7, 1, INK);
    let fang_l = front_of(&g, 25, 6) - 1;
    let fang_r = front_of(&g, 30, 6) - 1;
    put(&mut g, 25, fang_l, 6, BONE);
    put(&mut g, 30, fang_r, 6, BONE);
    g
}

/// Runner: lean and long-legged, with ears and a tail swept back.
const fn runner() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY - 2, 26], [15, 18, 12], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 17, 9);
    limb(&mut g, [CX - 7, CY, 16], [CX - 9, CY - 3, 3], 3, TRIM);
    limb(&mut g, [CX + 7, CY, 16], [CX + 9, CY - 3, 3], 3, TRIM);
    blob(&mut g, [CX - 9, CY - 7, 3], [4, 6, 3], 2, TRIM);
    blob(&mut g, [CX + 9, CY - 7, 3], [4, 6, 3], 2, TRIM);
    limb(
        &mut g,
        [CX - 8, CY + 4, 36],
        [CX - 13, CY + 14, 46],
        3,
        TRIM,
    );
    limb(
        &mut g,
        [CX + 8, CY + 4, 36],
        [CX + 13, CY + 14, 46],
        3,
        TRIM,
    );
    limb(&mut g, [CX, CY + 14, 26], [CX, CY + 20, 32], 3, TRIM);
    eyes(&mut g, 13, 2, 4, 4, 1);
    paint_front(&mut g, 26, 29, 9, 9, 1, INK);
    g
}

/// Tank: a stone monolith with steel pauldrons and fists.
const fn tank() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 26], [32, 26, 24], 4, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 18, 5);
    block(&mut g, [19, 20, 0], [27, 34, 6], TRIM);
    block(&mut g, [29, 20, 0], [37, 34, 6], TRIM);
    blob(&mut g, [CX - 26, CY, 46], [11, 16, 11], 4, STEEL);
    blob(&mut g, [CX + 26, CY, 46], [11, 16, 11], 4, STEEL);
    blob(&mut g, [CX - 30, CY - 8, 14], [8, 8, 8], 2, STEEL_LO);
    blob(&mut g, [CX + 30, CY - 8, 14], [8, 8, 8], 2, STEEL_LO);
    blob(&mut g, [CX, CY - 10, 54], [14, 13, 10], 4, BODY_HI);
    let plane = eyes(&mut g, 25, 2, 4, 4, 1);
    brow(&mut g, 29, 2, 5, STEEL_LO, plane);
    paint_front(&mut g, 25, 25, 6, 14, 1, INK);
    paint_front(&mut g, 26, 27, 10, 10, 1, GLOW);
    paint_front(&mut g, 31, 31, 8, 12, 1, INK);
    // Gilded rivets along steel pauldrons + specular highlight edge.
    paint_top(&mut g, 14, 16, 26, 29, 0, GOLD);
    paint_top(&mut g, 39, 41, 26, 29, 0, GOLD);
    g
}

/// Shooter: a snouted body with a dorsal fin; the snout is the gun.
const fn shooter() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 4, 18], [21, 19, 16], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 13, 4);
    cyl(&mut g, 1, [CX, 2 * 8 + 1], 7, 17, 24, STEEL_LO);
    cyl(&mut g, 1, [CX, 2 * 8 + 1], 6, 16, 17, GOLD);
    cyl(&mut g, 1, [CX, 2 * 8 + 1], 4, 16, 17, GLOW);
    limb(&mut g, [CX, CY + 12, 32], [CX, CY + 22, 44], 4, ACCENT);
    feet(&mut g, [21, 19, 16], 10, 4, TRIM);
    let plane = eyes(&mut g, 11, 3, 4, 4, 1);
    brow(&mut g, 14, 3, 5, TRIM, plane);
    g
}

/// Charger: a bull. Heavy shoulders, lowered head, horns forward.
const fn charger() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 6, 28], [26, 22, 18], 2, BODY);
    blob(&mut g, [CX, CY - 12, 16], [17, 14, 13], 2, BODY_LO);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 19, 6);
    limb(
        &mut g,
        [CX - 14, CY - 14, 24],
        [CX - 25, CY - 20, 36],
        4,
        BONE,
    );
    limb(
        &mut g,
        [CX + 14, CY - 14, 24],
        [CX + 25, CY - 20, 36],
        4,
        BONE,
    );
    block(&mut g, [18, 20, 0], [24, 28, 6], TRIM);
    block(&mut g, [32, 20, 0], [38, 28, 6], TRIM);
    block(&mut g, [18, 34, 0], [24, 42, 6], TRIM);
    block(&mut g, [32, 34, 0], [38, 42, 6], TRIM);
    let plane = eyes(&mut g, 9, 2, 4, 4, 1);
    brow(&mut g, 13, 2, 5, STEEL, plane);
    paint_front(&mut g, 26, 29, 4, 5, 1, GOLD);
    g
}

/// Exploder: a bomb with a lit fuse and glowing fissures.
const fn exploder() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 20], [22, 22, 18], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 14, 4);
    ring(&mut g, [CX, CY], [0, 0], [14, 14], 0, 1, TRIM);
    ring(&mut g, [CX, CY], [4, 4], [8, 8], 18, 19, GOLD);
    limb(&mut g, [CX, CY, 38], [CX + 4, CY + 2, 48], 2, TRIM);
    blob(&mut g, [CX + 6, CY + 2, 52], [4, 4, 4], 2, EMBER);
    put(&mut g, 31, 29, 26, EYE);
    paint_top(&mut g, 26, 29, 22, 34, 0, EMBER);
    paint_top(&mut g, 20, 24, 26, 28, 0, EMBER);
    paint_front(&mut g, 22, 23, 5, 10, 1, GLOW);
    paint_front(&mut g, 32, 33, 4, 9, 1, EMBER);
    let plane = eyes(&mut g, 10, 3, 4, 4, 1);
    brow(&mut g, 14, 3, 5, TRIM, plane);
    g
}

/// Splitter: two lobes about to part, one eye each, a dark seam between.
const fn splitter() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX - 12, CY, 20], [15, 18, 17], 2, BODY);
    blob(&mut g, [CX + 12, CY, 20], [15, 18, 17], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 14, 4);
    block(&mut g, [27, 14, 3], [28, 42, 30], INK);
    paint_front(&mut g, 18, 22, 10, 14, 1, EYE);
    paint_front(&mut g, 20, 21, 11, 13, 1, PUPIL);
    paint_front(&mut g, 33, 37, 10, 14, 1, EYE);
    paint_front(&mut g, 34, 35, 11, 13, 1, PUPIL);
    feet(&mut g, [15, 18, 17], 17, 4, TRIM);
    g
}

/// Healer: a robed figure with a halo, a chest cross and a staff.
const fn healer() -> Scratch {
    let mut g = blank();
    cone(&mut g, [CX, CY], [22, 20], [12, 11], 0, 20, BODY);
    blob(&mut g, [CX, CY, 46], [13, 12, 11], 2, BODY_HI);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 18, 4);
    ring(&mut g, [CX, CY], [9, 9], [14, 14], 29, 29, GOLD);
    paint_front(&mut g, 27, 28, 8, 16, 1, ACCENT);
    paint_front(&mut g, 24, 31, 12, 13, 1, ACCENT);
    limb(&mut g, [CX + 19, CY - 4, 2], [CX + 19, CY - 4, 42], 2, TRIM);
    blob(&mut g, [CX + 19, CY - 4, 46], [4, 4, 4], 2, GLOW);
    eyes(&mut g, 21, 3, 3, 4, 1);
    g
}

/// Burrower: a low mole with a snout, digging claws and a skirt of dirt.
const fn burrower() -> Scratch {
    let mut g = blank();
    ring(&mut g, [CX, CY + 2], [18, 20], [26, 28], 0, 2, TRIM);
    blob(&mut g, [CX, CY + 2, 16], [22, 24, 16], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 12, 3);
    blob(&mut g, [CX, CY - 22, 12], [8, 8, 7], 2, ACCENT);
    limb(
        &mut g,
        [CX - 16, CY - 10, 10],
        [CX - 20, CY - 15, 4],
        3,
        BONE,
    );
    limb(
        &mut g,
        [CX + 16, CY - 10, 10],
        [CX + 20, CY - 15, 4],
        3,
        BONE,
    );
    eyes(&mut g, 10, 2, 4, 4, 1);
    g
}

/// Wraith: a hooded shade tapering to a ragged hem, hollow glowing eyes.
const fn wraith() -> Scratch {
    let mut g = blank();
    cone(&mut g, [CX, CY], [6, 6], [20, 18], 0, 18, BODY);
    blob(&mut g, [CX, CY, 40], [20, 18, 14], 2, BODY);
    // A peaked hood so the shade reads apart from the robe-less shooters.
    blob(&mut g, [CX, CY, 50], [8, 8, 8], 2, BODY_HI);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 22, 4);
    carve(&mut g, [20, 20, 0], [22, 36, 2]);
    carve(&mut g, [30, 20, 0], [32, 36, 3]);
    carve(&mut g, [26, 20, 0], [27, 36, 1]);
    paint_front(&mut g, 21, 25, 16, 21, 1, INK);
    paint_front(&mut g, 30, 34, 16, 21, 1, INK);
    paint_front(&mut g, 22, 24, 17, 19, 2, GLOW);
    paint_front(&mut g, 31, 33, 17, 19, 2, GLOW);
    paint_front(&mut g, 26, 29, 10, 13, 1, INK);
    limb(&mut g, [CX - 16, CY, 34], [CX - 22, CY - 6, 44], 3, BODY_LO);
    limb(&mut g, [CX + 16, CY, 34], [CX + 22, CY - 6, 44], 3, BODY_LO);
    g
}

/// Turret: a bolted base, a column and a boxy head with a barrel.
const fn turret() -> Scratch {
    let mut g = blank();
    ring(&mut g, [CX, CY], [0, 0], [28, 28], 0, 2, STEEL_LO);
    block(&mut g, [18, 18, 0], [23, 23, 4], STEEL_LO);
    block(&mut g, [33, 18, 0], [38, 23, 4], STEEL_LO);
    block(&mut g, [18, 33, 0], [23, 38, 4], STEEL_LO);
    block(&mut g, [33, 33, 0], [38, 38, 4], STEEL_LO);
    cyl(&mut g, 2, [CX, CY], 12, 3, 16, STEEL);
    ring(&mut g, [CX, CY], [11, 11], [14, 14], 8, 9, GOLD);
    blob(&mut g, [CX, CY, 40], [16, 16, 10], 4, STEEL);
    cyl(&mut g, 1, [CX, 2 * 19 + 1], 6, 14, 24, STEEL_LO);
    cyl(&mut g, 1, [CX, 2 * 19 + 1], 4, 13, 14, GLOW);
    paint_front(&mut g, 26, 29, 23, 24, 1, GLOW);
    g
}

/// A stepped clock case with four illuminated outlets. The inlaid dial and
/// the arms spell + or × even without colour, including from a low camera.
const fn clock(skew: bool) -> Scratch {
    let mut g = blank();
    let c = [CX, CY];
    ring(&mut g, c, [0; 2], [25; 2], 0, 2, STEEL_LO);
    ring(&mut g, c, [0; 2], [23; 2], 3, 4, TRIM);
    ring(&mut g, c, [0; 2], [18; 2], 5, 6, ACCENT);
    ring(&mut g, c, [0; 2], [16; 2], 7, 13, BODY_LO);
    let mut y = 11;
    while y < 45 {
        let mut x = 11;
        while x < 45 {
            let dx = (2 * x + 1 - CX).abs();
            let dy = (2 * y + 1 - CY).abs();
            let (along, across) = if skew {
                ((dx + dy) * 181 / 256, (dx - dy).abs() * 181 / 256)
            } else if dx > dy {
                (dx, dy)
            } else {
                (dy, dx)
            };
            if along <= 32 && across <= 7 {
                block(&mut g, [x, y, 7], [x, y, 12], STEEL_LO);
                block(&mut g, [x, y, 10], [x, y, 13], BODY);
                if along >= 27 {
                    block(&mut g, [x, y, 8], [x, y, 14], TRIM);
                    if across <= 4 {
                        block(&mut g, [x, y, 10], [x, y, 12], GLOW);
                    }
                    put(&mut g, x, y, 14, ACCENT_HI);
                } else if across <= 3 {
                    put(&mut g, x, y, 14, GLOW);
                }
            }
            if dx * dx + dy * dy <= 17 * 17 {
                block(&mut g, [x, y, 13], [x, y, 17], BODY);
                let rim = dx * dx + dy * dy > 13 * 13;
                put(&mut g, x, y, 18, if rim { ACCENT } else { INK });
                if across <= 3 && !rim {
                    put(&mut g, x, y, 19, GLOW);
                }
            }
            x += 1;
        }
        y += 1;
    }
    g
}

/// Swarm: a tiny winged bug.
const fn swarm() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 12], [8, 10, 7], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 9, 3);
    ring(&mut g, [CX - 9, CY + 2], [0, 0], [7, 5], 9, 9, ACCENT_HI);
    ring(&mut g, [CX + 9, CY + 2], [0, 0], [7, 5], 9, 9, ACCENT_HI);
    limb(&mut g, [CX, CY + 10, 10], [CX, CY + 14, 6], 2, TRIM);
    limb(&mut g, [CX - 5, CY - 2, 6], [CX - 7, CY - 4, 2], 2, TRIM);
    limb(&mut g, [CX + 5, CY - 2, 6], [CX + 7, CY - 4, 2], 2, TRIM);
    eyes(&mut g, 6, 1, 3, 3, 1);
    g
}

/// Big Swarm: a striped brood bug with two wing pairs.
const fn big_swarm() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 6, 16], [14, 18, 12], 2, BODY);
    blob(&mut g, [CX, CY - 10, 14], [11, 10, 10], 2, BODY_HI);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 12, 4);
    paint_top(&mut g, 20, 35, 31, 32, 0, TRIM);
    paint_top(&mut g, 20, 35, 35, 36, 0, TRIM);
    ring(&mut g, [CX - 14, CY + 2], [0, 0], [9, 6], 13, 13, ACCENT_HI);
    ring(&mut g, [CX + 14, CY + 2], [0, 0], [9, 6], 13, 13, ACCENT_HI);
    ring(&mut g, [CX - 12, CY + 14], [0, 0], [8, 5], 12, 12, ACCENT);
    ring(&mut g, [CX + 12, CY + 14], [0, 0], [8, 5], 12, 12, ACCENT);
    limb(&mut g, [CX - 5, CY - 18, 10], [CX - 3, CY - 20, 8], 2, BONE);
    limb(&mut g, [CX + 5, CY - 18, 10], [CX + 3, CY - 20, 8], 2, BONE);
    limb(&mut g, [CX - 8, CY - 4, 8], [CX - 12, CY - 6, 2], 2, TRIM);
    limb(&mut g, [CX + 8, CY - 4, 8], [CX + 12, CY - 6, 2], 2, TRIM);
    limb(&mut g, [CX - 8, CY + 8, 8], [CX - 12, CY + 10, 2], 2, TRIM);
    limb(&mut g, [CX + 8, CY + 8, 8], [CX + 12, CY + 10, 2], 2, TRIM);
    eyes(&mut g, 8, 2, 4, 4, 1);
    g
}

/// Heavy Chaser: the chaser with a spiked steel shell and tusks.
const fn heavy_chaser() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 24], [28, 25, 20], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 16, 4);
    blob_z(
        &mut g,
        [CX, CY + 5, 28],
        [26, 22, 18],
        4,
        0,
        18,
        H as i32 - 1,
        STEEL,
    );
    limb(&mut g, [CX, CY + 10, 44], [CX, CY + 14, 54], 3, BONE);
    limb(
        &mut g,
        [CX - 13, CY + 6, 42],
        [CX - 19, CY + 10, 52],
        3,
        BONE,
    );
    limb(
        &mut g,
        [CX + 13, CY + 6, 42],
        [CX + 19, CY + 10, 52],
        3,
        BONE,
    );
    feet(&mut g, [28, 25, 20], 14, 5, TRIM);
    limb(
        &mut g,
        [CX - 15, CY - 20, 12],
        [CX - 17, CY - 24, 24],
        3,
        BONE,
    );
    limb(
        &mut g,
        [CX + 15, CY - 20, 12],
        [CX + 17, CY - 24, 24],
        3,
        BONE,
    );
    let plane = eyes(&mut g, 12, 3, 4, 4, 1);
    brow(&mut g, 16, 3, 5, TRIM, plane);
    paint_front(&mut g, 23, 32, 6, 8, 1, INK);
    g
}

/// Butcher: a hulking apron and a cleaver, with a hook for the other hand.
pub(super) const fn butcher_sculpt() -> Scratch {
    butcher_sculpt_ex(true)
}

pub(super) const fn butcher_sculpt_ex(with_weapons: bool) -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 30], [30, 28, 28], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 21, 6);
    paint_front(&mut g, 19, 36, 5, 19, 1, BONE);
    paint_front(&mut g, 24, 26, 8, 10, 2, ACCENT);
    paint_front(&mut g, 30, 33, 12, 13, 2, EMBER);
    // Brass apron buckle & spiked shoulder collar rivets.
    paint_front(&mut g, 26, 29, 17, 18, 2, GOLD);
    blob(&mut g, [CX, CY - 6, 56], [12, 12, 8], 2, BODY_HI);
    limb(
        &mut g,
        [CX - 10, CY - 6, 60],
        [CX - 20, CY - 8, 62],
        2,
        BONE,
    );
    limb(
        &mut g,
        [CX + 10, CY - 6, 60],
        [CX + 20, CY - 8, 62],
        2,
        BONE,
    );
    block(&mut g, [17, 22, 0], [25, 34, 6], TRIM);
    block(&mut g, [31, 22, 0], [39, 34, 6], TRIM);
    limb(&mut g, [CX + 24, CY, 40], [CX + 30, CY - 6, 30], 5, BODY_LO);
    limb(&mut g, [CX - 24, CY, 40], [CX - 30, CY - 6, 28], 5, BODY_LO);
    if with_weapons {
        // Razor-sharp gleaming cleaver blade with brass hilt rivets & specular edge.
        block(&mut g, [40, 18, 20], [42, 32, 40], STEEL);
        block(&mut g, [40, 18, 20], [42, 20, 40], EYE);
        block(&mut g, [40, 30, 20], [42, 32, 40], STEEL_LO);
        put(&mut g, 41, 27, 23, GOLD);
        put(&mut g, 41, 27, 36, GOLD);
        limb(
            &mut g,
            [CX - 31, CY - 8, 26],
            [CX - 31, CY - 8, 12],
            2,
            STEEL,
        );
        limb(
            &mut g,
            [CX - 31, CY - 8, 12],
            [CX - 26, CY - 10, 10],
            2,
            STEEL,
        );
    }
    let plane = eyes(&mut g, 26, 2, 4, 4, 1);
    brow(&mut g, 30, 2, 5, TRIM, plane);
    paint_front(&mut g, 24, 31, 22, 24, 1, INK);
    g
}

/// Brood: an egg sac on six legs, studded with pods, with a fanged head.
pub(super) const fn brood_sculpt() -> Scratch {
    brood_sculpt_ex(0)
}

pub(super) const fn brood_sculpt_ex(leg_phase: i32) -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 4, 24], [32, 30, 24], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 17, 4);
    blob(&mut g, [CX - 14, CY + 12, 46], [8, 8, 8], 2, ACCENT);
    blob(&mut g, [CX - 14, CY + 12, 50], [3, 3, 3], 2, GLOW);
    blob(&mut g, [CX + 12, CY + 16, 44], [7, 7, 7], 2, ACCENT_HI);
    blob(&mut g, [CX + 12, CY + 16, 48], [3, 3, 3], 2, EYE);
    blob(&mut g, [CX - 2, CY + 24, 42], [7, 7, 7], 2, ACCENT);
    blob(&mut g, [CX - 2, CY + 24, 46], [3, 3, 3], 2, GLOW);
    blob(&mut g, [CX + 20, CY + 2, 40], [6, 6, 6], 2, ACCENT_HI);
    blob(&mut g, [CX - 22, CY - 2, 40], [6, 6, 6], 2, ACCENT);
    blob(&mut g, [CX, CY - 22, 18], [14, 12, 12], 2, BODY_LO);
    limb(
        &mut g,
        [CX - 8, CY - 30, 14],
        [CX - 5, CY - 30, 8],
        3,
        STEEL,
    );
    limb(
        &mut g,
        [CX + 8, CY - 30, 14],
        [CX + 5, CY - 30, 8],
        3,
        STEEL,
    );
    legs6_posed(&mut g, 10, 34, 4, TRIM, leg_phase);
    paint_front(&mut g, 24, 26, 12, 14, 1, GLOW);
    paint_front(&mut g, 30, 32, 12, 14, 1, GLOW);
    paint_front(&mut g, 22, 23, 16, 17, 1, GLOW);
    paint_front(&mut g, 33, 34, 16, 17, 1, GLOW);
    g
}

/// Golem: a stone torso with a glowing core, blocky shoulders and fists.
pub(super) const fn golem_sculpt() -> Scratch {
    golem_sculpt_ex(true)
}

pub(super) const fn golem_sculpt_ex(with_arms: bool) -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 28], [30, 24, 26], 4, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 20, 5);
    block(&mut g, [16, 20, 0], [26, 36, 8], TRIM);
    block(&mut g, [30, 20, 0], [40, 36, 8], TRIM);
    blob(&mut g, [CX - 26, CY, 44], [11, 15, 12], 4, BODY_HI);
    blob(&mut g, [CX + 26, CY, 44], [11, 15, 12], 4, BODY_HI);
    if with_arms {
        limb(&mut g, [CX - 30, CY, 38], [CX - 32, CY - 8, 16], 7, BODY_LO);
        limb(&mut g, [CX + 30, CY, 38], [CX + 32, CY - 8, 16], 7, BODY_LO);
        blob(&mut g, [CX - 32, CY - 10, 10], [9, 9, 9], 4, BODY_LO);
        blob(&mut g, [CX + 32, CY - 10, 10], [9, 9, 9], 4, BODY_LO);
        // Glowing magma knuckle veins
        paint_front(&mut g, 11, 13, 4, 6, 1, EMBER);
        paint_front(&mut g, 42, 44, 4, 6, 1, EMBER);
    }
    paint_top(&mut g, 13, 16, 26, 30, 0, GOLD);
    paint_top(&mut g, 39, 42, 26, 30, 0, GOLD);
    blob(&mut g, [CX, CY - 2, 58], [13, 12, 9], 4, BODY_LO);
    paint_front(&mut g, 24, 31, 13, 21, 1, GLOW);
    paint_front(&mut g, 26, 29, 15, 19, 2, EMBER);
    paint_front(&mut g, 27, 28, 16, 18, 2, EYE);
    paint_top(&mut g, 20, 35, 27, 29, 0, GLOW);
    eyes(&mut g, 25, 2, 4, 4, 1);
    g
}

/// Tyrant: crowned, horned and caped, with shoulder spikes, gilded trim and a chest gem.
pub(super) const fn tyrant_sculpt() -> Scratch {
    tyrant_sculpt_ex(true)
}

pub(super) const fn tyrant_sculpt_ex(with_crown: bool) -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 28], [30, 24, 26], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 20, 5);
    block(&mut g, [14, 40, 2], [42, 44, 26], TRIM);
    // Gilded royal cloak trim along hem and shoulders.
    block(&mut g, [14, 40, 2], [42, 44, 4], GOLD);
    block(&mut g, [14, 40, 24], [42, 44, 26], GOLD);
    block(&mut g, [17, 20, 0], [26, 34, 8], TRIM);
    block(&mut g, [30, 20, 0], [39, 34, 8], TRIM);
    limb(&mut g, [CX - 28, CY, 44], [CX - 38, CY, 56], 4, STEEL);
    limb(&mut g, [CX + 28, CY, 44], [CX + 38, CY, 56], 4, STEEL);
    limb(&mut g, [CX - 30, CY, 40], [CX - 34, CY - 8, 20], 6, BODY_LO);
    limb(&mut g, [CX + 30, CY, 40], [CX + 34, CY - 8, 20], 6, BODY_LO);
    blob(&mut g, [CX, CY - 2, 54], [16, 15, 10], 2, BODY_HI);
    if with_crown {
        ring(&mut g, [CX, CY - 2], [12, 12], [17, 17], 28, 30, GOLD);
        const POINTS: [[i32; 2]; 6] = [[17, 0], [9, 15], [-9, 15], [-17, 0], [-9, -15], [9, -15]];
        let mut i = 0;
        while i < 6 {
            let x = cell(CX + POINTS[i][0]);
            let y = cell(CY - 2 + POINTS[i][1]);
            put(&mut g, x, y, 31, GOLD);
            i += 1;
        }
        // Crown centerpiece jewel
        paint_front(&mut g, 27, 28, 29, 30, 1, GLOW);
        paint_front(&mut g, 27, 27, 30, 30, 2, EYE);
    }
    limb(
        &mut g,
        [CX - 16, CY - 2, 54],
        [CX - 30, CY - 2, 60],
        4,
        BONE,
    );
    limb(
        &mut g,
        [CX + 16, CY - 2, 54],
        [CX + 30, CY - 2, 60],
        4,
        BONE,
    );
    paint_front(&mut g, 22, 25, 25, 26, 1, GLOW);
    paint_front(&mut g, 30, 33, 25, 26, 1, GLOW);
    paint_front(&mut g, 24, 31, 20, 22, 1, INK);
    let fang_l = front_of(&g, 25, 21) - 1;
    let fang_r = front_of(&g, 30, 21) - 1;
    put(&mut g, 25, fang_l, 21, BONE);
    put(&mut g, 30, fang_r, 21, BONE);
    paint_front(&mut g, 24, 31, 11, 17, 1, STEEL);
    paint_front(&mut g, 26, 29, 12, 16, 2, GLOW);
    paint_front(&mut g, 27, 28, 13, 15, 2, EYE);
    g
}

voxel_model!(
    CHASER,
    chaser(),
    256,
    slots(look(EnemyId::Chaser).palette())
);
voxel_model!(
    RUNNER,
    runner(),
    256,
    slots(look(EnemyId::Runner).palette())
);
voxel_model!(TANK, tank(), 256, slots(look(EnemyId::Tank).palette()));
voxel_model!(
    SHOOTER,
    shooter(),
    256,
    slots(look(EnemyId::Shooter).palette())
);
voxel_model!(
    CHARGER,
    charger(),
    256,
    slots(look(EnemyId::Charger).palette())
);
voxel_model!(
    EXPLODER,
    exploder(),
    256,
    slots(look(EnemyId::Exploder).palette())
);
voxel_model!(
    SPLITTER,
    splitter(),
    256,
    slots(look(EnemyId::Splitter).palette())
);
voxel_model!(
    HEALER,
    healer(),
    256,
    slots(look(EnemyId::Healer).palette())
);
voxel_model!(
    BURROWER,
    burrower(),
    256,
    slots(look(EnemyId::Burrower).palette())
);
voxel_model!(
    WRAITH,
    wraith(),
    256,
    slots(look(EnemyId::Wraith).palette())
);
voxel_model!(
    TURRET,
    turret(),
    256,
    slots(look(EnemyId::Turret).palette())
);
voxel_model!(
    CROSS_CLOCK,
    clock(false),
    256,
    slots(look(EnemyId::CrossClock).palette())
);
voxel_model!(
    SKEW_CLOCK,
    clock(true),
    256,
    slots(look(EnemyId::SkewClock).palette())
);
voxel_model!(SWARM, swarm(), 256, slots(look(EnemyId::Swarm).palette()));
voxel_model!(
    BIG_SWARM,
    big_swarm(),
    256,
    slots(look(EnemyId::BigSwarm).palette())
);
voxel_model!(
    HEAVY_CHASER,
    heavy_chaser(),
    256,
    slots(look(EnemyId::HeavyChaser).palette())
);
/// Resampled to 52x34x50 cells for towering butcher stature.
fn butcher() -> Box<ButcherGrid> {
    let src = butcher_sculpt();
    resample_boxed::<56, 56, 32, 52, 34, 50>(&src, window(&src))
}

voxel_model_boxed!(
    BUTCHER,
    butcher(),
    256,
    slots(look(EnemyId::Butcher).palette()),
);
/// Resampled to 56x40x38 cells for imposing spider-broodmother stature.
fn brood() -> Box<BroodGrid> {
    let src = brood_sculpt();
    resample_boxed::<56, 56, 32, 56, 40, 38>(&src, window(&src))
}

voxel_model_boxed!(BROOD, brood(), 256, slots(look(EnemyId::Brood).palette()),);
/// Resampled to 54x34x54 cells for towering stone colossus stature.
fn golem() -> Box<GolemGrid> {
    let src = golem_sculpt();
    resample_boxed::<56, 56, 32, 54, 34, 54>(&src, window(&src))
}

voxel_model_boxed!(GOLEM, golem(), 256, slots(look(EnemyId::Golem).palette()),);
/// Resampled to 60x38x56 cells for towering crowned final-boss stature.
fn tyrant() -> Box<TyrantGrid> {
    let src = tyrant_sculpt();
    resample_boxed::<56, 56, 32, 60, 38, 56>(&src, window(&src))
}

voxel_model_boxed!(
    TYRANT,
    tyrant(),
    256,
    slots(look(EnemyId::Tyrant).palette()),
);
