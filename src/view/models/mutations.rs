//! The parts a run's items dress the hero in: hats, back pieces, orbiters, the
//! aura cubes, the ground shadow and the morph sparkle.
//!
//! Every part is a small sculpt on the same sixteen-slot palette and the same
//! one-world-unit voxel as the cast, so a mutated hero still reads as one of
//! them. The stage places them relative to the hero's pose.

use super::palette::{
    ACCENT, BODY, BODY_HI, BODY_LO, BONE, EYE, GLOW, GOLD, INK, SLOTS, STEEL, STEEL_LO, TRIM,
    TRIM_HI, dark_bank, light_bank, outline_color, slots,
};
use super::sculpt::{
    CX, CY, Cells, Scratch, blank, blob, block, cone, cyl, footprint_radius, limb, pack,
    paint_front, paint_top, put, ring, roof, voxel_model, window,
};
use crate::data::Palette;
use crate::view::mutations::{Accessory, Aura};
use mirui_sprite_stack::{PreparedSpriteStack, SparseLevel};

/// Two horns curling up from the temples, red at the root.
const fn horns() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX - 8, CY, 3], [4, 4, 3], 2, BODY);
    blob(&mut g, [CX + 8, CY, 3], [4, 4, 3], 2, BODY);
    limb(&mut g, [CX - 9, CY, 5], [CX - 14, CY, 13], 3, BONE);
    limb(&mut g, [CX - 14, CY, 13], [CX - 12, CY, 21], 2, BONE);
    limb(&mut g, [CX + 9, CY, 5], [CX + 14, CY, 13], 3, BONE);
    limb(&mut g, [CX + 14, CY, 13], [CX + 12, CY, 21], 2, BONE);
    g
}

/// A ring of gold floating over the crown.
const fn halo() -> Scratch {
    let mut g = blank();
    ring(&mut g, [CX, CY], [7, 7], [11, 11], 2, 3, GOLD);
    g
}

/// A paper cup of coffee with a curl of steam.
const fn coffee_cup() -> Scratch {
    let mut g = blank();
    cone(&mut g, [CX, CY], [6, 6], [8, 8], 0, 7, BONE);
    ring(&mut g, [CX, CY], [0, 0], [6, 6], 7, 7, TRIM);
    limb(&mut g, [CX + 8, CY, 5], [CX + 12, CY, 3], 2, BONE);
    blob(&mut g, [CX - 2, CY, 12], [2, 2, 3], 2, EYE);
    blob(&mut g, [CX + 3, CY, 17], [2, 2, 3], 2, EYE);
    g
}

/// A bare scalp with a shine on it, which is what the hat turns into.
const fn bald() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 5], [13, 12, 7], 2, BONE);
    paint_top(&mut g, 26, 28, 26, 28, 0, EYE);
    g
}

/// A blue screen with a dead face on it, worn over the hero's own.
const fn screen_face() -> Scratch {
    let mut g = blank();
    block(&mut g, [19, 22, 1], [36, 24, 15], STEEL_LO);
    block(&mut g, [20, 21, 2], [35, 23, 14], BODY);
    // The dead face: two eyes and a flat line where the mouth should be.
    paint_front(&mut g, 24, 25, 9, 10, 1, EYE);
    paint_front(&mut g, 30, 31, 9, 10, 1, EYE);
    paint_front(&mut g, 24, 31, 5, 5, 1, EYE);
    g
}

/// Two fangs under a dark mouth line.
const fn fangs() -> Scratch {
    let mut g = blank();
    block(&mut g, [21, 22, 6], [34, 23, 7], INK);
    block(&mut g, [23, 21, 2], [25, 22, 6], EYE);
    block(&mut g, [30, 21, 2], [32, 22, 6], EYE);
    g
}

/// Two feathered wings spreading from the shoulder blades.
const fn feather_wings() -> Scratch {
    let mut g = blank();
    let mut side = -1;
    while side <= 1 {
        let s = side;
        limb(
            &mut g,
            [CX + s * 6, CY, 12],
            [CX + s * 22, CY + 4, 22],
            4,
            BODY,
        );
        limb(
            &mut g,
            [CX + s * 22, CY + 4, 22],
            [CX + s * 30, CY + 6, 12],
            3,
            BODY_HI,
        );
        limb(
            &mut g,
            [CX + s * 10, CY + 4, 8],
            [CX + s * 26, CY + 8, 4],
            3,
            BODY_LO,
        );
        limb(
            &mut g,
            [CX + s * 14, CY + 5, 16],
            [CX + s * 28, CY + 7, 18],
            2,
            BODY_HI,
        );
        side += 2;
    }
    g
}

/// A keyboard strapped to the back, keys up so the top-down camera sees them.
const fn keyboard() -> Scratch {
    let mut g = blank();
    block(&mut g, [17, 23, 2], [38, 27, 14], STEEL_LO);
    paint_top(&mut g, 19, 36, 24, 24, 0, EYE);
    paint_top(&mut g, 19, 36, 26, 26, 0, EYE);
    paint_top(&mut g, 19, 36, 24, 24, 0, TRIM_HI);
    g
}

/// A database drum with two bands and a red mark where the rows used to be.
const fn database() -> Scratch {
    let mut g = blank();
    cyl(&mut g, 2, [CX, CY], 9, 2, 16, STEEL);
    ring(&mut g, [CX, CY], [9, 9], [10, 10], 7, 8, STEEL_LO);
    ring(&mut g, [CX, CY], [9, 9], [10, 10], 12, 13, STEEL_LO);
    paint_top(&mut g, 26, 29, 26, 29, 0, ACCENT);
    g
}

/// A kite shield with a gold boss, worn on the back.
const fn shield_plates() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 10], [11, 3, 12], 4, STEEL);
    blob(&mut g, [CX, CY, 10], [5, 4, 5], 2, GOLD);
    blob(&mut g, [CX, CY, 3], [7, 3, 4], 4, STEEL_LO);
    g
}

/// Three flies that never quite land.
const fn flies() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX - 5, CY, 4], [2, 2, 2], 2, INK);
    blob(&mut g, [CX + 4, CY + 3, 9], [2, 2, 2], 2, INK);
    blob(&mut g, [CX + 1, CY - 4, 14], [2, 2, 2], 2, INK);
    put(&mut g, 24, 28, 3, BODY_HI);
    put(&mut g, 31, 30, 5, BODY_HI);
    g
}

/// A horseshoe magnet with white tips.
const fn magnet() -> Scratch {
    let mut g = blank();
    block(&mut g, [22, 24, 2], [25, 29, 12], ACCENT);
    block(&mut g, [30, 24, 2], [33, 29, 12], ACCENT);
    block(&mut g, [22, 24, 2], [33, 29, 5], ACCENT);
    block(&mut g, [22, 24, 10], [25, 29, 12], EYE);
    block(&mut g, [30, 24, 10], [33, 29, 12], EYE);
    g
}

/// A gold coin with a stamp on it.
const fn coins() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 3], [5, 5, 2], 2, GOLD);
    paint_top(&mut g, 27, 28, 27, 28, 0, BODY_LO);
    g
}

/// A ball of thorns.
const fn spikes() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 6], [4, 4, 4], 2, BODY);
    limb(&mut g, [CX - 8, CY, 6], [CX + 8, CY, 6], 1, BODY_HI);
    limb(&mut g, [CX, CY - 8, 6], [CX, CY + 8, 6], 1, BODY_HI);
    limb(&mut g, [CX, CY, 0], [CX, CY, 14], 1, BODY_HI);
    g
}

/// One cube of an aura ring.
const fn aura_cube() -> Scratch {
    let mut g = blank();
    block(&mut g, [26, 26, 1], [29, 29, 4], GLOW);
    g
}

/// The hero's ground shadow: a flat disc the stage draws translucent.
const fn shadow_disc() -> Scratch {
    let mut g = blank();
    ring(&mut g, [CX, CY], [0, 0], [20, 20], 0, 0, INK);
    g
}

/// The morph pop's sparkle: a small four-point star.
const fn sparkle() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 4], [2, 2, 2], 2, GLOW);
    limb(&mut g, [CX - 7, CY, 4], [CX + 7, CY, 4], 1, GLOW);
    limb(&mut g, [CX, CY, 4], [CX, CY, 11], 1, GLOW);
    g
}

voxel_model!(
    HORNS,
    horns(),
    256,
    slots(Palette::new([200, 60, 50], [238, 228, 202], [250, 204, 72]))
);
voxel_model!(
    HALO,
    halo(),
    256,
    slots(Palette::new(
        [250, 204, 72],
        [250, 240, 180],
        [250, 204, 72]
    ))
);
voxel_model!(
    COFFEE_CUP,
    coffee_cup(),
    256,
    slots(Palette::new([244, 240, 232], [70, 46, 34], [250, 204, 72]))
);
voxel_model!(
    BALD,
    bald(),
    256,
    slots(Palette::new(
        [238, 214, 184],
        [238, 214, 184],
        [250, 248, 240]
    ))
);
voxel_model!(
    SCREEN_FACE,
    screen_face(),
    256,
    slots(Palette::new([36, 96, 226], [16, 24, 60], [250, 248, 240]))
);
voxel_model!(
    FANGS,
    fangs(),
    256,
    slots(Palette::new([250, 248, 240], [44, 36, 48], [220, 60, 60]))
);
voxel_model!(
    FEATHER_WINGS,
    feather_wings(),
    256,
    slots(Palette::new(
        [244, 240, 232],
        [214, 208, 198],
        [250, 250, 250]
    ))
);
voxel_model!(
    KEYBOARD,
    keyboard(),
    256,
    slots(Palette::new(
        [96, 102, 116],
        [178, 186, 198],
        [250, 248, 240]
    ))
);
voxel_model!(
    DATABASE,
    database(),
    256,
    slots(Palette::new([150, 160, 172], [96, 102, 116], [226, 70, 58]))
);
voxel_model!(
    SHIELD_PLATES,
    shield_plates(),
    256,
    slots(Palette::new(
        [178, 186, 198],
        [96, 102, 116],
        [250, 204, 72]
    ))
);
voxel_model!(
    FLIES,
    flies(),
    256,
    slots(Palette::new([36, 44, 36], [120, 150, 120], [250, 248, 240]))
);
voxel_model!(
    MAGNET,
    magnet(),
    256,
    slots(Palette::new(
        [226, 70, 58],
        [250, 248, 240],
        [250, 248, 240]
    ))
);
voxel_model!(
    COINS,
    coins(),
    256,
    slots(Palette::new(
        [250, 204, 72],
        [196, 140, 40],
        [250, 240, 180]
    ))
);
voxel_model!(
    SPIKES,
    spikes(),
    256,
    slots(Palette::new([110, 140, 70], [70, 96, 48], [250, 248, 240]))
);
voxel_model!(
    AURA_FIRE,
    aura_cube(),
    256,
    slots(Palette::new([250, 140, 50], [226, 70, 58], [250, 140, 50]))
);
voxel_model!(
    AURA_ICE,
    aura_cube(),
    256,
    slots(Palette::new(
        [110, 190, 250],
        [70, 140, 220],
        [110, 190, 250]
    ))
);
voxel_model!(
    AURA_BOLT,
    aura_cube(),
    256,
    slots(Palette::new(
        [250, 240, 120],
        [226, 190, 60],
        [250, 240, 120]
    ))
);
voxel_model!(
    AURA_HEX,
    aura_cube(),
    256,
    slots(Palette::new([150, 96, 226], [110, 70, 180], [150, 96, 226]))
);
voxel_model!(
    SHADOW,
    shadow_disc(),
    256,
    slots(Palette::new([20, 18, 26], [20, 18, 26], [20, 18, 26]))
);
voxel_model!(
    SPARKLE,
    sparkle(),
    256,
    slots(Palette::new(
        [250, 250, 220],
        [250, 204, 72],
        [250, 250, 220]
    ))
);

/// The model for one wearable part.
pub fn accessory_model(part: Accessory) -> &'static super::VoxelModel {
    match part {
        Accessory::Horns => &HORNS,
        Accessory::Halo => &HALO,
        Accessory::CoffeeCup => &COFFEE_CUP,
        Accessory::Bald => &BALD,
        Accessory::ScreenFace => &SCREEN_FACE,
        Accessory::Fangs => &FANGS,
        Accessory::FeatherWings => &FEATHER_WINGS,
        Accessory::Keyboard => &KEYBOARD,
        Accessory::Database => &DATABASE,
        Accessory::ShieldPlates => &SHIELD_PLATES,
        Accessory::Flies => &FLIES,
        Accessory::Magnet => &MAGNET,
        Accessory::Coins => &COINS,
        Accessory::Spikes => &SPIKES,
    }
}

/// The cube an aura ring is made of.
pub fn aura_model(aura: Aura) -> &'static super::VoxelModel {
    match aura {
        Aura::Fire => &AURA_FIRE,
        Aura::Ice => &AURA_ICE,
        Aura::Bolt => &AURA_BOLT,
        Aura::Hex => &AURA_HEX,
    }
}

/// The hero's ground shadow disc.
pub fn shadow_model() -> &'static super::VoxelModel {
    &SHADOW
}

/// The morph pop's sparkle.
pub fn sparkle_model() -> &'static super::VoxelModel {
    &SPARKLE
}
