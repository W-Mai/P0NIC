//! Lazily baked articulated 3D voxel rigs: multi-frame keyframe poses, clean
//! articulated boss torsos (with detached limbs/weapons omitted while preserving
//! exact full-silhouette resample proportions), and joint-pivoted 3D sub-parts.
//!
//! Every model here initializes on first use via [`std::sync::LazyLock`] and
//! heap-boxed grids for tall bosses, keeping `.rodata` and WASM stack usage
//! minimal while steady-state arena rendering remains O(1) and zero-allocation.

use crate::data::{EnemyId, Palette};

use super::VoxelModel;
use super::foes;
use super::memes;
use super::palette::{
    ACCENT, ACCENT_HI, BODY, BODY_HI, BODY_LO, EMBER, EYE, GLOW, GOLD, INK, PUPIL, STEEL, STEEL_LO,
    TRIM, TRIM_HI, kun_idol_palette, milk_frog_palette, slots,
};
use super::roster::{self, FrogPose, KunPose};
use super::sculpt::{
    CX, CY, PartPivot, Scratch, blank, blob, block, boss_blank, carve, cone, cyl, limb,
    paint_front, put, resample_boxed, ring, voxel_model, voxel_model_boxed, voxel_part,
    voxel_part_boxed, window,
};
use super::special_bosses;

/// Dense identifier for every articulated rig body, keyframe pose, and detached
/// 3D sub-part rendered in the live arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RigModelId {
    // --- Flagship 1: KunIdol (蔡徐坤) ---
    KunDribbleUp = 0,
    KunDribbleDown,
    KunIronShoulder,
    KunStagger,
    KunBall,
    // --- Flagship 2: MilkFrogKing (奶龙王) & MilkFrog ---
    FrogKingWalkL,
    FrogKingWalkR,
    FrogKingLaugh,
    FrogKingLeap,
    FrogCrown,
    FrogMobWalkL,
    FrogMobWalkR,
    FrogMobLaugh,
    // --- Standard Bosses (10) ---
    ButcherBody,
    ButcherCleaver,
    ButcherHook,
    TyrantBody,
    TyrantSword,
    TyrantCrown,
    DeadlineBody,
    DeadlineHandLong,
    DeadlineHandShort,
    DeadlineWingL,
    DeadlineWingR,
    DeadlineScytheL,
    DeadlineScytheR,
    PieBody,
    PieHolo,
    PieWingL,
    PieWingR,
    PieLaser,
    GolemBody,
    GolemFistL,
    GolemFistR,
    BurnoutBody,
    BurnoutFistL,
    BurnoutFistR,
    BurnoutSmoke,
    OutageBody,
    OutageSiren,
    OutagePager,
    ScopeBody,
    ScopeHeadGold,
    ScopeHeadCyan,
    ScopeHeadEmber,
    BroodWalkA,
    BroodWalkB,
    MergeCrest,
    // --- Endgame Special Bosses (4) ---
    DebtBody,
    DebtScythe,
    DebtLedger,
    DebtHalo,
    NasdaqBody,
    NasdaqBullCandle,
    NasdaqBearCandle,
    Void404Body,
    Void404ShardCyan,
    Void404ShardMagenta,
    Void404Crown,
    MonolithBody,
    MonolithReel,
    // --- Signature Mobs ---
    CapyBody,
    CapyTangerine,
}

impl RigModelId {
    pub const COUNT: usize = Self::CapyTangerine as usize + 1;

    pub const ALL: [Self; Self::COUNT] = [
        Self::KunDribbleUp,
        Self::KunDribbleDown,
        Self::KunIronShoulder,
        Self::KunStagger,
        Self::KunBall,
        Self::FrogKingWalkL,
        Self::FrogKingWalkR,
        Self::FrogKingLaugh,
        Self::FrogKingLeap,
        Self::FrogCrown,
        Self::FrogMobWalkL,
        Self::FrogMobWalkR,
        Self::FrogMobLaugh,
        Self::ButcherBody,
        Self::ButcherCleaver,
        Self::ButcherHook,
        Self::TyrantBody,
        Self::TyrantSword,
        Self::TyrantCrown,
        Self::DeadlineBody,
        Self::DeadlineHandLong,
        Self::DeadlineHandShort,
        Self::DeadlineWingL,
        Self::DeadlineWingR,
        Self::DeadlineScytheL,
        Self::DeadlineScytheR,
        Self::PieBody,
        Self::PieHolo,
        Self::PieWingL,
        Self::PieWingR,
        Self::PieLaser,
        Self::GolemBody,
        Self::GolemFistL,
        Self::GolemFistR,
        Self::BurnoutBody,
        Self::BurnoutFistL,
        Self::BurnoutFistR,
        Self::BurnoutSmoke,
        Self::OutageBody,
        Self::OutageSiren,
        Self::OutagePager,
        Self::ScopeBody,
        Self::ScopeHeadGold,
        Self::ScopeHeadCyan,
        Self::ScopeHeadEmber,
        Self::BroodWalkA,
        Self::BroodWalkB,
        Self::MergeCrest,
        Self::DebtBody,
        Self::DebtScythe,
        Self::DebtLedger,
        Self::DebtHalo,
        Self::NasdaqBody,
        Self::NasdaqBullCandle,
        Self::NasdaqBearCandle,
        Self::Void404Body,
        Self::Void404ShardCyan,
        Self::Void404ShardMagenta,
        Self::Void404Crown,
        Self::MonolithBody,
        Self::MonolithReel,
        Self::CapyBody,
        Self::CapyTangerine,
    ];
}

/// Resolve any articulated rig model by id (O(1) steady-state).
pub fn rig_model(id: RigModelId) -> &'static VoxelModel {
    match id {
        RigModelId::KunDribbleUp => &KUN_DRIBBLE_UP,
        RigModelId::KunDribbleDown => &KUN_DRIBBLE_DOWN,
        RigModelId::KunIronShoulder => &KUN_IRON_SHOULDER,
        RigModelId::KunStagger => &KUN_STAGGER,
        RigModelId::KunBall => &KUN_BALL,
        RigModelId::FrogKingWalkL => &FROG_KING_WALK_L,
        RigModelId::FrogKingWalkR => &FROG_KING_WALK_R,
        RigModelId::FrogKingLaugh => &FROG_KING_LAUGH,
        RigModelId::FrogKingLeap => &FROG_KING_LEAP,
        RigModelId::FrogCrown => &FROG_CROWN,
        RigModelId::FrogMobWalkL => &FROG_MOB_WALK_L,
        RigModelId::FrogMobWalkR => &FROG_MOB_WALK_R,
        RigModelId::FrogMobLaugh => &FROG_MOB_LAUGH,
        RigModelId::ButcherBody => &BUTCHER_BODY,
        RigModelId::ButcherCleaver => &BUTCHER_CLEAVER,
        RigModelId::ButcherHook => &BUTCHER_HOOK,
        RigModelId::TyrantBody => &TYRANT_BODY,
        RigModelId::TyrantSword => &TYRANT_SWORD,
        RigModelId::TyrantCrown => &TYRANT_CROWN,
        RigModelId::DeadlineBody => &DEADLINE_BODY,
        RigModelId::DeadlineHandLong => &DEADLINE_HAND_LONG,
        RigModelId::DeadlineHandShort => &DEADLINE_HAND_SHORT,
        RigModelId::DeadlineWingL => &DEADLINE_WING_L,
        RigModelId::DeadlineWingR => &DEADLINE_WING_R,
        RigModelId::DeadlineScytheL => &DEADLINE_SCYTHE_L,
        RigModelId::DeadlineScytheR => &DEADLINE_SCYTHE_R,
        RigModelId::PieBody => &PIE_BODY,
        RigModelId::PieHolo => &PIE_HOLO,
        RigModelId::PieWingL => &PIE_WING_L,
        RigModelId::PieWingR => &PIE_WING_R,
        RigModelId::PieLaser => &PIE_LASER,
        RigModelId::GolemBody => &GOLEM_BODY,
        RigModelId::GolemFistL => &GOLEM_FIST_L,
        RigModelId::GolemFistR => &GOLEM_FIST_R,
        RigModelId::BurnoutBody => &BURNOUT_BODY,
        RigModelId::BurnoutFistL => &BURNOUT_FIST_L,
        RigModelId::BurnoutFistR => &BURNOUT_FIST_R,
        RigModelId::BurnoutSmoke => &BURNOUT_SMOKE,
        RigModelId::OutageBody => &OUTAGE_BODY,
        RigModelId::OutageSiren => &OUTAGE_SIREN,
        RigModelId::OutagePager => &OUTAGE_PAGER,
        RigModelId::ScopeBody => &SCOPE_BODY,
        RigModelId::ScopeHeadGold => &SCOPE_HEAD_GOLD,
        RigModelId::ScopeHeadCyan => &SCOPE_HEAD_CYAN,
        RigModelId::ScopeHeadEmber => &SCOPE_HEAD_EMBER,
        RigModelId::BroodWalkA => &BROOD_WALK_A,
        RigModelId::BroodWalkB => &BROOD_WALK_B,
        RigModelId::MergeCrest => &MERGE_CREST,
        RigModelId::DebtBody => &DEBT_BODY,
        RigModelId::DebtScythe => &DEBT_SCYTHE,
        RigModelId::DebtLedger => &DEBT_LEDGER,
        RigModelId::DebtHalo => &DEBT_HALO,
        RigModelId::NasdaqBody => &NASDAQ_BODY,
        RigModelId::NasdaqBullCandle => &NASDAQ_BULL_CANDLE,
        RigModelId::NasdaqBearCandle => &NASDAQ_BEAR_CANDLE,
        RigModelId::Void404Body => &VOID404_BODY,
        RigModelId::Void404ShardCyan => &VOID404_SHARD_CYAN,
        RigModelId::Void404ShardMagenta => &VOID404_SHARD_MAGENTA,
        RigModelId::Void404Crown => &VOID404_CROWN,
        RigModelId::MonolithBody => &MONOLITH_BODY,
        RigModelId::MonolithReel => &MONOLITH_REEL,
        RigModelId::CapyBody => &CAPY_BODY,
        RigModelId::CapyTangerine => &CAPY_TANGERINE,
    }
}

// ============================================================================
// Palettes (shared with the matching base boss sculptures)
// ============================================================================

const DEADLINE_PAL: Palette = Palette::new([60, 64, 76], [200, 60, 60], [250, 200, 70]);
const SCOPE_PAL: Palette = Palette::new([90, 110, 90], [200, 190, 120], [250, 220, 90]);
const BURNOUT_PAL: Palette = Palette::new([120, 116, 112], [80, 76, 74], [255, 120, 40]);
const MERGE_PAL: Palette = Palette::new([90, 130, 90], [60, 90, 60], [250, 220, 90]);
const OUTAGE_PAL: Palette = Palette::new([80, 84, 96], [50, 54, 64], [250, 60, 50]);
const PIE_PAL: Palette = Palette::new([52, 60, 92], [236, 78, 134], [52, 222, 232]);
const DEBT_PAL: Palette = Palette::new([40, 26, 52], [186, 36, 58], [255, 58, 72]);
const NASDAQ_PAL: Palette = Palette::new([48, 38, 32], [224, 174, 52], [44, 232, 148]);
const VOID404_PAL: Palette = Palette::new([58, 22, 108], [216, 48, 238], [58, 244, 255]);
const MONOLITH_PAL: Palette = Palette::new([22, 34, 30], [188, 128, 56], [48, 244, 152]);
const CAPY_PAL: Palette = Palette::new([176, 124, 84], [120, 82, 56], [70, 50, 40]);

// ============================================================================
// Flagship 1: KunIdol (蔡徐坤) multi-frame poses + detached spinning Basketball
// ============================================================================

voxel_model_boxed!(
    KUN_DRIBBLE_UP,
    roster::kun_idol_pose(KunPose::DribbleUp),
    256,
    kun_idol_palette()
);
voxel_model_boxed!(
    KUN_DRIBBLE_DOWN,
    roster::kun_idol_pose(KunPose::DribbleDown),
    256,
    kun_idol_palette()
);
voxel_model_boxed!(
    KUN_IRON_SHOULDER,
    roster::kun_idol_pose(KunPose::IronShoulder),
    256,
    kun_idol_palette()
);
voxel_model_boxed!(
    KUN_STAGGER,
    roster::kun_idol_pose(KunPose::Stagger),
    256,
    kun_idol_palette()
);

const fn kun_ball_part() -> Scratch {
    let mut g = blank();
    let (bx, by, bz) = (CX, CY, 16);
    blob(&mut g, [bx, by, bz], [13, 13, 13], 2, ACCENT);
    blob(&mut g, [bx - 4, by - 5, bz + 5], [5, 5, 4], 2, ACCENT_HI);
    let mut z = 1i32;
    while z <= 15 {
        let mut y = 20i32;
        while y <= 36 {
            let mut x = 20i32;
            while x <= 36 {
                let c = g[z as usize][y as usize][x as usize];
                if c == ACCENT || c == ACCENT_HI {
                    let dx = (2 * x + 1 - bx).abs();
                    let dy = (2 * y + 1 - by).abs();
                    let dz = (2 * z + 1 - bz).abs();
                    let r2 = dx * dx + dy * dy + dz * dz;
                    if r2 >= 10 * 10 && (dz <= 1 || dx <= 1 || dy <= 1) {
                        g[z as usize][y as usize][x as usize] = PUPIL;
                    }
                }
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
    g
}

voxel_part!(
    KUN_BALL,
    kun_ball_part(),
    256,
    kun_idol_palette(),
    PartPivot::Center
);

// ============================================================================
// Flagship 2: MilkFrogKing (奶龙王) & MilkFrog poses + detached Royal Crown
// ============================================================================

voxel_model_boxed!(
    FROG_KING_WALK_L,
    roster::milk_frog_king_pose(FrogPose::WalkL),
    256,
    milk_frog_palette()
);
voxel_model_boxed!(
    FROG_KING_WALK_R,
    roster::milk_frog_king_pose(FrogPose::WalkR),
    256,
    milk_frog_palette()
);
voxel_model_boxed!(
    FROG_KING_LAUGH,
    roster::milk_frog_king_pose(FrogPose::BellyLaugh),
    256,
    milk_frog_palette()
);
voxel_model_boxed!(
    FROG_KING_LEAP,
    roster::milk_frog_king_pose(FrogPose::Leap),
    256,
    milk_frog_palette()
);

const fn frog_crown_part() -> Scratch {
    let mut g = blank();
    ring(&mut g, [CX, CY], [0, 0], [13, 12], 0, 1, BODY_LO);
    ring(&mut g, [CX, CY], [6, 6], [14, 13], 2, 4, GOLD);
    block(&mut g, [21, 23, 5], [23, 25, 6], GOLD);
    put(&mut g, 22, 24, 7, GOLD);
    block(&mut g, [26, 21, 5], [29, 23, 6], GOLD);
    block(&mut g, [27, 22, 7], [28, 23, 8], GOLD);
    block(&mut g, [32, 23, 5], [34, 25, 6], GOLD);
    put(&mut g, 33, 24, 7, GOLD);
    block(&mut g, [22, 31, 5], [24, 33, 6], GOLD);
    block(&mut g, [31, 31, 5], [33, 33, 6], GOLD);
    paint_front(&mut g, 27, 28, 2, 4, 1, GLOW);
    g
}

voxel_part!(
    FROG_CROWN,
    frog_crown_part(),
    256,
    milk_frog_palette(),
    PartPivot::Base
);

voxel_model!(
    FROG_MOB_WALK_L,
    memes::milk_frog_pose(-1),
    256,
    milk_frog_palette()
);
voxel_model!(
    FROG_MOB_WALK_R,
    memes::milk_frog_pose(1),
    256,
    milk_frog_palette()
);
voxel_model!(
    FROG_MOB_LAUGH,
    memes::milk_frog_pose(2),
    256,
    milk_frog_palette()
);

// ============================================================================
// Standard Boss 1: Butcher (clean body + detached Cleaver + Iron Hook)
// ============================================================================

fn butcher_body_grid() -> Box<[[[u8; 52]; 34]; 50]> {
    let full = foes::butcher_sculpt();
    let stripped = foes::butcher_sculpt_ex(false);
    resample_boxed::<56, 56, 32, 52, 34, 50>(&stripped, window(&full))
}

fn butcher_cleaver_part() -> Box<super::sculpt::BossScratch> {
    let mut g = boss_blank();
    // Wrapped grip & brass pommel (pivot sits at hilt z = 4..10)
    block(&mut g, [26, 26, 0], [29, 29, 2], GOLD);
    block(&mut g, [26, 26, 2], [29, 29, 10], TRIM);
    // Heavy towering razor cleaver blade (z = 10..34, front cutting edge at y = 20..22!)
    block(&mut g, [26, 21, 10], [29, 31, 34], STEEL);
    block(&mut g, [26, 20, 10], [29, 22, 34], EYE);
    block(&mut g, [26, 29, 10], [29, 31, 34], STEEL_LO);
    // Hanging hole & brass rivets + crimson edge accent
    carve(&mut g, [26, 27, 30], [29, 28, 31]);
    block(&mut g, [26, 26, 12], [29, 27, 13], GOLD);
    block(&mut g, [26, 20, 24], [29, 21, 29], EMBER);
    g
}

const fn butcher_hook_part() -> Scratch {
    let mut g = blank();
    // Wrist cuff at top (pivot z = 18) hanging down into a wicked curved iron hook!
    block(&mut g, [25, 25, 16], [30, 30, 19], BODY_LO);
    block(&mut g, [26, 26, 15], [29, 29, 16], GOLD);
    limb(&mut g, [CX, CY, 30], [CX, CY, 12], 3, STEEL);
    limb(&mut g, [CX, CY, 12], [CX + 10, CY - 4, 6], 3, STEEL);
    limb(&mut g, [CX + 10, CY - 4, 6], [CX + 14, CY - 6, 12], 2, EYE);
    put(&mut g, 35, 25, 6, EMBER);
    g
}

voxel_model_boxed!(
    BUTCHER_BODY,
    butcher_body_grid(),
    256,
    slots(foes::look(EnemyId::Butcher).palette())
);
voxel_part_boxed!(
    BUTCHER_CLEAVER,
    butcher_cleaver_part(),
    256,
    slots(foes::look(EnemyId::Butcher).palette()),
    PartPivot::Joint([CX, CY, 12])
);
voxel_part!(
    BUTCHER_HOOK,
    butcher_hook_part(),
    256,
    slots(foes::look(EnemyId::Butcher).palette()),
    PartPivot::Joint([CX, CY, 35])
);

// ============================================================================
// Standard Boss 2: Tyrant (clean body + detached Judgment Greatsword + Crown)
// ============================================================================

fn tyrant_body_grid() -> Box<[[[u8; 60]; 38]; 56]> {
    let full = foes::tyrant_sculpt();
    let stripped = foes::tyrant_sculpt_ex(false);
    resample_boxed::<56, 56, 32, 60, 38, 56>(&stripped, window(&full))
}

fn tyrant_sword_part() -> Box<super::sculpt::BossScratch> {
    let mut g = boss_blank();
    // Ornate golden pommel & crimson-wrapped hilt (joint at z = 6)
    blob(&mut g, [CX, CY, 3], [5, 5, 4], 2, GOLD);
    block(&mut g, [26, 26, 3], [29, 29, 11], TRIM);
    // Wide spiked golden judgment crossguard (z = 11..14)
    block(&mut g, [19, 25, 11], [36, 30, 13], GOLD);
    block(&mut g, [25, 25, 11], [30, 30, 14], EMBER);
    block(&mut g, [27, 25, 12], [28, 26, 13], GLOW);
    // Towering double-edged steel & crimson-rune greatsword blade (z = 14..42)
    block(&mut g, [24, 26, 14], [31, 29, 36], STEEL);
    block(&mut g, [26, 26, 14], [29, 29, 34], TRIM);
    block(&mut g, [27, 26, 15], [28, 29, 32], GLOW);
    block(&mut g, [24, 26, 15], [24, 29, 36], EYE);
    block(&mut g, [31, 26, 15], [31, 29, 36], EYE);
    block(&mut g, [25, 26, 37], [30, 29, 39], STEEL);
    block(&mut g, [26, 26, 40], [29, 29, 41], EYE);
    block(&mut g, [27, 26, 42], [28, 29, 43], EYE);
    g
}

const fn tyrant_crown_part() -> Scratch {
    let mut g = blank();
    ring(&mut g, [CX, CY], [11, 11], [17, 17], 0, 3, GOLD);
    block(&mut g, [20, 21, 4], [22, 23, 6], GOLD);
    block(&mut g, [27, 19, 4], [28, 21, 8], GOLD);
    block(&mut g, [33, 21, 4], [35, 23, 6], GOLD);
    block(&mut g, [20, 32, 4], [22, 34, 6], GOLD);
    block(&mut g, [33, 32, 4], [35, 34, 6], GOLD);
    paint_front(&mut g, 27, 28, 1, 3, 1, GLOW);
    paint_front(&mut g, 27, 28, 2, 2, 2, EYE);
    g
}

voxel_model_boxed!(
    TYRANT_BODY,
    tyrant_body_grid(),
    256,
    slots(foes::look(EnemyId::Tyrant).palette())
);
voxel_part_boxed!(
    TYRANT_SWORD,
    tyrant_sword_part(),
    256,
    slots(foes::look(EnemyId::Tyrant).palette()),
    PartPivot::Joint([CX, CY, 14])
);
voxel_part!(
    TYRANT_CROWN,
    tyrant_crown_part(),
    256,
    slots(foes::look(EnemyId::Tyrant).palette()),
    PartPivot::Base
);

// ============================================================================
// Standard Boss 3: TheDeadline (clean dial + live Clock Hands + Wings + Scythes)
// ============================================================================

voxel_model_boxed!(
    DEADLINE_BODY,
    roster::deadline_boss_tall(false),
    256,
    slots(DEADLINE_PAL)
);

const fn deadline_hand_long_part() -> Scratch {
    let mut g = blank();
    // Hub cap at z = 2, sweeping upward to z = 21 with a scythe-hook tip!
    blob(&mut g, [CX, CY, 4], [4, 3, 4], 2, EMBER);
    block(&mut g, [27, 27, 2], [28, 28, 19], INK);
    block(&mut g, [27, 26, 17], [34, 28, 19], STEEL);
    block(&mut g, [32, 26, 15], [35, 28, 17], EYE);
    g
}

const fn deadline_hand_short_part() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 4], [3, 3, 3], 2, GOLD);
    block(&mut g, [26, 27, 2], [29, 28, 13], INK);
    block(&mut g, [27, 26, 11], [28, 28, 14], EMBER);
    g
}

const fn deadline_wing_part(left: bool) -> Scratch {
    let mut g = blank();
    // Crisp calendar page (16w × 4d × 22h) with red header & ruled weekday lines!
    let (x0, x1) = if left { (12, 27) } else { (28, 43) };
    block(&mut g, [x0, 26, 2], [x1, 29, 23], EYE);
    block(&mut g, [x0, 25, 18], [x1, 29, 23], EMBER);
    block(&mut g, [x0 + 2, 25, 14], [x1 - 2, 26, 14], STEEL_LO);
    block(&mut g, [x0 + 2, 25, 10], [x1 - 2, 26, 10], STEEL_LO);
    block(&mut g, [x0 + 2, 25, 6], [x1 - 2, 26, 6], STEEL_LO);
    g
}

const fn deadline_scythe_part(left: bool) -> Scratch {
    let mut g = blank();
    // Shoulder joint at top (z = 26), sweeping downward into curved reaping blade!
    let dir = if left { -1 } else { 1 };
    limb(
        &mut g,
        [CX, CY, 52],
        [CX + dir * 10, CY - 8, 18],
        4,
        BODY_LO,
    );
    limb(
        &mut g,
        [CX + dir * 10, CY - 8, 18],
        [CX - dir * 8, CY - 14, 6],
        3,
        STEEL,
    );
    limb(
        &mut g,
        [CX + dir * 4, CY - 10, 12],
        [CX - dir * 10, CY - 16, 4],
        2,
        EYE,
    );
    g
}

voxel_part!(
    DEADLINE_HAND_LONG,
    deadline_hand_long_part(),
    256,
    slots(DEADLINE_PAL),
    PartPivot::Joint([CX, CY, 5])
);
voxel_part!(
    DEADLINE_HAND_SHORT,
    deadline_hand_short_part(),
    256,
    slots(DEADLINE_PAL),
    PartPivot::Joint([CX, CY, 5])
);
voxel_part!(
    DEADLINE_WING_L,
    deadline_wing_part(true),
    256,
    slots(DEADLINE_PAL),
    PartPivot::Joint([CX, CY, 26])
);
voxel_part!(
    DEADLINE_WING_R,
    deadline_wing_part(false),
    256,
    slots(DEADLINE_PAL),
    PartPivot::Joint([CX, CY, 26])
);
voxel_part!(
    DEADLINE_SCYTHE_L,
    deadline_scythe_part(true),
    256,
    slots(DEADLINE_PAL),
    PartPivot::Joint([CX, CY, 52])
);
voxel_part!(
    DEADLINE_SCYTHE_R,
    deadline_scythe_part(false),
    256,
    slots(DEADLINE_PAL),
    PartPivot::Joint([CX, CY, 52])
);

// ============================================================================
// Standard Boss 4: PieChartOverlord (clean core + spinning Pie Holo + Wings + Laser)
// ============================================================================

voxel_model_boxed!(
    PIE_BODY,
    roster::pie_overlord_tall(false),
    256,
    slots(PIE_PAL)
);

const fn pie_holo_part() -> Scratch {
    let mut g = blank();
    // Crisp 3-sector circular holographic pie disc (radius 10 cells, 3 layers thick)!
    let mut y = 18i32;
    while y <= 37 {
        let mut x = 18i32;
        while x <= 37 {
            let dx = 2 * x + 1 - CX;
            let dy = 2 * y + 1 - CY;
            let r2 = dx * dx + dy * dy;
            if r2 <= 20 * 20 {
                let col = if r2 <= 4 * 4 {
                    EYE
                } else if dy.abs() <= 1 || (dy < 0 && dx.abs() <= 1) {
                    INK
                } else if dy > 0 {
                    // South magenta layoff danger sector!
                    TRIM_HI
                } else if dx < 0 {
                    // North-west gold bonus sector!
                    GOLD
                } else {
                    // North-east cyan sector!
                    ACCENT
                };
                block(&mut g, [x, y, 0], [x, y, 2], col);
            }
            x += 1;
        }
        y += 1;
    }
    g
}

const fn pie_wing_part(left: bool) -> Scratch {
    let mut g = blank();
    let (x0, x1) = if left { (15, 27) } else { (28, 40) };
    let (c0, c1, c2) = if left {
        (GOLD, ACCENT, TRIM)
    } else {
        (ACCENT, TRIM, GOLD)
    };
    block(&mut g, [x0, 26, 18], [x1, 30, 22], c0);
    block(&mut g, [x0 + 1, 26, 10], [x1 - 1, 30, 14], c1);
    block(&mut g, [x0 - 1, 26, 2], [x1 - 2, 30, 6], c2);
    g
}

const fn pie_laser_part() -> Scratch {
    let mut g = blank();
    // Sleek steel presenter pointer scepter with blazing crimson emitter orb at top!
    block(&mut g, [27, 27, 0], [28, 28, 22], STEEL);
    block(&mut g, [26, 26, 6], [29, 29, 9], GOLD);
    blob(&mut g, [CX, CY, 48], [5, 5, 5], 2, EMBER);
    blob(&mut g, [CX, CY - 2, 50], [2, 2, 2], 2, EYE);
    g
}

voxel_part!(
    PIE_HOLO,
    pie_holo_part(),
    256,
    slots(PIE_PAL),
    PartPivot::Center
);
voxel_part!(
    PIE_WING_L,
    pie_wing_part(true),
    256,
    slots(PIE_PAL),
    PartPivot::Joint([CX, CY, 24])
);
voxel_part!(
    PIE_WING_R,
    pie_wing_part(false),
    256,
    slots(PIE_PAL),
    PartPivot::Joint([CX, CY, 24])
);
voxel_part!(
    PIE_LASER,
    pie_laser_part(),
    256,
    slots(PIE_PAL),
    PartPivot::Joint([CX, CY, 14])
);

// ============================================================================
// Standard Bosses 5 & 6: Golem & TheBurnout (clean torsos + heavy Fists + Smoke)
// ============================================================================

fn golem_body_grid() -> Box<[[[u8; 54]; 34]; 54]> {
    let full = foes::golem_sculpt();
    let stripped = foes::golem_sculpt_ex(false);
    resample_boxed::<56, 56, 32, 54, 34, 54>(&stripped, window(&full))
}

const fn golem_fist_part(left: bool) -> Scratch {
    let mut g = blank();
    let dir = if left { -1 } else { 1 };
    // Upper stone arm hanging from shoulder joint (z = 26) down to massive magma-veined fist!
    limb(&mut g, [CX, CY, 52], [CX + dir * 4, CY - 8, 16], 7, BODY_LO);
    blob(&mut g, [CX + dir * 4, CY - 10, 10], [10, 10, 10], 4, BODY);
    paint_front(&mut g, 24, 31, 3, 6, 1, EMBER);
    paint_front(&mut g, 26, 29, 4, 5, 2, GLOW);
    g
}

fn burnout_body_grid() -> Box<[[[u8; 54]; 34]; 54]> {
    let full = roster::burnout_boss_sculpt();
    let stripped = roster::burnout_boss_sculpt_ex(false);
    resample_boxed::<56, 56, 32, 54, 34, 54>(&stripped, window(&full))
}

const fn burnout_fist_part(left: bool) -> Scratch {
    let mut g = blank();
    let dir = if left { -1 } else { 1 };
    limb(&mut g, [CX, CY, 52], [CX + dir * 6, CY - 8, 14], 8, BODY_LO);
    blob(&mut g, [CX + dir * 6, CY - 10, 10], [10, 9, 9], 4, BODY_LO);
    paint_front(&mut g, 25, 30, 3, 7, 1, EMBER);
    g
}

const fn burnout_smoke_part() -> Scratch {
    let mut g = blank();
    // Asymmetric 3-puff swirling volcanic ash crown!
    blob(&mut g, [CX - 14, CY - 2, 4], [8, 7, 4], 2, STEEL_LO);
    blob(&mut g, [CX + 2, CY + 8, 7], [9, 8, 5], 2, STEEL);
    blob(&mut g, [CX + 14, CY - 4, 5], [7, 7, 4], 2, STEEL_LO);
    blob(&mut g, [CX - 4, CY - 10, 6], [6, 5, 3], 2, EMBER);
    g
}

voxel_model_boxed!(
    GOLEM_BODY,
    golem_body_grid(),
    256,
    slots(foes::look(EnemyId::Golem).palette())
);
voxel_part!(
    GOLEM_FIST_L,
    golem_fist_part(true),
    256,
    slots(foes::look(EnemyId::Golem).palette()),
    PartPivot::Joint([CX, CY, 52])
);
voxel_part!(
    GOLEM_FIST_R,
    golem_fist_part(false),
    256,
    slots(foes::look(EnemyId::Golem).palette()),
    PartPivot::Joint([CX, CY, 52])
);
voxel_model_boxed!(BURNOUT_BODY, burnout_body_grid(), 256, slots(BURNOUT_PAL));
voxel_part!(
    BURNOUT_FIST_L,
    burnout_fist_part(true),
    256,
    slots(BURNOUT_PAL),
    PartPivot::Joint([CX, CY, 52])
);
voxel_part!(
    BURNOUT_FIST_R,
    burnout_fist_part(false),
    256,
    slots(BURNOUT_PAL),
    PartPivot::Joint([CX, CY, 52])
);
voxel_part!(
    BURNOUT_SMOKE,
    burnout_smoke_part(),
    256,
    slots(BURNOUT_PAL),
    PartPivot::Base
);

// ============================================================================
// Standard Boss 7: ProdOutage (clean body + spinning Siren + orbiting Pagers)
// ============================================================================

fn outage_body_grid() -> Box<[[[u8; 54]; 34]; 56]> {
    let full = roster::prod_outage_sculpt();
    let stripped = roster::prod_outage_sculpt_ex(false);
    resample_boxed::<56, 56, 32, 54, 34, 56>(&stripped, window(&full))
}

const fn outage_siren_part() -> Scratch {
    let mut g = blank();
    // Red spinning siren beacon dome with bright white-gold reflector slit on front face
    // so live 360° beacon rotation reads immediately from EVERY angle!
    blob(&mut g, [CX, CY, 7], [15, 14, 9], 2, EMBER);
    cone(&mut g, [CX, CY], [10, 10], [14, 13], 6, 12, EMBER);
    block(&mut g, [25, 20, 3], [30, 23, 10], EYE);
    block(&mut g, [26, 20, 4], [29, 22, 9], GLOW);
    // Dark rear reflector backplate for maximum spinning contrast!
    block(&mut g, [25, 33, 3], [30, 35, 10], INK);
    g
}

const fn outage_pager_part() -> Scratch {
    let mut g = blank();
    block(&mut g, [24, 25, 0], [31, 30, 8], STEEL);
    block(&mut g, [25, 24, 3], [30, 25, 7], INK);
    block(&mut g, [26, 24, 4], [29, 25, 6], EMBER);
    put(&mut g, 29, 24, 7, GLOW);
    g
}

voxel_model_boxed!(OUTAGE_BODY, outage_body_grid(), 256, slots(OUTAGE_PAL));
voxel_part!(
    OUTAGE_SIREN,
    outage_siren_part(),
    256,
    slots(OUTAGE_PAL),
    PartPivot::Base
);
voxel_part!(
    OUTAGE_PAGER,
    outage_pager_part(),
    256,
    slots(OUTAGE_PAL),
    PartPivot::Center
);

// ============================================================================
// Standard Boss 8: ScopeCreep (clean trunk + 3 bobbing Sticky-Note Hydra Heads)
// ============================================================================

fn scope_body_grid() -> Box<[[[u8; 54]; 34]; 52]> {
    let full = roster::scope_creep_sculpt();
    let stripped = roster::scope_creep_sculpt_ex(false);
    resample_boxed::<56, 56, 32, 54, 34, 52>(&stripped, window(&full))
}

const fn scope_head_part(col: u8) -> Scratch {
    let mut g = blank();
    // Expressive sticky-note hydra head with folded top corner & glaring eyes!
    block(&mut g, [22, 26, 0], [33, 29, 12], col);
    block(&mut g, [31, 25, 10], [33, 28, 12], EYE);
    paint_front(&mut g, 24, 26, 6, 8, 1, INK);
    paint_front(&mut g, 29, 31, 6, 8, 1, INK);
    paint_front(&mut g, 25, 25, 7, 7, 2, EYE);
    paint_front(&mut g, 30, 30, 7, 7, 2, EYE);
    paint_front(&mut g, 25, 30, 2, 3, 1, EMBER);
    g
}

voxel_model_boxed!(SCOPE_BODY, scope_body_grid(), 256, slots(SCOPE_PAL));
voxel_part!(
    SCOPE_HEAD_GOLD,
    scope_head_part(ACCENT),
    256,
    slots(SCOPE_PAL),
    PartPivot::Base
);
voxel_part!(
    SCOPE_HEAD_CYAN,
    scope_head_part(BODY_HI),
    256,
    slots(SCOPE_PAL),
    PartPivot::Base
);
voxel_part!(
    SCOPE_HEAD_EMBER,
    scope_head_part(ACCENT_HI),
    256,
    slots(SCOPE_PAL),
    PartPivot::Base
);

// ============================================================================
// Standard Bosses 9 & 10: Brood (2-frame Tripod Scuttle) & MergeHell (Crest)
// ============================================================================

fn brood_walk_grid(phase: i32) -> Box<[[[u8; 56]; 40]; 38]> {
    let full = foes::brood_sculpt();
    let posed = foes::brood_sculpt_ex(phase);
    resample_boxed::<56, 56, 32, 56, 40, 38>(&posed, window(&full))
}

const fn merge_crest_part() -> Scratch {
    let mut g = blank();
    // Floating golden-and-amber git conflict `<<<< / >>>>` energy chevron halo!
    block(&mut g, [19, 27, 4], [25, 28, 6], ACCENT);
    block(&mut g, [21, 27, 7], [25, 28, 9], GLOW);
    block(&mut g, [30, 27, 4], [36, 28, 6], EMBER);
    block(&mut g, [30, 27, 7], [34, 28, 9], GOLD);
    block(&mut g, [26, 27, 10], [29, 28, 12], EYE);
    g
}

voxel_model_boxed!(
    BROOD_WALK_A,
    brood_walk_grid(1),
    256,
    slots(foes::look(EnemyId::Brood).palette())
);
voxel_model_boxed!(
    BROOD_WALK_B,
    brood_walk_grid(-1),
    256,
    slots(foes::look(EnemyId::Brood).palette())
);
voxel_part!(
    MERGE_CREST,
    merge_crest_part(),
    256,
    slots(MERGE_PAL),
    PartPivot::Center
);

// ============================================================================
// Endgame Special Boss 1: DebtCollector (body + Audit Scythe + Ledger + Halo)
// ============================================================================

fn debt_body_grid() -> Box<[[[u8; 46]; 32]; 54]> {
    let full = special_bosses::debt_collector();
    let stripped = special_bosses::debt_collector_ex(false);
    resample_boxed::<56, 56, 32, 46, 32, 54>(&stripped, window(&full))
}

fn debt_scythe_part() -> Box<super::sculpt::BossScratch> {
    let mut g = boss_blank();
    // Towering steel shaft (z = 0..42, hand grip pivot at z = 20)
    block(&mut g, [27, 27, 0], [29, 29, 41], STEEL);
    block(&mut g, [26, 26, 18], [30, 30, 22], GOLD);
    // Sweeping glowing crimson-gold auditor scythe blade crowning z = 35..43!
    block(&mut g, [18, 24, 38], [32, 29, 41], TRIM_HI);
    block(&mut g, [14, 23, 35], [25, 28, 38], EMBER);
    block(&mut g, [12, 23, 33], [19, 26, 36], GLOW);
    block(&mut g, [27, 26, 41], [31, 29, 43], GOLD);
    g
}

const fn debt_ledger_part() -> Scratch {
    let mut g = blank();
    block(&mut g, [24, 24, 0], [31, 31, 13], GOLD);
    block(&mut g, [25, 23, 3], [30, 24, 10], EMBER);
    block(&mut g, [27, 23, 5], [28, 24, 8], GLOW);
    g
}

const fn debt_halo_part() -> Scratch {
    let mut g = blank();
    ring(&mut g, [CX, CY], [11, 11], [15, 15], 0, 2, GOLD);
    ring(&mut g, [CX, CY], [12, 12], [14, 14], 2, 3, EMBER);
    // Cardinal seal notches so halo spin is unmistakable!
    block(&mut g, [27, 19, 1], [28, 21, 4], GLOW);
    block(&mut g, [27, 34, 1], [28, 36, 4], GLOW);
    g
}

voxel_model_boxed!(DEBT_BODY, debt_body_grid(), 256, slots(DEBT_PAL));
voxel_part_boxed!(
    DEBT_SCYTHE,
    debt_scythe_part(),
    256,
    slots(DEBT_PAL),
    PartPivot::Joint([CX, CY, 40])
);
voxel_part!(
    DEBT_LEDGER,
    debt_ledger_part(),
    256,
    slots(DEBT_PAL),
    PartPivot::Center
);
voxel_part!(
    DEBT_HALO,
    debt_halo_part(),
    256,
    slots(DEBT_PAL),
    PartPivot::Center
);

// ============================================================================
// Endgame Special Boss 2: NasdaqBehemoth (body + pulsing Bull & Bear Candles)
// ============================================================================

fn nasdaq_body_grid() -> Box<[[[u8; 52]; 42]; 50]> {
    let full = special_bosses::nasdaq_behemoth();
    let stripped = special_bosses::nasdaq_behemoth_ex(false);
    resample_boxed::<56, 56, 32, 52, 42, 50>(&stripped, window(&full))
}

const fn nasdaq_candle_part(bull: bool) -> Scratch {
    let mut g = blank();
    if bull {
        block(&mut g, [25, 25, 0], [30, 30, 15], ACCENT_HI);
        block(&mut g, [26, 26, 2], [29, 29, 14], GLOW);
        block(&mut g, [27, 27, 15], [28, 28, 19], EYE);
    } else {
        block(&mut g, [25, 25, 0], [30, 30, 14], EMBER);
        block(&mut g, [26, 26, 2], [29, 29, 13], TRIM_HI);
        block(&mut g, [27, 27, 14], [28, 28, 18], GOLD);
    }
    g
}

voxel_model_boxed!(NASDAQ_BODY, nasdaq_body_grid(), 256, slots(NASDAQ_PAL));
voxel_part!(
    NASDAQ_BULL_CANDLE,
    nasdaq_candle_part(true),
    256,
    slots(NASDAQ_PAL),
    PartPivot::Base
);
voxel_part!(
    NASDAQ_BEAR_CANDLE,
    nasdaq_candle_part(false),
    256,
    slots(NASDAQ_PAL),
    PartPivot::Base
);

// ============================================================================
// Endgame Special Boss 3: Undefined404 (core + orbiting Shards + Crown Ring)
// ============================================================================

fn void404_body_grid() -> Box<[[[u8; 46]; 46]; 54]> {
    let full = special_bosses::undefined_404();
    let stripped = special_bosses::undefined_404_ex(false);
    resample_boxed::<56, 56, 32, 46, 46, 54>(&stripped, window(&full))
}

const fn void404_shard_part(cyan: bool) -> Scratch {
    let mut g = blank();
    let (outer, inner) = if cyan {
        (ACCENT_HI, GLOW)
    } else {
        (TRIM_HI, GOLD)
    };
    block(&mut g, [25, 25, 0], [30, 30, 11], outer);
    block(&mut g, [26, 26, 2], [29, 29, 9], inner);
    block(&mut g, [27, 27, 11], [28, 28, 13], EYE);
    g
}

const fn void404_crown_part() -> Scratch {
    let mut g = blank();
    ring(&mut g, [CX, CY], [11, 11], [15, 15], 0, 2, ACCENT_HI);
    carve(&mut g, [25, 18, 0], [30, 23, 2]);
    carve(&mut g, [25, 32, 0], [30, 37, 2]);
    block(&mut g, [19, 27, 1], [21, 28, 3], TRIM_HI);
    block(&mut g, [34, 27, 1], [36, 28, 3], GLOW);
    g
}

voxel_model_boxed!(VOID404_BODY, void404_body_grid(), 256, slots(VOID404_PAL));
voxel_part!(
    VOID404_SHARD_CYAN,
    void404_shard_part(true),
    256,
    slots(VOID404_PAL),
    PartPivot::Center
);
voxel_part!(
    VOID404_SHARD_MAGENTA,
    void404_shard_part(false),
    256,
    slots(VOID404_PAL),
    PartPivot::Center
);
voxel_part!(
    VOID404_CROWN,
    void404_crown_part(),
    256,
    slots(VOID404_PAL),
    PartPivot::Center
);

// ============================================================================
// Endgame Special Boss 4: LegacyMonolith (body + twin spinning Tape Reels)
// ============================================================================

fn monolith_body_grid() -> Box<[[[u8; 44]; 40]; 58]> {
    let full = special_bosses::legacy_monolith();
    let stripped = special_bosses::legacy_monolith_ex(false);
    resample_boxed::<56, 56, 32, 44, 40, 58>(&stripped, window(&full))
}

const fn monolith_reel_part() -> Scratch {
    let mut g = blank();
    // Classic mainframe tape reel disc with crisp copper hub, glowing spindle & 3
    // asymmetric spokes carved through the flange so live rotation pops immediately!
    cyl(&mut g, 2, [CX, CY], 13, 0, 5, BODY_HI);
    carve(&mut g, [23, 21, 1], [26, 24, 5]);
    carve(&mut g, [30, 28, 1], [33, 31, 5]);
    carve(&mut g, [24, 30, 1], [27, 33, 5]);
    // Bright gold indicator stripe on one flange spoke for crisp rotational readability
    block(&mut g, [27, 21, 4], [28, 25, 5], GOLD);
    cyl(&mut g, 2, [CX, CY], 6, 1, 6, TRIM_HI);
    cyl(&mut g, 2, [CX, CY], 3, 2, 7, GLOW);
    g
}

voxel_model_boxed!(
    MONOLITH_BODY,
    monolith_body_grid(),
    256,
    slots(MONOLITH_PAL)
);
voxel_part!(
    MONOLITH_REEL,
    monolith_reel_part(),
    256,
    slots(MONOLITH_PAL),
    PartPivot::Center
);

// ============================================================================
// Signature Mob: Capybara (clean body + bouncing Tangerine!)
// ============================================================================

const fn capy_tangerine_part() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 4], [6, 6, 4], 2, EMBER);
    blob(&mut g, [CX - 2, CY - 1, 6], [2, 2, 2], 2, GOLD);
    put(&mut g, 28, 27, 8, INK);
    blob(&mut g, [CX + 4, CY, 8], [3, 2, 1], 2, GLOW);
    g
}

voxel_model!(CAPY_BODY, memes::capybara_ex(false), 256, slots(CAPY_PAL));
voxel_part!(
    CAPY_TANGERINE,
    capy_tangerine_part(),
    256,
    slots(CAPY_PAL),
    PartPivot::Base
);

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::types::Fixed;

    #[test]
    fn every_rig_model_bakes_cleanly_within_stage_limits() {
        for id in RigModelId::ALL {
            let m = rig_model(id);
            let [w, d, h] = m.stack.extent();
            assert!(
                w > 0 && d > 0 && h > 0 && w <= 64 && d <= 64 && h <= 64,
                "{id:?} extent {w}x{d}x{h}"
            );
            assert_eq!(m.layers, h, "{id:?} layers");
            assert!(m.stack.spacing_q8() > 0, "{id:?} spacing");
            let level = m.stack.levels()[0];
            let samples: usize = (0..level.layer_count())
                .map(|z| level.layer(z).map_or(0, <[_]>::len))
                .sum();
            assert!(samples > 0, "{id:?} has no voxels");
            assert!(m.radius > Fixed::ZERO, "{id:?} radius");
            let pal = m.stack.palette();
            assert!(!pal.is_empty() && pal.len() <= 64, "{id:?} palette");
            assert_eq!(m.light.len(), pal.len(), "{id:?} light bank");
            assert_eq!(m.dark.len(), pal.len(), "{id:?} dark bank");
        }
    }
}
