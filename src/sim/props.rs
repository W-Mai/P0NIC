//! 3D destructible office props (256-slot fixed pool), three-element ground
//! surface reactions (32-slot fixed pool), and glowing 3D artifact pedestals
//! (16-slot fixed pool). Pure fixed-point, zero heap allocation.

use mirui::types::Fixed;

use super::events::ElementReactionKind;
use super::projectiles::{ProjStyle, Projectile};
use super::shop::{OfferKind, debt_cost_for_tier, offer_effective_tier};
use super::synergy::AstFlags;
use super::{MAX_PROJECTILES, Sim, SimEvent, dist};
use crate::data::{
    ActiveArtifactId, HotfixMacroId, ItemPool, MiddlewareId, TransformTag, WeaponId,
};

pub const MAX_PROPS: usize = 256;
pub const MAX_PATCHES: usize = 32;
pub const MAX_PEDESTALS: usize = 16;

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
                ))
    }

    pub const fn destructible(self) -> bool {
        self.blocks_actor()
            || self.active && matches!(self.kind, PropKind::Shopkeeper | PropKind::TaintedCloset)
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

/// Consolidated zero-alloc world-prop, surface-reaction & pedestal container.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPropsState {
    pub props: [Prop; MAX_PROPS],
    pub patches: [SurfacePatch; MAX_PATCHES],
    pub pedestals: [Pedestal; MAX_PEDESTALS],
    /// Player standing inside Coffee / Cryo / SteamMist / IcedAmericano buffs.
    pub player_coffee_haste: bool,
    pub player_cryo_skate: bool,
    pub player_steam_dodge: bool,
    pub player_iced_americano: bool,
    /// Shop robbery easter egg: attacking the Atrium shopkeeper >= 3 times turns all shop pedestals free!
    pub shop_robbed: bool,
}

impl Default for WorldPropsState {
    fn default() -> Self {
        Self {
            props: [Prop::default(); MAX_PROPS],
            patches: [SurfacePatch::default(); MAX_PATCHES],
            pedestals: [Pedestal::default(); MAX_PEDESTALS],
            player_coffee_haste: false,
            player_cryo_skate: false,
            player_steam_dodge: false,
            player_iced_americano: false,
            shop_robbed: false,
        }
    }
}

impl WorldPropsState {
    pub fn clear(&mut self) {
        self.props = [Prop::default(); MAX_PROPS];
        self.patches = [SurfacePatch::default(); MAX_PATCHES];
        self.pedestals = [Pedestal::default(); MAX_PEDESTALS];
        self.player_coffee_haste = false;
        self.player_cryo_skate = false;
        self.player_steam_dodge = false;
        self.player_iced_americano = false;
        self.shop_robbed = false;
    }
}

impl Sim {
    /// Spawn a 3D world prop into the 256-slot fixed pool with auto facing (`0`).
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
            PropKind::CubicleDesk => (Fixed::from_int(40), Fixed::from_int(26)),
            PropKind::LootServerBlue => (Fixed::from_int(60), Fixed::from_int(24)),
            PropKind::ExplosiveBattery => (Fixed::from_int(25), Fixed::from_int(20)),
            PropKind::CoffeeMachine => (Fixed::from_int(35), Fixed::from_int(20)),
            PropKind::OilDrum => (Fixed::from_int(35), Fixed::from_int(20)),
            PropKind::CryoTank => (Fixed::from_int(35), Fixed::from_int(20)),
            PropKind::StonePillar => (Fixed::from_int(180), Fixed::from_int(30)),
            PropKind::VendingShredder => (Fixed::from_int(50), Fixed::from_int(24)),
            PropKind::Shopkeeper => (Fixed::from_int(999), Fixed::from_int(26)),
            PropKind::GlitchRift | PropKind::ElevatorPortal => {
                (Fixed::from_int(999), Fixed::from_int(32))
            }
            PropKind::TaintedCloset => (Fixed::from_int(30), Fixed::from_int(28)),
            PropKind::Planter => (Fixed::from_int(12), Fixed::from_int(14)),
            PropKind::TaskChair => (Fixed::from_int(10), Fixed::from_int(14)),
            PropKind::Whiteboard => (Fixed::from_int(24), Fixed::from_int(23)),
            PropKind::Archive => (Fixed::from_int(54), Fixed::from_int(21)),
            PropKind::TeaCart => (Fixed::from_int(20), Fixed::from_int(18)),
            PropKind::CableReel => (Fixed::from_int(32), Fixed::from_int(18)),
            PropKind::Couch => (Fixed::from_int(40), Fixed::from_int(25)),
            PropKind::Bollard => (Fixed::from_int(46), Fixed::from_int(14)),
            PropKind::CubiclePartition => (Fixed::from_int(22), Fixed::from_int(16)),
            PropKind::ConferenceTable => (Fixed::from_int(55), Fixed::from_int(28)),
            PropKind::ReceptionDesk => (Fixed::from_int(70), Fixed::from_int(30)),
            PropKind::WaterDispenser => (Fixed::from_int(28), Fixed::from_int(18)),
        }
    }

    /// Draw three props from spaced anchors without replacement. At most
    /// two anchors can be excluded by the player and the objective spawns.
    pub(crate) fn spawn_classic_wave_props(&mut self) {
        self.world_props.clear();
        let kinds = [
            PropKind::CoffeeMachine,
            PropKind::ExplosiveBattery,
            PropKind::LootServerBlue,
            PropKind::CryoTank,
            PropKind::OilDrum,
            PropKind::CubicleDesk,
        ];
        let mut anchors = [
            (300, 240),
            (800, 240),
            (1300, 240),
            (480, 500),
            (1120, 500),
            (300, 760),
            (800, 760),
            (1300, 760),
        ];
        let mut n = 0;
        for i in (0..anchors.len()).rev() {
            let j = self.rng.below(i as u32 + 1) as usize;
            anchors.swap(i, j);
            let (x, y) = anchors[i];
            let px = Fixed::from_int(x + self.rng.below(121) as i32 - 60);
            let py = Fixed::from_int(y + self.rng.below(121) as i32 - 60);
            if dist(px, py, self.player.x, self.player.y) < Fixed::from_int(150) {
                continue;
            }
            let kind = kinds[self.rng.below(kinds.len() as u32) as usize];
            self.spawn_prop(kind, px, py, 0);
            n += 1;
            if n == 3 {
                break;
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
                    slot: 0,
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
        let mut destroyed: Option<(PropKind, Fixed, Fixed, u8)> = None;
        let mut shop_aggro = false;
        let mut hit_any = false;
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
                    hit_any = true;
                    prop.hits = prop.hits.saturating_add(1);
                    prop.timer = Fixed::from_ratio(45, 100);
                    if prop.hits >= 3 && !self.world_props.shop_robbed {
                        prop.active = false;
                        shop_aggro = true;
                    }
                    break;
                }
                hit_any = true;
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
        hit_any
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
        });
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
        match kind {
            PropKind::CubicleDesk => {
                self.earn_wave_income(4);
                // 35% chance smashing an office desk drops a free Cat* CatalogMicro item!
                if self.rng.chance(Fixed::from_ratio(35, 100)) {
                    let id = self.meta_pick_item_pool(ItemPool::CatalogMicro);
                    self.grant_crate(id, 1);
                }
            }
            PropKind::LootServerBlue => {
                self.add_shield(Fixed::from_int(16));
                if self.active.macro_slot.is_none() && self.rng.chance(Fixed::from_ratio(4, 10)) {
                    let pick = self.rng.below(HotfixMacroId::COUNT as u32) as usize;
                    let mid = HotfixMacroId::ALL[pick];
                    self.active.macro_slot = Some(mid);
                    self.emit(SimEvent::MacroGained { macro_id: mid });
                }
            }
            PropKind::ExplosiveBattery => {
                self.explode_with_breach(
                    x,
                    y,
                    Fixed::from_int(145),
                    Fixed::from_int(48) * self.environment_multiplier(),
                    None,
                );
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
                self.emit(SimEvent::TaintedUnlocked { character: ch });
            }
            _ => {}
        }
        self.emit(SimEvent::PropDestroyed { kind, x, y });
    }

    /// Return the index of a nearby intact `VendingShredder` prop (`<= 96u`)
    /// so the player can pay 20 coins (`[G]`) to reroll room pedestals cleanly.
    pub fn near_vending_shredder(&self) -> Option<usize> {
        let (px, py) = (self.player.x, self.player.y);
        for (i, prop) in self.world_props.props.iter().enumerate() {
            if prop.active
                && prop.kind == PropKind::VendingShredder
                && dist(px, py, prop.x, prop.y) <= Fixed::from_int(96)
            {
                return Some(i);
            }
        }
        None
    }

    /// Pay 20 coins at a nearby intact `VendingShredder` to reroll all unpicked
    /// pedestals in its room without smashing the machine!
    pub fn use_vending_shredder(&mut self) -> bool {
        let Some(idx) = self.near_vending_shredder() else {
            return false;
        };
        if self.player.materials < 20 {
            return false;
        }
        let prop = self.world_props.props[idx];
        self.feats.visit_shop();
        self.spend_materials(20);
        self.reroll_room_pedestals(prop.room_id);
        self.emit(SimEvent::ShopRerolled);
        true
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
                    if dash_breach {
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

    /// Secondary blasts can break glass and cracked walls, never a vault.
    pub(crate) fn explode_with_breach(
        &mut self,
        x: Fixed,
        y: Fixed,
        radius: Fixed,
        damage: Fixed,
        weapon: Option<WeaponId>,
    ) {
        self.explode(x, y, radius, damage, weapon);
        self.hit_world_prop_opts(x, y, radius, damage, true, false);
        self.splash_walls(x, y, radius, damage);
        self.react_surface_at(x, y, ElementStimulus::Fire, damage);
    }
}
