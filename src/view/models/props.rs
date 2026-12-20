//! Compile-time voxel props for the collection screens: weapons, items and
//! achievement trophies.
//!
//! The data tables carry no model for these, so each entry gets a shape from
//! what the data does say — a weapon's tag picks one of eight silhouettes, an
//! item's English name picks one of nine — and a colour from its own palette:
//! a weapon's `WeaponLook`, an item's rarity tier, a trophy's metal. Shapes
//! are baked once into statics; the colour banks are built once on first use
//! and then only read, so the repaint path never allocates.
//!
//! The stage contract is the one [`super`] documents: the pivot sits in the
//! middle of the footprint with `z = 0` on the ground, and the models are
//! painted in the shared sixteen-slot palette so one tint table can recolour
//! any of them.

use std::sync::OnceLock;

use mirui::types::Fixed;
use mirui_sprite_stack::raster::sprites::SpritePaint;
use mirui_sprite_stack::{Geometry, LayerEntrance, Pose, SampledStyle, SampledVisual, StackVisual};

use super::palette::{
    ACCENT, ACCENT_HI, BODY, BODY_HI, BODY_LO, BONE, EMBER, EYE, GLOW, GOLD, INK, SLOTS, STEEL,
    STEEL_LO, TRIM, TRIM_HI, dark_bank, expand_slots, light_bank, outline_color, slots,
};
use super::sculpt::{
    CX, CY, EMPTY, H, Scratch, blank, blob, block, put, ring as annulus, voxel_model,
};
use super::{ModelKind, VoxelModel, model};
use crate::data::{
    ActiveArtifactId, CharacterId, EnemyId, HotfixMacroId, ItemDef, ItemId, MiddlewareId, Palette,
    Stat, TransformTag, WeaponId, WeaponLook, item_transform_tag,
};

/// What a collection entry shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Hero(CharacterId),
    Enemy(EnemyId),
    SpecialBoss(crate::sim::BossRole),
    Item(ItemId),
    Weapon(WeaponId),
    Middleware(MiddlewareId),
    Active(ActiveArtifactId),
    Macro(HotfixMacroId),
    Transform(TransformTag),
    /// A trophy, by tier: 0 bronze, 1 silver, 2 gold, 3 gem.
    Trophy(u8),
}

/// One model with the palette, directional lighting banks and outline it is
/// drawn in. Every recoloured prop brings its own lit/shaded banks so 3D faces
/// shade in rich material hues instead of falling back to the grey placeholder.
#[derive(Clone, Copy)]
pub struct Prop {
    pub model: &'static VoxelModel,
    pub palette: Option<&'static [[u8; 4]]>,
    pub light: Option<&'static [u32]>,
    pub dark: Option<&'static [u32]>,
    pub outline: u32,
}

/// The shapes an entry can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Shape {
    Sword,
    Hammer,
    Spear,
    Gun,
    Bow,
    Staff,
    Orb,
    Flame,
    Shard,
    Spark,
    Bomb,
    Ring,
    Stone,
    Seed,
    Magnet,
    Heart,
    Stamp,
    Coin,
    Feather,
    Gem,
    Mushroom,
    Potion,
    Scroll,
    Key,
    Boot,
    Clock,
    Chip,
    Mug,
    Laptop,
    Shield,
    Battery,
    Headset,
}

/// A weapon's silhouette, from its look: what the weapon is, not the tag
/// order. An elemental orb stays an orb even though it is cast from a staff.
fn weapon_shape(def: &crate::data::WeaponDef) -> Shape {
    match def.look {
        WeaponLook::SwiftClub
        | WeaponLook::StoneClub
        | WeaponLook::HeavyClub
        | WeaponLook::FastClub
        | WeaponLook::BurstClub => Shape::Hammer,
        WeaponLook::SweepBlade
        | WeaponLook::ComboBlade
        | WeaponLook::GreatBlade
        | WeaponLook::FireBlade
        | WeaponLook::IceBlade
        | WeaponLook::ShockBlade => Shape::Sword,
        WeaponLook::ThrustSpear => Shape::Spear,
        WeaponLook::ShortBow
        | WeaponLook::LongBow
        | WeaponLook::FireBow
        | WeaponLook::IceBow
        | WeaponLook::ShockBow
        | WeaponLook::MultiBow => Shape::Bow,
        WeaponLook::Pistol => Shape::Gun,
        WeaponLook::FireOrb => Shape::Flame,
        WeaponLook::IceOrb => Shape::Shard,
        WeaponLook::ShockOrb => Shape::Spark,
        WeaponLook::LightOrb => Shape::Orb,
        WeaponLook::BurstShell => Shape::Bomb,
    }
}

/// An item's silhouette from everything the data actually says: its effect
/// kind first, then keywords in either name language, then a stable hash over
/// the whole shape set so no two unnamed items collapse onto one gem.
fn item_shape(def: &ItemDef) -> Shape {
    use crate::data::EffectSpec as E;
    for spec in def.effects {
        match spec {
            E::Magnet => return Shape::Magnet,
            E::LoopPierce | E::Thorns => return Shape::Spear,
            E::ExtraProjectile => return Shape::Bow,
            E::DodgeBlast | E::DropDb | E::P0Incident => return Shape::Bomb,
            E::SlackRegen | E::Hotfix | E::Revive => return Shape::Potion,
            E::Confuse | E::AcceptAll | E::CardCheck | E::Disclaimer => return Shape::Scroll,
            E::UndoShield | E::Overtime | E::Deadlock | E::Breakpoint => return Shape::Clock,
            E::BlameShield => return Shape::Shield,
            E::WorksOnMyMachine => return Shape::Laptop,
            E::LegacyBug | E::ShitMountain | E::MemLeak => return Shape::Chip,
            E::LieFlat | E::HairLoss | E::Graceful | E::Leisurely | E::MentalResign => {
                return Shape::Mug;
            }
            E::BuckPass | E::Interest | E::HarvestBonus | E::Goods => return Shape::Coin,
            E::CrateLuck | E::FreeReroll => return Shape::Key,
            E::BurnOnHit | E::ChillOnHit => return Shape::Seed,
            E::Hurried | E::ExternalFriction => return Shape::Boot,
            E::StatAdd(Stat::MaxHp, _) | E::StatMul(Stat::MaxHp, _) => return Shape::Heart,
            E::StatAdd(Stat::Armor, _) => return Shape::Shield,
            E::StatAdd(Stat::AttackSpeed, _) => return Shape::Battery,
            _ => {}
        }
    }
    const WORDS: [(&str, Shape); 36] = [
        ("Ring", Shape::Ring),
        ("环", Shape::Ring),
        ("Stone", Shape::Stone),
        ("石", Shape::Stone),
        ("Seed", Shape::Seed),
        ("种", Shape::Seed),
        ("Magnet", Shape::Magnet),
        ("磁", Shape::Magnet),
        ("Revive", Shape::Heart),
        ("复活", Shape::Heart),
        ("Crying", Shape::Heart),
        ("Card", Shape::Stamp),
        ("卡", Shape::Stamp),
        ("Accept", Shape::Stamp),
        ("Interest", Shape::Coin),
        ("利息", Shape::Coin),
        ("Ledger", Shape::Coin),
        ("Slacking", Shape::Headset),
        ("摸鱼", Shape::Headset),
        ("Lie Flat", Shape::Feather),
        ("躺平", Shape::Feather),
        ("Coffee", Shape::Mug),
        ("咖啡", Shape::Mug),
        ("Overclock", Shape::Chip),
        ("超频", Shape::Chip),
        ("Laptop", Shape::Laptop),
        ("电脑", Shape::Laptop),
        ("Shield", Shape::Shield),
        ("盾", Shape::Shield),
        ("Battery", Shape::Battery),
        ("电", Shape::Battery),
        ("Boot", Shape::Boot),
        ("靴", Shape::Boot),
        ("Key", Shape::Key),
        ("钥", Shape::Key),
        ("Clock", Shape::Clock),
    ];
    let mut index = 0;
    while index < WORDS.len() {
        if def.name.0.contains(WORDS[index].0) || def.name.1.contains(WORDS[index].0) {
            return WORDS[index].1;
        }
        index += 1;
    }
    // Stable FNV-1a over both names and the effect discriminant: spread the
    // leftovers across every silhouette instead of one fallback gem.
    const ALL: [Shape; 32] = [
        Shape::Sword,
        Shape::Hammer,
        Shape::Spear,
        Shape::Gun,
        Shape::Bow,
        Shape::Staff,
        Shape::Orb,
        Shape::Flame,
        Shape::Shard,
        Shape::Spark,
        Shape::Bomb,
        Shape::Ring,
        Shape::Stone,
        Shape::Seed,
        Shape::Magnet,
        Shape::Heart,
        Shape::Stamp,
        Shape::Coin,
        Shape::Feather,
        Shape::Gem,
        Shape::Mushroom,
        Shape::Potion,
        Shape::Scroll,
        Shape::Key,
        Shape::Boot,
        Shape::Clock,
        Shape::Chip,
        Shape::Mug,
        Shape::Laptop,
        Shape::Shield,
        Shape::Battery,
        Shape::Headset,
    ];
    let mut hash: u32 = 2_166_136_261;
    for byte in def.name.0.bytes().chain(def.name.1.bytes()) {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash ^= def.effects.len() as u32;
    hash = hash.wrapping_mul(16_777_619);
    hash ^= def.owner.map(|c| c as u32).unwrap_or(0);
    hash = hash.wrapping_mul(16_777_619);
    ALL[(hash as usize) % ALL.len()]
}

/// One entry's baked shape.
fn shape_model(shape: Shape) -> &'static VoxelModel {
    match shape {
        Shape::Sword => &SWORD,
        Shape::Hammer => &HAMMER,
        Shape::Spear => &SPEAR,
        Shape::Gun => &GUN,
        Shape::Bow => &BOW,
        Shape::Staff => &STAFF,
        Shape::Orb => &ORB,
        Shape::Flame => &FLAME,
        Shape::Shard => &SHARD,
        Shape::Spark => &SPARK,
        Shape::Bomb => &BOMB,
        Shape::Ring => &RING,
        Shape::Stone => &STONE,
        Shape::Seed => &SEED,
        Shape::Magnet => &MAGNET,
        Shape::Heart => &HEART,
        Shape::Stamp => &STAMP,
        Shape::Coin => &COIN,
        Shape::Feather => &FEATHER,
        Shape::Gem => &GEM,
        Shape::Mushroom => &MUSHROOM,
        Shape::Potion => &POTION,
        Shape::Scroll => &SCROLL,
        Shape::Key => &KEY,
        Shape::Boot => &BOOT,
        Shape::Clock => &CLOCK,
        Shape::Chip => &CHIP,
        Shape::Mug => &MUG,
        Shape::Laptop => &LAPTOP,
        Shape::Shield => &SHIELD,
        Shape::Battery => &BATTERY,
        Shape::Headset => &HEADSET,
    }
}

/// The trophy metals, the tier colours and the grey an unmet entry is drawn in.
const BRONZE: Palette = Palette::new([196, 122, 62], [120, 70, 36], [255, 196, 120]);
const SILVER: Palette = Palette::new([198, 204, 214], [120, 126, 140], [250, 250, 255]);
const GOLDEN: Palette = Palette::new([246, 200, 88], [170, 120, 40], [255, 240, 170]);
const JEWEL: Palette = Palette::new([120, 220, 200], [60, 130, 140], [220, 255, 250]);
const UNKNOWN: Palette = Palette::new([74, 70, 86], [46, 42, 56], [100, 94, 112]);
/// Curated multi-material relic palettes: each item gets a vivid thematic
/// material look (forged steel, ruby crystal, glacial sapphire, royal gold,
/// espresso ceramic, cyber neon, emerald elixir, amethyst) modulated subtly
/// by rarity tier so items never collapse into 4 flat monochrome colours!
fn item_palette(id: ItemId) -> Palette {
    use crate::data::EffectSpec as E;
    if id == ItemId::Disclaimer {
        // Gilt rollers, dark binding, red wax seal.
        return Palette::new([255, 203, 97], [93, 38, 55], [243, 58, 72]);
    }
    let def = id.def();
    let mut h: u32 = 2_166_136_261;
    for b in def.name.0.bytes().chain(def.name.1.bytes()) {
        h ^= u32::from(b);
        h = h.wrapping_mul(16_777_619);
    }
    let var = (h as usize) % 3;

    // 1. High-signal elemental / iconic keyword palettes first.
    let name_en = def.name.0;
    let name_zh = def.name.1;
    let mut base: Option<Palette> = None;
    for spec in def.effects {
        match spec {
            E::BurnOnHit | E::DodgeBlast | E::P0Incident | E::DropDb => {
                base = Some(match var {
                    0 => Palette::new([224, 78, 54], [62, 42, 56], [255, 206, 72]),
                    1 => Palette::new([240, 108, 48], [86, 44, 42], [255, 232, 112]),
                    _ => Palette::new([198, 58, 72], [54, 44, 68], [255, 168, 64]),
                });
                break;
            }
            E::ChillOnHit => {
                base = Some(match var {
                    0 => Palette::new([82, 194, 248], [38, 72, 134], [192, 250, 255]),
                    1 => Palette::new([108, 166, 252], [46, 58, 128], [164, 244, 255]),
                    _ => Palette::new([74, 218, 224], [34, 86, 118], [218, 255, 255]),
                });
                break;
            }
            E::Revive | E::Hotfix | E::StatAdd(Stat::MaxHp, _) | E::StatMul(Stat::MaxHp, _) => {
                base = Some(match var {
                    0 => Palette::new([228, 72, 102], [96, 44, 58], [255, 214, 128]),
                    1 => Palette::new([72, 214, 146], [38, 92, 72], [214, 255, 186]),
                    _ => Palette::new([238, 94, 124], [82, 46, 76], [148, 246, 222]),
                });
                break;
            }
            E::SlackRegen | E::LieFlat | E::Leisurely | E::Graceful | E::MentalResign => {
                base = Some(match var {
                    0 => Palette::new([188, 118, 68], [82, 46, 32], [114, 238, 174]),
                    1 => Palette::new([86, 216, 158], [44, 96, 78], [252, 218, 108]),
                    _ => Palette::new([166, 128, 86], [72, 52, 42], [136, 228, 255]),
                });
                break;
            }
            E::Interest | E::HarvestBonus | E::BuckPass | E::Goods | E::CrateLuck => {
                base = Some(match var {
                    0 => Palette::new([244, 192, 66], [138, 48, 56], [255, 244, 162]),
                    1 => Palette::new([234, 164, 58], [94, 56, 42], [116, 244, 206]),
                    _ => Palette::new([214, 176, 84], [76, 54, 92], [255, 224, 112]),
                });
                break;
            }
            E::Magnet | E::WorksOnMyMachine | E::LegacyBug | E::MemLeak | E::AcceptAll => {
                base = Some(match var {
                    0 => Palette::new([76, 176, 248], [44, 52, 92], [108, 248, 255]),
                    1 => Palette::new([112, 232, 134], [42, 78, 66], [244, 228, 98]),
                    _ => Palette::new([148, 114, 248], [48, 44, 96], [96, 242, 255]),
                });
                break;
            }
            E::BlameShield | E::Thorns | E::StatAdd(Stat::Armor, _) => {
                base = Some(match var {
                    0 => Palette::new([146, 166, 198], [58, 66, 94], [255, 164, 68]),
                    1 => Palette::new([118, 148, 186], [52, 58, 82], [96, 238, 255]),
                    _ => Palette::new([168, 142, 116], [66, 56, 62], [255, 206, 86]),
                });
                break;
            }
            _ => {}
        }
    }
    let pal = base.unwrap_or_else(|| {
        if name_en.contains("Fire") || name_zh.contains("火") || name_zh.contains("炎") {
            Palette::new([228, 82, 52], [68, 42, 52], [255, 212, 82])
        } else if name_en.contains("Ice") || name_zh.contains("冰") || name_zh.contains("寒") {
            Palette::new([84, 198, 248], [38, 76, 138], [198, 252, 255])
        } else if name_en.contains("Coffee") || name_zh.contains("咖啡") {
            Palette::new([182, 112, 64], [78, 44, 28], [255, 216, 124])
        } else {
            // Harmonized multi-material palette from the item's 3-piece Set identity (or neutral studio palette)!
            match (item_transform_tag(id), var) {
                (Some(TransformTag::MemeCat), 0) => {
                    Palette::new([214, 102, 246], [76, 44, 118], [255, 206, 84])
                }
                (Some(TransformTag::MemeCat), 1) => {
                    Palette::new([244, 118, 162], [86, 46, 98], [116, 244, 255])
                }
                (Some(TransformTag::MemeCat), _) => {
                    Palette::new([248, 158, 74], [98, 48, 96], [255, 234, 128])
                }
                (Some(TransformTag::AiCode), 0) => {
                    Palette::new([74, 184, 248], [40, 56, 102], [116, 252, 238])
                }
                (Some(TransformTag::AiCode), 1) => {
                    Palette::new([126, 118, 252], [46, 48, 104], [92, 242, 255])
                }
                (Some(TransformTag::AiCode), _) => {
                    Palette::new([78, 218, 198], [38, 78, 96], [244, 218, 96])
                }
                (Some(TransformTag::SlackHeal), 0) => {
                    Palette::new([78, 212, 152], [42, 92, 76], [255, 224, 118])
                }
                (Some(TransformTag::SlackHeal), 1) => {
                    Palette::new([192, 132, 78], [84, 52, 36], [126, 242, 184])
                }
                (Some(TransformTag::SlackHeal), _) => {
                    Palette::new([98, 206, 214], [44, 82, 98], [248, 236, 148])
                }
                (Some(TransformTag::HardwareOps), 0) => {
                    Palette::new([152, 172, 204], [58, 66, 96], [255, 148, 64])
                }
                (Some(TransformTag::HardwareOps), 1) => {
                    Palette::new([224, 96, 68], [68, 64, 86], [108, 240, 255])
                }
                (Some(TransformTag::HardwareOps), _) => {
                    Palette::new([176, 146, 108], [68, 56, 62], [255, 214, 78])
                }
                (Some(TransformTag::CapitalDebt), 0) => {
                    Palette::new([246, 194, 68], [134, 44, 58], [255, 246, 168])
                }
                (Some(TransformTag::CapitalDebt), 1) => {
                    Palette::new([214, 78, 96], [92, 42, 62], [255, 214, 84])
                }
                (Some(TransformTag::CapitalDebt), _) => {
                    Palette::new([166, 218, 96], [58, 86, 52], [255, 224, 96])
                }
                (Some(TransformTag::ElementalAlch), 0) => {
                    Palette::new([64, 222, 168], [52, 86, 92], [255, 198, 72])
                }
                (Some(TransformTag::ElementalAlch), 1) => {
                    Palette::new([76, 198, 238], [56, 68, 106], [108, 252, 186])
                }
                (Some(TransformTag::ElementalAlch), _) => {
                    Palette::new([236, 146, 68], [54, 88, 84], [116, 246, 255])
                }
                (Some(TransformTag::VoidKernel), 0) => {
                    Palette::new([136, 78, 244], [46, 26, 86], [92, 244, 255])
                }
                (Some(TransformTag::VoidKernel), 1) => {
                    Palette::new([188, 74, 228], [52, 28, 94], [122, 238, 255])
                }
                (Some(TransformTag::VoidKernel), _) => {
                    Palette::new([92, 98, 232], [38, 28, 78], [244, 112, 226])
                }
                (Some(TransformTag::CrunchOverdrive), 0) => {
                    Palette::new([242, 66, 104], [78, 34, 64], [255, 214, 76])
                }
                (Some(TransformTag::CrunchOverdrive), 1) => {
                    Palette::new([252, 118, 56], [84, 36, 54], [255, 244, 138])
                }
                (Some(TransformTag::CrunchOverdrive), _) => {
                    Palette::new([224, 58, 128], [64, 36, 72], [255, 186, 68])
                }
                (None, 0) => Palette::new([134, 152, 188], [56, 64, 92], [218, 232, 255]),
                (None, 1) => Palette::new([158, 146, 182], [62, 58, 86], [246, 216, 136]),
                (None, _) => Palette::new([124, 166, 174], [48, 68, 82], [186, 242, 232]),
            }
        }
    });

    // Subtle rarity prestige modulation: T3/T4 gain crisp radiant luster & gilded accent punch.
    let rarity = def.rarity.clamp(1, 4);
    let lift = |c: [u8; 3], target: [u8; 3], k: i32| -> [u8; 3] {
        [
            ((i32::from(c[0]) * (256 - k) + i32::from(target[0]) * k) / 256) as u8,
            ((i32::from(c[1]) * (256 - k) + i32::from(target[1]) * k) / 256) as u8,
            ((i32::from(c[2]) * (256 - k) + i32::from(target[2]) * k) / 256) as u8,
        ]
    };
    match rarity {
        4 => Palette::new(
            lift(pal.primary, [255, 218, 96], 44),
            pal.secondary,
            lift(pal.accent, [255, 248, 178], 64),
        ),
        3 => Palette::new(
            lift(pal.primary, [232, 168, 255], 26),
            pal.secondary,
            lift(pal.accent, [255, 242, 210], 34),
        ),
        _ => pal,
    }
}

/// One entry's colours: the model, its palette table, directional light/dark banks and outline.
struct Entry {
    model: &'static VoxelModel,
    palette: [[u8; 4]; SLOTS],
    light: [u32; SLOTS],
    dark: [u32; SLOTS],
    outline: u32,
}

impl Entry {
    fn new(model: &'static VoxelModel, tint: Palette) -> Self {
        let palette = slots(tint);
        Self {
            model,
            palette,
            light: light_bank(palette),
            dark: dark_bank(palette),
            outline: outline_color(palette),
        }
    }

    /// True unified dark-obsidian mystery silhouette across all 48 material
    /// slots so locked `???` entries never leak bright gold, chrome, or ember.
    fn unknown(model: &'static VoxelModel) -> Self {
        let palette: [[u8; 4]; SLOTS] = expand_slots([
            [56, 54, 74, 255],    // BODY
            [78, 76, 102, 255],   // BODY_HI
            [36, 34, 50, 255],    // BODY_LO
            [44, 42, 60, 255],    // TRIM
            [66, 64, 88, 255],    // TRIM_HI
            [68, 66, 92, 255],    // ACCENT
            [86, 84, 114, 255],   // ACCENT_HI
            [102, 100, 130, 255], // EYE
            [20, 18, 30, 255],    // PUPIL
            [24, 22, 36, 255],    // INK
            [76, 76, 100, 255],   // STEEL
            [42, 42, 60, 255],    // STEEL_LO
            [70, 68, 92, 255],    // BONE
            [90, 88, 120, 255],   // GLOW
            [74, 72, 98, 255],    // EMBER
            [82, 80, 108, 255],   // GOLD
        ]);
        Self {
            model,
            palette,
            light: light_bank(palette),
            dark: dark_bank(palette),
            outline: outline_color(palette),
        }
    }

    fn prop(&'static self) -> Prop {
        Prop {
            model: self.model,
            palette: Some(&self.palette),
            light: Some(&self.light),
            dark: Some(&self.dark),
            outline: self.outline,
        }
    }
}

/// Where each kind sits in the table: weapons, then items, then middleware
/// plugins, then active artifacts, then four trophies and the unknown silhouette.
const WEAPON_BASE: usize = 0;
const ITEM_BASE: usize = WEAPON_BASE + WeaponId::COUNT;
const MIDDLEWARE_BASE: usize = ITEM_BASE + ItemId::COUNT;
const ACTIVE_BASE: usize = MIDDLEWARE_BASE + MiddlewareId::COUNT;
const MACRO_BASE: usize = ACTIVE_BASE + ActiveArtifactId::COUNT;
const TRANSFORM_BASE: usize = MACRO_BASE + HotfixMacroId::COUNT;
const TROPHY_BASE: usize = TRANSFORM_BASE + TransformTag::COUNT;
const UNKNOWN_SLOT: usize = TROPHY_BASE + 4;
const TABLE_LEN: usize = UNKNOWN_SLOT + 1;

fn middleware_shape_and_palette(id: MiddlewareId) -> (Shape, Palette) {
    match id {
        MiddlewareId::RecurseProxy => (
            Shape::Chip,
            Palette::new([168, 108, 255], [76, 44, 146], [228, 198, 255]),
        ),
        MiddlewareId::MemoryLeak => (
            Shape::Battery,
            Palette::new([132, 232, 88], [58, 118, 42], [204, 255, 162]),
        ),
        MiddlewareId::PointerBus => (
            Shape::Chip,
            Palette::new([84, 224, 255], [42, 108, 168], [198, 248, 255]),
        ),
        MiddlewareId::GcBlackHole => (
            Shape::Orb,
            Palette::new([112, 62, 198], [38, 22, 74], [226, 132, 255]),
        ),
        MiddlewareId::HotReloadBeam => (
            Shape::Laptop,
            Palette::new([255, 118, 72], [148, 52, 34], [255, 226, 128]),
        ),
        MiddlewareId::ForkThread => (
            Shape::Spear,
            Palette::new([98, 178, 255], [46, 86, 158], [196, 232, 255]),
        ),
        MiddlewareId::EventLoop => (
            Shape::Clock,
            Palette::new([244, 196, 78], [136, 96, 36], [255, 240, 168]),
        ),
        MiddlewareId::EspressoPump => (
            Shape::Mug,
            Palette::new([176, 108, 62], [86, 48, 28], [248, 186, 108]),
        ),
        MiddlewareId::CryoPipe => (
            Shape::Shard,
            Palette::new([96, 212, 248], [46, 118, 168], [216, 250, 255]),
        ),
        MiddlewareId::OrbitMiddleware => (
            Shape::Gem,
            Palette::new([192, 116, 248], [94, 52, 148], [244, 196, 255]),
        ),
        MiddlewareId::BountyHook => (
            Shape::Coin,
            Palette::new([252, 206, 74], [148, 104, 34], [255, 244, 162]),
        ),
        MiddlewareId::DemolitionDriver => (
            Shape::Bomb,
            Palette::new([236, 84, 64], [122, 38, 34], [255, 204, 92]),
        ),
        MiddlewareId::HomingRouter => (
            Shape::Headset,
            Palette::new([92, 238, 192], [44, 122, 102], [196, 255, 234]),
        ),
        MiddlewareId::FlameBarrel => (
            Shape::Flame,
            Palette::new([252, 124, 54], [142, 54, 24], [255, 224, 122]),
        ),
        MiddlewareId::CritCompiler => (
            Shape::Sword,
            Palette::new([248, 86, 142], [132, 36, 74], [255, 196, 218]),
        ),
        MiddlewareId::ShieldProxy => (
            Shape::Shield,
            Palette::new([88, 196, 252], [44, 96, 154], [196, 238, 255]),
        ),
        MiddlewareId::MirrorProxy => (
            Shape::Shard,
            Palette::new([134, 242, 255], [56, 128, 196], [248, 224, 255]),
        ),
        MiddlewareId::KillPipeline => (
            Shape::Spark,
            Palette::new([255, 92, 114], [148, 34, 58], [255, 228, 112]),
        ),
        MiddlewareId::QuantumSync => (
            Shape::Ring,
            Palette::new([98, 250, 206], [36, 134, 116], [236, 255, 168]),
        ),
    }
}

fn active_shape_and_palette(id: ActiveArtifactId) -> (Shape, Palette) {
    match id {
        ActiveArtifactId::CtrlZDice => (
            Shape::Gem,
            Palette::new([112, 228, 255], [48, 108, 164], [255, 232, 128]),
        ),
        ActiveArtifactId::GitRevertHourglass => (
            Shape::Clock,
            Palette::new([196, 142, 255], [88, 56, 152], [118, 244, 255]),
        ),
        ActiveArtifactId::SudoRmRfTerminal => (
            Shape::Laptop,
            Palette::new([244, 68, 84], [118, 28, 42], [255, 212, 92]),
        ),
        ActiveArtifactId::DecoyDummy => (
            Shape::Headset,
            Palette::new([242, 196, 88], [132, 94, 42], [255, 244, 178]),
        ),
        ActiveArtifactId::RollbackShield => (
            Shape::Shield,
            Palette::new([76, 232, 198], [34, 114, 102], [202, 255, 242]),
        ),
        ActiveArtifactId::VoidProjector => (
            Shape::Orb,
            Palette::new([168, 72, 248], [64, 26, 118], [108, 242, 255]),
        ),
    }
}

fn macro_shape_and_palette(id: HotfixMacroId) -> (Shape, Palette) {
    match id {
        HotfixMacroId::Kill9 => (
            Shape::Sword,
            Palette::new([238, 62, 78], [124, 26, 42], [255, 212, 108]),
        ),
        HotfixMacroId::GitCherryPick => (
            Shape::Gem,
            Palette::new([184, 96, 255], [78, 38, 148], [104, 242, 255]),
        ),
        HotfixMacroId::Chmod777 => (
            Shape::Key,
            Palette::new([74, 224, 154], [34, 108, 78], [252, 224, 108]),
        ),
        HotfixMacroId::OomKiller => (
            Shape::Bomb,
            Palette::new([78, 206, 248], [34, 96, 148], [255, 138, 92]),
        ),
        HotfixMacroId::HotfixShield => (
            Shape::Shield,
            Palette::new([82, 186, 255], [38, 86, 152], [198, 246, 255]),
        ),
        HotfixMacroId::RefactorClean => (
            Shape::Scroll,
            Palette::new([98, 232, 198], [44, 114, 102], [255, 234, 142]),
        ),
        HotfixMacroId::SudoSu => (
            Shape::Battery,
            Palette::new([252, 132, 58], [136, 52, 26], [255, 236, 128]),
        ),
        HotfixMacroId::DockerComposeUp => (
            Shape::Chip,
            Palette::new([76, 166, 248], [36, 78, 144], [148, 244, 255]),
        ),
    }
}

fn transform_shape_and_palette(tag: TransformTag) -> (Shape, Palette) {
    match tag {
        TransformTag::MemeCat => (
            Shape::Spark,
            Palette::new([250, 178, 68], [148, 62, 158], [255, 232, 142]),
        ),
        TransformTag::AiCode => (
            Shape::Laptop,
            Palette::new([82, 226, 255], [46, 68, 164], [192, 250, 255]),
        ),
        TransformTag::SlackHeal => (
            Shape::Mug,
            Palette::new([86, 224, 164], [38, 114, 86], [218, 255, 228]),
        ),
        TransformTag::HardwareOps => (
            Shape::Shield,
            Palette::new([238, 96, 76], [88, 96, 122], [122, 238, 255]),
        ),
        TransformTag::CapitalDebt => (
            Shape::Coin,
            Palette::new([252, 206, 74], [164, 48, 68], [255, 244, 172]),
        ),
        TransformTag::ElementalAlch => (
            Shape::Potion,
            Palette::new([68, 234, 174], [242, 152, 56], [122, 248, 255]),
        ),
        TransformTag::VoidKernel => (
            Shape::Gem,
            Palette::new([142, 74, 246], [52, 28, 102], [96, 246, 255]),
        ),
        TransformTag::CrunchOverdrive => (
            Shape::Spark,
            Palette::new([246, 62, 106], [255, 152, 48], [255, 236, 118]),
        ),
    }
}

/// The whole tint table, built once and then only read.
fn table() -> &'static [Entry] {
    static TABLE: OnceLock<&'static [Entry]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut entries: Vec<Entry> = Vec::with_capacity(TABLE_LEN);
        for id in WeaponId::ALL {
            let def = id.def();
            entries.push(Entry::new(
                shape_model(weapon_shape(def)),
                def.look.palette(),
            ));
        }
        for id in ItemId::ALL {
            let def = id.def();
            entries.push(Entry::new(shape_model(item_shape(def)), item_palette(id)));
        }
        for id in MiddlewareId::ALL {
            let (shape, tint) = middleware_shape_and_palette(id);
            entries.push(Entry::new(shape_model(shape), tint));
        }
        for id in ActiveArtifactId::ALL {
            let (shape, tint) = active_shape_and_palette(id);
            entries.push(Entry::new(shape_model(shape), tint));
        }
        for id in HotfixMacroId::ALL {
            let (shape, tint) = macro_shape_and_palette(id);
            entries.push(Entry::new(shape_model(shape), tint));
        }
        for tag in TransformTag::ALL {
            let (shape, tint) = transform_shape_and_palette(tag);
            entries.push(Entry::new(shape_model(shape), tint));
        }
        for tint in [BRONZE, SILVER, GOLDEN, JEWEL] {
            entries.push(Entry::new(&CUP, tint));
        }
        entries.push(Entry::unknown(&GEM));
        Box::leak(entries.into_boxed_slice())
    })
}

/// The prop an entry shows. Actors use the banks their own model was baked
/// with; everything else is a table lookup.
pub fn entry_prop(kind: EntryKind) -> Prop {
    match kind {
        EntryKind::Hero(id) => actor_prop(ModelKind::Player(id)),
        EntryKind::Enemy(id) => actor_prop(ModelKind::Enemy(id)),
        EntryKind::SpecialBoss(role) => {
            let m = super::special_boss_model(role)
                .unwrap_or_else(|| model(ModelKind::Enemy(EnemyId::TheBurnout)));
            Prop {
                model: m,
                palette: None,
                light: None,
                dark: None,
                outline: m.outline,
            }
        }
        EntryKind::Weapon(id) => table()[WEAPON_BASE + id as usize].prop(),
        EntryKind::Item(id) => table()[ITEM_BASE + id as usize].prop(),
        EntryKind::Middleware(id) => table()[MIDDLEWARE_BASE + id as usize].prop(),
        EntryKind::Active(id) => table()[ACTIVE_BASE + id as usize].prop(),
        EntryKind::Macro(id) => table()[MACRO_BASE + id as usize].prop(),
        EntryKind::Transform(tag) => table()[TRANSFORM_BASE + tag as usize].prop(),
        EntryKind::Trophy(tier) => {
            let tier = usize::from(tier.min(3));
            let entry = &table()[TROPHY_BASE + tier];
            if tier == 3 {
                Prop {
                    model: &CUP_GEM,
                    palette: Some(&entry.palette),
                    light: Some(&entry.light),
                    dark: Some(&entry.dark),
                    outline: entry.outline,
                }
            } else {
                entry.prop()
            }
        }
    }
}

/// Resolve any live shop or arena pedestal offer to its 3D voxel prop & palette.
pub fn offer_prop(kind: crate::sim::OfferKind) -> Prop {
    match kind {
        crate::sim::OfferKind::Weapon(id, _) => entry_prop(EntryKind::Weapon(id)),
        crate::sim::OfferKind::Item(id, _) => entry_prop(EntryKind::Item(id)),
        crate::sim::OfferKind::Middleware(id, _) => entry_prop(EntryKind::Middleware(id)),
        crate::sim::OfferKind::ActiveArtifact(id) => entry_prop(EntryKind::Active(id)),
    }
}

/// The silhouette an unmet entry shows instead of its real colours.
pub fn unknown_prop(kind: EntryKind) -> Prop {
    let entry = &table()[UNKNOWN_SLOT];
    Prop {
        model: entry_prop(kind).model,
        palette: Some(&entry.palette),
        light: Some(&entry.light),
        dark: Some(&entry.dark),
        outline: entry.outline,
    }
}

fn actor_prop(kind: ModelKind) -> Prop {
    let model = model(kind);
    Prop {
        model,
        palette: None,
        light: None,
        dark: None,
        outline: model.outline,
    }
}

/// One member's visual: the prop at `pose`, `zoom` times its baked size, mixed
/// toward white by `flash`.
pub fn visual(prop: Prop, pose: Pose, zoom: Fixed, flash: Fixed) -> SampledVisual {
    let spacing = Fixed::from_ratio(prop.model.stack.spacing_q8(), 256);
    let style = SampledStyle {
        axes: [
            [Fixed::ONE, Fixed::ZERO, Fixed::ZERO],
            [Fixed::ZERO, Fixed::ZERO, Fixed::ONE],
            [Fixed::ZERO, Fixed::ONE, Fixed::ZERO],
        ],
        scale: spacing * zoom,
        layer_spacing: spacing * zoom,
        depth_radius: prop.model.radius
            + Fixed::from_int(i32::from(prop.model.layers)) * spacing * zoom,
        max_cell_pixels: Fixed::from_int(4),
        cull_margin: Fixed::ZERO,
        entrance: LayerEntrance {
            elapsed: Fixed::ONE,
            delay_per_layer: Fixed::ZERO,
            duration: Fixed::ONE,
            viewport_height_scale: Fixed::ZERO,
            distance: Fixed::ZERO,
        },
        paint: SpritePaint {
            depth_bias: Fixed::ZERO,
            opacity: Fixed::ONE,
            outline: Some(prop.outline),
        },
        palettes: [
            prop.light.unwrap_or(prop.model.light),
            prop.dark.unwrap_or(prop.model.dark),
        ],
    };
    let mut visual = StackVisual::new(Geometry::Sampled(prop.model.stack)).at(pose);
    if let Some(palette) = prop.palette {
        visual = visual.with_palette(palette);
    }
    visual
        .with_flash(flash.clamp(Fixed::ZERO, Fixed::ONE))
        .with_sampled_style(style)
}

// --- Shapes ---------------------------------------------------------------
//
// Every shape is sculpted as a multi-material pixel-art relic (forged steel,
// royal gold trim, dark ink seams, glowing cores & specular catchlights)
// standing around the grid centre on layer 0.

const fn sword() -> Scratch {
    let mut g = blank();
    // Gilded pommel + wrapped grip + ornate winged crossguard.
    blob(&mut g, [CX, CY, 4], [3, 3, 3], 2, GOLD);
    block(&mut g, [27, 27, 5], [28, 28, 10], TRIM);
    put(&mut g, 27, 27, 7, GOLD);
    put(&mut g, 28, 28, 9, GOLD);
    block(&mut g, [21, 26, 11], [34, 29, 12], GOLD);
    block(&mut g, [26, 26, 11], [29, 29, 13], ACCENT);
    put(&mut g, 27, 26, 12, GLOW);
    // Double-beveled forged blade with gleaming steel edge & rune fuller.
    block(&mut g, [25, 27, 13], [30, 28, 23], STEEL);
    block(&mut g, [26, 27, 13], [29, 28, 22], BODY);
    block(&mut g, [27, 27, 14], [28, 28, 20], GLOW);
    block(&mut g, [25, 27, 14], [25, 28, 22], EYE);
    block(&mut g, [26, 27, 24], [29, 28, 25], STEEL);
    block(&mut g, [27, 27, 26], [28, 28, 28], EYE);
    g
}

const fn hammer() -> Scratch {
    let mut g = blank();
    block(&mut g, [26, 26, 0], [29, 29, 2], GOLD);
    block(&mut g, [27, 27, 2], [28, 28, 14], TRIM);
    block(&mut g, [26, 26, 13], [29, 29, 14], GOLD);
    // Heavy chamfered warhead with forged iron faces, gold bands & plasma core.
    block(&mut g, [19, 24, 15], [36, 31, 22], BODY);
    block(&mut g, [19, 24, 22], [36, 31, 22], BODY_HI);
    block(&mut g, [22, 24, 15], [23, 31, 22], GOLD);
    block(&mut g, [32, 24, 15], [33, 31, 22], GOLD);
    block(&mut g, [26, 24, 17], [29, 31, 20], ACCENT);
    block(&mut g, [27, 24, 18], [28, 24, 19], GLOW);
    block(&mut g, [18, 25, 16], [18, 30, 21], STEEL_LO);
    block(&mut g, [37, 25, 16], [37, 30, 21], STEEL);
    put(&mut g, 37, 25, 21, EYE);
    g
}

const fn spear() -> Scratch {
    let mut g = blank();
    block(&mut g, [27, 27, 0], [28, 28, 17], TRIM);
    block(&mut g, [26, 26, 0], [29, 29, 2], GOLD);
    block(&mut g, [24, 26, 16], [31, 29, 18], GOLD);
    block(&mut g, [25, 27, 18], [30, 28, 22], BODY);
    block(&mut g, [27, 27, 19], [28, 28, 23], GLOW);
    block(&mut g, [25, 27, 19], [25, 28, 22], EYE);
    block(&mut g, [26, 27, 23], [29, 28, 25], STEEL);
    block(&mut g, [27, 27, 26], [28, 28, 29], EYE);
    g
}

const fn gun() -> Scratch {
    let mut g = blank();
    // Cyber sidearm: dark gunmetal receiver, chrome top rail, glowing plasma cell.
    block(&mut g, [17, 26, 9], [36, 29, 13], BODY);
    block(&mut g, [17, 26, 13], [36, 29, 13], STEEL);
    block(&mut g, [18, 26, 11], [35, 26, 11], INK);
    block(&mut g, [36, 26, 10], [38, 29, 12], STEEL_LO);
    block(&mut g, [38, 27, 10], [38, 28, 11], GLOW);
    block(&mut g, [19, 26, 2], [23, 29, 8], TRIM);
    block(&mut g, [20, 26, 2], [22, 29, 3], GOLD);
    block(&mut g, [25, 26, 6], [28, 29, 8], STEEL_LO);
    block(&mut g, [22, 26, 10], [27, 29, 12], ACCENT);
    put(&mut g, 24, 26, 11, GLOW);
    block(&mut g, [20, 27, 14], [23, 28, 15], GOLD);
    g
}

/// Recurve energy bow with gilded grip, metallic limb tips, and luminous arrow rest.
const fn bow() -> Scratch {
    let mut g = blank();
    let mut z = 0;
    while z < H as i32 {
        let mut x = 0;
        while x < 56 {
            let dx = 2 * x + 1 - CX;
            let dz = 2 * z + 1 - 22;
            let d2 = dx * dx + dz * dz;
            if dx >= -2 && d2 <= 21 * 21 && d2 >= 16 * 16 {
                let col = if d2 >= 19 * 19 { BODY_HI } else { BODY };
                put(&mut g, x, 27, z, col);
                put(&mut g, x, 28, z, col);
            }
            x += 1;
        }
        z += 1;
    }
    // Glowing bowstring + gold limb caps + glowing grip core.
    block(&mut g, [27, 27, 2], [27, 28, 20], BONE);
    put(&mut g, 27, 27, 11, GLOW);
    block(&mut g, [27, 26, 1], [30, 29, 3], GOLD);
    block(&mut g, [27, 26, 19], [30, 29, 21], GOLD);
    block(&mut g, [36, 26, 9], [38, 29, 13], GOLD);
    block(&mut g, [37, 26, 10], [38, 29, 12], ACCENT);
    put(&mut g, 38, 26, 11, GLOW);
    g
}

/// Arcane staff: banded shaft, gilded cradle prongs, and radiant floating crystal orb.
const fn staff() -> Scratch {
    let mut g = blank();
    block(&mut g, [26, 26, 0], [29, 29, 2], GOLD);
    block(&mut g, [27, 27, 2], [28, 28, 14], TRIM);
    block(&mut g, [26, 26, 7], [29, 29, 8], GOLD);
    block(&mut g, [23, 23, 14], [32, 32, 16], GOLD);
    block(&mut g, [23, 26, 16], [24, 29, 22], GOLD);
    block(&mut g, [31, 26, 16], [32, 29, 22], GOLD);
    blob(&mut g, [CX, CY, 23], [8, 8, 8], 2, ACCENT);
    blob(&mut g, [CX, CY, 24], [5, 5, 5], 2, GLOW);
    put(&mut g, 26, 25, 26, EYE);
    g
}

/// A light orb: gilded pedestal ring cradling a faceted luminous energy sphere.
const fn orb() -> Scratch {
    let mut g = blank();
    annulus(&mut g, [CX, CY], [6, 6], [11, 11], 0, 2, GOLD);
    annulus(&mut g, [CX, CY], [5, 5], [9, 9], 3, 4, TRIM);
    blob(&mut g, [CX, CY, 16], [12, 12, 11], 2, BODY);
    annulus(&mut g, [CX, CY], [11, 11], [13, 13], 15, 16, GOLD);
    blob(&mut g, [CX, CY, 18], [8, 8, 8], 2, ACCENT);
    blob(&mut g, [CX, CY, 22], [5, 5, 5], 2, GLOW);
    put(&mut g, 25, 24, 24, EYE);
    g
}

/// A fireball: a hot core breaking through the top, licking up to a bright tip.
const fn flame() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 12], [12, 12, 11], 2, BODY);
    blob(&mut g, [CX, CY, 16], [9, 9, 8], 2, EMBER);
    blob(&mut g, [CX + 2, CY, 22], [6, 6, 7], 2, GLOW);
    blob(&mut g, [CX - 3, CY + 1, 27], [3, 3, 4], 2, EYE);
    g
}

/// Faceted crystalline ice shard set in a dark iron base with bright specular crown.
const fn shard() -> Scratch {
    let mut g = blank();
    block(&mut g, [23, 24, 0], [32, 31, 4], STEEL_LO);
    block(&mut g, [24, 25, 4], [31, 30, 6], BODY_LO);
    block(&mut g, [23, 24, 7], [32, 31, 13], BODY);
    block(&mut g, [25, 25, 14], [30, 30, 20], BODY_HI);
    block(&mut g, [26, 26, 21], [29, 29, 27], ACCENT_HI);
    block(&mut g, [27, 27, 28], [28, 28, 31], GLOW);
    put(&mut g, 25, 25, 19, EYE);
    put(&mut g, 27, 26, 28, EYE);
    block(&mut g, [34, 26, 0], [37, 29, 7], BODY);
    block(&mut g, [35, 27, 8], [36, 28, 13], GLOW);
    block(&mut g, [18, 27, 0], [20, 29, 5], BODY_LO);
    block(&mut g, [19, 27, 6], [19, 29, 10], ACCENT);
    g
}

/// Charged tesla sphere with dark iron emitter spires and glowing arc crowns.
const fn spark() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 14], [12, 12, 12], 2, BODY);
    blob(&mut g, [CX, CY, 21], [7, 7, 6], 2, GLOW);
    put(&mut g, 26, 25, 24, EYE);
    block(&mut g, [16, 27, 12], [22, 29, 14], STEEL_LO);
    block(&mut g, [34, 27, 12], [40, 29, 14], STEEL_LO);
    block(&mut g, [27, 16, 12], [29, 22, 14], STEEL_LO);
    block(&mut g, [27, 34, 12], [29, 40, 14], STEEL_LO);
    block(&mut g, [16, 27, 15], [18, 29, 19], GLOW);
    block(&mut g, [38, 27, 15], [40, 29, 19], GLOW);
    block(&mut g, [27, 16, 15], [29, 18, 19], GLOW);
    block(&mut g, [27, 38, 15], [29, 40, 19], GLOW);
    g
}

/// Riveted iron bomb with gold hazard band, collar cap, burning wick & ember spark.
const fn bomb() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 12], [11, 11, 11], 2, BODY);
    annulus(&mut g, [CX, CY], [10, 10], [12, 12], 10, 12, GOLD);
    put(&mut g, 24, 23, 17, EYE);
    block(&mut g, [25, 25, 21], [30, 30, 24], STEEL);
    block(&mut g, [27, 27, 24], [28, 28, 27], BONE);
    blob(&mut g, [CX + 4, CY, 28], [4, 4, 3], 2, EMBER);
    put(&mut g, 29, 27, 29, EYE);
    g
}

/// Gilded jewel-set signet ring: beveled metallic band, flush 4-prong crown, faceted glowing gem.
const fn ring_shape() -> Scratch {
    let mut g = blank();
    let mut z = 0;
    while z < H as i32 {
        let mut x = 0;
        while x < 56 {
            let dx = 2 * x + 1 - CX;
            let dz = 2 * z + 1 - 19;
            let d2 = dx * dx + dz * dz;
            if d2 <= 16 * 16 && d2 >= 10 * 10 {
                let col = if d2 >= 14 * 14 {
                    GOLD
                } else if dz < -6 {
                    BODY_LO
                } else {
                    BODY
                };
                put(&mut g, x, 26, z, col);
                put(&mut g, x, 27, z, col);
                put(&mut g, x, 28, z, col);
                put(&mut g, x, 29, z, col);
            }
            x += 1;
        }
        z += 1;
    }
    // Ornate 4-prong gold bezel sitting flush on top of the ring + glowing faceted gem.
    block(&mut g, [24, 25, 16], [31, 30, 19], GOLD);
    block(&mut g, [25, 25, 19], [30, 30, 22], ACCENT);
    block(&mut g, [26, 26, 21], [29, 29, 24], GLOW);
    put(&mut g, 26, 25, 23, EYE);
    g
}

/// Carved rune obelisk with stepped iron plinth, glowing gold glyph core, and crystal crown.
const fn stone() -> Scratch {
    let mut g = blank();
    block(&mut g, [20, 22, 0], [35, 33, 3], STEEL_LO);
    block(&mut g, [21, 23, 3], [34, 32, 4], GOLD);
    block(&mut g, [23, 24, 5], [32, 31, 18], BODY);
    block(&mut g, [24, 25, 19], [31, 30, 23], BODY_HI);
    block(&mut g, [26, 26, 24], [29, 29, 27], ACCENT_HI);
    block(&mut g, [27, 23, 7], [28, 24, 18], GLOW);
    block(&mut g, [25, 23, 12], [30, 24, 13], GOLD);
    put(&mut g, 27, 23, 15, EYE);
    g
}

/// Luminous arcane energy pod nestled in a dark husk cradle with glowing twin sprouts.
const fn seed() -> Scratch {
    let mut g = blank();
    block(&mut g, [23, 24, 0], [32, 31, 5], TRIM);
    block(&mut g, [24, 25, 4], [31, 30, 6], GOLD);
    blob(&mut g, [CX, CY, 13], [10, 10, 10], 2, BODY);
    blob(&mut g, [CX, CY, 15], [6, 6, 7], 2, ACCENT);
    blob(&mut g, [CX, CY, 22], [5, 5, 5], 2, GLOW);
    put(&mut g, 26, 25, 23, EYE);
    // Twin radiant leaves curving out at crown.
    block(&mut g, [29, 27, 22], [34, 28, 24], BODY_HI);
    block(&mut g, [21, 27, 21], [25, 28, 23], ACCENT_HI);
    g
}

/// High-voltage horseshoe electromagnet: forged body, copper gold coils, chrome tips & electric arc.
const fn magnet() -> Scratch {
    let mut g = blank();
    // Base curve & thick upright arms
    block(&mut g, [19, 25, 3], [36, 30, 8], BODY);
    block(&mut g, [22, 26, 8], [33, 29, 9], STEEL_LO);
    block(&mut g, [19, 25, 8], [24, 30, 19], BODY);
    block(&mut g, [31, 25, 8], [36, 30, 19], BODY);
    // Copper-gold induction coil bands around both arms
    block(&mut g, [18, 25, 11], [24, 30, 13], GOLD);
    block(&mut g, [31, 25, 11], [37, 30, 13], GOLD);
    // Gleaming brushed chrome pole tips with specular glints
    block(&mut g, [19, 25, 19], [24, 30, 23], STEEL);
    block(&mut g, [31, 25, 19], [36, 30, 23], STEEL);
    put(&mut g, 20, 25, 22, EYE);
    put(&mut g, 32, 25, 22, EYE);
    // Crackling glowing energy arc bridging the two poles!
    block(&mut g, [25, 27, 20], [27, 28, 21], GLOW);
    block(&mut g, [28, 27, 21], [30, 28, 22], ACCENT_HI);
    put(&mut g, 27, 27, 21, EYE);
    g
}

/// Faceted ruby-crystal heart bound by a gold filigree band and bright starlight glint.
const fn heart() -> Scratch {
    let mut g = blank();
    blob(&mut g, [50, CY, 19], [9, 7, 9], 2, BODY);
    blob(&mut g, [62, CY, 19], [9, 7, 9], 2, BODY);
    blob(&mut g, [CX, CY, 11], [11, 7, 11], 2, BODY);
    // Gold filigree belt + radiant inner core + twin specular glints.
    block(&mut g, [23, 24, 12], [32, 31, 14], GOLD);
    blob(&mut g, [CX, CY, 15], [5, 5, 5], 2, ACCENT);
    blob(&mut g, [50, 52, 24], [4, 3, 3], 2, GLOW);
    put(&mut g, 24, 24, 24, EYE);
    g
}

/// Heavy brass-and-enamel audit stamp with gilded base bezel, steel collar & glowing jewel handle.
const fn stamp() -> Scratch {
    let mut g = blank();
    block(&mut g, [19, 23, 0], [36, 32, 2], GOLD);
    block(&mut g, [20, 24, 2], [35, 31, 6], BODY);
    block(&mut g, [21, 25, 6], [34, 30, 7], BODY_HI);
    block(&mut g, [25, 25, 7], [30, 30, 9], STEEL);
    block(&mut g, [26, 26, 9], [29, 29, 15], TRIM);
    block(&mut g, [25, 25, 15], [30, 30, 16], GOLD);
    blob(&mut g, [CX, CY, 20], [6, 6, 6], 2, ACCENT);
    blob(&mut g, [CX, CY, 22], [3, 3, 3], 2, GLOW);
    put(&mut g, 26, 25, 22, EYE);
    g
}

/// Minted imperial gold coin standing upright with raised milled rim, recessed field & embossed crest.
const fn coin() -> Scratch {
    let mut g = blank();
    let mut z = 0;
    while z < H as i32 {
        let mut x = 0;
        while x < 56 {
            let dx = 2 * x + 1 - CX;
            let dz = 2 * z + 1 - 23;
            let d2 = dx * dx + dz * dz;
            if d2 <= 18 * 18 {
                if d2 >= 14 * 14 {
                    // Thick raised outer milled gold rim
                    put(&mut g, x, 26, z, GOLD);
                    put(&mut g, x, 27, z, GOLD);
                    put(&mut g, x, 28, z, GOLD);
                    put(&mut g, x, 29, z, GOLD);
                } else {
                    // Recessed inner face with dark groove ring for crisp depth
                    let col = if d2 >= 11 * 11 { BODY_LO } else { BODY };
                    put(&mut g, x, 27, z, col);
                    put(&mut g, x, 28, z, col);
                }
            }
            x += 1;
        }
        z += 1;
    }
    // Embossed central star crest & specular rim glint centered at (x=28, z=11).
    block(&mut g, [27, 26, 8], [28, 29, 14], GOLD);
    block(&mut g, [25, 26, 10], [30, 29, 12], GOLD);
    block(&mut g, [27, 26, 10], [28, 29, 12], GLOW);
    put(&mut g, 23, 26, 18, EYE);
    g
}

/// Layered iridescent cyber-plume with gold quill shaft & glowing luminous tip.
const fn feather() -> Scratch {
    let mut g = blank();
    block(&mut g, [24, 27, 1], [26, 28, 7], GOLD);
    blob(&mut g, [50, CY, 11], [6, 4, 7], 2, BODY);
    blob(&mut g, [54, CY, 18], [7, 4, 8], 2, ACCENT);
    blob(&mut g, [58, CY, 24], [5, 4, 6], 2, BODY_HI);
    blob(&mut g, [60, CY, 28], [3, 3, 3], 2, GLOW);
    // Central gold rachis spine & specular glint.
    block(&mut g, [26, 27, 7], [27, 28, 17], GOLD);
    block(&mut g, [28, 27, 17], [29, 28, 24], GOLD);
    put(&mut g, 29, 26, 27, EYE);
    g
}

/// Octahedral faceted artifact gemstone cradled in a gilded 4-claw crown setting.
const fn gem() -> Scratch {
    let mut g = blank();
    // Gilded claw pedestal base
    block(&mut g, [23, 23, 0], [32, 32, 3], GOLD);
    block(&mut g, [21, 26, 3], [22, 29, 10], GOLD);
    block(&mut g, [33, 26, 3], [34, 29, 10], GOLD);
    // Stepped diamond crystal facets
    blob(&mut g, [CX, CY, 14], [11, 11, 10], 2, BODY);
    blob(&mut g, [CX, CY, 16], [8, 8, 8], 2, ACCENT);
    blob(&mut g, [CX, CY, 23], [6, 6, 6], 2, GLOW);
    put(&mut g, 25, 24, 24, EYE);
    put(&mut g, 26, 24, 25, EYE);
    g
}

/// The trophy: a bowl on a stem, two handles and a star.
const fn cup() -> Scratch {
    let mut g = blank();
    block(&mut g, [22, 22, 0], [33, 33, 2], TRIM);
    block(&mut g, [26, 26, 3], [29, 29, 7], TRIM);
    blob(&mut g, [CX, CY, 16], [13, 13, 10], 4, BODY);
    annulus(&mut g, [CX, CY], [10, 10], [14, 14], 18, 19, BODY_HI);
    block(&mut g, [18, 27, 9], [21, 28, 14], ACCENT);
    block(&mut g, [34, 27, 9], [37, 28, 14], ACCENT);
    blob(&mut g, [CX, CY, 28], [4, 4, 3], 2, GLOW);
    g
}

/// The top trophy: the same bowl crowned with a cut gem instead of a star.
const fn cup_gem() -> Scratch {
    let mut g = cup();
    block(&mut g, [22, 22, 25], [33, 33, 31], EMPTY);
    blob(&mut g, [CX, CY, 26], [7, 7, 5], 4, ACCENT);
    blob(&mut g, [CX, CY, 29], [4, 4, 2], 2, ACCENT_HI);
    g
}

/// Bioluminescent cyber-mushroom with ribbed cream stem, glowing dome spots & luminous gills.
const fn mushroom() -> Scratch {
    let mut g = blank();
    block(&mut g, [24, 25, 0], [31, 30, 2], TRIM);
    block(&mut g, [25, 26, 2], [30, 29, 11], BONE);
    block(&mut g, [23, 24, 11], [32, 31, 13], ACCENT);
    blob(&mut g, [CX, CY, 16], [12, 12, 6], 2, BODY);
    blob(&mut g, [CX, CY, 19], [9, 9, 4], 2, BODY_HI);
    // Glowing bioluminescent cap spots
    block(&mut g, [22, 25, 16], [24, 27, 18], GLOW);
    block(&mut g, [31, 27, 16], [33, 29, 18], GLOW);
    block(&mut g, [27, 23, 19], [29, 25, 21], EYE);
    g
}

/// Faceted alchemical crystal flask: gold base collar, swirling glowing elixir, chrome glass glint & cork.
const fn potion() -> Scratch {
    let mut g = blank();
    // Heavy gold filigree base cup
    block(&mut g, [23, 23, 0], [32, 32, 3], GOLD);
    // Translucent crystal bulb filled with luminous swirling fluid
    blob(&mut g, [CX, CY, 10], [11, 11, 9], 2, BODY);
    blob(&mut g, [CX, CY, 9], [8, 8, 6], 2, ACCENT);
    blob(&mut g, [CX, CY, 11], [5, 5, 4], 2, GLOW);
    // Crisp specular glass reflection pixels on upper-left shoulder
    block(&mut g, [22, 23, 12], [23, 24, 14], EYE);
    put(&mut g, 23, 23, 15, STEEL);
    // Narrow crystal bottle neck + gold collar + warm cork stopper
    block(&mut g, [25, 25, 17], [30, 30, 22], STEEL);
    block(&mut g, [24, 24, 18], [31, 31, 19], GOLD);
    block(&mut g, [25, 25, 22], [30, 30, 25], TRIM);
    block(&mut g, [26, 26, 25], [29, 29, 26], TRIM_HI);
    g
}

/// Ornate gilded parchment scroll: dark mahogany rollers with gold endcaps, inked runes & glowing wax seal!
const fn scroll() -> Scratch {
    let mut g = blank();
    // Chunkier rolled parchment body with warm cream face & shaded lower curl
    block(&mut g, [19, 24, 5], [36, 31, 19], BONE);
    block(&mut g, [19, 24, 4], [36, 31, 6], BODY_LO);
    // Left & right carved mahogany wooden rollers + gleaming gold endcaps
    block(&mut g, [17, 23, 3], [19, 32, 20], TRIM);
    block(&mut g, [36, 23, 3], [38, 32, 20], TRIM);
    block(&mut g, [16, 23, 2], [20, 32, 4], GOLD);
    block(&mut g, [16, 23, 19], [20, 32, 21], GOLD);
    block(&mut g, [35, 23, 2], [39, 32, 4], GOLD);
    block(&mut g, [35, 23, 19], [39, 32, 21], GOLD);
    // Dark inked script glyphs on front & back faces
    block(&mut g, [22, 24, 15], [33, 24, 16], INK);
    block(&mut g, [22, 24, 11], [31, 24, 12], INK);
    block(&mut g, [22, 31, 15], [33, 31, 16], INK);
    block(&mut g, [22, 31, 11], [31, 31, 12], INK);
    // Bold crimson/accent wax ribbon belt wrapping all 4 sides + glowing seal crest
    block(&mut g, [25, 23, 7], [30, 32, 11], ACCENT);
    block(&mut g, [26, 23, 8], [29, 23, 10], GLOW);
    block(&mut g, [26, 32, 8], [29, 32, 10], GLOW);
    put(&mut g, 27, 23, 9, EYE);
    g
}

/// Ornate gilded cyber-key with glowing jewel bow, chrome fluted shaft & stepped wards.
const fn key() -> Scratch {
    let mut g = blank();
    // Heavy gold ring bow at top with glowing core jewel
    block(&mut g, [22, 26, 17], [33, 29, 26], GOLD);
    block(&mut g, [24, 26, 19], [31, 29, 24], EMPTY);
    block(&mut g, [26, 26, 20], [29, 29, 23], ACCENT);
    put(&mut g, 27, 26, 21, GLOW);
    put(&mut g, 23, 26, 25, EYE);
    // Brushed steel shaft + gold collar + dual stepped bit teeth
    block(&mut g, [26, 26, 15], [29, 29, 17], GOLD);
    block(&mut g, [27, 27, 1], [28, 28, 15], STEEL);
    block(&mut g, [29, 27, 2], [34, 28, 4], GOLD);
    block(&mut g, [29, 27, 7], [33, 28, 9], GOLD);
    block(&mut g, [32, 27, 2], [34, 28, 3], ACCENT);
    g
}

/// Armored cyber-greave boot: heavy iron tread sole, gold buckle strap, glowing heel thruster & neon cuff.
const fn boot() -> Scratch {
    let mut g = blank();
    // Heavy treaded dark iron sole + reinforced steel toe cap
    block(&mut g, [21, 25, 0], [35, 30, 3], STEEL_LO);
    block(&mut g, [21, 25, 0], [35, 30, 1], INK);
    block(&mut g, [31, 25, 2], [36, 30, 6], STEEL);
    put(&mut g, 35, 25, 5, EYE);
    // Armored boot shaft & shin plate
    block(&mut g, [21, 25, 3], [31, 30, 18], BODY);
    block(&mut g, [22, 25, 10], [31, 30, 12], GOLD);
    // Glowing heel thruster vent + bright knee cuff trim
    block(&mut g, [20, 26, 4], [21, 29, 7], GLOW);
    block(&mut g, [21, 25, 18], [32, 30, 21], ACCENT);
    block(&mut g, [22, 25, 21], [31, 30, 22], GOLD);
    g
}

/// Ornate golden pocket chronometer: heavy gold bezel, recessed dark-sapphire dial, crisp ivory hands & crown ring.
const fn clock() -> Scratch {
    let mut g = blank();
    // Standing pocket watch centered at (x=28, z=10), radius 8 voxels (z=2..=18).
    let mut z = 0;
    while z < H as i32 {
        let mut x = 0;
        while x < 56 {
            let dx = 2 * x + 1 - CX;
            let dz = 2 * z + 1 - 21;
            let d2 = dx * dx + dz * dz;
            if d2 <= 16 * 16 {
                if d2 >= 12 * 12 {
                    // Thick polished gold outer bezel
                    put(&mut g, x, 26, z, GOLD);
                    put(&mut g, x, 27, z, GOLD);
                    put(&mut g, x, 28, z, GOLD);
                    put(&mut g, x, 29, z, GOLD);
                } else {
                    // Recessed dark obsidian-sapphire dial face for crisp contrast
                    let col = if d2 >= 10 * 10 { INK } else { STEEL_LO };
                    put(&mut g, x, 27, z, col);
                    put(&mut g, x, 28, z, col);
                }
            }
            x += 1;
        }
        z += 1;
    }
    // Winding stem, hollow crown bow & twin accent side bells on top of bezel (z=18..=24).
    block(&mut g, [26, 26, 18], [29, 29, 20], GOLD);
    block(&mut g, [25, 26, 20], [30, 29, 24], GOLD);
    block(&mut g, [26, 26, 21], [29, 29, 22], EMPTY);
    block(&mut g, [20, 26, 16], [22, 29, 19], ACCENT);
    block(&mut g, [33, 26, 16], [35, 29, 19], ACCENT);
    // Crisp ivory & glowing hands sitting squarely inside the dial (center x=28, z=10)!
    block(&mut g, [27, 26, 10], [28, 29, 15], EYE);
    block(&mut g, [28, 26, 10], [32, 29, 11], ACCENT_HI);
    block(&mut g, [27, 26, 10], [28, 29, 11], GLOW);
    g
}

/// Silicon microchip with 8 gleaming gold pins, dark ceramic die & glowing circuit core.
const fn chip() -> Scratch {
    let mut g = blank();
    let mut y = 21;
    while y <= 34 {
        block(&mut g, [16, y, 6], [20, y + 1, 8], GOLD);
        block(&mut g, [35, y, 6], [39, y + 1, 8], GOLD);
        y += 4;
    }
    block(&mut g, [20, 20, 4], [35, 35, 12], STEEL_LO);
    block(&mut g, [21, 21, 12], [34, 34, 15], BODY);
    block(&mut g, [23, 23, 15], [32, 32, 16], GOLD);
    block(&mut g, [24, 24, 16], [31, 31, 17], ACCENT);
    block(&mut g, [26, 26, 17], [29, 29, 19], GLOW);
    put(&mut g, 26, 26, 19, EYE);
    g
}

/// Steaming chunky office coffee mug with gilded rim, espresso crema & glowing steam wisps.
const fn mug() -> Scratch {
    let mut g = blank();
    block(&mut g, [20, 21, 0], [34, 34, 2], STEEL_LO);
    block(&mut g, [20, 21, 2], [34, 34, 16], BODY);
    block(&mut g, [20, 21, 15], [34, 34, 17], GOLD);
    block(&mut g, [22, 23, 16], [32, 32, 17], TRIM);
    block(&mut g, [24, 25, 17], [30, 30, 17], EMBER);
    put(&mut g, 22, 21, 13, EYE);
    // Ceramic side handle
    block(&mut g, [34, 26, 4], [39, 29, 6], ACCENT);
    block(&mut g, [34, 26, 12], [39, 29, 14], ACCENT);
    block(&mut g, [37, 26, 6], [39, 29, 12], ACCENT);
    // Rising luminous steam curls
    block(&mut g, [25, 27, 19], [26, 28, 24], BONE);
    block(&mut g, [29, 27, 20], [30, 28, 26], GLOW);
    g
}

/// Open cyber-laptop with brushed aluminum deck, glowing terminal code screen & status LEDs.
const fn laptop() -> Scratch {
    let mut g = blank();
    block(&mut g, [16, 19, 1], [39, 34, 4], STEEL_LO);
    block(&mut g, [17, 20, 4], [38, 33, 5], STEEL);
    block(&mut g, [19, 21, 5], [36, 29, 6], INK);
    block(&mut g, [21, 22, 6], [34, 27, 6], BODY_LO);
    // Upright armored display lid + glowing code lines
    block(&mut g, [16, 31, 5], [39, 35, 23], BODY);
    block(&mut g, [17, 30, 6], [38, 31, 22], STEEL_LO);
    block(&mut g, [19, 29, 7], [36, 30, 20], ACCENT);
    block(&mut g, [21, 28, 16], [33, 29, 17], GLOW);
    block(&mut g, [21, 28, 12], [30, 29, 13], EYE);
    block(&mut g, [21, 28, 9], [27, 29, 10], GOLD);
    g
}

/// Kite cyber-aegis shield with riveted gold rim, forged steel plates & glowing central crest.
const fn shield() -> Scratch {
    let mut g = blank();
    block(&mut g, [25, 26, 1], [30, 29, 6], GOLD);
    block(&mut g, [22, 26, 6], [33, 29, 11], BODY);
    block(&mut g, [19, 26, 11], [36, 29, 22], BODY);
    // Gilded outer frame & riveted top brow
    block(&mut g, [19, 25, 21], [36, 30, 24], GOLD);
    block(&mut g, [19, 25, 11], [20, 30, 21], GOLD);
    block(&mut g, [35, 25, 11], [36, 30, 21], GOLD);
    // Glowing vertical cross crest + specular centerpiece
    block(&mut g, [26, 25, 8], [29, 26, 20], GLOW);
    block(&mut g, [23, 25, 14], [32, 26, 16], ACCENT_HI);
    put(&mut g, 27, 25, 15, EYE);
    g
}

/// High-voltage lithium cell with brushed chrome rings, glowing charge core & twin gold terminals.
const fn battery() -> Scratch {
    let mut g = blank();
    block(&mut g, [21, 21, 0], [34, 34, 3], STEEL_LO);
    block(&mut g, [21, 21, 3], [34, 34, 5], GOLD);
    block(&mut g, [22, 22, 5], [33, 33, 18], BODY);
    block(&mut g, [21, 21, 9], [34, 34, 13], ACCENT);
    block(&mut g, [26, 21, 6], [29, 22, 17], GLOW);
    put(&mut g, 27, 21, 14, EYE);
    block(&mut g, [21, 21, 18], [34, 34, 21], STEEL);
    block(&mut g, [24, 24, 21], [31, 31, 25], GOLD);
    put(&mut g, 25, 24, 24, EYE);
    g
}

/// Curved neon cyber-headset with chrome earcup rings, glowing LED grilles & gold mic boom.
const fn headset() -> Scratch {
    let mut g = blank();
    block(&mut g, [17, 24, 5], [22, 31, 15], BODY);
    block(&mut g, [33, 24, 5], [38, 31, 15], BODY);
    block(&mut g, [16, 25, 6], [17, 30, 14], GOLD);
    block(&mut g, [38, 25, 6], [39, 30, 14], GOLD);
    block(&mut g, [15, 26, 8], [16, 29, 12], GLOW);
    block(&mut g, [39, 26, 8], [40, 29, 12], GLOW);
    block(&mut g, [19, 26, 15], [22, 29, 22], STEEL_LO);
    block(&mut g, [33, 26, 15], [36, 29, 22], STEEL_LO);
    block(&mut g, [21, 25, 21], [34, 30, 25], BODY_HI);
    block(&mut g, [24, 25, 24], [31, 30, 25], ACCENT);
    block(&mut g, [18, 19, 6], [25, 24, 8], GOLD);
    put(&mut g, 25, 19, 7, GLOW);
    g
}

voxel_model!(SWORD, sword(), 256, slots(UNKNOWN));
voxel_model!(MUSHROOM, mushroom(), 256, slots(UNKNOWN));
voxel_model!(POTION, potion(), 256, slots(UNKNOWN));
voxel_model!(SCROLL, scroll(), 256, slots(UNKNOWN));
voxel_model!(KEY, key(), 256, slots(UNKNOWN));
voxel_model!(BOOT, boot(), 256, slots(UNKNOWN));
voxel_model!(CLOCK, clock(), 256, slots(UNKNOWN));
voxel_model!(CHIP, chip(), 256, slots(UNKNOWN));
voxel_model!(MUG, mug(), 256, slots(UNKNOWN));
voxel_model!(LAPTOP, laptop(), 256, slots(UNKNOWN));
voxel_model!(SHIELD, shield(), 256, slots(UNKNOWN));
voxel_model!(BATTERY, battery(), 256, slots(UNKNOWN));
voxel_model!(HEADSET, headset(), 256, slots(UNKNOWN));
voxel_model!(HAMMER, hammer(), 256, slots(UNKNOWN));
voxel_model!(SPEAR, spear(), 256, slots(UNKNOWN));
voxel_model!(GUN, gun(), 256, slots(UNKNOWN));
voxel_model!(BOW, bow(), 256, slots(UNKNOWN));
voxel_model!(STAFF, staff(), 256, slots(UNKNOWN));
voxel_model!(ORB, orb(), 256, slots(UNKNOWN));
voxel_model!(FLAME, flame(), 256, slots(UNKNOWN));
voxel_model!(SHARD, shard(), 256, slots(UNKNOWN));
voxel_model!(SPARK, spark(), 256, slots(UNKNOWN));
voxel_model!(BOMB, bomb(), 256, slots(UNKNOWN));
voxel_model!(RING, ring_shape(), 256, slots(UNKNOWN));
voxel_model!(STONE, stone(), 256, slots(UNKNOWN));
voxel_model!(SEED, seed(), 256, slots(UNKNOWN));
voxel_model!(MAGNET, magnet(), 256, slots(UNKNOWN));
voxel_model!(HEART, heart(), 256, slots(UNKNOWN));
voxel_model!(STAMP, stamp(), 256, slots(UNKNOWN));
voxel_model!(COIN, coin(), 256, slots(UNKNOWN));
voxel_model!(FEATHER, feather(), 256, slots(UNKNOWN));
voxel_model!(GEM, gem(), 256, slots(UNKNOWN));
voxel_model!(CUP, cup(), 256, slots(UNKNOWN));
voxel_model!(CUP_GEM, cup_gem(), 256, slots(UNKNOWN));

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds() -> impl Iterator<Item = EntryKind> {
        CharacterId::ALL
            .into_iter()
            .map(EntryKind::Hero)
            .chain(EnemyId::ALL.into_iter().map(EntryKind::Enemy))
            .chain(ItemId::ALL.into_iter().map(EntryKind::Item))
            .chain(WeaponId::ALL.into_iter().map(EntryKind::Weapon))
            .chain(MiddlewareId::ALL.into_iter().map(EntryKind::Middleware))
            .chain(ActiveArtifactId::ALL.into_iter().map(EntryKind::Active))
            .chain(HotfixMacroId::ALL.into_iter().map(EntryKind::Macro))
            .chain(TransformTag::ALL.into_iter().map(EntryKind::Transform))
            .chain(
                [
                    crate::sim::BossRole::DebtCollector,
                    crate::sim::BossRole::NasdaqBehemoth,
                    crate::sim::BossRole::Undefined404,
                    crate::sim::BossRole::LegacyMonolith,
                ]
                .into_iter()
                .map(EntryKind::SpecialBoss),
            )
            .chain((0..4).map(EntryKind::Trophy))
    }

    /// Every entry resolves to a model whose tint table fits its palette.
    #[test]
    fn every_entry_has_a_model_with_a_fitting_palette() {
        for kind in kinds() {
            let prop = entry_prop(kind);
            if let Some(palette) = prop.palette {
                assert_eq!(
                    palette.len(),
                    prop.model.stack.palette().len(),
                    "{kind:?} tint table"
                );
            }
            let [w, d, h] = prop.model.stack.extent();
            let max_h = match kind {
                EntryKind::Enemy(id) if id.def().boss => 64,
                EntryKind::SpecialBoss(_) => 64,
                _ => 32,
            };
            assert!(
                w <= 64 && d <= 64 && h <= max_h,
                "{kind:?} extent {w}x{d}x{h} (max_h={max_h})"
            );
            assert!(h > 0, "{kind:?} has no voxels");
        }
    }

    /// A trophy is painted in its own metal, not in the baked grey.
    #[test]
    fn a_trophy_wears_its_own_metal() {
        let gold = entry_prop(EntryKind::Trophy(2));
        assert_eq!(gold.palette.expect("tinted")[0], [246, 200, 88, 255]);
        let bronze = entry_prop(EntryKind::Trophy(0));
        assert_eq!(bronze.palette.expect("tinted")[0], [196, 122, 62, 255]);
        let gem = entry_prop(EntryKind::Trophy(3));
        assert_eq!(gem.palette.expect("tinted")[0], [120, 220, 200, 255]);
        assert!(
            core::ptr::eq(gem.model, &*CUP_GEM),
            "the top tier is the gem cup"
        );
    }

    /// A weapon is painted in its own look.
    #[test]
    fn a_weapon_wears_its_own_look() {
        let look = WeaponId::ALL[0].def().look.palette();
        let prop = entry_prop(EntryKind::Weapon(WeaponId::ALL[0]));
        let palette = prop.palette.expect("tinted");
        assert_eq!(
            palette[0],
            [look.primary[0], look.primary[1], look.primary[2], 255]
        );
    }

    /// The silhouettes an entry and its unknown form share are the same model,
    /// so a locked entry never leaks a different shape.
    #[test]
    fn the_unknown_form_keeps_the_shape() {
        for kind in kinds() {
            let known = entry_prop(kind);
            let unknown = unknown_prop(kind);
            assert!(core::ptr::eq(known.model, unknown.model), "{kind:?}");
            assert_ne!(known.palette, unknown.palette, "{kind:?} keeps its colours");
        }
    }

    /// The look picks the silhouette: the four elemental orbs are four
    /// different models, not one staff.
    #[test]
    fn weapon_looks_pick_their_silhouette() {
        for id in WeaponId::ALL {
            let def = id.def();
            let shape = weapon_shape(def);
            let expected = match def.look {
                WeaponLook::SwiftClub
                | WeaponLook::StoneClub
                | WeaponLook::HeavyClub
                | WeaponLook::FastClub
                | WeaponLook::BurstClub => Shape::Hammer,
                WeaponLook::SweepBlade
                | WeaponLook::ComboBlade
                | WeaponLook::GreatBlade
                | WeaponLook::FireBlade
                | WeaponLook::IceBlade
                | WeaponLook::ShockBlade => Shape::Sword,
                WeaponLook::ThrustSpear => Shape::Spear,
                WeaponLook::ShortBow
                | WeaponLook::LongBow
                | WeaponLook::FireBow
                | WeaponLook::IceBow
                | WeaponLook::ShockBow
                | WeaponLook::MultiBow => Shape::Bow,
                WeaponLook::Pistol => Shape::Gun,
                WeaponLook::FireOrb => Shape::Flame,
                WeaponLook::IceOrb => Shape::Shard,
                WeaponLook::ShockOrb => Shape::Spark,
                WeaponLook::LightOrb => Shape::Orb,
                WeaponLook::BurstShell => Shape::Bomb,
            };
            assert_eq!(shape, expected, "{id:?}");
        }
        let orbs = [
            WeaponId::LightOrb,
            WeaponId::Fireball,
            WeaponId::IceShard,
            WeaponId::SparkOrb,
        ];
        let shapes: std::collections::HashSet<Shape> =
            orbs.iter().map(|id| weapon_shape(id.def())).collect();
        assert_eq!(shapes.len(), orbs.len(), "one silhouette per element");
    }

    /// Items name their own shape; the catalogue must not fall back to one gem.
    #[test]
    fn item_names_pick_more_than_the_fallback() {
        let shapes: std::collections::HashSet<Shape> =
            ItemId::ALL.iter().map(|id| item_shape(id.def())).collect();
        assert!(shapes.len() >= 6, "only {} item shapes", shapes.len());
        assert!(shapes.contains(&Shape::Ring));
        assert!(shapes.contains(&Shape::Stone));
        assert!(shapes.contains(&Shape::Seed));
        assert!(shapes.contains(&Shape::Stamp));
    }
}
