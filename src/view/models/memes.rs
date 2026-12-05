//! The meme cast: six internet-celebrity animals, sculpted from their
//! documented look rather than from any single picture.
//!
//! Every one is a normal-stage sculpt at one world unit per voxel, so it shares
//! the enemies' scale and the same sixteen-slot palette machinery.

use super::palette::{
    ACCENT, BODY, BODY_HI, BODY_LO, EYE, INK, PUPIL, SLOTS, TRIM, dark_bank, light_bank,
    outline_color, slots,
};
use super::sculpt::{
    CX, CY, Cells, Scratch, bands, blank, blob, cone, eyes, footprint_radius, limb, pack,
    paint_front, roof, voxel_model, window,
};
use crate::data::{EnemyId, EnemyLook};
use mirui_sprite_stack::{PreparedSpriteStack, SparseLevel};

/// Compile-time `EnemyId` to `EnemyLook` for the meme cast, mirroring
/// `foes::look` for the same reason: the data table is a `static`.
pub(super) const fn look(id: EnemyId) -> EnemyLook {
    match id {
        EnemyId::Hakimi => EnemyLook::Hakimi,
        EnemyId::MaoDie => EnemyLook::MaoDie,
        EnemyId::MilkFrog => EnemyLook::MilkFrog,
        EnemyId::Capybara => EnemyLook::Capybara,
        EnemyId::Malou => EnemyLook::Malou,
        EnemyId::Mambo => EnemyLook::Mambo,
        _ => EnemyLook::Chaser,
    }
}

/// Hakimi: the word means honey and is used for cats, so a kitten in honey
/// tones with a head bigger than its body.
const fn hakimi() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 4, 13], [15, 17, 11], 2, BODY);
    blob(&mut g, [CX, CY - 7, 27], [18, 15, 14], 2, BODY);
    cone(&mut g, [CX - 11, CY - 5], [6, 5], [1, 1], 19, 24, BODY_LO);
    cone(&mut g, [CX + 11, CY - 5], [6, 5], [1, 1], 19, 24, BODY_LO);
    limb(&mut g, [CX, CY + 15, 12], [CX + 5, CY + 21, 28], 3, BODY_LO);
    blob(&mut g, [CX - 9, CY - 11, 3], [4, 5, 3], 2, TRIM);
    blob(&mut g, [CX + 9, CY - 11, 3], [4, 5, 3], 2, TRIM);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 20, 3);
    paint_front(&mut g, 25, 30, 3, 8, 1, TRIM);
    paint_front(&mut g, 25, 30, 9, 11, 1, TRIM);
    eyes(&mut g, 13, 3, 4, 4, 1);
    paint_front(&mut g, 27, 28, 11, 11, 2, ACCENT);
    paint_front(&mut g, 26, 29, 9, 9, 1, INK);
    g
}

/// Round-head Cat Dad: an orange stray with a white face, two yellow dots
/// beside the mouth and eyes it never opens. The flattened ears are the pose it
/// makes when it is angry.
const fn mao_die() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 4, 19], [30, 30, 17], 2, BODY);
    blob(&mut g, [CX, CY - 8, 36], [27, 23, 19], 2, BODY);
    limb(
        &mut g,
        [CX - 20, CY - 4, 50],
        [CX - 38, CY + 6, 44],
        6,
        BODY_LO,
    );
    limb(
        &mut g,
        [CX + 20, CY - 4, 50],
        [CX + 38, CY + 6, 44],
        6,
        BODY_LO,
    );
    blob(&mut g, [CX - 18, CY - 14, 5], [8, 8, 5], 2, BODY_LO);
    blob(&mut g, [CX + 18, CY - 14, 5], [8, 8, 5], 2, BODY_LO);
    blob(&mut g, [CX - 18, CY + 22, 5], [8, 8, 5], 2, BODY_LO);
    blob(&mut g, [CX + 18, CY + 22, 5], [8, 8, 5], 2, BODY_LO);
    limb(
        &mut g,
        [CX, CY + 32, 16],
        [CX + 12, CY + 40, 34],
        5,
        BODY_LO,
    );
    bands(&mut g, BODY, BODY_HI, BODY_LO, 24, 4);
    paint_front(&mut g, 19, 36, 9, 22, 1, TRIM);
    paint_front(&mut g, 23, 24, 10, 11, 2, ACCENT);
    paint_front(&mut g, 31, 32, 10, 11, 2, ACCENT);
    paint_front(&mut g, 21, 25, 18, 18, 2, INK);
    paint_front(&mut g, 30, 34, 18, 18, 2, INK);
    paint_front(&mut g, 26, 29, 8, 9, 1, INK);
    g
}

/// Milk Frog: yellow, squat, and staring out of two round eyes whose whites
/// are green.
const fn milk_frog() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 2, 15], [24, 26, 13], 2, BODY);
    blob(&mut g, [CX - 16, CY - 12, 28], [12, 11, 11], 2, BODY);
    blob(&mut g, [CX + 16, CY - 12, 28], [12, 11, 11], 2, BODY);
    limb(
        &mut g,
        [CX - 14, CY - 14, 12],
        [CX - 16, CY - 20, 3],
        4,
        BODY_LO,
    );
    limb(
        &mut g,
        [CX + 14, CY - 14, 12],
        [CX + 16, CY - 20, 3],
        4,
        BODY_LO,
    );
    blob(&mut g, [CX - 24, CY + 12, 6], [8, 12, 6], 2, BODY_LO);
    blob(&mut g, [CX + 24, CY + 12, 6], [8, 12, 6], 2, BODY_LO);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 12, 3);
    paint_front(&mut g, 17, 25, 10, 17, 1, ACCENT);
    paint_front(&mut g, 30, 38, 10, 17, 1, ACCENT);
    paint_front(&mut g, 19, 23, 12, 15, 2, PUPIL);
    paint_front(&mut g, 32, 36, 12, 15, 2, PUPIL);
    paint_front(&mut g, 17, 38, 5, 6, 1, INK);
    g
}

/// Capybara: a barrel of an animal with a blunt head, ears and eyes set high
/// and a paler belly.
const fn capybara() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 6, 21], [32, 34, 19], 4, BODY);
    blob(&mut g, [CX, CY - 24, 31], [21, 22, 17], 4, BODY);
    blob(&mut g, [CX - 13, CY - 16, 47], [5, 4, 5], 2, BODY_LO);
    blob(&mut g, [CX + 13, CY - 16, 47], [5, 4, 5], 2, BODY_LO);
    blob(&mut g, [CX - 20, CY - 16, 5], [8, 8, 5], 2, BODY_LO);
    blob(&mut g, [CX + 20, CY - 16, 5], [8, 8, 5], 2, BODY_LO);
    blob(&mut g, [CX - 20, CY + 26, 5], [8, 8, 5], 2, BODY_LO);
    blob(&mut g, [CX + 20, CY + 26, 5], [8, 8, 5], 2, BODY_LO);
    bands(&mut g, BODY, BODY_HI, TRIM, 14, 6);
    eyes(&mut g, 19, 4, 3, 2, 1);
    paint_front(&mut g, 23, 32, 10, 14, 1, ACCENT);
    paint_front(&mut g, 26, 27, 13, 13, 2, INK);
    paint_front(&mut g, 28, 29, 13, 13, 2, INK);
    g
}

/// Malou: a small monkey with a pale face mask, ears wide on the head, arms
/// that hang to the ground and a curled tail.
const fn malou() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 3, 15], [12, 12, 13], 2, BODY);
    blob(&mut g, [CX, CY - 2, 32], [16, 14, 13], 2, BODY);
    blob(&mut g, [CX - 18, CY, 30], [5, 3, 7], 2, BODY_LO);
    blob(&mut g, [CX + 18, CY, 30], [5, 3, 7], 2, BODY_LO);
    limb(&mut g, [CX - 13, CY, 24], [CX - 20, CY - 6, 5], 3, BODY);
    limb(&mut g, [CX + 13, CY, 24], [CX + 20, CY - 6, 5], 3, BODY);
    blob(&mut g, [CX - 6, CY + 4, 4], [5, 5, 4], 2, BODY_LO);
    blob(&mut g, [CX + 6, CY + 4, 4], [5, 5, 4], 2, BODY_LO);
    limb(
        &mut g,
        [CX, CY + 13, 10],
        [CX + 11, CY + 21, 24],
        2,
        BODY_LO,
    );
    limb(
        &mut g,
        [CX + 11, CY + 21, 24],
        [CX + 4, CY + 22, 32],
        2,
        BODY_LO,
    );
    bands(&mut g, BODY, BODY_HI, BODY_LO, 18, 3);
    paint_front(&mut g, 22, 33, 10, 18, 1, TRIM);
    eyes(&mut g, 14, 2, 3, 3, 2);
    paint_front(&mut g, 25, 30, 11, 11, 2, INK);
    g
}

/// Mambo, the sunfish: its broad side faces the camera, a tall flat disc with a
/// fin above and below and a stubby lobe where a tail would be. Dark back, pale
/// belly.
const fn mambo() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 34], [27, 7, 24], 2, BODY);
    blob(&mut g, [CX + 30, CY, 34], [8, 4, 13], 2, BODY_LO);
    cone(&mut g, [CX + 6, CY], [12, 4], [2, 2], 27, 31, BODY_LO);
    cone(&mut g, [CX + 6, CY], [2, 2], [12, 4], 2, 7, BODY_LO);
    bands(&mut g, BODY, BODY_LO, TRIM, 26, 10);
    paint_front(&mut g, 24, 29, 13, 17, 1, BODY_HI);
    paint_front(&mut g, 17, 19, 22, 24, 1, EYE);
    paint_front(&mut g, 18, 19, 23, 24, 2, PUPIL);
    paint_front(&mut g, 15, 17, 16, 17, 1, INK);
    g
}

voxel_model!(
    HAKIMI,
    hakimi(),
    256,
    slots(look(EnemyId::Hakimi).palette())
);
voxel_model!(
    MAO_DIE,
    mao_die(),
    256,
    slots(look(EnemyId::MaoDie).palette())
);
voxel_model!(
    MILK_FROG,
    milk_frog(),
    256,
    slots(look(EnemyId::MilkFrog).palette())
);
voxel_model!(
    CAPYBARA,
    capybara(),
    256,
    slots(look(EnemyId::Capybara).palette())
);
voxel_model!(MALOU, malou(), 256, slots(look(EnemyId::Malou).palette()));
voxel_model!(MAMBO, mambo(), 256, slots(look(EnemyId::Mambo).palette()));
