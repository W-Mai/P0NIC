//! The meme cast: six internet-celebrity animals, sculpted against reference
//! photographs rather than against a description.
//!
//! Every one is a normal-stage sculpt at one world unit per voxel, so it shares
//! the enemies' scale and the same sixteen-slot palette machinery. The palettes
//! are spelled out here because the look each meme is known by is more specific
//! than a three-colour data entry: a cream belly, a pink nose, grey-brown hands.

use super::palette::{
    ACCENT, BODY, BODY_HI, BODY_LO, EMBER, EYE, GLOW, GOLD, INK, PUPIL, SLOTS, STEEL, STEEL_LO,
    TRIM, dark_bank, light_bank, outline_color, slots,
};
use super::sculpt::{
    CX, CY, Cells, Scratch, bands, blank, blob, cone, footprint_radius, limb, pack, paint_front,
    paint_top, put, roof, voxel_model, window,
};
use crate::data::Palette;
use mirui_sprite_stack::{PreparedSpriteStack, SparseLevel};

/// Milk Frog (奶蛙 / 哈基蛙): smooth chubby pear-shaped golden-yellow body with
/// ZERO horns and ZERO tail — a wide rounded cream-beige belly tapering smoothly
/// into a neckless dome head, huge wide-set bulging mint-green-rimmed eyes with
/// crisp white sclera and glossy pupils, a cheeky open grin with a pink tongue
/// peeking out, stubby yellow arms resting dark olive-brown hands on its belly,
/// and flat dark olive-brown webbed frog feet.
const fn milk_frog() -> Scratch {
    let mut g = blank();
    // Smooth pear/potato silhouette: wide lower belly tapering organically into
    // a rounded neckless dome head (no horns, no dinosaur tail!).
    blob(&mut g, [CX, CY + 1, 13], [16, 15, 11], 2, BODY);
    blob(&mut g, [CX, CY, 24], [13, 12, 10], 2, BODY);
    blob(&mut g, [CX, CY - 1, 33], [10, 10, 7], 2, BODY);
    // Soft rounded lower rump (replaces the old erroneous dragon tail).
    blob(&mut g, [CX, CY + 10, 11], [11, 8, 8], 2, BODY_LO);
    // Warm top shading bands for smooth 3D pear volume.
    bands(&mut g, BODY, BODY_HI, BODY_LO, 20, 2);
    // Short stubby yellow legs ending in flat dark olive-brown webbed frog feet.
    blob(&mut g, [CX - 7, CY, 4], [5, 5, 4], 2, BODY);
    blob(&mut g, [CX + 7, CY, 4], [5, 5, 4], 2, BODY);
    blob(&mut g, [CX - 7, CY - 7, 2], [5, 6, 2], 2, STEEL_LO);
    blob(&mut g, [CX + 7, CY - 7, 2], [5, 6, 2], 2, STEEL_LO);
    paint_front(&mut g, 20, 26, 0, 1, 1, INK);
    paint_front(&mut g, 29, 35, 0, 1, 1, INK);
    // Large smooth pale cream-beige oval belly (clean — no chest sigil!).
    paint_front(&mut g, 19, 36, 5, 13, 1, TRIM);
    paint_front(&mut g, 21, 34, 13, 19, 1, TRIM);
    paint_front(&mut g, 23, 32, 19, 21, 1, TRIM);
    // Stubby chubby yellow arms sweeping down to clutch dark olive-brown hands
    // together on the pale cream belly.
    limb(
        &mut g,
        [CX - 14, CY - 2, 23],
        [CX - 6, CY - 15, 14],
        4,
        BODY,
    );
    limb(
        &mut g,
        [CX + 14, CY - 2, 23],
        [CX + 6, CY - 15, 14],
        4,
        BODY,
    );
    blob(&mut g, [CX - 6, CY - 16, 13], [4, 3, 3], 2, STEEL_LO);
    blob(&mut g, [CX + 6, CY - 16, 13], [4, 3, 3], 2, STEEL_LO);
    put(&mut g, 24, 11, 13, INK);
    put(&mut g, 31, 11, 13, INK);
    // Iconic wide-set bulging round eyes with MINT-GREEN rims, white sclera,
    // big jet-black pupils, and crisp specular dots!
    blob(&mut g, [CX - 7, CY - 9, 33], [4, 3, 4], 2, ACCENT);
    blob(&mut g, [CX + 7, CY - 9, 33], [4, 3, 4], 2, ACCENT);
    paint_front(&mut g, 20, 23, 16, 18, 2, EYE);
    paint_front(&mut g, 32, 35, 16, 18, 2, EYE);
    paint_front(&mut g, 21, 22, 16, 17, 3, PUPIL);
    paint_front(&mut g, 33, 34, 16, 17, 3, PUPIL);
    put(&mut g, 20, 17, 18, EYE);
    put(&mut g, 32, 17, 18, EYE);
    // Cheeky open frog smile with cute coral-pink tongue sticking out!
    paint_front(&mut g, 24, 31, 12, 14, 2, INK);
    paint_front(&mut g, 25, 30, 14, 14, 3, EYE);
    paint_front(&mut g, 26, 29, 12, 13, 3, EMBER);
    g
}

/// Round-head Cat Dad: an orange tabby with a head as wide as its body, the
/// darker bars across its forehead, a white muzzle and chest, round dark eyes
/// and the open mouth of a hiss. The ears are flat back, which is what it does
/// when it is angry.
const fn mao_die() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 6, 18], [28, 28, 16], 2, BODY);
    blob(&mut g, [CX, CY - 8, 36], [28, 24, 20], 2, BODY);
    limb(&mut g, [CX - 22, CY, 46], [CX - 31, CY + 8, 42], 4, BODY_LO);
    limb(&mut g, [CX + 22, CY, 46], [CX + 31, CY + 8, 42], 4, BODY_LO);
    blob(&mut g, [CX - 17, CY - 14, 5], [8, 8, 5], 2, BODY);
    blob(&mut g, [CX + 17, CY - 14, 5], [8, 8, 5], 2, BODY);
    blob(&mut g, [CX - 17, CY + 24, 5], [8, 8, 5], 2, BODY);
    blob(&mut g, [CX + 17, CY + 24, 5], [8, 8, 5], 2, BODY);
    limb(
        &mut g,
        [CX, CY + 32, 14],
        [CX + 10, CY + 40, 30],
        5,
        BODY_LO,
    );
    bands(&mut g, BODY, BODY_HI, BODY_LO, 25, 3);
    // Tabby bars across the forehead & bold cheek stripes.
    paint_front(&mut g, 23, 24, 23, 26, 1, BODY_LO);
    paint_front(&mut g, 27, 28, 24, 27, 1, INK);
    paint_front(&mut g, 31, 32, 23, 26, 1, BODY_LO);
    // White muzzle, chin and chest, crowned by a gleaming boss gold chain collar.
    paint_front(&mut g, 22, 33, 11, 18, 1, TRIM);
    paint_front(&mut g, 24, 31, 8, 11, 1, TRIM);
    paint_front(&mut g, 22, 33, 3, 8, 1, TRIM);
    paint_front(&mut g, 22, 33, 7, 8, 2, GOLD);
    paint_front(&mut g, 27, 28, 5, 7, 2, GOLD);
    paint_front(&mut g, 27, 27, 6, 6, 3, EYE);
    // Round dark eyes, a pink nose, twitching cheek whiskers, and sharp fangs.
    paint_front(&mut g, 20, 23, 19, 21, 2, PUPIL);
    paint_front(&mut g, 32, 35, 19, 21, 2, PUPIL);
    paint_front(&mut g, 21, 22, 21, 21, 3, EYE);
    paint_front(&mut g, 33, 34, 21, 21, 3, EYE);
    paint_front(&mut g, 19, 20, 15, 15, 2, EYE);
    paint_front(&mut g, 35, 36, 15, 15, 2, EYE);
    paint_front(&mut g, 27, 28, 16, 17, 2, ACCENT);
    paint_front(&mut g, 24, 31, 11, 14, 2, INK);
    paint_front(&mut g, 26, 29, 11, 12, 3, ACCENT);
    paint_front(&mut g, 24, 24, 13, 14, 3, EYE);
    paint_front(&mut g, 31, 31, 13, 14, 3, EYE);
    g
}

/// Hakimi: the word means honey and stands for cats, so a honey-coloured kitten
/// with the pointed pink-lined ears, white muzzle and chest, tabby bars and
/// green eyes a real kitten has.
const fn hakimi() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 4, 12], [20, 19, 11], 2, BODY);
    blob(&mut g, [CX, CY - 6, 26], [20, 17, 13], 2, BODY);
    cone(&mut g, [CX - 13, CY - 5], [7, 5], [1, 1], 18, 24, BODY);
    cone(&mut g, [CX + 13, CY - 5], [7, 5], [1, 1], 18, 24, BODY);
    limb(&mut g, [CX, CY + 15, 12], [CX + 7, CY + 19, 20], 4, BODY);
    limb(
        &mut g,
        [CX + 7, CY + 19, 20],
        [CX + 12, CY + 16, 25],
        3,
        BODY_HI,
    );
    blob(&mut g, [CX - 9, CY - 11, 3], [5, 6, 3], 2, TRIM);
    blob(&mut g, [CX + 9, CY - 11, 3], [5, 6, 3], 2, TRIM);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 20, 3);
    // Pink inside the ears, tabby bars on the brow.
    paint_front(&mut g, 22, 24, 20, 22, 1, ACCENT);
    paint_front(&mut g, 31, 33, 20, 22, 1, ACCENT);
    paint_front(&mut g, 25, 26, 17, 19, 1, BODY_LO);
    paint_front(&mut g, 27, 28, 18, 20, 1, BODY_LO);
    paint_front(&mut g, 29, 30, 17, 19, 1, BODY_LO);
    // Contrasting cream tip on the curled honey tail.
    blob(&mut g, [CX + 12, CY + 16, 25], [3, 3, 3], 2, TRIM);
    // White muzzle and chest, coral collar + golden bell, glossy eyes, pink nose.
    paint_front(&mut g, 24, 31, 8, 12, 1, TRIM);
    paint_front(&mut g, 25, 30, 3, 8, 1, TRIM);
    paint_front(&mut g, 24, 31, 7, 7, 2, ACCENT);
    paint_front(&mut g, 27, 28, 5, 6, 2, GOLD);
    paint_front(&mut g, 27, 27, 6, 6, 3, EYE);
    paint_front(&mut g, 21, 24, 13, 16, 1, GOLD);
    paint_front(&mut g, 31, 34, 13, 16, 1, GOLD);
    paint_front(&mut g, 22, 23, 14, 15, 1, PUPIL);
    paint_front(&mut g, 32, 33, 14, 15, 1, PUPIL);
    paint_front(&mut g, 22, 22, 15, 15, 2, EYE);
    paint_front(&mut g, 32, 32, 15, 15, 2, EYE);
    paint_front(&mut g, 27, 28, 12, 12, 2, ACCENT);
    g
}

/// Capybara: a long barrel of a body in tan, a long blunt head in a darker
/// brown, small ears and eyes set high and far back, short legs with dark feet.
const fn capybara() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 6, 20], [34, 30, 18], 4, BODY);
    blob(&mut g, [CX, CY - 20, 27], [22, 20, 15], 4, TRIM);
    blob(&mut g, [CX - 13, CY - 8, 42], [4, 3, 4], 2, ACCENT);
    blob(&mut g, [CX + 13, CY - 8, 42], [4, 3, 4], 2, ACCENT);
    blob(&mut g, [CX - 20, CY - 12, 5], [8, 8, 5], 2, TRIM);
    blob(&mut g, [CX + 20, CY - 12, 5], [8, 8, 5], 2, TRIM);
    blob(&mut g, [CX - 20, CY + 26, 5], [8, 8, 5], 2, TRIM);
    blob(&mut g, [CX + 20, CY + 26, 5], [8, 8, 5], 2, TRIM);
    paint_front(&mut g, 17, 25, 0, 1, 1, ACCENT);
    paint_front(&mut g, 30, 38, 0, 1, 1, ACCENT);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 16, 2);
    // Eyes sit on top of the head, a third of the way back from the snout,
    // with tiny sleepy specular catchlights.
    paint_top(&mut g, 21, 23, 11, 13, 1, PUPIL);
    paint_top(&mut g, 32, 34, 11, 13, 1, PUPIL);
    paint_top(&mut g, 21, 21, 11, 11, 1, EYE);
    paint_top(&mut g, 32, 32, 11, 11, 1, EYE);
    // Iconic plump tangerine balanced serenely atop the capybara's crown!
    blob(&mut g, [CX, CY - 15, 44], [6, 6, 4], 2, EMBER);
    blob(&mut g, [CX - 2, CY - 16, 46], [2, 2, 2], 2, GOLD);
    put(&mut g, 28, 20, 24, INK);
    blob(&mut g, [CX + 4, CY - 15, 48], [3, 2, 1], 2, GLOW);
    // The blunt snout: a dark flat front with two nostrils.
    paint_front(&mut g, 21, 34, 12, 20, 1, ACCENT);
    paint_front(&mut g, 25, 26, 17, 17, 2, INK);
    paint_front(&mut g, 29, 30, 17, 17, 2, INK);
    g
}

/// Malou: a monkey under a dark cap of fur with a peak on the crown, a long pale
/// face, big round dark eyes set close together and a wide flat mouth.
const fn malou() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 3, 15], [12, 12, 13], 2, BODY);
    blob(&mut g, [CX, CY - 2, 32], [15, 14, 14], 2, BODY);
    blob(&mut g, [CX - 18, CY, 30], [5, 3, 7], 2, BODY);
    blob(&mut g, [CX + 18, CY, 30], [5, 3, 7], 2, BODY);
    limb(&mut g, [CX - 13, CY, 24], [CX - 20, CY - 6, 5], 3, BODY);
    limb(&mut g, [CX + 13, CY, 24], [CX + 20, CY - 6, 5], 3, BODY);
    blob(&mut g, [CX - 6, CY + 4, 4], [5, 5, 4], 2, BODY_LO);
    blob(&mut g, [CX + 6, CY + 4, 4], [5, 5, 4], 2, BODY_LO);
    limb(&mut g, [CX, CY + 11, 10], [CX + 8, CY + 16, 22], 2, BODY_LO);
    limb(
        &mut g,
        [CX + 8, CY + 16, 22],
        [CX + 3, CY + 17, 29],
        2,
        BODY_LO,
    );
    bands(&mut g, BODY, BODY_HI, BODY_LO, 18, 3);
    // The peak of fur on the crown with crisp dark tip + gold left ear stud.
    cone(&mut g, [CX, CY], [6, 5], [1, 1], 21, 26, BODY_LO);
    put(&mut g, 28, 28, 26, INK);
    blob(&mut g, [CX - 19, CY - 1, 27], [2, 2, 2], 2, GOLD);
    // The pale face runs from the brow to the chin with rosy cheek blushes.
    paint_front(&mut g, 23, 32, 9, 19, 1, TRIM);
    paint_front(&mut g, 23, 24, 12, 12, 1, ACCENT);
    paint_front(&mut g, 31, 32, 12, 12, 1, ACCENT);
    paint_front(&mut g, 24, 26, 14, 16, 1, PUPIL);
    paint_front(&mut g, 29, 31, 14, 16, 1, PUPIL);
    paint_front(&mut g, 24, 24, 16, 16, 1, EYE);
    paint_front(&mut g, 29, 29, 16, 16, 1, EYE);
    paint_front(&mut g, 24, 31, 10, 11, 1, INK);
    g
}

/// Mambo, the sunfish: its broad side faces the camera. A disc taller than it
/// is long, a tall narrow fin above and below set toward the back, a rounded
/// lobe where the tail would be, a small beak of a mouth and a dark back over a
/// pale belly.
const fn mambo() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX - 2, CY, 28], [22, 7, 22], 2, BODY);
    blob(&mut g, [CX + 24, CY, 28], [8, 4, 12], 2, BODY_LO);
    cone(&mut g, [CX + 8, CY], [10, 4], [2, 2], 24, 31, ACCENT);
    cone(&mut g, [CX + 8, CY], [2, 2], [10, 4], 0, 6, ACCENT);
    bands(&mut g, BODY, BODY_LO, TRIM, 23, 8);
    // Iridescent silver-steel flank shimmer scales & gleaming dorsal fin tip.
    paint_front(&mut g, 22, 32, 16, 18, 1, STEEL);
    paint_front(&mut g, 24, 29, 11, 14, 1, BODY_HI);
    paint_front(&mut g, 25, 29, 17, 17, 1, EYE);
    paint_front(&mut g, 30, 32, 27, 29, 1, GLOW);
    paint_front(&mut g, 17, 18, 19, 20, 1, PUPIL);
    paint_front(&mut g, 17, 17, 20, 20, 2, EYE);
    paint_front(&mut g, 15, 16, 13, 14, 1, INK);
    g
}

voxel_model!(
    HAKIMI,
    hakimi(),
    256,
    slots(Palette::new(
        [238, 190, 96],
        [250, 244, 226],
        [250, 150, 140]
    ))
);
voxel_model!(
    MAO_DIE,
    mao_die(),
    256,
    slots(Palette::new(
        [232, 140, 50],
        [248, 242, 232],
        [240, 130, 130]
    ))
);
voxel_model!(
    MILK_FROG,
    milk_frog(),
    256,
    slots(Palette::new(
        [246, 206, 56],
        [238, 220, 186],
        [108, 198, 102]
    ))
);
voxel_model!(
    CAPYBARA,
    capybara(),
    256,
    slots(Palette::new([176, 124, 84], [120, 82, 56], [70, 50, 40]))
);
voxel_model!(
    MALOU,
    malou(),
    256,
    slots(Palette::new(
        [110, 78, 54],
        [232, 196, 164],
        [226, 140, 130]
    ))
);
voxel_model!(
    MAMBO,
    mambo(),
    256,
    slots(Palette::new(
        [150, 156, 162],
        [206, 212, 218],
        [88, 96, 110]
    ))
);
