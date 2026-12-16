//! Item-driven hero mutations.
//!
//! The run's inventory folded into one [`Look`]: how big the hero is, what
//! colour it has taken on, how it moves and which parts it wears. Pure and
//! allocation-free — the same inventory always gives the same look, so selling
//! an item takes its part away with it.
//!
//! Items are read from data first (their `EffectSpec`s), then by name in both
//! languages, which is what carries the items whose effect is only a stat line.

use mirui::types::Fixed;

use crate::data::{EffectSpec, ItemDef, Stat, WeaponId};
use crate::sim::{ItemInst, WeaponInst};

/// The tints the fold can hand out. The stage keeps one tinted palette pair per
/// tint, so a tint outside this set simply does not tint.
pub const TINT_RED: [u8; 3] = [226, 70, 58];
pub const TINT_ICE: [u8; 3] = [110, 190, 250];
pub const TINT_EMBER: [u8; 3] = [250, 140, 50];
pub const TINT_GOLD: [u8; 3] = [250, 204, 72];
pub const TINT_HEX: [u8; 3] = [150, 96, 226];
pub const TINT_GREY: [u8; 3] = [140, 150, 140];
pub const TINT_EMERALD: [u8; 3] = [76, 228, 168];
/// Every tint the fold can produce, in the order the stage's banks are built.
pub const TINTS: [[u8; 3]; 7] = [
    TINT_RED,
    TINT_ICE,
    TINT_EMBER,
    TINT_GOLD,
    TINT_HEX,
    TINT_GREY,
    TINT_EMERALD,
];

/// Smallest and largest hero the fold will hand out.
pub const SCALE_MIN: Fixed = Fixed::from_ratio(3, 4);
pub const SCALE_MAX: Fixed = Fixed::from_ratio(145, 100);

/// How the hero moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Gait {
    /// The plain walk: a small hop per step.
    #[default]
    Walk,
    /// Springy and light: a higher, quicker bounce.
    Hop,
    /// Off the ground: a slow bob, no leg cycle, a smaller shadow.
    Float,
    /// Slow and heavy: a deep bob with squash.
    Stomp,
    /// Quick low steps, leaning into the run.
    Skitter,
}

/// One wearable part. Which slot it belongs to is part of the variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accessory {
    // Head.
    Horns,
    Halo,
    CoffeeCup,
    Bald,
    ScreenFace,
    Fangs,
    // Back.
    FeatherWings,
    Keyboard,
    Database,
    ShieldPlates,
    // Orbiting.
    Flies,
    Magnet,
    Coins,
    Spikes,
    // 3-Piece Transformation bespoke sculpts.
    CatEars,
    CyberTail,
    LaserCat,
    AgiVisor,
    NeuralWings,
    NeuralNode,
    Tangerine,
    LotusHalo,
    ZenOrb,
    MechHelm,
    MechPauldrons,
    ExecShades,
    CapitalCape,
    KlineHalo,
    AlchGoggles,
    AlchCanisters,
    AlchFlask,
    VoidCrown,
    VoidRing,
    VoidShard,
    OverdriveHorns,
    TurboBooster,
    OverdriveSpark,
}

impl Accessory {
    /// Every wearable accessory in enum-discriminant order.
    pub const ALL: &'static [Accessory] = &[
        Accessory::Horns,
        Accessory::Halo,
        Accessory::CoffeeCup,
        Accessory::Bald,
        Accessory::ScreenFace,
        Accessory::Fangs,
        Accessory::FeatherWings,
        Accessory::Keyboard,
        Accessory::Database,
        Accessory::ShieldPlates,
        Accessory::Flies,
        Accessory::Magnet,
        Accessory::Coins,
        Accessory::Spikes,
        Accessory::CatEars,
        Accessory::CyberTail,
        Accessory::LaserCat,
        Accessory::AgiVisor,
        Accessory::NeuralWings,
        Accessory::NeuralNode,
        Accessory::Tangerine,
        Accessory::LotusHalo,
        Accessory::ZenOrb,
        Accessory::MechHelm,
        Accessory::MechPauldrons,
        Accessory::ExecShades,
        Accessory::CapitalCape,
        Accessory::KlineHalo,
        Accessory::AlchGoggles,
        Accessory::AlchCanisters,
        Accessory::AlchFlask,
        Accessory::VoidCrown,
        Accessory::VoidRing,
        Accessory::VoidShard,
        Accessory::OverdriveHorns,
        Accessory::TurboBooster,
        Accessory::OverdriveSpark,
    ];

    /// Total accessory variants backed by `stage`'s part variant pool.
    pub const COUNT: usize = Self::ALL.len();

    /// Head and back parts ride the hero; the rest circle it.
    pub const fn slot(self) -> Slot {
        match self {
            Accessory::Horns
            | Accessory::Halo
            | Accessory::CoffeeCup
            | Accessory::Bald
            | Accessory::ScreenFace
            | Accessory::Fangs
            | Accessory::CatEars
            | Accessory::AgiVisor
            | Accessory::Tangerine
            | Accessory::MechHelm
            | Accessory::ExecShades
            | Accessory::AlchGoggles
            | Accessory::VoidCrown
            | Accessory::OverdriveHorns => Slot::Head,
            Accessory::FeatherWings
            | Accessory::Keyboard
            | Accessory::Database
            | Accessory::ShieldPlates
            | Accessory::CyberTail
            | Accessory::NeuralWings
            | Accessory::LotusHalo
            | Accessory::MechPauldrons
            | Accessory::CapitalCape
            | Accessory::AlchCanisters
            | Accessory::VoidRing
            | Accessory::TurboBooster => Slot::Back,
            Accessory::Flies
            | Accessory::Magnet
            | Accessory::Coins
            | Accessory::Spikes
            | Accessory::LaserCat
            | Accessory::NeuralNode
            | Accessory::ZenOrb
            | Accessory::KlineHalo
            | Accessory::AlchFlask
            | Accessory::VoidShard
            | Accessory::OverdriveSpark => Slot::Orbit,
        }
    }
}

impl Accessory {
    /// How high on the hero the part rides, as a fraction of the hero's height,
    /// and how far it stands off the hero's centre along the facing in world
    /// units (negative is behind).
    pub const fn mount(self) -> (Fixed, Fixed) {
        self.mount_layered(0)
    }

    /// Layered mount coordinates `(height_fraction, forward_offset)` that cleanly
    /// stratify all 5 3-piece transformation sets so wearing 2..5 sets simultaneously
    /// stacks every headgear and back module without visual clashes or buried voxels.
    pub const fn mount_layered(self, worn_sets: u8) -> (Fixed, Fixed) {
        use crate::data::TransformTag;
        let has_mech = (worn_sets & TransformTag::HardwareOps.bit()) != 0;
        let has_cat = (worn_sets & TransformTag::MemeCat.bit()) != 0;
        let has_reaper = (worn_sets & TransformTag::CapitalDebt.bit()) != 0;
        let multi = worn_sets.count_ones() >= 2;
        match self {
            Accessory::Horns => (Fixed::from_ratio(86, 100), Fixed::ZERO),
            Accessory::Halo => (Fixed::from_ratio(108, 100), Fixed::ZERO),
            Accessory::CoffeeCup => (Fixed::from_ratio(100, 100), Fixed::ZERO),
            Accessory::Bald => (Fixed::from_ratio(92, 100), Fixed::ZERO),
            Accessory::ScreenFace => (Fixed::from_ratio(62, 100), Fixed::from_int(9)),
            Accessory::Fangs => (Fixed::from_ratio(40, 100), Fixed::from_int(10)),
            // Head zone stratified bottom-to-top & front-to-back when stacked so
            // all 5 transformation headgear pieces stay readable with zero clipping:
            // ExecShades (0.52,+11) < AgiVisor (0.68,+8) < MechHelm (0.80,+1) < CatEars (0.96,0) < Tangerine (1.12,0).
            Accessory::ExecShades => {
                if multi {
                    (Fixed::from_ratio(52, 100), Fixed::from_int(11))
                } else {
                    (Fixed::from_ratio(62, 100), Fixed::from_int(9))
                }
            }
            Accessory::AgiVisor => {
                if has_reaper {
                    (Fixed::from_ratio(68, 100), Fixed::from_int(8))
                } else if multi {
                    (Fixed::from_ratio(66, 100), Fixed::from_int(8))
                } else {
                    (Fixed::from_ratio(66, 100), Fixed::from_int(7))
                }
            }
            Accessory::MechHelm => {
                if multi {
                    (Fixed::from_ratio(80, 100), Fixed::from_int(1))
                } else {
                    (Fixed::from_ratio(82, 100), Fixed::from_int(2))
                }
            }
            Accessory::CatEars => {
                if has_mech {
                    (Fixed::from_ratio(96, 100), Fixed::ZERO)
                } else {
                    (Fixed::from_ratio(84, 100), Fixed::ZERO)
                }
            }
            Accessory::Tangerine => {
                if has_mech || has_cat {
                    (Fixed::from_ratio(112, 100), Fixed::ZERO)
                } else {
                    (Fixed::from_ratio(96, 100), Fixed::ZERO)
                }
            }
            Accessory::AlchGoggles => {
                if multi {
                    (Fixed::from_ratio(74, 100), Fixed::from_int(9))
                } else {
                    (Fixed::from_ratio(72, 100), Fixed::from_int(8))
                }
            }
            Accessory::OverdriveHorns => {
                if multi {
                    (Fixed::from_ratio(92, 100), Fixed::from_int(4))
                } else {
                    (Fixed::from_ratio(88, 100), Fixed::from_int(2))
                }
            }
            Accessory::VoidCrown => {
                if multi {
                    (Fixed::from_ratio(124, 100), Fixed::ZERO)
                } else {
                    (Fixed::from_ratio(104, 100), Fixed::ZERO)
                }
            }
            // Back zone depth-stepped front-to-back AND low-to-high so wearing
            // multiple sets forms a layered mecha-seraph silhouette with zero mesh pileup.
            Accessory::FeatherWings
            | Accessory::Keyboard
            | Accessory::Database
            | Accessory::ShieldPlates => (Fixed::from_ratio(48, 100), Fixed::from_int(-10)),
            Accessory::CyberTail => {
                if multi {
                    (Fixed::from_ratio(14, 100), Fixed::from_int(-12))
                } else {
                    (Fixed::from_ratio(28, 100), Fixed::from_int(-10))
                }
            }
            Accessory::CapitalCape => {
                if multi {
                    (Fixed::from_ratio(26, 100), Fixed::from_int(-13))
                } else {
                    (Fixed::from_ratio(46, 100), Fixed::from_int(-10))
                }
            }
            Accessory::MechPauldrons => {
                if multi {
                    (Fixed::from_ratio(48, 100), Fixed::from_int(-3))
                } else {
                    (Fixed::from_ratio(48, 100), Fixed::from_int(-9))
                }
            }
            Accessory::AlchCanisters => {
                if multi {
                    (Fixed::from_ratio(38, 100), Fixed::from_int(-11))
                } else {
                    (Fixed::from_ratio(46, 100), Fixed::from_int(-10))
                }
            }
            Accessory::TurboBooster => {
                if multi {
                    (Fixed::from_ratio(56, 100), Fixed::from_int(-16))
                } else {
                    (Fixed::from_ratio(48, 100), Fixed::from_int(-11))
                }
            }
            Accessory::NeuralWings => {
                if multi {
                    (Fixed::from_ratio(68, 100), Fixed::from_int(-20))
                } else {
                    (Fixed::from_ratio(48, 100), Fixed::from_int(-10))
                }
            }
            Accessory::VoidRing => {
                if multi {
                    (Fixed::from_ratio(86, 100), Fixed::from_int(-23))
                } else {
                    (Fixed::from_ratio(56, 100), Fixed::from_int(-12))
                }
            }
            Accessory::LotusHalo => {
                if multi {
                    (Fixed::from_ratio(102, 100), Fixed::from_int(-26))
                } else {
                    (Fixed::from_ratio(52, 100), Fixed::from_int(-9))
                }
            }
            Accessory::Flies
            | Accessory::Magnet
            | Accessory::Coins
            | Accessory::Spikes
            | Accessory::LaserCat
            | Accessory::NeuralNode
            | Accessory::ZenOrb
            | Accessory::KlineHalo
            | Accessory::AlchFlask
            | Accessory::VoidShard
            | Accessory::OverdriveSpark => (Fixed::from_ratio(45, 100), Fixed::ZERO),
        }
    }
}

/// Where a part rides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Head,
    Back,
    Orbit,
}

/// The element circling the hero's feet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aura {
    Fire,
    Ice,
    Bolt,
    Hex,
}

/// Everything the run's inventory & stacked 3-piece sets do to the hero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Body scale, `SCALE_MIN..=SCALE_MAX`.
    pub scale: Fixed,
    /// Palette tint, or `None` for the hero's own colours.
    pub tint: Option<[u8; 3]>,
    pub gait: Gait,
    /// Primary head slot (regular items, or primary active transformation for legacy readers).
    pub head: Option<Accessory>,
    /// Primary back slot (regular items, or primary active transformation for legacy readers).
    pub back: Option<Accessory>,
    /// Legacy 3-slot orbiter view (kept populated for item mutations & single-set tests).
    pub orbit: [Option<Accessory>; 3],
    /// Primary aura element.
    pub aura: Option<Aura>,
    /// Bitmask of visibly worn 3-piece transformations (`TransformTag::bit()`).
    pub transformations: u8,
    /// Layered per-set headgear (all active sets wear simultaneously!).
    pub set_heads: [Option<Accessory>; crate::data::TransformTag::COUNT],
    /// Layered per-set back chassis (all active sets wear simultaneously!).
    pub set_backs: [Option<Accessory>; crate::data::TransformTag::COUNT],
    /// Full orbital ring (3 for items/single-set, up to 5 when stacking 2..5 sets).
    pub orbit_ring: [Option<Accessory>; 5],
    /// Which transformation owns each `orbit_ring` entry (for additive assembly animation).
    pub orbit_tags: [Option<crate::data::TransformTag>; 5],
    /// Active evenly-spaced orbiter count (`3..=5`).
    pub orbit_count: u8,
    /// Per-cube floor aura elements (cycles smoothly across all worn sets' palettes).
    pub aura_cubes: [Option<Aura>; 6],
    /// Which transformation owns each floor aura cube (for additive assembly animation).
    pub aura_tags: [Option<crate::data::TransformTag>; 6],
}

impl Default for Look {
    fn default() -> Self {
        Look {
            scale: Fixed::ONE,
            tint: None,
            gait: Gait::Walk,
            head: None,
            back: None,
            orbit: [None; 3],
            aura: None,
            transformations: 0,
            set_heads: [None; crate::data::TransformTag::COUNT],
            set_backs: [None; crate::data::TransformTag::COUNT],
            orbit_ring: [None; 5],
            orbit_tags: [None; 5],
            orbit_count: 3,
            aura_cubes: [None; 6],
            aura_tags: [None; 6],
        }
    }
}

/// What one item or weapon contributes, before stacking.
#[derive(Clone, Copy, Debug, Default)]
struct Parts {
    grow: u8,
    shrink: u8,
    tint: Option<[u8; 3]>,
    gait: Option<Gait>,
    head: Option<Accessory>,
    back: Option<Accessory>,
    orbit: Option<Accessory>,
    aura: Option<Aura>,
}

/// Folds the run's items and weapons into the hero's look.
pub fn look(items: &[ItemInst], weapons: &[WeaponInst]) -> Look {
    look_with_transformations(items, weapons, 0)
}

/// Folds items, weapons, AND unlocked 3-piece voxel transformations (`sim.transformations`
/// bitmask) into the hero's live 3D look without allocating.
pub fn look_with_transformations(
    items: &[ItemInst],
    weapons: &[WeaponInst],
    transformations: u8,
) -> Look {
    look_for_hero(items, weapons, transformations, false)
}

/// Folds items, weapons, unlocked 3-piece transformations, AND Tainted (`里世界`)
/// dark-world corruption into the hero's live 3D voxel look without allocating.
pub fn look_for_hero(
    items: &[ItemInst],
    weapons: &[WeaponInst],
    transformations: u8,
    tainted: bool,
) -> Look {
    look_for_hero_layered(items, weapons, transformations, tainted, None)
}

/// Full multi-set layered hero look: every unlocked 3-piece set wears its own
/// head, back, orbiter, and aura simultaneously instead of overwriting earlier sets.
/// `latest_tag` lets the most recently unlocked set claim the hero's chassis tint.
pub fn look_for_hero_layered(
    items: &[ItemInst],
    weapons: &[WeaponInst],
    transformations: u8,
    tainted: bool,
    latest_tag: Option<crate::data::TransformTag>,
) -> Look {
    use crate::data::TransformTag;

    let mut stack = Stack::default();
    for item in items {
        stack.add(item_parts(item), item.def.def().rarity);
    }
    for weapon in weapons {
        stack.add(weapon_parts(weapon.def), WEAPON_RARITY);
    }

    let mut set_heads = [None; TransformTag::COUNT];
    let mut set_backs = [None; TransformTag::COUNT];
    let mut active_tags = [None; TransformTag::COUNT];
    let mut active_n = 0usize;

    if transformations != 0 {
        for tag in TransformTag::ALL {
            if (transformations & tag.bit()) != 0 {
                let parts = transformation_parts(tag);
                let idx = tag as usize;
                set_heads[idx] = parts.head;
                set_backs[idx] = parts.back;
                active_tags[active_n] = Some(tag);
                active_n += 1;
                stack.add(parts, TRANSFORMATION_RARITY);
            }
        }
    }

    let mut look = stack.finish();
    look.transformations = transformations;
    look.set_heads = set_heads;
    look.set_backs = set_backs;

    if active_n > 0 {
        // When wearing multiple sets, let the most recently unlocked set drive
        // the hero's body tint (while every set keeps its own 3D parts!).
        if let Some(latest) = latest_tag
            && (transformations & latest.bit()) != 0
        {
            let lp = transformation_parts(latest);
            if let Some(tint) = lp.tint {
                look.tint = Some(tint);
            }
        }

        // Build balanced orbital ring representing EVERY worn transformation:
        // 1 set -> 3x [A, A, A] (120 deg); 2 sets -> 4x [A, B, A, B] (90 deg);
        // 3..=5 sets -> N distinct orbiters evenly spaced around 360 deg!
        let ring_n = match active_n {
            1 => 3,
            2 => 4,
            n => n.min(5),
        };
        look.orbit_count = ring_n as u8;
        for slot in 0..ring_n {
            let tag = active_tags[slot % active_n].expect("active tag");
            let orb = transformation_parts(tag).orbit;
            look.orbit_ring[slot] = orb;
            look.orbit_tags[slot] = Some(tag);
        }
        // Keep legacy 3-slot `orbit` filled cleanly too.
        for slot in 0..3 {
            look.orbit[slot] = look.orbit_ring[slot];
        }

        // Cycle the 6 floor aura cubes smoothly across ALL worn sets' palettes.
        for cube in 0..6 {
            let tag = active_tags[cube % active_n].expect("active tag");
            look.aura_cubes[cube] = transformation_parts(tag).aura;
            look.aura_tags[cube] = Some(tag);
        }
    } else {
        look.orbit_count = 3;
        for slot in 0..3 {
            look.orbit_ring[slot] = look.orbit[slot];
        }
        for cube in 0..6 {
            look.aura_cubes[cube] = look.aura;
        }
    }

    if tainted {
        if look.tint.is_none() {
            look.tint = Some(TINT_HEX);
        }
        if look.aura.is_none() {
            look.aura = Some(Aura::Hex);
            look.aura_cubes.fill(Some(Aura::Hex));
        }
    }
    look
}

/// Weapons sit between the uncommon and the rare items in the slot contest.
const WEAPON_RARITY: u8 = 3;
/// 3-Piece Voxel Transformations override ordinary T1-T4 parts cleanly.
const TRANSFORMATION_RARITY: u8 = 6;

fn transformation_parts(tag: crate::data::TransformTag) -> Parts {
    use crate::data::TransformTag;
    match tag {
        // Cyber Cat God: neon cat ears, levitating cyber tail, 3 laser-cat drones.
        TransformTag::MemeCat => Parts {
            grow: 0,
            shrink: 0,
            tint: Some(TINT_HEX),
            gait: Some(Gait::Float),
            head: Some(Accessory::CatEars),
            back: Some(Accessory::CyberTail),
            orbit: Some(Accessory::LaserCat),
            aura: Some(Aura::Hex),
        },
        // AGI Singularity: holographic matrix visor, geometric neural wings, tensor nodes.
        TransformTag::AiCode => Parts {
            grow: 1,
            shrink: 0,
            tint: Some(TINT_ICE),
            gait: Some(Gait::Float),
            head: Some(Accessory::AgiVisor),
            back: Some(Accessory::NeuralWings),
            orbit: Some(Accessory::NeuralNode),
            aura: Some(Aura::Bolt),
        },
        // Zen Capybara: iconic giant top-of-head tangerine, golden lotus mandala, zen orbs.
        TransformTag::SlackHeal => Parts {
            grow: 1,
            shrink: 0,
            tint: Some(TINT_GOLD),
            gait: Some(Gait::Float),
            head: Some(Accessory::Tangerine),
            back: Some(Accessory::LotusHalo),
            orbit: Some(Accessory::ZenOrb),
            aura: Some(Aura::Ice),
        },
        // P0 Firefight Mech: crimson-gold hazard exo-helm & dual shoulder foam cannons.
        TransformTag::HardwareOps => Parts {
            grow: 2,
            shrink: 0,
            tint: Some(TINT_RED),
            gait: Some(Gait::Stomp),
            head: Some(Accessory::MechHelm),
            back: Some(Accessory::MechPauldrons),
            orbit: Some(Accessory::Spikes),
            aura: Some(Aura::Fire),
        },
        // Capital Reaper: executive obsidian shades, crimson-lined cape, K-line candlesticks.
        TransformTag::CapitalDebt => Parts {
            grow: 1,
            shrink: 0,
            tint: Some(TINT_EMBER),
            gait: Some(Gait::Hop),
            head: Some(Accessory::ExecShades),
            back: Some(Accessory::CapitalCape),
            orbit: Some(Accessory::KlineHalo),
            aura: Some(Aura::Fire),
        },
        // Tri-Phase Alchemist: brass tri-lens goggles, triple reagent canisters, floating alchemy flasks.
        TransformTag::ElementalAlch => Parts {
            grow: 1,
            shrink: 0,
            tint: Some(TINT_EMERALD),
            gait: Some(Gait::Hop),
            head: Some(Accessory::AlchGoggles),
            back: Some(Accessory::AlchCanisters),
            orbit: Some(Accessory::AlchFlask),
            aura: Some(Aura::Ice),
        },
        // Void Kernel: obsidian singularity crown, vertical gravitational ring, reality-tear shards.
        TransformTag::VoidKernel => Parts {
            grow: 1,
            shrink: 0,
            tint: Some(TINT_HEX),
            gait: Some(Gait::Float),
            head: Some(Accessory::VoidCrown),
            back: Some(Accessory::VoidRing),
            orbit: Some(Accessory::VoidShard),
            aura: Some(Aura::Hex),
        },
        // 996 Overdrive: crimson overclock horns, twin jet-turbine boosters, spark turbines.
        TransformTag::CrunchOverdrive => Parts {
            grow: 1,
            shrink: 0,
            tint: Some(TINT_RED),
            gait: Some(Gait::Skitter),
            head: Some(Accessory::OverdriveHorns),
            back: Some(Accessory::TurboBooster),
            orbit: Some(Accessory::OverdriveSpark),
            aura: Some(Aura::Fire),
        },
    }
}

/// One item's parts: its effects first, then its name in either language.
fn item_parts(item: &ItemInst) -> Parts {
    let def = item.def.def();
    let mut parts = Parts::default();
    for effect in def.effects {
        match *effect {
            EffectSpec::StatAdd(stat, _) | EffectSpec::StatMul(stat, _) => match stat {
                Stat::MaxHp => parts.grow += 1,
                Stat::Dodge => parts.shrink += 1,
                Stat::Armor => parts.back = Some(Accessory::ShieldPlates),
                Stat::Luck => parts.orbit = Some(Accessory::Coins),
                Stat::LifeSteal => parts.head = Some(Accessory::Fangs),
                Stat::Speed => parts.gait = Some(Gait::Skitter),
                _ => {}
            },
            EffectSpec::Magnet => parts.orbit = Some(Accessory::Magnet),
            EffectSpec::Revive => parts.head = Some(Accessory::Halo),
            EffectSpec::BurnOnHit => parts.aura = Some(Aura::Fire),
            EffectSpec::ChillOnHit => parts.aura = Some(Aura::Ice),
            EffectSpec::Thorns => parts.orbit = Some(Accessory::Spikes),
            EffectSpec::SlackRegen | EffectSpec::LieFlat => {
                parts.back = Some(Accessory::FeatherWings);
                parts.gait = Some(Gait::Float);
            }
            EffectSpec::Overtime => parts.head = Some(Accessory::CoffeeCup),
            EffectSpec::HairLoss => parts.head = Some(Accessory::Bald),
            EffectSpec::AlreadyCrying => {
                parts.head = Some(Accessory::Horns);
                parts.gait = Some(Gait::Stomp);
                parts.tint = Some(TINT_RED);
            }
            EffectSpec::BlameShield => parts.gait = Some(Gait::Stomp),
            EffectSpec::Disclaimer => parts.back = Some(Accessory::ShieldPlates),
            EffectSpec::ShitMountain => parts.orbit = Some(Accessory::Flies),
            EffectSpec::DropDb => parts.back = Some(Accessory::Database),
            EffectSpec::P0Incident => {
                parts.gait = Some(Gait::Skitter);
                parts.tint = Some(TINT_RED);
            }
            EffectSpec::Yolo => {
                parts.gait = Some(Gait::Hop);
                parts.tint = Some(TINT_GOLD);
            }
            EffectSpec::Heretic => {
                parts.aura = Some(Aura::Hex);
                parts.tint = Some(TINT_HEX);
            }
            EffectSpec::Graceful => parts.gait = Some(Gait::Hop),
            EffectSpec::MentalResign => parts.gait = Some(Gait::Float),
            EffectSpec::Hurried => parts.gait = Some(Gait::Skitter),
            EffectSpec::WorkSmell => parts.tint = Some(TINT_GREY),
            EffectSpec::Goods => parts.orbit = Some(Accessory::Coins),
            _ => {}
        }
    }
    name_parts(def, &mut parts);
    // A stronger tier of the same item shows more of it.
    let tier = item.tier.min(3);
    if tier >= 2 {
        parts.grow *= 2;
        parts.shrink *= 2;
    }
    parts
}

/// The name layer: what an item is called in either language fills whatever its
/// effects left open, which is how the meme and character items get a look.
fn name_parts(def: &ItemDef, parts: &mut Parts) {
    let (en, zh) = def.name;
    let is = |names: &[&str], han: &[&str]| names.contains(&en) || han.contains(&zh);

    if parts.back.is_none() && is(&["Slacking", "Lie Flat"], &["摸鱼", "躺平"]) {
        parts.back = Some(Accessory::FeatherWings);
    }
    if parts.gait.is_none()
        && is(
            &["Slacking", "Lie Flat", "Quiet Quitting"],
            &["摸鱼", "躺平", "精神离职"],
        )
    {
        parts.gait = Some(Gait::Float);
    }
    if parts.head.is_none()
        && is(
            &["Already Crying", "Beast Trophy"],
            &["你已急哭", "兽战利品"],
        )
    {
        parts.head = Some(Accessory::Horns);
    }
    if parts.gait.is_none()
        && is(
            &["Already Crying", "Take the Blame", "Berserk Heart"],
            &["你已急哭", "背锅", "狂战之心"],
        )
    {
        parts.gait = Some(Gait::Stomp);
    }
    if parts.tint.is_none()
        && is(
            &[
                "Already Crying",
                "P0 Incident",
                "War Paint",
                "Berserk Heart",
            ],
            &["你已急哭", "P0事故", "战纹", "狂战之心"],
        )
    {
        parts.tint = Some(TINT_RED);
    }
    if parts.head.is_none() && is(&["Overtime"], &["加班"]) {
        parts.head = Some(Accessory::CoffeeCup);
    }
    if parts.head.is_none() && is(&["Hair Loss"], &["脱发"]) {
        parts.head = Some(Accessory::Bald);
    }
    if parts.orbit.is_none() && is(&["Legacy Heap"], &["屎山"]) {
        parts.orbit = Some(Accessory::Flies);
    }
    if parts.back.is_none() && is(&["Drop & Run"], &["删库跑路"]) {
        parts.back = Some(Accessory::Database);
    }
    if parts.orbit.is_none() && is(&["Lodestone"], &["磁铁"]) {
        parts.orbit = Some(Accessory::Magnet);
    }
    if parts.orbit.is_none()
        && is(
            &["Luck Ring", "Luck Stone", "Merch Drop"],
            &["运气环", "运气石", "谷子"],
        )
    {
        parts.orbit = Some(Accessory::Coins);
    }
    if parts.head.is_none()
        && is(
            &["Revive", "Sanctuary Ward", "Healing Touch"],
            &["复活", "圣域结", "治疗之触"],
        )
    {
        parts.head = Some(Accessory::Halo);
    }
    if parts.back.is_none()
        && is(
            &["Iron Skin", "Armor Ring", "Armor Stone", "Big Armor Stone"],
            &["铁皮", "护甲环", "护甲石", "大护甲石"],
        )
    {
        parts.back = Some(Accessory::ShieldPlates);
    }
    if parts.head.is_none() && is(&["Hit Ring"], &["吸血环"]) {
        parts.head = Some(Accessory::Fangs);
    }
    if parts.aura.is_none() && is(&["Fire Seed"], &["火种"]) {
        parts.aura = Some(Aura::Fire);
    }
    if parts.aura.is_none() && is(&["Ice Seed", "Mana Font"], &["冰种", "法力泉"]) {
        parts.aura = Some(Aura::Ice);
    }
    if parts.aura.is_none() && is(&["Heretic Path", "Deadly Poison"], &["邪修", "剧毒"]) {
        parts.aura = Some(Aura::Hex);
    }
    if parts.tint.is_none() && is(&["Heretic Path", "Shadow Cloak"], &["邪修", "影披"]) {
        parts.tint = Some(TINT_HEX);
    }
    if parts.tint.is_none() && is(&["YOLO Mode", "Overclock"], &["YOLO模式", "超频"]) {
        parts.tint = Some(TINT_GOLD);
    }
    if parts.tint.is_none() && is(&["Office Aura"], &["班味"]) {
        parts.tint = Some(TINT_GREY);
    }
    if parts.gait.is_none()
        && is(
            &["Scrambling", "P0 Incident"],
            &["匆匆忙忙连滚带爬", "P0事故"],
        )
    {
        parts.gait = Some(Gait::Skitter);
    }
    if parts.gait.is_none() && is(&["Graceful", "YOLO Mode"], &["曼妙", "YOLO模式"]) {
        parts.gait = Some(Gait::Hop);
    }
    if is(&["Big Life Stone"], &["大生命石"]) {
        parts.grow += 1;
    }
}

/// A weapon's parts: only the ones that show on the body.
fn weapon_parts(id: WeaponId) -> Parts {
    let mut parts = Parts::default();
    let (en, zh) = id.def().name;
    if en == "Keyboard Warrior" || zh == "键盘侠" {
        parts.back = Some(Accessory::Keyboard);
    } else if en == "Blue Screen" || zh == "蓝屏" {
        parts.head = Some(Accessory::ScreenFace);
    } else if en == "Shock" || en == "Shock Arrow" || zh == "雷电击" || zh == "雷箭" {
        parts.aura = Some(Aura::Bolt);
    }
    parts
}

/// The stack: every slot keeps its rarest part, so a long run keeps changing
/// the look without piling parts on top of each other.
#[derive(Clone, Copy, Debug, Default)]
struct Stack {
    grow: u32,
    shrink: u32,
    tint: Option<([u8; 3], u8)>,
    gait: Option<(Gait, u8)>,
    head: Option<(Accessory, u8)>,
    back: Option<(Accessory, u8)>,
    orbit: [Option<(Accessory, u8)>; 3],
    aura: Option<(Aura, u8)>,
}

impl Stack {
    fn add(&mut self, parts: Parts, rarity: u8) {
        self.grow += u32::from(parts.grow);
        self.shrink += u32::from(parts.shrink);
        fn offer<T: Copy>(slot: &mut Option<(T, u8)>, part: Option<T>, rarity: u8) {
            if let Some(part) = part
                && slot.is_none_or(|(_, held)| rarity > held)
            {
                *slot = Some((part, rarity));
            }
        }
        offer(&mut self.tint, parts.tint, rarity);
        offer(&mut self.gait, parts.gait, rarity);
        offer(&mut self.head, parts.head, rarity);
        offer(&mut self.back, parts.back, rarity);
        offer(&mut self.aura, parts.aura, rarity);
        if let Some(part) = parts.orbit {
            // The first free orbit; once all three are taken, the rarest wins.
            let free = self.orbit.iter().position(Option::is_none);
            match free {
                Some(index) => self.orbit[index] = Some((part, rarity)),
                None => {
                    let weakest = self
                        .orbit
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, held)| held.map_or(0, |(_, rarity)| rarity))
                        .map(|(index, _)| index)
                        .unwrap_or(0);
                    if let Some((_, held)) = self.orbit[weakest]
                        && rarity > held
                    {
                        self.orbit[weakest] = Some((part, rarity));
                    }
                }
            }
        }
    }

    fn finish(self) -> Look {
        // Each further step of growth or shrinkage counts for less, so a stack
        // of life stones swells the hero without turning it into a wall.
        let mut scale = Fixed::ONE;
        for step in 0..self.grow {
            scale += Fixed::from_ratio(11, 100 + 18 * step as i32);
        }
        for step in 0..self.shrink {
            scale -= Fixed::from_ratio(9, 100 + 18 * step as i32);
        }
        Look {
            scale: scale.clamp(SCALE_MIN, SCALE_MAX),
            tint: self.tint.map(|(tint, _)| tint),
            gait: self.gait.map_or(Gait::Walk, |(gait, _)| gait),
            head: self.head.map(|(part, _)| part),
            back: self.back.map(|(part, _)| part),
            orbit: self.orbit.map(|slot| slot.map(|(part, _)| part)),
            aura: self.aura.map(|(aura, _)| aura),
            transformations: 0,
            set_heads: [None; crate::data::TransformTag::COUNT],
            set_backs: [None; crate::data::TransformTag::COUNT],
            orbit_ring: [None; 5],
            orbit_tags: [None; 5],
            orbit_count: 3,
            aura_cubes: [None; 6],
            aura_tags: [None; 6],
        }
    }
}
