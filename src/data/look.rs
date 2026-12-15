//! Appearance descriptors. The data layer names variants and palettes; the
//! presentation layer turns each variant into a voxel model. No geometry here.

/// Three RGB slots used to tint a voxel model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub primary: [u8; 3],
    pub secondary: [u8; 3],
    pub accent: [u8; 3],
}

impl Palette {
    pub const fn new(primary: [u8; 3], secondary: [u8; 3], accent: [u8; 3]) -> Self {
        Palette {
            primary,
            secondary,
            accent,
        }
    }
}

/// Headwear silhouette for a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hat {
    None,
    Cap,
    Helm,
    Hood,
    Crown,
    Wizard,
}

/// Small carried ornament for a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Accessory {
    None,
    Scarf,
    Pack,
    Charm,
    Visor,
}

/// Character body archetype; drives the voxel build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CharacterLook {
    Squire,
    Brute,
    Mage,
    Ranger,
    Bulwark,
    Shadow,
    Warden,
    Medic,
    Tinker,
    Stalker,
}

impl CharacterLook {
    pub const fn palette(self) -> Palette {
        match self {
            CharacterLook::Squire => Palette::new([214, 178, 110], [122, 90, 52], [240, 224, 170]),
            CharacterLook::Brute => Palette::new([178, 84, 62], [96, 44, 34], [230, 150, 90]),
            CharacterLook::Mage => Palette::new([110, 96, 190], [58, 48, 110], [190, 170, 250]),
            CharacterLook::Ranger => Palette::new([96, 150, 92], [50, 84, 52], [190, 220, 150]),
            CharacterLook::Bulwark => Palette::new([120, 128, 140], [66, 72, 82], [190, 200, 214]),
            CharacterLook::Shadow => Palette::new([70, 70, 92], [36, 36, 52], [150, 120, 200]),
            CharacterLook::Warden => Palette::new([90, 130, 160], [46, 70, 92], [180, 214, 236]),
            CharacterLook::Medic => Palette::new([226, 226, 226], [160, 90, 90], [240, 120, 110]),
            CharacterLook::Tinker => Palette::new([196, 150, 70], [104, 80, 40], [120, 200, 220]),
            CharacterLook::Stalker => Palette::new([140, 120, 80], [76, 64, 42], [210, 190, 120]),
        }
    }

    pub const fn hat(self) -> Hat {
        match self {
            CharacterLook::Squire => Hat::Cap,
            CharacterLook::Brute => Hat::Helm,
            CharacterLook::Mage => Hat::Wizard,
            CharacterLook::Ranger => Hat::Hood,
            CharacterLook::Bulwark => Hat::Helm,
            CharacterLook::Shadow => Hat::Hood,
            CharacterLook::Warden => Hat::Helm,
            CharacterLook::Medic => Hat::Cap,
            CharacterLook::Tinker => Hat::Cap,
            CharacterLook::Stalker => Hat::Hood,
        }
    }

    pub const fn accessory(self) -> Accessory {
        match self {
            CharacterLook::Squire => Accessory::Scarf,
            CharacterLook::Brute => Accessory::None,
            CharacterLook::Mage => Accessory::Charm,
            CharacterLook::Ranger => Accessory::Pack,
            CharacterLook::Bulwark => Accessory::None,
            CharacterLook::Shadow => Accessory::Scarf,
            CharacterLook::Warden => Accessory::Charm,
            CharacterLook::Medic => Accessory::Pack,
            CharacterLook::Tinker => Accessory::Visor,
            CharacterLook::Stalker => Accessory::Pack,
        }
    }
}

/// Weapon visual archetype.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeaponLook {
    SwiftClub,
    StoneClub,
    HeavyClub,
    FastClub,
    SweepBlade,
    ThrustSpear,
    ComboBlade,
    GreatBlade,
    FireBlade,
    IceBlade,
    ShockBlade,
    BurstClub,
    ShortBow,
    LongBow,
    FireBow,
    IceBow,
    ShockBow,
    MultiBow,
    Pistol,
    FireOrb,
    IceOrb,
    ShockOrb,
    LightOrb,
    BurstShell,
}

impl WeaponLook {
    pub fn palette(self) -> Palette {
        match self {
            WeaponLook::SwiftClub => Palette::new([160, 120, 70], [96, 70, 40], [200, 170, 120]),
            WeaponLook::StoneClub => Palette::new([130, 130, 134], [80, 80, 84], [180, 180, 186]),
            WeaponLook::HeavyClub => Palette::new([110, 90, 70], [60, 48, 36], [160, 140, 110]),
            WeaponLook::FastClub => Palette::new([190, 160, 100], [120, 96, 60], [230, 210, 150]),
            WeaponLook::SweepBlade => {
                Palette::new([190, 196, 206], [110, 116, 126], [240, 244, 250])
            }
            WeaponLook::ThrustSpear => {
                Palette::new([170, 176, 186], [96, 100, 110], [220, 226, 236])
            }
            WeaponLook::ComboBlade => {
                Palette::new([200, 200, 214], [120, 120, 134], [250, 250, 255])
            }
            WeaponLook::GreatBlade => Palette::new([160, 168, 180], [86, 92, 102], [214, 222, 234]),
            WeaponLook::FireBlade => Palette::new([230, 120, 60], [140, 60, 30], [255, 200, 90]),
            WeaponLook::IceBlade => Palette::new([130, 200, 240], [70, 120, 170], [220, 245, 255]),
            WeaponLook::ShockBlade => Palette::new([240, 220, 90], [150, 130, 40], [255, 250, 180]),
            WeaponLook::BurstClub => Palette::new([150, 90, 60], [90, 50, 30], [255, 150, 60]),
            WeaponLook::ShortBow => Palette::new([150, 110, 60], [90, 64, 36], [210, 180, 130]),
            WeaponLook::LongBow => Palette::new([130, 96, 52], [76, 56, 30], [190, 160, 110]),
            WeaponLook::FireBow => Palette::new([220, 110, 50], [130, 56, 26], [255, 190, 80]),
            WeaponLook::IceBow => Palette::new([120, 190, 235], [64, 114, 164], [215, 242, 255]),
            WeaponLook::ShockBow => Palette::new([235, 215, 85], [146, 126, 38], [255, 250, 175]),
            WeaponLook::MultiBow => Palette::new([160, 120, 70], [96, 70, 40], [220, 190, 140]),
            WeaponLook::Pistol => Palette::new([120, 124, 134], [66, 70, 78], [200, 206, 216]),
            WeaponLook::FireOrb => Palette::new([240, 130, 60], [150, 64, 30], [255, 210, 100]),
            WeaponLook::IceOrb => Palette::new([130, 200, 245], [70, 122, 174], [225, 248, 255]),
            WeaponLook::ShockOrb => Palette::new([245, 225, 95], [152, 132, 42], [255, 252, 185]),
            WeaponLook::LightOrb => Palette::new([220, 200, 255], [130, 110, 190], [255, 250, 255]),
            WeaponLook::BurstShell => Palette::new([140, 100, 70], [84, 58, 38], [255, 160, 70]),
        }
    }
}

/// Enemy visual archetype.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EnemyLook {
    Chaser,
    Runner,
    Tank,
    Shooter,
    Charger,
    Exploder,
    Splitter,
    Healer,
    Burrower,
    Wraith,
    Turret,
    Swarm,
    BigSwarm,
    HeavyChaser,
    Butcher,
    Brood,
    Golem,
    Tyrant,
    Hakimi,
    MaoDie,
    MilkFrog,
    Capybara,
    Malou,
    Mambo,
    CrossClock,
    SkewClock,
}

impl EnemyLook {
    pub const fn palette(self) -> Palette {
        match self {
            EnemyLook::Chaser => Palette::new([150, 90, 120], [90, 50, 70], [220, 140, 170]),
            EnemyLook::Runner => Palette::new([190, 140, 70], [110, 78, 40], [240, 200, 120]),
            EnemyLook::Tank => Palette::new([110, 120, 130], [60, 68, 76], [170, 184, 196]),
            EnemyLook::Shooter => Palette::new([120, 150, 90], [68, 88, 50], [190, 220, 140]),
            EnemyLook::Charger => Palette::new([180, 80, 60], [104, 44, 32], [240, 140, 90]),
            EnemyLook::Exploder => Palette::new([220, 120, 50], [130, 64, 26], [255, 200, 80]),
            EnemyLook::Splitter => Palette::new([120, 180, 120], [66, 108, 66], [190, 240, 190]),
            EnemyLook::Healer => Palette::new([200, 180, 220], [120, 100, 140], [250, 230, 255]),
            EnemyLook::Burrower => Palette::new([140, 110, 80], [80, 62, 44], [200, 170, 130]),
            EnemyLook::Wraith => Palette::new([130, 130, 190], [70, 70, 120], [200, 200, 255]),
            EnemyLook::Turret => Palette::new([130, 130, 140], [74, 74, 82], [230, 180, 90]),
            EnemyLook::CrossClock => Palette::new([241, 92, 38], [130, 42, 49], [255, 213, 78]),
            EnemyLook::SkewClock => Palette::new([208, 47, 113], [100, 29, 83], [255, 154, 188]),
            EnemyLook::Swarm => Palette::new([180, 180, 90], [104, 104, 50], [240, 240, 150]),
            EnemyLook::BigSwarm => Palette::new([160, 160, 80], [92, 92, 44], [220, 220, 130]),
            EnemyLook::HeavyChaser => Palette::new([120, 70, 100], [70, 40, 58], [190, 120, 150]),
            EnemyLook::Butcher => Palette::new([170, 60, 60], [96, 32, 32], [250, 120, 110]),
            EnemyLook::Brood => Palette::new([150, 110, 170], [86, 60, 100], [230, 180, 250]),
            EnemyLook::Golem => Palette::new([120, 124, 120], [66, 70, 66], [190, 200, 190]),
            EnemyLook::Tyrant => Palette::new([120, 60, 140], [66, 32, 80], [230, 120, 250]),
            EnemyLook::Hakimi => Palette::new([236, 190, 96], [250, 240, 214], [255, 150, 120]),
            EnemyLook::MaoDie => Palette::new([226, 132, 44], [246, 240, 230], [250, 204, 72]),
            EnemyLook::MilkFrog => Palette::new([246, 214, 70], [196, 168, 44], [110, 220, 90]),
            EnemyLook::Capybara => Palette::new([150, 96, 62], [206, 164, 110], [90, 60, 44]),
            EnemyLook::Malou => Palette::new([136, 96, 64], [232, 196, 160], [240, 150, 130]),
            EnemyLook::Mambo => Palette::new([150, 160, 172], [206, 212, 220], [90, 100, 116]),
        }
    }
}
