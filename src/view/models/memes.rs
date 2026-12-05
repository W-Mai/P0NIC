//! The meme cast: six internet-celebrity animals, sculpted against reference
//! photographs rather than against a description.
//!
//! Every one is a normal-stage sculpt at one world unit per voxel, so it shares
//! the enemies' scale and the same sixteen-slot palette machinery. The palettes
//! are spelled out here because the look each meme is known by is more specific
//! than a three-colour data entry: a cream belly, a pink nose, grey-brown hands.

use super::palette::{
    ACCENT, BODY, BODY_HI, BODY_LO, EYE, GOLD, INK, PUPIL, SLOTS, STEEL_LO, TRIM, dark_bank,
    light_bank, outline_color, slots,
};
use super::sculpt::{
    CX, CY, Cells, Scratch, bands, blank, blob, cone, footprint_radius, limb, pack, paint_front,
    paint_top, roof, voxel_model, window,
};
use crate::data::Palette;
use mirui_sprite_stack::{PreparedSpriteStack, SparseLevel};

/// Milk Frog: an upright pear of saturated yellow, a wide belly narrowing into
/// a chest with a small head sunk into it, so there is no neck anywhere. Two
/// stubby legs stand straight under the body with the feet pointing forward,
/// the arms hang from the shoulders to rest their dark hands on a cream belly,
/// and the face is the laugh it is known for: wide-set green eyes half shut
/// over an open mouth.
const fn milk_frog() -> Scratch {
    let mut g = blank();
    // Belly, chest and head stacked so each one overlaps the next.
    blob(&mut g, [CX, CY, 14], [17, 16, 10], 2, BODY);
    blob(&mut g, [CX, CY, 28], [12, 11, 10], 2, BODY);
    blob(&mut g, [CX, CY, 42], [11, 11, 8], 2, BODY);
    // Legs: two columns straight under the body, feet forward.
    blob(&mut g, [CX - 7, CY, 4], [6, 6, 4], 2, BODY);
    blob(&mut g, [CX + 7, CY, 4], [6, 6, 4], 2, BODY);
    blob(&mut g, [CX - 7, CY - 9, 2], [6, 6, 2], 2, BODY);
    blob(&mut g, [CX + 7, CY - 9, 2], [6, 6, 2], 2, BODY);
    // Tail: thick at the root, thinning out behind the lower back.
    limb(&mut g, [CX, CY + 14, 10], [CX + 3, CY + 24, 8], 5, BODY);
    limb(
        &mut g,
        [CX + 3, CY + 24, 8],
        [CX + 6, CY + 30, 12],
        3,
        BODY_LO,
    );
    bands(&mut g, BODY, BODY_HI, BODY_LO, 21, 2);
    // The two nubs of horn on the crown, painted after the bands.
    blob(&mut g, [CX - 8, CY, 49], [2, 2, 2], 2, BODY_LO);
    blob(&mut g, [CX + 8, CY, 49], [2, 2, 2], 2, BODY_LO);
    // The cream belly, stepped so it reads as an oval from chest to lower belly.
    paint_front(&mut g, 18, 37, 4, 12, 1, TRIM);
    paint_front(&mut g, 20, 35, 12, 18, 1, TRIM);
    paint_front(&mut g, 22, 33, 18, 22, 1, TRIM);
    // Arms from the shoulders down to the belly, ending in dark hands.
    limb(
        &mut g,
        [CX - 14, CY - 4, 26],
        [CX - 8, CY - 16, 16],
        4,
        BODY,
    );
    limb(
        &mut g,
        [CX + 14, CY - 4, 26],
        [CX + 8, CY - 16, 16],
        4,
        BODY,
    );
    blob(&mut g, [CX - 8, CY - 18, 15], [4, 4, 4], 2, STEEL_LO);
    blob(&mut g, [CX + 8, CY - 18, 15], [4, 4, 4], 2, STEEL_LO);
    let mut claw = -1;
    while claw <= 1 {
        blob(&mut g, [CX - 8 + claw * 3, CY - 22, 14], [1, 1, 2], 2, INK);
        blob(&mut g, [CX + 8 + claw * 3, CY - 22, 14], [1, 1, 2], 2, INK);
        claw += 1;
    }
    // Three toes on each foot, dark at the tips.
    paint_front(&mut g, 21, 27, 0, 1, 1, INK);
    paint_front(&mut g, 28, 34, 0, 1, 1, INK);
    // The face: eyes wide apart and half shut over a green iris, then the laugh.
    paint_front(&mut g, 22, 25, 21, 23, 1, ACCENT);
    paint_front(&mut g, 30, 33, 21, 23, 1, ACCENT);
    paint_front(&mut g, 23, 24, 21, 22, 2, PUPIL);
    paint_front(&mut g, 31, 32, 21, 22, 2, PUPIL);
    paint_front(&mut g, 22, 25, 24, 24, 1, BODY_LO);
    paint_front(&mut g, 30, 33, 24, 24, 1, BODY_LO);
    paint_front(&mut g, 24, 31, 17, 20, 2, INK);
    paint_front(&mut g, 25, 30, 19, 19, 3, EYE);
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
    // Tabby bars across the forehead.
    paint_front(&mut g, 23, 24, 23, 26, 1, BODY_LO);
    paint_front(&mut g, 27, 28, 24, 27, 1, BODY_LO);
    paint_front(&mut g, 31, 32, 23, 26, 1, BODY_LO);
    // White muzzle, chin and chest.
    paint_front(&mut g, 22, 33, 11, 18, 1, TRIM);
    paint_front(&mut g, 24, 31, 8, 11, 1, TRIM);
    paint_front(&mut g, 22, 33, 3, 8, 1, TRIM);
    // Round dark eyes, a pink nose, and the hiss.
    paint_front(&mut g, 20, 23, 19, 21, 2, PUPIL);
    paint_front(&mut g, 32, 35, 19, 21, 2, PUPIL);
    paint_front(&mut g, 22, 22, 21, 21, 3, EYE);
    paint_front(&mut g, 33, 33, 21, 21, 3, EYE);
    paint_front(&mut g, 27, 28, 16, 17, 2, ACCENT);
    paint_front(&mut g, 24, 31, 11, 14, 2, INK);
    paint_front(&mut g, 26, 29, 11, 12, 3, ACCENT);
    paint_front(&mut g, 24, 24, 14, 14, 3, EYE);
    paint_front(&mut g, 31, 31, 14, 14, 3, EYE);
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
    // White muzzle and chest, green eyes, a pink nose.
    paint_front(&mut g, 24, 31, 8, 12, 1, TRIM);
    paint_front(&mut g, 25, 30, 3, 8, 1, TRIM);
    paint_front(&mut g, 21, 24, 13, 16, 1, GOLD);
    paint_front(&mut g, 31, 34, 13, 16, 1, GOLD);
    paint_front(&mut g, 22, 23, 14, 15, 1, PUPIL);
    paint_front(&mut g, 32, 33, 14, 15, 1, PUPIL);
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
    // Eyes sit on top of the head, a third of the way back from the snout.
    paint_top(&mut g, 21, 23, 11, 13, 1, PUPIL);
    paint_top(&mut g, 32, 34, 11, 13, 1, PUPIL);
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
    // The peak of fur on the crown.
    cone(&mut g, [CX, CY], [6, 5], [1, 1], 21, 26, BODY_LO);
    // The pale face runs from the brow to the chin; the cap stays above it.
    paint_front(&mut g, 23, 32, 9, 19, 1, TRIM);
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
    paint_front(&mut g, 24, 28, 11, 14, 1, BODY_HI);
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
    slots(Palette::new([248, 208, 60], [250, 244, 224], [70, 190, 80]))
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
