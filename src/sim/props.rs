//! 3D destructible office props (512-slot fixed pool), clustered floor zones
//! (32-slot fixed pool), three-element ground surface reactions (32-slot fixed
//! pool), and glowing 3D artifact pedestals (16-slot fixed pool). Pure
//! fixed-point, zero heap allocation.

use mirui::types::Fixed;

use super::events::{ElementReactionKind, InternEventKind, PropSurpriseKind};
use super::pickups::{Hazard, HazardKind, PickupKind};
use super::projectiles::{ProjStyle, Projectile};
use super::shop::{OfferKind, debt_cost_for_tier, offer_effective_tier};
use super::synergy::AstFlags;
use super::{
    InternAlly, MAX_ENEMIES, MAX_HAZARDS, MAX_PICKUPS, MAX_PROJECTILES, Mobility, Phase, RoomKind,
    Sim, SimEvent, TaintedKind, dist, intern_max_hp,
};
use crate::data::{
    ActiveArtifactId, EnemyId, HotfixMacroId, ItemEffect, ItemId, ItemPool, MiddlewareId, Stat,
    TransformTag, item_pool, item_transform_tag,
};

pub const MAX_PROPS: usize = 512;
pub const MAX_FLOOR_ZONES: usize = 64;
pub const MAX_PATCHES: usize = 32;
pub const MAX_PEDESTALS: usize = 16;
/// Telegraphed warning window (`0.45s`) before a furniture ambush enemy materializes.
pub const PROP_AMBUSH_DELAY: Fixed = Fixed::from_ratio(45, 100);

/// Destructible / interactive 3D world props.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum PropKind {
    #[default]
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
    Planter = 12,
    TaskChair = 13,
    Whiteboard = 14,
    Archive = 15,
    TeaCart = 16,
    CableReel = 17,
    Couch = 18,
    Bollard = 19,
    CubiclePartition = 20,
    ConferenceTable = 21,
    ReceptionDesk = 22,
    WaterDispenser = 23,
    PerformanceRoulette = 24,
    RefactorTerminal = 25,
    InternDesk = 26,
}

impl PropKind {
    /// Furnishings obey collisions and manual / directional fire. Pure auto-aim
    /// leaves them in place so they remain useful as cover.
    pub const fn furnishing(self) -> bool {
        matches!(
            self,
            Self::Planter
                | Self::TaskChair
                | Self::Whiteboard
                | Self::Archive
                | Self::TeaCart
                | Self::CableReel
                | Self::Couch
                | Self::Bollard
                | Self::CubiclePartition
                | Self::ConferenceTable
                | Self::ReceptionDesk
        )
    }

    /// True for waist-high decorative office furniture that projectiles can
    /// chip/shatter on the way through without swallowing the player's shot.
    /// Tall/tactical props (pillars, servers, elemental barrels, vending, shopkeeper)
    /// stop projectiles cleanly for reliable cover and instant combo triggers.
    pub const fn shot_pass_through(self) -> bool {
        self.furnishing() || matches!(self, Self::CubicleDesk)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Prop {
    pub active: bool,
    pub kind: PropKind,
    pub x: Fixed,
    pub y: Fixed,
    pub radius: Fixed,
    pub hp: Fixed,
    pub max_hp: Fixed,
    /// Fuse countdown for ExplosiveBattery, or hit counter for Shopkeeper robbery easter egg.
    pub timer: Fixed,
    pub room_id: u8,
    pub hits: u8,
    /// Explicit facing direction (`0 = auto`, `1 = 0°/S`, `2 = -90°/W`, `3 = 180°/N`, `4 = 90°/E`).
    pub facing: u8,
}

impl Prop {
    pub const fn is_facility(self) -> bool {
        matches!(
            self.kind,
            PropKind::PerformanceRoulette | PropKind::RefactorTerminal | PropKind::InternDesk
        )
    }

    pub const fn blocks_actor(self) -> bool {
        self.active
            && (self.kind.furnishing()
                || matches!(
                    self.kind,
                    PropKind::CubicleDesk
                        | PropKind::LootServerBlue
                        | PropKind::ExplosiveBattery
                        | PropKind::CoffeeMachine
                        | PropKind::OilDrum
                        | PropKind::CryoTank
                        | PropKind::StonePillar
                        | PropKind::VendingShredder
                        | PropKind::WaterDispenser
                        | PropKind::PerformanceRoulette
                        | PropKind::RefactorTerminal
                        | PropKind::InternDesk
                ))
    }

    pub const fn destructible(self) -> bool {
        !self.is_facility()
            && (self.blocks_actor()
                || self.active
                    && matches!(self.kind, PropKind::Shopkeeper | PropKind::TaintedCloset))
    }
}

/// Three primary elements + three cross-element reactions on the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum SurfaceKind {
    #[default]
    Coffee = 0,
    Oil = 1,
    Cryo = 2,
    BurningOil = 3,
    SteamMist = 4,
    IcedAmericano = 5,
}

/// Element stimulus applied to ground surfaces when attacks hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementStimulus {
    Lightning,
    Fire,
    Cryo,
    PhysicalCrit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SurfacePatch {
    pub active: bool,
    pub kind: SurfaceKind,
    pub x: Fixed,
    pub y: Fixed,
    pub radius: Fixed,
    pub life: Fixed,
    pub max_life: Fixed,
    pub shock_flash: Fixed,
    pub tick_cd: Fixed,
}

/// Glowing 3D world pedestal displaying a Weapon, RuleBreaker Item, Middleware, or Active Artifact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pedestal {
    pub active: bool,
    pub kind: OfferKind,
    /// The other face of a Minimalist Architect pedestal, once first rolled.
    pub alternate: Option<OfferKind>,
    pub x: Fixed,
    pub y: Fixed,
    pub price: i32,
    pub room_id: u8,
    pub is_vault: bool,
    pub is_angel: bool,
}

impl Default for OfferKind {
    fn default() -> Self {
        OfferKind::Item(crate::data::ItemId::LifeStone, 1)
    }
}

/// Architectural carpet / mosaic / cold-aisle floor inlay zones bound directly
/// to clustered office furniture stamps (zero heap allocation).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum FloorZoneKind {
    #[default]
    None = 0,
    CarpetWork = 1,
    CarpetBoard = 2,
    TilePantry = 3,
    ColdAisle = 4,
    CarpetReception = 5,
    CarpetLounge = 6,
    Caution = 7,
}

impl FloorZoneKind {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::None),
            1 => Some(Self::CarpetWork),
            2 => Some(Self::CarpetBoard),
            3 => Some(Self::TilePantry),
            4 => Some(Self::ColdAisle),
            5 => Some(Self::CarpetReception),
            6 => Some(Self::CarpetLounge),
            7 => Some(Self::Caution),
            _ => None,
        }
    }
}

/// World-space rectangle of a functional office floor inlay zone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FloorZone {
    pub active: bool,
    pub kind: FloorZoneKind,
    pub room_id: u8,
    pub x: i16,
    pub y: i16,
    pub w: i16,
    pub h: i16,
}

/// Per-floor (Tower) or per-wave (Classic) anti-farm furniture scavenge budget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScavengeBudget {
    /// Total materials dropped by furniture this floor (Tower) or wave (Classic).
    pub materials: u8,
    /// Number of gear drops (Crate or Free 3D Pedestal) this floor / wave.
    pub gear_drops: u8,
    /// Number of health/shield recovery drops this floor / wave.
    pub recovery_drops: u8,
    /// Number of ambush monsters triggered this floor / wave.
    pub ambushes: u8,
}

/// Consolidated zero-alloc world-prop, floor-zone, surface-reaction & pedestal container.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPropsState {
    pub props: [Prop; MAX_PROPS],
    pub zones: [FloorZone; MAX_FLOOR_ZONES],
    pub patches: [SurfacePatch; MAX_PATCHES],
    pub pedestals: [Pedestal; MAX_PEDESTALS],
    /// Player standing inside Coffee / Cryo / SteamMist / IcedAmericano buffs.
    pub player_coffee_haste: bool,
    pub player_cryo_skate: bool,
    pub player_steam_dodge: bool,
    pub player_iced_americano: bool,
    /// Shop robbery easter egg: attacking the Atrium shopkeeper >= 3 times turns all shop pedestals free!
    pub shop_robbed: bool,
    /// Anti-farm budget counters for destructible furniture scavenge & ambushes.
    pub scavenge: ScavengeBudget,
}

impl Default for WorldPropsState {
    fn default() -> Self {
        Self {
            props: [Prop::default(); MAX_PROPS],
            zones: [FloorZone::default(); MAX_FLOOR_ZONES],
            patches: [SurfacePatch::default(); MAX_PATCHES],
            pedestals: [Pedestal::default(); MAX_PEDESTALS],
            player_coffee_haste: false,
            player_cryo_skate: false,
            player_steam_dodge: false,
            player_iced_americano: false,
            shop_robbed: false,
            scavenge: ScavengeBudget::default(),
        }
    }
}

impl WorldPropsState {
    pub fn clear(&mut self) {
        self.props = [Prop::default(); MAX_PROPS];
        self.zones = [FloorZone::default(); MAX_FLOOR_ZONES];
        self.patches = [SurfacePatch::default(); MAX_PATCHES];
        self.pedestals = [Pedestal::default(); MAX_PEDESTALS];
        self.player_coffee_haste = false;
        self.player_cryo_skate = false;
        self.player_steam_dodge = false;
        self.player_iced_americano = false;
        self.shop_robbed = false;
        self.scavenge = ScavengeBudget::default();
    }
}

impl Sim {
    /// Register an architectural floor inlay rectangle under a furniture cluster.
    pub fn add_floor_zone(
        &mut self,
        kind: FloorZoneKind,
        room_id: u8,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> bool {
        if kind == FloorZoneKind::None || w <= 0 || h <= 0 {
            return false;
        }
        let Some(slot) = self.world_props.zones.iter_mut().find(|z| !z.active) else {
            return false;
        };
        *slot = FloorZone {
            active: true,
            kind,
            room_id,
            x: x.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            y: y.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            w: w.clamp(1, i32::from(i16::MAX)) as i16,
            h: h.clamp(1, i32::from(i16::MAX)) as i16,
        };
        true
    }

    /// Spawn a 3D world prop into the 512-slot fixed pool with auto facing (`0`).
    pub fn spawn_prop(&mut self, kind: PropKind, x: Fixed, y: Fixed, room_id: u8) -> bool {
        self.spawn_prop_faced(kind, x, y, room_id, 0)
    }

    /// Spawn a 3D world prop with an explicit facing (`0 = auto`, `1 = S/0°`,
    /// `2 = W/-90°`, `3 = N/180°`, `4 = E/90°`).
    pub fn spawn_prop_faced(
        &mut self,
        kind: PropKind,
        x: Fixed,
        y: Fixed,
        room_id: u8,
        facing: u8,
    ) -> bool {
        let (hp, radius) = Self::prop_size(kind);
        let (x, y) = self.floor_drop(x, y, radius);
        let Some(slot) = self.world_props.props.iter_mut().find(|p| !p.active) else {
            return false;
        };
        *slot = Prop {
            active: true,
            kind,
            x,
            y,
            radius,
            hp,
            max_hp: hp,
            timer: Fixed::ZERO,
            room_id,
            hits: 0,
            facing,
        };
        true
    }

    pub(super) const fn prop_size(kind: PropKind) -> (Fixed, Fixed) {
        match kind {
            PropKind::CubicleDesk => (Fixed::from_int(40), Fixed::from_int(18)),
            PropKind::LootServerBlue => (Fixed::from_int(60), Fixed::from_int(19)),
            PropKind::ExplosiveBattery => (Fixed::from_int(25), Fixed::from_int(18)),
            PropKind::CoffeeMachine => (Fixed::from_int(35), Fixed::from_int(18)),
            PropKind::OilDrum => (Fixed::from_int(35), Fixed::from_int(18)),
            PropKind::CryoTank => (Fixed::from_int(35), Fixed::from_int(18)),
            PropKind::StonePillar => (Fixed::from_int(180), Fixed::from_int(26)),
            PropKind::VendingShredder => (Fixed::from_int(50), Fixed::from_int(22)),
            PropKind::Shopkeeper => (Fixed::from_int(999), Fixed::from_int(24)),
            PropKind::GlitchRift | PropKind::ElevatorPortal => {
                (Fixed::from_int(999), Fixed::from_int(32))
            }
            PropKind::TaintedCloset => (Fixed::from_int(30), Fixed::from_int(26)),
            PropKind::Planter => (Fixed::from_int(12), Fixed::from_int(13)),
            PropKind::TaskChair => (Fixed::from_int(10), Fixed::from_int(11)),
            PropKind::Whiteboard => (Fixed::from_int(24), Fixed::from_int(16)),
            PropKind::Archive => (Fixed::from_int(54), Fixed::from_int(16)),
            PropKind::TeaCart => (Fixed::from_int(20), Fixed::from_int(14)),
            PropKind::CableReel => (Fixed::from_int(32), Fixed::from_int(16)),
            PropKind::Couch => (Fixed::from_int(40), Fixed::from_int(20)),
            PropKind::Bollard => (Fixed::from_int(46), Fixed::from_int(12)),
            PropKind::CubiclePartition => (Fixed::from_int(22), Fixed::from_int(10)),
            PropKind::ConferenceTable => (Fixed::from_int(55), Fixed::from_int(22)),
            PropKind::ReceptionDesk => (Fixed::from_int(70), Fixed::from_int(26)),
            PropKind::WaterDispenser => (Fixed::from_int(28), Fixed::from_int(16)),
            PropKind::PerformanceRoulette | PropKind::RefactorTerminal | PropKind::InternDesk => {
                (Fixed::from_int(999), Fixed::from_int(22))
            }
        }
    }

    /// Populate a Classic 20-Wave / Boss Rush arena with the full 4-Act × 4-blueprint
    /// architectural office floorplan (clustered layouts, aligned `FloorZone` carpets,
    /// and Frame-1 inner-viewport framing), preserving the open `122u` center spawn
    /// sanctuary and `192u×176u` cross-highways.
    pub(crate) fn spawn_classic_wave_props(&mut self) {
        self.dress_classic_office_campus(true);
    }

    pub(crate) fn dress_classic_office_campus(&mut self, clear_first: bool) {
        use super::office_stamps::{
            ColSide, OfficeTheme, PodSide, StampCtx, stamp_conference_suite, stamp_cubicle_col,
            stamp_cubicle_pod, stamp_lounge_booth, stamp_pantry_bar, stamp_perimeter_office_trim,
            stamp_secondary_bay, stamp_server_aisle,
        };
        use super::route_fork::RouteForkKind;
        use PropKind::*;

        if clear_first {
            self.world_props.clear();
        }
        let base_act = if self.mode == super::RunMode::BossRush {
            3u8
        } else {
            ((self.wave.saturating_sub(1)) / 5).min(3) as u8
        };
        // Route forks dynamically theme the whole floorplate when triggered!
        let act = if !clear_first && self.route_fork.active == RouteForkKind::PantryIncident {
            1u8
        } else if !clear_first && self.route_fork.active == RouteForkKind::ServerAnomaly {
            2u8
        } else {
            base_act
        };
        let is_boss = self.mode == super::RunMode::BossRush
            || (self.wave > 0 && self.wave.is_multiple_of(5))
            || self.route_fork.active == RouteForkKind::DoubleTrouble;
        let in_act = (self.wave.saturating_sub(1)) % 5;
        let seed_mix = (self.config.seed as u32)
            .wrapping_mul(0x9e37_79b9)
            .wrapping_add(u32::from(act) * 31)
            .wrapping_add(self.wave * 17)
            .wrapping_add(in_act * 13);
        let arch = ((seed_mix >> 3) + in_act) % 3;
        let flip_x: i32 = if (seed_mix & 1) == 0 { 1 } else { -1 };
        let flip_y: i32 = if (seed_mix & 2) == 0 { 1 } else { -1 };
        let ctx = StampCtx::classic_campus(flip_x, flip_y);
        let roll_a = seed_mix.wrapping_mul(2_246_822_519);
        let roll_b = roll_a.wrapping_add(1);

        // 1. Iconic load-bearing structural columns (taped with Meme posters in 3D!)
        //    framing the real 640×360 Frame-1 Top-Down viewport with a wide ring-road.
        let (col_x, col_y) = if act == 3 { (276, 144) } else { (272, 142) };
        for &(sx, sy) in &[(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            ctx.place(self, StonePillar, sx * col_x, sy * col_y, 1);
        }

        // 2. Act-specific full-floor blueprints (4 Acts × 4 layouts:
        //    3 normal archetypes + 1 monumental Boss Hall layout).
        match act {
            // ── Act I (Waves 1–5): Open-Plan Tech Office Floorplate ──
            0 => {
                stamp_perimeter_office_trim(self, &ctx, OfficeTheme::Office);
                if is_boss {
                    ctx.add_zone(self, FloorZoneKind::CarpetBoard, 0, 0, 580, 380);
                    for &(sx, sy) in &[(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                        stamp_cubicle_pod(
                            self,
                            &ctx,
                            sx * 525,
                            sy * 285,
                            3,
                            PodSide::Double,
                            Some(if sx < 0 { Planter } else { CoffeeMachine }),
                            Some(if sx < 0 { ExplosiveBattery } else { Planter }),
                        );
                    }
                    stamp_lounge_booth(self, &ctx, 0, -350, true);
                    stamp_lounge_booth(self, &ctx, 0, 350, false);
                    ctx.place(self, CoffeeMachine, -580, 0, 4);
                    ctx.place(self, WaterDispenser, 580, 0, 2);
                } else if arch == 0 {
                    // Cross-Avenue 4-Department Floorplate + North Reception + South Pantry
                    let e1 = if (roll_a & 1) == 0 {
                        CoffeeMachine
                    } else {
                        WaterDispenser
                    };
                    let e2 = if (roll_a & 2) == 0 {
                        ExplosiveBattery
                    } else {
                        OilDrum
                    };
                    let e3 = if (roll_b & 1) == 0 {
                        OilDrum
                    } else {
                        CoffeeMachine
                    };
                    let e4 = if (roll_b & 2) == 0 {
                        WaterDispenser
                    } else {
                        ExplosiveBattery
                    };
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        -476,
                        -256,
                        4,
                        PodSide::Double,
                        Some(Planter),
                        Some(e1),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        476,
                        -256,
                        4,
                        PodSide::Double,
                        Some(e2),
                        Some(Planter),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        -476,
                        256,
                        4,
                        PodSide::Double,
                        Some(Planter),
                        Some(e3),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        476,
                        256,
                        4,
                        PodSide::Double,
                        Some(e4),
                        Some(Planter),
                    );
                    ctx.add_zone(self, FloorZoneKind::CarpetReception, 0, -310, 216, 110);
                    ctx.place(self, ReceptionDesk, 0, -315, 1);
                    ctx.place(self, Planter, -78, -315, 1);
                    ctx.place(self, Planter, 78, -315, 1);
                    stamp_pantry_bar(self, &ctx, 0, 315, false);
                    stamp_secondary_bay(self, &ctx, -555, 0, OfficeTheme::Office, roll_a);
                    stamp_secondary_bay(self, &ctx, 555, 0, OfficeTheme::Office, roll_b);
                } else if arch == 1 {
                    // 3-Corridor Long Desk Runs + Flanking Meeting / Lounge Strips
                    stamp_cubicle_col(
                        self,
                        &ctx,
                        -560,
                        -180,
                        3,
                        ColSide::Double,
                        Some(CoffeeMachine),
                        Some(Planter),
                    );
                    stamp_cubicle_col(
                        self,
                        &ctx,
                        -560,
                        190,
                        3,
                        ColSide::Double,
                        Some(Planter),
                        Some(ExplosiveBattery),
                    );
                    stamp_cubicle_col(
                        self,
                        &ctx,
                        560,
                        -180,
                        3,
                        ColSide::Double,
                        Some(WaterDispenser),
                        Some(Planter),
                    );
                    stamp_cubicle_col(
                        self,
                        &ctx,
                        560,
                        190,
                        3,
                        ColSide::Double,
                        Some(Planter),
                        Some(OilDrum),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        -225,
                        -275,
                        3,
                        PodSide::Double,
                        Some(Planter),
                        Some(CoffeeMachine),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        225,
                        275,
                        3,
                        PodSide::Double,
                        Some(ExplosiveBattery),
                        Some(Planter),
                    );
                    stamp_conference_suite(self, &ctx, 265, -275, 3, true, WaterDispenser);
                    stamp_pantry_bar(self, &ctx, -265, 275, false);
                } else {
                    // Diagonal Open Studio + Agile Pods + Dual Lounge Islands
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        -475,
                        -265,
                        4,
                        PodSide::Double,
                        Some(Planter),
                        Some(CoffeeMachine),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        475,
                        265,
                        4,
                        PodSide::Double,
                        Some(ExplosiveBattery),
                        Some(Planter),
                    );
                    stamp_conference_suite(self, &ctx, 440, -260, 3, true, WaterDispenser);
                    stamp_conference_suite(self, &ctx, -440, 260, 3, true, CoffeeMachine);
                    stamp_pantry_bar(self, &ctx, -520, 0, false);
                    stamp_pantry_bar(self, &ctx, 520, 0, false);
                    stamp_lounge_booth(self, &ctx, 0, -325, true);
                    stamp_lounge_booth(self, &ctx, 0, 325, false);
                }
            }

            // ── Act II (Waves 6–10): Executive Conference Center & Panoramic Pantry Floor ──
            1 => {
                stamp_perimeter_office_trim(self, &ctx, OfficeTheme::Pantry);
                if is_boss {
                    ctx.add_zone(self, FloorZoneKind::CarpetBoard, 0, 0, 600, 390);
                    stamp_pantry_bar(self, &ctx, -530, -290, false);
                    stamp_pantry_bar(self, &ctx, 530, 290, false);
                    stamp_conference_suite(self, &ctx, 510, -290, 3, true, WaterDispenser);
                    stamp_conference_suite(self, &ctx, -510, 290, 3, true, CoffeeMachine);
                    stamp_lounge_booth(self, &ctx, -580, 0, true);
                    stamp_lounge_booth(self, &ctx, 580, 0, false);
                } else if arch == 0 {
                    // Twin Grand Boardrooms + East/West Coffee Islands + 4 Lounge Suites
                    stamp_conference_suite(self, &ctx, 0, -285, 5, true, WaterDispenser);
                    stamp_conference_suite(self, &ctx, 0, 285, 5, true, CoffeeMachine);
                    stamp_pantry_bar(self, &ctx, -540, -245, false);
                    stamp_pantry_bar(self, &ctx, 540, 245, false);
                    stamp_lounge_booth(self, &ctx, 535, -265, true);
                    stamp_lounge_booth(self, &ctx, -535, 265, false);
                    stamp_secondary_bay(self, &ctx, -555, 0, OfficeTheme::Pantry, roll_a);
                    stamp_secondary_bay(self, &ctx, 555, 0, OfficeTheme::Pantry, roll_b);
                    ctx.place(self, OilDrum, -310, 0, 4);
                    ctx.place(self, OilDrum, 310, 0, 2);
                } else if arch == 1 {
                    // 4 Enclosed Meeting/Pantry Suites + Central Café Plaza Corners
                    stamp_conference_suite(self, &ctx, -488, -275, 3, true, WaterDispenser);
                    stamp_conference_suite(self, &ctx, 488, -275, 3, true, CoffeeMachine);
                    stamp_pantry_bar(self, &ctx, -490, 275, false);
                    stamp_pantry_bar(self, &ctx, 490, 275, false);
                    stamp_lounge_booth(self, &ctx, -560, 0, true);
                    stamp_lounge_booth(self, &ctx, 560, 0, false);
                    stamp_lounge_booth(self, &ctx, 0, -330, true);
                    stamp_lounge_booth(self, &ctx, 0, 330, false);
                    ctx.place(self, ExplosiveBattery, -255, -200, 1);
                    ctx.place(self, CoffeeMachine, 255, -200, 1);
                    ctx.place(self, OilDrum, -255, 200, 3);
                    ctx.place(self, WaterDispenser, 255, 200, 3);
                } else {
                    // Panoramic Café Campus: 4 Booth Islands + Twin Boardrooms + Elemental Nodes
                    stamp_pantry_bar(self, &ctx, -260, -275, false);
                    stamp_pantry_bar(self, &ctx, 260, 275, false);
                    stamp_conference_suite(self, &ctx, 470, -265, 3, true, WaterDispenser);
                    stamp_conference_suite(self, &ctx, -470, 265, 3, true, CoffeeMachine);
                    stamp_lounge_booth(self, &ctx, -565, -245, true);
                    stamp_lounge_booth(self, &ctx, 565, 245, false);
                    stamp_lounge_booth(self, &ctx, -540, 0, true);
                    stamp_lounge_booth(self, &ctx, 540, 0, false);
                    ctx.place(self, OilDrum, -330, -145, 1);
                    ctx.place(self, ExplosiveBattery, 330, 145, 3);
                }
            }

            // ── Act III (Waves 11–15): Production Datacenter Server Floor ──
            2 => {
                stamp_perimeter_office_trim(self, &ctx, OfficeTheme::Server);
                if is_boss {
                    ctx.add_zone(self, FloorZoneKind::ColdAisle, 0, 0, 590, 380);
                    for &(sx, sy) in &[(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                        stamp_server_aisle(self, &ctx, sx * 515, sy * 275, 4, true);
                    }
                    stamp_secondary_bay(self, &ctx, -565, 0, OfficeTheme::Server, roll_a);
                    stamp_secondary_bay(self, &ctx, 565, 0, OfficeTheme::Server, roll_b);
                } else if arch == 0 {
                    // 6 Full Hot/Cold Server Aisles + Ops Monitoring Wings
                    stamp_server_aisle(self, &ctx, -492, -272, 5, true);
                    stamp_server_aisle(self, &ctx, 492, -272, 5, true);
                    stamp_server_aisle(self, &ctx, -492, 272, 5, true);
                    stamp_server_aisle(self, &ctx, 492, 272, 5, true);
                    stamp_server_aisle(self, &ctx, 0, -320, 4, true);
                    stamp_server_aisle(self, &ctx, 0, 320, 4, true);
                    stamp_secondary_bay(self, &ctx, -560, 0, OfficeTheme::Server, roll_a);
                    stamp_secondary_bay(self, &ctx, 560, 0, OfficeTheme::Server, roll_b);
                } else if arch == 1 {
                    // 4 Long Vertical Server Columns + Central Compute & Ops Wings
                    stamp_server_aisle(self, &ctx, -545, -185, 4, false);
                    stamp_server_aisle(self, &ctx, -545, 195, 4, false);
                    stamp_server_aisle(self, &ctx, 545, -185, 4, false);
                    stamp_server_aisle(self, &ctx, 545, 195, 4, false);
                    stamp_server_aisle(self, &ctx, -255, -265, 3, true);
                    stamp_server_aisle(self, &ctx, 255, 265, 3, true);
                    stamp_secondary_bay(self, &ctx, 265, -265, OfficeTheme::Server, roll_a);
                    stamp_secondary_bay(self, &ctx, -265, 265, OfficeTheme::Server, roll_b);
                } else {
                    // Concentric Core Compute Hall + 4 Corner Server Banks + Duty Pods
                    stamp_server_aisle(self, &ctx, -470, -255, 4, true);
                    stamp_server_aisle(self, &ctx, 470, -255, 4, true);
                    stamp_server_aisle(self, &ctx, -470, 255, 4, true);
                    stamp_server_aisle(self, &ctx, 470, 255, 4, true);
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        0,
                        -320,
                        3,
                        PodSide::Double,
                        Some(CryoTank),
                        Some(ExplosiveBattery),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        0,
                        320,
                        3,
                        PodSide::Double,
                        Some(ExplosiveBattery),
                        Some(CryoTank),
                    );
                    ctx.place(self, CableReel, -560, 0, 4);
                    ctx.place(self, CableReel, 560, 0, 2);
                }
            }

            // ── Act IV (Waves 16–20 & Boss Rush): Executive War Room & Final Boardroom ──
            _ => {
                stamp_perimeter_office_trim(self, &ctx, OfficeTheme::Exec);
                ctx.add_zone(self, FloorZoneKind::CarpetBoard, 0, 0, 640, 390);
                if is_boss {
                    // W20 / Boss Rush: monumental perimeter architecture + open boss arena
                    stamp_conference_suite(self, &ctx, -515, -295, 3, true, WaterDispenser);
                    stamp_conference_suite(self, &ctx, 515, 295, 3, true, CoffeeMachine);
                    stamp_server_aisle(self, &ctx, 515, -285, 3, true);
                    stamp_server_aisle(self, &ctx, -515, 285, 3, true);
                    ctx.place(self, ReceptionDesk, 0, -350, 1);
                    stamp_lounge_booth(self, &ctx, 0, 350, false);
                    ctx.place(self, ExplosiveBattery, -570, 0, 4);
                    ctx.place(self, CryoTank, 570, 0, 2);
                } else if arch == 0 {
                    stamp_conference_suite(self, &ctx, -495, -265, 4, true, WaterDispenser);
                    stamp_conference_suite(self, &ctx, 495, 265, 4, true, CoffeeMachine);
                    stamp_server_aisle(self, &ctx, 495, -265, 4, true);
                    stamp_server_aisle(self, &ctx, -495, 265, 4, true);
                    ctx.place(self, ReceptionDesk, 0, -335, 1);
                    stamp_pantry_bar(self, &ctx, 0, 330, false);
                    stamp_lounge_booth(self, &ctx, -565, 0, true);
                    stamp_lounge_booth(self, &ctx, 565, 0, false);
                } else if arch == 1 {
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        -495,
                        -265,
                        4,
                        PodSide::Double,
                        Some(CoffeeMachine),
                        Some(ExplosiveBattery),
                    );
                    stamp_cubicle_pod(
                        self,
                        &ctx,
                        495,
                        -265,
                        4,
                        PodSide::Double,
                        Some(CryoTank),
                        Some(CoffeeMachine),
                    );
                    stamp_server_aisle(self, &ctx, -495, 265, 4, true);
                    stamp_server_aisle(self, &ctx, 495, 265, 4, true);
                    stamp_conference_suite(self, &ctx, 0, -330, 4, true, WaterDispenser);
                    stamp_lounge_booth(self, &ctx, -565, 0, true);
                    stamp_lounge_booth(self, &ctx, 565, 0, false);
                    stamp_pantry_bar(self, &ctx, 0, 330, false);
                } else {
                    stamp_server_aisle(self, &ctx, -540, -180, 4, false);
                    stamp_server_aisle(self, &ctx, 540, 180, 4, false);
                    stamp_conference_suite(self, &ctx, 465, -265, 3, true, WaterDispenser);
                    stamp_conference_suite(self, &ctx, -465, 265, 3, true, CoffeeMachine);
                    stamp_pantry_bar(self, &ctx, -220, -320, false);
                    stamp_lounge_booth(self, &ctx, 220, 320, false);
                    ctx.place(self, ExplosiveBattery, -540, 265, 4);
                    ctx.place(self, CryoTank, 540, -265, 2);
                }
            }
        }

        // 3. Inner-Viewport Architectural Framing (strictly inside the real 640×360
        //    720p Frame-1 Top-Down viewport, clear of the 122u spawn sanctuary, 192×176
        //    highways, and leaving a clean >=45u walkable aisle around all 4 columns!).
        if is_boss {
            // Monumental boss plaza: keep the entire central 540×280 boss arena
            // 100% open and all 4 columns free-standing, placing 4 tactical elemental
            // pickups along the inner east/west edges (clear of columns & center!).
            ctx.place(self, CoffeeMachine, -272, -72, 4);
            ctx.place(self, CryoTank, 272, -72, 2);
            ctx.place(self, OilDrum, -272, 72, 4);
            ctx.place(self, ExplosiveBattery, 272, 72, 2);
        } else {
            match act {
                0 => {
                    // Act I: NW & SE compact workstation micro-pods + NE coffee nook + SW lounge
                    for &(sx, sy) in &[(-1, -1), (1, 1)] {
                        let desk_f = if sy < 0 { 1 } else { 3 };
                        let chair_f = if sy < 0 { 3 } else { 1 };
                        ctx.add_zone(self, FloorZoneKind::CarpetWork, sx * 168, sy * 128, 108, 86);
                        ctx.place(self, CubiclePartition, sx * 160, sy * 158, desk_f);
                        ctx.place(self, CubicleDesk, sx * 160, sy * 128, desk_f);
                        ctx.place(self, TaskChair, sx * 160, sy * 97, chair_f);
                        ctx.place(
                            self,
                            Planter,
                            sx * 198,
                            sy * 128,
                            if sx < 0 { 4 } else { 2 },
                        );
                    }
                    // NE coffee station corner
                    ctx.add_zone(self, FloorZoneKind::TilePantry, 170, -132, 100, 82);
                    ctx.place(self, CoffeeMachine, 158, -120, 1);
                    ctx.place(self, WaterDispenser, 158, -158, 1);
                    ctx.place(self, TeaCart, 196, -120, 2);
                    // SW visitor lounge corner
                    ctx.add_zone(self, FloorZoneKind::CarpetLounge, -168, 132, 102, 82);
                    ctx.place(self, Couch, -164, 120, 3);
                    ctx.place(self, TeaCart, -164, 156, 1);
                    ctx.place(self, Archive, -126, 126, 4);
                }
                1 => {
                    // Act II: NW & SE huddle tables + NE & SW café lounge nooks
                    for &(sx, sy) in &[(-1, -1), (1, 1)] {
                        ctx.add_zone(
                            self,
                            FloorZoneKind::CarpetBoard,
                            sx * 166,
                            sy * 130,
                            106,
                            86,
                        );
                        ctx.place(self, ConferenceTable, sx * 168, sy * 128, 1);
                        ctx.place(self, TaskChair, sx * 168, sy * 93, 1);
                        ctx.place(self, TaskChair, sx * 168, sy * 163, 3);
                        ctx.place(
                            self,
                            Whiteboard,
                            sx * 128,
                            sy * 128,
                            if sx < 0 { 4 } else { 2 },
                        );
                    }
                    ctx.add_zone(self, FloorZoneKind::TilePantry, 168, -130, 100, 82);
                    ctx.place(self, CoffeeMachine, 158, -118, 1);
                    ctx.place(self, TeaCart, 158, -156, 1);
                    ctx.place(self, Couch, 198, -124, 2);
                    ctx.add_zone(self, FloorZoneKind::CarpetLounge, -168, 130, 100, 82);
                    ctx.place(self, WaterDispenser, -158, 118, 3);
                    ctx.place(self, TeaCart, -158, 156, 3);
                    ctx.place(self, Couch, -198, 124, 4);
                }
                2 => {
                    // Act III: 4 compact inner cold-aisle compute monitoring corners
                    for &(sx, sy) in &[(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                        let inward_f = if sy < 0 { 1 } else { 3 };
                        let haz = match (sx < 0, sy < 0) {
                            (true, true) => CryoTank,
                            (false, true) => ExplosiveBattery,
                            (true, false) => CableReel,
                            (false, false) => OilDrum,
                        };
                        ctx.add_zone(self, FloorZoneKind::ColdAisle, sx * 168, sy * 132, 102, 82);
                        ctx.place(self, LootServerBlue, sx * 150, sy * 122, inward_f);
                        ctx.place(self, LootServerBlue, sx * 192, sy * 122, inward_f);
                        ctx.place(self, haz, sx * 170, sy * 162, inward_f);
                    }
                }
                _ => {
                    // Act IV: Executive war-room flanking lounges, stanchions & consoles
                    for &(sx, sy) in &[(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                        let inward_f = if sy < 0 { 1 } else { 3 };
                        ctx.place(self, Bollard, sx * 136, sy * 108, inward_f);
                        ctx.place(self, Couch, sx * 176, sy * 122, inward_f);
                        ctx.place(self, TeaCart, sx * 176, sy * 158, 4 - inward_f);
                    }
                }
            }
        }
    }

    /// Spawn a glowing 3D artifact pedestal into the 16-slot fixed pool.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_pedestal(
        &mut self,
        kind: OfferKind,
        x: Fixed,
        y: Fixed,
        price: i32,
        room_id: u8,
        is_vault: bool,
        is_angel: bool,
    ) -> bool {
        let (x, y) = self.floor_drop(x, y, Fixed::from_int(20));
        let Some(slot) = self.world_props.pedestals.iter_mut().find(|p| !p.active) else {
            return false;
        };
        *slot = Pedestal {
            active: true,
            kind,
            alternate: None,
            x,
            y,
            price,
            room_id,
            is_vault,
            is_angel,
        };
        true
    }

    /// Spawn a ground elemental surface patch (automatically triggers instant
    /// cross-element fusions like Cryo+Coffee -> IcedAmericano & Fire+Cryo -> SteamMist!).
    pub fn spawn_surface(&mut self, mut kind: SurfaceKind, x: Fixed, y: Fixed, radius: Fixed) {
        // In Tower mode, keep puddle centers strictly inside the room's walkable
        // interior so liquid pools stay grounded on floor tiles and never spill into Void.
        let (x, y) = if self.tower.active {
            if let Some(ri) = self.tower.room_at(x, y) {
                let rm = self.tower.rooms[ri];
                let t = super::tower::TOWER_TILE;
                let pad = 28;
                let min_x = Fixed::from_int((i32::from(rm.x0) + 1) * t + pad);
                let max_x = Fixed::from_int((i32::from(rm.x0 + rm.w) - 1) * t - pad);
                let min_y = Fixed::from_int((i32::from(rm.y0) + 1) * t + pad);
                let max_y = Fixed::from_int((i32::from(rm.y0 + rm.h) - 1) * t - pad);
                (
                    x.clamp(min_x, max_x.max(min_x)),
                    y.clamp(min_y, max_y.max(min_y)),
                )
            } else {
                self.snap_spawn_to_tower_room(x, y)
            }
        } else {
            (x, y)
        };
        let (x, y) = self.floor_drop(x, y, Fixed::from_int(8));
        // Check cross-element fusion with any overlapping existing patch!
        let mut fused: Option<(ElementReactionKind, Fixed, Fixed)> = None;
        for p in &mut self.world_props.patches {
            if !p.active {
                continue;
            }
            if dist(x, y, p.x, p.y) <= radius + p.radius * Fixed::from_ratio(3, 5) {
                match (p.kind, kind) {
                    (SurfaceKind::Coffee, SurfaceKind::Cryo)
                    | (SurfaceKind::Cryo, SurfaceKind::Coffee) => {
                        p.kind = SurfaceKind::IcedAmericano;
                        p.life = Fixed::from_int(16);
                        p.max_life = Fixed::from_int(16);
                        fused = Some((ElementReactionKind::IcedAmericano, p.x, p.y));
                        break;
                    }
                    (SurfaceKind::Cryo, SurfaceKind::BurningOil)
                    | (SurfaceKind::BurningOil, SurfaceKind::Cryo) => {
                        p.kind = SurfaceKind::SteamMist;
                        p.life = Fixed::from_int(4);
                        p.max_life = Fixed::from_int(4);
                        fused = Some((ElementReactionKind::SteamMist, p.x, p.y));
                        break;
                    }
                    _ => {}
                }
            }
        }
        if let Some((rk, rx, ry)) = fused {
            self.emit(SimEvent::SurfaceReaction {
                kind: rk,
                x: rx,
                y: ry,
            });
            return;
        }
        let life = match kind {
            SurfaceKind::Coffee => Fixed::from_int(16),
            SurfaceKind::Oil => Fixed::from_int(18),
            SurfaceKind::Cryo => Fixed::from_int(14),
            SurfaceKind::BurningOil => Fixed::from_int(5),
            SurfaceKind::SteamMist => Fixed::from_int(4),
            SurfaceKind::IcedAmericano => Fixed::from_int(16),
        };
        let slot = self
            .world_props
            .patches
            .iter()
            .position(|p| !p.active)
            .unwrap_or(0);
        // If spawning Oil on BurningOil, ignite immediately.
        if kind == SurfaceKind::Oil
            && self.world_props.patches.iter().any(|p| {
                p.active
                    && p.kind == SurfaceKind::BurningOil
                    && dist(x, y, p.x, p.y) <= radius + p.radius
            })
        {
            kind = SurfaceKind::BurningOil;
        }
        self.world_props.patches[slot] = SurfacePatch {
            active: true,
            kind,
            x,
            y,
            radius,
            life,
            max_life: life,
            shock_flash: Fixed::ZERO,
            tick_cd: Fixed::ZERO,
        };
    }

    /// Trigger elemental ground reactions at `(x, y)` for a combat hit!
    /// Returns true if a major elemental reaction fired.
    pub fn react_surface_at(
        &mut self,
        x: Fixed,
        y: Fixed,
        stim: ElementStimulus,
        base_dmg: Fixed,
    ) -> bool {
        let mut reacted = false;
        let mut shock_visited = [false; MAX_PATCHES];
        let mut shock_queue = [0usize; MAX_PATCHES];
        let mut shock_n = 0usize;
        let mut shatter_xy: Option<(Fixed, Fixed)> = None;
        let mut reaction_emit: Option<ElementReactionKind> = None;

        for pi in 0..MAX_PATCHES {
            let p = &mut self.world_props.patches[pi];
            if !p.active || dist(x, y, p.x, p.y) > p.radius + Fixed::from_int(24) {
                continue;
            }
            match (p.kind, stim) {
                (SurfaceKind::Coffee, ElementStimulus::Lightning) => {
                    p.shock_flash = Fixed::from_ratio(3, 5);
                    if !shock_visited[pi] {
                        shock_visited[pi] = true;
                        shock_queue[shock_n] = pi;
                        shock_n += 1;
                    }
                    reaction_emit = Some(ElementReactionKind::CoffeeShock);
                    reacted = true;
                }
                (SurfaceKind::Oil, ElementStimulus::Fire) => {
                    p.kind = SurfaceKind::BurningOil;
                    p.life = Fixed::from_int(5);
                    p.max_life = Fixed::from_int(5);
                    p.tick_cd = Fixed::ZERO;
                    reaction_emit = Some(ElementReactionKind::BurningOil);
                    reacted = true;
                }
                (SurfaceKind::Cryo, ElementStimulus::Fire) => {
                    p.kind = SurfaceKind::SteamMist;
                    p.life = Fixed::from_int(4);
                    p.max_life = Fixed::from_int(4);
                    reaction_emit = Some(ElementReactionKind::SteamMist);
                    reacted = true;
                }
                (SurfaceKind::Coffee, ElementStimulus::Cryo) => {
                    p.kind = SurfaceKind::IcedAmericano;
                    p.life = Fixed::from_int(16);
                    p.max_life = Fixed::from_int(16);
                    reaction_emit = Some(ElementReactionKind::IcedAmericano);
                    reacted = true;
                }
                (SurfaceKind::Cryo, ElementStimulus::PhysicalCrit) => {
                    shatter_xy = Some((x, y));
                    reaction_emit = Some(ElementReactionKind::CryoShatter);
                    reacted = true;
                }
                _ => {}
            }
        }
        if let Some(rk) = reaction_emit {
            self.emit(SimEvent::SurfaceReaction { kind: rk, x, y });
        }

        // Flood-fill chain shock across all touching/overlapping Coffee puddles (zero heap alloc)!
        let mut head = 0usize;
        while head < shock_n {
            let cur_i = shock_queue[head];
            head += 1;
            let cur = self.world_props.patches[cur_i];
            for ni in 0..MAX_PATCHES {
                if shock_visited[ni] || !self.world_props.patches[ni].active {
                    continue;
                }
                let nxt = self.world_props.patches[ni];
                if nxt.kind == SurfaceKind::Coffee
                    && dist(cur.x, cur.y, nxt.x, nxt.y)
                        <= cur.radius + nxt.radius + Fixed::from_int(32)
                {
                    shock_visited[ni] = true;
                    self.world_props.patches[ni].shock_flash = Fixed::from_ratio(3, 5);
                    shock_queue[shock_n] = ni;
                    shock_n += 1;
                    self.emit(SimEvent::Chain {
                        x0: cur.x,
                        y0: cur.y,
                        x1: nxt.x,
                        y1: nxt.y,
                        friendly: false,
                    });
                }
            }
        }

        // ServerAnomaly Classic Route Fork doubles elemental chain reaction damage;
        // Tri-Phase Alchemist 3-piece adds +45% reaction damage & +30% reach!
        let alch = self.has_transformation(TransformTag::ElementalAlch);
        let elem_mult = if alch {
            self.environment_multiplier() * Fixed::from_ratio(145, 100)
        } else {
            self.environment_multiplier()
        };
        let reach_mult = if alch {
            Fixed::from_ratio(130, 100)
        } else {
            Fixed::ONE
        };

        // Apply 300% High-Voltage Coffee Shock across every chained coffee puddle!
        if shock_n > 0 {
            let shock_dmg = (base_dmg * 3).max(Fixed::from_int(24)) * elem_mult;
            // Overlapping puddles can damage a foe twice but it is one target.
            let mut targets = [0u64; super::MAX_ENEMIES.div_ceil(64)];
            for &pi in &shock_queue[..shock_n] {
                let p = self.world_props.patches[pi];
                let reach = (p.radius + Fixed::from_int(40)) * reach_mult;
                for ei in 0..self.enemies.len() {
                    if !self.enemies[ei].targetable() {
                        continue;
                    }
                    if dist(p.x, p.y, self.enemies[ei].x, self.enemies[ei].y)
                        <= reach + self.enemies[ei].radius
                    {
                        self.enemies[ei].chill =
                            self.enemies[ei].chill.max(Fixed::from_ratio(3, 5));
                        if self.enemies[ei].hp > Fixed::ZERO {
                            targets[ei / 64] |= 1 << (ei % 64);
                        }
                        self.apply_direct_damage(ei, shock_dmg, true, None);
                    }
                }
                self.emit(SimEvent::Chain {
                    x0: x,
                    y0: y,
                    x1: p.x,
                    y1: p.y,
                    friendly: false,
                });
            }
            self.feats.scores.high(
                super::RunStat::Chain,
                targets.iter().map(|w| w.count_ones()).sum(),
            );
        }

        // Apply Cryo Ice-Shatter Burst: 6 (8 with Tri-Phase Alchemist) piercing ice crystal shards!
        if let Some((sx, sy)) = shatter_xy {
            let shard_dmg =
                (base_dmg * Fixed::from_ratio(3, 5)).max(Fixed::from_int(10)) * elem_mult;
            let shard_n = if alch { 8 } else { 6 };
            for k in 0..shard_n {
                if self.projectiles.len() >= MAX_PROJECTILES {
                    break;
                }
                let a = Fixed::from_int(k) * (Fixed::PI * 2 / shard_n);
                self.projectiles.push(Projectile {
                    x: sx,
                    y: sy,
                    vx: Fixed::cos_rad(a) * Fixed::from_int(420),
                    vy: Fixed::sin_rad(a) * Fixed::from_int(420),
                    radius: Fixed::from_int(5),
                    damage: shard_dmg,
                    crit: false,
                    pierce_left: 2,
                    life: Fixed::from_ratio(7, 10),
                    from_player: true,
                    weapon: None,
                    style: ProjStyle::IceShard,
                    explosion: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    chill: Fixed::from_ratio(3, 5),
                    chain: 0,
                    last_hit: 0,
                    hit_count: 0,
                    len: Fixed::ZERO,
                    path: [(Fixed::ZERO, Fixed::ZERO); 8],
                    path_n: 0,
                    accel: Fixed::ZERO,
                    sway: Fixed::ZERO,
                    delay: Fixed::ZERO,
                    ast: AstFlags::EMPTY,
                    slot: super::NO_RING_SLOT,
                    recurse_depth: 0,
                    bounce_left: 0,
                    orbit_timer: Fixed::ZERO,
                    orbit_angle: Fixed::ZERO,
                });
            }
        }

        reacted
    }

    /// Hit any destructible 3D world prop at `(x, y)` with radius `r`.
    /// Returns `true` if a prop absorbed the hit.
    pub fn hit_world_prop(
        &mut self,
        x: Fixed,
        y: Fixed,
        r: Fixed,
        dmg: Fixed,
        breach: bool,
    ) -> bool {
        self.hit_world_prop_opts(x, y, r, dmg, breach, true)
    }

    /// Hit any destructible 3D world prop; when `allow_shopkeeper` is `false`
    /// (all passive blasts, explosions, screen-clears, and auto-aim shots),
    /// the Atrium Shopkeeper is completely immune so stray AoE can never
    /// accidentally lock the player out of the shop.
    pub(crate) fn hit_world_prop_opts(
        &mut self,
        x: Fixed,
        y: Fixed,
        r: Fixed,
        dmg: Fixed,
        breach: bool,
        allow_shopkeeper: bool,
    ) -> bool {
        self.hit_world_prop_kind(x, y, r, dmg, breach, allow_shopkeeper)
            .is_some()
    }

    /// Same as `hit_world_prop_opts`, returning the `PropKind` that was struck
    /// so projectiles know whether to stop (heavy/interactive props) or shred
    /// right through (waist-high office furnishings).
    pub(crate) fn hit_world_prop_kind(
        &mut self,
        x: Fixed,
        y: Fixed,
        r: Fixed,
        dmg: Fixed,
        breach: bool,
        allow_shopkeeper: bool,
    ) -> Option<PropKind> {
        let mut destroyed: Option<(PropKind, Fixed, Fixed, u8)> = None;
        let mut shop_aggro = false;
        let mut hit_kind: Option<PropKind> = None;
        let eff_dmg = if breach { dmg * 3 } else { dmg };
        let preferred = self.focus.and_then(|m| match m.target {
            super::focus::Target::Prop(i, _, px, py)
                if self.focus_spot().is_some()
                    && dist(x, y, px, py) <= r + self.world_props.props[i].radius =>
            {
                Some(i)
            }
            _ => None,
        });
        let first = preferred.unwrap_or_default();
        for i in (first..MAX_PROPS).chain(0..first) {
            let prop = &self.world_props.props[i];
            if !prop.destructible() {
                continue;
            }
            if dist(x, y, prop.x, prop.y) <= r + prop.radius
                && self.tower.shot_path_clear(x, y, prop.x, prop.y)
            {
                if self.spare_switch(prop) {
                    continue;
                }
                let prop = &mut self.world_props.props[i];
                if prop.kind == PropKind::Shopkeeper {
                    // Shopkeeper ignores indirect AoE / auto-aim and ducks during
                    // Atrium combat, plus has a 0.45s per-hit i-frame so a single
                    // piercing/orbiting projectile can never multi-hit into robbery.
                    if !allow_shopkeeper
                        || !self.enemies.is_empty()
                        || self.tower.vault_lockdown_timer > Fixed::ZERO
                        || prop.timer > Fixed::ZERO
                    {
                        continue;
                    }
                    hit_kind = Some(prop.kind);
                    prop.hits = prop.hits.saturating_add(1);
                    prop.timer = Fixed::from_ratio(45, 100);
                    if prop.hits >= 3 && !self.world_props.shop_robbed {
                        prop.active = false;
                        shop_aggro = true;
                    }
                    break;
                }
                hit_kind = Some(prop.kind);
                prop.hp -= eff_dmg;
                if prop.hp <= Fixed::ZERO {
                    if prop.kind == PropKind::ExplosiveBattery && prop.timer <= Fixed::ZERO {
                        // Prime 0.30s dramatic fuse before explosion!
                        prop.hp = Fixed::ONE;
                        prop.timer = Fixed::from_ratio(3, 10);
                    } else {
                        prop.active = false;
                        destroyed = Some((prop.kind, prop.x, prop.y, prop.room_id));
                    }
                }
                break;
            }
        }
        if shop_aggro {
            self.trigger_shop_robbery(x, y);
        }
        if let Some((kind, px, py, room_id)) = destroyed {
            self.on_prop_destroyed(kind, px, py, room_id);
        }
        hit_kind
    }

    /// Heavy charging or stomping bosses bulldoze destructible office furniture
    /// (`CubicleDesk`, `TaskChair`, `CubiclePartition`, `ConferenceTable`, etc.)
    /// into flying splinters while sparing indestructible `StonePillar` cover,
    /// `Shopkeeper`, portals, and room-task switches.
    pub(crate) fn boss_bulldoze_furniture(&mut self, x: Fixed, y: Fixed, radius: Fixed) -> usize {
        let mut smashed = [(PropKind::CubicleDesk, Fixed::ZERO, Fixed::ZERO, 0u8); 4];
        let mut n = 0usize;
        for i in 0..MAX_PROPS {
            if n >= smashed.len() {
                break;
            }
            let prop = self.world_props.props[i];
            if !prop.active
                || !prop.destructible()
                || matches!(prop.kind, PropKind::StonePillar | PropKind::Shopkeeper)
                || self.spare_switch(&prop)
            {
                continue;
            }
            if dist(x, y, prop.x, prop.y) <= radius + prop.radius
                && self.tower.shot_path_clear(x, y, prop.x, prop.y)
            {
                self.world_props.props[i].active = false;
                smashed[n] = (prop.kind, prop.x, prop.y, prop.room_id);
                n += 1;
            }
        }
        for &(kind, px, py, room_id) in &smashed[..n] {
            self.emit(SimEvent::Explosion {
                x: px,
                y: py,
                radius: Fixed::from_int(44),
                friendly: false,
            });
            self.on_prop_destroyed(kind, px, py, room_id);
        }
        n
    }

    fn trigger_shop_robbery(&mut self, x: Fixed, y: Fixed) {
        self.feats.visit_shop();
        self.world_props.shop_robbed = true;
        // Turn every shop pedestal in the atrium FREE!
        for ped in &mut self.world_props.pedestals {
            if ped.active && !ped.is_vault {
                ped.price = 0;
            }
        }
        // Spawn an angry "Legal Director" elite enforcer scaled to current floor!
        let uid = self.spawn_enemy(crate::data::EnemyId::Tank, x, y, true);
        if let Some(e) = self.enemies.iter_mut().find(|e| e.uid == uid) {
            let mult =
                Fixed::ONE + Fixed::from_int(i32::from(self.tower.floor)) * Fixed::from_ratio(1, 3);
            e.max_hp = e.max_hp * mult;
            e.hp = e.max_hp;
        }
        self.add_tech_debt(20, false);
        self.emit(SimEvent::Explosion {
            x,
            y,
            radius: Fixed::from_int(110),
            friendly: false,
        });
        self.meta.rumors_mask |= super::meta::RUMOR_BIT_SHOP_ROBBED;
        self.emit(SimEvent::ShopRobbed { x, y });
    }

    fn environment_multiplier(&self) -> Fixed {
        if self.route_fork.progress.enabled
            && self.route_fork.active == super::RouteForkKind::ServerAnomaly
        {
            Fixed::from_int(2)
        } else {
            Fixed::ONE
        }
    }

    fn on_prop_destroyed(&mut self, kind: PropKind, x: Fixed, y: Fixed, room_id: u8) {
        if self.lost_switch(kind, x, y, room_id) {
            return;
        }
        let mut macro_already_granted = false;
        match kind {
            PropKind::LootServerBlue => {
                self.add_shield(Fixed::from_int(16));
                if self.active.macro_slot.is_none() && self.rng.chance(Fixed::from_ratio(4, 10)) {
                    let pick = self.rng.below(HotfixMacroId::COUNT as u32) as usize;
                    let mid = HotfixMacroId::ALL[pick];
                    self.active.macro_slot = Some(mid);
                    macro_already_granted = true;
                    self.emit(SimEvent::MacroGained { macro_id: mid });
                }
            }
            PropKind::ExplosiveBattery => {
                // `explode` already splashes walls, triggers fire/crit surfaces, and
                // damages nearby enemies; run our chain-reaction pass right after so
                // neighboring batteries enter a clean staggered fuse instead of double-hitting.
                self.explode(
                    x,
                    y,
                    Fixed::from_int(145),
                    Fixed::from_int(48) * self.environment_multiplier(),
                    None,
                );
                let mut chain_burst = [(PropKind::CubicleDesk, Fixed::ZERO, Fixed::ZERO, 0u8); 4];
                let mut chain_n = 0usize;
                for prop in &mut self.world_props.props {
                    if !prop.active
                        || dist(x, y, prop.x, prop.y) > Fixed::from_int(175)
                        || !self.tower.shot_path_clear(x, y, prop.x, prop.y)
                    {
                        continue;
                    }
                    match prop.kind {
                        PropKind::ExplosiveBattery => {
                            prop.hp = Fixed::ONE;
                            let fuse = Fixed::from_ratio(18, 100);
                            prop.timer = if prop.timer > Fixed::ZERO {
                                prop.timer.min(fuse)
                            } else {
                                fuse
                            };
                        }
                        PropKind::OilDrum
                        | PropKind::CoffeeMachine
                        | PropKind::CryoTank
                        | PropKind::WaterDispenser
                            if chain_n < chain_burst.len() =>
                        {
                            prop.active = false;
                            chain_burst[chain_n] = (prop.kind, prop.x, prop.y, prop.room_id);
                            chain_n += 1;
                        }
                        _ => {}
                    }
                }
                for &(ck, cx, cy, cr) in &chain_burst[..chain_n] {
                    self.on_prop_destroyed(ck, cx, cy, cr);
                    let stim = match ck {
                        PropKind::OilDrum | PropKind::CryoTank | PropKind::WaterDispenser => {
                            Some(ElementStimulus::Fire)
                        }
                        PropKind::CoffeeMachine => Some(ElementStimulus::Lightning),
                        _ => None,
                    };
                    if let Some(stim) = stim {
                        self.react_surface_at(cx, cy, stim, Fixed::from_int(28));
                    }
                }
            }
            PropKind::CubiclePartition => {
                // Shattered frosted glass shards nick nearby enemies!
                for i in 0..self.enemies.len() {
                    if self.enemies[i].alive
                        && dist(x, y, self.enemies[i].x, self.enemies[i].y)
                            <= Fixed::from_int(68) + self.enemies[i].radius
                    {
                        self.last_hit_slot = super::NO_RING_SLOT;
                        self.damage_enemy(
                            i,
                            Fixed::from_int(12),
                            false,
                            None,
                            Fixed::from_int(80),
                            Fixed::ZERO,
                            Fixed::ZERO,
                            0,
                            Fixed::ZERO,
                            [x, y],
                            false,
                        );
                    }
                }
            }
            PropKind::TeaCart => {
                self.spawn_surface(SurfaceKind::Coffee, x, y, Fixed::from_int(45));
            }
            PropKind::CoffeeMachine => {
                self.spawn_surface(SurfaceKind::Coffee, x, y, Fixed::from_int(78));
            }
            PropKind::OilDrum => {
                self.spawn_surface(SurfaceKind::Oil, x, y, Fixed::from_int(76));
            }
            PropKind::CryoTank => {
                self.spawn_surface(SurfaceKind::Cryo, x, y, Fixed::from_int(80));
                for e in &mut self.enemies {
                    if e.alive && dist(x, y, e.x, e.y) <= Fixed::from_int(140) + e.radius {
                        e.chill = Fixed::from_int(2);
                    }
                }
            }
            PropKind::WaterDispenser => {
                self.spawn_surface(SurfaceKind::Cryo, x, y, Fixed::from_int(68));
                for e in &mut self.enemies {
                    if e.alive && dist(x, y, e.x, e.y) <= Fixed::from_int(110) + e.radius {
                        e.chill = e.chill.max(Fixed::from_ratio(8, 5));
                    }
                }
            }
            PropKind::VendingShredder => {
                self.reroll_room_pedestals(room_id);
            }
            PropKind::TaintedCloset => {
                let ch = self.config.character;
                self.meta.unlock_tainted(ch);
                self.meta.rumors_mask |= super::meta::RUMOR_BIT_TAINTED_CLOSET;
                self.emit(SimEvent::TaintedUnlocked { character: ch });
            }
            _ => {}
        }
        self.emit(SimEvent::PropDestroyed { kind, x, y });
        self.scavenge_destroyed_prop(kind, x, y, room_id, macro_already_granted);
    }

    /// Hard per-floor (Tower) or per-wave (Classic) anti-farm furniture scavenge caps.
    pub(crate) fn scavenge_caps(&self) -> ScavengeBudget {
        if self.tower.active {
            let floor = self.tower.floor.max(1);
            let gear_drops = if floor >= 3 || self.tower.lap >= 1 {
                2
            } else {
                1
            };
            let materials = (42u16 + u16::from(floor.saturating_sub(1)) * 6).min(60) as u8;
            ScavengeBudget {
                materials,
                gear_drops,
                recovery_drops: 3,
                ambushes: 3,
            }
        } else {
            let gear_drops = if self.wave >= 2 { 1 } else { 0 };
            ScavengeBudget {
                materials: 18,
                gear_drops,
                recovery_drops: 2,
                ambushes: 2,
            }
        }
    }

    fn can_scavenge_ambush(&self, room_id: u8, caps: ScavengeBudget) -> bool {
        if self.phase != Phase::Arena
            || self.cinematic
            || self.world_props.scavenge.ambushes >= caps.ambushes
            || self.enemies.len() >= MAX_ENEMIES - 4
            || self.hazards.len() >= MAX_HAZARDS - 4
        {
            return false;
        }
        if self.tower.active {
            let idx = usize::from(room_id);
            let room_kind = self
                .tower
                .rooms
                .get(idx)
                .filter(|r| r.active)
                .or_else(|| self.tower.rooms.get(usize::from(self.tower.current_room)))
                .map(|r| r.kind);
            !matches!(
                room_kind,
                Some(RoomKind::Atrium | RoomKind::Vault | RoomKind::Secret)
            )
        } else {
            self.wave_time + Fixed::from_int(4) < self.wave_len
        }
    }

    fn can_scavenge_gear(&mut self, caps: ScavengeBudget) -> bool {
        if self.world_props.scavenge.gear_drops >= caps.gear_drops {
            return false;
        }
        // Classic odd waves use a 50% softer chance so ~1 crate/pedestal drops every 2 waves.
        if !self.tower.active && !self.wave.is_multiple_of(2) && self.rng.below(2) != 0 {
            return false;
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn scavenge_spawn_coins(
        &mut self,
        x: Fixed,
        y: Fixed,
        min_total: u8,
        max_total: u8,
        min_pieces: usize,
        max_pieces: usize,
        jackpot: bool,
        caps: ScavengeBudget,
    ) -> bool {
        let rem = caps
            .materials
            .saturating_sub(self.world_props.scavenge.materials);
        let free_pickups = MAX_PICKUPS.saturating_sub(self.pickups.len());
        if rem == 0 || free_pickups == 0 {
            return false;
        }
        let span = u32::from(max_total.saturating_sub(min_total)) + 1;
        let raw = min_total.saturating_add(self.rng.below(span) as u8);
        let actual = raw.min(rem);
        if actual == 0 {
            return false;
        }
        let piece_span = max_pieces.saturating_sub(min_pieces) + 1;
        let pieces = min_pieces + self.rng.below(piece_span as u32) as usize;
        let n = pieces.min(usize::from(actual)).min(free_pickups).max(1);
        let (sx, sy) = self.floor_drop(x, y, Fixed::from_int(14));
        let base = i32::from(actual) / n as i32;
        let extra = usize::from(actual) % n;
        for idx in 0..n {
            let val = base + i32::from(idx < extra);
            self.spawn_pickup(PickupKind::Material, sx, sy, val);
        }
        self.world_props.scavenge.materials =
            self.world_props.scavenge.materials.saturating_add(actual);
        let kind = if jackpot && actual >= 8 {
            PropSurpriseKind::Jackpot
        } else {
            PropSurpriseKind::Coins
        };
        self.emit(SimEvent::PropSurprise { kind, x: sx, y: sy });
        true
    }

    fn scavenge_spawn_recovery(
        &mut self,
        x: Fixed,
        y: Fixed,
        health: i32,
        shield: i32,
        caps: ScavengeBudget,
    ) -> bool {
        if self.world_props.scavenge.recovery_drops >= caps.recovery_drops {
            return false;
        }
        if health > 0 && shield <= 0 && self.pickups.len() >= MAX_PICKUPS {
            return false;
        }
        let (sx, sy) = self.floor_drop(x, y, Fixed::from_int(14));
        if health > 0 && self.pickups.len() < MAX_PICKUPS {
            self.spawn_pickup(PickupKind::Health, sx, sy, health);
        }
        if shield > 0 {
            self.add_shield(Fixed::from_int(shield));
        }
        self.world_props.scavenge.recovery_drops =
            self.world_props.scavenge.recovery_drops.saturating_add(1);
        self.emit(SimEvent::PropSurprise {
            kind: PropSurpriseKind::Recovery,
            x: sx,
            y: sy,
        });
        true
    }

    fn scavenge_gear_downgrade(&mut self, x: Fixed, y: Fixed, caps: ScavengeBudget) {
        if self.scavenge_spawn_coins(x, y, 4, 7, 2, 3, false, caps) {
            return;
        }
        if self.player.hp < self.player.max_hp || self.player.shield < self.player.max_shield {
            self.scavenge_spawn_recovery(x, y, 6, 0, caps);
        }
    }

    fn scavenge_spawn_crate(&mut self, x: Fixed, y: Fixed, caps: ScavengeBudget) -> bool {
        if !self.can_scavenge_gear(caps) || self.pickups.len() >= MAX_PICKUPS {
            self.scavenge_gear_downgrade(x, y, caps);
            return false;
        }
        let (sx, sy) = self.floor_drop(x, y, Fixed::from_int(14));
        self.world_props.scavenge.gear_drops =
            self.world_props.scavenge.gear_drops.saturating_add(1);
        self.spawn_pickup(PickupKind::Crate, sx, sy, 1);
        self.emit(SimEvent::PropSurprise {
            kind: PropSurpriseKind::GearCrate,
            x: sx,
            y: sy,
        });
        true
    }

    fn scavenge_spawn_pedestal(
        &mut self,
        x: Fixed,
        y: Fixed,
        room_id: u8,
        caps: ScavengeBudget,
    ) -> bool {
        if !self.can_scavenge_gear(caps) {
            self.scavenge_gear_downgrade(x, y, caps);
            return false;
        }
        let high_stage = if self.tower.active {
            self.tower.floor >= 2 || self.tower.lap >= 1
        } else {
            self.wave >= 7
        };
        let wep_tier = if high_stage { 2 } else { 1 };
        let gear_tier = if high_stage {
            if self.rng.below(100) < 65 { 2 } else { 1 }
        } else if self.rng.below(100) < 30 {
            2
        } else {
            1
        };
        let offer_roll = self.rng.below(100);
        let offer = if offer_roll < 35 {
            OfferKind::Weapon(self.meta_pick_weapon(), wep_tier)
        } else if offer_roll < 70 {
            let mw = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
            OfferKind::Middleware(mw, gear_tier)
        } else {
            let pool = if self.rng.below(2) == 0 {
                ItemPool::CatalogMicro
            } else {
                ItemPool::RuleBreaker
            };
            OfferKind::Item(self.meta_pick_item_pool(pool), gear_tier)
        };
        let (sx, sy) = self.floor_drop(x, y, Fixed::from_int(20));
        if self.spawn_pedestal(offer, sx, sy, 0, room_id, false, false) {
            self.world_props.scavenge.gear_drops =
                self.world_props.scavenge.gear_drops.saturating_add(1);
            self.emit(SimEvent::PropSurprise {
                kind: PropSurpriseKind::GearPedestal,
                x: sx,
                y: sy,
            });
            return true;
        }
        // All 16 pedestal slots occupied: fall back cleanly to a bouncing Crate.
        if self.pickups.len() < MAX_PICKUPS {
            self.world_props.scavenge.gear_drops =
                self.world_props.scavenge.gear_drops.saturating_add(1);
            self.spawn_pickup(PickupKind::Crate, sx, sy, 1);
            self.emit(SimEvent::PropSurprise {
                kind: PropSurpriseKind::GearCrate,
                x: sx,
                y: sy,
            });
            return true;
        }
        self.scavenge_gear_downgrade(x, y, caps);
        false
    }

    fn scavenge_spawn_ambush(
        &mut self,
        x: Fixed,
        y: Fixed,
        room_id: u8,
        enemy: EnemyId,
        elite: bool,
        caps: ScavengeBudget,
    ) -> bool {
        if !self.can_scavenge_ambush(room_id, caps) {
            return false;
        }
        let r = enemy.def().radius
            * if elite {
                super::enemies::ELITE_SCALE
            } else {
                Fixed::ONE
            };
        let (sx, sy) = self.floor_drop(x, y, r.max(Fixed::from_int(14)));
        self.world_props.scavenge.ambushes = self.world_props.scavenge.ambushes.saturating_add(1);
        self.add_hazard(Hazard {
            x: sx,
            y: sy,
            radius: r.max(Fixed::from_int(18)),
            delay: PROP_AMBUSH_DELAY,
            total: PROP_AMBUSH_DELAY,
            damage: Fixed::ZERO,
            kind: HazardKind::Spawn(enemy, elite),
            sky: None,
            palm: false,
            prop_ambush: true,
        });
        self.emit(SimEvent::PropSurprise {
            kind: if elite {
                PropSurpriseKind::AmbushElite
            } else {
                PropSurpriseKind::Ambush
            },
            x: sx,
            y: sy,
        });
        true
    }

    /// 4-tier office furniture scavenge & telegraphed ambush table.
    fn scavenge_destroyed_prop(
        &mut self,
        kind: PropKind,
        x: Fixed,
        y: Fixed,
        room_id: u8,
        macro_already_granted: bool,
    ) {
        let (tier, trigger_pct) = match kind {
            PropKind::TaskChair | PropKind::Bollard | PropKind::CubiclePartition => (1u8, 10u32),
            PropKind::Planter
            | PropKind::Couch
            | PropKind::TeaCart
            | PropKind::WaterDispenser
            | PropKind::CoffeeMachine => (2u8, 20u32),
            PropKind::CubicleDesk | PropKind::Whiteboard | PropKind::CableReel => (3u8, 24u32),
            PropKind::LootServerBlue => (3u8, 14u32),
            PropKind::Archive | PropKind::ConferenceTable | PropKind::ReceptionDesk => (4u8, 38u32),
            PropKind::ExplosiveBattery
            | PropKind::OilDrum
            | PropKind::CryoTank
            | PropKind::StonePillar
            | PropKind::VendingShredder
            | PropKind::Shopkeeper
            | PropKind::GlitchRift
            | PropKind::ElevatorPortal
            | PropKind::TaintedCloset
            | PropKind::PerformanceRoulette
            | PropKind::RefactorTerminal
            | PropKind::InternDesk => return,
        };
        if self.rng.below(100) >= trigger_pct {
            return;
        }
        let caps = self.scavenge_caps();
        let roll = self.rng.below(100);
        match tier {
            // Tier 1 — Light Clutter: 60% Loose Coins, 20% Mini Snack Heal, 20% Desk Bug Ambush
            1 => {
                if roll < 60 {
                    self.scavenge_spawn_coins(x, y, 2, 4, 1, 2, false, caps);
                } else if roll < 80 {
                    self.scavenge_spawn_recovery(x, y, 4, 0, caps);
                } else {
                    let bug = if self.rng.below(2) == 0 {
                        EnemyId::Swarm
                    } else {
                        EnemyId::Todo
                    };
                    if !self.scavenge_spawn_ambush(x, y, room_id, bug, false, caps) {
                        self.scavenge_spawn_coins(x, y, 2, 4, 1, 2, false, caps);
                    }
                }
            }
            // Tier 2 — Lounge & Pantry: 42% Recovery, 33% Couch-Cushion Coins, 25% Napping Slacker Ambush
            2 => {
                if roll < 42 {
                    if self.player.shield < self.player.max_shield && self.rng.below(100) < 30 {
                        self.scavenge_spawn_recovery(x, y, 0, 5, caps);
                    } else {
                        let heal = 6 + self.rng.below(5) as i32;
                        self.scavenge_spawn_recovery(x, y, heal, 0, caps);
                    }
                } else if roll < 75 {
                    self.scavenge_spawn_coins(x, y, 5, 8, 2, 3, false, caps);
                } else {
                    const SLACKERS: [EnemyId; 3] =
                        [EnemyId::MilkFrog, EnemyId::Capybara, EnemyId::Hakimi];
                    let critter = SLACKERS[self.rng.below(SLACKERS.len() as u32) as usize];
                    let elite = self.rng.below(100) < 15;
                    if !self.scavenge_spawn_ambush(x, y, room_id, critter, elite, caps) {
                        self.scavenge_spawn_coins(x, y, 5, 8, 2, 3, false, caps);
                    }
                }
            }
            // Tier 3 — Workstations & Tech
            3 => {
                if kind == PropKind::LootServerBlue {
                    // Biased toward coins & tech-debt ambush; never double-grants macro.
                    if roll < 48 {
                        self.scavenge_spawn_coins(x, y, 4, 8, 2, 3, false, caps);
                    } else if roll < 60 {
                        self.scavenge_spawn_crate(x, y, caps);
                    } else {
                        const NET_BUGS: [EnemyId; 3] = [EnemyId::Lag, EnemyId::Ping, EnemyId::Leak];
                        let enemy = NET_BUGS[self.rng.below(NET_BUGS.len() as u32) as usize];
                        if !self.scavenge_spawn_ambush(x, y, room_id, enemy, false, caps) {
                            self.scavenge_spawn_coins(x, y, 4, 8, 2, 3, false, caps);
                        }
                    }
                } else if roll < 42 {
                    self.scavenge_spawn_coins(x, y, 4, 8, 2, 3, false, caps);
                } else if roll < 58 {
                    if !macro_already_granted
                        && self.active.macro_slot.is_none()
                        && self.rng.below(100) < 35
                    {
                        let pick = self.rng.below(HotfixMacroId::COUNT as u32) as usize;
                        let mid = HotfixMacroId::ALL[pick];
                        self.active.macro_slot = Some(mid);
                        self.emit(SimEvent::MacroGained { macro_id: mid });
                    } else {
                        self.scavenge_spawn_crate(x, y, caps);
                    }
                } else if roll < 72 {
                    if self.player.shield < self.player.max_shield {
                        self.scavenge_spawn_recovery(x, y, 0, 5, caps);
                    } else {
                        self.scavenge_spawn_recovery(x, y, 6, 0, caps);
                    }
                } else {
                    const DESK_BUGS: [EnemyId; 3] =
                        [EnemyId::Todo, EnemyId::Ticket, EnemyId::Burrower];
                    const CABLE_BUGS: [EnemyId; 3] = [EnemyId::Lag, EnemyId::Ping, EnemyId::Leak];
                    let pool = if kind == PropKind::CableReel {
                        &CABLE_BUGS
                    } else {
                        &DESK_BUGS
                    };
                    let enemy = pool[self.rng.below(pool.len() as u32) as usize];
                    if !self.scavenge_spawn_ambush(x, y, room_id, enemy, false, caps) {
                        self.scavenge_spawn_coins(x, y, 4, 8, 2, 3, false, caps);
                    }
                }
            }
            // Tier 4 — Executive / Heavy Furniture: 38% Jackpot, 24% Gear Cache, 14% Recovery, 24% Backlog Ambush
            _ => {
                if roll < 38 {
                    self.scavenge_spawn_coins(x, y, 12, 18, 4, 6, true, caps);
                } else if roll < 62 {
                    if self.rng.below(100) < 60 {
                        self.scavenge_spawn_pedestal(x, y, room_id, caps);
                    } else {
                        self.scavenge_spawn_crate(x, y, caps);
                    }
                } else if roll < 76 {
                    self.scavenge_spawn_recovery(x, y, 10, 6, caps);
                } else {
                    const BACKLOG: [EnemyId; 3] =
                        [EnemyId::ZombieProc, EnemyId::OrphanProc, EnemyId::Leak];
                    const PAID_ELITES: [EnemyId; 3] =
                        [EnemyId::MilkFrog, EnemyId::Capybara, EnemyId::ZombieProc];
                    let elite = self.rng.below(100) < 25;
                    let pool = if elite { &PAID_ELITES } else { &BACKLOG };
                    let enemy = pool[self.rng.below(pool.len() as u32) as usize];
                    if !self.scavenge_spawn_ambush(x, y, room_id, enemy, elite, caps) {
                        self.scavenge_spawn_coins(x, y, 6, 10, 2, 4, false, caps);
                    }
                }
            }
        }
    }

    /// Whether `room_id` currently contains at least one active rerollable pedestal.
    pub fn has_rerollable_pedestal(&self, room_id: u8) -> bool {
        self.world_props
            .pedestals
            .iter()
            .any(|p| p.active && (room_id == u8::MAX || p.room_id == room_id))
    }

    /// Return the index of a nearby intact `VendingShredder` prop (`<= 96u`)
    /// in a room that still has at least one rerollable pedestal, so the player
    /// can pay 20 coins (`[G]`) to reroll room pedestals cleanly.
    pub fn near_vending_shredder(&self) -> Option<usize> {
        let (px, py) = (self.player.x, self.player.y);
        for (i, prop) in self.world_props.props.iter().enumerate() {
            if prop.active
                && prop.kind == PropKind::VendingShredder
                && self.has_rerollable_pedestal(prop.room_id)
                && dist(px, py, prop.x, prop.y) <= Fixed::from_int(96)
            {
                return Some(i);
            }
        }
        None
    }

    /// Pay 20 coins at a nearby intact `VendingShredder` to reroll all unpicked
    /// pedestals in its room without smashing the machine! Refuses with no charge
    /// when 0 rerollable pedestals remain in the room.
    pub fn use_vending_shredder(&mut self) -> bool {
        let Some(idx) = self.near_vending_shredder() else {
            return false;
        };
        let prop = self.world_props.props[idx];
        if !self.has_rerollable_pedestal(prop.room_id) || self.player.materials < 20 {
            return false;
        }
        self.feats.visit_shop();
        self.spend_materials(20);
        self.reroll_room_pedestals(prop.room_id);
        self.emit(SimEvent::ShopRerolled);
        true
    }

    /// Strict combat-free guard shared by all 3 interactive Tower facilities.
    pub fn facility_interaction_allowed(&self) -> bool {
        self.tower.active
            && self.phase == Phase::Arena
            && self.tower.active_combat_room.is_none()
            && self.boss_uid.is_none()
            && self.enemies.is_empty()
    }

    /// Nearest active Tower facility (`PerformanceRoulette` / `RefactorTerminal` /
    /// `InternDesk`) within `<= 100u` when the room is completely free of combat.
    pub fn near_facility(&self) -> Option<usize> {
        if !self.facility_interaction_allowed() {
            return None;
        }
        let (px, py) = (self.player.x, self.player.y);
        let mut best = None;
        let mut best_d = Fixed::from_int(100);
        for (i, prop) in self.world_props.props.iter().enumerate() {
            if !prop.active || !prop.is_facility() {
                continue;
            }
            let d = dist(px, py, prop.x, prop.y);
            if d <= best_d {
                best_d = d;
                best = Some(i);
            }
        }
        best
    }

    /// Quote `(uses_shield, cost_amount, can_vital, debt_cost, can_debt, uses_left)`
    /// for a `PerformanceRoulette` prop.
    pub fn performance_roulette_terms(&self, prop_idx: usize) -> (bool, i32, bool, u8, bool, u8) {
        let uses_left = self
            .world_props
            .props
            .get(prop_idx)
            .filter(|p| p.active && p.kind == PropKind::PerformanceRoulette)
            .map_or(0, |p| 2u8.saturating_sub(p.hits));
        let uses_shield = self.tainted_kind() == Some(TaintedKind::ZeroMarginIntern)
            || self.player.max_hp <= Fixed::ONE;
        let (vital_cost, can_vital) = if uses_shield {
            let cost = (self.player.max_shield * Fixed::HALF).max(Fixed::ONE);
            (
                cost.round().to_int().max(1),
                uses_left > 0 && self.player.shield >= cost,
            )
        } else {
            let cost = (self.player.max_hp * Fixed::from_ratio(20, 100)).max(Fixed::ONE);
            (
                cost.round().to_int().max(1),
                uses_left > 0 && self.player.hp > cost,
            )
        };
        let (debt_cost, limit, _) = self.debt_terms(15, true);
        let can_debt = uses_left > 0 && debt_cost <= limit;
        (
            uses_shield,
            vital_cost,
            can_vital,
            debt_cost,
            can_debt,
            uses_left,
        )
    }

    /// Spin the nearby `PerformanceRoulette` (`with_debt = false` -> `[G]` HP/Shield,
    /// `with_debt = true` -> `[H]` `debt_terms(15, true)`). Max 2 spins per machine.
    pub fn use_performance_roulette(&mut self, with_debt: bool) -> bool {
        let Some(idx) = self.near_facility() else {
            return false;
        };
        let prop = self.world_props.props[idx];
        if prop.kind != PropKind::PerformanceRoulette {
            return false;
        }
        let (uses_shield, _, can_vital, _, can_debt, uses_left) =
            self.performance_roulette_terms(idx);
        if uses_left == 0 {
            return false;
        }
        if with_debt {
            if !can_debt {
                return false;
            }
            self.add_tech_debt(15, true);
            self.debt.borrowed_count = self.debt.borrowed_count.saturating_add(1);
        } else {
            if !can_vital {
                return false;
            }
            if uses_shield {
                let cost = (self.player.max_shield * Fixed::HALF).max(Fixed::ONE);
                self.player.shield = (self.player.shield - cost).max(Fixed::ZERO);
            } else {
                let cost = (self.player.max_hp * Fixed::from_ratio(20, 100)).max(Fixed::ONE);
                self.player.hp = (self.player.hp - cost).max(Fixed::ONE);
            }
        }
        self.world_props.props[idx].hits = self.world_props.props[idx].hits.saturating_add(1);

        let roll = self.rng.below(100);
        let outcome = if roll < 50 {
            if self.upgrade_ring_weapon_in_place() {
                0
            } else {
                self.upgrade_bonus[Stat::Damage as usize] += 12;
                self.recompute_stats();
                1
            }
        } else if roll < 72 {
            if !self.upgrade_ring_weapon_in_place() {
                self.upgrade_bonus[Stat::Damage as usize] += 12;
                self.recompute_stats();
            }
            let tier = (self.tower.floor + 1 + self.tower.lap).clamp(2, 4);
            let mw = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
            if !self.spawn_pedestal(
                OfferKind::Middleware(mw, tier),
                prop.x,
                prop.y + Fixed::from_int(52),
                0,
                prop.room_id,
                false,
                false,
            ) && !self.grant_middleware(mw, tier)
            {
                let it = self.meta_pick_item_pool(ItemPool::CoreUtility);
                self.grant_crate(it, tier);
            }
            2
        } else if roll < 82 {
            self.gain_materials(45);
            if self.active.macro_slot.is_none() {
                let m = HotfixMacroId::ALL[self.rng.below(HotfixMacroId::COUNT as u32) as usize];
                self.active.macro_slot = Some(m);
                self.emit(SimEvent::MacroGained { macro_id: m });
            } else {
                self.gain_materials(15);
            }
            3
        } else {
            // PIP Performance Review setback: +10 coins consolation & +12% Tech Debt!
            self.gain_materials(10);
            self.add_tech_debt(12, true);
            4
        };
        self.emit(SimEvent::FacilityUsed {
            kind: PropKind::PerformanceRoulette,
            outcome,
            x: prop.x,
            y: prop.y,
        });
        true
    }

    /// Pick the lowest-priority non-protected passive item eligible for `RefactorTerminal`.
    /// Protects unique utility/relic items (`Disclaimer`, `DropDb`, `SkyCity`, `Revive`,
    /// `VaultScanner`, `ThermalScope`, `FloorPlan`) and the last piece of any incomplete
    /// 3-piece transformation set.
    pub fn refactor_candidate(&self) -> Option<(usize, ItemId, u8)> {
        let mut best: Option<((u8, u8, usize), ItemId, u8)> = None;
        for (idx, it) in self.items.iter().enumerate() {
            if matches!(
                it.def,
                ItemId::Disclaimer
                    | ItemId::DropDb
                    | ItemId::SkyCity
                    | ItemId::VaultScanner
                    | ItemId::ThermalScope
                    | ItemId::FloorPlan
            ) || it.def.def().effects.contains(&ItemEffect::Revive)
            {
                continue;
            }
            if let Some(tag) = item_transform_tag(it.def)
                && (self.transformations & tag.bit()) == 0
            {
                let same_tag = self
                    .items
                    .iter()
                    .filter(|other| item_transform_tag(other.def) == Some(tag))
                    .count();
                if same_tag <= 1 {
                    continue;
                }
            }
            let pool_rank = match item_pool(it.def) {
                ItemPool::CatalogMicro => 0u8,
                ItemPool::CoreUtility => 1u8,
                ItemPool::RuleBreaker => 2u8,
            };
            let key = (pool_rank, it.tier, idx);
            if best.is_none_or(|(bk, _, _)| key < bk) {
                best = Some((key, it.def, it.tier));
            }
        }
        best.map(|((_, _, idx), id, tier)| (idx, id, tier))
    }

    /// Operate the nearby `RefactorTerminal` (`extract_stats = false` -> `[G]` -25% Debt + +10 Shield,
    /// `extract_stats = true` -> `[H]` +8% DMG & +6% SPD). Max 2 uses per terminal; anti-abyss guarded.
    pub fn use_refactor_terminal(&mut self, extract_stats: bool) -> bool {
        let Some(idx) = self.near_facility() else {
            return false;
        };
        let prop = self.world_props.props[idx];
        if prop.kind != PropKind::RefactorTerminal || prop.hits >= 2 {
            return false;
        }
        if !extract_stats && self.debt.pct == 0 {
            return false;
        }
        let Some((item_idx, _, _)) = self.refactor_candidate() else {
            return false;
        };
        self.remove_item(item_idx);
        if extract_stats {
            self.upgrade_bonus[Stat::Damage as usize] += 8;
            self.upgrade_bonus[Stat::Speed as usize] += 6;
            self.recompute_stats();
        } else {
            self.recompute_stats();
            self.reduce_tech_debt(25);
            self.add_shield(Fixed::from_int(10));
        }
        // Anti-abyss guard: if removing a passive dropped hover/flight over a gap,
        // snap cleanly back onto safe floor.
        if !self.tower.fits(
            self.player.x,
            self.player.y,
            self.player.radius,
            self.mobility(),
        ) {
            let (sx, sy) = self.safe_floor_near(
                self.player.x,
                self.player.y,
                self.player.radius,
                self.mobility(),
                false,
            );
            self.player.x = sx;
            self.player.y = sy;
        }
        self.world_props.props[idx].hits = self.world_props.props[idx].hits.saturating_add(1);
        self.emit(SimEvent::FacilityUsed {
            kind: PropKind::RefactorTerminal,
            outcome: u8::from(extract_stats),
            x: prop.x,
            y: prop.y,
        });
        true
    }

    /// Status tuple `(uses_left, cost, can_use, already_maxed, graduated)` for `InternDesk`.
    pub fn intern_desk_status(&self, prop_idx: usize) -> (u8, i32, bool, bool, bool) {
        let uses_left = self
            .world_props
            .props
            .get(prop_idx)
            .filter(|p| p.active && p.kind == PropKind::InternDesk)
            .map_or(0, |p| 1u8.saturating_sub(p.hits));
        if !self.intern.active {
            return (uses_left, 0, uses_left > 0, false, false);
        }
        if self.intern.graduated {
            return (uses_left, 25, false, true, true);
        }
        if self.intern.level >= 3 && self.intern.hp >= self.intern.max_hp {
            return (uses_left, 25, false, true, false);
        }
        (
            uses_left,
            25,
            uses_left > 0 && self.player.materials >= 25,
            false,
            false,
        )
    }

    /// Recruit a free Lv.1 `InternAlly` or pay 25 materials to promote/heal an active one.
    pub fn use_intern_desk(&mut self) -> bool {
        let Some(idx) = self.near_facility() else {
            return false;
        };
        let prop = self.world_props.props[idx];
        if prop.kind != PropKind::InternDesk {
            return false;
        }
        let (_, cost, can_use, _, _) = self.intern_desk_status(idx);
        if !can_use {
            return false;
        }
        if !self.intern.active {
            let (sx, sy) = self.safe_floor_near(
                prop.x,
                prop.y + Fixed::from_int(38),
                Fixed::from_int(14),
                Mobility::Ground,
                false,
            );
            let max_hp = intern_max_hp(1);
            self.intern = InternAlly {
                active: true,
                x: sx,
                y: sy,
                vx: Fixed::ZERO,
                vy: Fixed::ZERO,
                facing: Fixed::ZERO,
                hp: max_hp,
                max_hp,
                level: 1,
                rooms_cleared: 0,
                shoot_cd: Fixed::from_ratio(3, 10),
                hurt_cd: Fixed::ONE,
                graduated: false,
            };
            self.world_props.props[idx].hits = 1;
            self.emit(SimEvent::InternEvent {
                kind: InternEventKind::Recruited,
                x: sx,
                y: sy,
                level: 1,
            });
            self.emit(SimEvent::FacilityUsed {
                kind: PropKind::InternDesk,
                outcome: 0,
                x: prop.x,
                y: prop.y,
            });
            true
        } else {
            self.spend_materials(cost);
            let next_lv = (self.intern.level + 1).min(3);
            let max_hp = intern_max_hp(next_lv);
            self.intern.level = next_lv;
            self.intern.max_hp = max_hp;
            self.intern.hp = max_hp;
            self.world_props.props[idx].hits = 1;
            self.emit(SimEvent::InternEvent {
                kind: InternEventKind::Promoted,
                x: self.intern.x,
                y: self.intern.y,
                level: next_lv,
            });
            self.emit(SimEvent::FacilityUsed {
                kind: PropKind::InternDesk,
                outcome: 1,
                x: prop.x,
                y: prop.y,
            });
            true
        }
    }

    /// Reroll all unpicked 3D pedestals in `room_id` (used by `CtrlZDice` & `VendingShredder`).
    pub fn reroll_room_pedestals(&mut self, room_id: u8) -> u8 {
        let mut count = 0u8;
        for pi in 0..MAX_PEDESTALS {
            if !self.world_props.pedestals[pi].active {
                continue;
            }
            if room_id != u8::MAX && self.world_props.pedestals[pi].room_id != room_id {
                continue;
            }
            // A paid/manual reroll replaces the pair, including the hidden face.
            self.world_props.pedestals[pi].alternate = None;
            // Re-rolling earned twin drops may change the item, never the tier
            // or eligibility for automatic pickup.
            if self.is_twin_drop(pi) {
                let id = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                self.world_props.pedestals[pi].kind = OfferKind::Item(id, 4);
                count = count.saturating_add(1);
                continue;
            }
            let tier = self.roll_tier().max(2);
            let new_kind = if self.rng.chance(Fixed::from_ratio(35, 100)) {
                let m = MiddlewareId::ALL[self.rng.below(MiddlewareId::COUNT as u32) as usize];
                OfferKind::Middleware(m, tier)
            } else if self.rng.chance(Fixed::from_ratio(15, 100)) {
                let a =
                    ActiveArtifactId::ALL[self.rng.below(ActiveArtifactId::COUNT as u32) as usize];
                OfferKind::ActiveArtifact(a)
            } else if self.rng.chance(Fixed::from_ratio(45, 100)) {
                let w = self.meta_pick_weapon();
                OfferKind::Weapon(w, tier)
            } else {
                let it = self.meta_pick_item_pool(ItemPool::RuleBreaker);
                OfferKind::Item(it, tier)
            };
            self.world_props.pedestals[pi].kind = new_kind;
            count = count.saturating_add(1);
        }
        count
    }

    /// The models, their floor light and the prompt all use the same reveal.
    /// An open gate alone never lets a player preview or absorb a reward.
    pub(crate) fn pedestal_visible(&self, ped: &Pedestal) -> bool {
        ped.active
            && self.tower.live_at(ped.x, ped.y)
            && (!ped.is_vault
                || (self.tower.active
                    && self.tower.vault_unlocked
                    && self.tower.vault_lockdown_timer <= Fixed::ZERO
                    && self.tower.current_room == ped.room_id))
    }

    pub(super) fn can_take_pedestal(&self, ped: Pedestal) -> bool {
        ped.active
            && (!ped.is_vault
                || (self.pedestal_visible(&ped)
                    && self.tower.room_at(self.player.x, self.player.y)
                        == Some(usize::from(ped.room_id))))
    }

    /// Spend the choice only once the grant, recycling or absorption succeeded.
    pub(super) fn consume_pedestal(&mut self, idx: usize) {
        let ped = self.world_props.pedestals[idx];
        self.world_props.pedestals[idx].active = false;
        if self.tower.active && (ped.is_angel || ped.is_vault) {
            for other in &mut self.world_props.pedestals {
                if other.room_id == ped.room_id
                    && ((ped.is_angel && other.is_angel) || (ped.is_vault && other.is_vault))
                {
                    other.active = false;
                }
            }
        }
    }

    /// Find the nearest active 3D pedestal within interaction radius (`92` world units).
    pub fn nearest_pedestal(&self) -> Option<usize> {
        let (px, py) = (self.player.x, self.player.y);
        let mut best = None;
        let mut best_d = Fixed::from_int(92);
        for (i, ped) in self.world_props.pedestals.iter().enumerate() {
            if !self.can_take_pedestal(*ped) {
                continue;
            }
            let d = dist(px, py, ped.x, ped.y);
            if d <= best_d {
                best_d = d;
                best = Some(i);
            }
        }
        best
    }

    /// Pick up or buy the nearest 3D glowing pedestal (supports Force Ship on Tech Debt!).
    pub fn interact_nearest_pedestal(&mut self, with_debt: bool) -> bool {
        let Some(idx) = self.nearest_pedestal() else {
            return false;
        };
        self.claim_pedestal(idx, with_debt)
    }

    pub(crate) fn claim_pedestal(&mut self, idx: usize, with_debt: bool) -> bool {
        let ped = self.world_props.pedestals[idx];
        if !self.can_take_pedestal(ped) {
            return false;
        }
        if ped.price > 0 {
            if with_debt {
                if self.debt.pct >= 100 {
                    return false;
                }
            } else if self.player.materials < ped.price {
                return false;
            }
        }
        let recycling = self.recycling_preview(ped.kind, true);
        let granted = if let Some(receipt) = recycling {
            self.recycle(receipt);
            true
        } else {
            match ped.kind {
                OfferKind::Weapon(id, tier) => self.grant_weapon(id, tier),
                OfferKind::Item(id, tier) => {
                    self.grant_item(id, tier);
                    true
                }
                OfferKind::Middleware(id, tier) => self.grant_middleware(id, tier),
                OfferKind::ActiveArtifact(id) => {
                    self.equip_active_artifact(id);
                    true
                }
            }
        };
        if !granted {
            if matches!(
                ped.kind,
                OfferKind::Weapon(_, _) | OfferKind::Middleware(_, _)
            ) {
                self.emit(SimEvent::RingFull);
            }
            return false;
        }
        if ped.price > 0 {
            self.feats.visit_shop();
            self.feats.scores.add(super::RunStat::Purchases, 1);
            if with_debt {
                let tier = offer_effective_tier(ped.kind);
                let dc = debt_cost_for_tier(tier);
                self.add_tech_debt(dc, true);
                self.debt.borrowed_count = self.debt.borrowed_count.saturating_add(1);
            } else {
                self.spend_materials(ped.price);
            }
        }
        self.consume_pedestal(idx);
        self.emit(SimEvent::PedestalClaimed {
            kind: ped.kind,
            kept: recycling.is_none(),
            x: ped.x,
            y: ped.y,
            with_debt,
        });
        true
    }

    /// Tick ExplosiveBattery fuses, P0 Mech dash prop-breaching, and ground
    /// surface patch timers / BurningOil DoT / player elemental ground buffs.
    pub(crate) fn update_world_props(&mut self, dt: Fixed) {
        let (px, py, pr) = (self.player.x, self.player.y, self.player.radius);

        // 1. Tick explosive battery fuses and P0 Mech (walk or dash!) / Root breach collisions.
        let dash_breach = (self.dash.timer > Fixed::ZERO
            && (self.has_transformation(TransformTag::HardwareOps)
                || self.active.root_mode_timer > Fixed::ZERO))
            || (self.has_transformation(TransformTag::HardwareOps)
                && (self.player.vx != Fixed::ZERO || self.player.vy != Fixed::ZERO));
        let mut to_explode = [(Fixed::ZERO, Fixed::ZERO, 0u8); 8];
        let mut exp_n = 0usize;
        for i in 0..MAX_PROPS {
            if !self.world_props.props[i].active {
                continue;
            }
            let prop = self.world_props.props[i];
            if prop.kind == PropKind::Shopkeeper && prop.timer > Fixed::ZERO {
                self.world_props.props[i].timer = (prop.timer - dt).max(Fixed::ZERO);
            }
            if prop.kind == PropKind::ExplosiveBattery && prop.timer > Fixed::ZERO {
                self.world_props.props[i].timer -= dt;
                if self.world_props.props[i].timer <= Fixed::ZERO {
                    self.world_props.props[i].active = false;
                    if exp_n < to_explode.len() {
                        to_explode[exp_n] = (prop.x, prop.y, prop.room_id);
                        exp_n += 1;
                    }
                    continue;
                }
            }
            // Approaching a 3F/4F Secret Room Dark Closet awakens the hero's Tainted form!
            if prop.kind == PropKind::TaintedCloset
                && dist(px, py, prop.x, prop.y) <= pr + prop.radius + Fixed::from_int(28)
            {
                self.world_props.props[i].active = false;
                self.on_prop_destroyed(PropKind::TaintedCloset, prop.x, prop.y, prop.room_id);
                continue;
            }
            // Push player cleanly around solid props (or smash them if dash_breach!).
            if prop.blocks_actor() {
                let d = dist(px, py, prop.x, prop.y);
                let min_d = pr + prop.radius;
                if d < min_d {
                    if dash_breach && prop.destructible() {
                        self.world_props.props[i].active = false;
                        self.on_prop_destroyed(prop.kind, prop.x, prop.y, prop.room_id);
                        if self.has_transformation(TransformTag::HardwareOps) {
                            self.emit(SimEvent::TransformPulse {
                                tag: TransformTag::HardwareOps,
                                x: prop.x,
                                y: prop.y,
                            });
                        }
                    } else if d > Fixed::ZERO {
                        let push = min_d - d;
                        self.player.x += (px - prop.x) / d * push;
                        self.player.y += (py - prop.y) / d * push;
                        self.clamp_player_to_tower(px, py);
                    }
                }
            }
        }
        // Props promoted into boss cover keep a single, solid footprint.
        if self.boss_uid.is_some() {
            for i in 0..self.boss_arena.nodes.len() {
                let n = self.boss_arena.nodes[i];
                if !n.active
                    || !matches!(
                        n.kind,
                        super::BossNodeKind::SupportPillar | super::BossNodeKind::StonePillar
                    )
                {
                    continue;
                }
                let (x, y) = (self.player.x, self.player.y);
                let d = dist(x, y, n.x, n.y);
                let edge = pr + n.radius;
                if d < edge {
                    let (dx, dy) = if d > Fixed::ZERO {
                        ((x - n.x) / d, (y - n.y) / d)
                    } else {
                        (Fixed::ONE, Fixed::ZERO)
                    };
                    self.player.x = n.x + dx * edge;
                    self.player.y = n.y + dy * edge;
                    self.clamp_player_to_tower(x, y);
                }
            }
        }
        for &(ex, ey, room_id) in &to_explode[..exp_n] {
            self.on_prop_destroyed(PropKind::ExplosiveBattery, ex, ey, room_id);
        }

        // 2. Update ground surface patches & player/enemy standing effects.
        self.world_props.player_coffee_haste = false;
        self.world_props.player_cryo_skate = false;
        self.world_props.player_steam_dodge = false;
        self.world_props.player_iced_americano = false;
        let flying = self.mobility() != super::Mobility::Ground;

        for pi in 0..MAX_PATCHES {
            if !self.world_props.patches[pi].active {
                continue;
            }
            self.world_props.patches[pi].life -= dt;
            self.world_props.patches[pi].shock_flash =
                (self.world_props.patches[pi].shock_flash - dt).max(Fixed::ZERO);
            if self.world_props.patches[pi].life <= Fixed::ZERO {
                self.world_props.patches[pi].active = false;
                continue;
            }
            let patch = self.world_props.patches[pi];
            if !flying && dist(px, py, patch.x, patch.y) <= patch.radius {
                match patch.kind {
                    SurfaceKind::Coffee => self.world_props.player_coffee_haste = true,
                    SurfaceKind::Cryo => self.world_props.player_cryo_skate = true,
                    SurfaceKind::SteamMist => self.world_props.player_steam_dodge = true,
                    SurfaceKind::IcedAmericano => {
                        self.world_props.player_iced_americano = true;
                        self.boss_arena.heat_pct =
                            (self.boss_arena.heat_pct - Fixed::from_int(40) * dt).max(Fixed::ZERO);
                    }
                    _ => {}
                }
            }
            // BurningOil ticks damage & burn onto standing enemies; Cryo chills enemies!
            self.world_props.patches[pi].tick_cd =
                (self.world_props.patches[pi].tick_cd - dt).max(Fixed::ZERO);
            if self.world_props.patches[pi].tick_cd <= Fixed::ZERO {
                self.world_props.patches[pi].tick_cd = Fixed::from_ratio(2, 5);
                for ei in 0..self.enemies.len() {
                    if !self.enemies[ei].targetable()
                        || self.enemies[ei].mobility() != super::Mobility::Ground
                    {
                        continue;
                    }
                    if dist(patch.x, patch.y, self.enemies[ei].x, self.enemies[ei].y)
                        <= patch.radius + self.enemies[ei].radius
                    {
                        match patch.kind {
                            SurfaceKind::BurningOil => {
                                let burn_dmg = (self.enemies[ei].max_hp
                                    * Fixed::from_ratio(3, 100))
                                .max(Fixed::from_int(8));
                                let mult = self.environment_multiplier();
                                self.damage_from(ei, burn_dmg * mult, false, None, None);
                                self.enemies[ei].burn = Fixed::from_int(2);
                                self.enemies[ei].burn_dps = Fixed::from_int(6) * mult;
                                self.enemies[ei].burn_slot = super::NO_RING_SLOT;
                                self.feats.set_poisoned(ei, false);
                            }
                            SurfaceKind::Cryo => {
                                self.enemies[ei].chill =
                                    self.enemies[ei].chill.max(Fixed::from_ratio(3, 2));
                            }
                            SurfaceKind::Coffee => {
                                self.enemies[ei].chill =
                                    self.enemies[ei].chill.max(Fixed::from_ratio(2, 5));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn explode_with_breach(
        &mut self,
        x: Fixed,
        y: Fixed,
        radius: Fixed,
        damage: Fixed,
        weapon: Option<crate::data::WeaponId>,
    ) {
        self.explode(x, y, radius, damage, weapon);
        self.hit_world_prop_opts(x, y, radius, damage, true, false);
        self.splash_walls(x, y, radius, damage);
        self.react_surface_at(x, y, ElementStimulus::Fire, damage);
    }
}
