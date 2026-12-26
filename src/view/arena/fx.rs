//! Long-lived arena effect state. The model ticks this every frame and feeds it
//! simulation events; the fx view draws the pools. Everything is fixed-capacity
//! ring storage — steady-state frames allocate nothing. Simulation numbers enter
//! only through `crate::model::fixed`.

use mirui::prelude::*;
use mirui::types::Fixed64;

use crate::model::fixed;
use crate::sim::{Contact, PickupKind, PropSurpriseKind, SimEvent, Surface};

use super::camera::CameraRig;
use super::impact::{Impacts, Weight};

const SPARKS: usize = 96;
/// Boss spell-card circles (one per live phase announcement).
const SPELLS: usize = 4;
/// Keycap press-down rebounds on hit.
const CAP_HITS: usize = 24;
/// Occasional big Enter-key slams (pure presentation).
const ENTERS: usize = 4;
const RINGS: usize = 24;
const NUMBERS: usize = 48;
const CHAINS: usize = 16;
/// Element / fragment bits: embers, ice shards, mist, kill shards, spawn dust.
const BITS: usize = 160;
/// Melee swing arcs / thrusts / afterimages.
const SWINGS: usize = 24;
/// Death collapses (the stage member is gone the same frame).
const DEATHS: usize = 40;
/// Spawn landings / burrow mounds.
const SPAWNS: usize = 40;
/// Ground residual decals: scorch / frost / electric scars left by impacts.
/// Matches the render path without an arbitrary draw-count cutoff so moving the
/// camera never evicts or pops in/out decals mid-screen.
const DECALS: usize = 32;
/// Exact millisecond lifetime for blast craters (immune to Q24.8 `dt / 6`
/// truncation to zero at 60–240 Hz).
const DECAL_LIFE_MS: u32 = 8_000;
/// 2px footstep / dash / sharp-turn dust puffs kicked up on the floor.
const DUSTS: usize = 48;
/// Spent brass shell casings, keycaps & circuit chips bouncing & resting on the floor.
const CASINGS: usize = 48;
const CASING_LIFE_MS: u32 = 4_800;
/// 3D bouncing voxel debris cubes shattered off office furniture, elites, and bosses.
const DEBRIS: usize = 64;
const DEBRIS_LIFE_MS: u32 = 3_400;
/// Short world-space pixel reaction icon callouts above elemental ground reactions (`0.85s`).
const REACTIONS: usize = 12;
const REACTION_CALLOUT_MS: u32 = 850;
/// Combo heat kill-streak decay window (ms).
const COMBO_DECAY_MS: u32 = 2_600;

/// One 2px pixel dust puff kicked up by sprinting, dashing, or sharp braking.
#[derive(Clone, Copy)]
struct DustPuff {
    x: Fixed,
    z: Fixed,
    y_lift: Fixed,
    vx: Fixed,
    vz: Fixed,
    vy: Fixed,
    life_ms: u32,
    total_ms: u32,
    size_px: u8,
    bright: bool,
}

const DUST_PUFF: DustPuff = DustPuff {
    x: Fixed::ZERO,
    z: Fixed::ZERO,
    y_lift: Fixed::ZERO,
    vx: Fixed::ZERO,
    vz: Fixed::ZERO,
    vy: Fixed::ZERO,
    life_ms: 0,
    total_ms: 1,
    size_px: 2,
    bright: false,
};

/// One spent casing / keycap / chip with 3D ballistic bounce & floor residue.
/// `kind`: 0 brass shell, 1 mechanical keycap, 2 cyber micro-chip, 3 crimson shotgun hull.
#[derive(Clone, Copy)]
struct ShellCasing {
    x: Fixed,
    z: Fixed,
    h: Fixed,
    vx: Fixed,
    vz: Fixed,
    vh: Fixed,
    life_ms: u32,
    kind: u8,
    spin: u8,
}

const SHELL_CASING: ShellCasing = ShellCasing {
    x: Fixed::ZERO,
    z: Fixed::ZERO,
    h: Fixed::ZERO,
    vx: Fixed::ZERO,
    vz: Fixed::ZERO,
    vh: Fixed::ZERO,
    life_ms: 0,
    kind: 0,
    spin: 0,
};

/// One 3D isometric voxel debris block that arcs, tumbles, bounces twice, and
/// rests briefly on the floor after furniture or boss impacts.
#[derive(Clone, Copy)]
struct DebrisCube {
    x: Fixed,
    z: Fixed,
    h: Fixed,
    vx: Fixed,
    vz: Fixed,
    vh: Fixed,
    life_ms: u32,
    size_px: u8,
    color: Color,
    top_color: Color,
}

const DEBRIS_CUBE: DebrisCube = DebrisCube {
    x: Fixed::ZERO,
    z: Fixed::ZERO,
    h: Fixed::ZERO,
    vx: Fixed::ZERO,
    vz: Fixed::ZERO,
    vh: Fixed::ZERO,
    life_ms: 0,
    size_px: 4,
    color: Color::rgb(180, 180, 190),
    top_color: Color::rgb(220, 220, 230),
};

/// World-space pixel icon callout popping above an elemental ground reaction.
/// `kind`: 0 BurningOil, 1 CryoShatter, 2 CoffeeShock, 3 SteamMist, 4 IcedAmericano.
#[derive(Clone, Copy)]
pub(super) struct ReactionCallout {
    pub x: Fixed,
    pub y: Fixed,
    pub kind: u8,
    pub life_ms: u32,
    pub total_ms: u32,
}

const REACTION_CALLOUT: ReactionCallout = ReactionCallout {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    kind: 0,
    life_ms: 0,
    total_ms: REACTION_CALLOUT_MS,
};

/// Decal kinds: 0 scorch, 1 frost, 2 electric.
#[derive(Clone, Copy)]
struct Decal {
    x: Fixed,
    y: Fixed,
    radius: Fixed,
    kind: u8,
    life_ms: u32,
    seed: u32,
}

const DECAL: Decal = Decal {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    radius: Fixed::ZERO,
    kind: 0,
    life_ms: 0,
    seed: 0,
};

/// Bit shapes: 0 ember disc, 1 ice diamond, 2 soft mist, 3 kill shard.
#[derive(Clone, Copy)]
struct Bit {
    x: Fixed,
    y: Fixed,
    vx: Fixed,
    vy: Fixed,
    life: Fixed,
    total: Fixed,
    color: Color,
    shape: u8,
    rot: Fixed,
    friendly: bool,
}

#[derive(Clone, Copy)]
struct Swing {
    x: Fixed,
    y: Fixed,
    aim: Fixed,
    arc: Fixed,
    reach: Fixed,
    thrust: bool,
    wide: bool,
    color: Color,
    life: Fixed,
    total: Fixed,
}

#[derive(Clone, Copy)]
struct Death {
    x: Fixed,
    y: Fixed,
    radius: Fixed,
    color: Color,
    life: Fixed,
    total: Fixed,
    seed: u32,
}

#[derive(Clone, Copy)]
struct Spawn {
    x: Fixed,
    y: Fixed,
    burrow: bool,
    color: Color,
    life: Fixed,
    total: Fixed,
}

#[derive(Clone, Copy)]
struct Spark {
    x: Fixed,
    y: Fixed,
    vx: Fixed,
    vy: Fixed,
    life: Fixed,
    total: Fixed,
    color: Color,
    friendly: bool,
}

#[derive(Clone, Copy)]
struct CapHit {
    x: Fixed,
    y: Fixed,
    life: Fixed,
    total: Fixed,
}

const CAP_HIT: CapHit = CapHit {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    life: Fixed::ZERO,
    total: Fixed::ONE,
};

#[derive(Clone, Copy)]
struct Enter {
    x: Fixed,
    y: Fixed,
    life: Fixed,
    total: Fixed,
}

const ENTER: Enter = Enter {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    life: Fixed::ZERO,
    total: Fixed::ONE,
};

#[derive(Clone, Copy)]
struct Spell {
    kind: crate::data::EnemyId,
    phase: u8,
    life: Fixed,
    total: Fixed,
}

const SPELL: Spell = Spell {
    kind: crate::data::EnemyId::Butcher,
    phase: 0,
    life: Fixed::ZERO,
    total: Fixed::ONE,
};

#[derive(Clone, Copy)]
struct Ring {
    x: Fixed,
    y: Fixed,
    radius: Fixed,
    life: Fixed,
    total: Fixed,
    color: Color,
    /// 0 crisp shockwave ring, 1 screen fault, 2 shout ring, 3 cauldron crash,
    /// 4 match fail, 5 pure neon shockwave, 6 volumetric 8-frame pixel explosion,
    /// 7 cyan diamond shield-shatter shock ring, 8 violet-black implosion vortex ring.
    kind: u8,
    friendly: bool,
}

#[derive(Clone, Copy)]
pub struct Number {
    pub(crate) target: Option<u32>,
    pub x: Fixed,
    pub y: Fixed,
    pub value: i32,
    pub life: Fixed,
    pub total: Fixed,
    pub crit: bool,
    pub heal: bool,
    pub player_hit: bool,
    pub shield_only: bool,
}

#[derive(Clone, Copy)]
struct Chain {
    x0: Fixed,
    y0: Fixed,
    x1: Fixed,
    y1: Fixed,
    life: Fixed,
    friendly: bool,
}

const SPARK: Spark = Spark {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    vx: Fixed::ZERO,
    vy: Fixed::ZERO,
    life: Fixed::ZERO,
    total: Fixed::ONE,
    color: Color::rgb(0, 0, 0),
    friendly: true,
};
const RING: Ring = Ring {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    radius: Fixed::ZERO,
    life: Fixed::ZERO,
    total: Fixed::ONE,
    color: Color::rgb(0, 0, 0),
    kind: 0,
    friendly: true,
};
const NUMBER: Number = Number {
    target: None,
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    value: 0,
    life: Fixed::ZERO,
    total: Fixed::ONE,
    crit: false,
    heal: false,
    player_hit: false,
    shield_only: false,
};
const CHAIN: Chain = Chain {
    x0: Fixed::ZERO,
    y0: Fixed::ZERO,
    x1: Fixed::ZERO,
    y1: Fixed::ZERO,
    life: Fixed::ZERO,
    friendly: true,
};
const BIT: Bit = Bit {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    vx: Fixed::ZERO,
    vy: Fixed::ZERO,
    life: Fixed::ZERO,
    total: Fixed::ONE,
    color: Color::rgb(0, 0, 0),
    shape: 0,
    rot: Fixed::ZERO,
    friendly: true,
};
const SWING: Swing = Swing {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    aim: Fixed::ZERO,
    arc: Fixed::ZERO,
    reach: Fixed::from_int(36),
    thrust: false,
    wide: false,
    color: Color::rgb(0, 0, 0),
    life: Fixed::ZERO,
    total: Fixed::ONE,
};
const DEATH: Death = Death {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    radius: Fixed::ZERO,
    color: Color::rgb(0, 0, 0),
    life: Fixed::ZERO,
    total: Fixed::ONE,
    seed: 0,
};
const SPAWN: Spawn = Spawn {
    x: Fixed::ZERO,
    y: Fixed::ZERO,
    burrow: false,
    color: Color::rgb(0, 0, 0),
    life: Fixed::ZERO,
    total: Fixed::ONE,
};

/// Longest shake in world units: stacked explosions must not push the whole
/// arena around.
const MAX_SHAKE: f32 = 3.0;
/// Wobble period in milliseconds; the two axes run at 1× and 2× so the motion
/// is not a straight line.
const SHAKE_PERIOD_MS: u32 = 50;

// Match the old follow camera's initial 8/s approach, but land exactly on
// the new floor's spawn before returning control to the normal follow band.
const FLOOR_PAN_MS: u32 = 500;

#[derive(Clone, Copy)]
struct FloorPan {
    from: [Fixed; 3],
    elapsed_ms: u32,
}

/// Arena effect state plus the smoothed follow-camera centre.
#[derive(Clone)]
pub struct Fx {
    pub shake: f32,
    pub(super) impacts: Impacts,
    /// Top-down / third-person rig and its springs.
    pub rig: CameraRig,
    shake_ms: u32,
    cam: [Fixed; 3],
    cam_ready: bool,
    /// Smoothed top-down tactical framing offset (`[dx, dz]` added to hero).
    framing_offset: [Fixed; 2],
    floor_pan: Option<FloorPan>,
    player: [Fixed; 3],
    pub view_rect: Rect,
    /// Visible actor uids (player sentinel + nearest on-screen enemies), shared
    /// by the ground shadows, actor pass and overhead readouts.
    pub visible: [u32; super::stage::CAP],
    pub visible_count: usize,
    pub(super) actors: Vec<super::stage::Actor>,
    /// Number of primary actors (`0..primary_actors`) matching `visible[..visible_count]`
    /// 1:1; articulated rig sub-parts (held weapons, boss limbs/props) live in `primary_actors..`.
    pub(super) primary_actors: usize,
    pub hurt: Fixed,
    /// Smooth trailing HP fraction (`0..=1`) for the refined overhead hero bar.
    pub hero_hp_trail: Fixed,
    pub level: Fixed,
    bsod_window: Fixed,
    spells: [Spell; SPELLS],
    spell_head: usize,
    cap_hits: [CapHit; CAP_HITS],
    cap_head: usize,
    enters: [Enter; ENTERS],
    enter_head: usize,
    volleys: u32,
    /// White flash at a boss phase switch.
    pub phase_flash: Fixed,
    /// Presentation-only bullet hold right after a phase switch.
    pub bullet_hold: Fixed,
    /// Live pool counts so the paint pass can skip empty pools entirely.
    pub cap_live: usize,
    pub enter_live: usize,
    sparks: [Spark; SPARKS],
    spark_head: usize,
    rings: [Ring; RINGS],
    ring_head: usize,
    numbers: [Number; NUMBERS],
    number_head: usize,
    chains: [Chain; CHAINS],
    chain_head: usize,
    bits: [Bit; BITS],
    bit_head: usize,
    swings: [Swing; SWINGS],
    swing_head: usize,
    deaths: [Death; DEATHS],
    death_head: usize,
    spawns: [Spawn; SPAWNS],
    spawn_head: usize,
    decals: [Decal; DECALS],
    decal_head: usize,
    pub(super) airborne: bool,
    dusts: [DustPuff; DUSTS],
    dust_head: usize,
    casings: [ShellCasing; CASINGS],
    casing_head: usize,
    debris: [DebrisCube; DEBRIS],
    debris_head: usize,
    reactions: [ReactionCallout; REACTIONS],
    reaction_head: usize,
    /// Layered micro-hitstop countdown (ms) and cooldown gate so heavy hits feel
    /// crunchy without ever stuttering rapid-fire weapons.
    pub hitstop_ms: u32,
    hitstop_cd_ms: u32,
    /// Rapid kill-streak combo counter & decay timer for the Combo Heat HUD badge.
    pub combo_count: u16,
    pub combo_ms: u32,
    prev_player: [Fixed; 2],
    prev_vel: [Fixed; 2],
    dust_cd_ms: u32,
    stride_cd_ms: u32,
    /// White-gold screen flash for friendly blasts and level-ups (scales with
    /// `friendly_vfx_alpha`).
    pub boom: Fixed,
    /// Hostile/boss explosion flash (never dimmed by `friendly_vfx_alpha`).
    pub boom_hostile: Fixed,
    /// Scoped ownership flag stamped onto newly emitted rings/sparks/bits.
    emit_friendly: bool,
    /// Cinematic follow: world centre of the beat's subject and its weight.
    pub cine_focus: Option<[Fixed; 3]>,
    pub cine_w: Fixed,
    pub cine_zoom: Fixed,
    /// Orbital yaw sweep (degrees) & 3D close-up showcase blend (`0..=1`) during
    /// 3-piece transformation assembly cinematics.
    pub cine_orbit_deg: Fixed,
    pub cine_pitch_blend: Fixed,
    /// Per-frame graze VFX throttle guard (max 4 bursts/frame in dense bullet curtains).
    graze_frame_count: u8,
    /// Short decaying directional camera micro-punch `[dx, dz]` (weakpoint hits).
    punch: [Fixed; 2],
    /// 36-mote zero-alloc per-floor ambient particle system.
    pub atmosphere: super::atmosphere::Atmosphere,
    /// Active boss banter bubble (countdown frozen during cinematics/pause).
    boss_banter: Option<super::banter::BossBanterView>,
}

impl Default for Fx {
    fn default() -> Self {
        Self {
            shake: 0.0,
            impacts: Impacts::new(),
            rig: CameraRig::new(),
            shake_ms: 0,
            cam: [Fixed::from_int(800), Fixed::ZERO, Fixed::from_int(500)],
            cam_ready: false,
            framing_offset: [Fixed::ZERO; 2],
            floor_pan: None,
            player: [Fixed::ZERO; 3],
            view_rect: Rect::new(
                Fixed::ZERO,
                Fixed::ZERO,
                Fixed::from_int(1280),
                Fixed::from_int(720),
            ),
            visible: [0u32; super::stage::CAP],
            visible_count: 0,
            actors: Vec::with_capacity(super::stage::CAP + 32),
            primary_actors: 0,
            hurt: Fixed::ZERO,
            hero_hp_trail: Fixed::ONE,
            level: Fixed::ZERO,
            bsod_window: Fixed::ZERO,
            spells: [SPELL; SPELLS],
            spell_head: 0,
            cap_hits: [CAP_HIT; CAP_HITS],
            cap_head: 0,
            enters: [ENTER; ENTERS],
            enter_head: 0,
            volleys: 0,
            phase_flash: Fixed::ZERO,
            bullet_hold: Fixed::ZERO,
            cap_live: 0,
            enter_live: 0,
            sparks: [SPARK; SPARKS],
            spark_head: 0,
            rings: [RING; RINGS],
            ring_head: 0,
            numbers: [NUMBER; NUMBERS],
            number_head: 0,
            chains: [CHAIN; CHAINS],
            chain_head: 0,
            bits: [BIT; BITS],
            bit_head: 0,
            swings: [SWING; SWINGS],
            swing_head: 0,
            deaths: [DEATH; DEATHS],
            death_head: 0,
            spawns: [SPAWN; SPAWNS],
            spawn_head: 0,
            decals: [DECAL; DECALS],
            decal_head: 0,
            airborne: false,
            dusts: [DUST_PUFF; DUSTS],
            dust_head: 0,
            casings: [SHELL_CASING; CASINGS],
            casing_head: 0,
            debris: [DEBRIS_CUBE; DEBRIS],
            debris_head: 0,
            reactions: [REACTION_CALLOUT; REACTIONS],
            reaction_head: 0,
            hitstop_ms: 0,
            hitstop_cd_ms: 0,
            combo_count: 0,
            combo_ms: 0,
            prev_player: [Fixed::ZERO; 2],
            prev_vel: [Fixed::ZERO; 2],
            dust_cd_ms: 0,
            stride_cd_ms: 0,
            boom: Fixed::ZERO,
            boom_hostile: Fixed::ZERO,
            emit_friendly: true,
            cine_focus: None,
            cine_w: Fixed::ZERO,
            cine_zoom: Fixed::ONE,
            cine_orbit_deg: Fixed::ZERO,
            cine_pitch_blend: Fixed::ZERO,
            graze_frame_count: 0,
            punch: [Fixed::ZERO; 2],
            atmosphere: super::atmosphere::Atmosphere::new(),
            boss_banter: None,
        }
    }
}

impl Fx {
    pub fn new() -> Self {
        Self::default()
    }

    /// Trigger a boss banter bubble (`phase` is 1-based: 1..=3).
    pub fn trigger_boss_banter(
        &mut self,
        boss: crate::data::EnemyId,
        role: crate::sim::BossRole,
        phase: u8,
    ) {
        self.boss_banter = Some(super::banter::BossBanterView {
            boss,
            role,
            phase: phase.clamp(1, 3),
            remaining_ms: super::banter::BOSS_BANTER_MS,
        });
    }

    /// Advance the boss banter timer (called by `Game::tick` ONLY when unpaused and `cine == Cine::None`).
    pub fn tick_boss_banter(&mut self, dt_ms: u32) {
        if let Some(view) = self.boss_banter.as_mut() {
            view.remaining_ms = view.remaining_ms.saturating_sub(dt_ms);
            if view.remaining_ms == 0 {
                self.boss_banter = None;
            }
        }
    }

    /// Clear any active boss banter bubble (run reset, floor switch, boss death).
    pub fn clear_boss_banter(&mut self) {
        self.boss_banter = None;
    }

    /// Currently active boss banter snapshot, if any.
    pub fn active_boss_banter(&self) -> Option<super::banter::BossBanterView> {
        self.boss_banter
    }

    /// The primary sampled geometry paired 1:1 with `visible[..visible_count]`.
    pub fn actor_stacks(
        &self,
    ) -> impl ExactSizeIterator<Item = &mirui_sprite_stack::PreparedSpriteStack<'static>> {
        self.actors[..self.primary_actors].iter().map(|a| a.stack)
    }

    /// Every sampled stack submitted to the arena depth pass, including
    /// articulated hero weapons and multi-part boss limbs/props.
    pub fn all_actor_stacks(
        &self,
    ) -> impl ExactSizeIterator<Item = &mirui_sprite_stack::PreparedSpriteStack<'static>> {
        self.actors.iter().map(|a| a.stack)
    }

    /// Smoothly decay the overhead hero HP damage trail toward `hp_frac`.
    pub fn sync_hero_hp_trail(&mut self, hp_frac: Fixed, dt_ms: u32) {
        let clamped = hp_frac.clamp(Fixed::ZERO, Fixed::ONE);
        if clamped >= self.hero_hp_trail {
            self.hero_hp_trail = clamped;
        } else {
            let step = Fixed::from_ratio(dt_ms.min(250) as i32, 900);
            self.hero_hp_trail = (self.hero_hp_trail - step).max(clamped);
        }
    }

    /// Advance effect lifetimes and decay the screen flashes. Called by the model.
    pub fn tick(&mut self, dt_ms: u32) {
        self.tick_scaled(dt_ms, dt_ms);
    }

    pub(crate) fn tick_scaled(&mut self, dt_ms: u32, real_ms: u32) {
        self.graze_frame_count = 0;
        self.impacts.tick(real_ms);
        self.rig.step(dt_ms);
        let dt = Fixed::from_ratio(dt_ms.min(1000) as i32, 1000);
        // Shake decays in about a fifth of a second; the phase keeps running so
        // the wobble stays smooth however often this is called.
        self.shake = (self.shake - dt_ms as f32 / 60.0).max(0.0);
        let punch_decay = (Fixed::ONE - dt * 10).max(Fixed::ZERO);
        for axis in &mut self.punch {
            *axis = *axis * punch_decay;
            if axis.abs() < Fixed::from_ratio(1, 16) {
                *axis = Fixed::ZERO;
            }
        }
        self.bsod_window = (self.bsod_window - dt).max(Fixed::ZERO);
        for s in self.spells.iter_mut() {
            s.life = (s.life - dt).max(Fixed::ZERO);
        }
        self.cap_live = 0;
        for c in self.cap_hits.iter_mut() {
            c.life = (c.life - dt).max(Fixed::ZERO);
            if c.life > Fixed::ZERO {
                self.cap_live += 1;
            }
        }
        self.enter_live = 0;
        for e in self.enters.iter_mut() {
            e.life = (e.life - dt).max(Fixed::ZERO);
            if e.life > Fixed::ZERO {
                self.enter_live += 1;
            }
        }
        self.phase_flash = (self.phase_flash - dt * 4).max(Fixed::ZERO);
        self.bullet_hold = (self.bullet_hold - dt).max(Fixed::ZERO);
        self.shake_ms = self.shake_ms.wrapping_add(dt_ms);
        self.hurt = (self.hurt - dt * 3).max(Fixed::ZERO);
        self.level = (self.level - dt * 2).max(Fixed::ZERO);
        for spark in &mut self.sparks {
            if spark.life > Fixed::ZERO {
                spark.life -= dt;
                spark.x += spark.vx * dt;
                spark.y += spark.vy * dt;
                spark.vx = spark.vx * (Fixed::ONE - dt * 4).max(Fixed::ZERO);
                spark.vy = spark.vy * (Fixed::ONE - dt * 4).max(Fixed::ZERO);
            }
        }
        for ring in &mut self.rings {
            ring.life = (ring.life - dt).max(Fixed::ZERO);
        }
        for number in &mut self.numbers {
            if number.life > Fixed::ZERO {
                number.life = (number.life - dt).max(Fixed::ZERO);
            }
        }
        for chain in &mut self.chains {
            chain.life = (chain.life - dt).max(Fixed::ZERO);
        }
        for bit in &mut self.bits {
            if bit.life > Fixed::ZERO {
                bit.life = (bit.life - dt).max(Fixed::ZERO);
                bit.x += bit.vx * dt;
                bit.y += bit.vy * dt;
                // Mist drifts up, embers and shards fall a little.
                bit.vy += if bit.shape == 2 { dt * 10 } else { -dt * 60 };
                bit.vx = bit.vx * (Fixed::ONE - dt * 3).max(Fixed::ZERO);
                bit.rot += dt * 6;
            }
        }
        for swing in &mut self.swings {
            swing.life = (swing.life - dt).max(Fixed::ZERO);
        }
        for death in &mut self.deaths {
            death.life = (death.life - dt).max(Fixed::ZERO);
        }
        for spawn in &mut self.spawns {
            spawn.life = (spawn.life - dt).max(Fixed::ZERO);
        }
        for decal in &mut self.decals {
            decal.life_ms = decal.life_ms.saturating_sub(dt_ms);
        }
        self.dust_cd_ms = self.dust_cd_ms.saturating_sub(dt_ms);
        self.stride_cd_ms = self.stride_cd_ms.saturating_sub(dt_ms);
        let drag = (Fixed::ONE - dt * 5).max(Fixed::ZERO);
        for d in &mut self.dusts {
            if d.life_ms > 0 {
                d.life_ms = d.life_ms.saturating_sub(dt_ms);
                d.x += d.vx * dt;
                d.z += d.vz * dt;
                d.y_lift = (d.y_lift + d.vy * dt).max(Fixed::ZERO);
                d.vx = d.vx * drag;
                d.vz = d.vz * drag;
                d.vy = d.vy * drag;
            }
        }
        let gravity = Fixed::from_int(420);
        for c in &mut self.casings {
            if c.life_ms > 0 {
                c.life_ms = c.life_ms.saturating_sub(dt_ms);
                if c.h > Fixed::ZERO || c.vh != Fixed::ZERO {
                    c.x += c.vx * dt;
                    c.z += c.vz * dt;
                    c.vh -= gravity * dt;
                    c.h += c.vh * dt;
                    c.spin = c.spin.wrapping_add(1);
                    if c.h <= Fixed::ZERO {
                        c.h = Fixed::ZERO;
                        if c.vh < Fixed::from_int(-28) {
                            c.vh = -c.vh * Fixed::from_ratio(45, 100);
                            c.vx = c.vx * Fixed::from_ratio(58, 100);
                            c.vz = c.vz * Fixed::from_ratio(58, 100);
                        } else {
                            c.vh = Fixed::ZERO;
                            c.vx = Fixed::ZERO;
                            c.vz = Fixed::ZERO;
                        }
                    }
                }
            }
        }
        let debris_g = Fixed::from_int(460);
        for b in &mut self.debris {
            if b.life_ms > 0 {
                b.life_ms = b.life_ms.saturating_sub(dt_ms);
                if b.h > Fixed::ZERO || b.vh != Fixed::ZERO {
                    b.x += b.vx * dt;
                    b.z += b.vz * dt;
                    b.vh -= debris_g * dt;
                    b.h += b.vh * dt;
                    if b.h <= Fixed::ZERO {
                        b.h = Fixed::ZERO;
                        if b.vh < Fixed::from_int(-32) {
                            b.vh = -b.vh * Fixed::from_ratio(42, 100);
                            b.vx = b.vx * Fixed::from_ratio(54, 100);
                            b.vz = b.vz * Fixed::from_ratio(54, 100);
                        } else {
                            b.vh = Fixed::ZERO;
                            b.vx = Fixed::ZERO;
                            b.vz = Fixed::ZERO;
                        }
                    }
                }
            }
        }
        for rc in &mut self.reactions {
            if rc.life_ms > 0 {
                rc.life_ms = rc.life_ms.saturating_sub(dt_ms);
            }
        }
        self.hitstop_cd_ms = self.hitstop_cd_ms.saturating_sub(dt_ms);
        if self.combo_ms > 0 {
            self.combo_ms = self.combo_ms.saturating_sub(dt_ms);
            if self.combo_ms == 0 {
                self.combo_count = 0;
            }
        }
        self.boom = (self.boom - dt * 4).max(Fixed::ZERO);
        self.boom_hostile = (self.boom_hostile - dt * 4).max(Fixed::ZERO);
        let atmo_biome = self.atmosphere.biome();
        self.atmosphere
            .tick(dt_ms, atmo_biome, self.cam[0], self.cam[2]);
    }

    /// Reset all transient combat effects, flashes, shake and cinematic camera
    /// state for a fresh run while preserving the player's camera-view choice.
    pub fn reset_run(&mut self) {
        let third_person = self.rig.third_person;
        let view_rect = self.view_rect;
        *self = Self::new();
        self.view_rect = view_rect;
        if third_person {
            self.rig.third_person = true;
        }
    }

    /// Boss phase-shift shockwave & debris centered on the boss itself.
    pub fn cine_phase(&mut self, x: Fixed, y: Fixed, color: Color, phase: u8) {
        self.with_emit_friendly(false, |fx| {
            fx.ring(
                x,
                y,
                fixed(140.0) + Fixed::from_int(i32::from(phase) * 20),
                color,
                Fixed::from_ratio(8, 10),
            );
            for _ in 0..8 {
                fx.bit(x, y, color, 2, fixed(70.0));
            }
        });
    }

    pub(crate) fn floor_panning(&self) -> bool {
        self.floor_pan.is_some()
    }

    /// Smooth the follow camera toward the player, clamped to the active world bounds.
    pub fn follow(&mut self, target: [Fixed; 3], half: [Fixed; 2], bounds: [Fixed; 2], dt_ms: u32) {
        self.follow_framed(
            target,
            super::camera::FramingSpec::default(),
            Fixed::ZERO,
            half,
            bounds,
            dt_ms,
        );
    }

    /// Smooth the follow camera toward `target` with adaptive tactical framing
    /// ("大框套小框" upgraded): the inner quiet disc follows `target + framing_offset`
    /// while the outer hard Player Safe-Box guard guarantees the hero stays well
    /// inside comfortable dodge margins even during dashes or rapid Boss blinks.
    pub fn follow_framed(
        &mut self,
        target: [Fixed; 3],
        framing: super::camera::FramingSpec,
        free: Fixed,
        half: [Fixed; 2],
        bounds: [Fixed; 2],
        dt_ms: u32,
    ) {
        let dx = target[0] - self.prev_player[0];
        let dz = target[2] - self.prev_player[1];
        // The first sample on another floor is never a stride, even if
        // the two layouts happen to have nearby spawn coordinates.
        let arriving = self.floor_pan.is_some_and(|pan| pan.elapsed_ms == 0);
        let teleported = arriving || dx.abs() + dz.abs() > Fixed::from_int(160);
        if self.cam_ready && dt_ms > 0 && dt_ms <= 200 {
            if !teleported && !self.airborne {
                let dt_s = Fixed::from_ratio(dt_ms as i32, 1000).max(Fixed::from_ratio(1, 240));
                let vx = dx / dt_s;
                let vz = dz / dt_s;
                let speed_sq = vx.to_int() * vx.to_int() + vz.to_int() * vz.to_int();
                let prev_sq = self.prev_vel[0].to_int() * self.prev_vel[0].to_int()
                    + self.prev_vel[1].to_int() * self.prev_vel[1].to_int();
                let dot = vx.to_int() * self.prev_vel[0].to_int()
                    + vz.to_int() * self.prev_vel[1].to_int();

                if speed_sq >= 285 * 285 && self.dust_cd_ms == 0 {
                    // High-speed dash trail: 2-3 chunky 2px dust puffs kicked back from heels.
                    for k in 0..3i32 {
                        let spread = Fixed::from_int((k - 1) * 28);
                        self.dust_puff(
                            target[0] - vx * Fixed::from_ratio(3, 100),
                            target[2] - vz * Fixed::from_ratio(3, 100),
                            -vx * Fixed::from_ratio(18, 100) + spread,
                            -vz * Fixed::from_ratio(18, 100) - spread,
                            Fixed::from_int(14 + k * 5),
                            340,
                            if k == 1 { 4 } else { 2 },
                            k == 1,
                        );
                    }
                    self.dust_cd_ms = 42;
                } else if prev_sq >= 95 * 95 && dot < -2000 && self.dust_cd_ms == 0 {
                    // Sharp direction reversal / hard skid brake: burst along old momentum!
                    for k in 0..4i32 {
                        let jitter = Fixed::from_int(((k * 53) % 41) - 20);
                        self.dust_puff(
                            target[0],
                            target[2],
                            self.prev_vel[0] * Fixed::from_ratio(28, 100) + jitter,
                            self.prev_vel[1] * Fixed::from_ratio(28, 100) - jitter,
                            Fixed::from_int(12 + (k & 1) * 8),
                            380,
                            if (k & 1) == 0 { 4 } else { 2 },
                            k == 0,
                        );
                    }
                    self.dust_cd_ms = 140;
                } else if speed_sq >= 125 * 125 && self.stride_cd_ms == 0 {
                    // Subtle running heel puff every stride.
                    let side = if (self.dust_head & 1) == 0 { 10 } else { -10 };
                    self.dust_puff(
                        target[0],
                        target[2],
                        -vx * Fixed::from_ratio(10, 100) + Fixed::from_int(side),
                        -vz * Fixed::from_ratio(10, 100) - Fixed::from_int(side),
                        Fixed::from_int(9),
                        260,
                        2,
                        false,
                    );
                    self.stride_cd_ms = 165;
                }
                self.prev_vel = [vx, vz];
            } else {
                self.prev_vel = [Fixed::ZERO; 2];
            }
        }
        self.prev_player = [target[0], target[2]];
        self.player = target;
        self.rig.set_zoom_target(self.cine_zoom);
        let cine_target = match self.cine_focus {
            Some(f) if self.cine_w > Fixed::ZERO => [
                target[0] + (f[0] - target[0]) * self.cine_w,
                target[1] + (f[1] - target[1]) * self.cine_w,
                target[2] + (f[2] - target[2]) * self.cine_w,
            ],
            _ => target,
        };
        let player_clamped = super::camera::clamp_center(cine_target, half, bounds);
        if !self.cam_ready || (teleported && !arriving) {
            self.floor_pan = None;
            self.framing_offset = [Fixed::ZERO; 2];
            self.cam = player_clamped;
            self.cam_ready = true;
            return;
        }
        if let Some(pan) = &mut self.floor_pan {
            self.framing_offset = [Fixed::ZERO; 2];
            pan.elapsed_ms = pan.elapsed_ms.saturating_add(dt_ms).min(FLOOR_PAN_MS);
            // Quartic ease-out in real time. Interpolate at higher precision
            // so a long flight across the map doesn't step in 1/256 jumps.
            let left = Fixed64::from_int(i64::from(FLOOR_PAN_MS - pan.elapsed_ms))
                / Fixed64::from_int(i64::from(FLOOR_PAN_MS));
            let weight = left * left * left * left;
            self.cam = std::array::from_fn(|i| {
                player_clamped[i]
                    + (Fixed64::from(pan.from[i] - player_clamped[i]) * weight).to_fixed()
            });
            if pan.elapsed_ms == FLOOR_PAN_MS {
                self.floor_pan = None;
            }
            return;
        }
        if self.cine_focus.is_none() && self.cine_pitch_blend.is_zero() {
            let free = free.clamp(Fixed::ZERO, Fixed::ONE);
            let desired = [framing.desired[0] * free, framing.desired[1] * free];
            self.framing_offset = super::camera::step_framing_offset(
                self.framing_offset,
                desired,
                framing.boss_active,
                dt_ms,
            );
            let composed = [
                target[0] + self.framing_offset[0],
                target[1],
                target[2] + self.framing_offset[1],
            ];
            let goal = super::camera::clamp_center(composed, half, bounds);
            let next = self
                .rig
                .follow_center(self.cam, goal, self.view_rect, dt_ms);
            if free > Fixed::ZERO
                && framing.safe_box[0] > Fixed::ZERO
                && framing.safe_box[1] > Fixed::ZERO
            {
                // Hard Player Safe-Box ("大框"): respect natural boundary apron
                // clamping at walls while guaranteeing the player is never pushed
                // past safe_box (+ tiny follow cushion) during dashes/blinks.
                let guard = [
                    framing.safe_box[0].max((player_clamped[0] - target[0]).abs())
                        + Fixed::from_int(14),
                    framing.safe_box[1].max((player_clamped[2] - target[2]).abs())
                        + Fixed::from_int(10),
                ];
                let guarded = super::camera::clamp_camera_to_player_safe_box(next, target, guard);
                self.cam = super::camera::clamp_center(guarded, half, bounds);
            } else {
                self.cam = next;
            }
            return;
        }
        self.framing_offset = [Fixed::ZERO; 2];
        // Cinematic subjects can intentionally leave the player's follow band.
        let t = (Fixed::from_ratio(dt_ms.min(1000) as i32, 1000) * 8).min(Fixed::ONE);
        for axis in 0..3 {
            self.cam[axis] += (player_clamped[axis] - self.cam[axis]) * t;
        }
    }

    /// The shared scene camera, with shake applied as a translation (stage-only
    /// mode cannot roll).
    pub fn camera(&self) -> mirui_sprite_stack::Camera {
        // A time-based wobble rather than a per-tick sign flip: flipping every
        // frame strobes between two positions, which reads as a doubled image
        // on high-refresh displays.
        let mag = fixed(self.shake);
        let t = Fixed::from_ratio(
            (self.shake_ms % SHAKE_PERIOD_MS) as i32,
            SHAKE_PERIOD_MS as i32,
        );
        let tau = Fixed::PI * 2;
        let ox = mag * Fixed::sin_rad(tau * t) * Fixed::from_ratio(3, 2);
        let oz = mag * Fixed::sin_rad(tau * t * 2 + Fixed::ONE);
        let base_center = [
            self.cam[0] + ox + self.punch[0],
            self.cam[1],
            self.cam[2] + oz + self.punch[1],
        ];
        let mut cam = super::camera::rig_camera(base_center, &self.rig);
        let tb = self.cine_pitch_blend.clamp(Fixed::ZERO, Fixed::ONE);
        if tb > Fixed::ZERO {
            // Pull center smoothly onto the hero (canceling third-person look-ahead)
            // with low vertical bias so the hero + aura sit cleanly in the upper-middle
            // frame above the lower-third transformation title plate.
            let target_y = base_center[1] + Fixed::from_int(4);
            cam.center[0] = cam.center[0] + (base_center[0] - cam.center[0]) * tb;
            cam.center[1] = cam.center[1] + (target_y - cam.center[1]) * tb;
            cam.center[2] = cam.center[2] + (base_center[2] - cam.center[2]) * tb;
            cam.yaw_deg += self.cine_orbit_deg * tb;
            let showcase_pitch = Fixed::from_int(28);
            cam.pitch_deg = cam.pitch_deg + (showcase_pitch - cam.pitch_deg) * tb;
            // Blend perspective continuously from current mode (ortho or 3D) to showcase 3D.
            let base_persp = cam
                .focal_distance
                .map_or(Fixed64::ZERO, |f| Fixed64::ONE / Fixed64::from(f));
            let goal_persp = Fixed64::ONE / Fixed64::from_int(280);
            let persp = base_persp + (goal_persp - base_persp) * Fixed64::from(tb);
            if persp > Fixed64::ZERO {
                cam.focal_distance = Some((Fixed64::ONE / persp).to_fixed());
            }
        }
        cam.scale = cam.scale * super::camera::viewport_fov_scale(self.view_rect);
        cam
    }

    /// (centre, life fraction) for keycap press rebounds.
    pub fn cap_hits(&self) -> impl Iterator<Item = (Point, Fixed)> + '_ {
        self.cap_hits
            .iter()
            .filter(|c| c.life > Fixed::ZERO)
            .map(|c| (Point::new(c.x, c.y), c.life / c.total))
    }

    /// (centre, life fraction) for the big Enter slams.
    pub fn enters(&self) -> impl Iterator<Item = (Point, Fixed)> + '_ {
        self.enters
            .iter()
            .filter(|e| e.life > Fixed::ZERO)
            .map(|e| (Point::new(e.x, e.y), e.life / e.total))
    }

    /// Graze spark burst emitted when an enemy projectile skims past the hero.
    pub fn graze(&mut self, x: Fixed, y: Fixed) {
        for _ in 0..4 {
            self.spark(x, y, Color::rgb(255, 255, 220), fixed(90.0));
        }
        self.ring(
            x,
            y,
            fixed(12.0),
            Color::rgb(255, 250, 200),
            Fixed::from_ratio(2, 10),
        );
    }

    /// Player-damage floating number (`-N` prefix): high-contrast crimson for
    /// real HP loss, bright cyan for shield-only absorption.
    pub fn player_hit_number(&mut self, amount: i32, x: Fixed, y: Fixed, shield_only: bool) {
        let shown = -amount.abs().max(1);
        let total = Fixed::from_ratio(85, 100);
        self.numbers[self.number_head] = Number {
            target: None,
            x,
            y,
            value: shown,
            life: total,
            total,
            crit: false,
            heal: false,
            player_hit: true,
            shield_only,
        };
        self.number_head = (self.number_head + 1) % NUMBERS;
    }

    /// (boss kind, phase, life fraction) for active spell-card circles.
    pub fn spells(&self) -> impl Iterator<Item = (crate::data::EnemyId, u8, Fixed)> + '_ {
        self.spells
            .iter()
            .filter(|s| s.life > Fixed::ZERO)
            .map(|s| (s.kind, s.phase, s.life / s.total))
    }

    pub fn add_shake(&mut self, amount: f32) {
        self.shake = (self.shake + amount).min(MAX_SHAKE);
    }

    fn with_emit_friendly(&mut self, friendly: bool, f: impl FnOnce(&mut Self)) {
        let prev = self.emit_friendly;
        self.emit_friendly = friendly;
        f(self);
        self.emit_friendly = prev;
    }

    fn spark(&mut self, x: Fixed, y: Fixed, color: Color, speed: Fixed) {
        // Deterministic spread from the running head index (no RNG allocation).
        let angle = Fixed::from_int((self.spark_head as i32 * 137) % 360);
        let vx = Fixed::cos_deg(angle) * speed;
        let vy = Fixed::sin_deg(angle) * speed;
        self.spark_dir(x, y, vx, vy, color, Fixed::from_ratio(3, 10));
    }

    fn spark_dir(&mut self, x: Fixed, y: Fixed, vx: Fixed, vy: Fixed, color: Color, life: Fixed) {
        self.sparks[self.spark_head] = Spark {
            x,
            y,
            vx,
            vy,
            life,
            total: life,
            color,
            friendly: self.emit_friendly,
        };
        self.spark_head = (self.spark_head + 1) % SPARKS;
    }

    /// Boss landing: a big shock ring and a flash at the boss.
    pub fn cine_intro(&mut self, x: Fixed, y: Fixed, color: Color) {
        self.with_emit_friendly(false, |fx| {
            fx.ring_kind(
                x,
                y,
                Fixed::from_int(150),
                color,
                Fixed::from_ratio(7, 10),
                5,
            );
            fx.ring_kind(
                x,
                y,
                Fixed::from_int(70),
                color,
                Fixed::from_ratio(4, 10),
                5,
            );
        });
        self.boom_hostile = self.boom_hostile.max(Fixed::from_ratio(6, 10));
        self.add_shake(1.5);
    }

    /// 3-piece Transformation assembly beat: neon shockwave ring (no orange bomb sprite),
    /// sparks, screen micro-flash, and tactile kick (`stage`: 0 ignition, 1 head, 2 back, 3 full).
    pub fn cine_transform_beat(&mut self, x: Fixed, y: Fixed, color: Color, stage: u8) {
        let white = Color::rgba(255, 250, 232, 240);
        match stage {
            0 => {
                self.ring_kind(
                    x,
                    y,
                    Fixed::from_int(86),
                    color,
                    Fixed::from_ratio(45, 100),
                    5,
                );
                self.burst(x, y, color, 10, Fixed::from_int(110));
                self.add_shake(0.5);
            }
            1 | 2 => {
                let rad = if stage == 1 { 72 } else { 96 };
                self.ring_kind(
                    x,
                    y,
                    Fixed::from_int(rad),
                    color,
                    Fixed::from_ratio(42, 100),
                    5,
                );
                self.ring_kind(
                    x,
                    y,
                    Fixed::from_int(44),
                    white,
                    Fixed::from_ratio(28, 100),
                    5,
                );
                self.burst(x, y, color, 14, Fixed::from_int(145));
                self.burst(x, y, white, 6, Fixed::from_int(95));
                self.boom = self.boom.max(Fixed::from_ratio(35, 100));
                self.add_shake(1.0);
            }
            _ => {
                // Full 3/3 synchronization neon resonance wave!
                self.ring_kind(
                    x,
                    y,
                    Fixed::from_int(155),
                    color,
                    Fixed::from_ratio(75, 100),
                    5,
                );
                self.ring_kind(
                    x,
                    y,
                    Fixed::from_int(92),
                    white,
                    Fixed::from_ratio(5, 10),
                    5,
                );
                self.burst(x, y, color, 22, Fixed::from_int(185));
                self.burst(x, y, white, 12, Fixed::from_int(130));
                self.boom = self.boom.max(Fixed::from_ratio(72, 100));
                self.add_shake(1.6);
            }
        }
    }

    /// Boss death: white flash, palette-coloured shatter bits, volumetric blast & shock rings.
    pub fn cine_death(&mut self, x: Fixed, y: Fixed, colors: [Color; 3]) {
        self.boom = Fixed::ONE;
        for (i, c) in colors.iter().enumerate() {
            self.burst(x, y, *c, 18, Fixed::from_int(150 + i as i32 * 50));
        }
        self.ring_kind(
            x,
            y,
            Fixed::from_int(190),
            Color::rgba(255, 255, 255, 210),
            Fixed::from_ratio(8, 10),
            5,
        );
        self.ring_blast(
            x,
            y,
            Fixed::from_int(120),
            colors[0],
            Fixed::from_ratio(65, 100),
        );
        self.add_shake(2.0);
    }

    pub(crate) fn clear_pulse(&mut self, x: Fixed, y: Fixed) {
        let green = Color::rgba(113, 245, 206, 175);
        self.ring(x, y, Fixed::from_int(87), green, Fixed::from_ratio(3, 5));
        self.burst(x, y, green, 8, Fixed::from_int(84));
    }

    pub(crate) fn hero_fell(&mut self, x: Fixed, y: Fixed) {
        let red = Color::rgb(246, 102, 95);
        let gold = Color::rgb(255, 209, 120);
        for i in 0..16 {
            self.bit(
                x,
                y,
                if i % 3 == 0 { gold } else { red },
                0,
                Fixed::from_int(48 + i * 6),
            );
        }
        self.ring(x, y, Fixed::from_int(60), red, Fixed::from_ratio(1, 2));
        self.burst(x, y, gold, 12, Fixed::from_int(130));
    }

    fn burst(&mut self, x: Fixed, y: Fixed, color: Color, count: usize, speed: Fixed) {
        for _ in 0..count {
            self.spark(x, y, color, speed);
        }
    }

    fn ring(&mut self, x: Fixed, y: Fixed, radius: Fixed, color: Color, life: Fixed) {
        self.rings[self.ring_head] = Ring {
            x,
            y,
            radius,
            life,
            total: life,
            color,
            kind: 0,
            friendly: self.emit_friendly,
        };
        self.ring_head = (self.ring_head + 1) % RINGS;
    }

    fn ring_kind(
        &mut self,
        x: Fixed,
        y: Fixed,
        radius: Fixed,
        color: Color,
        life: Fixed,
        kind: u8,
    ) {
        let i = self.ring_head;
        self.ring(x, y, radius, color, life);
        self.rings[i].kind = kind;
    }

    /// A volumetric 8-frame pixel-art explosion (`kind = 6`): ground shockwave
    /// below 3D actors + rising sculpted fireball/smoke plume above actors.
    fn ring_blast(&mut self, x: Fixed, y: Fixed, radius: Fixed, color: Color, life: Fixed) {
        self.ring_kind(x, y, radius, color, life, 6);
    }

    /// A screen-fault ring: scanlines and RGB-split blocks instead of a shockwave.
    fn ring_glitch(&mut self, x: Fixed, y: Fixed, radius: Fixed, color: Color, life: Fixed) {
        self.ring_kind(x, y, radius, color, life, 1);
    }

    fn number(
        &mut self,
        target: Option<u32>,
        x: Fixed,
        y: Fixed,
        value: i32,
        crit: bool,
        heal: bool,
    ) {
        // Keep one readable total per target through a burst. Late hits start
        // a new total once the previous number has begun to fade.
        if target.is_some()
            && let Some(n) = self
                .numbers
                .iter_mut()
                .find(|n| n.target == target && n.life > Fixed::ZERO)
        {
            let rapid = n.life > Fixed::from_ratio(1, 2);
            n.value = if rapid {
                n.value.saturating_add(value)
            } else {
                value
            };
            n.crit = crit || (rapid && n.crit);
            n.life = n.total;
            n.x = x;
            n.y = y;
            return;
        }
        self.numbers[self.number_head] = Number {
            target,
            x,
            y,
            value,
            life: Fixed::from_ratio(7, 10),
            total: Fixed::from_ratio(7, 10),
            crit,
            heal,
            player_hit: false,
            shield_only: false,
        };
        self.number_head = (self.number_head + 1) % NUMBERS;
    }

    /// Map a simulation event into effect state.
    pub fn ingest(&mut self, event: &SimEvent) {
        self.ingest_contact(event, None);
    }

    pub(crate) fn ingest_contact(&mut self, event: &SimEvent, contact: Option<Contact>) {
        match *event {
            SimEvent::FieldDischarged { x, y } => {
                let c = Color::rgb(75, 252, 201);
                self.ring(x, y, fixed(255), c, Fixed::from_ratio(7, 20));
                self.burst(x, y, c, 10, fixed(135));
            }
            SimEvent::FieldStrike(h) => {
                use crate::sim::{FieldEvent, HazardKind};
                let fire = Color::rgb(255, 147, 73);
                self.with_emit_friendly(false, |fx| match h.kind {
                    HazardKind::Field(FieldEvent::Row(lo, hi) | FieldEvent::Column(lo, hi)) => {
                        let n = ((hi - lo).to_int() / 64).clamp(2, 20);
                        for i in 0..n {
                            let along = lo + (hi - lo) * (2 * i + 1) / (2 * n);
                            let (x, y) = if matches!(h.kind, HazardKind::Field(FieldEvent::Row(..)))
                            {
                                (along, h.y)
                            } else {
                                (h.x, along)
                            };
                            fx.spark(x, y, fire, fixed(58));
                        }
                    }
                    _ => {
                        fx.ring(h.x, h.y, h.radius, fire, Fixed::from_ratio(1, 5));
                        fx.burst(h.x, h.y, fire, 6, fixed(96));
                    }
                });
            }
            SimEvent::VaultHit { x, y } => {
                let (x, y) = (fixed(x), fixed(y));
                self.spark(x, y, Color::rgb(255, 250, 193), fixed(52.0));
                self.burst(x, y, Color::rgb(255, 156, 46), 7, fixed(115.0));
            }
            SimEvent::CoverImpact { x, y, glass } => {
                let (x, y) = (fixed(x), fixed(y));
                let c = if glass {
                    Color::rgb(113, 224, 255)
                } else {
                    Color::rgb(251, 164, 66)
                };
                self.spark(x, y, Color::rgb(254, 247, 207), fixed(34.0));
                self.burst(x, y, c, 4, fixed(80.0));
            }
            SimEvent::EnemyHit {
                uid,
                x,
                y,
                amount,
                crit,
                weapon,
            } => {
                let (x, y) = (fixed(x), fixed(y));
                self.number(Some(uid), x, y, amount.to_int(), crit, false);
                if crit && amount >= Fixed::from_int(35) && self.hitstop_cd_ms == 0 {
                    self.hitstop_ms = self.hitstop_ms.max(16);
                    self.hitstop_cd_ms = 280;
                }
                if let Some(hit) = contact {
                    let weight = if crit {
                        Weight::Critical
                    } else if hit.heavy {
                        Weight::Heavy
                    } else {
                        Weight::Light
                    };
                    if !self.impacts.start(uid, weight, Some(hit)) {
                        return;
                    }
                    self.contact_bits(x, y, hit);
                    if hit.heavy {
                        self.impacts
                            .shake(&mut self.shake, if crit { 0.75 } else { 0.45 });
                    }
                } else if !crit && weapon.is_none() {
                    // Environmental damage ticks do not retrigger the contact pose.
                    return;
                }
                let element = element_of(weapon);
                let (color, shape, count) = match element {
                    1 => (Color::rgb(255, 150, 60), 0u8, 3),
                    2 => (Color::rgb(170, 225, 250), 1, 3),
                    3 => (Color::rgb(250, 240, 150), 0, 3),
                    4 => (Color::rgb(200, 150, 250), 2, 2),
                    5 => (Color::rgb(255, 190, 110), 0, 4),
                    6 => (Color::rgb(235, 235, 240), 6, 4),
                    7 => (Color::rgb(120, 240, 200), 7, 2),
                    8 => (Color::rgb(90, 160, 255), 8, 4),
                    _ => (Color::rgb(255, 220, 130), 0, 2),
                };
                if element == 8 {
                    self.ring_glitch(x, y, fixed(30.0), color, Fixed::from_ratio(3, 10));
                }
                if element == 2 {
                    // Ice hits leave a frost patch on the floor.
                    self.decal(x, y, fixed(14.0), 1, 700u32.wrapping_add(x.to_int() as u32));
                }
                if weapon == Some(crate::data::WeaponId::KeyboardWarrior) {
                    self.cap_hits[self.cap_head] = CapHit {
                        x,
                        y,
                        life: Fixed::from_ratio(3, 10),
                        total: Fixed::from_ratio(3, 10),
                    };
                    self.cap_head = (self.cap_head + 1) % CAP_HITS;
                    for _ in 0..3 {
                        self.bit(x, y, Color::rgb(235, 235, 240), 6, fixed(120.0));
                    }
                }
                if weapon == Some(crate::data::WeaponId::MergeConflict) {
                    // 合并冲突: the hit forks; conflict markers flash at the seam.
                    self.ring(
                        x,
                        y,
                        fixed(20.0),
                        Color::rgb(255, 120, 120),
                        Fixed::from_ratio(3, 10),
                    );
                    for _ in 0..4 {
                        self.bit(x, y, Color::rgb(255, 140, 140), 11, fixed(140.0));
                        self.bit(x, y, Color::rgb(140, 240, 160), 11, fixed(140.0));
                    }
                }
                // The material spray replaces generic motes. Keep elemental signatures.
                let count = if contact.is_some() { count - 2 } else { count };
                for _ in 0..count {
                    self.bit(x, y, color, shape, fixed(90.0));
                }
                if crit {
                    self.ring(
                        x,
                        y,
                        fixed(26.0),
                        Color::rgb(255, 255, 255),
                        Fixed::from_ratio(2, 10),
                    );
                    self.bit(x, y, Color::rgb(255, 255, 255), 3, fixed(150.0));
                }
            }
            SimEvent::EnemyKilled {
                x, y, boss, kind, ..
            } => {
                let (x, y) = (fixed(x), fixed(y));
                let color = kill_color(kind, boss);
                let radius = fixed(kind.def().radius);
                self.combo_count = self.combo_count.saturating_add(1);
                self.combo_ms = COMBO_DECAY_MS;
                let top = Color::rgb(
                    color.r.saturating_add(44),
                    color.g.saturating_add(44),
                    color.b.saturating_add(44),
                );
                self.emit_debris(
                    x,
                    y,
                    color,
                    top,
                    if boss { 10 } else { 3 },
                    if boss { 6 } else { 4 },
                );
                if boss {
                    self.hitstop_ms = self.hitstop_ms.max(56);
                }
                self.deaths[self.death_head] = Death {
                    x,
                    y,
                    radius,
                    color,
                    life: Fixed::from_ratio(4, 10),
                    total: Fixed::from_ratio(4, 10),
                    seed: kind as u32,
                };
                self.death_head = (self.death_head + 1) % DEATHS;
                let shards = (6 + (radius.to_int() / 2)).clamp(6, 14);
                for _ in 0..shards {
                    self.bit(x, y, color, 3, fixed(160.0));
                }
                self.ring(x, y, radius * 2, color, Fixed::from_ratio(3, 10));
                self.decal(
                    x,
                    y,
                    radius * 2,
                    if boss { 2 } else { 0 },
                    1400 + kind as u32,
                );
                if boss {
                    self.ring_blast(
                        x,
                        y,
                        fixed(116.0),
                        Color::rgb(255, 168, 72),
                        Fixed::from_ratio(62, 100),
                    );
                    self.ring_kind(
                        x,
                        y,
                        fixed(82.0),
                        Color::rgb(255, 240, 200),
                        Fixed::from_ratio(45, 100),
                        5,
                    );
                    self.boom = Fixed::ONE;
                    self.add_shake(2.4);
                }
            }
            SimEvent::EnemySpawned { x, y, kind, .. } => {
                let (x, y) = (fixed(x), fixed(y));
                let burrow = matches!(
                    kind,
                    crate::data::EnemyId::Burrower | crate::data::EnemyId::Splitter
                );
                self.spawns[self.spawn_head] = Spawn {
                    x,
                    y,
                    burrow,
                    color: kill_color(kind, false),
                    life: Fixed::from_ratio(5, 10),
                    total: Fixed::from_ratio(5, 10),
                };
                self.spawn_head = (self.spawn_head + 1) % SPAWNS;
                self.with_emit_friendly(false, |fx| {
                    for _ in 0..5 {
                        fx.bit(x, y, Color::rgb(150, 135, 115), 2, fixed(50.0));
                    }
                    fx.ring(
                        x,
                        y,
                        fixed(20.0),
                        Color::rgb(150, 135, 115),
                        Fixed::from_ratio(3, 10),
                    );
                });
            }
            SimEvent::PlayerHit { amount, x, y } => {
                // Floating negative damage number is emitted via `player_hit_number`
                // with shield-only vs real-HP awareness in `model.rs` (avoid double-draw).
                self.hurt = Fixed::ONE;
                self.add_shake(1.8);
                if amount <= Fixed::ONE {
                    // Legacy Bug backfire: a one-point glitch bite, not a wound.
                    self.ring_glitch(
                        fixed(x),
                        fixed(y),
                        fixed(22.0),
                        Color::rgb(255, 90, 90),
                        Fixed::from_ratio(3, 10),
                    );
                }
            }
            SimEvent::Graze { x, y } => {
                if self.graze_frame_count < 4 {
                    self.graze_frame_count += 1;
                    self.graze(fixed(x), fixed(y));
                }
            }
            SimEvent::ShieldBroken { x, y } => {
                let (x, y) = (fixed(x), fixed(y));
                let cyan = Color::rgb(82, 236, 255);
                let ice = Color::rgb(196, 248, 255);
                self.with_emit_friendly(false, |fx| {
                    fx.ring_kind(x, y, fixed(64.0), cyan, Fixed::from_ratio(45, 100), 7);
                    fx.ring_kind(x, y, fixed(34.0), ice, Fixed::from_ratio(30, 100), 7);
                    for i in 0..8 {
                        let col = if (i & 1) == 0 { cyan } else { ice };
                        fx.bit(x, y, col, 1, fixed(115.0 + (i as f32) * 11.0));
                    }
                    fx.burst(x, y, ice, 6, fixed(130.0));
                });
                self.add_shake(0.9);
            }
            SimEvent::BlackHoleBurst { x, y, count } => {
                let (x, y) = (fixed(x), fixed(y));
                let void_core = Color::rgb(42, 18, 72);
                let violet = Color::rgb(178, 86, 255);
                let edge = Color::rgb(228, 178, 255);
                self.ring_kind(x, y, fixed(108.0), violet, Fixed::from_ratio(52, 100), 8);
                self.ring_kind(x, y, fixed(62.0), void_core, Fixed::from_ratio(38, 100), 5);
                let shard_n = usize::from(count).clamp(6, 12);
                for i in 0..shard_n {
                    let col = if (i & 1) == 0 { violet } else { edge };
                    self.bit(x, y, col, 1, fixed(125.0 + (i as f32) * 10.0));
                }
                self.emit_debris(x, y, void_core, violet, 8, 5);
                self.burst(x, y, edge, 8, fixed(160.0));
                self.add_shake(1.2);
            }
            SimEvent::VaultBreached { x, y } => {
                let (x, y) = (fixed(x), fixed(y));
                let crimson = Color::rgb(255, 58, 74);
                let amber = Color::rgb(255, 196, 62);
                self.with_emit_friendly(false, |fx| {
                    fx.ring_glitch(x, y, fixed(120.0), crimson, Fixed::from_ratio(6, 10));
                    fx.ring(x, y, fixed(68.0), amber, Fixed::from_ratio(45, 100));
                    fx.burst(x, y, crimson, 10, fixed(165.0));
                    fx.burst(x, y, amber, 8, fixed(135.0));
                    fx.emit_debris(x, y, Color::rgb(122, 34, 46), amber, 6, 4);
                });
                self.add_shake(1.6);
            }
            SimEvent::PlayerHealed { amount } => {
                self.number(
                    None,
                    self.player[0],
                    self.player[2],
                    amount.to_int(),
                    false,
                    true,
                );
                // Slacking / Ctrl+Z / pie promise: a calm steam ring, no combat flash.
                self.ring(
                    self.player[0],
                    self.player[2],
                    fixed(18.0),
                    Color::rgb(150, 230, 160),
                    Fixed::from_ratio(4, 10),
                );
            }
            SimEvent::PlayerDodged { x, y } => {
                // 404 / lie-flat: a ghost outline where the hit should have landed.
                self.ring(
                    fixed(x),
                    fixed(y),
                    fixed(16.0),
                    Color::rgb(220, 220, 230),
                    Fixed::from_ratio(3, 10),
                );
            }
            SimEvent::Explosion {
                x,
                y,
                radius,
                friendly,
            } => {
                self.with_emit_friendly(friendly, |fx| {
                    let (ex, ey) = (fixed(x), fixed(y));
                    let at_player =
                        (ex - fx.player[0]).abs() + (ey - fx.player[2]).abs() < Fixed::from_int(12);
                    if friendly && at_player && radius >= Fixed::from_int(100) {
                        // 退退退: a shouted ring centred on the player, pushing out.
                        fx.ring_kind(
                            ex,
                            ey,
                            fixed(radius),
                            Color::rgb(255, 120, 90),
                            Fixed::from_ratio(5, 10),
                            2,
                        );
                        for _ in 0..8 {
                            fx.bit(ex, ey, Color::rgb(255, 220, 200), 10, fixed(220.0));
                        }
                    } else if friendly && radius >= Fixed::from_int(140) {
                        // 助我破鼎: the cauldron shatters into shards, crack waves & fiery burst.
                        fx.ring_kind(
                            ex,
                            ey,
                            fixed(radius),
                            Color::rgb(255, 200, 120),
                            Fixed::from_ratio(6, 10),
                            3,
                        );
                        fx.ring_blast(
                            ex,
                            ey,
                            fixed(radius) * Fixed::from_ratio(72, 100),
                            Color::rgb(255, 164, 64),
                            Fixed::from_ratio(54, 100),
                        );
                        for _ in 0..6 {
                            fx.bit(ex, ey, Color::rgb(180, 150, 110), 9, fixed(190.0));
                        }
                    } else if friendly && fx.bsod_window > Fixed::ZERO {
                        // Blue-screen crash: fault frame + electric blast + glitch pixels.
                        fx.ring_glitch(
                            fixed(x),
                            fixed(y),
                            fixed(radius),
                            Color::rgb(90, 160, 255),
                            Fixed::from_ratio(5, 10),
                        );
                        fx.ring_blast(
                            fixed(x),
                            fixed(y),
                            fixed(radius) * Fixed::from_ratio(82, 100),
                            Color::rgb(78, 198, 255),
                            Fixed::from_ratio(46, 100),
                        );
                        for _ in 0..10 {
                            fx.bit(
                                fixed(x),
                                fixed(y),
                                Color::rgb(120, 190, 255),
                                8,
                                fixed(180.0),
                            );
                        }
                    } else {
                        // Volumetric 8-frame sculpted fire explosion + flying embers & smoke plumes!
                        let blast_life = if radius >= Fixed::from_int(65) {
                            Fixed::from_ratio(54, 100)
                        } else {
                            Fixed::from_ratio(46, 100)
                        };
                        fx.ring_blast(
                            fixed(x),
                            fixed(y),
                            fixed(radius),
                            Color::rgb(255, 168, 66),
                            blast_life,
                        );
                        fx.burst(
                            fixed(x),
                            fixed(y),
                            Color::rgb(255, 212, 118),
                            8,
                            fixed(210.0),
                        );
                        let embers = if radius >= Fixed::from_int(65) { 8 } else { 5 };
                        for k in 0..embers {
                            let col = if (k & 1) == 0 {
                                Color::rgb(255, 198, 72)
                            } else {
                                Color::rgb(255, 114, 42)
                            };
                            fx.bit(fixed(x), fixed(y), col, 0, fixed(155.0 + k as f32 * 14.0));
                        }
                        let puffs = if radius >= Fixed::from_int(65) { 5 } else { 3 };
                        for k in 0..puffs {
                            fx.bit(
                                fixed(x),
                                fixed(y),
                                Color::rgb(94, 78, 110),
                                2,
                                fixed(64.0 + k as f32 * 12.0),
                            );
                        }
                    }
                    fx.decal(
                        fixed(x),
                        fixed(y),
                        fixed(radius),
                        0,
                        2000u32.wrapping_add(x.to_int() as u32),
                    );
                });
                if friendly {
                    self.boom = self.boom.max(Fixed::HALF);
                } else {
                    self.boom_hostile = self.boom_hostile.max(Fixed::HALF);
                }
                self.impacts.shake(&mut self.shake, 1.0);
                if radius >= Fixed::from_int(120) && self.hitstop_cd_ms == 0 {
                    self.hitstop_ms = self.hitstop_ms.max(24);
                    self.hitstop_cd_ms = 320;
                }
            }
            SimEvent::LevelUp { .. } => {
                self.level = Fixed::ONE;
                self.boom = (self.boom + Fixed::from_ratio(40, 100)).min(Fixed::ONE);
                for _ in 0..8 {
                    self.bit(
                        self.player[0],
                        self.player[2],
                        Color::rgb(250, 220, 120),
                        0,
                        fixed(90.0),
                    );
                }
                self.ring(
                    self.player[0],
                    self.player[2],
                    fixed(90.0),
                    Color::rgb(250, 220, 120),
                    Fixed::from_ratio(6, 10),
                );
            }
            SimEvent::MeleeSwing {
                x,
                y,
                weapon,
                aim,
                arc,
                thrust,
                ..
            } => {
                let (x, y) = (fixed(x), fixed(y));
                let def = weapon.def();
                let wide = def.tags.contains(&crate::data::WeaponTag::Blunt);
                let reach = if thrust {
                    (fixed(def.range) * Fixed::from_ratio(78, 100)).clamp(fixed(42.0), fixed(140.0))
                } else {
                    (fixed(def.range) * Fixed::from_ratio(72, 100)).clamp(fixed(32.0), fixed(125.0))
                };
                self.swings[self.swing_head] = Swing {
                    x,
                    y,
                    aim: fixed(aim),
                    arc: fixed(arc),
                    reach,
                    thrust,
                    wide,
                    color: swing_color(weapon),
                    life: Fixed::from_ratio(22, 100),
                    total: Fixed::from_ratio(22, 100),
                };
                self.swing_head = (self.swing_head + 1) % SWINGS;
                match element_of(Some(weapon)) {
                    1 => self.bit(x, y, Color::rgb(255, 150, 60), 0, fixed(70.0)),
                    2 => self.bit(x, y, Color::rgb(170, 225, 250), 1, fixed(70.0)),
                    3 => self.bit(x, y, Color::rgb(250, 240, 150), 0, fixed(70.0)),
                    _ => {}
                }
            }
            SimEvent::ShotFired {
                x, y, weapon, aim, ..
            } => {
                let (sx, sy) = (fixed(x), fixed(y));
                let cyan_muzzle = matches!(element_of(Some(weapon)), 2 | 3 | 7 | 8)
                    || weapon == crate::data::WeaponId::LaserBeam;
                let (core_col, tip_col) = if cyan_muzzle {
                    (Color::rgb(112, 238, 255), Color::rgb(228, 252, 255))
                } else {
                    (Color::rgb(255, 214, 108), Color::rgb(255, 248, 206))
                };
                let muzzle_life = Fixed::from_ratio(16, 100);
                let spread = Fixed::from_ratio(18, 100);
                let (cs0, sn0) = (Fixed::cos_rad(aim), Fixed::sin_rad(aim));
                let mx = sx + cs0 * Fixed::from_int(5);
                let my = sy + sn0 * Fixed::from_int(5);
                for (sign, speed, col) in [(-1, fixed(92.0), core_col), (1, fixed(112.0), tip_col)]
                {
                    let ang = aim + spread * Fixed::from_int(sign);
                    self.spark_dir(
                        mx,
                        my,
                        Fixed::cos_rad(ang) * speed,
                        Fixed::sin_rad(ang) * speed,
                        col,
                        muzzle_life,
                    );
                }
                if let Some(casing_kind) = casing_kind_of(weapon) {
                    self.eject_casing(sx, sy, aim, casing_kind);
                }
                if weapon == crate::data::WeaponId::KeyboardWarrior {
                    self.volleys = self.volleys.wrapping_add(1);
                    if self.volleys.is_multiple_of(4) {
                        let (sn, cs) = (Fixed::sin_rad(aim), Fixed::cos_rad(aim));
                        self.enters[self.enter_head] = Enter {
                            x: sx + cs * fixed(70.0),
                            y: sy + sn * fixed(70.0),
                            life: Fixed::from_ratio(6, 10),
                            total: Fixed::from_ratio(6, 10),
                        };
                        self.enter_head = (self.enter_head + 1) % ENTERS;
                    }
                }
                if weapon == crate::data::WeaponId::Bsod {
                    self.bsod_window = Fixed::from_ratio(12, 10);
                }
            }
            SimEvent::EnemyShot { x, y } => {
                let (ex, ey) = (fixed(x), fixed(y));
                let dx = self.player[0] - ex;
                let dy = self.player[2] - ey;
                let dist = (dx * dx + dy * dy).sqrt();
                let aim = if dist > Fixed::ONE {
                    Fixed::atan2(dy, dx)
                } else {
                    Fixed::ZERO
                };
                self.with_emit_friendly(false, |fx| {
                    let spread = Fixed::from_ratio(24, 100);
                    let life = Fixed::from_ratio(22, 100);
                    for (sign, speed, col) in [
                        (-1, fixed(84.0), Color::rgb(255, 62, 92)),
                        (1, fixed(96.0), Color::rgb(242, 72, 224)),
                    ] {
                        let ang = aim + spread * Fixed::from_int(sign);
                        fx.spark_dir(
                            ex,
                            ey,
                            Fixed::cos_rad(ang) * speed,
                            Fixed::sin_rad(ang) * speed,
                            col,
                            life,
                        );
                    }
                });
            }
            SimEvent::BossSpawned { .. } => {
                self.add_shake(2.6);
            }
            SimEvent::BossPhase { kind, phase } => {
                self.phase_flash = Fixed::ONE;
                self.add_shake(2.6);
                self.spells[self.spell_head] = Spell {
                    kind,
                    phase,
                    life: Fixed::from_ratio(5, 2),
                    total: Fixed::from_ratio(5, 2),
                };
                self.spell_head = (self.spell_head + 1) % SPELLS;
            }
            SimEvent::Chain {
                x0,
                y0,
                x1,
                y1,
                friendly,
            } => {
                self.chains[self.chain_head] = Chain {
                    x0: fixed(x0),
                    y0: fixed(y0),
                    x1: fixed(x1),
                    y1: fixed(y1),
                    life: Fixed::from_ratio(2, 10),
                    friendly,
                };
                self.chain_head = (self.chain_head + 1) % CHAINS;
                self.decal(
                    (fixed(x0) + fixed(x1)) / 2,
                    (fixed(y0) + fixed(y1)) / 2,
                    fixed(16.0),
                    2,
                    700u32.wrapping_add(x0.to_int() as u32),
                );
            }
            SimEvent::Pickup { kind, x, y, .. } => {
                let color = match kind {
                    PickupKind::Material => Color::rgb(150, 220, 250),
                    PickupKind::Health => Color::rgb(150, 230, 150),
                    PickupKind::Crate => Color::rgb(240, 200, 120),
                };
                self.spark(fixed(x), fixed(y), color, fixed(50.0));
                self.spark(fixed(x), fixed(y), Color::rgb(255, 255, 255), fixed(70.0));
                self.ring(
                    fixed(x),
                    fixed(y),
                    fixed(12.0),
                    color,
                    Fixed::from_ratio(2, 10),
                );
            }
            SimEvent::FloorEntered { floor, .. } => {
                self.impacts.clear();
                self.numbers = [NUMBER; NUMBERS];
                self.atmosphere
                    .set_biome(super::atmosphere::Atmosphere::biome_for_tower_floor(floor));
                // Initial entry has no previous floor to pan from.
                self.floor_pan = self.cam_ready.then_some(FloorPan {
                    from: self.cam,
                    elapsed_ms: 0,
                });
                self.framing_offset = [Fixed::ZERO; 2];
                // Wipe transient ground scars when ascending to a new Tower floor.
                self.decals = [DECAL; DECALS];
                self.decal_head = 0;
                self.dusts = [DUST_PUFF; DUSTS];
                self.dust_head = 0;
                self.casings = [SHELL_CASING; CASINGS];
                self.casing_head = 0;
                self.debris = [DEBRIS_CUBE; DEBRIS];
                self.debris_head = 0;
                self.combo_count = 0;
                self.combo_ms = 0;
                self.graze_frame_count = 0;
                self.punch = [Fixed::ZERO; 2];
                self.prev_vel = [Fixed::ZERO; 2];
                self.rings = [RING; RINGS];
                self.chains = [CHAIN; CHAINS];
                self.deaths = [DEATH; DEATHS];
                self.spawns = [SPAWN; SPAWNS];
            }
            SimEvent::CleanArchitectureReward { x, y, .. } => {
                let (x, y) = (fixed(x), fixed(y));
                self.ring_kind(
                    x,
                    y,
                    fixed(118.0),
                    Color::rgb(110, 245, 190),
                    Fixed::from_ratio(7, 10),
                    5,
                );
                self.ring_kind(
                    x,
                    y,
                    fixed(62.0),
                    Color::rgb(255, 224, 120),
                    Fixed::from_ratio(5, 10),
                    5,
                );
                self.burst(x, y, Color::rgb(110, 245, 190), 8, fixed(130.0));
                self.burst(x, y, Color::rgb(255, 224, 120), 6, fixed(95.0));
            }
            SimEvent::JustDodge { x, y } => {
                let (x, y) = (fixed(x), fixed(y));
                self.ring_kind(
                    x,
                    y,
                    fixed(86.0),
                    Color::rgb(255, 226, 98),
                    Fixed::from_ratio(4, 10),
                    5,
                );
                self.ring_kind(
                    x,
                    y,
                    fixed(38.0),
                    Color::rgb(255, 252, 218),
                    Fixed::from_ratio(3, 10),
                    5,
                );
                self.burst(x, y, Color::rgb(255, 224, 108), 10, fixed(145.0));
            }
            SimEvent::TransformPulse { tag, x, y } => {
                use crate::data::TransformTag;
                let (x, y) = (fixed(x), fixed(y));
                match tag {
                    TransformTag::MemeCat => {
                        self.ring_kind(
                            x,
                            y,
                            fixed(52.0),
                            Color::rgb(232, 104, 255),
                            Fixed::from_ratio(32, 100),
                            5,
                        );
                        self.burst(x, y, Color::rgb(98, 242, 255), 5, fixed(115.0));
                    }
                    TransformTag::AiCode => {
                        // AGI 5s Global Ring Broadcast matrix scan-wave!
                        self.ring_kind(
                            x,
                            y,
                            fixed(148.0),
                            Color::rgb(78, 236, 255),
                            Fixed::from_ratio(55, 100),
                            5,
                        );
                        self.ring_kind(
                            x,
                            y,
                            fixed(74.0),
                            Color::rgb(220, 252, 255),
                            Fixed::from_ratio(35, 100),
                            5,
                        );
                        for _ in 0..10 {
                            self.bit(x, y, Color::rgb(96, 236, 255), 8, fixed(155.0));
                        }
                    }
                    TransformTag::SlackHeal => {
                        // Zen Capybara 4x golden bullet-reflect lotus wave!
                        self.ring_kind(
                            x,
                            y,
                            fixed(88.0),
                            Color::rgb(255, 218, 92),
                            Fixed::from_ratio(4, 10),
                            5,
                        );
                        self.burst(x, y, Color::rgb(255, 236, 138), 8, fixed(125.0));
                    }
                    TransformTag::HardwareOps => {
                        // P0 Mech wall/prop breach rubble burst or shield-break cryo nova!
                        self.ring_kind(
                            x,
                            y,
                            fixed(112.0),
                            Color::rgb(255, 96, 68),
                            Fixed::from_ratio(45, 100),
                            5,
                        );
                        for _ in 0..8 {
                            self.bit(x, y, Color::rgb(255, 186, 82), 3, fixed(165.0));
                            self.bit(x, y, Color::rgb(138, 228, 255), 1, fixed(140.0));
                        }
                        self.add_shake(1.1);
                    }
                    TransformTag::CapitalDebt => {
                        // Capital Reaper golden pixel coin fountain & K-line sparks!
                        self.ring_kind(
                            x,
                            y,
                            fixed(58.0),
                            Color::rgb(255, 204, 62),
                            Fixed::from_ratio(35, 100),
                            5,
                        );
                        for _ in 0..4 {
                            self.bit(x, y, Color::rgb(255, 216, 78), 12, fixed(125.0));
                        }
                        self.bit(x, y, Color::rgb(82, 236, 128), 3, fixed(135.0));
                        self.bit(x, y, Color::rgb(255, 78, 98), 3, fixed(135.0));
                    }
                    TransformTag::ElementalAlch => {
                        // Tri-Phase Alchemist emerald splash ring + coffee/oil/cryo droplets!
                        self.ring_kind(
                            x,
                            y,
                            fixed(76.0),
                            Color::rgb(72, 238, 176),
                            Fixed::from_ratio(42, 100),
                            5,
                        );
                        self.bit(x, y, Color::rgb(232, 148, 64), 0, fixed(120.0));
                        self.bit(x, y, Color::rgb(176, 98, 244), 0, fixed(120.0));
                        self.bit(x, y, Color::rgb(96, 236, 255), 1, fixed(135.0));
                    }
                    TransformTag::VoidKernel => {
                        // Void Kernel singularity collapse shockwave + violet/cyan rift shards!
                        self.ring_kind(
                            x,
                            y,
                            fixed(116.0),
                            Color::rgb(156, 92, 255),
                            Fixed::from_ratio(48, 100),
                            5,
                        );
                        self.ring_kind(
                            x,
                            y,
                            fixed(58.0),
                            Color::rgb(96, 244, 255),
                            Fixed::from_ratio(30, 100),
                            5,
                        );
                        for _ in 0..6 {
                            self.bit(x, y, Color::rgb(192, 118, 255), 1, fixed(150.0));
                        }
                        self.add_shake(0.9);
                    }
                    TransformTag::CrunchOverdrive => {
                        // 996 Overdrive crimson-gold turbo shockwave + fiery spark burst!
                        self.ring_kind(
                            x,
                            y,
                            fixed(128.0),
                            Color::rgb(255, 72, 118),
                            Fixed::from_ratio(42, 100),
                            5,
                        );
                        self.ring_kind(
                            x,
                            y,
                            fixed(74.0),
                            Color::rgb(255, 218, 82),
                            Fixed::from_ratio(28, 100),
                            5,
                        );
                        for _ in 0..8 {
                            self.bit(x, y, Color::rgb(255, 146, 52), 0, fixed(175.0));
                        }
                        self.add_shake(1.0);
                    }
                }
            }
            SimEvent::OomFusion { x, y, .. } => {
                let (x, y) = (fixed(x), fixed(y));
                self.ring_blast(
                    x,
                    y,
                    fixed(145.0),
                    Color::rgb(212, 92, 255),
                    Fixed::from_ratio(64, 100),
                );
                self.ring_kind(
                    x,
                    y,
                    fixed(96.0),
                    Color::rgb(255, 224, 96),
                    Fixed::from_ratio(5, 10),
                    5,
                );
                self.burst(x, y, Color::rgb(220, 118, 255), 10, fixed(185.0));
                self.burst(x, y, Color::rgb(255, 228, 120), 6, fixed(135.0));
                for _ in 0..6 {
                    self.bit(x, y, Color::rgb(218, 108, 255), 0, fixed(165.0));
                }
                self.boom = (self.boom + Fixed::from_ratio(65, 100)).min(Fixed::ONE);
                self.add_shake(1.8);
            }
            SimEvent::SurfaceReaction { kind, x, y } => {
                use crate::sim::ElementReactionKind;
                let (x, y) = (fixed(x), fixed(y));
                let r_kind = match kind {
                    ElementReactionKind::BurningOil => 0,
                    ElementReactionKind::CryoShatter => 1,
                    ElementReactionKind::CoffeeShock => 2,
                    ElementReactionKind::SteamMist => 3,
                    ElementReactionKind::IcedAmericano => 4,
                };
                self.reactions[self.reaction_head] = ReactionCallout {
                    x,
                    y,
                    kind: r_kind,
                    life_ms: REACTION_CALLOUT_MS,
                    total_ms: REACTION_CALLOUT_MS,
                };
                self.reaction_head = (self.reaction_head + 1) % REACTIONS;
                match kind {
                    ElementReactionKind::BurningOil => {
                        self.ring_blast(
                            x,
                            y,
                            fixed(68.0),
                            Color::rgb(255, 138, 42),
                            Fixed::from_ratio(48, 100),
                        );
                        for k in 0..6 {
                            self.bit(
                                x,
                                y,
                                Color::rgb(255, 182, 68),
                                0,
                                fixed(120.0 + k as f32 * 14.0),
                            );
                        }
                        self.decal(
                            x,
                            y,
                            fixed(46.0),
                            0,
                            3100u32.wrapping_add(x.to_int() as u32),
                        );
                        self.add_shake(0.8);
                    }
                    ElementReactionKind::CryoShatter => {
                        self.ring_blast(
                            x,
                            y,
                            fixed(74.0),
                            Color::rgb(96, 228, 255),
                            Fixed::from_ratio(48, 100),
                        );
                        for k in 0..8 {
                            self.bit(
                                x,
                                y,
                                Color::rgb(174, 244, 255),
                                1,
                                fixed(135.0 + k as f32 * 12.0),
                            );
                        }
                        self.decal(
                            x,
                            y,
                            fixed(52.0),
                            1,
                            3200u32.wrapping_add(x.to_int() as u32),
                        );
                        self.add_shake(0.9);
                    }
                    ElementReactionKind::CoffeeShock => {
                        self.ring_blast(
                            x,
                            y,
                            fixed(72.0),
                            Color::rgb(78, 198, 255),
                            Fixed::from_ratio(44, 100),
                        );
                        self.burst(x, y, Color::rgb(106, 236, 255), 8, fixed(175.0));
                        self.decal(
                            x,
                            y,
                            fixed(48.0),
                            2,
                            3300u32.wrapping_add(x.to_int() as u32),
                        );
                        self.add_shake(0.8);
                    }
                    ElementReactionKind::SteamMist => {
                        self.ring_kind(
                            x,
                            y,
                            fixed(66.0),
                            Color::rgb(212, 242, 255),
                            Fixed::from_ratio(46, 100),
                            5,
                        );
                        for k in 0..7 {
                            self.bit(
                                x,
                                y,
                                Color::rgb(214, 242, 255),
                                2,
                                fixed(68.0 + k as f32 * 10.0),
                            );
                        }
                    }
                    ElementReactionKind::IcedAmericano => {
                        self.ring_kind(
                            x,
                            y,
                            fixed(62.0),
                            Color::rgb(255, 224, 104),
                            Fixed::from_ratio(42, 100),
                            5,
                        );
                        for _ in 0..4 {
                            self.bit(x, y, Color::rgb(168, 242, 255), 1, fixed(115.0));
                        }
                        self.burst(x, y, Color::rgb(255, 226, 112), 5, fixed(125.0));
                    }
                }
            }
            SimEvent::BossStaggered { uid, x, y } => {
                self.impacts.start(uid, Weight::Stagger, None);
                let (x, y) = (fixed(x), fixed(y));
                self.with_emit_friendly(false, |fx| {
                    fx.ring_glitch(
                        x,
                        y,
                        fixed(125.0),
                        Color::rgb(78, 178, 255),
                        Fixed::from_ratio(6, 10),
                    );
                    fx.ring(
                        x,
                        y,
                        fixed(68.0),
                        Color::rgb(200, 240, 255),
                        Fixed::from_ratio(4, 10),
                    );
                    for _ in 0..10 {
                        fx.bit(x, y, Color::rgb(112, 206, 255), 8, fixed(175.0));
                    }
                    fx.emit_debris(
                        x,
                        y,
                        Color::rgb(62, 168, 255),
                        Color::rgb(190, 238, 255),
                        8,
                        5,
                    );
                });
                self.hitstop_ms = self.hitstop_ms.max(44);
                self.add_shake(1.6);
            }
            SimEvent::BossCharge { x, y, .. } => {
                let (x, y) = (fixed(x), fixed(y));
                let seed = (x.to_int() as u32).wrapping_mul(31) ^ (y.to_int() as u32);
                self.decal(x, y, fixed(44.0), 0, seed);
                self.with_emit_friendly(false, |fx| {
                    fx.ring_blast(
                        x,
                        y,
                        fixed(82.0),
                        Color::rgb(255, 112, 54),
                        Fixed::from_ratio(8, 20),
                    );
                    fx.burst(x, y, Color::rgb(255, 208, 92), 12, fixed(185.0));
                    for _ in 0..6 {
                        fx.bit(x, y, Color::rgb(255, 108, 48), 0, fixed(165.0));
                    }
                });
                self.add_shake(1.0);
            }
            SimEvent::BossBlink { x0, y0, x1, y1 } => {
                let (x0, y0) = (fixed(x0), fixed(y0));
                let (x1, y1) = (fixed(x1), fixed(y1));
                let s0 = (x0.to_int() as u32).wrapping_mul(17) ^ (y0.to_int() as u32);
                let s1 = (x1.to_int() as u32).wrapping_mul(29) ^ (y1.to_int() as u32);
                self.decal(x0, y0, fixed(38.0), 2, s0);
                self.decal(x1, y1, fixed(46.0), 2, s1);
                self.with_emit_friendly(false, |fx| {
                    fx.ring_glitch(
                        x0,
                        y0,
                        fixed(76.0),
                        Color::rgb(198, 96, 255),
                        Fixed::from_ratio(8, 20),
                    );
                    fx.ring_glitch(
                        x1,
                        y1,
                        fixed(104.0),
                        Color::rgb(96, 244, 255),
                        Fixed::from_ratio(10, 20),
                    );
                    fx.burst(x0, y0, Color::rgb(212, 118, 255), 8, fixed(145.0));
                    fx.burst(x1, y1, Color::rgb(108, 246, 255), 14, fixed(185.0));
                    for _ in 0..7 {
                        fx.bit(x1, y1, Color::rgb(112, 244, 255), 8, fixed(175.0));
                        fx.bit(x0, y0, Color::rgb(218, 104, 255), 8, fixed(145.0));
                    }
                });
                self.add_shake(0.85);
            }
            SimEvent::ActiveUsed {
                artifact: crate::data::ActiveArtifactId::VoidProjector,
            } => {
                let (x, y) = (self.player[0], self.player[2]);
                self.ring_glitch(
                    x,
                    y,
                    fixed(96.0),
                    Color::rgb(186, 112, 255),
                    Fixed::from_ratio(5, 10),
                );
                self.burst(x, y, Color::rgb(112, 238, 255), 8, fixed(125.0));
            }
            SimEvent::ShopRobbed { x, y } => {
                let (x, y) = (fixed(x), fixed(y));
                self.with_emit_friendly(false, |fx| {
                    fx.ring_glitch(
                        x,
                        y,
                        fixed(135.0),
                        Color::rgb(255, 58, 72),
                        Fixed::from_ratio(7, 10),
                    );
                    fx.ring(
                        x,
                        y,
                        fixed(72.0),
                        Color::rgb(255, 206, 78),
                        Fixed::from_ratio(5, 10),
                    );
                    fx.burst(x, y, Color::rgb(255, 72, 92), 10, fixed(165.0));
                    fx.burst(x, y, Color::rgb(255, 214, 92), 6, fixed(115.0));
                });
                self.add_shake(2.0);
            }
            SimEvent::WeakpointHit { x, y } => {
                let (x, y) = (fixed(x), fixed(y));
                let dx = x - self.player[0];
                let dz = y - self.player[2];
                let dist = (dx * dx + dz * dz).sqrt();
                let (ux, uz) = if dist > Fixed::ONE {
                    (dx / dist, dz / dist)
                } else {
                    (Fixed::ZERO, Fixed::ONE)
                };
                let kick = fixed(6.0);
                self.punch[0] = (self.punch[0] + ux * kick).clamp(fixed(-8.0), fixed(8.0));
                self.punch[1] = (self.punch[1] + uz * kick).clamp(fixed(-8.0), fixed(8.0));
                self.ring_kind(
                    x,
                    y,
                    fixed(88.0),
                    Color::rgb(82, 244, 255),
                    Fixed::from_ratio(42, 100),
                    5,
                );
                self.ring_kind(
                    x,
                    y,
                    fixed(44.0),
                    Color::rgb(255, 252, 214),
                    Fixed::from_ratio(28, 100),
                    5,
                );
                self.burst(x, y, Color::rgb(122, 248, 255), 8, fixed(155.0));
                for _ in 0..4 {
                    self.bit(x, y, Color::rgb(255, 248, 196), 3, fixed(165.0));
                }
                self.boom = self.boom.max(Fixed::from_ratio(22, 100));
                self.add_shake(0.65);
            }
            SimEvent::PropDestroyed { kind, x, y } => {
                use crate::sim::PropKind;
                let (x, y) = (fixed(x), fixed(y));
                let (base, top, count, sz) = match kind {
                    PropKind::CubicleDesk => {
                        (Color::rgb(184, 132, 82), Color::rgb(98, 212, 248), 8, 4)
                    }
                    PropKind::CubiclePartition => {
                        (Color::rgb(112, 134, 162), Color::rgb(198, 232, 250), 9, 4)
                    }
                    PropKind::ConferenceTable => {
                        (Color::rgb(126, 74, 46), Color::rgb(196, 140, 98), 10, 5)
                    }
                    PropKind::ReceptionDesk => {
                        (Color::rgb(48, 108, 218), Color::rgb(232, 238, 248), 10, 5)
                    }
                    PropKind::WaterDispenser | PropKind::CryoTank => {
                        (Color::rgb(68, 204, 244), Color::rgb(214, 250, 255), 9, 4)
                    }
                    PropKind::CoffeeMachine | PropKind::TeaCart => {
                        (Color::rgb(142, 78, 44), Color::rgb(238, 206, 164), 8, 4)
                    }
                    PropKind::ExplosiveBattery => {
                        (Color::rgb(228, 62, 54), Color::rgb(252, 214, 88), 10, 5)
                    }
                    PropKind::LootServerBlue => {
                        (Color::rgb(46, 98, 214), Color::rgb(118, 232, 255), 9, 5)
                    }
                    PropKind::Planter => (Color::rgb(46, 152, 76), Color::rgb(146, 232, 128), 8, 4),
                    PropKind::StonePillar => {
                        (Color::rgb(122, 126, 146), Color::rgb(232, 198, 72), 11, 5)
                    }
                    PropKind::Couch => (Color::rgb(124, 72, 178), Color::rgb(192, 152, 232), 8, 5),
                    _ => (Color::rgb(142, 148, 172), Color::rgb(212, 218, 236), 7, 4),
                };
                self.emit_debris(x, y, base, top, count, sz);
                self.burst(x, y, top, 5, fixed(115.0));
                self.add_shake(0.45);
            }
            SimEvent::FacilityUsed {
                kind,
                outcome,
                x,
                y,
            } => {
                use crate::sim::PropKind;
                let (x, y) = (fixed(x), fixed(y));
                if kind == PropKind::PerformanceRoulette && outcome == 4 {
                    let crimson = Color::rgb(255, 64, 78);
                    let warn_amber = Color::rgb(255, 168, 66);
                    self.with_emit_friendly(false, |fx| {
                        fx.ring_kind(x, y, fixed(74.0), crimson, Fixed::from_ratio(5, 10), 4);
                        fx.ring(x, y, fixed(52.0), crimson, Fixed::from_ratio(45, 100));
                        fx.burst(x, y, crimson, 10, fixed(165.0));
                        fx.burst(x, y, warn_amber, 6, fixed(125.0));
                    });
                    self.add_shake(0.95);
                } else {
                    let col = match kind {
                        PropKind::PerformanceRoulette => Color::rgb(255, 206, 72),
                        PropKind::RefactorTerminal => Color::rgb(78, 242, 216),
                        PropKind::InternDesk => Color::rgb(112, 248, 174),
                        _ => Color::rgb(224, 168, 255),
                    };
                    self.ring(x, y, fixed(62.0), col, Fixed::from_ratio(45, 100));
                    self.burst(x, y, col, 10, fixed(155.0));
                    self.add_shake(0.5);
                }
            }
            SimEvent::InternEvent { kind, x, y, .. } => {
                use crate::sim::InternEventKind;
                let (x, y) = (fixed(x), fixed(y));
                let col = match kind {
                    InternEventKind::Recruited | InternEventKind::Promoted => {
                        Color::rgb(104, 248, 174)
                    }
                    InternEventKind::Graduated => Color::rgb(255, 224, 96),
                    InternEventKind::Resigned => Color::rgb(246, 118, 118),
                };
                self.ring(x, y, fixed(48.0), col, Fixed::from_ratio(4, 10));
                self.burst(x, y, col, 8, fixed(130.0));
            }
            SimEvent::PropSurprise { kind, x, y } => {
                let (x, y) = (fixed(x), fixed(y));
                match kind {
                    PropSurpriseKind::Coins => {
                        self.ring(
                            x,
                            y,
                            fixed(32.0),
                            Color::rgb(255, 212, 74),
                            Fixed::from_ratio(35, 100),
                        );
                        self.burst(x, y, Color::rgb(255, 224, 96), 6, fixed(115.0));
                    }
                    PropSurpriseKind::Jackpot => {
                        self.ring(
                            x,
                            y,
                            fixed(76.0),
                            Color::rgb(255, 214, 68),
                            Fixed::from_ratio(55, 100),
                        );
                        self.ring(
                            x,
                            y,
                            fixed(44.0),
                            Color::rgb(255, 246, 188),
                            Fixed::from_ratio(4, 10),
                        );
                        self.burst(x, y, Color::rgb(255, 216, 72), 8, fixed(165.0));
                        self.burst(x, y, Color::rgb(255, 246, 188), 6, fixed(120.0));
                        self.add_shake(0.9);
                    }
                    PropSurpriseKind::Recovery => {
                        self.ring(
                            x,
                            y,
                            fixed(54.0),
                            Color::rgb(78, 242, 198),
                            Fixed::from_ratio(45, 100),
                        );
                        self.burst(x, y, Color::rgb(112, 248, 178), 4, fixed(115.0));
                        self.burst(x, y, Color::rgb(122, 238, 255), 4, fixed(105.0));
                    }
                    PropSurpriseKind::GearCrate | PropSurpriseKind::GearPedestal => {
                        self.ring(
                            x,
                            y,
                            fixed(88.0),
                            Color::rgb(255, 222, 86),
                            Fixed::from_ratio(6, 10),
                        );
                        self.ring(
                            x,
                            y,
                            fixed(52.0),
                            Color::rgb(96, 238, 255),
                            Fixed::from_ratio(45, 100),
                        );
                        for i in 0..12 {
                            let col = if i % 2 == 0 {
                                Color::rgb(255, 224, 96)
                            } else {
                                Color::rgb(104, 242, 255)
                            };
                            self.bit(x, y, col, 0, fixed(95.0 + (i as f32) * 6.0));
                        }
                        self.boom = self.boom.max(Fixed::from_ratio(22, 100));
                        self.add_shake(0.75);
                    }
                    PropSurpriseKind::Ambush | PropSurpriseKind::AmbushElite => {
                        let ring_col = if kind == PropSurpriseKind::AmbushElite {
                            Color::rgb(255, 196, 56)
                        } else {
                            Color::rgb(255, 92, 64)
                        };
                        self.ring(x, y, fixed(68.0), ring_col, Fixed::from_ratio(45, 100));
                        self.burst(x, y, ring_col, 6, fixed(145.0));
                        self.burst(x, y, Color::rgb(255, 234, 136), 4, fixed(110.0));
                        for k in 0..4i32 {
                            let (dx, dz) = match k {
                                0 => (Fixed::from_int(42), Fixed::from_int(14)),
                                1 => (Fixed::from_int(-42), Fixed::from_int(14)),
                                2 => (Fixed::from_int(14), Fixed::from_int(-42)),
                                _ => (Fixed::from_int(-14), Fixed::from_int(42)),
                            };
                            self.dust_puff(
                                x,
                                y,
                                dx,
                                dz,
                                Fixed::from_int(16),
                                360,
                                4,
                                kind == PropSurpriseKind::AmbushElite,
                            );
                        }
                        self.add_shake(0.85);
                    }
                }
            }
            SimEvent::WaveStarted { .. } | SimEvent::PlayerDied => {
                self.combo_count = 0;
                self.combo_ms = 0;
                self.debris = [DEBRIS_CUBE; DEBRIS];
                self.debris_head = 0;
            }
            SimEvent::SecretWallBreached { x, y } => {
                let (x, y) = (fixed(x), fixed(y));
                self.with_emit_friendly(true, |fx| {
                    fx.ring_blast(
                        x,
                        y,
                        fixed(126.0),
                        Color::rgb(206, 134, 255),
                        Fixed::from_ratio(62, 100),
                    );
                    fx.ring(
                        x,
                        y,
                        fixed(78.0),
                        Color::rgb(255, 222, 118),
                        Fixed::from_ratio(46, 100),
                    );
                    for i in 0..18 {
                        let (col, shape) = match i % 3 {
                            0 => (Color::rgb(206, 134, 255), 3),
                            1 => (Color::rgb(255, 224, 122), 0),
                            _ => (Color::rgb(138, 132, 168), 3),
                        };
                        fx.bit(x, y, col, shape, fixed(115.0 + (i as f32) * 7.5));
                    }
                    fx.emit_debris(
                        x,
                        y,
                        Color::rgb(96, 72, 132),
                        Color::rgb(218, 164, 255),
                        6,
                        5,
                    );
                });
                self.boom = (self.boom + Fixed::from_ratio(45, 100)).min(Fixed::ONE);
                self.add_shake(1.3);
            }
            SimEvent::TaintedUnlocked { .. } => {
                let (x, y) = (self.player[0], self.player[2]);
                self.ring_glitch(
                    x,
                    y,
                    fixed(140.0),
                    Color::rgb(186, 78, 255),
                    Fixed::from_ratio(8, 10),
                );
                self.burst(x, y, Color::rgb(212, 118, 255), 12, fixed(160.0));
                self.add_shake(1.8);
            }
            _ => {}
        }
    }

    pub(super) fn reaction_callouts(&self) -> impl Iterator<Item = &ReactionCallout> + '_ {
        self.reactions.iter().filter(|r| r.life_ms > 0)
    }

    pub fn sparks(&self) -> impl Iterator<Item = (Point, Fixed, Color, bool)> + '_ {
        self.sparks
            .iter()
            .filter(|s| s.life > Fixed::ZERO)
            .map(|s| {
                let t = s.life / s.total;
                (Point::new(s.x, s.y), t, s.color, s.friendly)
            })
    }

    pub fn rings(&self) -> impl Iterator<Item = (Point, Fixed, Fixed, Color, u8, bool)> + '_ {
        self.rings.iter().filter(|r| r.life > Fixed::ZERO).map(|r| {
            let t = r.life / r.total;
            (
                Point::new(r.x, r.y),
                r.radius,
                t,
                r.color,
                r.kind,
                r.friendly,
            )
        })
    }

    pub fn numbers(&self) -> impl Iterator<Item = &Number> + '_ {
        self.numbers.iter().filter(|n| n.life > Fixed::ZERO)
    }

    pub fn chains(&self) -> impl Iterator<Item = (Point, Point, Fixed, bool)> + '_ {
        self.chains
            .iter()
            .filter(|c| c.life > Fixed::ZERO)
            .map(|c| {
                (
                    Point::new(c.x0, c.y0),
                    Point::new(c.x1, c.y1),
                    c.life,
                    c.friendly,
                )
            })
    }

    fn contact_bits(&mut self, x: Fixed, y: Fixed, hit: Contact) {
        let (color, shape, speed, ms) = match hit.surface {
            Surface::Soft => (Color::rgb(238, 154, 100), 2, 88, 135),
            Surface::Metal => (Color::rgb(255, 213, 116), 0, 178, 165),
            Surface::Crystal => (Color::rgb(157, 232, 255), 1, 132, 215),
        };
        let [dx, dy] = hit.direction;
        let total = Fixed::from_ratio(ms, 1000);
        let spread: &[i32] = if hit.heavy {
            &[-85, -25, 37, 90]
        } else {
            &[-56, 56]
        };
        for &side in spread {
            let cross = Fixed::from_ratio(side, 100);
            let (vx, vy) = if dx == Fixed::ZERO && dy == Fixed::ZERO {
                (cross, Fixed::from_ratio(-1, 2))
            } else {
                (dx - dy * cross, dy + dx * cross)
            };
            self.bits[self.bit_head] = Bit {
                x: x + vx * 6,
                y: y + vy * 6,
                vx: vx * speed,
                vy: vy * speed,
                life: total,
                total,
                color,
                shape,
                rot: Fixed::from_int(side),
                friendly: self.emit_friendly,
            };
            self.bit_head = (self.bit_head + 1) % BITS;
        }
    }

    fn bit(&mut self, x: Fixed, y: Fixed, color: Color, shape: u8, speed: Fixed) {
        let angle = Fixed::from_int((self.bit_head as i32 * 137) % 360);
        self.bits[self.bit_head] = Bit {
            x,
            y,
            vx: Fixed::cos_deg(angle) * speed,
            vy: Fixed::sin_deg(angle) * speed,
            life: Fixed::from_ratio(4, 10),
            total: Fixed::from_ratio(4, 10),
            color,
            shape,
            rot: angle,
            friendly: self.emit_friendly,
        };
        self.bit_head = (self.bit_head + 1) % BITS;
    }

    #[allow(clippy::too_many_arguments)]
    fn dust_puff(
        &mut self,
        x: Fixed,
        z: Fixed,
        vx: Fixed,
        vz: Fixed,
        vy: Fixed,
        total_ms: u32,
        size_px: u8,
        bright: bool,
    ) {
        self.dusts[self.dust_head] = DustPuff {
            x,
            z,
            y_lift: Fixed::from_int(1),
            vx,
            vz,
            vy,
            life_ms: total_ms,
            total_ms: total_ms.max(1),
            size_px,
            bright,
        };
        self.dust_head = (self.dust_head + 1) % DUSTS;
    }

    fn eject_casing(&mut self, x: Fixed, z: Fixed, aim: Fixed, kind: u8) {
        // Eject roughly perpendicular to the weapon's aim with deterministic spread.
        let n = self.casing_head as i32;
        let eject_ang = aim + Fixed::PI * Fixed::HALF + Fixed::from_ratio((n * 37 % 41) - 20, 100);
        let speed = Fixed::from_int(56 + (n * 19 % 34));
        let vx = Fixed::cos_rad(eject_ang) * speed;
        let vz = Fixed::sin_rad(eject_ang) * speed;
        let vh = Fixed::from_int(86 + (n * 23 % 34));
        self.casings[self.casing_head] = ShellCasing {
            x,
            z,
            h: Fixed::from_int(10),
            vx,
            vz,
            vh,
            life_ms: CASING_LIFE_MS,
            kind,
            spin: (n as u8).wrapping_mul(3),
        };
        self.casing_head = (self.casing_head + 1) % CASINGS;
    }

    fn emit_debris(
        &mut self,
        x: Fixed,
        z: Fixed,
        color: Color,
        top_color: Color,
        count: usize,
        size_px: u8,
    ) {
        for i in 0..count {
            let h = self.debris_head as i32 + i as i32 * 13;
            let ang = Fixed::from_ratio((h * 47).rem_euclid(628), 100);
            let speed = Fixed::from_int(52 + (h * 29).rem_euclid(88));
            let vx = Fixed::cos_rad(ang) * speed;
            let vz = Fixed::sin_rad(ang) * speed;
            let vh = Fixed::from_int(96 + (h * 31).rem_euclid(78));
            self.debris[self.debris_head] = DebrisCube {
                x,
                z,
                h: Fixed::from_int(10 + (h * 7).rem_euclid(12)),
                vx,
                vz,
                vh,
                life_ms: DEBRIS_LIFE_MS,
                size_px: if (i & 1) == 0 {
                    size_px
                } else {
                    size_px.saturating_sub(1).max(3)
                },
                color,
                top_color,
            };
            self.debris_head = (self.debris_head + 1) % DEBRIS;
        }
    }

    /// `(x, z, h, life_frac, size_px, color, top_color)` for 3D bouncing voxel debris cubes.
    pub fn debris(
        &self,
    ) -> impl Iterator<Item = (Fixed, Fixed, Fixed, Fixed, u8, Color, Color)> + '_ {
        self.debris.iter().filter(|b| b.life_ms > 0).map(|b| {
            (
                b.x,
                b.z,
                b.h,
                Fixed::from_ratio(b.life_ms as i32, DEBRIS_LIFE_MS as i32),
                b.size_px,
                b.color,
                b.top_color,
            )
        })
    }

    /// Combo Heat tier (`0 = hidden`, `1 = HOTFIX`, `2 = ROLLBACK`, `3 = FORCE PUSH`, `4 = P0!`).
    pub const fn combo_tier(&self) -> u8 {
        match self.combo_count {
            0..=4 => 0,
            5..=11 => 1,
            12..=24 => 2,
            25..=44 => 3,
            _ => 4,
        }
    }

    /// `(x, z, y_lift, life_frac, size_px, bright)` for active 2px footstep/dash dust puffs.
    pub fn dusts(&self) -> impl Iterator<Item = (Fixed, Fixed, Fixed, Fixed, u8, bool)> + '_ {
        self.dusts.iter().filter(|d| d.life_ms > 0).map(|d| {
            (
                d.x,
                d.z,
                d.y_lift,
                Fixed::from_ratio(d.life_ms as i32, d.total_ms as i32),
                d.size_px,
                d.bright,
            )
        })
    }

    /// `(x, z, height, life_frac, kind, spin)` for bouncing & floor-resting spent casings.
    pub fn casings(&self) -> impl Iterator<Item = (Fixed, Fixed, Fixed, Fixed, u8, u8)> + '_ {
        let head = self.casing_head;
        (0..CASINGS).filter_map(move |offset| {
            let c = self.casings[(head + offset) % CASINGS];
            (c.life_ms > 0).then(|| {
                (
                    c.x,
                    c.z,
                    c.h,
                    Fixed::from_ratio(c.life_ms as i32, CASING_LIFE_MS as i32),
                    c.kind,
                    c.spin,
                )
            })
        })
    }

    fn decal(&mut self, x: Fixed, y: Fixed, radius: Fixed, kind: u8, seed: u32) {
        self.decals[self.decal_head] = Decal {
            x,
            y,
            radius,
            kind,
            life_ms: DECAL_LIFE_MS,
            seed,
        };
        self.decal_head = (self.decal_head + 1) % DECALS;
    }

    /// (centre, radius, kind, life fraction, seed) for ground decals, yielded
    /// strictly oldest-to-newest so newer craters always layer on top without
    /// Z-order flips when the ring buffer wraps.
    pub fn decals(&self) -> impl Iterator<Item = (Point, Fixed, u8, Fixed, u32)> + '_ {
        let head = self.decal_head;
        (0..DECALS).filter_map(move |offset| {
            let d = self.decals[(head + offset) % DECALS];
            (d.life_ms > 0).then(|| {
                (
                    Point::new(d.x, d.y),
                    d.radius,
                    d.kind,
                    Fixed::from_ratio(d.life_ms as i32, DECAL_LIFE_MS as i32),
                    d.seed,
                )
            })
        })
    }

    /// (position, life fraction, color, shape, rotation) for element bits.
    pub fn bits(&self) -> impl Iterator<Item = (Point, Fixed, Color, u8, Fixed, bool)> + '_ {
        self.bits.iter().filter(|b| b.life > Fixed::ZERO).map(|b| {
            (
                Point::new(b.x, b.y),
                b.life / b.total,
                b.color,
                b.shape,
                b.rot,
                b.friendly,
            )
        })
    }

    /// (centre, aim, arc, reach, thrust, wide, colour, life fraction) for melee arcs.
    #[allow(clippy::type_complexity)]
    pub fn swings(
        &self,
    ) -> impl Iterator<Item = (Point, Fixed, Fixed, Fixed, bool, bool, Color, Fixed)> + '_ {
        self.swings
            .iter()
            .filter(|s| s.life > Fixed::ZERO)
            .map(|s| {
                (
                    Point::new(s.x, s.y),
                    s.aim,
                    s.arc,
                    s.reach,
                    s.thrust,
                    s.wide,
                    s.color,
                    s.life / s.total,
                )
            })
    }

    /// (centre, radius, colour, life fraction, seed) for death collapses.
    pub fn deaths(&self) -> impl Iterator<Item = (Point, Fixed, Color, Fixed, u32)> + '_ {
        self.deaths
            .iter()
            .filter(|d| d.life > Fixed::ZERO)
            .map(|d| {
                (
                    Point::new(d.x, d.y),
                    d.radius,
                    d.color,
                    d.life / d.total,
                    d.seed,
                )
            })
    }

    /// (centre, burrow, colour, life fraction) for spawn landings.
    pub fn spawns(&self) -> impl Iterator<Item = (Point, bool, Color, Fixed)> + '_ {
        self.spawns
            .iter()
            .filter(|s| s.life > Fixed::ZERO)
            .map(|s| (Point::new(s.x, s.y), s.burrow, s.color, s.life / s.total))
    }
}

/// Spent casing style for ranged / mechanical / cyber weapons (`None` for bows & pure magic).
fn casing_kind_of(weapon: crate::data::WeaponId) -> Option<u8> {
    use crate::data::{WeaponId, WeaponLook};
    match weapon {
        WeaponId::KeyboardWarrior => return Some(1),
        WeaponId::CopyPaste | WeaponId::Bsod | WeaponId::MergeConflict => return Some(2),
        _ => {}
    }
    match weapon.def().look {
        WeaponLook::Pistol => Some(0),
        WeaponLook::BurstShell => Some(3),
        _ => None,
    }
}

/// Element family of a weapon: 1 fire, 2 ice, 3 lightning, 4 arcane, 5 explosive.
fn element_of(weapon: Option<crate::data::WeaponId>) -> u8 {
    let Some(id) = weapon else { return 0 };
    match id {
        crate::data::WeaponId::KeyboardWarrior => return 6,
        crate::data::WeaponId::CopyPaste => return 7,
        crate::data::WeaponId::Bsod => return 8,
        _ => {}
    }
    let tags = id.def().tags;
    if tags.contains(&crate::data::WeaponTag::Fire) {
        1
    } else if tags.contains(&crate::data::WeaponTag::Ice) {
        2
    } else if tags.contains(&crate::data::WeaponTag::Lightning) {
        3
    } else if tags.contains(&crate::data::WeaponTag::Explosive) {
        5
    } else if tags.contains(&crate::data::WeaponTag::Arcane) {
        4
    } else {
        0
    }
}

/// Kill / collapse colour by family and size; bosses keep their violet.
fn kill_color(kind: crate::data::EnemyId, boss: bool) -> Color {
    use crate::data::EnemyId as E;
    if boss {
        return Color::rgb(220, 120, 240);
    }
    match kind {
        E::Chaser | E::HeavyChaser | E::Butcher => Color::rgb(235, 120, 90),
        E::Runner | E::Charger => Color::rgb(240, 170, 90),
        E::Tank | E::Golem | E::Turret => Color::rgb(170, 160, 150),
        E::Shooter | E::Wraith => Color::rgb(190, 140, 230),
        E::Exploder | E::Brood => Color::rgb(250, 190, 80),
        E::Splitter | E::Swarm | E::BigSwarm | E::Burrower => Color::rgb(160, 210, 120),
        E::Healer => Color::rgb(150, 230, 170),
        _ => Color::rgb(230, 150, 100),
    }
}

/// Melee arc colour by weapon family.
fn swing_color(weapon: crate::data::WeaponId) -> Color {
    match element_of(Some(weapon)) {
        1 => Color::rgb(255, 160, 70),
        2 => Color::rgb(160, 220, 250),
        3 => Color::rgb(250, 240, 150),
        4 => Color::rgb(200, 150, 250),
        5 => Color::rgb(255, 190, 110),
        _ => {
            let tags = weapon.def().tags;
            if tags.contains(&crate::data::WeaponTag::Pierce) {
                Color::rgb(220, 230, 250)
            } else if tags.contains(&crate::data::WeaponTag::Blunt) {
                Color::rgb(235, 220, 190)
            } else {
                Color::rgb(240, 240, 250)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damage_totals_are_local_to_a_short_burst_on_one_target() {
        let mut fx = Fx::new();
        for uid in [1, 2, 1] {
            fx.number(Some(uid), Fixed::ZERO, Fixed::ZERO, 5, uid == 1, false);
            fx.tick(48);
        }
        assert_eq!(fx.numbers().count(), 2);
        assert_eq!(fx.numbers().next().unwrap().value, 10);
        fx.tick(220);
        fx.number(Some(1), Fixed::ONE, Fixed::ZERO, 3, false, false);
        let n = fx.numbers().next().unwrap();
        assert_eq!((n.value, n.crit, n.x), (3, false, Fixed::ONE));
        fx.tick(800);
        assert_eq!(fx.numbers().count(), 0);
    }

    #[test]
    fn decals_fade_smoothly_at_high_refresh_order_oldest_first_and_clear_on_floor() {
        let mut fx = Fx::new();
        fx.decal(
            Fixed::from_int(10),
            Fixed::from_int(20),
            Fixed::from_int(30),
            0,
            1,
        );
        // Even at 120 Hz (8 ms ticks), decals must strictly decay rather than truncating to 0.
        for _ in 0..100 {
            fx.tick(8);
        }
        let life_after_800ms = fx.decals().next().expect("still alive").3;
        assert!(
            life_after_800ms < Fixed::from_ratio(95, 100),
            "decal must visibly fade at 120 Hz, got {life_after_800ms:?}"
        );

        // Fill past DECALS so ring buffer wraps around, ensuring oldest-to-newest order.
        for i in 0..(DECALS as i32 + 5) {
            fx.decal(
                Fixed::from_int(i),
                Fixed::ZERO,
                Fixed::from_int(20),
                0,
                i as u32,
            );
            fx.tick(16);
        }
        let seeds: Vec<u32> = fx.decals().map(|d| d.4).collect();
        assert_eq!(seeds.len(), DECALS);
        assert!(
            seeds.windows(2).all(|w| w[0] < w[1]),
            "decals must iterate strictly oldest-to-newest across ring wrap: {seeds:?}"
        );

        // Floor transition must wipe stale floor decals cleanly.
        fx.ingest(&SimEvent::FloorEntered { floor: 2, lap: 0 });
        assert_eq!(fx.decals().count(), 0);

        // Single decal expires completely after DECAL_LIFE_MS at 120 Hz.
        fx.decal(Fixed::ZERO, Fixed::ZERO, Fixed::from_int(20), 0, 42);
        for _ in 0..((DECAL_LIFE_MS / 8) + 2) {
            fx.tick(8);
        }
        assert_eq!(fx.decals().count(), 0);
    }

    #[test]
    fn floor_pan_bypasses_follow_limits_but_regular_teleports_still_snap() {
        let half = [Fixed::ZERO; 2];
        let bounds = [Fixed::from_int(4000); 2];
        let origin = [Fixed::from_int(3300), Fixed::ZERO, Fixed::from_int(400)];
        let goal = [Fixed::from_int(1100), Fixed::ZERO, Fixed::from_int(1800)];
        for (touch, dt) in [(false, 16), (true, 8), (true, 33)] {
            let mut fx = Fx::new();
            fx.rig.touch = touch;
            fx.ingest(&SimEvent::FloorEntered { floor: 1, lap: 0 });
            fx.follow(origin, half, bounds, dt);
            assert_eq!(fx.cam, origin);
            fx.ingest(&SimEvent::FloorEntered { floor: 2, lap: 0 });
            let mut elapsed = 0;
            while elapsed < FLOOR_PAN_MS {
                let prev = fx.cam;
                fx.follow(goal, half, bounds, dt);
                assert!((goal[0]..=prev[0]).contains(&fx.cam[0]));
                assert!((prev[2]..=goal[2]).contains(&fx.cam[2]));
                if elapsed == 0 {
                    assert!(fx.cam[0] < origin[0] && fx.cam[0] > Fixed::from_int(2600));
                }
                elapsed += dt;
            }
            assert_eq!(fx.cam, goal);
            assert!(fx.floor_pan.is_none());
            assert_eq!(fx.dusts().count(), 0);
            fx.follow(origin, half, bounds, dt);
            assert_eq!(fx.cam, origin);
        }
    }

    #[test]
    fn dash_turn_foot_dust_and_bouncing_shell_casings_work_and_clear_on_floor() {
        let mut fx = Fx::new();
        let half = [Fixed::from_int(200), Fixed::from_int(200)];
        let bounds = [Fixed::from_int(1000), Fixed::from_int(1000)];
        // Prime camera & player position.
        fx.follow(
            [Fixed::from_int(400), Fixed::ZERO, Fixed::from_int(400)],
            half,
            bounds,
            16,
        );
        // High-speed dash step (`+8` units in 16 ms = `500` units/s) kicks up dust puffs!
        fx.follow(
            [Fixed::from_int(408), Fixed::ZERO, Fixed::from_int(400)],
            half,
            bounds,
            16,
        );
        assert!(fx.dusts().count() >= 2, "dash must kick up 2px foot dust");

        // Pistol-look shot ejects a brass casing that starts airborne, bounces, and rests on floor.
        let pistol = crate::data::WeaponId::ALL
            .into_iter()
            .find(|w| w.def().look == crate::data::WeaponLook::Pistol)
            .expect("pistol-look weapon exists");
        fx.ingest(&SimEvent::ShotFired {
            x: Fixed::from_int(400),
            y: Fixed::from_int(400),
            weapon: pistol,
            aim: Fixed::ZERO,
            slot: 0,
        });
        assert_eq!(fx.casings().count(), 1);
        let initial_h = fx.casings().next().unwrap().2;
        assert!(initial_h > Fixed::ZERO, "fresh casing must start airborne");
        // Tick ~1.2 s until casing settles cleanly at h == 0 while still resting on floor.
        for _ in 0..75 {
            fx.tick(16);
        }
        let settled = fx
            .casings()
            .next()
            .expect("casing should still rest on floor");
        assert_eq!(settled.2, Fixed::ZERO, "casing must settle on floor");

        // Floor transition wipes transient dust & casings.
        fx.ingest(&SimEvent::FloorEntered { floor: 2, lap: 0 });
        assert_eq!(fx.dusts().count(), 0);
        assert_eq!(fx.casings().count(), 0);

        // Shattering a prop emits 3D bouncing voxel debris cubes, and rapid kills
        // climb Combo Heat tiers + trigger micro-hitstop on heavy boss impacts.
        fx.ingest(&SimEvent::PropDestroyed {
            kind: crate::sim::PropKind::CubiclePartition,
            x: Fixed::from_int(300),
            y: Fixed::from_int(300),
        });
        assert!(fx.debris().count() >= 7);
        for _ in 0..12 {
            fx.ingest(&SimEvent::EnemyKilled {
                uid: 1,
                x: Fixed::from_int(320),
                y: Fixed::from_int(320),
                boss: false,
                kind: crate::data::EnemyId::Chaser,
            });
        }
        assert_eq!(fx.combo_count, 12);
        assert_eq!(fx.combo_tier(), 2);
        fx.ingest(&SimEvent::BossStaggered {
            uid: 1,
            x: Fixed::from_int(320),
            y: Fixed::from_int(320),
        });
        assert!(fx.hitstop_ms >= 40);

        // PropSurprise VFX emit rings, sparks, bits, dust puffs, and camera punch.
        for kind in [
            PropSurpriseKind::Coins,
            PropSurpriseKind::Jackpot,
            PropSurpriseKind::Recovery,
            PropSurpriseKind::GearCrate,
            PropSurpriseKind::GearPedestal,
            PropSurpriseKind::Ambush,
            PropSurpriseKind::AmbushElite,
        ] {
            let mut pfx = Fx::new();
            pfx.ingest(&SimEvent::PropSurprise {
                kind,
                x: Fixed::from_int(420),
                y: Fixed::from_int(360),
            });
            assert!(pfx.rings().count() >= 1, "{kind:?} must emit a ring");
            if matches!(
                kind,
                PropSurpriseKind::GearCrate | PropSurpriseKind::GearPedestal
            ) {
                assert!(pfx.bits().count() >= 12);
                assert!(pfx.shake > 0.0);
            } else {
                assert!(pfx.sparks().count() >= 6, "{kind:?} must emit sparks");
            }
            if matches!(
                kind,
                PropSurpriseKind::Ambush | PropSurpriseKind::AmbushElite
            ) {
                assert!(pfx.dusts().count() >= 4);
                assert!(pfx.shake > 0.0);
            }
        }
    }

    #[test]
    fn graze_is_wired_and_throttled_to_four_per_frame() {
        let mut fx = Fx::new();
        for i in 0..10 {
            fx.ingest(&SimEvent::Graze {
                x: Fixed::from_int(100 + i),
                y: Fixed::from_int(100),
            });
        }
        assert_eq!(
            fx.rings().count(),
            4,
            "graze must throttle to <= 4 rings/frame"
        );
        assert_eq!(
            fx.sparks().count(),
            16,
            "4 sparks per throttled graze burst"
        );

        // Next frame resets the throttle cleanly.
        fx.tick(16);
        fx.ingest(&SimEvent::Graze {
            x: Fixed::from_int(120),
            y: Fixed::from_int(120),
        });
        assert_eq!(fx.rings().count(), 5);
    }

    #[test]
    fn v17_combat_events_player_hit_numbers_melee_reach_and_muzzle_sparks() {
        // PlayerHit in ingest_contact does not emit a duplicate off-white positive number;
        // player_hit_number emits negative crimson (HP) / bright cyan (shield-only) entries.
        let mut fx = Fx::new();
        fx.ingest(&SimEvent::PlayerHit {
            amount: Fixed::from_int(12),
            x: Fixed::from_int(200),
            y: Fixed::from_int(200),
        });
        assert_eq!(fx.numbers().count(), 0);
        fx.player_hit_number(12, Fixed::from_int(200), Fixed::from_int(200), false);
        fx.player_hit_number(8, Fixed::from_int(205), Fixed::from_int(200), true);
        let nums: Vec<Number> = fx.numbers().copied().collect();
        assert_eq!(nums.len(), 2);
        assert_eq!(
            (nums[0].value, nums[0].player_hit, nums[0].shield_only),
            (-12, true, false)
        );
        assert_eq!(
            (nums[1].value, nums[1].player_hit, nums[1].shield_only),
            (-8, true, true)
        );

        // ShieldBroken: cyan diamond ring (kind 7) + 8 crystal shards + light shake.
        let mut sfx = Fx::new();
        sfx.ingest(&SimEvent::ShieldBroken {
            x: Fixed::from_int(150),
            y: Fixed::from_int(150),
        });
        assert!(sfx.rings().any(|r| r.4 == 7 && !r.5));
        assert_eq!(sfx.bits().count(), 8);
        assert!(sfx.shake > 0.0);

        // BlackHoleBurst: implosion ring (kind 8) + debris.
        let mut bh = Fx::new();
        bh.ingest(&SimEvent::BlackHoleBurst {
            x: Fixed::from_int(180),
            y: Fixed::from_int(180),
            count: 8,
        });
        assert!(bh.rings().any(|r| r.4 == 8));
        assert!(bh.debris().count() >= 6);
        assert!(bh.shake > 0.0);

        // VaultBreached: alarm sparks + rings + shake.
        let mut vb = Fx::new();
        vb.ingest(&SimEvent::VaultBreached {
            x: Fixed::from_int(220),
            y: Fixed::from_int(220),
        });
        assert!(vb.rings().count() >= 2);
        assert!(vb.sparks().count() >= 16);
        assert!(vb.shake > 1.0);

        // PerformanceRoulette outcome 4: crimson warning spark ring (kind 4) + shake.
        let mut pr = Fx::new();
        pr.ingest(&SimEvent::FacilityUsed {
            kind: crate::sim::PropKind::PerformanceRoulette,
            outcome: 4,
            x: Fixed::from_int(240),
            y: Fixed::from_int(240),
        });
        assert!(pr.rings().any(|r| r.4 == 4 && r.3.r > 200 && r.3.g < 100));
        assert!(pr.sparks().count() >= 14);
        assert!(pr.shake > 0.5);

        // WeakpointHit: directional micro-punch + bright flash ring.
        let mut wp = Fx::new();
        wp.player = [Fixed::from_int(100), Fixed::ZERO, Fixed::from_int(100)];
        wp.ingest(&SimEvent::WeakpointHit {
            x: Fixed::from_int(200),
            y: Fixed::from_int(100),
        });
        assert!(wp.punch[0] > Fixed::from_int(3));
        assert!(wp.rings().count() >= 2);
        wp.tick(400);
        assert_eq!(wp.punch, [Fixed::ZERO; 2]);

        // MeleeSwing scales reach from weapon.def().range rather than hardcoded 36/52.
        let mut ms = Fx::new();
        for (weapon, thrust) in [
            (crate::data::WeaponId::FastClub, false),
            (crate::data::WeaponId::WarCleaver, false),
            (crate::data::WeaponId::Thrust, true),
        ] {
            ms.ingest(&SimEvent::MeleeSwing {
                slot: 0,
                weapon,
                x: Fixed::from_int(100),
                y: Fixed::from_int(100),
                aim: Fixed::ZERO,
                arc: Fixed::ONE,
                thrust,
            });
        }
        let reaches: Vec<Fixed> = ms.swings().map(|s| s.3).collect();
        assert_eq!(reaches.len(), 3);
        assert!(
            reaches[1] > reaches[0] + Fixed::from_int(30),
            "WarCleaver (range 160) must reach much further than FastClub (range 60): {reaches:?}"
        );
        assert!(
            reaches[2] > reaches[0] + Fixed::from_int(15),
            "Thrust (range 95) must exceed FastClub (range 60): {reaches:?}"
        );

        // Player vs Enemy muzzle sparks have distinct colors and friendly flags.
        let mut mz = Fx::new();
        mz.ingest(&SimEvent::ShotFired {
            slot: 0,
            weapon: crate::data::WeaponId::Missile,
            x: Fixed::from_int(100),
            y: Fixed::from_int(100),
            aim: Fixed::ZERO,
        });
        let player_sparks: Vec<_> = mz.sparks().collect();
        assert!(player_sparks.len() >= 2);
        assert!(
            player_sparks
                .iter()
                .all(|s| s.3 && s.2.r > 200 && s.2.g > 180)
        );

        let mut emz = Fx::new();
        emz.ingest(&SimEvent::EnemyShot {
            x: Fixed::from_int(200),
            y: Fixed::from_int(100),
        });
        let enemy_sparks: Vec<_> = emz.sparks().collect();
        assert!(enemy_sparks.len() >= 2);
        assert!(
            enemy_sparks
                .iter()
                .all(|s| !s.3 && s.2.r > 200 && s.2.g < 100)
        );
    }

    #[test]
    fn atmosphere_tracks_floor_entered_ticks_and_resets_with_fx() {
        use super::super::atmosphere::{BIOME_CLASSIC, BIOME_PENTHOUSE_4F, BIOME_VOID_404};

        let mut fx = Fx::new();
        assert_eq!(fx.atmosphere.biome(), BIOME_CLASSIC);

        fx.ingest(&SimEvent::FloorEntered { floor: 4, lap: 0 });
        assert_eq!(fx.atmosphere.biome(), BIOME_PENTHOUSE_4F);
        let before = *fx.atmosphere.motes();
        fx.tick(64);
        let after = *fx.atmosphere.motes();
        assert_ne!(before, after, "Fx::tick must advance atmosphere motes");

        fx.ingest(&SimEvent::FloorEntered { floor: 6, lap: 0 });
        assert_eq!(fx.atmosphere.biome(), BIOME_VOID_404);

        fx.reset_run();
        assert_eq!(fx.atmosphere.biome(), BIOME_CLASSIC);
    }
}
