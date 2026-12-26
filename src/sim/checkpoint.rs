//! Durable state for one live run. This schema is separate from the profile
//! codec. Integers are little-endian, IDs are checked, indices have the same
//! width on desktop and wasm, and every allocation has a domain-specific cap.
//! Bump VERSION for incompatible field, tag, array length or content ID changes.
use super::architecture::{CLASSIC_COLS, CLASSIC_ROWS};
use super::feats::{RunFeats, Scores, WaveTrack};
use super::route_fork::{BountyPrize, RouteProgress};
use super::*;
use crate::data::{ActiveArtifactId, EnemyId, HotfixMacroId, MiddlewareId};

const MAGIC: &[u8; 4] = b"P0NR";
// v4 adds InterestChain, AuditStamp and the collector-exclusive item ID.
// Their wire tags were appended, so old checkpoints keep the same layout.
// v5 appends achievement counters and the run's peak debt.
// v6 appends the other faces of the Architect's rotating pedestals.
// v7 adds the Intercept tag, clearance box price and pending spawn draw.
// v8 appends stances and link counters.
// v9 appends the current room decision and microphone handovers.
// v10 appends the last three actual HP losses. A drill itself is never saved.
// v11 appends the owner of the active sweep. v12 adds interior terrain,
// flight gear IDs and the remaining time and charge of the current crossing.
// v13 keeps the entrance pulse and secret hint apart from visited rooms.
// v14 appends pendulum laser state, ScopeCreep gold-note respawn timer,
// and chained boss rush combo counters.
// v15 expands TransformTag to 8 sets and appends Tri-Phase Alchemist,
// Void Kernel, and 996 Overdrive runtime counters.
// v16 expands MAX_PROPS from 128 to 256, appends 4 office furniture PropKinds,
// and appends extended prop slots + explicit prop facing bytes.
// v17 expands MAX_PROPS from 256 to 512 for full clustered office floors and
// appends FloorZone carpet/mosaic/cold-aisle rectangles.
// v18 adds 3 meme Bosses (KunIdol, MilkFrogKing, PieChartOverlord), 3 SkyKinds,
// 3 BossNodeKinds, and appends 4 BossArenaState runtime cycle fields.
// v19 expands MAX_FLOOR_ZONES from 32 to 64 for 13-14 room Tower floors.
// v20 appends WorldPropsState::scavenge budget counters and prop_ambush flags on Enemy & Hazard.
// v21 appends BossPieState, BossSpotlight, approval_block_flash, kun_rebound_flash/origin,
// ProjStyle::Cleaver & ProjStyle::Sword, Batch 2 BossArenaState fields (frog_inhale_timer/total,
// scope_peel_flash, brood_backlash_flash/origin, cool_quench_flash, cryo_shatter_flash/origin),
// and Batch 3 BossArenaState fields (pillar_shatter_warn, merge_mirror_flash/pos, lights_on_flash,
// rack_repaired_flash/origin, planted_swords, pay_raise_blast_flash/origin),
// and Batch 4 BossArenaState fields (chain_break_flash/origin, market_flip_flash,
// glitch_morph_flash, void_rifts, void_rift_tick_cd, sql_grid, shard_break_flash/origin).
// v22 appends custom_seed, SlotDamageLedger, BlackHole::origin_slot, and Enemy::burn_slot,
// and accepts NO_RING_SLOT (0xFF) for non-weapon projectiles/black-holes/burns/last_hit_slot.
// v23 adds PropKind 24/25/26 (Tower facilities) and appends InternAlly (39B).
// v24 appends exact 17B tail: kpi_protocol (1B), WorkOrderState (14B),
// endless_floors_cleared (1B), and endless_continued (1B).
const VERSION: u16 = 24;
const V17_MAX_FLOOR_ZONES: usize = 32;
const MAX_SAVED_ITEMS: usize = 8192;
pub(crate) const MAX_BYTES: usize = 192 * 1024;

trait Wire: Sized {
    fn put(&self, out: &mut Vec<u8>);
    fn get(input: &mut &[u8]) -> Option<Self>;
}

macro_rules! integers {
    ($($ty:ty),*) => {$(
        impl Wire for $ty {
            fn put(&self, out: &mut Vec<u8>) { out.extend_from_slice(&self.to_le_bytes()); }
            fn get(input: &mut &[u8]) -> Option<Self> {
                Some(Self::from_le_bytes(input.split_off(..size_of::<Self>())?.try_into().ok()?))
            }
        }
    )*};
}
integers!(u8, u16, u32, u64, i16, i32, i64);

impl Wire for usize {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u32).put(out);
    }
    fn get(input: &mut &[u8]) -> Option<Self> {
        Some(u32::get(input)? as usize)
    }
}

impl Wire for bool {
    fn put(&self, out: &mut Vec<u8>) {
        u8::from(*self).put(out);
    }
    fn get(input: &mut &[u8]) -> Option<Self> {
        match u8::get(input)? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

impl Wire for Fixed {
    fn put(&self, out: &mut Vec<u8>) {
        self.to_bits().put(out);
    }
    fn get(input: &mut &[u8]) -> Option<Self> {
        Some(Self::from_bits(i32::get(input)?))
    }
}

impl Wire for Fixed64 {
    fn put(&self, out: &mut Vec<u8>) {
        self.to_bits().put(out);
    }
    fn get(input: &mut &[u8]) -> Option<Self> {
        Some(Self::from_bits(i64::get(input)?))
    }
}

impl<T: Wire> Wire for Option<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.is_some().put(out);
        if let Some(value) = self {
            value.put(out);
        }
    }
    fn get(input: &mut &[u8]) -> Option<Self> {
        Some(if bool::get(input)? {
            Some(T::get(input)?)
        } else {
            None
        })
    }
}

impl<T: Wire, const N: usize> Wire for [T; N] {
    fn put(&self, out: &mut Vec<u8>) {
        for v in self {
            v.put(out);
        }
    }
    fn get(input: &mut &[u8]) -> Option<Self> {
        let values: Vec<T> = (0..N).map(|_| T::get(input)).collect::<Option<_>>()?;
        values.try_into().ok()
    }
}

impl Wire for (Fixed, Fixed) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
    }
    fn get(input: &mut &[u8]) -> Option<Self> {
        Some((Fixed::get(input)?, Fixed::get(input)?))
    }
}
impl Wire for (Fixed, Fixed, Fixed) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
        self.2.put(out);
    }
    fn get(input: &mut &[u8]) -> Option<Self> {
        Some((Fixed::get(input)?, Fixed::get(input)?, Fixed::get(input)?))
    }
}

// Preserve the simulation's warm pool capacities, including for empty rooms.
macro_rules! pool {
    ($ty:ty, $max:expr, $capacity:expr) => {
        impl Wire for Vec<$ty> {
            fn put(&self, out: &mut Vec<u8>) {
                self.len().put(out);
                for entry in self {
                    entry.put(out);
                }
            }
            fn get(input: &mut &[u8]) -> Option<Self> {
                let n = usize::get(input)?;
                if n > $max {
                    return None;
                }
                let mut entries = Vec::with_capacity(n.max($capacity));
                for _ in 0..n {
                    entries.push(<$ty>::get(input)?);
                }
                Some(entries)
            }
        }
    };
}
pool!(WeaponInst, MAX_WEAPONS, MAX_WEAPONS);
pool!(ItemInst, MAX_SAVED_ITEMS, 8);
pool!(Enemy, MAX_ENEMIES, MAX_ENEMIES);
pool!(Projectile, MAX_PROJECTILES, MAX_PROJECTILES);
pool!(Hazard, MAX_HAZARDS, MAX_HAZARDS);
pool!(Pickup, MAX_PICKUPS, MAX_PICKUPS);
pool!(Offer, 4, 4);
pool!(UpgradeChoice, 4, 4);

impl Wire for Rng {
    fn put(&self, out: &mut Vec<u8>) {
        self.state.put(out);
    }
    fn get(input: &mut &[u8]) -> Option<Self> {
        let state = u64::get(input)?;
        (state != 0).then_some(Rng::new(state))
    }
}

impl Wire for AstFlags {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
    }
    fn get(input: &mut &[u8]) -> Option<Self> {
        Some(Self(u32::get(input)?))
    }
}

impl Wire for MetaState {
    fn put(&self, out: &mut Vec<u8>) {
        let bytes = self.encode();
        bytes.len().put(out);
        out.extend_from_slice(&bytes);
    }
    fn get(input: &mut &[u8]) -> Option<Self> {
        let len = usize::get(input)?;
        MetaState::decode(input.split_off(..len)?)
    }
}

macro_rules! ids {
    ($($ty:ty),*) => {$(
        impl Wire for $ty {
            fn put(&self, out: &mut Vec<u8>) { (*self as u16).put(out); }
            fn get(input: &mut &[u8]) -> Option<Self> {
                Self::ALL.get(usize::from(u16::get(input)?)).copied()
            }
        }
    )*};
}
ids!(
    CharacterId,
    WeaponId,
    ItemId,
    EnemyId,
    Stat,
    MiddlewareId,
    ActiveArtifactId,
    HotfixMacroId,
    RouteForkKind
);

macro_rules! tags {
    ($ty:ident { $($variant:ident $( ( $($field:ident),+ ) )? = $tag:literal),+ $(,)? }) => {
        impl Wire for $ty {
            fn put(&self, out: &mut Vec<u8>) {
                match self {
                    $( Self::$variant $( ($($field),+) )? => {
                        out.push($tag);
                        $( $($field.put(out);)+ )?
                    }, )+
                }
            }
            fn get(input: &mut &[u8]) -> Option<Self> {
                match u8::get(input)? {
                    $( $tag => Some(Self::$variant $( ($(tags!(@read input $field)),+) )?), )+
                    _ => None
                }
            }
        }
    };
    (@read $input:ident $field:ident) => { Wire::get($input)? };
}

// Construct each record exhaustively. New gameplay fields force a decision
// about persistence at compile time. Only explicitly transient fields reset.
macro_rules! record {
    ($ty:ident { $($field:ident),+ $(,)? } $(reset { $($name:ident: $value:expr),+ $(,)? })?) => {
        impl Wire for $ty {
            fn put(&self, out: &mut Vec<u8>) { $( self.$field.put(out); )+ }
            fn get(input: &mut &[u8]) -> Option<Self> {
                Some(Self { $($field: Wire::get(input)?,)+ $($($name:$value,)+)? })
            }
        }
    };
}

tags!(AiState {
    Spawning = 0,
    Chase = 1,
    Windup = 2,
    Dash = 3,
    Recover = 4,
    Shoot = 5,
    Burrowed = 6,
    Emerge = 7,
    Flee = 8,
    Idle = 9,
    Laugh = 10,
    Blink = 11,
});

tags!(AimMode {
    Auto = 0,
    Manual = 1,
});

tags!(BossNodeKind {
    None = 0,
    ApprovalZone = 1,
    AlarmNode = 2,
    SupportPillar = 3,
    StickyNote = 4,
    GoldStickyNote = 5,
    BugEgg = 6,
    CoolZone = 7,
    CryoCooler = 8,
    StonePillar = 9,
    ServerRack = 10,
    PayRaisePack = 11,
    BillDrone = 12,
    DbShard = 13,
    GoldenBall = 14,
    FrogTotem = 15,
    PieSlice = 16,
});

tags!(BossRole {
    Standard = 0,
    DebtCollector = 1,
    MergeIncoming = 2,
    NasdaqBehemoth = 3,
    Undefined404 = 4,
    LegacyMonolith = 5,
    Phantom = 6,
});

tags!(FieldEvent { Row(lo,hi)=0, Column(lo,hi)=1, Echo=2, Relay(hold)=3, Carrier(uid)=4, });
tags!(HazardKind {
    Spawn(id, elite) = 0,
    Explosion = 1,
    Slam = 2,
    Spore = 3,
    BossRing = 4,
    Laugh = 5,
    Intercept(uid) = 6,
    Field(event)=7,
});

tags!(OfferKind {
    Weapon(id, tier) = 0,
    Item(id, tier) = 1,
    Middleware(id, tier) = 2,
    ActiveArtifact(id) = 3,
});

tags!(Phase {
    Arena = 0,
    LevelUp = 1,
    Shop = 2,
    Victory = 3,
    Defeat = 4,
});

tags!(PickupKind {
    Material = 0,
    Health = 1,
    Crate = 2,
});

tags!(ProjStyle {
    Bullet = 0,
    Pellet = 1,
    Arrow = 2,
    Bolt = 3,
    Orb = 4,
    Fireball = 5,
    IceShard = 6,
    Spark = 7,
    Grenade = 8,
    Spore = 9,
    Venom = 10,
    BossOrb = 11,
    Keycap = 12,
    Copy = 13,
    Bsod = 14,
    TuiRing = 15,
    PoDing = 16,
    Regex = 17,
    Merge = 18,
    CtrlF = 19,
    Rice = 20,
    Kunai = 21,
    Scale = 22,
    Star = 23,
    Heart = 24,
    Butterfly = 25,
    Ofuda = 26,
    Magatama = 27,
    Needle = 28,
    Ring = 29,
    BigOrb = 30,
    Laser = 31,
    CurveLaser = 32,
    OomSupernova = 33,
    MiniCat = 34,
    ReflectedBolt = 35,
    InterestChain = 36,
    Basketball = 37,
    Cleaver = 38,
    Sword = 39,
});

tags!(PropKind {
    CubicleDesk = 0,
    LootServerBlue = 1,
    ExplosiveBattery = 2,
    CoffeeMachine = 3,
    OilDrum = 4,
    CryoTank = 5,
    StonePillar = 6,
    VendingShredder = 7,
    Shopkeeper = 8,
    GlitchRift = 9,
    ElevatorPortal = 10,
    TaintedCloset = 11,
    Planter=12,
    TaskChair=13,
    Whiteboard=14,
    Archive=15,
    TeaCart=16,
    CableReel=17,
    Couch = 18,
    Bollard = 19,
    CubiclePartition = 20,
    ConferenceTable = 21,
    ReceptionDesk = 22,
    WaterDispenser = 23,
    PerformanceRoulette = 24,
    RefactorTerminal = 25,
    InternDesk = 26,
});

tags!(RoomKind {
    Atrium = 0,
    CombatPantry = 1,
    CombatCubicles = 2,
    CombatMeeting = 3,
    Vault = 4,
    Secret = 5,
    BossHall = 6,
    EliteTrial = 7,
    ServerRack = 8,
    BreakLounge = 9,
});

tags!(RunMode {
    Classic = 0,
    Tower = 1,
    BossRush = 2,
});

tags!(SignalKind {
    None = 0,
    Crit = 1,
    Wet = 2,
    Ignite = 3,
    Freeze = 4,
    Kill = 5,
});

tags!(SkyKind {
    Cleaver = 0,
    Egg = 1,
    Boulder = 2,
    Sword = 3,
    Calendar = 4,
    StickyNote = 5,
    Ember = 6,
    CodeBlock = 7,
    Pager = 8,
    AuditStamp = 9,
    Basketball = 10,
    FrogCrown = 11,
    PieSlice = 12,
});

tags!(SurfaceKind {
    Coffee = 0,
    Oil = 1,
    Cryo = 2,
    BurningOil = 3,
    SteamMist = 4,
    IcedAmericano = 5,
});

tags!(UpgradeKind {
    Stat(id) = 0,
    Weapon(id, tier) = 1,
    Middleware(id, tier) = 2,
});

record!(ActiveState {
    aim_mode,
    manual_aim_x,
    manual_aim_y,
    artifact,
    charge,
    max_charge,
    charge_kills,
    macro_slot,
    decoy,
    rollback_shield_timer,
    root_mode_timer,
    cherry_ghost,
    turrets,
    revert_ring,
    revert_idx,
    revert_accum,
    hitstop_timer,
    void_absorbed_mask,
});
record!(SlotDamageLedger {
    slot_total,
    slot_encounter,
    other_total,
    other_encounter,
    encounter_time,
});
record!(BlackHole {
    active,
    x,
    y,
    radius,
    life,
    damage,
    absorbed,
} reset {
    origin_slot: NO_RING_SLOT,
});
record!(BossArenaState {
    nodes,
    laser,
    board,
    gimmick_timer,
    blackout,
    heat_pct,
    armor_shred,
    locked_ring_slot,
    locked_slot_timer,
    merge_rebase_timer,
    merge_split_done,
    collector_countdown,
    defeated_mask,
    pending_clear_bullets,
    undefined_shift_idx,
    player_in_cool_zone,
    coupling_tick_cd,
    weakpoint_cd,
} reset {
    laser_uid: None,
    gold_note_cd: Fixed::ZERO,
    nasdaq_bull: true,
    tether_cd: Fixed::ZERO,
    pie_angle: Fixed::ZERO,
    step_tick_cd: Fixed::ZERO,
    pie: BossPieState::default(),
    spotlight: BossSpotlight::default(),
    approval_block_flash: Fixed::ZERO,
    kun_rebound_flash: Fixed::ZERO,
    kun_rebound_origin: (Fixed::ZERO, Fixed::ZERO),
    frog_inhale_timer: Fixed::ZERO,
    frog_inhale_total: Fixed::ZERO,
    scope_peel_flash: Fixed::ZERO,
    brood_backlash_flash: Fixed::ZERO,
    brood_backlash_origin: (Fixed::ZERO, Fixed::ZERO),
    cool_quench_flash: Fixed::ZERO,
    cryo_shatter_flash: Fixed::ZERO,
    cryo_shatter_origin: (Fixed::ZERO, Fixed::ZERO),
    pillar_shatter_warn: Fixed::ZERO,
    merge_mirror_flash: Fixed::ZERO,
    merge_mirror_pos: (Fixed::ZERO, Fixed::ZERO),
    lights_on_flash: Fixed::ZERO,
    rack_repaired_flash: Fixed::ZERO,
    rack_repaired_origin: (Fixed::ZERO, Fixed::ZERO),
    planted_swords: [PlantedSword::default(); MAX_PLANTED_SWORDS],
    pay_raise_blast_flash: Fixed::ZERO,
    pay_raise_blast_origin: (Fixed::ZERO, Fixed::ZERO),
    chain_break_flash: Fixed::ZERO,
    chain_break_origin: (Fixed::ZERO, Fixed::ZERO),
    market_flip_flash: Fixed::ZERO,
    glitch_morph_flash: Fixed::ZERO,
    void_rifts: [VoidRift::default(); MAX_VOID_RIFTS],
    void_rift_tick_cd: Fixed::ZERO,
    sql_grid: SqlGridLock::default(),
    shard_break_flash: Fixed::ZERO,
    shard_break_origin: (Fixed::ZERO, Fixed::ZERO),
});
record!(VoidRift {
    active,
    x,
    y,
    radius,
    warn_timer,
    life,
});
record!(SqlGridLock {
    active,
    horizontal,
    lanes,
    lane_count,
    half_width,
    warn_timer,
    warn_total,
    fire_flash,
});
record!(PlantedSword {
    active,
    x,
    y,
    timer,
    total,
});
record!(BossPieState {
    active,
    radius,
    safe_span_deg,
    gold_span_deg,
    active_wedge,
    charge_timer,
    charge_total,
    detonate_flash,
    detonate_wedge,
    coin_drip_cd,
    gold_buff_active,
    cycle_count,
    cycle_cd,
    slice_rebound_flash,
    slice_rebound_origin,
});
record!(BossSpotlight {
    active,
    x,
    y,
    radius,
    twin_active,
    twin_x,
    twin_y,
    phase,
});
record!(BossCheckerboard {
    active,
    parity,
    warn_timer,
    fire_flash,
});
record!(BossLaser {
    active,
    origin_x,
    origin_y,
    angle,
    angular_vel,
    charge_timer,
    active_timer,
    length,
    width,
    tick_cd,
} reset {
    oscillate: false,
    half_time: Fixed::ZERO,
});
record!(BossNode {
    active,
    kind,
    x,
    y,
    radius,
    hp,
    max_hp,
    timer,
    aux,
});
record!(CherryGhost {
    active,
    weapon,
    tier,
    timer,
    cooldown,
});
record!(CompiledSlot {
    flags,
    dmg_mult,
    cd_mult,
    extra_pellets,
    recurse_depth,
    bounce_left,
    life_mult,
    signal_out,
    linked_next,
    event_loop_crit,
    event_loop_kill_back,
    bounty_debt_crit,
    shock_affinity,
    thermal_affinity,
});
record!(DashState {
    cooldown,
    cooldown_max,
    timer,
    just_window,
    just_triggered,
    dir_x,
    dir_y,
    afterimages,
});
record!(DecoyState {
    active,
    x,
    y,
    timer,
});
record!(Enemy {
    uid,
    kind,
    x,
    y,
    vx,
    vy,
    hp,
    max_hp,
    radius,
    facing,
    elite,
    state,
    state_time,
    attack_cd,
    hit_flash,
    burn,
    burn_dps,
    chill,
    anim,
    phase,
    dash_x,
    dash_y,
    alive,
    boss_role,
    posture,
    stagger_timer,
    stagger_count,
    dps_window,
    phase_invuln,
} reset {
    kb_vx: Fixed::ZERO,
    kb_vy: Fixed::ZERO,
    charge_combo: 0,
    charge_total: 0,
    prop_ambush: false,
    burn_slot: NO_RING_SLOT,
});
record!(Hazard {
    x,
    y,
    radius,
    delay,
    total,
    damage,
    kind,
    sky,
    palm,
} reset {
    prop_ambush: false,
});
record!(InternAlly {
    active,
    x,
    y,
    vx,
    vy,
    facing,
    hp,
    max_hp,
    level,
    rooms_cleared,
    shoot_cd,
    hurt_cd,
    graduated,
});
record!(ItemInst { def, tier });
record!(MiddlewareInst { id, tier });
record!(Offer {
    kind,
    price,
    locked,
    sold,
});
record!(Pedestal {
    active,
    kind,
    x,
    y,
    price,
    room_id,
    is_vault,
    is_angel,
} reset { alternate: None });
record!(Pickup {
    x,
    y,
    vx,
    vy,
    kind,
    value,
    age,
    magnet,
});
record!(Player {
    x,
    y,
    vx,
    vy,
    facing,
    hp,
    max_hp,
    shield,
    max_shield,
    real_hp_lost_wave,
    radius,
    invuln,
    hurt_flash,
    alive,
    revives,
    level,
    xp,
    xp_next,
    materials,
    pickup_range,
    walk_cycle,
});
record!(PointerArc { x0, y0, x1, y1 });
record!(Projectile {
    x,
    y,
    vx,
    vy,
    radius,
    damage,
    crit,
    pierce_left,
    life,
    from_player,
    weapon,
    style,
    explosion,
    burn,
    chill,
    chain,
    last_hit,
    hit_count,
    len,
    path,
    path_n,
    accel,
    sway,
    delay,
    ast,
    slot,
    recurse_depth,
    bounce_left,
    orbit_timer,
    orbit_angle,
});
record!(Prop {
    active,
    kind,
    x,
    y,
    radius,
    hp,
    max_hp,
    timer,
    room_id,
    hits,
} reset {
    facing: 0,
});
record!(RevertSnapshot {
    valid,
    x,
    y,
    hp,
    shield,
    debt_pct,
});
record!(RoomDef {
    active,
    id,
    kind,
    x0,
    y0,
    w,
    h,
    cleared,
    entered,
    discovered,
    combat_waves_left,
});
record!(RouteForkState {
    choices,
    selected,
    active,
    shop_discount_pct,
    pantry_progress,
    pantry_spawn_cd,
    pantry_done,
    bounty_uids,
    bounty_timer,
    bounty_done,
    double_uids,
    double_done,
} reset {
    progress: RouteProgress::default(),
});
tags!(BountyPrize {
    None = 0,
    Plugin = 1,
    Macro = 2,
    Credits = 3,
});
record!(RouteProgress {
    enabled,
    defeated,
    collected,
    bounty_prize,
    pantry_tier,
    debt_paid,
});
record!(RunConfig {
    character,
    weapon,
    danger,
    seed,
});
record!(Stats { values });
record!(SurfacePatch {
    active,
    kind,
    x,
    y,
    radius,
    life,
    max_life,
    shock_flash,
    tick_cd,
});
record!(TechDebtState {
    pct,
    borrowed_count,
    collectors_defeated,
    collector_active,
    clean_reward_claimed,
    buck_pass_used,
});
record!(TowerState {
    active,
    floor,
    lap,
    tiles,
    tile_hp,
    rooms,
    room_count,
    current_room,
    active_combat_room,
    combat_wave_timer,
    vault_lockdown_timer,
    vault_unlocked,
    secret_breached,
    boss_defeated_this_floor,
    elevator_ready,
    elevator_x,
    elevator_y,
    glitch_rift_ready,
    glitch_rift_x,
    glitch_rift_y,
    can_enter_nasdaq_5f,
    can_enter_void_404,
    can_enter_prod_b2,
    nasdaq_5f_defeated,
    void_404_defeated,
    prod_b2_defeated,
    workbench_opened,
    rooms_cleared_count,
    black_market_rift_ready,
    black_market_rift_spawned,
    black_market_rift_x,
    black_market_rift_y,
    layout_id,
    secret_host_room,
} reset { survey: Survey::default() });
record!(Survey {
    from,
    remaining,
    secret_hint
});
record!(UpgradeChoice { kind, tier, delta });
record!(WeaponInst {
    def,
    tier,
    ring_slot,
    cooldown,
    cooldown_total,
    aim,
    swing,
    swing_dir,
    idle_angle,
});
record!(WorkerTurret {
    active,
    x,
    y,
    timer,
    cooldown,
});
const LEGACY_MAX_PROPS: usize = 128;
const V16_MAX_PROPS: usize = 256;

impl Wire for FloorZoneKind {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u8).put(out);
    }

    fn get(input: &mut &[u8]) -> Option<Self> {
        FloorZoneKind::from_u8(u8::get(input)?)
    }
}

record!(FloorZone {
    active,
    kind,
    room_id,
    x,
    y,
    w,
    h,
});
record!(ScavengeBudget {
    materials,
    gear_drops,
    recovery_drops,
    ambushes,
});

impl Wire for WorldPropsState {
    fn put(&self, out: &mut Vec<u8>) {
        for prop in &self.props[..LEGACY_MAX_PROPS] {
            prop.put(out);
        }
        self.patches.put(out);
        self.pedestals.put(out);
        self.player_coffee_haste.put(out);
        self.player_cryo_skate.put(out);
        self.player_steam_dodge.put(out);
        self.player_iced_americano.put(out);
        self.shop_robbed.put(out);
    }

    fn get(input: &mut &[u8]) -> Option<Self> {
        let mut props = [Prop::default(); props::MAX_PROPS];
        for slot in &mut props[..LEGACY_MAX_PROPS] {
            *slot = Prop::get(input)?;
        }
        Some(Self {
            props,
            zones: [FloorZone::default(); props::MAX_FLOOR_ZONES],
            patches: Wire::get(input)?,
            pedestals: Wire::get(input)?,
            player_coffee_haste: Wire::get(input)?,
            player_cryo_skate: Wire::get(input)?,
            player_steam_dodge: Wire::get(input)?,
            player_iced_americano: Wire::get(input)?,
            shop_robbed: Wire::get(input)?,
            scavenge: ScavengeBudget::default(),
        })
    }
}

record!(WaveTrack {
    incomplete,
    hit,
    dealt_damage,
    noncrit,
    picked_up,
    kills,
    dodges,
    crits,
    healed,
});
record!(Scores { values });
record!(RunFeats {
    scores,
    wave,
    incomplete,
    peak_debt,
    hitless,
    dodge_streak,
    crit_streak,
    walked,
    still,
    venom,
    poisoned,
    saw_boss,
    defeated_boss_waves,
    shopped,
    rooms_since_shop,
    upgraded,
    changed_weapon,
    recent_stock,
    stock_count,
});

tags!(Stance { Direct=0, Orbit=1, Flashover=2, });
record!(Tally {
    from,
    to,
    heat,
    shock,
    crit,
});
record!(Loadout { stance, tally });
tags!(Threat {Body(e)=0,Shot(p)=1,Area(h)=2,Link(x,y,u,v)=3,Heat=4,Sweep(l)=5,Grid(parity)=6,Backfire=7,GitTether(x,y,u,v)=8,});
record!(Injury {
    threat,
    time,
    px,
    py,
    loss,
    hp,
    dash_cd,
    stage
});
tags!(RoomBeat { Idle=0, Speech=1, Interrupted=2, Called=3, Circuit=4, Shorted=5, Spent=6, Powered=7, Overload=8, Salvage=9, Trial=10, Break=11, Left=12, Paid=13, });
record!(RoomTask {
    room,
    beat,
    clock,
    speaker,
    passes,
    first_uid
});

impl Wire for WorkOrderKind {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u8).put(out);
    }

    fn get(input: &mut &[u8]) -> Option<Self> {
        WorkOrderKind::from_u8(u8::get(input)?)
    }
}

record!(WorkOrderState {
    active,
    resolved,
    room_id,
    kind,
    x,
    y,
    poached_elites,
    canary_mode,
});

record!(Sim {
    config, rng, time, phase, wave, wave_time, wave_len, player, stats, weapons, items,
    enemies, projectiles, pickups, hazards, choices, offers, pending_levelups, reroll_count,
    kills, damage_dealt, damage_taken, boss_uid, spawn_accum, spawn_frac, next_uid,
    upgrade_bonus, boss_pending, early_meme_done, undo_used, free_reroll_used, streak_time,
    kill_stack, hotfix_cd, p0_timer, deadlock_timer, player_stun, grace_timer, idle_time,
    resign_timer, perm_damage, charge_kills, dropdb_done, breakpoint_mask, cardcheck_done,
    accept_done, vulnerable_uids, vuln_n, meta, meta_start, meta_rng, wave_damage_taken,
    spell_cd, revives_used, middlewares, compiled_ring, ring_closed_loop, ring_link_count,
    ring_triggered_mask, ring_pulse, ring_hot_cache, ring_shock_ready, ring_thermal_ready,
    black_holes, pointer_arcs, pointer_arc_n, pointer_arc_tick, transformations, tag_counts,
    agi_broadcast_timer, cat_missile_cd, oom_fusions_count, debt, dash, active, last_hit_slot,
    extra_shield_bonus, boss_arena, in_third_person, cam_yaw_rad, cam_shift_slow, mode,
    world_props, tower, route_fork, tainted, tainted_glitch_epoch, tainted_cycle_timer,
    blueprint_frags, daily_run,
} reset {
    events: Vec::with_capacity(MAX_EVENTS),
    contacts: Vec::with_capacity(MAX_EVENTS),
    hp_hit_pending: false,
    traversal: Default::default(),
    routes: Default::default(),
    clocked_out: false,
    unlocks: Unlocks::default(),
    cinematic: false,
    // v2 optional extension, decoded after the v1 record.
    daily_started_on: None,
    feats: RunFeats::default(),
    clearance_draws: 0,
    loadout: Loadout::default(),
    room_task: RoomTask::default(),
    injuries:[None;3],drill:None,incoming:None,
    focus: None,
    next_spawn: None,
    alch_hit_counter: 0,
    alch_puddle_cd: Fixed::ZERO,
    void_kill_counter: 0,
    overdrive_timer: Fixed::ZERO,
    was_in_approval_zone: false,
    pie_warn_tick_bucket: 0,
    frog_rebound_flash: Fixed::ZERO,
    frog_rebound_origin: (Fixed::ZERO, Fixed::ZERO),
    alarm_rebound_flash: Fixed::ZERO,
    alarm_rebound_origin: (Fixed::ZERO, Fixed::ZERO),
    pie_visual_safe_span_deg: Fixed::from_int(120),
    custom_seed: false,
    damage_ledger: SlotDamageLedger::default(),
    intern: InternAlly::default(),
    explicit_aim_shot: false,
    shop_refactors_used: 0,
    shop_fresh_debt: 0,
    shop_overdraft_rerolls: 0,
    pending_code_auditor: false,
    kpi_protocol: KpiProtocol::NONE,
    work_order: WorkOrderState::default(),
    endless_floors_cleared: 0,
    endless_continued: false,
    sandbox: SandboxState::default(),
    peak_encounter_dps: 0,
});

// An integrity check for truncated/torn storage, not an authentication token.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

impl Sim {
    /// Only playable states can replace a previous good checkpoint.
    pub(crate) fn save_checkpoint(&self, out: &mut Vec<u8>) -> bool {
        if !self.can_resume() {
            return false;
        }
        out.clear();
        out.extend_from_slice(MAGIC);
        VERSION.put(out);
        self.put(out);
        self.daily_started_on.put(out);
        self.route_fork.progress.put(out);
        self.feats.put(out);
        for ped in &self.world_props.pedestals {
            ped.alternate.put(out);
        }
        self.clearance_draws.put(out);
        self.next_spawn.put(out);
        self.loadout.put(out);
        self.room_task.put(out);
        self.injuries.put(out);
        self.boss_arena.laser_uid.put(out);
        self.traversal.remaining.put(out);
        self.traversal.spent.put(out);
        self.tower.survey.put(out);
        self.boss_arena.laser.oscillate.put(out);
        self.boss_arena.laser.half_time.put(out);
        self.boss_arena.gold_note_cd.put(out);
        for e in &self.enemies {
            e.charge_combo.put(out);
            e.charge_total.put(out);
        }
        self.alch_hit_counter.put(out);
        self.alch_puddle_cd.put(out);
        self.void_kill_counter.put(out);
        self.overdrive_timer.put(out);
        for prop in &self.world_props.props[LEGACY_MAX_PROPS..V16_MAX_PROPS] {
            prop.put(out);
        }
        for prop in &self.world_props.props[..V16_MAX_PROPS] {
            prop.facing.put(out);
        }
        for prop in &self.world_props.props[V16_MAX_PROPS..] {
            prop.put(out);
            prop.facing.put(out);
        }
        for z in &self.world_props.zones[..V17_MAX_FLOOR_ZONES] {
            z.put(out);
        }
        self.boss_arena.nasdaq_bull.put(out);
        self.boss_arena.tether_cd.put(out);
        self.boss_arena.pie_angle.put(out);
        self.boss_arena.step_tick_cd.put(out);
        for z in &self.world_props.zones[V17_MAX_FLOOR_ZONES..] {
            z.put(out);
        }
        self.world_props.scavenge.put(out);
        for e in &self.enemies {
            e.prop_ambush.put(out);
        }
        for h in &self.hazards {
            h.prop_ambush.put(out);
        }
        self.boss_arena.pie.put(out);
        self.boss_arena.spotlight.put(out);
        self.boss_arena.approval_block_flash.put(out);
        self.boss_arena.kun_rebound_flash.put(out);
        self.boss_arena.kun_rebound_origin.put(out);
        self.boss_arena.frog_inhale_timer.put(out);
        self.boss_arena.frog_inhale_total.put(out);
        self.boss_arena.scope_peel_flash.put(out);
        self.boss_arena.brood_backlash_flash.put(out);
        self.boss_arena.brood_backlash_origin.put(out);
        self.boss_arena.cool_quench_flash.put(out);
        self.boss_arena.cryo_shatter_flash.put(out);
        self.boss_arena.cryo_shatter_origin.put(out);
        self.boss_arena.pillar_shatter_warn.put(out);
        self.boss_arena.merge_mirror_flash.put(out);
        self.boss_arena.merge_mirror_pos.put(out);
        self.boss_arena.lights_on_flash.put(out);
        self.boss_arena.rack_repaired_flash.put(out);
        self.boss_arena.rack_repaired_origin.put(out);
        self.boss_arena.planted_swords.put(out);
        self.boss_arena.pay_raise_blast_flash.put(out);
        self.boss_arena.pay_raise_blast_origin.put(out);
        self.boss_arena.chain_break_flash.put(out);
        self.boss_arena.chain_break_origin.put(out);
        self.boss_arena.market_flip_flash.put(out);
        self.boss_arena.glitch_morph_flash.put(out);
        self.boss_arena.void_rifts.put(out);
        self.boss_arena.void_rift_tick_cd.put(out);
        self.boss_arena.sql_grid.put(out);
        self.boss_arena.shard_break_flash.put(out);
        self.boss_arena.shard_break_origin.put(out);
        self.custom_seed.put(out);
        self.damage_ledger.put(out);
        for bh in &self.black_holes {
            bh.origin_slot.put(out);
        }
        for e in &self.enemies {
            e.burn_slot.put(out);
        }
        self.intern.put(out);
        self.kpi_protocol.0.put(out);
        self.work_order.put(out);
        self.endless_floors_cleared.put(out);
        self.endless_continued.put(out);
        checksum(out).put(out);
        out.len() <= MAX_BYTES
    }

    pub(crate) fn load_checkpoint(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_BYTES {
            return None;
        }
        let (mut payload, mut trailer) = bytes.split_at_checked(bytes.len().checked_sub(8)?)?;
        if checksum(payload) != u64::get(&mut trailer)? || payload.split_off(..4)? != MAGIC {
            return None;
        }
        let version = u16::get(&mut payload)?;
        if !(1..=VERSION).contains(&version) {
            return None;
        }
        let mut sim = Self::get(&mut payload)?;
        if version >= 2 {
            sim.daily_started_on = Option::get(&mut payload)?;
        }
        if version >= 3 {
            sim.route_fork.progress = RouteProgress::get(&mut payload)?;
        } else if !sim.tower.active && sim.wave >= 3 {
            // Older runs allowed contracts even on fixed bosses. Honor an active
            // contract, but never infer kills from a cleared shop/level-up field.
            sim.route_fork.progress.enabled = true;
            if sim.phase == Phase::Arena {
                let targets = match sim.route_fork.active {
                    RouteForkKind::EliteBounty => sim.route_fork.bounty_uids,
                    RouteForkKind::DoubleTrouble => sim.route_fork.double_uids,
                    _ => [0; 2],
                };
                for (i, uid) in targets.into_iter().enumerate() {
                    if uid != 0 && !sim.enemies.iter().any(|e| e.uid == uid) {
                        sim.route_fork.progress.defeated |= 1 << i;
                    }
                }
            }
        }
        if version >= 5 {
            sim.feats = RunFeats::get(&mut payload)?;
        } else {
            sim.feats.incomplete = true;
            sim.feats.wave.incomplete = sim.phase == Phase::Arena;
            sim.feats.peak_debt = sim.peak_debt();
        }
        if version >= 6 {
            for ped in &mut sim.world_props.pedestals {
                ped.alternate = Option::get(&mut payload)?;
            }
        } else if sim.tainted_kind() == Some(TaintedKind::MinimalistArchitect) {
            // An older passive could turn an earned T4 into a weapon or a
            // lower-tier item. Repair only the still unclaimed twin drops.
            for pi in 0..props::MAX_PEDESTALS {
                if sim.is_twin_pedestal(pi) && !sim.is_twin_drop(pi) {
                    let id = sim.meta_pick_item_pool(crate::data::ItemPool::RuleBreaker);
                    sim.world_props.pedestals[pi].kind = OfferKind::Item(id, 4);
                }
            }
        }
        if version >= 7 {
            sim.clearance_draws = u8::get(&mut payload)?;
            sim.next_spawn = Option::get(&mut payload)?;
        }
        if version >= 8 {
            sim.loadout = Loadout::get(&mut payload)?;
            if sim.daily_run && sim.loadout.stance != Stance::Direct {
                return None;
            }
        }
        if version >= 9 {
            sim.room_task = RoomTask::get(&mut payload)?;
        }
        if version >= 10 {
            sim.injuries = Wire::get(&mut payload)?;
        }
        if version >= 11 {
            sim.boss_arena.laser_uid = Wire::get(&mut payload)?;
        } else {
            sim.adopt_legacy_sweep();
        }
        if version >= 12 {
            sim.traversal.remaining = Fixed::get(&mut payload)?;
            sim.traversal.spent = bool::get(&mut payload)?;
        }
        if version >= 13 {
            sim.tower.survey = Survey::get(&mut payload)?;
        }
        if version >= 14 {
            sim.boss_arena.laser.oscillate = bool::get(&mut payload)?;
            sim.boss_arena.laser.half_time = Fixed::get(&mut payload)?;
            sim.boss_arena.gold_note_cd = Fixed::get(&mut payload)?;
            for e in &mut sim.enemies {
                e.charge_combo = u8::get(&mut payload)?;
                e.charge_total = u8::get(&mut payload)?;
            }
        }
        if version >= 15 {
            sim.alch_hit_counter = u8::get(&mut payload)?;
            sim.alch_puddle_cd = Fixed::get(&mut payload)?;
            sim.void_kill_counter = u8::get(&mut payload)?;
            sim.overdrive_timer = Fixed::get(&mut payload)?;
        }
        if version >= 16 {
            for prop in &mut sim.world_props.props[LEGACY_MAX_PROPS..V16_MAX_PROPS] {
                *prop = Prop::get(&mut payload)?;
            }
            for prop in &mut sim.world_props.props[..V16_MAX_PROPS] {
                prop.facing = u8::get(&mut payload)?;
            }
        }
        if version >= 17 {
            for prop in &mut sim.world_props.props[V16_MAX_PROPS..] {
                *prop = Prop::get(&mut payload)?;
                prop.facing = u8::get(&mut payload)?;
            }
            for z in &mut sim.world_props.zones[..V17_MAX_FLOOR_ZONES] {
                *z = FloorZone::get(&mut payload)?;
            }
        }
        if version >= 18 {
            sim.boss_arena.nasdaq_bull = bool::get(&mut payload)?;
            sim.boss_arena.tether_cd = Fixed::get(&mut payload)?;
            sim.boss_arena.pie_angle = Fixed::get(&mut payload)?;
            sim.boss_arena.step_tick_cd = Fixed::get(&mut payload)?;
        }
        if version >= 19 {
            for z in &mut sim.world_props.zones[V17_MAX_FLOOR_ZONES..] {
                *z = FloorZone::get(&mut payload)?;
            }
        }
        if version >= 20 {
            sim.world_props.scavenge = ScavengeBudget::get(&mut payload)?;
            for e in &mut sim.enemies {
                e.prop_ambush = bool::get(&mut payload)?;
            }
            for h in &mut sim.hazards {
                h.prop_ambush = bool::get(&mut payload)?;
            }
        }
        if version >= 21 {
            sim.boss_arena.pie = BossPieState::get(&mut payload)?;
            sim.pie_visual_safe_span_deg = sim.boss_arena.pie.safe_span_deg;
            sim.boss_arena.spotlight = BossSpotlight::get(&mut payload)?;
            sim.boss_arena.approval_block_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.kun_rebound_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.kun_rebound_origin = Wire::get(&mut payload)?;
            sim.boss_arena.frog_inhale_timer = Fixed::get(&mut payload)?;
            sim.boss_arena.frog_inhale_total = Fixed::get(&mut payload)?;
            sim.boss_arena.scope_peel_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.brood_backlash_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.brood_backlash_origin = Wire::get(&mut payload)?;
            sim.boss_arena.cool_quench_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.cryo_shatter_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.cryo_shatter_origin = Wire::get(&mut payload)?;
            sim.boss_arena.pillar_shatter_warn = Fixed::get(&mut payload)?;
            sim.boss_arena.merge_mirror_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.merge_mirror_pos = Wire::get(&mut payload)?;
            sim.boss_arena.lights_on_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.rack_repaired_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.rack_repaired_origin = Wire::get(&mut payload)?;
            sim.boss_arena.planted_swords = Wire::get(&mut payload)?;
            sim.boss_arena.pay_raise_blast_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.pay_raise_blast_origin = Wire::get(&mut payload)?;
            sim.boss_arena.chain_break_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.chain_break_origin = Wire::get(&mut payload)?;
            sim.boss_arena.market_flip_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.glitch_morph_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.void_rifts = Wire::get(&mut payload)?;
            sim.boss_arena.void_rift_tick_cd = Fixed::get(&mut payload)?;
            sim.boss_arena.sql_grid = SqlGridLock::get(&mut payload)?;
            sim.boss_arena.shard_break_flash = Fixed::get(&mut payload)?;
            sim.boss_arena.shard_break_origin = Wire::get(&mut payload)?;
        }
        if version >= 22 {
            sim.custom_seed = bool::get(&mut payload)?;
            sim.damage_ledger = SlotDamageLedger::get(&mut payload)?;
            for bh in &mut sim.black_holes {
                bh.origin_slot = u8::get(&mut payload)?;
            }
            for e in &mut sim.enemies {
                e.burn_slot = u8::get(&mut payload)?;
            }
        }
        if version >= 23 {
            sim.intern = InternAlly::get(&mut payload)?;
        }
        if version >= 24 {
            sim.kpi_protocol = KpiProtocol(u8::get(&mut payload)?);
            sim.work_order = WorkOrderState::get(&mut payload)?;
            sim.endless_floors_cleared = u8::get(&mut payload)?;
            sim.endless_continued = bool::get(&mut payload)?;
        }
        // Pre-v21 saves may still hold LegacyMonolith's retired rotating BossLaser.
        if version < 21
            && sim.boss_arena.laser.active
            && let Some(uid) = sim.boss_arena.laser_uid
            && sim
                .enemies
                .iter()
                .any(|e| e.uid == uid && e.boss_role == BossRole::LegacyMonolith)
        {
            sim.boss_arena.laser = BossLaser::default();
            sim.boss_arena.laser_uid = None;
        }
        sim.refresh_traversal();
        if !payload.is_empty() || !sim.can_resume() {
            return None;
        }
        if version < 13 {
            sim.tower.migrate_survey();
        }
        if version < 8 && sim.phase == Phase::Arena {
            sim.adopt_legacy_encounter();
        }
        // The old ring counted elemental signals even with no compatible
        // receiver. Refresh stale links without losing charges or shot flags.
        let links = (0..MAX_WEAPONS)
            .filter(|&slot| sim.transfer(slot).active())
            .count();
        if usize::from(sim.ring_link_count) != links
            || sim.ring_closed_loop != (links >= 4)
            || sim
                .compiled_ring
                .iter()
                .enumerate()
                .any(|(i, spec)| spec.linked_next != sim.transfer(i).active())
        {
            sim.compile_ring();
        }
        Some(sim)
    }

    fn can_resume(&self) -> bool {
        if self.sandbox.active {
            return false;
        }
        if !(Fixed::ZERO..=FLIGHT_DURATION).contains(&self.traversal.remaining)
            || (self.traversal.remaining > Fixed::ZERO && !self.traversal.spent)
        {
            return false;
        }
        if self.drill.is_some() || !self.valid_injuries() || !self.valid_room_task() {
            return false;
        }
        let t = &self.tower;
        if !t.valid_survey() {
            return false;
        }
        let ok_room = |n| n < t.room_count;
        if self.mode == RunMode::Tower {
            if !t.active
                || !(1..=7).contains(&t.floor)
                || usize::from(t.room_count) > MAX_ROOMS
                || !ok_room(t.current_room)
                || !ok_room(t.secret_host_room)
                || t.active_combat_room.is_some_and(|r| !ok_room(r))
                || usize::from(t.layout_id) >= tower::TOWER_LAYOUT_COUNT
                || t.tiles.iter().any(|&n| n > TileKind::Plinth as u8)
                || t.rooms[..usize::from(t.room_count)]
                    .iter()
                    .enumerate()
                    .any(|(i, r)| {
                        !r.active
                            || usize::from(r.id) != i
                            || r.w == 0
                            || r.h == 0
                            || usize::from(r.x0) + usize::from(r.w) > TOWER_COLS
                            || usize::from(r.y0) + usize::from(r.h) > TOWER_ROWS
                    })
            {
                return false;
            }
        } else if t.active
            || self.wave > WAVE_COUNT
            || t.active_combat_room.is_some()
            || t.room_count > 1
            || (t.room_count == 1
                && (t.current_room != 0
                    || !t.rooms[0].active
                    || (t.rooms[0].x0, t.rooms[0].y0, t.rooms[0].w, t.rooms[0].h)
                        != (0, 0, CLASSIC_COLS, CLASSIC_ROWS)
                    || t.tiles.iter().enumerate().any(|(i, &v)| {
                        if i % TOWER_COLS >= usize::from(CLASSIC_COLS)
                            || i / TOWER_COLS >= usize::from(CLASSIC_ROWS)
                        {
                            v != TileKind::Void as u8
                        } else {
                            !matches!(
                                TileKind::from_u8(v),
                                TileKind::Floor
                                    | TileKind::Gap
                                    | TileKind::Plinth
                                    | TileKind::WallGlass
                            )
                        }
                    })))
        {
            return false;
        }
        let valid_slot = |i: u8| usize::from(i) < MAX_WEAPONS;
        let valid_tier = |i: u8| (1..=4).contains(&i);
        let valid_offer = |o| match o {
            OfferKind::Weapon(_, tier)
            | OfferKind::Item(_, tier)
            | OfferKind::Middleware(_, tier) => valid_tier(tier),
            OfferKind::ActiveArtifact(_) => true,
        };
        let (w, h) = self.world_bounds();
        self.config.danger <= 5
            && (1..=28).contains(&self.wave)
            && self.next_spawn.is_none_or(|kind| {
                !t.active && self.wave_def().pool.iter().any(|&(id, _)| id == kind)
            })
            && self.player.alive
            && self.player.hp > Fixed::ZERO
            && self.player.max_hp > Fixed::ZERO
            && self.player.x >= Fixed::ZERO
            && self.player.x <= w
            && self.player.y >= Fixed::ZERO
            && self.player.y <= h
            && (!self.intern.active
                || (t.active
                    && (1..=3).contains(&self.intern.level)
                    && self.intern.max_hp > Fixed::ZERO
                    && self.intern.hp > Fixed::ZERO
                    && self.intern.x >= Fixed::ZERO
                    && self.intern.x <= w
                    && self.intern.y >= Fixed::ZERO
                    && self.intern.y <= h))
            && self.player.xp_next > 0
            && (self.kpi_protocol.0 & !KpiProtocol::ALL_MASK) == 0
            && (!self.daily_run || self.kpi_protocol == KpiProtocol::NONE)
            && self.work_order.canary_mode <= 2
            && (!self.work_order.active
                || (t.active
                    && ok_room(self.work_order.room_id)
                    && self.work_order.x >= Fixed::ZERO
                    && self.work_order.x <= w
                    && self.work_order.y >= Fixed::ZERO
                    && self.work_order.y <= h))
            && self.vuln_n <= self.vulnerable_uids.len()
            && self.active.revert_idx < self.active.revert_ring.len()
            && self.pointer_arc_n <= self.pointer_arcs.len()
            && self.route_fork.selected < 3
            && (!self.route_fork.progress.enabled || !t.active)
            && self.route_fork.progress.defeated <= 3
            && (0..=1_000_000_000).contains(&self.route_fork.progress.collected)
            && self.route_fork.progress.pantry_tier <= 4
            && self.route_fork.progress.debt_paid <= 25
            && self.debt.pct <= 100
            && self.feats.peak_debt <= 100
            && self.feats.stock_count <= 10
            && self.feats.recent_stock < (1 << self.feats.stock_count)
            && self.feats.walked >= Fixed64::ZERO
            && self.feats.walked <= Fixed64::from_int(i64::from(i32::MAX))
            && self.feats.still >= Fixed::ZERO
            && self.feats.still <= self.time
            && self.feats.wave.healed >= Fixed::ZERO
            && self.feats.venom >= Fixed::ZERO
            && self.boss_arena.laser.active == self.boss_arena.laser_uid.is_some()
            && (!self.boss_arena.laser.active || self.sweep_caster().is_some())
            && self.boss_arena.pie.active_wedge <= 2
            && self.boss_arena.pie.detonate_wedge <= 2
            && self.boss_arena.frog_inhale_timer >= Fixed::ZERO
            && self.boss_arena.frog_inhale_total >= Fixed::ZERO
            && self.boss_arena.pillar_shatter_warn >= Fixed::ZERO
            && self.boss_arena.merge_mirror_flash >= Fixed::ZERO
            && self.boss_arena.lights_on_flash >= Fixed::ZERO
            && self.boss_arena.rack_repaired_flash >= Fixed::ZERO
            && self.boss_arena.pay_raise_blast_flash >= Fixed::ZERO
            && self
                .boss_arena
                .planted_swords
                .iter()
                .all(|s| !s.active || (s.timer >= Fixed::ZERO && s.total > Fixed::ZERO))
            && self.boss_arena.chain_break_flash >= Fixed::ZERO
            && self.boss_arena.market_flip_flash >= Fixed::ZERO
            && self.boss_arena.glitch_morph_flash >= Fixed::ZERO
            && self.boss_arena.void_rift_tick_cd >= Fixed::ZERO
            && self.boss_arena.void_rifts.iter().all(|r| {
                !r.active
                    || (r.radius > Fixed::ZERO
                        && r.warn_timer >= Fixed::ZERO
                        && r.life >= Fixed::ZERO)
            })
            && self.boss_arena.sql_grid.lane_count <= 3
            && (!self.boss_arena.sql_grid.active
                || (self.boss_arena.sql_grid.half_width > Fixed::ZERO
                    && self.boss_arena.sql_grid.warn_timer >= Fixed::ZERO
                    && self.boss_arena.sql_grid.warn_total > Fixed::ZERO
                    && self.boss_arena.sql_grid.fire_flash >= Fixed::ZERO))
            && self.boss_arena.shard_break_flash >= Fixed::ZERO
            && self.boss_arena.locked_ring_slot.is_none_or(valid_slot)
            && (Fixed::ZERO..=boss_ai::CHAIN_DURATION).contains(&self.boss_arena.locked_slot_timer)
            && (Fixed::ZERO..=boss_ai::AUDIT_DELAY).contains(&self.boss_arena.collector_countdown)
            && self.items.len() <= MAX_SAVED_ITEMS
            && self
                .world_props
                .pedestals
                .iter()
                .enumerate()
                .all(|(pi, p)| {
                    if !p.active {
                        return true;
                    }
                    if self.is_twin_pedestal(pi)
                        && (!self.is_twin_drop(pi)
                            || p.alternate
                                .is_some_and(|other| !matches!(other, OfferKind::Item(_, 4))))
                    {
                        return false;
                    }
                    valid_offer(p.kind)
                        && p.alternate
                            .is_none_or(|other| valid_offer(other) && p.kind != other)
                })
            && self.offers.iter().all(|o| valid_offer(o.kind))
            && self.items.iter().all(|i| valid_tier(i.tier))
            && self.weapons.len() <= MAX_WEAPONS
            && self
                .weapons
                .iter()
                .all(|w| valid_slot(w.ring_slot) && valid_tier(w.tier))
            && self
                .middlewares
                .iter()
                .flatten()
                .all(|m| valid_tier(m.tier))
            && self.projectiles.len() <= MAX_PROJECTILES
            && self.projectiles.iter().all(|p| {
                usize::from(p.path_n) <= p.path.len()
                    && (valid_slot(p.slot) || p.slot == NO_RING_SLOT)
            })
            && (valid_slot(self.last_hit_slot) || self.last_hit_slot == NO_RING_SLOT)
            && self
                .black_holes
                .iter()
                .all(|bh| valid_slot(bh.origin_slot) || bh.origin_slot == NO_RING_SLOT)
            && self.enemies.len() <= MAX_ENEMIES
            && self
                .enemies
                .iter()
                .all(|e| valid_slot(e.burn_slot) || e.burn_slot == NO_RING_SLOT)
            && self.damage_ledger.encounter_time >= Fixed::ZERO
            && self.hazards.len() <= MAX_HAZARDS
            && self.hazards.iter().all(Hazard::valid_field)
            && self.pickups.len() <= MAX_PICKUPS
            && self.offers.len() <= 4
            && self.choices.len() <= 4
            && match self.phase {
                Phase::Arena => true,
                Phase::Shop => !self.offers.is_empty(),
                Phase::LevelUp => !self.choices.is_empty(),
                Phase::Victory | Phase::Defeat => false,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mode: RunMode) -> Sim {
        Sim::new_with_options(
            RunConfig {
                character: CharacterId::Allrounder,
                weapon: WeaponId::Missile,
                danger: 3,
                seed: 77,
            },
            mode,
            false,
        )
    }
    fn bytes(s: &Sim) -> Vec<u8> {
        let mut data = Vec::new();
        assert!(s.save_checkpoint(&mut data));
        data
    }
    fn resume(s: &Sim) -> Sim {
        let encoded = bytes(s);
        let restored = Sim::load_checkpoint(&encoded).unwrap();
        assert_eq!(encoded, bytes(&restored));
        assert!(restored.enemies.capacity() >= MAX_ENEMIES);
        assert!(restored.projectiles.capacity() >= MAX_PROJECTILES);
        assert!(restored.events.is_empty());
        restored
    }
    fn put_v21_tail(s: &Sim, out: &mut Vec<u8>) {
        s.boss_arena.pie.put(out);
        s.boss_arena.spotlight.put(out);
        s.boss_arena.approval_block_flash.put(out);
        s.boss_arena.kun_rebound_flash.put(out);
        s.boss_arena.kun_rebound_origin.put(out);
        s.boss_arena.frog_inhale_timer.put(out);
        s.boss_arena.frog_inhale_total.put(out);
        s.boss_arena.scope_peel_flash.put(out);
        s.boss_arena.brood_backlash_flash.put(out);
        s.boss_arena.brood_backlash_origin.put(out);
        s.boss_arena.cool_quench_flash.put(out);
        s.boss_arena.cryo_shatter_flash.put(out);
        s.boss_arena.cryo_shatter_origin.put(out);
        s.boss_arena.pillar_shatter_warn.put(out);
        s.boss_arena.merge_mirror_flash.put(out);
        s.boss_arena.merge_mirror_pos.put(out);
        s.boss_arena.lights_on_flash.put(out);
        s.boss_arena.rack_repaired_flash.put(out);
        s.boss_arena.rack_repaired_origin.put(out);
        s.boss_arena.planted_swords.put(out);
        s.boss_arena.pay_raise_blast_flash.put(out);
        s.boss_arena.pay_raise_blast_origin.put(out);
        s.boss_arena.chain_break_flash.put(out);
        s.boss_arena.chain_break_origin.put(out);
        s.boss_arena.market_flip_flash.put(out);
        s.boss_arena.glitch_morph_flash.put(out);
        s.boss_arena.void_rifts.put(out);
        s.boss_arena.void_rift_tick_cd.put(out);
        s.boss_arena.sql_grid.put(out);
        s.boss_arena.shard_break_flash.put(out);
        s.boss_arena.shard_break_origin.put(out);
        put_v22_tail(s, out);
    }
    fn put_v22_tail(s: &Sim, out: &mut Vec<u8>) {
        s.custom_seed.put(out);
        s.damage_ledger.put(out);
        for bh in &s.black_holes {
            bh.origin_slot.put(out);
        }
        for e in &s.enemies {
            e.burn_slot.put(out);
        }
        put_v23_tail(s, out);
    }
    fn put_v23_tail(s: &Sim, out: &mut Vec<u8>) {
        s.intern.put(out);
        put_v24_tail(s, out);
    }
    fn put_v24_tail(s: &Sim, out: &mut Vec<u8>) {
        s.kpi_protocol.0.put(out);
        s.work_order.put(out);
        s.endless_floors_cleared.put(out);
        s.endless_continued.put(out);
    }

    #[test]
    fn a_v11_run_keeps_the_original_floor_and_rebuilds_hover_from_gear() {
        let mut s = run(RunMode::Classic);
        for p in &mut s.world_props.props[..LEGACY_MAX_PROPS] {
            p.facing = 0;
        }
        s.world_props.props[LEGACY_MAX_PROPS..].fill(Prop::default());
        s.world_props.zones = [props::FloorZone::default(); props::MAX_FLOOR_ZONES];
        s.grant_item(ItemId::LieFlat, 1);
        let mut saved = bytes(&s);
        // v11 ends after the sweep owner and its checksum.
        let mut suffix = Vec::new();
        s.tower.survey.put(&mut suffix);
        s.boss_arena.laser.oscillate.put(&mut suffix);
        s.boss_arena.laser.half_time.put(&mut suffix);
        s.boss_arena.gold_note_cd.put(&mut suffix);
        for e in &s.enemies {
            e.charge_combo.put(&mut suffix);
            e.charge_total.put(&mut suffix);
        }
        s.alch_hit_counter.put(&mut suffix);
        s.alch_puddle_cd.put(&mut suffix);
        s.void_kill_counter.put(&mut suffix);
        s.overdrive_timer.put(&mut suffix);
        for prop in &s.world_props.props[LEGACY_MAX_PROPS..V16_MAX_PROPS] {
            prop.put(&mut suffix);
        }
        for prop in &s.world_props.props[..V16_MAX_PROPS] {
            prop.facing.put(&mut suffix);
        }
        for prop in &s.world_props.props[V16_MAX_PROPS..] {
            prop.put(&mut suffix);
            prop.facing.put(&mut suffix);
        }
        for z in &s.world_props.zones[..V17_MAX_FLOOR_ZONES] {
            z.put(&mut suffix);
        }
        s.boss_arena.nasdaq_bull.put(&mut suffix);
        s.boss_arena.tether_cd.put(&mut suffix);
        s.boss_arena.pie_angle.put(&mut suffix);
        s.boss_arena.step_tick_cd.put(&mut suffix);
        for z in &s.world_props.zones[V17_MAX_FLOOR_ZONES..] {
            z.put(&mut suffix);
        }
        s.world_props.scavenge.put(&mut suffix);
        for e in &s.enemies {
            e.prop_ambush.put(&mut suffix);
        }
        for h in &s.hazards {
            h.prop_ambush.put(&mut suffix);
        }
        put_v21_tail(&s, &mut suffix);
        saved.truncate(saved.len() - suffix.len() - 5 - 8);
        saved[MAGIC.len()..MAGIC.len() + 2].copy_from_slice(&11u16.to_le_bytes());
        checksum(&saved).put(&mut saved);
        let loaded = Sim::load_checkpoint(&saved).unwrap();
        assert_eq!(loaded.mobility(), Mobility::Hover);
        assert_eq!(loaded.flight_left(), Fixed::ZERO);
        assert!(!loaded.tower.has_floor());
        assert_eq!(bytes(&s), bytes(&loaded));
    }

    #[test]
    fn classic_terrain_is_restored_exactly_and_rejects_foreign_tiles() {
        let mut s = run(RunMode::Classic);
        s.wave = 6;
        s.layout_classic_floor(RouteForkKind::ServerAnomaly);
        assert!(s.tower.has_floor());
        assert!(s.tower.tiles.contains(&(TileKind::Gap as u8)));
        let mut loaded = resume(&s);
        for invalid in [255, TileKind::Pillar as u8, TileKind::Void as u8] {
            loaded.tower.tiles[1] = invalid;
            assert!(!loaded.save_checkpoint(&mut Vec::new()));
        }
    }

    #[test]
    fn pending_spawns_and_box_prices_survive_continue_without_rerolling() {
        let mut sim = run(RunMode::Classic);
        sim.wave = 16;
        sim.next_spawn = Some(EnemyId::Tank);
        let mut sim = resume(&sim);
        for _ in 0..3 {
            sim.update_spawner(FIXED_DT);
            assert_eq!(sim.next_spawn, Some(EnemyId::Tank));
        }
        sim.spawn_accum = spawner::spawn_cost(EnemyId::Tank);
        sim.update_spawner(FIXED_DT);
        assert!(matches!(
            sim.hazards[0].kind,
            HazardKind::Spawn(EnemyId::Tank, _)
        ));
        sim.end_wave();
        assert_eq!(sim.next_spawn, None);
        sim.next_spawn = Some(EnemyId::Butcher);
        assert!(!sim.save_checkpoint(&mut Vec::new()));

        let mut tower = run(RunMode::Tower);
        tower.player.materials = 100;
        assert!(tower.open_tower_workbench());
        tower.buy_clearance_box().unwrap();
        assert!(tower.next_wave());
        let mut tower = resume(&tower);
        assert!(tower.open_tower_workbench());
        assert_eq!(tower.clearance_box_cost(), 30);
        assert!(tower.next_wave());
        tower.enter_tower_floor(2, 0);
        // 2F resets `clearance_draws` to 0 and applies Tower 2F base price (15 + 10 = 25).
        assert_eq!(tower.clearance_box_cost(), 25);
    }

    fn v7(sim: &Sim) -> Vec<u8> {
        let mut old = Vec::from(*MAGIC);
        7_u16.put(&mut old);
        sim.put(&mut old);
        sim.daily_started_on.put(&mut old);
        sim.route_fork.progress.put(&mut old);
        sim.feats.put(&mut old);
        for ped in &sim.world_props.pedestals {
            ped.alternate.put(&mut old);
        }
        sim.clearance_draws.put(&mut old);
        sim.next_spawn.put(&mut old);
        checksum(&old).put(&mut old);
        old
    }

    #[test]
    fn old_sweep_recovers_the_original_caster_and_rejects_an_invalid_new_binding() {
        let mut s = run(RunMode::Classic);
        let f = Fixed::from_int;
        s.spawn_enemy(EnemyId::TheDeadline, f(200), f(400), false);
        let uid = s.spawn_enemy(EnemyId::Golem, f(1100), f(520), false);
        s.on_boss_phase_enter(1, 1);
        let collector = s.spawn_debt_collector();
        s.boss_arena.laser.origin_x = s.enemies[2].x;
        let mut s = Sim::load_checkpoint(&v7(&s)).unwrap();
        assert_eq!(s.boss_arena.laser_uid, Some(uid));
        s.update_boss_arena(FIXED_DT);
        assert_eq!(s.boss_arena.laser.origin_x, f(1100));
        let mut s = resume(&s);
        s.boss_arena.laser_uid = Some(collector);
        assert!(!s.can_resume());
        s.boss_arena.laser_uid = None;
        assert!(!s.can_resume());
    }

    #[test]
    fn v7_in_progress_columns_and_urgent_notes_convert_once_without_replaying_the_phase() {
        let mut tower = run(RunMode::Tower);
        tower.tower.current_room = 6;
        let p = *tower
            .world_props
            .props
            .iter()
            .find(|p| p.active && p.room_id == 6 && p.kind == PropKind::StonePillar)
            .unwrap();
        tower.boss_arena.nodes[0] = BossNode {
            active: true,
            kind: BossNodeKind::SupportPillar,
            x: p.x + Fixed::from_int(20),
            y: p.y,
            radius: Fixed::from_int(30),
            hp: Fixed::from_int(18),
            max_hp: Fixed::from_int(99),
            ..BossNode::default()
        };
        let s = Sim::load_checkpoint(&v7(&tower)).unwrap();
        let n = s.boss_arena.nodes[0];
        assert_eq!((n.x, n.y, n.hp), (p.x, p.y, Fixed::from_int(18)));
        assert!(!s.world_props.props.iter().any(|prop| prop.active
            && prop.kind == PropKind::StonePillar
            && prop.x == p.x
            && prop.y == p.y));
        let _ = resume(&s);
        let mut classic = run(RunMode::Classic);
        classic.spawn_enemy(
            EnemyId::ScopeCreep,
            Fixed::from_int(670),
            Fixed::from_int(500),
            false,
        );
        classic.on_boss_phase_enter(0, 1);
        let i = classic.urgent_note().unwrap();
        classic.boss_arena.nodes[i].timer = Fixed::ZERO;
        let mut s = Sim::load_checkpoint(&v7(&classic)).unwrap();
        assert_eq!(s.following_stamp().unwrap().1.timer, counter::FOLLOW);
        assert_eq!(s.enemies, classic.enemies);
        assert_eq!(s.time, classic.time);
        s.boss_arena.nodes[i].timer = Fixed::ZERO;
        assert!(resume(&s).following_stamp().is_none());
    }

    #[test]
    fn v7_keeps_the_shop_rng_and_starts_with_no_historical_triggers() {
        let mut sim = run(RunMode::Classic);
        for p in &mut sim.world_props.props[..LEGACY_MAX_PROPS] {
            p.facing = 0;
        }
        sim.world_props.props[LEGACY_MAX_PROPS..].fill(Prop::default());
        sim.world_props.zones = [props::FloorZone::default(); props::MAX_FLOOR_ZONES];
        sim.phase = Phase::Shop;
        sim.gen_offers();
        sim.clearance_draws = 1;
        let old = v7(&sim);
        let restored = Sim::load_checkpoint(&old).unwrap();
        assert_eq!(bytes(&sim), bytes(&restored));
    }
    #[test]
    fn v6_keeps_the_current_xp_bar_then_switches_to_the_new_curve() {
        let mut sim = run(RunMode::Classic);
        for p in &mut sim.world_props.props[..LEGACY_MAX_PROPS] {
            p.facing = 0;
        }
        sim.world_props.props[LEGACY_MAX_PROPS..].fill(Prop::default());
        sim.world_props.zones = [props::FloorZone::default(); props::MAX_FLOOR_ZONES];
        sim.player.level = 20;
        sim.player.xp_next = 101;
        sim.player.xp = 100;
        let mut old = Vec::from(*MAGIC);
        6_u16.put(&mut old);
        sim.put(&mut old);
        sim.daily_started_on.put(&mut old);
        sim.route_fork.progress.put(&mut old);
        sim.feats.put(&mut old);
        for ped in &sim.world_props.pedestals {
            ped.alternate.put(&mut old);
        }
        checksum(&old).put(&mut old);
        let mut restored = Sim::load_checkpoint(&old).unwrap();
        assert_eq!(bytes(&restored), bytes(&sim));
        restored.gain_xp(1);
        assert_eq!(restored.player.level, 21);
        assert_eq!(restored.player.xp_next, xp_for_level(21));
    }

    #[test]
    fn continue_is_deterministic_across_combat_shop_choices_and_hidden_floors() {
        let movement = MoveInput {
            x: Fixed::HALF,
            y: -Fixed::HALF,
        };
        let mut game = run(RunMode::Classic);
        game.items.push(ItemInst {
            def: *ItemId::ALL.last().unwrap(),
            tier: 3,
        });
        game.weapons[0].def = *WeaponId::ALL.last().unwrap();
        for _ in 0..275 {
            game.step(FIXED_DT, movement);
        }
        assert!(!game.enemies.is_empty() || !game.hazards.is_empty());
        let mut other = resume(&game);
        // Replay identical steering from the control run, rather than
        // walking into a corner and trying to save a game after defeat.
        for _ in 0..360 {
            let input = bot_move(&game);
            game.step(FIXED_DT, input);
            other.step(FIXED_DT, input);
        }
        assert_eq!(game.phase, Phase::Arena);
        assert_eq!(bytes(&game), bytes(&other));

        game.phase = Phase::Shop;
        game.gen_offers();
        game.offers[0].locked = true;
        game.debt.pct = 77;
        game.select_route_fork(2);
        let mut other = resume(&game);
        assert_eq!(other.debt.pct, 77);
        game.gen_offers();
        other.gen_offers();
        assert_eq!(bytes(&game), bytes(&other));

        game.phase = Phase::LevelUp;
        game.gen_choices();
        resume(&game);

        let mut tower = run(RunMode::Tower);
        tower.daily_run = true;
        tower.in_third_person = true;
        tower.cam_yaw_rad = Fixed::from_ratio(7, 4);
        for floor in 1..=7 {
            tower.enter_tower_floor(floor, 2);
            let mut other = resume(&tower);
            for _ in 0..40 {
                tower.step(FIXED_DT, movement);
                other.step(FIXED_DT, movement);
            }
            assert_eq!(bytes(&tower), bytes(&other));
        }
    }

    #[test]
    fn full_combat_pools_and_large_inventory_fit_one_checkpoint() {
        let mut sim = run(RunMode::Tower);
        let (x, y) = (sim.player.x, sim.player.y);
        sim.spawn_enemy(EnemyId::Hakimi, x, y, true);
        sim.spawn_enemy_shot(
            x,
            y,
            Fixed::ZERO,
            Fixed::ONE,
            Fixed::ONE,
            ProjStyle::CurveLaser,
        );
        sim.spawn_pickup(PickupKind::Crate, x, y, 1);
        sim.items.resize(
            MAX_SAVED_ITEMS,
            ItemInst {
                def: *ItemId::ALL.last().unwrap(),
                tier: 4,
            },
        );
        sim.enemies.resize(MAX_ENEMIES, sim.enemies[0]);
        sim.projectiles[0].weapon = Some(WeaponId::Missile);
        sim.projectiles.resize(MAX_PROJECTILES, sim.projectiles[0]);
        sim.pickups.resize(MAX_PICKUPS, sim.pickups[0]);
        sim.hazards.resize(
            MAX_HAZARDS,
            Hazard {
                x,
                y,
                radius: Fixed::ONE,
                delay: Fixed::ONE,
                total: Fixed::ONE,
                damage: Fixed::ONE,
                kind: HazardKind::Spawn(EnemyId::Hakimi, true),
                sky: Some(crate::data::SkyKind::Pager),
                palm: true,
                prop_ambush: false,
            },
        );
        let mut bytes = Vec::new();
        assert!(
            sim.save_checkpoint(&mut bytes),
            "full checkpoint needs {} bytes",
            bytes.len()
        );
        let restored = resume(&sim);
        assert_eq!(restored.projectiles.len(), MAX_PROJECTILES);
        assert_eq!(restored.items.len(), MAX_SAVED_ITEMS);
    }

    #[test]
    fn v2_route_in_progress_preserves_one_prior_kill_but_shop_cleanup_never_counts() {
        let mut classic = run(RunMode::Classic);
        classic.wave = 2;
        classic.enter_shop();
        classic.route_fork.choices[1] = RouteForkKind::EliteBounty;
        assert!(classic.select_route_fork(1));
        assert!(classic.next_wave());
        classic.enemies[0].hp = Fixed::ZERO;
        classic.reap_enemies();
        let v2 = |s: &Sim| {
            let mut old = Vec::from(*MAGIC);
            2_u16.put(&mut old);
            s.put(&mut old);
            s.daily_started_on.put(&mut old);
            checksum(&old).put(&mut old);
            Sim::load_checkpoint(&old).unwrap()
        };
        let mut old = Vec::from(*MAGIC);
        3_u16.put(&mut old);
        classic.put(&mut old);
        classic.daily_started_on.put(&mut old);
        classic.route_fork.progress.put(&mut old);
        checksum(&old).put(&mut old);
        let mut migrated = Sim::load_checkpoint(&old).unwrap();
        assert!(migrated.feats.incomplete && migrated.feats.wave.incomplete);
        migrated.feats = classic.feats;
        for (m, c) in migrated
            .world_props
            .props
            .iter_mut()
            .zip(classic.world_props.props.iter())
        {
            *m = *c;
        }
        migrated.world_props.zones = classic.world_props.zones;
        assert_eq!(bytes(&migrated), bytes(&classic));

        let mut continued = v2(&classic);
        assert_eq!(continued.route_fork.progress.kills(), 1);
        continued.enemies[0].hp = Fixed::ZERO;
        continued.reap_enemies();
        continued.update_route_fork(FIXED_DT);
        assert!(continued.route_fork.bounty_done);
        classic.end_wave();
        assert_eq!(v2(&classic).route_fork.progress.kills(), 0);
    }

    #[test]
    fn architect_pair_keeps_phase_price_and_random_stream_until_an_explicit_reroll() {
        let mut sim = run(RunMode::Tower);
        sim.config.character = CharacterId::Ranger;
        sim.tainted = true;
        sim.world_props.clear();
        let (x, y) = (sim.player.x, sim.player.y);
        let period = Fixed::from_ratio(3, 2);
        for (room, offer) in [
            OfferKind::Item(ItemId::LifeStone, 4),
            OfferKind::Weapon(WeaponId::Missile, 3),
            OfferKind::Middleware(MiddlewareId::BountyHook, 2),
            OfferKind::ActiveArtifact(ActiveArtifactId::VoidProjector),
        ]
        .into_iter()
        .enumerate()
        {
            assert!(sim.spawn_pedestal(offer, x, y, 37, room as u8, false, false));
        }
        let initial = sim.world_props.pedestals;
        sim.update_tainted(period - Fixed::HALF);
        sim = resume(&sim);
        assert_eq!(sim.world_props.pedestals, initial);
        sim.update_tainted(Fixed::HALF);
        for (old, ped) in initial.iter().zip(&sim.world_props.pedestals).take(4) {
            assert_eq!(ped.alternate, Some(old.kind));
            assert_ne!(ped.kind, old.kind);
            assert_eq!(ped.price, 37);
            assert_eq!(
                shop::offer_effective_tier(ped.kind),
                shop::offer_effective_tier(old.kind)
            );
        }
        let once = bytes(&sim);
        sim = resume(&sim);
        for _ in 0..10 {
            sim.update_tainted(period);
            sim.update_tainted(period);
        }
        assert_eq!(
            bytes(&sim),
            once,
            "steady swaps must not redraw from either RNG"
        );
        let other = sim.world_props.pedestals[0];
        assert_eq!(sim.reroll_room_pedestals(1), 1);
        assert_eq!(sim.world_props.pedestals[0], other);
        let rolled = sim.world_props.pedestals[1].kind;
        assert!(sim.world_props.pedestals[1].alternate.is_none());
        sim.update_tainted(period);
        assert_eq!(sim.world_props.pedestals[1].alternate, Some(rolled));
        sim.world_props.pedestals[1].active = false;
        assert!(sim.spawn_pedestal(initial[0].kind, x, y, 0, 0, false, false));
        assert!(sim.world_props.pedestals[1].alternate.is_none());
        sim.update_tainted(period);
        sim = resume(&sim);
        assert_eq!(
            sim.world_props.pedestals[1].alternate,
            Some(initial[0].kind)
        );
    }

    #[test]
    fn architect_v5_recovers_only_unclaimed_damaged_twins() {
        let mut sim = run(RunMode::Classic);
        sim.wave = 11;
        sim.config.character = CharacterId::Ranger;
        sim.tainted = true;
        sim.route_fork.progress.enabled = true;
        sim.route_fork.active = RouteForkKind::DoubleTrouble;
        sim.route_fork.double_done = true;
        let (x, y) = (sim.player.x, sim.player.y);
        let broken = OfferKind::Weapon(WeaponId::ShortClub, 2);
        let preserved = OfferKind::Item(ItemId::LifeStone, 4);
        assert!(sim.spawn_pedestal(broken, x, y, 0, 0, false, true));
        assert!(sim.spawn_pedestal(preserved, x, y, 0, 0, false, true));
        assert!(sim.spawn_pedestal(broken, x, y, 0, 0, false, false));
        assert!(sim.spawn_pedestal(broken, x, y, 0, 0, false, true));
        sim.world_props.pedestals[3].active = false;
        let mut old = Vec::from(*MAGIC);
        5_u16.put(&mut old);
        sim.put(&mut old);
        sim.daily_started_on.put(&mut old);
        sim.route_fork.progress.put(&mut old);
        sim.feats.put(&mut old);
        checksum(&old).put(&mut old);
        let mut restored = Sim::load_checkpoint(&old).unwrap();
        assert!(restored.is_twin_drop(0));
        assert_eq!(restored.world_props.pedestals[1].kind, preserved);
        assert_eq!(restored.world_props.pedestals[2].kind, broken);
        assert!(!restored.world_props.pedestals[3].active);
        restored = resume(&restored);
        restored.apply_active_route_fork_reward();
        restored.apply_active_route_fork_reward();
        assert_eq!(restored.items.len(), 2);
        assert!(restored.items.iter().all(|it| it.tier == 4));
        assert!(restored.world_props.pedestals[2].active);
    }

    #[test]
    fn v4_partial_runs_keep_evidence_without_inventing_perfect_history() {
        let mut original = run(RunMode::Tower);
        original.enter_tower_floor(4, 0);
        original.debt.collectors_defeated = 1;
        original.debt.pct = 8;
        original.meta.record_item(ItemId::Disclaimer, 4);
        assert_eq!(original.meta.encode()[0], 8);
        let encode_v4 = |s: &Sim| {
            let mut old = Vec::from(*MAGIC);
            4_u16.put(&mut old);
            s.put(&mut old);
            s.daily_started_on.put(&mut old);
            s.route_fork.progress.put(&mut old);
            checksum(&old).put(&mut old);
            Sim::load_checkpoint(&old).unwrap()
        };
        let loaded = encode_v4(&original);
        assert!(!loaded.debt_history_complete());
        assert_eq!(loaded.peak_debt(), 100);
        assert_eq!(loaded.meta, original.meta);
        original.debt.collectors_defeated = 0;
        let mut sim = resume(&encode_v4(&original));
        assert_eq!((sim.peak_debt(), sim.debt.pct), (8, 8));
        let ri = sim
            .tower
            .rooms
            .iter()
            .position(|r| r.kind == RoomKind::BossHall)
            .unwrap();
        sim.tower.active_combat_room = Some(ri as u8);
        sim.tower.rooms[ri].combat_waves_left = 0;
        sim.update_tower(FIXED_DT);
        assert!(sim.take_tower_elevator(false));
        assert_ne!(sim.evaluate_ending(), EndingId::ZenSlacker);
        sim.settle_meta();
        for id in [65, 90, 107, 108, 116, 119, 120] {
            assert!(!sim.meta.ach_done(id), "{id}");
        }
        let mut classic = encode_v4(&run(RunMode::Classic));
        classic.finish_encounter();
        assert_eq!(classic.feats.hitless, 0);
        classic.finish_encounter();
        assert_eq!(classic.feats.hitless, 1);
        classic.feats.peak_debt = 101;
        assert!(!classic.save_checkpoint(&mut Vec::new()));
        classic.feats.peak_debt = 0;
        classic.feats.stock_count = 11;
        assert!(!classic.save_checkpoint(&mut Vec::new()));
    }

    #[test]
    fn old_runs_remain_loadable_and_daily_scores_stay_on_the_attempt_day() {
        let mut old = Vec::new();
        old.extend_from_slice(MAGIC);
        1_u16.put(&mut old);
        let classic = run(RunMode::Classic);
        classic.put(&mut old);
        checksum(&old).put(&mut old);
        let mut migrated = Sim::load_checkpoint(&old).unwrap();
        assert!(migrated.feats.incomplete && migrated.feats.wave.incomplete);
        migrated.feats = classic.feats;
        for (m, c) in migrated
            .world_props
            .props
            .iter_mut()
            .zip(classic.world_props.props.iter())
        {
            *m = *c;
        }
        migrated.world_props.zones = classic.world_props.zones;
        assert_eq!(bytes(&migrated), bytes(&classic));

        let day = 20_261_213;
        let daily = Sim::new_daily(day);
        let mut continued = resume(&daily);
        assert_eq!(continued.daily_started_on, Some(day));
        continued.phase = Phase::Victory;
        continued.settle_meta();
        assert!(continued.meta.daily_cleared_on(day));
        assert!(continued.meta.daily_best_on(day) > 0);
        assert_eq!(continued.meta.daily_best_on(day + 1), 0);
    }

    #[test]
    fn rejects_damage_unknown_versions_invalid_indices_and_finished_runs() {
        let mut game = run(RunMode::Tower);
        let mut data = bytes(&game);
        let end = data.len() - 8;
        for n in [0, 3, 7, 10, 100, end - 1, end, end + 7] {
            assert!(Sim::load_checkpoint(&data[..n]).is_none());
        }
        data[88] ^= 1;
        assert!(Sim::load_checkpoint(&data).is_none());
        data[4] = 255;
        let check = checksum(&data[..end]);
        data[end..].copy_from_slice(&check.to_le_bytes());
        assert!(Sim::load_checkpoint(&data).is_none());
        assert!(<Vec<Enemy>>::get(&mut &[255, 255, 255, 255][..]).is_none());
        assert!(WeaponId::get(&mut &[255, 255][..]).is_none());
        assert!(ProjStyle::get(&mut &[255][..]).is_none());
        game.tower.current_room = 255;
        assert!(!game.save_checkpoint(&mut data));
        game.tower.current_room = 0;
        game.active.revert_idx = 5;
        assert!(!game.save_checkpoint(&mut data));
        game.active.revert_idx = 0;
        game.boss_arena.collector_countdown = boss_ai::AUDIT_DELAY + Fixed::ONE;
        assert!(!game.save_checkpoint(&mut data));
        game.boss_arena.collector_countdown = Fixed::ZERO;
        game.boss_arena.locked_slot_timer = -Fixed::ONE;
        assert!(!game.save_checkpoint(&mut data));
        game.boss_arena.locked_slot_timer = Fixed::ZERO;
        game.phase = Phase::Defeat;
        assert!(!game.save_checkpoint(&mut data));
    }

    #[test]
    fn v17_roundtrips_512_props_and_floor_zones_and_loads_v16_checkpoints() {
        let mut s = run(RunMode::Tower);
        s.world_props.clear();
        // Populate past the old 256-prop boundary to exercise slots 256..512.
        for (i, slot) in s.world_props.props.iter_mut().enumerate().take(385) {
            *slot = Prop {
                active: i == 10 || i == 255 || i == 384,
                kind: PropKind::CubicleDesk,
                x: Fixed::from_int(300 + (i as i32 % 10) * 12),
                y: Fixed::from_int(300 + (i as i32 / 10) * 12),
                radius: Fixed::from_int(18),
                hp: Fixed::from_int(40),
                max_hp: Fixed::from_int(40),
                timer: Fixed::ZERO,
                room_id: 0,
                hits: 0,
                facing: ((i % 4) + 1) as u8,
            };
        }
        assert!(s.add_floor_zone(FloorZoneKind::CarpetWork, 0, 120, 140, 240, 120));
        assert!(s.add_floor_zone(FloorZoneKind::ColdAisle, 2, 420, 220, 180, 60));

        let loaded = resume(&s);
        assert!(loaded.world_props.props[384].active);
        assert_eq!(loaded.world_props.props[384].facing, 1);
        assert_eq!(loaded.world_props.zones[0].kind, FloorZoneKind::CarpetWork);
        assert_eq!(loaded.world_props.zones[0].w, 240);
        assert_eq!(loaded.world_props.zones[1].kind, FloorZoneKind::ColdAisle);
        assert_eq!(loaded.world_props.zones[1].room_id, 2);

        // Truncate v17 tail back to v16 format and verify backward compatibility.
        let mut s16 = run(RunMode::Classic);
        s16.world_props.clear();
        s16.world_props.props[200] = Prop {
            active: true,
            kind: PropKind::ConferenceTable,
            x: Fixed::from_int(500),
            y: Fixed::from_int(500),
            radius: Fixed::from_int(22),
            hp: Fixed::from_int(55),
            max_hp: Fixed::from_int(55),
            timer: Fixed::ZERO,
            room_id: 0,
            hits: 0,
            facing: 3,
        };
        let mut saved = bytes(&s16);
        let mut v17_tail = Vec::new();
        for prop in &s16.world_props.props[V16_MAX_PROPS..] {
            prop.put(&mut v17_tail);
            prop.facing.put(&mut v17_tail);
        }
        for z in &s16.world_props.zones[..V17_MAX_FLOOR_ZONES] {
            z.put(&mut v17_tail);
        }
        s16.boss_arena.nasdaq_bull.put(&mut v17_tail);
        s16.boss_arena.tether_cd.put(&mut v17_tail);
        s16.boss_arena.pie_angle.put(&mut v17_tail);
        s16.boss_arena.step_tick_cd.put(&mut v17_tail);
        for z in &s16.world_props.zones[V17_MAX_FLOOR_ZONES..] {
            z.put(&mut v17_tail);
        }
        s16.world_props.scavenge.put(&mut v17_tail);
        for e in &s16.enemies {
            e.prop_ambush.put(&mut v17_tail);
        }
        for h in &s16.hazards {
            h.prop_ambush.put(&mut v17_tail);
        }
        put_v21_tail(&s16, &mut v17_tail);
        saved.truncate(saved.len() - v17_tail.len() - 8);
        saved[MAGIC.len()..MAGIC.len() + 2].copy_from_slice(&16u16.to_le_bytes());
        checksum(&saved).put(&mut saved);
        let from_v16 = Sim::load_checkpoint(&saved).expect("v16 checkpoint must load");
        assert!(from_v16.world_props.props[200].active);
        assert_eq!(from_v16.world_props.props[200].facing, 3);
        assert!(!from_v16.world_props.zones[0].active);

        // Also verify v15 (128-prop legacy layout) backward compatibility!
        let mut s15 = run(RunMode::Classic);
        s15.world_props.clear();
        s15.world_props.props[42] = Prop {
            active: true,
            kind: PropKind::CubicleDesk,
            x: Fixed::from_int(420),
            y: Fixed::from_int(380),
            radius: Fixed::from_int(18),
            hp: Fixed::from_int(40),
            max_hp: Fixed::from_int(40),
            timer: Fixed::ZERO,
            room_id: 0,
            hits: 0,
            facing: 0,
        };
        let mut saved15 = bytes(&s15);
        let mut v16_plus_tail = Vec::new();
        for prop in &s15.world_props.props[LEGACY_MAX_PROPS..V16_MAX_PROPS] {
            prop.put(&mut v16_plus_tail);
        }
        for prop in &s15.world_props.props[..V16_MAX_PROPS] {
            prop.facing.put(&mut v16_plus_tail);
        }
        for prop in &s15.world_props.props[V16_MAX_PROPS..] {
            prop.put(&mut v16_plus_tail);
            prop.facing.put(&mut v16_plus_tail);
        }
        for z in &s15.world_props.zones[..V17_MAX_FLOOR_ZONES] {
            z.put(&mut v16_plus_tail);
        }
        s15.boss_arena.nasdaq_bull.put(&mut v16_plus_tail);
        s15.boss_arena.tether_cd.put(&mut v16_plus_tail);
        s15.boss_arena.pie_angle.put(&mut v16_plus_tail);
        s15.boss_arena.step_tick_cd.put(&mut v16_plus_tail);
        for z in &s15.world_props.zones[V17_MAX_FLOOR_ZONES..] {
            z.put(&mut v16_plus_tail);
        }
        s15.world_props.scavenge.put(&mut v16_plus_tail);
        for e in &s15.enemies {
            e.prop_ambush.put(&mut v16_plus_tail);
        }
        for h in &s15.hazards {
            h.prop_ambush.put(&mut v16_plus_tail);
        }
        put_v21_tail(&s15, &mut v16_plus_tail);
        saved15.truncate(saved15.len() - v16_plus_tail.len() - 8);
        saved15[MAGIC.len()..MAGIC.len() + 2].copy_from_slice(&15u16.to_le_bytes());
        checksum(&saved15).put(&mut saved15);
        let from_v15 = Sim::load_checkpoint(&saved15).expect("v15 (128-prop) checkpoint must load");
        assert!(from_v15.world_props.props[42].active);
        assert_eq!(from_v15.world_props.props[42].kind, PropKind::CubicleDesk);
        assert!(!from_v15.world_props.props[200].active);
        assert!(!from_v15.world_props.zones[0].active);
    }

    #[test]
    fn v18_roundtrips_meme_bosses_nodes_and_loads_v17_checkpoints() {
        let mut s = run(RunMode::Classic);
        s.spawn_enemy(
            EnemyId::KunIdol,
            Fixed::from_int(500),
            Fixed::from_int(400),
            false,
        );
        s.spawn_enemy(
            EnemyId::MilkFrogKing,
            Fixed::from_int(700),
            Fixed::from_int(400),
            false,
        );
        s.spawn_enemy(
            EnemyId::PieChartOverlord,
            Fixed::from_int(900),
            Fixed::from_int(400),
            false,
        );
        s.boss_arena.nodes[0] = BossNode {
            active: true,
            kind: BossNodeKind::GoldenBall,
            x: Fixed::from_int(520),
            y: Fixed::from_int(420),
            radius: Fixed::from_int(22),
            hp: Fixed::from_int(30),
            max_hp: Fixed::from_int(42),
            timer: Fixed::from_int(9),
            aux: Fixed::from_ratio(3, 2),
        };
        s.boss_arena.nodes[1] = BossNode {
            active: true,
            kind: BossNodeKind::FrogTotem,
            x: Fixed::from_int(720),
            y: Fixed::from_int(420),
            radius: Fixed::from_int(24),
            hp: Fixed::from_int(52),
            max_hp: Fixed::from_int(52),
            timer: Fixed::ZERO,
            aux: Fixed::ONE,
        };
        s.boss_arena.nodes[2] = BossNode {
            active: true,
            kind: BossNodeKind::PieSlice,
            x: Fixed::from_int(920),
            y: Fixed::from_int(420),
            radius: Fixed::from_int(23),
            hp: Fixed::from_int(46),
            max_hp: Fixed::from_int(46),
            timer: Fixed::from_int(3),
            aux: Fixed::from_int(2),
        };
        s.boss_arena.nasdaq_bull = false;
        s.boss_arena.tether_cd = Fixed::from_ratio(1, 2);
        s.boss_arena.pie_angle = Fixed::from_ratio(5, 4);
        s.boss_arena.step_tick_cd = Fixed::from_ratio(3, 4);

        let loaded = resume(&s);
        assert_eq!(loaded.enemies[0].kind, EnemyId::KunIdol);
        assert_eq!(loaded.enemies[1].kind, EnemyId::MilkFrogKing);
        assert_eq!(loaded.enemies[2].kind, EnemyId::PieChartOverlord);
        assert_eq!(loaded.boss_arena.nodes[0].kind, BossNodeKind::GoldenBall);
        assert_eq!(loaded.boss_arena.nodes[1].kind, BossNodeKind::FrogTotem);
        assert_eq!(loaded.boss_arena.nodes[2].kind, BossNodeKind::PieSlice);
        assert!(!loaded.boss_arena.nasdaq_bull);
        assert_eq!(loaded.boss_arena.tether_cd, Fixed::from_ratio(1, 2));
        assert_eq!(loaded.boss_arena.pie_angle, Fixed::from_ratio(5, 4));
        assert_eq!(loaded.boss_arena.step_tick_cd, Fixed::from_ratio(3, 4));

        // Verify v17 backward compatibility by stripping v18+v19 tail, plus v19 64-zone roundtrip!
        let mut s17 = run(RunMode::Classic);
        let mut saved = bytes(&s17);
        let mut v18_tail = Vec::new();
        s17.boss_arena.nasdaq_bull.put(&mut v18_tail);
        s17.boss_arena.tether_cd.put(&mut v18_tail);
        s17.boss_arena.pie_angle.put(&mut v18_tail);
        s17.boss_arena.step_tick_cd.put(&mut v18_tail);
        for z in &s17.world_props.zones[V17_MAX_FLOOR_ZONES..] {
            z.put(&mut v18_tail);
        }
        s17.world_props.scavenge.put(&mut v18_tail);
        for e in &s17.enemies {
            e.prop_ambush.put(&mut v18_tail);
        }
        for h in &s17.hazards {
            h.prop_ambush.put(&mut v18_tail);
        }
        put_v21_tail(&s17, &mut v18_tail);
        saved.truncate(saved.len() - v18_tail.len() - 8);
        saved[MAGIC.len()..MAGIC.len() + 2].copy_from_slice(&17u16.to_le_bytes());
        checksum(&saved).put(&mut saved);
        let from_v17 = Sim::load_checkpoint(&saved).expect("v17 checkpoint must load");
        assert!(from_v17.boss_arena.nasdaq_bull);
        assert_eq!(from_v17.boss_arena.pie_angle, Fixed::ZERO);
        s17.boss_arena.nasdaq_bull = true;
        assert_eq!(bytes(&from_v17), bytes(&s17));

        // Verify v19 high-index FloorZone (slot 48 >= 32) roundtrips cleanly!
        let mut s19 = run(RunMode::Tower);
        s19.world_props.clear();
        for i in 0..49 {
            assert!(s19.add_floor_zone(
                FloorZoneKind::CarpetWork,
                (i % 12) as u8,
                100 + i * 4,
                100,
                64,
                48,
            ));
        }
        let loaded19 = resume(&s19);
        assert!(loaded19.world_props.zones[48].active);
        assert_eq!(loaded19.world_props.zones[48].x, 100 + 48 * 4);
    }

    #[test]
    fn v20_roundtrips_scavenge_budget_and_prop_ambush_and_loads_v19_checkpoints() {
        let mut s = run(RunMode::Tower);
        let (px, py) = (s.player.x, s.player.y);
        s.world_props.scavenge = ScavengeBudget {
            materials: 27,
            gear_drops: 1,
            recovery_drops: 2,
            ambushes: 3,
        };
        let u1 = s.spawn_enemy(EnemyId::MilkFrog, px, py, true);
        let u2 = s.spawn_enemy(EnemyId::Swarm, px, py, false);
        s.enemies
            .iter_mut()
            .find(|e| e.uid == u1)
            .unwrap()
            .prop_ambush = true;
        s.enemies
            .iter_mut()
            .find(|e| e.uid == u2)
            .unwrap()
            .prop_ambush = false;
        s.add_hazard(Hazard {
            x: px,
            y: py,
            radius: Fixed::from_int(22),
            delay: PROP_AMBUSH_DELAY,
            total: PROP_AMBUSH_DELAY,
            damage: Fixed::ZERO,
            kind: HazardKind::Spawn(EnemyId::Capybara, true),
            sky: None,
            palm: false,
            prop_ambush: true,
        });
        s.add_hazard(Hazard {
            x: px,
            y: py,
            radius: Fixed::from_int(18),
            delay: Fixed::ONE,
            total: Fixed::ONE,
            damage: Fixed::ZERO,
            kind: HazardKind::Spawn(EnemyId::Chaser, false),
            sky: None,
            palm: false,
            prop_ambush: false,
        });

        let loaded = resume(&s);
        assert_eq!(loaded.world_props.scavenge, s.world_props.scavenge);
        assert!(loaded.enemies[0].prop_ambush);
        assert!(!loaded.enemies[1].prop_ambush);
        assert!(loaded.hazards[0].prop_ambush);
        assert!(!loaded.hazards[1].prop_ambush);

        // Strip the v20 tail and rewrite header version to 19 -> must load cleanly with defaults.
        let mut saved19 = bytes(&s);
        let mut v20_tail = Vec::new();
        s.world_props.scavenge.put(&mut v20_tail);
        for e in &s.enemies {
            e.prop_ambush.put(&mut v20_tail);
        }
        for h in &s.hazards {
            h.prop_ambush.put(&mut v20_tail);
        }
        put_v21_tail(&s, &mut v20_tail);
        saved19.truncate(saved19.len() - v20_tail.len() - 8);
        saved19[MAGIC.len()..MAGIC.len() + 2].copy_from_slice(&19u16.to_le_bytes());
        checksum(&saved19).put(&mut saved19);
        let from_v19 = Sim::load_checkpoint(&saved19).expect("v19 checkpoint must load cleanly");
        assert_eq!(from_v19.world_props.scavenge, ScavengeBudget::default());
        assert!(from_v19.enemies.iter().all(|e| !e.prop_ambush));
        assert!(from_v19.hazards.iter().all(|h| !h.prop_ambush));
    }

    #[test]
    fn v21_roundtrips_pie_spotlight_rebound_and_loads_v20_checkpoints() {
        let mut s = run(RunMode::Classic);
        let f = Fixed::from_int;
        s.spawn_enemy(EnemyId::PieChartOverlord, f(760), f(500), false);
        s.boss_arena.pie = BossPieState {
            active: true,
            radius: f(352),
            safe_span_deg: f(70),
            gold_span_deg: f(125),
            active_wedge: 2,
            charge_timer: Fixed::from_ratio(3, 5),
            charge_total: Fixed::from_ratio(11, 10),
            detonate_flash: Fixed::from_ratio(1, 5),
            detonate_wedge: 1,
            coin_drip_cd: Fixed::from_ratio(2, 5),
            gold_buff_active: true,
            cycle_count: 1,
            cycle_cd: Fixed::from_ratio(4, 5),
            slice_rebound_flash: Fixed::from_ratio(3, 10),
            slice_rebound_origin: (f(640), f(410)),
        };
        s.boss_arena.spotlight = BossSpotlight {
            active: true,
            x: f(620),
            y: f(480),
            radius: f(105),
            twin_active: true,
            twin_x: f(980),
            twin_y: f(520),
            phase: Fixed::from_ratio(5, 4),
        };
        s.boss_arena.approval_block_flash = Fixed::from_ratio(1, 4);
        s.boss_arena.kun_rebound_flash = Fixed::from_ratio(3, 10);
        s.boss_arena.kun_rebound_origin = (f(710), f(390));
        s.boss_arena.frog_inhale_timer = Fixed::from_ratio(4, 5);
        s.boss_arena.frog_inhale_total = FROG_INHALE_DURATION;
        s.boss_arena.scope_peel_flash = Fixed::from_ratio(2, 5);
        s.boss_arena.brood_backlash_flash = Fixed::from_ratio(7, 20);
        s.boss_arena.brood_backlash_origin = (f(520), f(430));
        s.boss_arena.cool_quench_flash = Fixed::from_ratio(3, 10);
        s.boss_arena.cryo_shatter_flash = Fixed::from_ratio(1, 2);
        s.boss_arena.cryo_shatter_origin = (f(880), f(540));
        s.boss_arena.pillar_shatter_warn = Fixed::from_ratio(9, 10);
        s.boss_arena.merge_mirror_flash = Fixed::from_ratio(9, 20);
        s.boss_arena.merge_mirror_pos = (f(430), f(610));
        s.boss_arena.lights_on_flash = Fixed::from_ratio(11, 20);
        s.boss_arena.rack_repaired_flash = Fixed::from_ratio(7, 20);
        s.boss_arena.rack_repaired_origin = (f(390), f(310));
        s.boss_arena.planted_swords[0] = PlantedSword {
            active: true,
            x: f(820),
            y: f(440),
            timer: Fixed::from_ratio(11, 10),
            total: PLANTED_SWORD_DURATION,
        };
        s.boss_arena.planted_swords[3] = PlantedSword {
            active: true,
            x: f(620),
            y: f(560),
            timer: Fixed::from_ratio(2, 5),
            total: PLANTED_SWORD_DURATION,
        };
        s.boss_arena.pay_raise_blast_flash = Fixed::from_ratio(2, 5);
        s.boss_arena.pay_raise_blast_origin = (f(770), f(495));
        s.boss_arena.chain_break_flash = Fixed::from_ratio(7, 20);
        s.boss_arena.chain_break_origin = (f(640), f(420));
        s.boss_arena.market_flip_flash = Fixed::from_ratio(2, 5);
        s.boss_arena.glitch_morph_flash = Fixed::from_ratio(3, 10);
        s.boss_arena.void_rifts[0] = VoidRift {
            active: true,
            x: f(580),
            y: f(440),
            radius: VOID_RIFT_RADIUS,
            warn_timer: Fixed::from_ratio(1, 2),
            life: VOID_RIFT_LIFE,
        };
        s.boss_arena.void_rifts[2] = VoidRift {
            active: true,
            x: f(920),
            y: f(560),
            radius: VOID_RIFT_RADIUS,
            warn_timer: Fixed::ZERO,
            life: Fixed::from_int(2),
        };
        s.boss_arena.void_rift_tick_cd = Fixed::from_ratio(1, 5);
        s.boss_arena.sql_grid = SqlGridLock {
            active: true,
            horizontal: true,
            lanes: [f(200), f(500), f(800)],
            lane_count: 3,
            half_width: SQL_GRID_HALF_WIDTH,
            warn_timer: Fixed::from_ratio(3, 5),
            warn_total: SQL_GRID_WARN,
            fire_flash: Fixed::from_ratio(1, 5),
        };
        s.boss_arena.shard_break_flash = Fixed::from_ratio(7, 20);
        s.boss_arena.shard_break_origin = (f(860), f(480));
        s.spawn_enemy_boomerang_cleaver(f(700), f(500), Fixed::ZERO, f(380), f(14), 1);
        s.spawn_enemy_shot(f(820), f(440), Fixed::PI, f(460), f(16), ProjStyle::Sword);

        let loaded = resume(&s);
        assert_eq!(loaded.boss_arena.pie, s.boss_arena.pie);
        assert_eq!(loaded.boss_arena.spotlight, s.boss_arena.spotlight);
        assert_eq!(
            loaded.boss_arena.approval_block_flash,
            s.boss_arena.approval_block_flash
        );
        assert_eq!(
            loaded.boss_arena.kun_rebound_flash,
            s.boss_arena.kun_rebound_flash
        );
        assert_eq!(
            loaded.boss_arena.kun_rebound_origin,
            s.boss_arena.kun_rebound_origin
        );
        assert_eq!(
            loaded.boss_arena.frog_inhale_timer,
            s.boss_arena.frog_inhale_timer
        );
        assert_eq!(
            loaded.boss_arena.frog_inhale_total,
            s.boss_arena.frog_inhale_total
        );
        assert_eq!(
            loaded.boss_arena.scope_peel_flash,
            s.boss_arena.scope_peel_flash
        );
        assert_eq!(
            loaded.boss_arena.brood_backlash_flash,
            s.boss_arena.brood_backlash_flash
        );
        assert_eq!(
            loaded.boss_arena.brood_backlash_origin,
            s.boss_arena.brood_backlash_origin
        );
        assert_eq!(
            loaded.boss_arena.cool_quench_flash,
            s.boss_arena.cool_quench_flash
        );
        assert_eq!(
            loaded.boss_arena.cryo_shatter_flash,
            s.boss_arena.cryo_shatter_flash
        );
        assert_eq!(
            loaded.boss_arena.cryo_shatter_origin,
            s.boss_arena.cryo_shatter_origin
        );
        assert_eq!(
            loaded.boss_arena.pillar_shatter_warn,
            s.boss_arena.pillar_shatter_warn
        );
        assert_eq!(
            loaded.boss_arena.merge_mirror_flash,
            s.boss_arena.merge_mirror_flash
        );
        assert_eq!(
            loaded.boss_arena.merge_mirror_pos,
            s.boss_arena.merge_mirror_pos
        );
        assert_eq!(
            loaded.boss_arena.lights_on_flash,
            s.boss_arena.lights_on_flash
        );
        assert_eq!(
            loaded.boss_arena.rack_repaired_flash,
            s.boss_arena.rack_repaired_flash
        );
        assert_eq!(
            loaded.boss_arena.rack_repaired_origin,
            s.boss_arena.rack_repaired_origin
        );
        assert_eq!(
            loaded.boss_arena.planted_swords,
            s.boss_arena.planted_swords
        );
        assert_eq!(
            loaded.boss_arena.pay_raise_blast_flash,
            s.boss_arena.pay_raise_blast_flash
        );
        assert_eq!(
            loaded.boss_arena.pay_raise_blast_origin,
            s.boss_arena.pay_raise_blast_origin
        );
        assert_eq!(
            loaded.boss_arena.chain_break_flash,
            s.boss_arena.chain_break_flash
        );
        assert_eq!(
            loaded.boss_arena.chain_break_origin,
            s.boss_arena.chain_break_origin
        );
        assert_eq!(
            loaded.boss_arena.market_flip_flash,
            s.boss_arena.market_flip_flash
        );
        assert_eq!(
            loaded.boss_arena.glitch_morph_flash,
            s.boss_arena.glitch_morph_flash
        );
        assert_eq!(loaded.boss_arena.void_rifts, s.boss_arena.void_rifts);
        assert_eq!(
            loaded.boss_arena.void_rift_tick_cd,
            s.boss_arena.void_rift_tick_cd
        );
        assert_eq!(loaded.boss_arena.sql_grid, s.boss_arena.sql_grid);
        assert_eq!(
            loaded.boss_arena.shard_break_flash,
            s.boss_arena.shard_break_flash
        );
        assert_eq!(
            loaded.boss_arena.shard_break_origin,
            s.boss_arena.shard_break_origin
        );
        assert!(
            loaded
                .projectiles
                .iter()
                .any(|p| !p.from_player && p.style == ProjStyle::Cleaver)
        );
        assert!(
            loaded
                .projectiles
                .iter()
                .any(|p| !p.from_player && p.style == ProjStyle::Sword)
        );

        // Strip v21 tail from a v20-compatible state (no Cleaver/Sword styles) and verify v20 loads cleanly!
        let mut s20 = run(RunMode::Classic);
        s20.boss_arena.pie = s.boss_arena.pie;
        s20.boss_arena.spotlight = s.boss_arena.spotlight;
        s20.boss_arena.approval_block_flash = Fixed::from_ratio(1, 5);
        s20.boss_arena.frog_inhale_timer = Fixed::from_ratio(1, 2);
        s20.boss_arena.scope_peel_flash = Fixed::from_ratio(1, 4);
        s20.boss_arena.brood_backlash_flash = Fixed::from_ratio(1, 4);
        s20.boss_arena.cool_quench_flash = Fixed::from_ratio(1, 4);
        s20.boss_arena.cryo_shatter_flash = Fixed::from_ratio(1, 4);
        s20.boss_arena.pillar_shatter_warn = Fixed::from_ratio(1, 2);
        s20.boss_arena.merge_mirror_flash = Fixed::from_ratio(1, 4);
        s20.boss_arena.lights_on_flash = Fixed::from_ratio(1, 4);
        s20.boss_arena.rack_repaired_flash = Fixed::from_ratio(1, 4);
        s20.boss_arena.planted_swords[0] = s.boss_arena.planted_swords[0];
        s20.boss_arena.pay_raise_blast_flash = Fixed::from_ratio(1, 4);
        s20.boss_arena.chain_break_flash = Fixed::from_ratio(1, 4);
        s20.boss_arena.market_flip_flash = Fixed::from_ratio(1, 4);
        s20.boss_arena.glitch_morph_flash = Fixed::from_ratio(1, 4);
        s20.boss_arena.void_rifts[0] = s.boss_arena.void_rifts[0];
        s20.boss_arena.void_rift_tick_cd = Fixed::from_ratio(1, 5);
        s20.boss_arena.sql_grid = s.boss_arena.sql_grid;
        s20.boss_arena.shard_break_flash = Fixed::from_ratio(1, 4);
        let mut saved20 = bytes(&s20);
        let mut v21_tail = Vec::new();
        put_v21_tail(&s20, &mut v21_tail);
        saved20.truncate(saved20.len() - v21_tail.len() - 8);
        saved20[MAGIC.len()..MAGIC.len() + 2].copy_from_slice(&20u16.to_le_bytes());
        checksum(&saved20).put(&mut saved20);
        let from_v20 = Sim::load_checkpoint(&saved20).expect("v20 checkpoint must load cleanly");
        assert_eq!(from_v20.boss_arena.pie, BossPieState::default());
        assert_eq!(from_v20.boss_arena.spotlight, BossSpotlight::default());
        assert_eq!(from_v20.boss_arena.approval_block_flash, Fixed::ZERO);
        assert_eq!(from_v20.boss_arena.frog_inhale_timer, Fixed::ZERO);
        assert_eq!(from_v20.boss_arena.frog_inhale_total, Fixed::ZERO);
        assert_eq!(from_v20.boss_arena.scope_peel_flash, Fixed::ZERO);
        assert_eq!(from_v20.boss_arena.brood_backlash_flash, Fixed::ZERO);
        assert_eq!(
            from_v20.boss_arena.brood_backlash_origin,
            (Fixed::ZERO, Fixed::ZERO)
        );
        assert_eq!(from_v20.boss_arena.cool_quench_flash, Fixed::ZERO);
        assert_eq!(from_v20.boss_arena.cryo_shatter_flash, Fixed::ZERO);
        assert_eq!(
            from_v20.boss_arena.cryo_shatter_origin,
            (Fixed::ZERO, Fixed::ZERO)
        );
        assert_eq!(from_v20.boss_arena.pillar_shatter_warn, Fixed::ZERO);
        assert_eq!(from_v20.boss_arena.merge_mirror_flash, Fixed::ZERO);
        assert_eq!(
            from_v20.boss_arena.merge_mirror_pos,
            (Fixed::ZERO, Fixed::ZERO)
        );
        assert_eq!(from_v20.boss_arena.lights_on_flash, Fixed::ZERO);
        assert_eq!(from_v20.boss_arena.rack_repaired_flash, Fixed::ZERO);
        assert_eq!(
            from_v20.boss_arena.rack_repaired_origin,
            (Fixed::ZERO, Fixed::ZERO)
        );
        assert_eq!(
            from_v20.boss_arena.planted_swords,
            [PlantedSword::default(); MAX_PLANTED_SWORDS]
        );
        assert_eq!(from_v20.boss_arena.pay_raise_blast_flash, Fixed::ZERO);
        assert_eq!(
            from_v20.boss_arena.pay_raise_blast_origin,
            (Fixed::ZERO, Fixed::ZERO)
        );
        assert_eq!(from_v20.boss_arena.chain_break_flash, Fixed::ZERO);
        assert_eq!(
            from_v20.boss_arena.chain_break_origin,
            (Fixed::ZERO, Fixed::ZERO)
        );
        assert_eq!(from_v20.boss_arena.market_flip_flash, Fixed::ZERO);
        assert_eq!(from_v20.boss_arena.glitch_morph_flash, Fixed::ZERO);
        assert_eq!(
            from_v20.boss_arena.void_rifts,
            [VoidRift::default(); MAX_VOID_RIFTS]
        );
        assert_eq!(from_v20.boss_arena.void_rift_tick_cd, Fixed::ZERO);
        assert_eq!(from_v20.boss_arena.sql_grid, SqlGridLock::default());
        assert_eq!(from_v20.boss_arena.shard_break_flash, Fixed::ZERO);
        assert_eq!(
            from_v20.boss_arena.shard_break_origin,
            (Fixed::ZERO, Fixed::ZERO)
        );
    }

    #[test]
    fn v22_roundtrips_custom_seed_ledger_slots_and_loads_v21_checkpoints() {
        let mut s = run(RunMode::Tower);
        s.custom_seed = true;
        s.last_hit_slot = NO_RING_SLOT;
        s.damage_ledger.slot_total = [1024, 2048, 0, 512, 0, 256];
        s.damage_ledger.slot_encounter = [256, 512, 0, 128, 0, 64];
        s.damage_ledger.other_total = 4096;
        s.damage_ledger.other_encounter = 768;
        s.damage_ledger.encounter_time = Fixed::from_ratio(35, 10);
        s.spawn_black_hole(s.player.x, s.player.y, Fixed::from_int(25), Some(3));
        s.spawn_black_hole(s.player.x, s.player.y, Fixed::from_int(20), None);
        s.spawn_enemy(
            EnemyId::Swarm,
            s.player.x + Fixed::from_int(60),
            s.player.y,
            false,
        );
        s.enemies[0].burn_slot = 2;
        s.spawn_enemy_shot(
            s.player.x + Fixed::from_int(80),
            s.player.y,
            Fixed::PI,
            Fixed::from_int(120),
            Fixed::from_int(8),
            ProjStyle::Orb,
        );
        assert_eq!(s.projectiles.last().unwrap().slot, NO_RING_SLOT);

        let loaded = resume(&s);
        assert!(loaded.custom_seed);
        assert_eq!(loaded.last_hit_slot, NO_RING_SLOT);
        assert_eq!(loaded.damage_ledger, s.damage_ledger);
        assert_eq!(loaded.black_holes[0].origin_slot, 3);
        assert_eq!(loaded.black_holes[1].origin_slot, NO_RING_SLOT);
        assert_eq!(loaded.enemies[0].burn_slot, 2);
        assert_eq!(loaded.projectiles.last().unwrap().slot, NO_RING_SLOT);

        // Downgrade to v21 by stripping the v22 tail and verify clean load with safe defaults.
        let mut saved21 = bytes(&s);
        let mut v22_tail = Vec::new();
        put_v22_tail(&s, &mut v22_tail);
        saved21.truncate(saved21.len() - v22_tail.len() - 8);
        saved21[MAGIC.len()..MAGIC.len() + 2].copy_from_slice(&21u16.to_le_bytes());
        checksum(&saved21).put(&mut saved21);
        let from_v21 = Sim::load_checkpoint(&saved21).expect("v21 checkpoint must load cleanly");
        assert!(!from_v21.custom_seed);
        assert_eq!(from_v21.damage_ledger, SlotDamageLedger::default());
        assert_eq!(from_v21.black_holes[0].origin_slot, NO_RING_SLOT);
        assert_eq!(from_v21.enemies[0].burn_slot, NO_RING_SLOT);
    }

    #[test]
    fn v23_roundtrips_intern_and_facilities_and_loads_v22_checkpoints() {
        let mut s = run(RunMode::Tower);
        s.enter_tower_floor(2, 0);
        let (px, py) = (s.player.x, s.player.y);
        assert!(s.spawn_prop(
            PropKind::PerformanceRoulette,
            px + Fixed::from_int(80),
            py,
            0
        ));
        assert!(s.spawn_prop(PropKind::RefactorTerminal, px - Fixed::from_int(80), py, 0));
        assert!(s.spawn_prop(PropKind::InternDesk, px, py + Fixed::from_int(80), 0));
        s.intern = InternAlly {
            active: true,
            x: px + Fixed::from_int(24),
            y: py,
            vx: Fixed::from_int(12),
            vy: Fixed::from_int(-8),
            facing: Fixed::HALF,
            hp: Fixed::from_int(75),
            max_hp: Fixed::from_int(90),
            level: 2,
            rooms_cleared: 1,
            shoot_cd: Fixed::from_ratio(2, 5),
            hurt_cd: Fixed::from_ratio(3, 10),
            graduated: false,
        };

        let loaded = resume(&s);
        assert_eq!(loaded.intern, s.intern);
        assert!(
            loaded
                .world_props
                .props
                .iter()
                .any(|p| p.active && p.kind == PropKind::PerformanceRoulette)
        );
        assert!(
            loaded
                .world_props
                .props
                .iter()
                .any(|p| p.active && p.kind == PropKind::RefactorTerminal)
        );
        assert!(
            loaded
                .world_props
                .props
                .iter()
                .any(|p| p.active && p.kind == PropKind::InternDesk)
        );

        // Downgrade to v22 by stripping the 40B v23 intern tail + 17B v24 tail.
        let mut saved22 = bytes(&s);
        let mut v23_tail = Vec::new();
        put_v23_tail(&s, &mut v23_tail);
        assert_eq!(v23_tail.len(), 57);
        saved22.truncate(saved22.len() - v23_tail.len() - 8);
        saved22[MAGIC.len()..MAGIC.len() + 2].copy_from_slice(&22u16.to_le_bytes());
        checksum(&saved22).put(&mut saved22);
        let from_v22 = Sim::load_checkpoint(&saved22).expect("v22 checkpoint must load cleanly");
        assert_eq!(from_v22.intern, InternAlly::default());
        assert_eq!(from_v22.kpi_protocol, KpiProtocol::NONE);
        assert_eq!(from_v22.work_order, WorkOrderState::default());
        assert_eq!(from_v22.endless_floors_cleared, 0);
        assert!(!from_v22.endless_continued);
    }

    #[test]
    fn v24_roundtrips_protocol_work_order_endless_and_loads_v23_checkpoints() {
        let mut s = run(RunMode::Tower);
        s.enter_tower_floor(2, 1);
        s.set_kpi_protocol(KpiProtocol(
            KpiProtocol::OTS_LOCK | KpiProtocol::ELITE_QUOTA | KpiProtocol::GLASS_KPI,
        ));
        let (rcx, rcy) = s.tower.rooms[2].center_world();
        s.work_order = WorkOrderState {
            active: true,
            resolved: false,
            room_id: 2,
            kind: WorkOrderKind::CanaryRollout,
            x: rcx + Fixed::from_int(32),
            y: rcy + Fixed::from_int(24),
            poached_elites: 2,
            canary_mode: 1,
        };
        s.endless_floors_cleared = 5;
        s.endless_continued = true;

        let loaded = resume(&s);
        assert_eq!(loaded.kpi_protocol, s.kpi_protocol);
        assert_eq!(loaded.work_order, s.work_order);
        assert_eq!(loaded.endless_floors_cleared, 5);
        assert!(loaded.endless_continued);

        // Exact 17-byte v24 tail & clean downgrade to v23.
        let mut saved23 = bytes(&s);
        let mut v24_tail = Vec::new();
        put_v24_tail(&s, &mut v24_tail);
        assert_eq!(v24_tail.len(), 17, "v24 tail must be exactly 17 bytes");
        saved23.truncate(saved23.len() - v24_tail.len() - 8);
        saved23[MAGIC.len()..MAGIC.len() + 2].copy_from_slice(&23u16.to_le_bytes());
        checksum(&saved23).put(&mut saved23);
        let from_v23 = Sim::load_checkpoint(&saved23).expect("v23 checkpoint must load cleanly");
        assert_eq!(from_v23.kpi_protocol, KpiProtocol::NONE);
        assert_eq!(from_v23.work_order, WorkOrderState::default());
        assert_eq!(from_v23.endless_floors_cleared, 0);
        assert!(!from_v23.endless_continued);

        // Sandbox runs must NEVER write a checkpoint.
        let sandbox = Sim::new_sandbox(CharacterId::Allrounder, MetaState::default());
        assert!(!sandbox.can_resume());
        assert!(!sandbox.save_checkpoint(&mut Vec::new()));
    }
}
