//! The roster cast: eight new protagonists, twenty-four mobs and five bosses.
//!
//! Every entry is its own sculpt on the same sixteen-slot palette and the same
//! one-world-unit voxel as the rest of the cast, so the roster reads as part of
//! the same game. The briefs live in `crate::data::roster`; the palettes are
//! spelled out here because a brief names materials, not three colours.
//!
//! Bosses are either hand-sculpted directly on a tall `BossScratch` (`56×56×60`)
//! or resampled to towering upright proportions (`52..56` layers tall) so every
//! boss stands tall and imposing in both 3D Third-Person and Top-Down views.

use super::palette::{
    ACCENT, ACCENT_HI, BODY, BODY_HI, BODY_LO, BONE, EMBER, EYE, GLOW, GOLD, INK, PUPIL, STEEL,
    STEEL_LO, TRIM, TRIM_HI, kun_idol_palette, milk_frog_palette, slots,
};
use super::sculpt::{
    BossScratch, CX, CY, Scratch, bands, blank, blob, block, boss_blank, carve, cone, cyl, eyes,
    face_plane, front_of, limb, paint_at, paint_back, paint_front, paint_top, put, resample_boxed,
    ring, voxel_model, voxel_model_boxed, window,
};
use crate::data::Palette;

// ---------------------------------------------------------------- heroes ---

/// Intern: an oversized hoodie that hangs past the hips with the hood bunched
/// behind the neck, a lanyard badge on the chest, dark rings under the eyes and
/// a laptop held in front like a shield.
const fn intern() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 16], [25, 21, 16], 4, BODY);
    blob(&mut g, [CX, CY + 15, 33], [18, 9, 9], 2, BODY_LO);
    blob(&mut g, [CX, CY - 1, 43], [14, 13, 12], 2, BONE);
    blob(&mut g, [CX, CY + 3, 50], [15, 14, 8], 2, TRIM);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 12, 2);
    paint_front(&mut g, 22, 33, 3, 6, 1, BODY_LO);
    // The face: tired eyes with dark rings under them and a flat mouth.
    eyes(&mut g, 21, 3, 3, 3, 1);
    paint_front(&mut g, 21, 24, 19, 20, 1, INK);
    paint_front(&mut g, 31, 34, 19, 20, 1, INK);
    paint_front(&mut g, 26, 29, 17, 17, 1, INK);
    // The lanyard: two straps from the collar down to a badge.
    paint_front(&mut g, 24, 24, 12, 16, 1, ACCENT);
    paint_front(&mut g, 31, 31, 12, 16, 1, ACCENT);
    paint_front(&mut g, 25, 25, 11, 11, 1, ACCENT);
    paint_front(&mut g, 30, 30, 11, 11, 1, ACCENT);
    paint_front(&mut g, 26, 29, 7, 11, 2, EYE);
    paint_front(&mut g, 26, 29, 10, 10, 2, TRIM);
    // The laptop, held in front like a shield.
    block(&mut g, [18, 13, 1], [37, 17, 12], STEEL);
    block(&mut g, [19, 12, 2], [36, 13, 11], STEEL_LO);
    put(&mut g, 27, 12, 6, GLOW);
    put(&mut g, 28, 12, 6, GLOW);
    g
}

/// Overtime Monk: a bald head over a grey robe that bells to the floor, coffee
/// beans strung as prayer beads and a glowing keyboard for a halo.
const fn overtime_monk() -> Scratch {
    let mut g = blank();
    cone(&mut g, [CX, CY], [26, 22], [15, 13], 0, 15, BODY);
    blob(&mut g, [CX, CY, 32], [17, 15, 10], 2, BODY);
    blob(&mut g, [CX, CY - 1, 43], [12, 12, 10], 2, BONE);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 12, 2);
    paint_front(&mut g, 16, 39, 9, 11, 1, TRIM);
    paint_front(&mut g, 27, 29, 2, 9, 1, BODY_LO);
    // Prayer beads: a ring of beans round the neck with one string hanging.
    ring(&mut g, [CX, CY - 2], [13, 11], [16, 14], 15, 16, TRIM);
    paint_front(&mut g, 27, 28, 13, 14, 1, TRIM);
    paint_front(&mut g, 27, 28, 11, 12, 1, TRIM);
    // The face: closed eyes and a calm mouth.
    paint_front(&mut g, 22, 24, 22, 22, 1, INK);
    paint_front(&mut g, 31, 33, 22, 22, 1, INK);
    paint_front(&mut g, 26, 29, 19, 19, 1, INK);
    // The halo: a ring of keys floating clear of the crown.
    ring(&mut g, [CX, CY], [12, 12], [18, 18], 29, 29, GLOW);
    let mut key = 0;
    while key < 4 {
        put(&mut g, 24 + key * 3, 20, 29, EYE);
        key += 1;
    }
    g
}

/// Burnout: an ash-grey figure slumped forward from the hips, ember cracks
/// running through the skin and smoke trailing off the shoulders.
const fn burnout() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY + 3, 12], [18, 16, 12], 2, BODY);
    limb(&mut g, [CX, CY + 3, 22], [CX, CY - 8, 36], 12, BODY);
    blob(&mut g, [CX, CY - 14, 44], [15, 14, 11], 2, BODY);
    limb(
        &mut g,
        [CX - 14, CY - 6, 34],
        [CX - 16, CY - 14, 12],
        4,
        BODY_LO,
    );
    limb(
        &mut g,
        [CX + 14, CY - 6, 34],
        [CX + 16, CY - 14, 12],
        4,
        BODY_LO,
    );
    bands(&mut g, BODY, BODY_HI, BODY_LO, 18, 3);
    // Ember cracks: jagged seams down the chest and across the brow.
    paint_front(&mut g, 24, 25, 8, 12, 1, EMBER);
    paint_front(&mut g, 26, 27, 12, 16, 1, EMBER);
    paint_front(&mut g, 28, 29, 16, 19, 1, EMBER);
    paint_front(&mut g, 31, 32, 10, 14, 1, EMBER);
    paint_front(&mut g, 22, 23, 20, 23, 1, EMBER);
    // The face: hollow eyes, a mouth that has given up.
    paint_front(&mut g, 22, 24, 24, 25, 1, INK);
    paint_front(&mut g, 31, 33, 24, 25, 1, INK);
    paint_front(&mut g, 26, 29, 21, 21, 1, INK);
    // Smoke trailing behind the shoulders.
    blob(&mut g, [CX + 5, CY + 15, 44], [9, 8, 8], 2, STEEL_LO);
    blob(&mut g, [CX + 12, CY + 20, 55], [7, 6, 6], 2, STEEL);
    blob(&mut g, [CX + 4, CY + 24, 61], [4, 4, 3], 2, STEEL);
    g
}

/// Night Owl: a compact perched body under a feathered hood with ear tufts,
/// huge round glasses on a pale face disc and a moon-pale cape down the back.
const fn night_owl() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 15], [19, 17, 14], 2, BODY);
    blob(&mut g, [CX - 8, CY - 3, 3], [5, 6, 3], 2, GOLD);
    blob(&mut g, [CX + 8, CY - 3, 3], [5, 6, 3], 2, GOLD);
    // The cape: a pale shell over the shoulders and down the back.
    blob(&mut g, [CX, CY + 9, 22], [24, 14, 20], 2, TRIM);
    // The hood, with the two tufts an owl's ears make.
    blob(&mut g, [CX, CY, 43], [18, 17, 14], 2, BODY);
    cone(&mut g, [CX - 13, CY + 3], [6, 5], [1, 1], 26, 31, BODY);
    cone(&mut g, [CX + 13, CY + 3], [6, 5], [1, 1], 26, 31, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 14, 3);
    // The pale face disc inside the hood.
    paint_front(&mut g, 20, 35, 16, 26, 1, TRIM);
    // Huge round glasses: a gold rim, a white lens, a dark pupil.
    paint_front(&mut g, 19, 26, 17, 24, 2, GOLD);
    paint_front(&mut g, 29, 36, 17, 24, 2, GOLD);
    paint_front(&mut g, 20, 25, 18, 23, 2, EYE);
    paint_front(&mut g, 30, 35, 18, 23, 2, EYE);
    paint_front(&mut g, 22, 23, 19, 21, 3, PUPIL);
    paint_front(&mut g, 32, 33, 19, 21, 3, PUPIL);
    // The beak.
    paint_front(&mut g, 27, 28, 18, 20, 2, ACCENT);
    // Feather barring across the chest.
    paint_front(&mut g, 22, 25, 9, 10, 1, BODY_LO);
    paint_front(&mut g, 30, 33, 9, 10, 1, BODY_LO);
    paint_front(&mut g, 26, 29, 6, 7, 1, BODY_LO);
    g
}

/// Rubber Duck: a bath robe with a collar and a belt, and a yellow duck-head
/// helm with an orange bill for a visor.
const fn rubber_duck() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 15], [22, 20, 15], 2, TRIM);
    blob(&mut g, [CX, CY, 43], [21, 20, 15], 2, BODY);
    // The bill: a wide flat wedge pushed out in front of the helm.
    blob(&mut g, [CX, CY - 20, 39], [14, 10, 5], 2, ACCENT);
    bands(&mut g, TRIM, TRIM_HI, TRIM, 12, 2);
    // The robe's collar and belt.
    paint_front(&mut g, 24, 31, 12, 15, 1, BODY_LO);
    paint_front(&mut g, 16, 39, 7, 8, 1, BODY_LO);
    // The eyes: black beads with a white glint.
    paint_front(&mut g, 20, 22, 23, 25, 2, PUPIL);
    paint_front(&mut g, 33, 35, 23, 25, 2, PUPIL);
    paint_front(&mut g, 20, 20, 25, 25, 3, EYE);
    paint_front(&mut g, 33, 33, 25, 25, 3, EYE);
    // The bill's seam.
    paint_front(&mut g, 22, 33, 18, 18, 1, INK);
    // Sleeves: two stubby arms in robe cloth with yellow hands.
    limb(
        &mut g,
        [CX - 21, CY - 2, 22],
        [CX - 24, CY - 8, 10],
        4,
        TRIM,
    );
    limb(
        &mut g,
        [CX + 21, CY - 2, 22],
        [CX + 24, CY - 8, 10],
        4,
        TRIM,
    );
    blob(&mut g, [CX - 24, CY - 9, 9], [4, 4, 4], 2, BODY);
    blob(&mut g, [CX + 24, CY - 9, 9], [4, 4, 4], 2, BODY);
    g
}

/// Stack Frame: three boxy frames stacked with a dark gap between them, one
/// mono-eye in the top frame and arms that end in pointer arrowheads.
const fn stack_frame() -> Scratch {
    let mut g = blank();
    block(&mut g, [17, 19, 0], [38, 37, 6], BODY);
    block(&mut g, [19, 20, 8], [36, 36, 14], BODY_HI);
    block(&mut g, [17, 19, 16], [38, 37, 26], BODY);
    block(&mut g, [18, 20, 7], [37, 36, 7], TRIM);
    block(&mut g, [18, 20, 15], [37, 36, 15], TRIM);
    // The mono-eye.
    paint_front(&mut g, 23, 32, 18, 24, 1, EYE);
    paint_front(&mut g, 25, 30, 19, 23, 2, PUPIL);
    paint_front(&mut g, 26, 27, 21, 22, 3, GLOW);
    // Frame markers down the left edge of each frame.
    paint_front(&mut g, 19, 20, 3, 4, 1, ACCENT);
    paint_front(&mut g, 21, 22, 10, 11, 1, ACCENT);
    paint_front(&mut g, 19, 20, 20, 21, 1, ACCENT);
    // Pointer-arrow arms: a shaft with an arrowhead, one raised, one lowered.
    limb(&mut g, [CX - 20, CY, 22], [CX - 25, CY - 2, 16], 3, TRIM);
    block(&mut g, [12, 25, 12], [16, 29, 18], TRIM_HI);
    block(&mut g, [10, 26, 13], [12, 28, 17], TRIM_HI);
    limb(&mut g, [CX + 20, CY, 22], [CX + 25, CY - 2, 28], 3, TRIM);
    block(&mut g, [39, 25, 26], [43, 29, 32], TRIM_HI);
    block(&mut g, [43, 26, 27], [45, 28, 31], TRIM_HI);
    g
}

/// Null Pointer: a hollow shell with a void-black core showing through the
/// front, floating over a dangling arrow tail.
const fn null_pointer() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 34], [21, 19, 19], 2, BODY);
    // Hollow the shell and put the void inside it.
    carve(&mut g, [20, 21, 10], [35, 34, 22]);
    blob(&mut g, [CX, CY, 34], [10, 9, 10], 2, ACCENT);
    // A window in the front wall so the core shows.
    carve(&mut g, [21, 14, 12], [34, 21, 21]);
    // The dangling arrow tail: a shaft that sags behind the body, ending in a
    // arrowhead that points down.
    limb(&mut g, [CX, CY + 2, 16], [CX + 3, CY + 4, 7], 3, BODY_LO);
    block(&mut g, [26, 28, 3], [34, 36, 6], BODY_LO);
    block(&mut g, [28, 29, 0], [32, 35, 3], BODY_LO);
    // The shell's rim catches the light.
    paint_front(&mut g, 22, 33, 21, 21, 1, BODY_HI);
    // Two pale eyes on the shell above the window.
    paint_front(&mut g, 22, 24, 23, 25, 1, EYE);
    paint_front(&mut g, 31, 33, 23, 25, 1, EYE);
    paint_front(&mut g, 23, 23, 24, 24, 2, PUPIL);
    paint_front(&mut g, 32, 32, 24, 24, 2, PUPIL);
    g
}

/// Garbage Collector: a green hazmat suit with a hood and a wide visor, a bin
/// strapped to the back and one arm that ends in a sweeper brush.
const fn garbage_collector() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 16], [22, 19, 16], 4, BODY);
    blob(&mut g, [CX, CY, 44], [17, 16, 13], 2, BODY);
    // The bin on the back, with a lid.
    block(&mut g, [19, 33, 3], [36, 40, 21], TRIM);
    block(&mut g, [18, 32, 21], [37, 41, 23], STEEL_LO);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 13, 2);
    // The visor: dark glass with a bright band across it.
    paint_front(&mut g, 19, 36, 19, 25, 1, STEEL_LO);
    paint_front(&mut g, 20, 35, 23, 24, 2, STEEL);
    // The hazard stripe across the chest.
    paint_front(&mut g, 17, 38, 9, 10, 1, ACCENT);
    // The sweeper arm: a pole from the shoulder down to a wide brush.
    limb(&mut g, [CX + 20, CY, 28], [CX + 24, CY - 8, 12], 3, BODY_LO);
    block(&mut g, [36, 20, 0], [43, 28, 5], ACCENT);
    block(&mut g, [36, 20, 5], [43, 28, 6], TRIM);
    // The other arm hangs at the side.
    limb(&mut g, [CX - 21, CY, 28], [CX - 24, CY - 4, 12], 4, BODY_LO);
    g
}

// ------------------------------------------------------------------ mobs ---

/// Deadline: a clock face on two running legs, its hands crossing the dial as
/// scythe blades.
const fn deadline() -> Scratch {
    let mut g = blank();
    // The dial: a rimmed disc facing the camera.
    blob(&mut g, [CX, CY + 2, 27], [22, 5, 22], 2, TRIM);
    blob(&mut g, [CX, CY - 2, 27], [18, 5, 18], 2, BONE);
    // The hands: two blades crossing at the hub.
    limb(&mut g, [CX, CY - 8, 27], [CX - 11, CY - 8, 37], 2, INK);
    limb(&mut g, [CX - 11, CY - 8, 37], [CX - 17, CY - 8, 33], 2, INK);
    limb(&mut g, [CX, CY - 8, 27], [CX + 12, CY - 8, 20], 2, INK);
    limb(&mut g, [CX + 12, CY - 8, 20], [CX + 17, CY - 8, 24], 2, INK);
    blob(&mut g, [CX, CY - 9, 27], [3, 2, 3], 2, ACCENT);
    // Running legs: one forward, one kicked back.
    limb(&mut g, [CX - 7, CY, 8], [CX - 10, CY - 6, 1], 4, TRIM);
    limb(&mut g, [CX + 7, CY, 8], [CX + 12, CY + 8, 3], 4, TRIM);
    // The alarm bell on top.
    blob(&mut g, [CX, CY, 51], [7, 6, 4], 2, ACCENT);
    g
}

/// Meeting: a heap of office chairs, seats and backs piled at odd angles, with
/// one mouth that never stops talking.
const fn meeting() -> Scratch {
    let mut g = blank();
    // One chair upright, one tipped onto its back, one lying across the top.
    block(&mut g, [13, 22, 0], [24, 32, 4], TRIM);
    block(&mut g, [13, 30, 4], [24, 32, 14], TRIM_HI);
    block(&mut g, [30, 20, 0], [40, 30, 4], ACCENT);
    block(&mut g, [38, 20, 4], [40, 30, 14], ACCENT_HI);
    block(&mut g, [18, 22, 14], [34, 30, 18], BODY);
    block(&mut g, [18, 22, 18], [22, 30, 26], BODY_HI);
    // The one talking mouth, right in the middle of the pile.
    paint_front(&mut g, 21, 34, 5, 12, 2, INK);
    paint_front(&mut g, 23, 32, 5, 7, 3, ACCENT);
    paint_front(&mut g, 22, 33, 11, 12, 3, EYE);
    // Two eyes above it.
    paint_front(&mut g, 22, 24, 14, 16, 2, EYE);
    paint_front(&mut g, 31, 33, 14, 16, 2, EYE);
    paint_front(&mut g, 23, 23, 15, 15, 3, PUPIL);
    paint_front(&mut g, 32, 32, 15, 15, 3, PUPIL);
    g
}

/// Inbox: an envelope for a body with its flap for a brow, paper overflowing
/// out of the top like hair and two stamps for feet.
const fn inbox() -> Scratch {
    let mut g = blank();
    block(&mut g, [15, 21, 3], [40, 34, 19], BONE);
    // The flap: a V of darker paper across the top front.
    paint_front(&mut g, 16, 27, 16, 19, 1, TRIM);
    paint_front(&mut g, 28, 39, 16, 19, 1, TRIM);
    paint_front(&mut g, 18, 26, 14, 16, 1, TRIM);
    paint_front(&mut g, 29, 37, 14, 16, 1, TRIM);
    paint_front(&mut g, 21, 34, 12, 14, 1, TRIM);
    // The seal.
    paint_front(&mut g, 26, 29, 11, 13, 2, ACCENT);
    // Paper hair: sheets standing out of the top at different heights.
    block(&mut g, [17, 23, 19], [23, 25, 27], EYE);
    block(&mut g, [25, 25, 19], [32, 27, 29], EYE);
    block(&mut g, [34, 23, 19], [39, 25, 25], EYE);
    // Feet: two stubby stamps.
    block(&mut g, [19, 24, 0], [24, 30, 3], TRIM);
    block(&mut g, [31, 24, 0], [36, 30, 3], TRIM);
    // The face sits under the flap.
    paint_front(&mut g, 21, 23, 6, 8, 1, PUPIL);
    paint_front(&mut g, 32, 34, 6, 8, 1, PUPIL);
    paint_front(&mut g, 26, 29, 4, 4, 1, INK);
    g
}

/// Ticket: a tall slip of paper with a torn bottom edge, a barcode for a face
/// and a perforation where the stub tears off.
const fn ticket() -> Scratch {
    let mut g = blank();
    block(&mut g, [19, 24, 3], [36, 29, 27], BONE);
    // The torn bottom edge.
    carve(&mut g, [19, 24, 3], [21, 29, 3]);
    carve(&mut g, [24, 24, 3], [26, 29, 3]);
    carve(&mut g, [29, 24, 3], [31, 29, 3]);
    carve(&mut g, [34, 24, 3], [36, 29, 3]);
    // The perforation.
    paint_front(&mut g, 19, 36, 9, 9, 1, TRIM);
    // The barcode face: stripes of uneven width.
    paint_front(&mut g, 21, 21, 14, 22, 1, INK);
    paint_front(&mut g, 23, 24, 14, 22, 1, INK);
    paint_front(&mut g, 26, 26, 14, 22, 1, INK);
    paint_front(&mut g, 28, 30, 14, 22, 1, INK);
    paint_front(&mut g, 32, 32, 14, 22, 1, INK);
    paint_front(&mut g, 34, 34, 14, 22, 1, INK);
    // Two eyes above the barcode.
    paint_front(&mut g, 22, 24, 24, 25, 1, PUPIL);
    paint_front(&mut g, 31, 33, 24, 25, 1, PUPIL);
    // Arms: two paper stubs.
    limb(&mut g, [CX - 18, CY, 14], [CX - 22, CY - 2, 20], 3, BONE);
    limb(&mut g, [CX + 18, CY, 14], [CX + 22, CY - 2, 20], 3, BONE);
    g
}

/// Ping: a small emitter dome on a post with two rings spreading out from it.
const fn ping() -> Scratch {
    let mut g = blank();
    block(&mut g, [26, 26, 0], [29, 29, 4], STEEL_LO);
    blob(&mut g, [CX, CY, 12], [7, 7, 7], 2, STEEL);
    // The eye on the dome.
    paint_front(&mut g, 26, 29, 6, 8, 1, EYE);
    paint_front(&mut g, 27, 28, 6, 7, 2, PUPIL);
    // The rings, spreading outward and dropping as they go.
    ring(&mut g, [CX, CY], [10, 10], [12, 12], 2, 3, GLOW);
    ring(&mut g, [CX, CY], [15, 15], [17, 17], 2, 3, GLOW);
    ring(&mut g, [CX, CY], [20, 20], [22, 22], 2, 3, GLOW);
    g
}

/// Lag: a cube that stutters, two ghost copies of itself trailing behind.
const fn lag() -> Scratch {
    let mut g = blank();
    block(&mut g, [18, 18, 3], [33, 33, 18], BODY);
    block(&mut g, [20, 33, 5], [34, 37, 20], BODY_HI);
    block(&mut g, [22, 38, 7], [34, 40, 21], TRIM_HI);
    // Little legs under the cube.
    block(&mut g, [20, 22, 0], [23, 26, 3], TRIM);
    block(&mut g, [28, 22, 0], [31, 26, 3], TRIM);
    // The face: a blank stare and a flat mouth.
    paint_front(&mut g, 21, 24, 11, 14, 1, EYE);
    paint_front(&mut g, 27, 30, 11, 14, 1, EYE);
    paint_front(&mut g, 22, 23, 12, 13, 2, PUPIL);
    paint_front(&mut g, 28, 29, 12, 13, 2, PUPIL);
    paint_front(&mut g, 23, 28, 7, 7, 1, INK);
    // A loading bar across the brow: the lag made visible.
    paint_front(&mut g, 20, 31, 16, 16, 1, INK);
    paint_front(&mut g, 20, 25, 16, 16, 2, GLOW);
    g
}

/// Cache: a boxy hoarder with a crate on its back, another balanced on its
/// head and a third hugged in front.
const fn cache() -> Scratch {
    let mut g = blank();
    block(&mut g, [16, 20, 0], [39, 36, 15], BODY);
    block(&mut g, [15, 33, 3], [27, 42, 14], TRIM);
    block(&mut g, [29, 33, 6], [41, 42, 17], ACCENT);
    block(&mut g, [21, 32, 17], [34, 41, 27], TRIM_HI);
    // Crate straps.
    paint_front(&mut g, 21, 21, 18, 26, 1, INK);
    paint_front(&mut g, 34, 34, 18, 26, 1, INK);
    // The crate in front.
    block(&mut g, [21, 14, 2], [34, 20, 10], ACCENT_HI);
    paint_front(&mut g, 27, 27, 3, 9, 1, INK);
    // The face, squeezed between the crates.
    paint_front(&mut g, 22, 24, 12, 14, 1, EYE);
    paint_front(&mut g, 31, 33, 12, 14, 1, EYE);
    paint_front(&mut g, 23, 23, 13, 13, 2, PUPIL);
    paint_front(&mut g, 32, 32, 13, 13, 2, PUPIL);
    g
}

/// Leak: a pipe elbow with flanges for shoulders and an open spout for a
/// mouth, dripping into the puddle it stands in.
const fn leak() -> Scratch {
    let mut g = blank();
    cyl(&mut g, 2, [CX, CY], 11, 3, 17, STEEL);
    cyl(&mut g, 0, [CY, 30], 11, 20, 34, STEEL);
    // The flanges.
    cyl(&mut g, 2, [CX, CY], 14, 3, 4, STEEL_LO);
    cyl(&mut g, 2, [CX, CY], 14, 15, 16, STEEL_LO);
    // The open mouth of the spout, dark inside.
    cyl(&mut g, 0, [CY, 30], 8, 33, 35, INK);
    // The eye on the elbow.
    paint_front(&mut g, 22, 24, 12, 14, 1, EYE);
    paint_front(&mut g, 23, 23, 13, 13, 2, PUPIL);
    // The drips.
    blob(&mut g, [CX + 16, CY, 8], [3, 3, 4], 2, GLOW);
    blob(&mut g, [CX + 16, CY, 18], [2, 2, 3], 2, GLOW);
    // The puddle it stands in.
    blob(&mut g, [CX, CY, 1], [24, 20, 2], 2, GLOW);
    g
}

/// Fragment: a cluster of angular shards that never quite reassemble, the
/// biggest one carrying a single eye.
const fn fragment() -> Scratch {
    let mut g = blank();
    limb(&mut g, [CX - 8, CY, 3], [CX - 4, CY - 2, 30], 6, BODY);
    limb(
        &mut g,
        [CX + 8, CY - 3, 5],
        [CX + 14, CY + 3, 26],
        5,
        BODY_HI,
    );
    limb(&mut g, [CX - 2, CY + 6, 2], [CX + 6, CY + 9, 18], 5, TRIM);
    limb(
        &mut g,
        [CX + 14, CY + 4, 2],
        [CX + 18, CY + 6, 12],
        4,
        BODY_LO,
    );
    limb(
        &mut g,
        [CX - 14, CY + 4, 4],
        [CX - 18, CY + 6, 16],
        4,
        BODY_LO,
    );
    // Angular tips.
    block(&mut g, [24, 26, 29], [26, 28, 31], BODY_HI);
    block(&mut g, [36, 26, 25], [38, 28, 27], BODY);
    // The eye on the biggest shard.
    paint_front(&mut g, 22, 25, 14, 17, 1, EYE);
    paint_front(&mut g, 23, 24, 15, 16, 2, PUPIL);
    // A crack of light between the shards.
    paint_front(&mut g, 27, 28, 10, 13, 1, GLOW);
    g
}

/// Daemon: a horned imp that runs in the background, carrying a lantern on a
/// short pole.
const fn daemon() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 13], [15, 14, 13], 2, BODY);
    blob(&mut g, [CX, CY - 2, 35], [15, 13, 11], 2, BODY);
    cone(&mut g, [CX - 10, CY], [4, 4], [1, 1], 22, 27, BONE);
    cone(&mut g, [CX + 10, CY], [4, 4], [1, 1], 22, 27, BONE);
    // A tail curling up behind.
    limb(&mut g, [CX, CY + 11, 10], [CX + 6, CY + 14, 18], 3, BODY_LO);
    limb(
        &mut g,
        [CX + 6, CY + 14, 18],
        [CX + 3, CY + 14, 27],
        2,
        BODY_LO,
    );
    bands(&mut g, BODY, BODY_HI, BODY_LO, 14, 2);
    // Glowing eyes and a grin.
    paint_front(&mut g, 22, 24, 17, 19, 1, GLOW);
    paint_front(&mut g, 31, 33, 17, 19, 1, GLOW);
    paint_front(&mut g, 24, 31, 14, 14, 1, INK);
    // The lantern: a pole, a frame and a glowing pane.
    limb(
        &mut g,
        [CX + 14, CY - 4, 22],
        [CX + 18, CY - 8, 29],
        2,
        STEEL_LO,
    );
    block(&mut g, [31, 20, 17], [37, 25, 25], GLOW);
    block(&mut g, [30, 19, 25], [38, 26, 26], STEEL);
    block(&mut g, [30, 19, 16], [38, 26, 17], STEEL);
    g
}

/// Zombie Proc: a grey husk with X eyes and both arms out in front, dragging
/// the leash its parent process left on its collar.
const fn zombie_proc() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 13], [17, 14, 13], 2, BODY);
    blob(&mut g, [CX, CY - 3, 35], [14, 13, 11], 2, BODY_HI);
    limb(
        &mut g,
        [CX - 14, CY - 6, 25],
        [CX - 16, CY - 22, 23],
        4,
        BODY,
    );
    limb(
        &mut g,
        [CX + 14, CY - 6, 25],
        [CX + 16, CY - 22, 23],
        4,
        BODY,
    );
    bands(&mut g, BODY, BODY_HI, BODY_LO, 12, 2);
    // X eyes.
    paint_front(&mut g, 21, 23, 18, 20, 1, INK);
    paint_front(&mut g, 23, 24, 19, 19, 1, INK);
    paint_front(&mut g, 24, 26, 18, 18, 1, INK);
    paint_front(&mut g, 21, 23, 20, 20, 1, INK);
    paint_front(&mut g, 24, 26, 20, 20, 1, INK);
    paint_front(&mut g, 29, 31, 18, 20, 1, INK);
    paint_front(&mut g, 31, 32, 19, 19, 1, INK);
    paint_front(&mut g, 32, 34, 18, 18, 1, INK);
    paint_front(&mut g, 29, 31, 20, 20, 1, INK);
    paint_front(&mut g, 32, 34, 20, 20, 1, INK);
    // A slack mouth.
    paint_front(&mut g, 25, 30, 14, 14, 1, INK);
    // The collar and the leash trailing up and back.
    ring(&mut g, [CX, CY - 2], [11, 10], [14, 13], 11, 12, ACCENT);
    limb(&mut g, [CX, CY + 12, 24], [CX + 8, CY + 20, 34], 2, STEEL);
    limb(
        &mut g,
        [CX + 8, CY + 20, 34],
        [CX + 4, CY + 22, 42],
        2,
        STEEL,
    );
    g
}

/// Orphan Proc: a small process with no parent, a snapped cord where the leash
/// should be and one eye that will not stop looking for it.
const fn orphan_proc() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 11], [13, 12, 11], 2, BODY);
    blob(&mut g, [CX, CY - 2, 29], [12, 11, 9], 2, BODY_HI);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 10, 2);
    // One big searching eye and a small one.
    paint_front(&mut g, 21, 26, 14, 17, 1, EYE);
    paint_front(&mut g, 23, 25, 15, 16, 2, PUPIL);
    paint_front(&mut g, 31, 33, 15, 16, 1, EYE);
    paint_front(&mut g, 32, 32, 15, 15, 2, PUPIL);
    // A wobbly mouth.
    paint_front(&mut g, 25, 29, 11, 11, 1, INK);
    // The snapped cord: a stub with a frayed end.
    limb(&mut g, [CX, CY + 10, 20], [CX + 6, CY + 16, 26], 2, STEEL);
    put(&mut g, 33, 34, 14, STEEL);
    put(&mut g, 35, 34, 15, STEEL);
    // Short arms.
    limb(&mut g, [CX - 12, CY, 16], [CX - 16, CY - 4, 10], 3, BODY_LO);
    limb(&mut g, [CX + 12, CY, 16], [CX + 16, CY - 4, 10], 3, BODY_LO);
    g
}

/// Semaphore: a post of a body with an arm out to each side, one holding a
/// red flag and the other a green one.
const fn semaphore() -> Scratch {
    let mut g = blank();
    block(&mut g, [24, 24, 0], [31, 31, 20], BODY);
    blob(&mut g, [CX, CY, 45], [13, 12, 10], 2, BODY_HI);
    limb(&mut g, [CX - 8, CY, 30], [CX - 24, CY, 30], 3, BODY);
    limb(&mut g, [CX + 8, CY, 30], [CX + 24, CY, 30], 3, BODY);
    // The flags: red on one side, green on the other.
    block(&mut g, [11, 25, 30], [18, 27, 42], BODY);
    block(&mut g, [37, 25, 30], [44, 27, 42], ACCENT);
    // A base plate.
    block(&mut g, [21, 21, 0], [34, 34, 2], TRIM);
    // The face: a flat stare.
    paint_front(&mut g, 22, 25, 21, 23, 1, EYE);
    paint_front(&mut g, 30, 33, 21, 23, 1, EYE);
    paint_front(&mut g, 23, 24, 22, 22, 2, PUPIL);
    paint_front(&mut g, 31, 32, 22, 22, 2, PUPIL);
    paint_front(&mut g, 25, 30, 18, 18, 1, INK);
    // A counter on the chest.
    paint_front(&mut g, 25, 30, 12, 15, 1, INK);
    paint_front(&mut g, 26, 29, 13, 14, 2, GLOW);
    g
}

/// Mutex: a padlock for a body, the shackle for a head and a single keyhole
/// for an eye.
const fn mutex() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 15], [25, 15, 15], 4, BODY);
    block(&mut g, [17, 24, 14], [21, 31, 22], STEEL);
    block(&mut g, [34, 24, 14], [38, 31, 22], STEEL);
    block(&mut g, [17, 24, 22], [38, 31, 26], STEEL);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 11, 2);
    // The keyhole eye: a round hole with a slot, and a glint inside it.
    paint_front(&mut g, 24, 31, 7, 12, 1, INK);
    paint_front(&mut g, 26, 29, 3, 7, 1, INK);
    paint_front(&mut g, 26, 29, 9, 10, 2, GLOW);
    // Rivets at the corners.
    paint_front(&mut g, 18, 19, 2, 3, 1, STEEL);
    paint_front(&mut g, 36, 37, 2, 3, 1, STEEL);
    paint_front(&mut g, 18, 19, 12, 13, 1, STEEL);
    paint_front(&mut g, 36, 37, 12, 13, 1, STEEL);
    // Two little feet.
    block(&mut g, [19, 24, 0], [24, 30, 2], TRIM);
    block(&mut g, [31, 24, 0], [36, 30, 2], TRIM);
    g
}

/// Race Condition: two heads and a body split down the middle, each half in
/// its own colour and each running its own way.
const fn race_condition() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX - 7, CY, 13], [12, 13, 13], 2, BODY);
    blob(&mut g, [CX + 7, CY, 13], [12, 13, 13], 2, TRIM);
    blob(&mut g, [CX - 9, CY - 2, 34], [11, 11, 10], 2, BODY);
    blob(&mut g, [CX + 9, CY - 2, 34], [11, 11, 10], 2, TRIM);
    // Running legs: each half has one forward and one back.
    limb(&mut g, [CX - 8, CY, 6], [CX - 12, CY - 6, 2], 4, BODY_LO);
    limb(&mut g, [CX - 6, CY + 2, 6], [CX - 4, CY + 8, 3], 3, BODY_LO);
    limb(&mut g, [CX + 8, CY, 6], [CX + 12, CY + 6, 2], 4, TRIM_HI);
    limb(&mut g, [CX + 6, CY - 2, 6], [CX + 4, CY - 8, 3], 3, TRIM_HI);
    // Two faces, each looking its own way.
    paint_front(&mut g, 18, 21, 16, 18, 1, EYE);
    paint_front(&mut g, 22, 23, 17, 17, 2, PUPIL);
    paint_front(&mut g, 19, 22, 12, 12, 1, INK);
    paint_front(&mut g, 34, 37, 16, 18, 1, EYE);
    paint_front(&mut g, 35, 36, 17, 17, 2, PUPIL);
    paint_front(&mut g, 33, 36, 12, 12, 1, INK);
    // A jagged seam down the middle.
    paint_front(&mut g, 27, 28, 4, 9, 1, INK);
    g
}

/// Overflow: a bucket for a head with stack blocks spilling out over the rim
/// and down the side.
const fn overflow() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 11], [16, 14, 11], 2, BODY);
    cone(&mut g, [CX, CY], [14, 12], [20, 17], 11, 22, STEEL);
    ring(&mut g, [CX, CY], [0, 0], [21, 18], 21, 22, STEEL_LO);
    // The blocks spilling out of the top.
    block(&mut g, [19, 22, 22], [26, 29, 27], ACCENT);
    block(&mut g, [25, 24, 24], [32, 31, 29], TRIM);
    block(&mut g, [31, 20, 21], [38, 27, 25], ACCENT_HI);
    block(&mut g, [36, 18, 14], [42, 25, 18], TRIM);
    // The face on the bucket.
    paint_front(&mut g, 22, 24, 15, 17, 1, EYE);
    paint_front(&mut g, 31, 33, 15, 17, 1, EYE);
    paint_front(&mut g, 23, 23, 16, 16, 2, PUPIL);
    paint_front(&mut g, 32, 32, 16, 16, 2, PUPIL);
    paint_front(&mut g, 25, 30, 12, 12, 1, INK);
    g
}

/// Underflow: an empty bucket turned mouth-up, the void inside it pulling
/// stray blocks in over the rim.
const fn underflow() -> Scratch {
    let mut g = blank();
    cone(&mut g, [CX, CY], [22, 19], [16, 14], 0, 18, STEEL);
    // The void inside the mouth.
    cone(&mut g, [CX, CY], [17, 14], [11, 9], 8, 19, INK);
    // Blocks being pulled in: one over the rim, one already inside.
    block(&mut g, [33, 24, 19], [39, 30, 24], ACCENT);
    block(&mut g, [24, 25, 16], [30, 31, 21], ACCENT_HI);
    // Streaks of the pull on the outside.
    paint_front(&mut g, 20, 20, 6, 12, 1, STEEL_LO);
    paint_front(&mut g, 35, 35, 6, 12, 1, STEEL_LO);
    // The eyes: two hollow sockets.
    paint_front(&mut g, 23, 25, 11, 13, 1, INK);
    paint_front(&mut g, 30, 32, 11, 13, 1, INK);
    paint_front(&mut g, 24, 24, 12, 12, 2, GLOW);
    paint_front(&mut g, 31, 31, 12, 12, 2, GLOW);
    g
}

/// Segfault: a core-dump ghost split by a jagged crack, one eye gone and a
/// red tag hanging off its side.
const fn segfault() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 20], [19, 16, 18], 2, BODY);
    // The ragged hem of a ghost.
    carve(&mut g, [16, 20, 0], [19, 35, 2]);
    carve(&mut g, [22, 20, 0], [25, 35, 2]);
    carve(&mut g, [28, 20, 0], [31, 35, 2]);
    carve(&mut g, [34, 20, 0], [38, 35, 2]);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 16, 3);
    // The crack: a jagged dark seam from the crown to the hem.
    paint_front(&mut g, 27, 28, 18, 22, 1, INK);
    paint_front(&mut g, 28, 29, 14, 18, 1, INK);
    paint_front(&mut g, 26, 27, 10, 14, 1, INK);
    paint_front(&mut g, 27, 28, 6, 10, 1, INK);
    // The eyes: one whole, one cracked out.
    paint_front(&mut g, 20, 23, 16, 19, 1, EYE);
    paint_front(&mut g, 21, 22, 17, 18, 2, PUPIL);
    paint_front(&mut g, 32, 35, 16, 19, 1, INK);
    // The SIGSEGV tag on a string.
    limb(&mut g, [CX + 17, CY, 26], [CX + 20, CY - 4, 20], 1, EYE);
    block(&mut g, [35, 22, 12], [41, 25, 18], EMBER);
    paint_front(&mut g, 36, 40, 14, 16, 1, EYE);
    g
}

/// Panic: an exclamation mark with horns and arms, its tail unspooling behind
/// it in a spiral of chips.
const fn panic() -> Scratch {
    let mut g = blank();
    cone(&mut g, [CX, CY], [8, 7], [15, 13], 9, 27, BODY);
    blob(&mut g, [CX, CY, 4], [9, 8, 4], 2, BODY);
    cone(&mut g, [CX - 10, CY], [4, 4], [1, 1], 27, 30, BONE);
    cone(&mut g, [CX + 10, CY], [4, 4], [1, 1], 27, 30, BONE);
    limb(&mut g, [CX - 13, CY, 20], [CX - 20, CY - 6, 26], 3, BODY_LO);
    limb(&mut g, [CX + 13, CY, 20], [CX + 20, CY - 6, 26], 3, BODY_LO);
    // The screaming face.
    paint_front(&mut g, 22, 24, 20, 22, 1, EYE);
    paint_front(&mut g, 31, 33, 20, 22, 1, EYE);
    paint_front(&mut g, 23, 23, 21, 21, 2, PUPIL);
    paint_front(&mut g, 32, 32, 21, 21, 2, PUPIL);
    paint_front(&mut g, 25, 30, 14, 17, 1, INK);
    // The unwinding trail.
    blob(&mut g, [CX + 8, CY + 12, 6], [4, 4, 3], 2, BODY_LO);
    blob(&mut g, [CX + 14, CY + 16, 12], [3, 3, 3], 2, BODY_LO);
    blob(&mut g, [CX + 10, CY + 20, 18], [3, 3, 2], 2, BODY_LO);
    g
}

/// Assert: a judge in a dark robe and a white wig, a gavel in one hand and a
/// balance of true and false in the other.
const fn assert_judge() -> Scratch {
    let mut g = blank();
    cone(&mut g, [CX, CY], [22, 18], [13, 12], 0, 15, BODY);
    blob(&mut g, [CX, CY - 1, 37], [12, 11, 10], 2, BONE);
    // The wig: white curls down both sides of the head.
    blob(&mut g, [CX - 12, CY, 38], [5, 7, 9], 2, EYE);
    blob(&mut g, [CX + 12, CY, 38], [5, 7, 9], 2, EYE);
    blob(&mut g, [CX, CY + 3, 45], [12, 11, 5], 2, EYE);
    // The gavel: a handle and a head, raised.
    limb(
        &mut g,
        [CX + 13, CY - 6, 24],
        [CX + 19, CY - 10, 32],
        2,
        TRIM,
    );
    block(&mut g, [35, 21, 30], [40, 26, 36], TRIM_HI);
    // The scales: a beam with a true pan and a false pan.
    limb(
        &mut g,
        [CX - 13, CY - 6, 24],
        [CX - 18, CY - 10, 31],
        2,
        STEEL,
    );
    block(&mut g, [12, 22, 31], [20, 24, 32], STEEL);
    block(&mut g, [13, 21, 23], [16, 25, 26], ACCENT);
    block(&mut g, [17, 21, 23], [20, 25, 26], EMBER);
    // The stern face: heavy brows and a downturn.
    eyes(&mut g, 18, 2, 3, 3, 1);
    paint_front(&mut g, 22, 25, 21, 21, 2, INK);
    paint_front(&mut g, 30, 33, 21, 21, 2, INK);
    paint_front(&mut g, 25, 30, 15, 15, 1, INK);
    paint_front(&mut g, 24, 24, 16, 16, 1, INK);
    paint_front(&mut g, 31, 31, 16, 16, 1, INK);
    g
}

/// Todo: a swarm of sticky notes, the front one wearing a face that will never
/// be done.
const fn todo() -> Scratch {
    let mut g = blank();
    // The notes: thin squares drifting around each other.
    block(&mut g, [19, 22, 6], [31, 24, 18], BODY);
    block(&mut g, [26, 26, 1], [36, 28, 12], BODY_HI);
    block(&mut g, [16, 25, 13], [26, 27, 23], ACCENT);
    block(&mut g, [28, 24, 17], [36, 26, 26], BODY);
    // The face on the front note: two eyes, a flat mouth and an empty box.
    paint_front(&mut g, 21, 23, 13, 15, 1, INK);
    paint_front(&mut g, 27, 29, 13, 15, 1, INK);
    paint_front(&mut g, 22, 28, 10, 10, 1, INK);
    paint_front(&mut g, 20, 22, 7, 9, 1, INK);
    paint_front(&mut g, 21, 21, 8, 8, 2, EYE);
    g
}

/// Fixme: a sheet of paper wrapped in bandages, one arm a wrench and a red tag
/// pinned to the corner.
const fn fixme() -> Scratch {
    let mut g = blank();
    block(&mut g, [17, 22, 2], [37, 32, 24], BONE);
    // The bandages: pale bands across the paper.
    paint_front(&mut g, 17, 37, 5, 7, 1, EYE);
    paint_front(&mut g, 17, 37, 12, 14, 1, EYE);
    paint_front(&mut g, 17, 37, 19, 21, 1, EYE);
    // The eyes, peering out between the bandages.
    paint_front(&mut g, 21, 23, 16, 18, 1, INK);
    paint_front(&mut g, 30, 32, 16, 18, 1, INK);
    paint_front(&mut g, 22, 22, 17, 17, 2, EYE);
    paint_front(&mut g, 31, 31, 17, 17, 2, EYE);
    // The wrench arm: a shaft with an open jaw.
    limb(&mut g, [CX + 19, CY, 16], [CX + 23, CY - 6, 25], 3, STEEL);
    block(&mut g, [34, 20, 24], [39, 25, 30], STEEL);
    carve(&mut g, [36, 20, 27], [38, 25, 30]);
    // The red tag.
    block(&mut g, [17, 20, 22], [23, 22, 26], EMBER);
    // Feet.
    block(&mut g, [19, 24, 0], [23, 29, 2], TRIM);
    block(&mut g, [31, 24, 0], [35, 29, 2], TRIM);
    g
}

/// Deprecated: a ghost with a line struck through it, its lower half already
/// fading out.
const fn deprecated() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 21], [18, 15, 17], 2, BODY);
    // The ragged hem.
    carve(&mut g, [15, 20, 0], [18, 35, 2]);
    carve(&mut g, [22, 20, 0], [25, 35, 2]);
    carve(&mut g, [29, 20, 0], [32, 35, 2]);
    carve(&mut g, [36, 20, 0], [40, 35, 2]);
    // The fade: the lower half pales and the very bottom goes to bone.
    bands(&mut g, BODY, BODY, TRIM_HI, 99, 11);
    bands(&mut g, TRIM_HI, TRIM_HI, BONE, 99, 6);
    carve(&mut g, [15, 20, 0], [17, 35, 6]);
    carve(&mut g, [38, 20, 0], [40, 35, 6]);
    // The strikethrough, wider than the body it crosses.
    block(&mut g, [18, 19, 13], [37, 21, 14], INK);
    // The eyes, tired.
    paint_front(&mut g, 21, 24, 17, 19, 1, EYE);
    paint_front(&mut g, 31, 34, 17, 19, 1, EYE);
    paint_front(&mut g, 22, 23, 17, 18, 2, PUPIL);
    paint_front(&mut g, 32, 33, 17, 18, 2, PUPIL);
    g
}

/// Legacy: a tall dark monolith on a plinth, runes still lit down its face and
/// cobwebs strung across the top corners.
const fn legacy() -> Scratch {
    let mut g = blank();
    block(&mut g, [15, 20, 2], [40, 35, 29], BODY);
    block(&mut g, [12, 18, 0], [43, 37, 2], TRIM);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 20, 4);
    // The runes: rows of glyphs, some of them still lit.
    paint_front(&mut g, 19, 21, 22, 25, 1, GLOW);
    paint_front(&mut g, 24, 25, 22, 25, 1, GLOW);
    paint_front(&mut g, 28, 30, 22, 25, 1, GLOW);
    paint_front(&mut g, 33, 36, 22, 25, 1, GLOW);
    paint_front(&mut g, 20, 23, 15, 18, 1, GLOW);
    paint_front(&mut g, 26, 27, 15, 18, 1, GLOW);
    paint_front(&mut g, 30, 34, 15, 18, 1, GLOW);
    paint_front(&mut g, 22, 25, 8, 11, 1, GLOW);
    paint_front(&mut g, 29, 33, 8, 11, 1, GLOW);
    // The cobwebs: pale threads across the upper corners.
    limb(
        &mut g,
        [CX - 13, CY - 16, 28],
        [CX - 4, CY - 16, 20],
        2,
        EYE,
    );
    limb(
        &mut g,
        [CX - 13, CY - 16, 22],
        [CX - 6, CY - 16, 28],
        2,
        EYE,
    );
    limb(
        &mut g,
        [CX - 13, CY - 16, 25],
        [CX - 9, CY - 16, 25],
        2,
        EYE,
    );
    limb(
        &mut g,
        [CX + 13, CY - 16, 28],
        [CX + 4, CY - 16, 20],
        2,
        EYE,
    );
    limb(
        &mut g,
        [CX + 13, CY - 16, 22],
        [CX + 6, CY - 16, 28],
        2,
        EYE,
    );
    limb(
        &mut g,
        [CX + 13, CY - 16, 25],
        [CX + 9, CY - 16, 25],
        2,
        EYE,
    );
    g
}

// ---------------------------------------------------------------- bosses ---

/// Resampled boss grid: 52x32x54 cells at one world unit per cell (towering clock titan).
type DeadlineBossGrid = [[[u8; 52]; 32]; 54];
/// Resampled boss grid: 54x34x52 cells at one world unit per cell (tall hydra necks).
type ScopeCreepGrid = [[[u8; 54]; 34]; 52];
/// Resampled boss grid: 54x34x54 cells at one world unit per cell (hulking molten giant).
type BurnoutBossGrid = [[[u8; 54]; 34]; 54];
/// Resampled boss grid: 54x36x52 cells at one world unit per cell (rearing conflict cobra).
type MergeHellGrid = [[[u8; 54]; 36]; 52];
/// Resampled boss grid: 54x34x56 cells at one world unit per cell (towering siren giant).
type ProdOutageGrid = [[[u8; 54]; 34]; 56];
/// Resampled boss grid: 54x36x54 cells at one world unit per cell (true circular pie core).
type PieOverlordGrid = [[[u8; 54]; 36]; 54];

/// The Deadline: a clock-face titan, calendar pages for wings and a scythe for
/// each hand.
const fn deadline_boss_sculpt() -> Scratch {
    let mut g = blank();
    // The dial: a rimmed disc facing the camera, big enough to be the body.
    blob(&mut g, [CX, CY, 32], [27, 9, 26], 2, BODY);
    blob(&mut g, [CX, CY - 5, 32], [22, 7, 21], 2, BONE);
    // The hands, one of them a scythe.
    limb(&mut g, [CX, CY - 14, 32], [CX - 13, CY - 14, 44], 3, INK);
    limb(
        &mut g,
        [CX - 13, CY - 14, 44],
        [CX - 21, CY - 14, 38],
        3,
        INK,
    );
    limb(&mut g, [CX, CY - 14, 32], [CX + 15, CY - 14, 20], 3, INK);
    blob(&mut g, [CX, CY - 15, 32], [4, 3, 4], 2, EMBER);
    // Calendar-page wings: a white page with a red header and ruled lines.
    block(&mut g, [1, 38, 12], [16, 42, 28], EYE);
    block(&mut g, [1, 37, 24], [16, 42, 28], EMBER);
    block(&mut g, [3, 37, 20], [14, 38, 20], STEEL_LO);
    block(&mut g, [3, 37, 16], [14, 38, 16], STEEL_LO);
    block(&mut g, [39, 38, 12], [54, 42, 28], EYE);
    block(&mut g, [39, 37, 24], [54, 42, 28], EMBER);
    block(&mut g, [41, 37, 20], [52, 38, 20], STEEL_LO);
    block(&mut g, [41, 37, 16], [52, 38, 16], STEEL_LO);
    // Scythe arms: a shaft from the shoulder and a blade on the ground.
    limb(
        &mut g,
        [CX - 24, CY - 4, 24],
        [CX - 30, CY - 12, 8],
        4,
        BODY_LO,
    );
    limb(
        &mut g,
        [CX - 30, CY - 12, 8],
        [CX - 18, CY - 18, 3],
        3,
        STEEL,
    );
    limb(
        &mut g,
        [CX + 24, CY - 4, 24],
        [CX + 30, CY - 12, 8],
        4,
        BODY_LO,
    );
    limb(
        &mut g,
        [CX + 30, CY - 12, 8],
        [CX + 18, CY - 18, 3],
        3,
        STEEL,
    );
    // Legs.
    limb(&mut g, [CX - 9, CY, 6], [CX - 11, CY, 1], 6, TRIM);
    limb(&mut g, [CX + 9, CY, 6], [CX + 11, CY, 1], 6, TRIM);
    g
}

/// Resampled to 52x32x54 cells for tall clock-titan stature.
fn deadline_boss() -> Box<DeadlineBossGrid> {
    let src = deadline_boss_sculpt();
    resample_boxed::<56, 56, 32, 52, 32, 54>(&src, window(&src))
}

/// Scope Creep: a trunk of a body with necks fanning out of it, every one
/// ending in a sticky note that wants one more thing.
const fn scope_creep_sculpt() -> Scratch {
    let mut g = blank();
    // The trunk: a squat body the necks grow out of.
    blob(&mut g, [CX, CY + 2, 12], [22, 18, 12], 2, BODY);
    // The necks: one to each note, each a different length and direction.
    limb(
        &mut g,
        [CX - 16, CY + 6, 16],
        [CX - 26, CY + 8, 22],
        6,
        BODY_LO,
    );
    limb(
        &mut g,
        [CX + 16, CY + 6, 16],
        [CX + 26, CY + 8, 22],
        6,
        BODY_LO,
    );
    limb(&mut g, [CX - 10, CY, 22], [CX - 20, CY - 2, 40], 6, BODY_LO);
    limb(&mut g, [CX + 10, CY, 22], [CX + 20, CY - 2, 40], 6, BODY_LO);
    limb(&mut g, [CX, CY - 2, 24], [CX, CY - 4, 52], 6, BODY_LO);
    // The sticky-note heads, spread so the gaps between them stay open.
    block(&mut g, [1, 28, 8], [9, 30, 16], BODY_HI);
    block(&mut g, [46, 28, 8], [54, 30, 16], ACCENT);
    block(&mut g, [14, 21, 19], [22, 23, 27], ACCENT);
    block(&mut g, [33, 21, 19], [41, 23, 27], BODY_HI);
    block(&mut g, [26, 17, 25], [29, 19, 31], ACCENT_HI);
    // A face on the two front notes.
    paint_front(&mut g, 16, 17, 22, 24, 1, INK);
    paint_front(&mut g, 19, 20, 22, 24, 1, INK);
    paint_front(&mut g, 35, 36, 22, 24, 1, INK);
    paint_front(&mut g, 38, 39, 22, 24, 1, INK);
    // The trunk's own mouth and eyes.
    paint_front(&mut g, 22, 33, 4, 8, 1, INK);
    paint_front(&mut g, 24, 31, 5, 6, 2, EMBER);
    paint_front(&mut g, 21, 24, 10, 13, 1, EYE);
    paint_front(&mut g, 31, 34, 10, 13, 1, EYE);
    paint_front(&mut g, 22, 23, 11, 12, 2, PUPIL);
    paint_front(&mut g, 32, 33, 11, 12, 2, PUPIL);
    g
}

/// Resampled to 54x34x52 cells for tall rearing hydra stature.
fn scope_creep() -> Box<ScopeCreepGrid> {
    let src = scope_creep_sculpt();
    resample_boxed::<56, 56, 32, 54, 34, 52>(&src, window(&src))
}

/// The Burnout: a hulking slab of ash with an ember core in its chest, a head
/// sunk between the shoulders and a crown of smoke.
const fn burnout_boss_sculpt() -> Scratch {
    let mut g = blank();
    // The torso: a hunched slab of ash.
    blob(&mut g, [CX, CY, 24], [30, 20, 22], 4, BODY);
    // The head, sunk between the shoulders.
    blob(&mut g, [CX, CY - 8, 50], [16, 14, 11], 2, BODY_HI);
    // The arms, hanging to the ground, wide enough to be the silhouette.
    limb(&mut g, [CX - 32, CY, 34], [CX - 40, CY - 6, 10], 8, BODY_LO);
    limb(&mut g, [CX + 32, CY, 34], [CX + 40, CY - 6, 10], 8, BODY_LO);
    // The ember core in the chest.
    blob(&mut g, [CX, CY - 18, 24], [11, 5, 11], 2, EMBER);
    // Cracks radiating from the core.
    paint_front(&mut g, 18, 19, 14, 20, 1, EMBER);
    paint_front(&mut g, 36, 37, 14, 20, 1, EMBER);
    paint_front(&mut g, 23, 24, 4, 9, 1, EMBER);
    paint_front(&mut g, 31, 32, 4, 9, 1, EMBER);
    // The eyes: two embers.
    paint_front(&mut g, 22, 25, 25, 27, 1, GLOW);
    paint_front(&mut g, 30, 33, 25, 27, 1, GLOW);
    // The smoke crown.
    blob(&mut g, [CX - 14, CY + 4, 60], [7, 6, 3], 2, STEEL_LO);
    blob(&mut g, [CX, CY + 4, 62], [8, 7, 3], 2, STEEL);
    blob(&mut g, [CX + 14, CY + 4, 60], [7, 6, 3], 2, STEEL_LO);
    // Legs.
    limb(&mut g, [CX - 12, CY, 8], [CX - 14, CY, 1], 7, BODY_LO);
    limb(&mut g, [CX + 12, CY, 8], [CX + 14, CY, 1], 7, BODY_LO);
    g
}

/// Resampled to 54x34x54 cells for towering molten-ash colossus stature.
fn burnout_boss() -> Box<BurnoutBossGrid> {
    let src = burnout_boss_sculpt();
    resample_boxed::<56, 56, 32, 54, 34, 54>(&src, window(&src))
}

/// Merge Hell: a serpent knotted out of its own branches, conflict markers
/// running down it as scales.
const fn merge_hell_sculpt() -> Scratch {
    let mut g = blank();
    // The knot: a body coiled over itself, then rising in an S to the head.
    limb(&mut g, [CX - 30, CY, 6], [CX + 26, CY - 6, 10], 10, BODY);
    limb(
        &mut g,
        [CX + 26, CY - 6, 10],
        [CX + 30, CY + 8, 26],
        10,
        BODY_LO,
    );
    limb(
        &mut g,
        [CX + 30, CY + 8, 26],
        [CX - 20, CY + 10, 36],
        10,
        BODY,
    );
    limb(
        &mut g,
        [CX - 20, CY + 10, 36],
        [CX - 26, CY - 4, 50],
        9,
        BODY_LO,
    );
    // The head, high on the last coil.
    blob(&mut g, [CX - 22, CY - 14, 54], [15, 13, 9], 2, BODY_HI);
    // Conflict markers as scales: a row of chevrons each way.
    paint_front(&mut g, 14, 16, 4, 6, 1, ACCENT);
    paint_front(&mut g, 19, 21, 4, 6, 1, ACCENT);
    paint_front(&mut g, 24, 26, 4, 6, 1, ACCENT);
    paint_front(&mut g, 30, 32, 6, 8, 1, EMBER);
    paint_front(&mut g, 35, 37, 6, 8, 1, EMBER);
    paint_front(&mut g, 40, 42, 6, 8, 1, EMBER);
    // Branch stubs: the old branches, still attached.
    limb(
        &mut g,
        [CX + 28, CY - 4, 16],
        [CX + 38, CY - 10, 24],
        3,
        TRIM,
    );
    limb(
        &mut g,
        [CX - 6, CY + 12, 30],
        [CX + 4, CY + 20, 38],
        3,
        TRIM,
    );
    // The eyes and the fork of the tongue.
    paint_front(&mut g, 16, 18, 26, 27, 1, GLOW);
    paint_front(&mut g, 23, 25, 26, 27, 1, GLOW);
    paint_front(&mut g, 19, 22, 23, 23, 1, INK);
    g
}

/// Resampled to 54x36x52 cells for tall rearing serpent stature.
fn merge_hell() -> Box<MergeHellGrid> {
    let src = merge_hell_sculpt();
    resample_boxed::<56, 56, 32, 54, 36, 52>(&src, window(&src))
}

/// Prod Outage: a giant with a siren for a head, a board of red status lights
/// down its chest and pagers circling it.
const fn prod_outage_sculpt() -> Scratch {
    let mut g = blank();
    // The body: a tall slab with a status board down the front.
    blob(&mut g, [CX, CY, 22], [26, 18, 22], 4, BODY);
    // The neck and the siren head: a red dome with a horn on top.
    block(&mut g, [22, 22, 22], [33, 33, 25], BODY_LO);
    blob(&mut g, [CX, CY, 54], [16, 14, 8], 2, EMBER);
    cone(&mut g, [CX, CY], [9, 9], [14, 13], 26, 30, EMBER);
    // Arms, out to the sides so the silhouette reads from above.
    limb(&mut g, [CX - 28, CY, 32], [CX - 40, CY - 8, 12], 7, BODY_LO);
    limb(&mut g, [CX + 28, CY, 32], [CX + 40, CY - 8, 12], 7, BODY_LO);
    // The status lights: a grid of red lamps on the chest.
    let mut row = 0;
    while row < 3 {
        let mut col = 0;
        while col < 4 {
            paint_front(
                &mut g,
                18 + col * 6,
                20 + col * 6,
                5 + row * 5,
                7 + row * 5,
                1,
                EMBER,
            );
            col += 1;
        }
        row += 1;
    }
    // The pager swarm: small grey boxes circling the body.
    block(&mut g, [3, 24, 22], [10, 30, 28], STEEL);
    block(&mut g, [45, 24, 20], [52, 30, 26], STEEL);
    block(&mut g, [6, 34, 12], [13, 40, 18], STEEL_LO);
    block(&mut g, [42, 34, 10], [49, 40, 16], STEEL_LO);
    // The siren's grille.
    paint_front(&mut g, 23, 32, 24, 25, 1, INK);
    g
}

/// Resampled to 54x34x56 cells for towering siren-giant stature.
fn prod_outage() -> Box<ProdOutageGrid> {
    let src = prod_outage_sculpt();
    resample_boxed::<56, 56, 32, 54, 34, 56>(&src, window(&src))
}

/// Trainee 2.5 (两年半练习生 / 蔡徐坤): tall, slender stage idol hand-sculpted
/// directly on a 56×56×60 boss grid — voluminous fluffy silver-grey middle-parted
/// curtain hair (`中分`) with razor-sharp dark parting & curved side bangs,
/// fair peach humanoid idol face, sleek obsidian-black stage sweater with crisp
/// pure-white front & back Y-suspenders, silver V-collar chain, long tailored
/// light-grey trousers, crisp white sneakers, dynamic `铁山靠` dancer stance,
/// and a clean spherical orange ribbed basketball tucked at the right hip.
fn kun_idol() -> Box<BossScratch> {
    let mut g = boss_blank();
    // 1. Crisp pure-white stage sneakers with jet-black soles (z = 0..4), wide dancer stance.
    blob(&mut g, [CX - 16, CY - 5, 4], [8, 12, 4], 4, EYE);
    blob(&mut g, [CX + 16, CY - 5, 4], [8, 12, 4], 4, EYE);
    block(&mut g, [16, 19, 0], [23, 30, 0], PUPIL);
    block(&mut g, [32, 19, 0], [39, 30, 0], PUPIL);
    // 2. Long, slender tailored light-grey stage trousers (z = 4..23, 19 full layers of legs!).
    limb(&mut g, [CX - 16, CY - 1, 7], [CX - 9, CY, 42], 6, TRIM);
    limb(&mut g, [CX + 16, CY - 1, 7], [CX + 9, CY, 42], 6, TRIM);
    blob(&mut g, [CX, CY, 43], [16, 11, 5], 4, TRIM);
    // Crisp dark waist belt & brass buckle (z = 23..24).
    ring(&mut g, [CX, CY], [0, 0], [16, 11], 23, 24, PUPIL);
    paint_front(&mut g, 26, 29, 23, 24, 1, GOLD);
    // 3. Sleek obsidian-black stage knit sweater torso (z = 24..39, athletic V-taper).
    cone(&mut g, [CX, CY], [16, 10], [21, 11], 24, 38, BODY);
    blob(&mut g, [CX, CY, 74], [22, 11, 5], 2, BODY);
    // Crisp pure-white front suspender straps (2 cells wide, shoulder to waistband!).
    paint_front(&mut g, 21, 22, 24, 38, 1, EYE);
    paint_front(&mut g, 33, 34, 24, 38, 1, EYE);
    // Brass trouser clips where white suspenders meet the belt.
    paint_front(&mut g, 21, 22, 24, 25, 1, GOLD);
    paint_front(&mut g, 33, 34, 24, 25, 1, GOLD);
    // Silver stage collar V-chain & luminous pendant centered on black knit chest.
    paint_front(&mut g, 24, 25, 36, 37, 1, STEEL);
    paint_front(&mut g, 30, 31, 36, 37, 1, STEEL);
    paint_front(&mut g, 25, 26, 34, 35, 1, STEEL);
    paint_front(&mut g, 29, 30, 34, 35, 1, STEEL);
    paint_front(&mut g, 27, 28, 32, 34, 1, GLOW);
    // Crisp white shoulder-top strap caps so Top-Down view reads the twin white straps too!
    paint_top(&mut g, 21, 22, 25, 30, 0, EYE);
    paint_top(&mut g, 33, 34, 25, 30, 0, EYE);
    // Iconic pure-white BACK Y-suspenders meeting at a golden spine clasp!
    paint_back(&mut g, 21, 22, 35, 38, 1, EYE);
    paint_back(&mut g, 33, 34, 35, 38, 1, EYE);
    paint_back(&mut g, 23, 24, 33, 35, 1, EYE);
    paint_back(&mut g, 31, 32, 33, 35, 1, EYE);
    paint_back(&mut g, 25, 26, 31, 33, 1, EYE);
    paint_back(&mut g, 29, 30, 31, 33, 1, EYE);
    paint_back(&mut g, 27, 28, 24, 31, 1, EYE);
    paint_back(&mut g, 26, 29, 30, 31, 1, GOLD);
    // 4. Dynamic `铁山靠` dancer left arm + right arm cradling the spherical basketball.
    limb(&mut g, [CX - 21, CY, 72], [CX - 35, CY - 4, 58], 5, BODY);
    limb(
        &mut g,
        [CX - 35, CY - 4, 58],
        [CX - 29, CY - 14, 50],
        4,
        BODY,
    );
    blob(&mut g, [CX - 28, CY - 16, 49], [4, 4, 4], 2, BONE);
    limb(&mut g, [CX + 21, CY, 72], [CX + 33, CY - 4, 62], 5, BODY);
    limb(
        &mut g,
        [CX + 33, CY - 4, 62],
        [CX + 39, CY - 12, 52],
        4,
        BODY,
    );
    // Fair peach right hand palming the top of the basketball cleanly.
    blob(&mut g, [CX + 41, CY - 12, 56], [5, 5, 3], 2, BONE);
    // Clean, perfectly spherical vibrant orange basketball (14×14×14) with crisp black seams!
    let (bx, by, bz) = (CX + 41, CY - 12, 43);
    blob(&mut g, [bx, by, bz], [13, 13, 13], 2, ACCENT);
    blob(&mut g, [bx - 4, by - 5, bz + 5], [5, 5, 4], 2, ACCENT_HI);
    // Surface-conforming jet-black equatorial & meridian basketball seam lines.
    let mut z = 15i32;
    while z <= 28 {
        let mut y = 15i32;
        while y <= 29 {
            let mut x = 42i32;
            while x <= 55 {
                let c = g[z as usize][y as usize][x as usize];
                if c == ACCENT || c == ACCENT_HI {
                    let dx = (2 * x + 1 - bx).abs();
                    let dy = (2 * y + 1 - by).abs();
                    let dz = (2 * z + 1 - bz).abs();
                    let r2 = dx * dx + dy * dy + dz * dz;
                    // Thin 1-cell seams on the outer shell so the orange sphere stays bright!
                    if r2 >= 10 * 10 && (dz <= 1 || dx <= 1) {
                        g[z as usize][y as usize][x as usize] = PUPIL;
                    }
                }
                x += 1;
            }
            y += 1;
        }
        z += 1;
    }
    // 5. Slender neck & handsome fair-peach humanoid idol head (z = 38..52).
    //    Set slightly proud in front of the bangs so `under_brim` never shadows the peach face!
    cyl(&mut g, 2, [CX, CY - 1], 6, 38, 41, BONE);
    blob(&mut g, [CX, CY - 3, 93], [13, 12, 12], 2, BONE);
    // Subtle peach ears framing the jawline.
    blob(&mut g, [CX - 13, CY - 1, 91], [3, 3, 4], 2, BONE);
    blob(&mut g, [CX + 13, CY - 1, 91], [3, 3, 4], 2, BONE);
    // Clean, expressive idol facial features on a shared front plane (bright & unobstructed!).
    let fp = face_plane(&g, 22, 33, 42, 48, 0);
    // Crisp dark angled idol eyebrows (z = 48).
    paint_at(&mut g, 22, 25, 48, 48, fp, PUPIL);
    paint_at(&mut g, 30, 33, 48, 48, fp, PUPIL);
    // Expressive eyes with crisp white sclera & dark irises (z = 45..46).
    paint_at(&mut g, 22, 25, 45, 46, fp, EYE);
    paint_at(&mut g, 30, 33, 45, 46, fp, EYE);
    paint_at(&mut g, 24, 25, 45, 46, fp, PUPIL);
    paint_at(&mut g, 30, 31, 45, 46, fp, PUPIL);
    // Cool confident idol smirk (z = 42).
    paint_at(&mut g, 26, 29, 42, 42, fp, EMBER);
    // 6. Signature sleek voluminous silver-grey MIDDLE-PARTED CURTAIN HAIR (`中分`, z = 44..57)!
    // Back & nape silver-grey volume.
    blob(&mut g, [CX, CY + 5, 98], [15, 11, 13], 2, STEEL);
    blob(&mut g, [CX, CY + 9, 89], [13, 7, 7], 2, STEEL_LO);
    // Twin sleek arched middle-parted crown waves (smooth idol curtain silhouette, never pom-poms!).
    blob(&mut g, [CX - 8, CY + 1, 106], [11, 13, 8], 2, STEEL);
    blob(&mut g, [CX + 8, CY + 1, 106], [11, 13, 8], 2, STEEL);
    // Bright silver sheen highlights sweeping along both hair crests.
    blob(&mut g, [CX - 8, CY, 111], [6, 8, 2], 2, GLOW);
    blob(&mut g, [CX + 8, CY, 111], [6, 8, 2], 2, GLOW);
    // Swooping `八字` curtain bangs curving cleanly along the temples (clear of forehead/eyes!).
    limb(
        &mut g,
        [CX - 12, CY - 7, 104],
        [CX - 17, CY - 6, 88],
        4,
        STEEL,
    );
    limb(
        &mut g,
        [CX + 12, CY - 7, 104],
        [CX + 17, CY - 6, 88],
        4,
        STEEL,
    );
    // Crisp V-shaped center parting (`中分`) exposing the clean bright forehead & top parting crease!
    carve(&mut g, [27, 15, 49], [28, 21, 55]);
    carve(&mut g, [27, 16, 56], [28, 23, 59]);
    // Crisp dark center-parting line along top crown so Top-Down view reads `中分` immediately!
    paint_top(&mut g, 27, 28, 22, 33, 1, PUPIL);
    // Keep forehead skin bright & cleanly exposed under the V-parting.
    block(&mut g, [26, 20, 49], [29, 22, 50], BONE);
    g
}

/// Grand MilkFrog (终极奶蛙王 / 奶龙王): tall, upright chubby pear-shaped
/// butter-yellow MilkFrog hand-sculpted directly on a 56×56×60 boss grid to
/// match the office wall murals — smooth yellow skin (ZERO zebra stripes, ZERO
/// horns/tail), giant clean pale-cream oval belly, chubby flared arms clutching
/// its belly with dark olive-brown hands, wide-set stubby yellow legs & flat
/// olive-brown webbed feet, front-facing bulging mint-green-rimmed frog eyes,
/// huge dark-maroon laughing mouth with gleaming white upper teeth & coral-pink
/// tongue, and a neat compact royal golden crown perched on its smooth dome head.
fn milk_frog_king() -> Box<BossScratch> {
    let mut g = boss_blank();
    // 1. Flat dark olive-brown webbed frog feet & separated chubby yellow legs (z = 0..11).
    blob(&mut g, [CX - 14, CY - 8, 3], [10, 12, 3], 2, STEEL_LO);
    blob(&mut g, [CX + 14, CY - 8, 3], [10, 12, 3], 2, STEEL_LO);
    // Subtle toe notches on front edge of webbed feet.
    carve(&mut g, [19, 17, 0], [19, 18, 1]);
    carve(&mut g, [36, 17, 0], [36, 18, 1]);
    limb(&mut g, [CX - 14, CY - 1, 5], [CX - 14, CY + 1, 20], 8, BODY);
    limb(&mut g, [CX + 14, CY - 1, 5], [CX + 14, CY + 1, 20], 8, BODY);
    // 2. Smooth tall upright chubby pear silhouette (z = 8..51, ZERO horizontal bands!).
    //    Widest & roundest at the chubby lower belly, tapering smoothly into a dome head.
    blob(&mut g, [CX, CY + 1, 28], [32, 28, 17], 2, BODY);
    blob(&mut g, [CX, CY + 2, 39], [37, 33, 23], 2, BODY);
    blob(&mut g, [CX, CY + 1, 64], [31, 28, 22], 2, BODY);
    blob(&mut g, [CX, CY - 1, 86], [24, 22, 18], 2, BODY);
    // Soft rounded pear lower rump behind (pure smooth pear butt, zero tail!).
    blob(&mut g, [CX, CY + 15, 32], [25, 16, 16], 2, BODY);
    // 3. Giant smooth pale-cream oval belly curved seamlessly onto lower front (z = 11..32).
    paint_front(&mut g, 20, 35, 11, 13, 0, TRIM);
    paint_front(&mut g, 16, 39, 14, 17, 0, TRIM);
    paint_front(&mut g, 14, 41, 18, 25, 0, TRIM);
    paint_front(&mut g, 16, 39, 26, 29, 0, TRIM);
    paint_front(&mut g, 19, 36, 30, 32, 0, TRIM);
    // 4. Chubby yellow arms flaring playfully out & sweeping forward to clutch its
    //    laughing belly with dark olive-brown paws (exact mural pose!).
    limb(
        &mut g,
        [CX - 32, CY - 1, 64],
        [CX - 49, CY - 10, 48],
        7,
        BODY,
    );
    limb(
        &mut g,
        [CX - 49, CY - 10, 48],
        [CX - 18, CY - 32, 38],
        7,
        BODY,
    );
    limb(
        &mut g,
        [CX + 32, CY - 1, 64],
        [CX + 49, CY - 10, 48],
        7,
        BODY,
    );
    limb(
        &mut g,
        [CX + 49, CY - 10, 48],
        [CX + 18, CY - 32, 38],
        7,
        BODY,
    );
    // Cute rounded dark olive-brown hands resting right on the cream belly.
    blob(&mut g, [CX - 13, CY - 35, 37], [7, 6, 6], 2, STEEL_LO);
    blob(&mut g, [CX + 13, CY - 35, 37], [7, 6, 6], 2, STEEL_LO);
    // 5. Expressive roaring belly-laugh mouth on the upper front pear slope (z = 33..40).
    paint_front(&mut g, 22, 33, 33, 33, 1, INK);
    paint_front(&mut g, 20, 35, 34, 39, 1, INK);
    paint_front(&mut g, 21, 34, 39, 40, 1, EYE);
    paint_front(&mut g, 24, 31, 34, 36, 1, EMBER);
    // 6. Big iconic front-facing bulging mint-green-rimmed frog eyes + glossy pupils (z = 41..48).
    //    Set cleanly forward on the dome slope so BOTH 3D Front and Top-Down read MilkFrog immediately!
    blob(&mut g, [CX - 13, CY - 20, 89], [8, 6, 7], 2, ACCENT);
    blob(&mut g, [CX + 13, CY - 20, 89], [8, 6, 7], 2, ACCENT);
    blob(&mut g, [CX - 13, CY - 24, 89], [5, 3, 5], 2, EYE);
    blob(&mut g, [CX + 13, CY - 24, 89], [5, 3, 5], 2, EYE);
    blob(&mut g, [CX - 12, CY - 26, 88], [3, 2, 3], 2, PUPIL);
    blob(&mut g, [CX + 12, CY - 26, 88], [3, 2, 3], 2, PUPIL);
    // Surface-anchored specular white glints (never floating in empty space).
    let ly = front_of(&g, 21, 45);
    if ly >= 0 {
        put(&mut g, 21, ly, 45, EYE);
    }
    let ry = front_of(&g, 34, 45);
    if ry >= 0 {
        put(&mut g, 34, ry, 45, EYE);
    }
    // 7. Crisp classic royal golden crown perched neatly on the dome apex (z = 50..57).
    //    Solid band + clean triangular peaks + glowing emerald centerpiece jewel!
    ring(&mut g, [CX, CY - 1], [0, 0], [13, 12], 50, 51, BODY_LO);
    ring(&mut g, [CX, CY - 1], [6, 6], [14, 13], 52, 54, GOLD);
    // Classic 5-point royal crown crenellations (tapered points, solidly connected!).
    block(&mut g, [21, 22, 55], [23, 24, 56], GOLD);
    put(&mut g, 22, 23, 57, GOLD);
    block(&mut g, [26, 20, 55], [29, 22, 56], GOLD);
    block(&mut g, [27, 21, 57], [28, 22, 58], GOLD);
    block(&mut g, [32, 22, 55], [34, 24, 56], GOLD);
    put(&mut g, 33, 23, 57, GOLD);
    block(&mut g, [22, 30, 55], [24, 32, 56], GOLD);
    block(&mut g, [31, 30, 55], [33, 32, 56], GOLD);
    // Glowing emerald centerpiece jewel set right on the front crown band.
    paint_front(&mut g, 27, 28, 52, 54, 1, GLOW);
    g
}

/// PPT Overlord (画饼总监): hovering executive mech built around a colossal
/// 3-color holographic Pie-Chart core (gold / cyan / magenta) with a floating
/// exploded wedge, PPT slide-monitor head, flanking Gantt-bar wings, and a
/// blazing crimson laser-pointer scepter.
const fn pie_overlord_sculpt() -> Scratch {
    let mut g = blank();
    // Hovering executive thruster podium base.
    ring(&mut g, [CX, CY], [0, 0], [20, 16], 1, 3, STEEL_LO);
    ring(&mut g, [CX, CY], [12, 10], [18, 14], 0, 1, ACCENT);
    cyl(&mut g, 2, [CX, CY], 10, 3, 7, BODY_LO);
    // Colossal 3D Pie-Chart Torso Disc facing the camera.
    blob(&mut g, [CX, CY + 2, 28], [22, 11, 20], 2, BODY);
    bands(&mut g, BODY, BODY_HI, BODY_LO, 18, 4);
    // Paint three unmistakable Pie-Chart wedges across the front disc face:
    // Top-left GOLD slice, Top-right CYAN slice, Bottom MAGENTA slice!
    paint_front(&mut g, 17, 27, 14, 23, 2, GOLD);
    paint_front(&mut g, 28, 38, 14, 23, 2, ACCENT);
    paint_front(&mut g, 18, 37, 7, 13, 2, TRIM);
    // Crisp dark divider spokes + luminous hub center dot.
    paint_front(&mut g, 27, 28, 14, 23, 2, INK);
    paint_front(&mut g, 17, 38, 13, 14, 2, INK);
    paint_front(&mut g, 26, 29, 13, 16, 3, EYE);
    // Exploded 3D golden wedge jutting proudly forward from the top-left slice!
    block(&mut g, [19, 17, 15], [26, 22, 21], GOLD);
    block(&mut g, [20, 16, 16], [25, 17, 20], EYE);
    // Executive PPT-slide monitor head crowned with a glowing top-down 3-color pie hologram!
    block(&mut g, [19, 21, 23], [36, 33, 28], BODY);
    block(&mut g, [20, 20, 24], [35, 22, 28], EYE);
    // Glowing KPI upward bar-chart eyes on the slide face!
    block(&mut g, [22, 19, 25], [24, 20, 27], ACCENT);
    block(&mut g, [26, 19, 25], [28, 20, 27], GOLD);
    block(&mut g, [30, 19, 25], [32, 20, 28], EMBER);
    // Top-down holographic 3-slice Pie-Chart emblem inlaid boldly across the roof crown (z=29..30)!
    block(&mut g, [19, 21, 29], [27, 27, 30], GOLD);
    block(&mut g, [28, 21, 29], [36, 27, 30], ACCENT);
    block(&mut g, [19, 28, 29], [36, 33, 30], TRIM_HI);
    block(&mut g, [27, 21, 30], [28, 27, 30], INK);
    block(&mut g, [19, 27, 30], [36, 27, 30], INK);
    block(&mut g, [27, 26, 30], [28, 28, 30], EYE);
    // Floating Gantt-bar wings flanking left & right (clean silhouette gaps).
    block(&mut g, [2, 26, 21], [14, 30, 24], GOLD);
    block(&mut g, [4, 27, 15], [15, 31, 18], ACCENT);
    block(&mut g, [1, 28, 9], [12, 32, 12], TRIM);
    block(&mut g, [41, 26, 21], [53, 30, 24], ACCENT);
    block(&mut g, [40, 27, 15], [51, 31, 18], TRIM);
    block(&mut g, [43, 28, 9], [54, 32, 12], GOLD);
    // Right presenter arm holding a glowing crimson laser-pointer scepter!
    limb(
        &mut g,
        [CX + 22, CY - 4, 24],
        [CX + 30, CY - 14, 22],
        4,
        STEEL_LO,
    );
    limb(
        &mut g,
        [CX + 30, CY - 14, 12],
        [CX + 32, CY - 20, 38],
        2,
        STEEL,
    );
    blob(&mut g, [CX + 32, CY - 20, 42], [4, 4, 4], 2, EMBER);
    put(&mut g, 44, 18, 22, EYE);
    g
}

/// Resampled to 54x36x54 cells so the Pie-Chart core reads as a true circle and towers over the arena!
fn pie_overlord() -> Box<PieOverlordGrid> {
    let src = pie_overlord_sculpt();
    resample_boxed::<56, 56, 32, 54, 36, 54>(&src, window(&src))
}

// ------------------------------------------------------------- the bakes ---

voxel_model!(
    INTERN,
    intern(),
    256,
    slots(Palette::new([86, 112, 168], [58, 48, 60], [250, 200, 70]))
);
voxel_model!(
    OVERTIME_MONK,
    overtime_monk(),
    256,
    slots(Palette::new([132, 134, 140], [96, 70, 52], [120, 220, 250]))
);
voxel_model!(
    BURNOUT,
    burnout(),
    256,
    slots(Palette::new([150, 146, 142], [90, 86, 84], [255, 120, 40]))
);
voxel_model!(
    NIGHT_OWL,
    night_owl(),
    256,
    slots(Palette::new([70, 78, 110], [226, 232, 244], [250, 214, 96]))
);
voxel_model!(
    RUBBER_DUCK,
    rubber_duck(),
    256,
    slots(Palette::new(
        [250, 214, 60],
        [244, 240, 232],
        [250, 140, 40]
    ))
);
voxel_model!(
    STACK_FRAME,
    stack_frame(),
    256,
    slots(Palette::new(
        [110, 200, 190],
        [60, 80, 100],
        [250, 250, 240]
    ))
);
voxel_model!(
    NULL_POINTER,
    null_pointer(),
    256,
    slots(Palette::new([150, 130, 220], [200, 190, 250], [20, 16, 30]))
);
voxel_model!(
    GARBAGE_COLLECTOR,
    garbage_collector(),
    256,
    slots(Palette::new([96, 190, 96], [60, 70, 80], [250, 220, 80]))
);

voxel_model!(
    DEADLINE,
    deadline(),
    256,
    slots(Palette::new([70, 74, 86], [200, 60, 60], [250, 200, 70]))
);
voxel_model!(
    MEETING,
    meeting(),
    256,
    slots(Palette::new([90, 110, 150], [150, 100, 70], [220, 80, 70]))
);
voxel_model!(
    INBOX,
    inbox(),
    256,
    slots(Palette::new(
        [236, 226, 200],
        [180, 150, 110],
        [220, 70, 60]
    ))
);
voxel_model!(
    TICKET,
    ticket(),
    256,
    slots(Palette::new(
        [240, 236, 226],
        [120, 120, 130],
        [80, 160, 220]
    ))
);
voxel_model!(
    PING,
    ping(),
    256,
    slots(Palette::new([120, 130, 150], [70, 80, 100], [90, 220, 250]))
);
voxel_model!(
    LAG,
    lag(),
    256,
    slots(Palette::new(
        [140, 120, 200],
        [190, 180, 230],
        [120, 250, 200]
    ))
);
voxel_model!(
    CACHE,
    cache(),
    256,
    slots(Palette::new([130, 110, 90], [160, 120, 70], [200, 160, 60]))
);
voxel_model!(
    LEAK,
    leak(),
    256,
    slots(Palette::new(
        [150, 160, 170],
        [90, 100, 110],
        [70, 180, 250]
    ))
);
voxel_model!(
    FRAGMENT,
    fragment(),
    256,
    slots(Palette::new(
        [150, 160, 190],
        [100, 110, 140],
        [250, 250, 200]
    ))
);
voxel_model!(
    DAEMON,
    daemon(),
    256,
    slots(Palette::new([120, 60, 70], [70, 40, 50], [250, 200, 90]))
);
voxel_model!(
    ZOMBIE_PROC,
    zombie_proc(),
    256,
    slots(Palette::new([130, 136, 130], [90, 96, 90], [200, 60, 60]))
);
voxel_model!(
    ORPHAN_PROC,
    orphan_proc(),
    256,
    slots(Palette::new(
        [150, 160, 170],
        [100, 110, 120],
        [250, 220, 120]
    ))
);
voxel_model!(
    SEMAPHORE,
    semaphore(),
    256,
    slots(Palette::new([220, 60, 60], [70, 74, 86], [80, 220, 120]))
);
voxel_model!(
    MUTEX,
    mutex(),
    256,
    slots(Palette::new([230, 180, 60], [90, 80, 60], [250, 240, 200]))
);
voxel_model!(
    RACE_CONDITION,
    race_condition(),
    256,
    slots(Palette::new([230, 90, 60], [60, 130, 220], [250, 250, 240]))
);
voxel_model!(
    OVERFLOW,
    overflow(),
    256,
    slots(Palette::new([110, 130, 160], [200, 160, 60], [220, 80, 70]))
);
voxel_model!(
    UNDERFLOW,
    underflow(),
    256,
    slots(Palette::new([90, 100, 120], [50, 56, 70], [150, 120, 250]))
);
voxel_model!(
    SEGFAULT,
    segfault(),
    256,
    slots(Palette::new(
        [220, 226, 236],
        [150, 160, 180],
        [230, 60, 60]
    ))
);
voxel_model!(
    PANIC,
    panic(),
    256,
    slots(Palette::new([230, 50, 50], [150, 30, 30], [250, 220, 90]))
);
voxel_model!(
    ASSERT_JUDGE,
    assert_judge(),
    256,
    slots(Palette::new([50, 46, 60], [200, 170, 90], [90, 220, 120]))
);
voxel_model!(
    TODO,
    todo(),
    256,
    slots(Palette::new(
        [250, 220, 90],
        [250, 240, 160],
        [250, 170, 60]
    ))
);
voxel_model!(
    FIXME,
    fixme(),
    256,
    slots(Palette::new([236, 226, 200], [90, 90, 100], [230, 70, 60]))
);
voxel_model!(
    DEPRECATED,
    deprecated(),
    256,
    slots(Palette::new(
        [170, 180, 200],
        [220, 226, 240],
        [120, 140, 200]
    ))
);
voxel_model!(
    LEGACY,
    legacy(),
    256,
    slots(Palette::new([70, 74, 84], [50, 54, 62], [120, 250, 200]))
);

voxel_model_boxed!(
    DEADLINE_BOSS,
    deadline_boss(),
    256,
    slots(Palette::new([60, 64, 76], [200, 60, 60], [250, 200, 70])),
);
voxel_model_boxed!(
    SCOPE_CREEP,
    scope_creep(),
    256,
    slots(Palette::new([90, 110, 90], [200, 190, 120], [250, 220, 90])),
);
voxel_model_boxed!(
    BURNOUT_BOSS,
    burnout_boss(),
    256,
    slots(Palette::new([120, 116, 112], [80, 76, 74], [255, 120, 40])),
);
voxel_model_boxed!(
    MERGE_HELL,
    merge_hell(),
    256,
    slots(Palette::new([90, 130, 90], [60, 90, 60], [250, 220, 90])),
);
voxel_model_boxed!(
    PROD_OUTAGE,
    prod_outage(),
    256,
    slots(Palette::new([80, 84, 96], [50, 54, 64], [250, 60, 50])),
);
voxel_model_boxed!(KUN_IDOL, kun_idol(), 256, kun_idol_palette());
voxel_model_boxed!(MILK_FROG_KING, milk_frog_king(), 256, milk_frog_palette());
voxel_model_boxed!(
    PIE_OVERLORD,
    pie_overlord(),
    256,
    slots(Palette::new([52, 60, 92], [236, 78, 134], [52, 222, 232])),
);

/// The model for a roster id from `crate::data::roster`, or `None` for an id
/// the roster does not define. O(1), no allocation, a reference to a
/// compile-time static.
pub fn roster_model(id: u16) -> Option<&'static super::VoxelModel> {
    Some(match id {
        100 => &INTERN,
        101 => &OVERTIME_MONK,
        102 => &BURNOUT,
        103 => &NIGHT_OWL,
        104 => &RUBBER_DUCK,
        105 => &STACK_FRAME,
        106 => &NULL_POINTER,
        107 => &GARBAGE_COLLECTOR,
        200 => &DEADLINE,
        201 => &MEETING,
        202 => &INBOX,
        203 => &TICKET,
        204 => &PING,
        205 => &LAG,
        206 => &CACHE,
        207 => &LEAK,
        208 => &FRAGMENT,
        209 => &DAEMON,
        210 => &ZOMBIE_PROC,
        211 => &ORPHAN_PROC,
        212 => &SEMAPHORE,
        213 => &MUTEX,
        214 => &RACE_CONDITION,
        215 => &OVERFLOW,
        216 => &UNDERFLOW,
        217 => &SEGFAULT,
        218 => &PANIC,
        219 => &ASSERT_JUDGE,
        220 => &TODO,
        221 => &FIXME,
        222 => &DEPRECATED,
        223 => &LEGACY,
        300 => &DEADLINE_BOSS,
        301 => &SCOPE_CREEP,
        302 => &BURNOUT_BOSS,
        303 => &MERGE_HELL,
        304 => &PROD_OUTAGE,
        305 => &KUN_IDOL,
        306 => &MILK_FROG_KING,
        307 => &PIE_OVERLORD,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{ROSTER_BOSSES, ROSTER_CHARS, ROSTER_MOBS};

    fn roster_ids() -> Vec<u16> {
        ROSTER_CHARS
            .iter()
            .map(|def| def.id)
            .chain(ROSTER_MOBS.iter().map(|def| def.id))
            .chain(ROSTER_BOSSES.iter().map(|def| def.id))
            .collect()
    }

    #[test]
    fn every_roster_id_resolves_to_its_own_static() {
        let ids = roster_ids();
        let models: Vec<_> = ids.iter().map(|id| roster_model(*id).unwrap()).collect();
        for (i, a) in models.iter().enumerate() {
            for b in &models[i + 1..] {
                assert!(!std::ptr::eq(*a, *b), "two roster ids share a model");
            }
        }
        assert!(roster_model(1).is_none(), "an id outside the roster");
        assert!(roster_model(299).is_none(), "an id outside the roster");
    }

    #[test]
    fn roster_stacks_fit_the_stage_limits() {
        for id in roster_ids() {
            let m = roster_model(id).unwrap();
            let [w, d, h] = m.stack.extent();
            let max_h = if id >= 300 { 64 } else { 32 };
            assert!(
                w <= 64 && d <= 64 && h <= max_h,
                "roster {id} extent {w}x{d}x{h} (max_h={max_h})"
            );
            assert_eq!(m.layers, h, "roster {id} layer count");
            assert!(m.stack.spacing_q8() > 0, "roster {id} spacing");
            let pivot = m.stack.pivot_q8();
            assert_eq!(pivot[0], i32::from(w) * 128, "roster {id} x pivot");
            assert_eq!(pivot[1], i32::from(d) * 128, "roster {id} y pivot");
            assert_eq!(pivot[2], 0, "roster {id} z pivot");
            for level in m.stack.levels() {
                assert_eq!(level.step(), 1, "roster {id} level step");
            }
        }
    }

    #[test]
    fn roster_banks_match_the_stack_palette() {
        for id in roster_ids() {
            let m = roster_model(id).unwrap();
            let palette = m.stack.palette();
            assert!(
                !palette.is_empty() && palette.len() <= 64,
                "roster {id} palette size"
            );
            assert_eq!(m.light.len(), palette.len(), "roster {id} light bank");
            assert_eq!(m.dark.len(), palette.len(), "roster {id} dark bank");
            for (i, rgba) in palette.iter().enumerate() {
                assert_eq!(rgba[3], 255, "roster {id} palette alpha");
                assert_eq!(
                    m.light[i],
                    u32::from_le_bytes(*rgba),
                    "roster {id} lit slot {i}"
                );
                assert_eq!(m.dark[i] >> 24, 255, "roster {id} shaded alpha");
            }
            assert_eq!(m.outline >> 24, 255, "roster {id} outline alpha");
        }
    }

    #[test]
    fn roster_footprints_track_collision_radii() {
        let mut far = Vec::new();
        for id in roster_ids() {
            let m = roster_model(id).unwrap();
            let sim = if id < 200 {
                crate::sim::stats::PLAYER_RADIUS.to_f32()
            } else {
                let def = ROSTER_MOBS
                    .iter()
                    .chain(ROSTER_BOSSES.iter())
                    .find(|def| def.id == id)
                    .unwrap();
                def.radius as f32
            };
            let radius = m.radius.to_f32();
            let ratio = radius / sim;
            println!(
                "roster {id}: footprint {radius:.1} vs collision {sim:.1} ({ratio:.2}), {} layers",
                m.layers
            );
            if !(0.7..=1.45).contains(&ratio) {
                far.push(format!(
                    "roster {id} footprint {radius:.1} is far from collision radius {sim:.1}"
                ));
            }
        }
        assert!(far.is_empty(), "{}", far.join("; "));
    }
}
