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
use mirui_sprite_stack::{
    Geometry, LayerEntrance, Pose, PreparedSpriteStack, SampledStyle, SampledVisual, SparseLevel,
    StackVisual,
};

use super::palette::{
    ACCENT, ACCENT_HI, BODY, BODY_HI, BODY_LO, BONE, EMBER, GLOW, GOLD, SLOTS, TRIM, dark_bank,
    light_bank, outline_color, slots,
};
use super::sculpt::{
    CX, CY, Cells, EMPTY, H, Scratch, blank, blob, block, footprint_radius, pack, put,
    ring as annulus, roof, voxel_model, window,
};
use super::{ModelKind, VoxelModel, model};
use crate::data::{
    ActiveArtifactId, CharacterId, EnemyId, HotfixMacroId, ItemDef, ItemId, MiddlewareId, Palette,
    Stat, TransformTag, WeaponId, WeaponLook,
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

/// One model with the palette and outline it is drawn in. The sampled
/// renderer takes its colours from the visual's own palette, so a prop is
/// recoloured by handing it a table; an actor keeps the one it was baked with.
#[derive(Clone, Copy)]
pub struct Prop {
    pub model: &'static VoxelModel,
    pub palette: Option<&'static [[u8; 4]]>,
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
            E::Confuse | E::AcceptAll | E::CardCheck => return Shape::Scroll,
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
/// Rarity tiers 1..=4, the colours the card pips use.
const TIER_TINT: [Palette; 4] = [
    Palette::new([168, 160, 150], [96, 92, 88], [220, 214, 204]),
    Palette::new([122, 162, 247], [64, 88, 150], [190, 214, 255]),
    Palette::new([192, 132, 240], [110, 70, 150], [230, 190, 255]),
    Palette::new([240, 140, 70], [150, 80, 36], [255, 200, 140]),
];

/// One entry's colours: the model, its palette table and its outline.
struct Entry {
    model: &'static VoxelModel,
    palette: [[u8; 4]; SLOTS],
    outline: u32,
}

impl Entry {
    fn new(model: &'static VoxelModel, tint: Palette) -> Self {
        let palette = slots(tint);
        Self {
            model,
            palette,
            outline: outline_color(palette),
        }
    }

    fn prop(&'static self) -> Prop {
        Prop {
            model: self.model,
            palette: Some(&self.palette),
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
            let tier = usize::from(def.rarity.clamp(1, 4)) - 1;
            entries.push(Entry::new(shape_model(item_shape(def)), TIER_TINT[tier]));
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
        entries.push(Entry::new(&GEM, UNKNOWN));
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
        outline: entry.outline,
    }
}

fn actor_prop(kind: ModelKind) -> Prop {
    let model = model(kind);
    Prop {
        model,
        palette: None,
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
        palettes: [prop.model.light, prop.model.dark],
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
// Every shape is painted in cells around the grid centre, standing on layer 0.

const fn sword() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 5], [3, 3, 3], 2, GOLD);
    block(&mut g, [27, 27, 5], [28, 28, 10], TRIM);
    block(&mut g, [22, 27, 11], [33, 28, 12], ACCENT);
    block(&mut g, [26, 27, 13], [29, 28, 22], BODY);
    block(&mut g, [26, 27, 13], [26, 28, 22], BODY_HI);
    block(&mut g, [27, 27, 23], [28, 28, 25], BODY_HI);
    g
}

const fn hammer() -> Scratch {
    let mut g = blank();
    block(&mut g, [27, 27, 0], [28, 28, 14], TRIM);
    block(&mut g, [20, 25, 15], [35, 30, 21], BODY);
    block(&mut g, [20, 25, 21], [35, 30, 21], BODY_HI);
    block(&mut g, [20, 25, 17], [35, 30, 17], ACCENT);
    block(&mut g, [19, 25, 16], [19, 30, 20], BODY_LO);
    block(&mut g, [36, 25, 16], [36, 30, 20], BODY_LO);
    g
}

const fn spear() -> Scratch {
    let mut g = blank();
    block(&mut g, [27, 27, 0], [28, 28, 17], TRIM);
    block(&mut g, [24, 27, 18], [31, 28, 19], ACCENT);
    block(&mut g, [26, 27, 18], [29, 28, 22], BODY);
    block(&mut g, [27, 27, 23], [28, 28, 25], BODY_HI);
    g
}

const fn gun() -> Scratch {
    let mut g = blank();
    block(&mut g, [18, 26, 8], [35, 29, 11], BODY);
    block(&mut g, [18, 26, 11], [35, 29, 11], BODY_HI);
    block(&mut g, [20, 27, 2], [23, 28, 7], TRIM);
    block(&mut g, [25, 27, 5], [26, 28, 7], ACCENT);
    block(&mut g, [22, 27, 12], [24, 28, 13], ACCENT);
    g
}

/// A bow: the right half of a hoop in the x-z plane, strung with bone.
const fn bow() -> Scratch {
    let mut g = blank();
    let mut z = 0;
    while z < H as i32 {
        let mut x = 0;
        while x < 56 {
            let dx = 2 * x + 1 - CX;
            let dz = 2 * z + 1 - 20;
            let d2 = dx * dx + dz * dz;
            if dx >= -2 && d2 <= 19 * 19 && d2 >= 15 * 15 {
                put(&mut g, x, 27, z, BODY);
                put(&mut g, x, 28, z, BODY);
            }
            x += 1;
        }
        z += 1;
    }
    block(&mut g, [28, 27, 2], [28, 28, 18], BONE);
    block(&mut g, [36, 26, 9], [37, 29, 11], ACCENT);
    g
}

/// A staff: a shaft, a collar and the orb it carries. The stage is 32 layers
/// tall, so the orb sits right on the collar.
const fn staff() -> Scratch {
    let mut g = blank();
    block(&mut g, [26, 26, 0], [28, 28, 13], TRIM);
    block(&mut g, [24, 24, 14], [31, 31, 15], ACCENT);
    blob(&mut g, [CX, CY, 23], [8, 8, 7], 2, GLOW);
    g
}

/// A light orb: a sphere on a stand, its glow showing through the crown.
const fn orb() -> Scratch {
    let mut g = blank();
    annulus(&mut g, [CX, CY], [6, 6], [10, 10], 1, 2, TRIM);
    blob(&mut g, [CX, CY, 17], [11, 11, 11], 2, BODY);
    blob(&mut g, [CX, CY, 23], [7, 7, 7], 2, GLOW);
    g
}

/// A fireball: a hot core breaking through the top, licking up to a tip.
const fn flame() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 12], [12, 12, 11], 2, BODY);
    blob(&mut g, [CX, CY, 18], [8, 8, 7], 2, EMBER);
    blob(&mut g, [CX + 2, CY, 24], [5, 5, 6], 2, GLOW);
    blob(&mut g, [CX - 3, CY + 1, 28], [3, 3, 3], 2, GLOW);
    g
}

/// An ice shard: a stepped crystal with two splinters at its foot.
const fn shard() -> Scratch {
    let mut g = blank();
    block(&mut g, [24, 25, 0], [31, 30, 5], BODY_LO);
    block(&mut g, [23, 24, 6], [32, 31, 12], BODY);
    block(&mut g, [25, 25, 13], [30, 30, 20], BODY_HI);
    block(&mut g, [26, 26, 21], [29, 29, 27], ACCENT_HI);
    block(&mut g, [27, 27, 28], [28, 28, 31], GLOW);
    block(&mut g, [34, 26, 0], [37, 29, 7], BODY);
    block(&mut g, [35, 27, 8], [36, 28, 12], BODY_HI);
    block(&mut g, [18, 27, 0], [20, 29, 5], BODY_LO);
    block(&mut g, [19, 27, 6], [19, 29, 9], BODY);
    g
}

/// A spark orb: a charged ball, its glow at the crown, and four short spikes
/// dark against it, each tipped upward.
const fn spark() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 14], [12, 12, 12], 2, BODY);
    blob(&mut g, [CX, CY, 22], [7, 7, 6], 2, GLOW);
    block(&mut g, [17, 27, 12], [22, 29, 14], TRIM);
    block(&mut g, [34, 27, 12], [39, 29, 14], TRIM);
    block(&mut g, [27, 17, 12], [29, 22, 14], TRIM);
    block(&mut g, [27, 34, 12], [29, 39, 14], TRIM);
    block(&mut g, [17, 27, 15], [19, 29, 19], GLOW);
    block(&mut g, [37, 27, 15], [39, 29, 19], GLOW);
    block(&mut g, [27, 17, 15], [29, 19, 19], GLOW);
    block(&mut g, [27, 37, 15], [29, 39, 19], GLOW);
    g
}

/// A bomb: a banded ball, a cap, a fuse and its spark.
const fn bomb() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 12], [11, 11, 11], 2, BODY);
    annulus(&mut g, [CX, CY], [0, 0], [12, 12], 10, 11, ACCENT);
    block(&mut g, [26, 26, 22], [29, 29, 24], TRIM);
    block(&mut g, [27, 27, 25], [28, 28, 27], BONE);
    blob(&mut g, [CX + 4, CY, 28], [4, 4, 3], 2, GLOW);
    g
}

/// A ring standing upright, with a stone set on top.
const fn ring_shape() -> Scratch {
    let mut g = blank();
    let mut z = 0;
    while z < H as i32 {
        let mut x = 0;
        while x < 56 {
            let dx = 2 * x + 1 - CX;
            let dz = 2 * z + 1 - 14;
            let d2 = dx * dx + dz * dz;
            if d2 <= 15 * 15 && d2 >= 9 * 9 {
                put(&mut g, x, 27, z, BODY);
                put(&mut g, x, 28, z, BODY);
            }
            x += 1;
        }
        z += 1;
    }
    blob(&mut g, [CX, CY, 17], [4, 4, 4], 2, ACCENT);
    g
}

/// Carved rune obelisk with stepped base, glowing gold glyph core, and faceted crown.
const fn stone() -> Scratch {
    let mut g = blank();
    block(&mut g, [21, 23, 0], [34, 32, 3], TRIM);
    block(&mut g, [23, 24, 4], [32, 31, 18], BODY);
    block(&mut g, [24, 25, 19], [31, 30, 23], BODY_HI);
    block(&mut g, [26, 26, 24], [29, 29, 26], ACCENT_HI);
    block(&mut g, [27, 23, 7], [28, 24, 17], GLOW);
    block(&mut g, [25, 23, 12], [30, 24, 13], GOLD);
    g
}

const fn seed() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 13], [9, 9, 11], 2, BODY);
    blob(&mut g, [CX, CY, 24], [5, 5, 6], 2, BODY_HI);
    block(&mut g, [29, 27, 22], [32, 28, 24], ACCENT);
    g
}

const fn magnet() -> Scratch {
    let mut g = blank();
    block(&mut g, [20, 26, 8], [23, 29, 20], BODY);
    block(&mut g, [32, 26, 8], [35, 29, 20], BODY);
    block(&mut g, [20, 26, 4], [35, 29, 7], BODY);
    block(&mut g, [20, 26, 20], [23, 29, 22], ACCENT);
    block(&mut g, [32, 26, 20], [35, 29, 22], ACCENT);
    g
}

const fn heart() -> Scratch {
    let mut g = blank();
    blob(&mut g, [50, CY, 19], [9, 7, 9], 2, BODY);
    blob(&mut g, [62, CY, 19], [9, 7, 9], 2, BODY);
    blob(&mut g, [CX, CY, 11], [11, 7, 11], 2, BODY);
    blob(&mut g, [50, 53, 26], [4, 3, 3], 2, BODY_HI);
    g
}

const fn stamp() -> Scratch {
    let mut g = blank();
    block(&mut g, [20, 24, 0], [35, 31, 5], BODY);
    block(&mut g, [20, 24, 5], [35, 31, 5], BODY_HI);
    block(&mut g, [27, 27, 6], [28, 28, 14], TRIM);
    blob(&mut g, [CX, CY, 19], [6, 6, 6], 2, ACCENT);
    g
}

/// A coin standing on edge, rimmed in the accent colour.
const fn coin() -> Scratch {
    let mut g = blank();
    let mut z = 0;
    while z < H as i32 {
        let mut x = 0;
        while x < 56 {
            let dx = 2 * x + 1 - CX;
            let dz = 2 * z + 1 - 18;
            let d2 = dx * dx + dz * dz;
            if d2 <= 17 * 17 {
                let col = if d2 > 13 * 13 { ACCENT } else { BODY };
                put(&mut g, x, 26, z, col);
                put(&mut g, x, 27, z, col);
                put(&mut g, x, 28, z, col);
                put(&mut g, x, 29, z, col);
            }
            x += 1;
        }
        z += 1;
    }
    g
}

const fn feather() -> Scratch {
    let mut g = blank();
    blob(&mut g, [50, CY, 12], [5, 4, 7], 2, BODY);
    blob(&mut g, [54, CY, 19], [6, 4, 8], 2, BODY);
    blob(&mut g, [58, CY, 25], [5, 4, 6], 2, BODY_HI);
    block(&mut g, [26, 27, 2], [27, 28, 6], TRIM);
    g
}

const fn gem() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 13], [10, 10, 11], 2, BODY);
    blob(&mut g, [CX, CY, 23], [6, 6, 7], 2, BODY_HI);
    blob(&mut g, [CX, CY, 13], [5, 5, 5], 2, ACCENT);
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

const fn mushroom() -> Scratch {
    let mut g = blank();
    block(&mut g, [26, 27, 0], [29, 28, 8], BONE);
    blob(&mut g, [CX, CY, 12], [9, 9, 5], 2, ACCENT);
    blob(&mut g, [CX, CY, 14], [7, 7, 3], 2, BODY_HI);
    put(&mut g, 24, 26, 13, BODY);
    put(&mut g, 31, 28, 12, BODY);
    g
}

const fn potion() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 6], [6, 6, 6], 2, GLOW);
    block(&mut g, [26, 27, 12], [29, 28, 16], BONE);
    block(&mut g, [25, 26, 17], [30, 29, 18], TRIM);
    blob(&mut g, [CX, CY, 5], [4, 4, 4], 2, ACCENT);
    g
}

const fn scroll() -> Scratch {
    let mut g = blank();
    block(&mut g, [20, 26, 4], [35, 29, 14], BONE);
    block(&mut g, [18, 25, 3], [20, 30, 15], TRIM);
    block(&mut g, [35, 25, 3], [37, 30, 15], TRIM);
    block(&mut g, [23, 26, 8], [32, 26, 8], BODY_LO);
    block(&mut g, [23, 26, 11], [30, 26, 11], BODY_LO);
    g
}

const fn key() -> Scratch {
    let mut g = blank();
    annulus(&mut g, [CX, 20], [4, 4], [7, 7], 27, 28, GOLD);
    block(&mut g, [27, 27, 0], [28, 28, 14], GOLD);
    block(&mut g, [29, 27, 2], [32, 28, 3], GOLD);
    block(&mut g, [29, 27, 6], [31, 28, 7], GOLD);
    g
}

const fn boot() -> Scratch {
    let mut g = blank();
    block(&mut g, [24, 26, 0], [33, 29, 3], BODY_LO);
    block(&mut g, [24, 26, 4], [29, 29, 14], BODY);
    block(&mut g, [24, 26, 14], [29, 29, 15], ACCENT);
    block(&mut g, [30, 26, 0], [33, 29, 2], TRIM);
    g
}

const fn clock() -> Scratch {
    let mut g = blank();
    annulus(&mut g, [CX, CY], [7, 7], [10, 10], 4, 10, GOLD);
    blob(&mut g, [CX, CY, 7], [6, 6, 2], 2, BONE);
    block(&mut g, [27, 27, 7], [28, 28, 12], BODY_LO);
    block(&mut g, [28, 27, 7], [32, 28, 8], BODY_LO);
    g
}

/// Silicon microchip with 8 gleaming gold pins and a glowing circuit core.
const fn chip() -> Scratch {
    let mut g = blank();
    // Gold pins along left and right edges
    let mut y = 22;
    while y <= 34 {
        block(&mut g, [17, y, 6], [20, y + 1, 7], GOLD);
        block(&mut g, [35, y, 6], [38, y + 1, 7], GOLD);
        y += 4;
    }
    // Dark silicon chassis
    block(&mut g, [21, 21, 4], [34, 34, 12], BODY_LO);
    block(&mut g, [22, 22, 12], [33, 33, 14], BODY);
    // Glowing circuit trace + gold core die on top
    block(&mut g, [25, 25, 14], [30, 30, 16], ACCENT);
    block(&mut g, [27, 27, 16], [28, 28, 17], GLOW);
    g
}

/// Steaming chunky office coffee mug with side handle and golden crema.
const fn mug() -> Scratch {
    let mut g = blank();
    block(&mut g, [21, 22, 0], [33, 33, 16], BODY);
    block(&mut g, [22, 23, 15], [32, 32, 17], BODY_HI);
    block(&mut g, [23, 24, 16], [31, 31, 16], TRIM);
    // Mug handle on the right
    block(&mut g, [34, 26, 4], [38, 29, 5], ACCENT);
    block(&mut g, [34, 26, 12], [38, 29, 13], ACCENT);
    block(&mut g, [37, 26, 5], [38, 29, 12], ACCENT);
    // Rising steam wisps
    block(&mut g, [25, 27, 19], [26, 28, 23], BONE);
    block(&mut g, [29, 27, 20], [30, 28, 25], GLOW);
    g
}

/// Open cyber-laptop with glowing display panel and tilted keyboard deck.
const fn laptop() -> Scratch {
    let mut g = blank();
    // Base keyboard deck
    block(&mut g, [17, 20, 2], [38, 33, 4], TRIM);
    block(&mut g, [19, 21, 5], [36, 29, 5], BODY_LO);
    // Upright glowing screen lid at the rear
    block(&mut g, [17, 31, 5], [38, 34, 22], BODY);
    block(&mut g, [19, 30, 7], [36, 31, 20], ACCENT);
    block(&mut g, [21, 29, 15], [32, 30, 16], GLOW);
    block(&mut g, [21, 29, 11], [29, 30, 12], BONE);
    g
}

/// Kite cyber-aegis shield with gold rim and glowing central crest.
const fn shield() -> Scratch {
    let mut g = blank();
    block(&mut g, [26, 26, 2], [29, 29, 6], GOLD);
    block(&mut g, [23, 26, 6], [32, 29, 11], BODY);
    block(&mut g, [20, 26, 11], [35, 29, 22], BODY);
    block(&mut g, [20, 25, 21], [35, 30, 23], GOLD);
    block(&mut g, [26, 25, 9], [29, 26, 19], GLOW);
    block(&mut g, [23, 25, 14], [32, 26, 16], ACCENT_HI);
    g
}

/// Upright high-voltage lithium battery cell with twin gold caps and charge core.
const fn battery() -> Scratch {
    let mut g = blank();
    block(&mut g, [22, 22, 0], [33, 33, 3], TRIM);
    block(&mut g, [22, 22, 4], [33, 33, 18], BODY);
    block(&mut g, [21, 21, 9], [34, 34, 12], ACCENT);
    block(&mut g, [26, 21, 6], [29, 22, 16], GLOW);
    block(&mut g, [22, 22, 19], [33, 33, 21], BODY_HI);
    block(&mut g, [25, 25, 22], [30, 30, 25], GOLD);
    g
}

/// Curved neon cyber-headset with twin earcups and angled mic boom.
const fn headset() -> Scratch {
    let mut g = blank();
    // Twin thick earcups on left and right
    block(&mut g, [17, 24, 5], [22, 31, 14], BODY);
    block(&mut g, [33, 24, 5], [38, 31, 14], BODY);
    block(&mut g, [16, 26, 7], [17, 29, 12], GLOW);
    block(&mut g, [38, 26, 7], [39, 29, 12], GLOW);
    // Over-the-head arch band
    block(&mut g, [19, 26, 15], [22, 29, 21], TRIM);
    block(&mut g, [33, 26, 15], [36, 29, 21], TRIM);
    block(&mut g, [21, 26, 21], [34, 29, 24], BODY_HI);
    // Front mic boom
    block(&mut g, [18, 20, 6], [25, 24, 7], ACCENT);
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
            assert!(w <= 64 && d <= 64 && h <= 32, "{kind:?} extent {w}x{d}x{h}");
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
            core::ptr::eq(gem.model, &CUP_GEM),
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
