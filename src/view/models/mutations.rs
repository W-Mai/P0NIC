//! The parts a run's items dress the hero in: hats, back pieces, orbiters, the
//! aura cubes, the ground shadow and the morph sparkle.
//!
//! Every part is a small sculpt on the same sixteen-slot palette and the same
//! one-world-unit voxel as the cast, so a mutated hero still reads as one of
//! them. The stage places them relative to the hero's pose.

use super::palette::{
    ACCENT, ACCENT_HI, BODY, BODY_HI, BODY_LO, BONE, EYE, GLOW, GOLD, INK, PUPIL, SLOTS, STEEL,
    STEEL_LO, TRIM, TRIM_HI, dark_bank, light_bank, outline_color, slots,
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

/// One faceted crystal shard of a ground aura ring (bright core + tapering tips).
const fn aura_cube() -> Scratch {
    let mut g = blank();
    block(&mut g, [27, 27, 1], [28, 28, 6], BODY_HI);
    block(&mut g, [26, 27, 3], [29, 28, 4], GLOW);
    block(&mut g, [27, 26, 3], [28, 29, 4], GLOW);
    put(&mut g, 27, 27, 4, EYE);
    put(&mut g, 28, 28, 4, EYE);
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

// --- 3-Piece Transformation bespoke voxel parts ----------------------------

/// Cyber Cat God headband with twin pointed glowing neon cat ears.
const fn cat_ears() -> Scratch {
    let mut g = blank();
    // Sleek headband across the crown.
    ring(&mut g, [CX, CY], [11, 10], [15, 13], 1, 3, BODY);
    ring(&mut g, [CX, CY], [12, 11], [15, 13], 3, 3, TRIM);
    // Two tall pointed cat ears with neon inner triangles.
    let mut side = -1;
    while side <= 1 {
        let s = side;
        limb(&mut g, [CX + s * 8, CY, 5], [CX + s * 13, CY, 22], 5, BODY);
        limb(
            &mut g,
            [CX + s * 16, CY, 5],
            [CX + s * 13, CY, 22],
            4,
            BODY_HI,
        );
        // Glowing inner ear facing forward (`y < CY`).
        limb(
            &mut g,
            [CX + s * 12, CY - 3, 8],
            [CX + s * 13, CY - 2, 18],
            3,
            GLOW,
        );
        blob(&mut g, [CX + s * 13, CY, 23], [2, 2, 2], 2, TRIM_HI);
        side += 2;
    }
    g
}

/// Cyber Cat God levitating S-curved holographic tail with neon bands.
const fn cyber_tail() -> Scratch {
    let mut g = blank();
    // Sweeps back (+Y) and arcs upward into a glowing hooked tip.
    limb(&mut g, [CX, CY - 2, 6], [CX, CY + 10, 12], 3, BODY);
    limb(&mut g, [CX, CY + 10, 12], [CX + 5, CY + 18, 24], 3, BODY_HI);
    limb(
        &mut g,
        [CX + 5, CY + 18, 24],
        [CX + 2, CY + 14, 34],
        3,
        TRIM_HI,
    );
    // Neon segment collars + luminous cyan tip.
    blob(&mut g, [CX, CY + 6, 10], [4, 4, 2], 2, TRIM);
    blob(&mut g, [CX + 3, CY + 15, 19], [4, 4, 2], 2, ACCENT);
    blob(&mut g, [CX + 2, CY + 13, 35], [4, 4, 4], 2, GLOW);
    g
}

/// Cyber Cat God orbiting mini laser-cat drone.
const fn laser_cat() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 8], [7, 6, 6], 2, BODY);
    // Mini pointed ears.
    limb(&mut g, [CX - 5, CY, 11], [CX - 7, CY, 19], 3, BODY_HI);
    limb(&mut g, [CX + 5, CY, 11], [CX + 7, CY, 19], 3, BODY_HI);
    put(&mut g, 25, 27, 7, TRIM_HI);
    put(&mut g, 30, 27, 7, TRIM_HI);
    // Glowing cyan visor eyes on front (`y < CY`).
    paint_front(&mut g, 25, 26, 4, 5, 1, GLOW);
    paint_front(&mut g, 29, 30, 4, 5, 1, GLOW);
    // Tiny neon thruster glow underneath.
    blob(&mut g, [CX, CY, 2], [3, 3, 2], 2, ACCENT_HI);
    g
}

/// AGI Singularity holographic wrap visor with twin neural antennae.
const fn agi_visor() -> Scratch {
    let mut g = blank();
    // Curved dark-chrome visor frame across the front.
    block(&mut g, [18, 21, 2], [37, 25, 11], BODY);
    block(&mut g, [19, 20, 4], [36, 23, 9], STEEL_LO);
    // Glowing cyan matrix eye bar + central singularity core dot.
    block(&mut g, [20, 19, 5], [35, 21, 7], GLOW);
    block(&mut g, [27, 19, 4], [28, 20, 8], EYE);
    // Twin vertical neural antennae with glowing tips.
    limb(&mut g, [CX - 16, CY - 6, 9], [CX - 19, CY - 4, 26], 2, TRIM);
    limb(&mut g, [CX + 16, CY - 6, 9], [CX + 19, CY - 4, 26], 2, TRIM);
    blob(&mut g, [CX - 19, CY - 4, 27], [3, 3, 3], 2, GLOW);
    blob(&mut g, [CX + 19, CY - 4, 27], [3, 3, 3], 2, GLOW);
    g
}

/// AGI Singularity geometric neon neural-network seraph wings.
const fn neural_wings() -> Scratch {
    let mut g = blank();
    // Central neural spine hub.
    blob(&mut g, [CX, CY, 14], [4, 4, 6], 4, STEEL);
    blob(&mut g, [CX, CY, 14], [3, 5, 3], 2, GLOW);
    let mut side = -1;
    while side <= 1 {
        let s = side;
        // Upper crystalline wing rib + glowing cyan feather beam.
        limb(
            &mut g,
            [CX + s * 4, CY, 16],
            [CX + s * 22, CY + 6, 30],
            3,
            BODY,
        );
        limb(
            &mut g,
            [CX + s * 22, CY + 6, 30],
            [CX + s * 36, CY + 10, 22],
            2,
            GLOW,
        );
        // Mid synaptic beam.
        limb(
            &mut g,
            [CX + s * 6, CY + 2, 13],
            [CX + s * 32, CY + 8, 14],
            2,
            ACCENT,
        );
        // Lower violet truss.
        limb(
            &mut g,
            [CX + s * 6, CY + 2, 9],
            [CX + s * 24, CY + 8, 4],
            2,
            TRIM,
        );
        // Cross-links forming a glowing neural web.
        limb(
            &mut g,
            [CX + s * 22, CY + 6, 30],
            [CX + s * 18, CY + 6, 13],
            1,
            GLOW,
        );
        limb(
            &mut g,
            [CX + s * 18, CY + 6, 13],
            [CX + s * 24, CY + 8, 4],
            1,
            TRIM_HI,
        );
        // Luminous synaptic nodes at joints and tips.
        blob(&mut g, [CX + s * 22, CY + 6, 30], [3, 3, 3], 2, GLOW);
        blob(&mut g, [CX + s * 36, CY + 10, 22], [3, 3, 3], 2, EYE);
        blob(&mut g, [CX + s * 32, CY + 8, 14], [3, 3, 3], 2, GLOW);
        blob(&mut g, [CX + s * 24, CY + 8, 4], [3, 3, 3], 2, TRIM_HI);
        side += 2;
    }
    g
}

/// AGI Singularity orbiting glowing tensor octahedron with violet gyro ring.
const fn neural_node() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 10], [5, 5, 7], 2, GLOW);
    ring(&mut g, [CX, CY], [8, 8], [11, 11], 4, 5, TRIM);
    blob(&mut g, [CX, CY, 18], [2, 2, 2], 2, EYE);
    blob(&mut g, [CX, CY, 2], [2, 2, 2], 2, EYE);
    g
}

/// Zen Capybara iconic plump voxel tangerine balanced atop the head.
const fn tangerine() -> Scratch {
    let mut g = blank();
    // Plump oblate orange fruit with warm highlight top.
    blob(&mut g, [CX, CY, 10], [11, 11, 8], 2, BODY);
    blob(&mut g, [CX - 3, CY - 3, 14], [4, 4, 3], 2, BODY_HI);
    // Tiny dark navel dimple + wooden stem.
    put(&mut g, 27, 27, 9, INK);
    put(&mut g, 28, 27, 9, INK);
    limb(&mut g, [CX, CY, 17], [CX + 2, CY, 23], 2, INK);
    // Two vivid emerald leaves fanning outward.
    limb(&mut g, [CX + 2, CY, 21], [CX + 12, CY - 2, 25], 3, TRIM);
    limb(
        &mut g,
        [CX + 10, CY - 2, 25],
        [CX + 16, CY - 3, 23],
        2,
        TRIM_HI,
    );
    limb(&mut g, [CX, CY, 20], [CX - 9, CY + 2, 24], 2, TRIM);
    g
}

/// Zen Capybara radiant golden-jade lotus mandala ring behind the shoulders.
const fn lotus_halo() -> Scratch {
    let mut g = blank();
    // Vertical 8-petal lotus ring in XZ plane behind the hero's back.
    let petals: [(i32, i32); 8] = [
        (0, 14),
        (10, 10),
        (14, 0),
        (10, -10),
        (0, -14),
        (-10, -10),
        (-14, 0),
        (-10, 10),
    ];
    let mut i = 0;
    while i < petals.len() {
        let (dx, dz) = petals[i];
        let next = petals[(i + 1) % petals.len()];
        // Golden ring rim connecting adjacent petals.
        limb(
            &mut g,
            [CX + dx, CY, 18 + dz],
            [CX + next.0, CY, 18 + next.1],
            2,
            GOLD,
        );
        // Radiating petal tip (alternating luminous gold and zen jade).
        let col = if i % 2 == 0 { GLOW } else { TRIM };
        limb(
            &mut g,
            [CX + dx, CY, 18 + dz],
            [CX + dx * 3 / 2, CY + 1, 18 + dz * 3 / 2],
            3,
            col,
        );
        i += 1;
    }
    g
}

/// Zen Capybara orbiting golden-jade prayer orb.
const fn zen_orb() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 8], [5, 5, 5], 2, BODY);
    ring(&mut g, [CX, CY], [6, 6], [8, 8], 3, 4, TRIM);
    blob(&mut g, [CX, CY, 11], [2, 2, 2], 2, GLOW);
    g
}

/// P0 Firefight Mech armored crimson-gold visor helmet with hazard beacons.
const fn mech_helm() -> Scratch {
    let mut g = blank();
    // Armored crimson dome cap + gold central crest fin.
    blob(&mut g, [CX, CY, 8], [13, 13, 8], 4, BODY);
    block(&mut g, [26, 20, 7], [29, 34, 13], GOLD);
    // Glowing amber tactical slit visor on the front face.
    block(&mut g, [20, 19, 3], [35, 22, 6], GLOW);
    // Twin shoulder-top flashing emergency beacons.
    cyl(&mut g, 2, [CX - 14, CY], 4, 5, 11, STEEL);
    cyl(&mut g, 2, [CX + 14, CY], 4, 5, 11, STEEL);
    blob(&mut g, [CX - 14, CY, 23], [4, 4, 3], 2, GLOW);
    blob(&mut g, [CX + 14, CY, 23], [4, 4, 3], 2, GLOW);
    g
}

/// P0 Firefight Mech exo-backpack with heavy shoulder pauldrons & twin cannons.
const fn mech_pauldrons() -> Scratch {
    let mut g = blank();
    // Central heavy reactor backpack + amber core.
    block(&mut g, [21, 24, 3], [34, 32, 16], STEEL_LO);
    block(&mut g, [23, 25, 5], [32, 33, 14], BODY);
    block(&mut g, [26, 32, 8], [29, 34, 11], GLOW);
    // Twin massive armored crimson-gold shoulder pauldrons + forward foam cannons.
    let mut side = -1;
    while side <= 1 {
        let s = side;
        blob(&mut g, [CX + s * 18, CY + 2, 20], [8, 9, 8], 4, BODY);
        blob(&mut g, [CX + s * 18, CY + 2, 26], [7, 8, 3], 4, GOLD);
        // Forward-pointing cannon barrel (along Y toward y=0).
        cyl(&mut g, 1, [CX + s * 18, 29], 4, 12, 30, STEEL);
        // Gold muzzle ring & glowing hot tip.
        cyl(&mut g, 1, [CX + s * 18, 29], 5, 11, 13, GOLD);
        blob(&mut g, [CX + s * 18, 22, 29], [3, 2, 3], 2, GLOW);
        side += 2;
    }
    g
}

/// Capital Reaper sleek obsidian executive shades with gleaming reflection.
const fn exec_shades() -> Scratch {
    let mut g = blank();
    // Wraparound golden top frame & bridge.
    block(&mut g, [17, 21, 9], [38, 24, 10], GOLD);
    // Left and right obsidian lenses.
    block(&mut g, [18, 20, 4], [26, 23, 9], PUPIL);
    block(&mut g, [29, 20, 4], [37, 23, 9], PUPIL);
    // Crisp white specular slash across each lens.
    put(&mut g, 20, 20, 8, EYE);
    put(&mut g, 21, 20, 7, EYE);
    put(&mut g, 22, 20, 6, EYE);
    put(&mut g, 31, 20, 8, EYE);
    put(&mut g, 32, 20, 7, EYE);
    put(&mut g, 33, 20, 6, EYE);
    // Glowing crimson ticker earpiece dot on right temple.
    blob(&mut g, [CX + 21, CY - 8, 16], [3, 3, 3], 2, GLOW);
    g
}

/// Capital Reaper high-collar obsidian cape with crimson lining & gold trim.
const fn capital_cape() -> Scratch {
    let mut g = blank();
    // Sweeping dark executive cape flaring backward and downward.
    let mut z = 1;
    while z <= 17 {
        let spread = 14 - z / 3;
        let back = 26 + (17 - z) / 2;
        block(
            &mut g,
            [28 - spread, back, z],
            [27 + spread, back + 2, z],
            BODY,
        );
        block(
            &mut g,
            [29 - spread, back - 1, z],
            [26 + spread, back, z],
            ACCENT,
        );
        z += 1;
    }
    // Sleek upturned gold-trimmed executive collar wings (kept clear of stacked helmets).
    limb(&mut g, [CX - 10, CY, 22], [CX - 16, CY - 2, 33], 3, BODY);
    limb(&mut g, [CX + 10, CY, 22], [CX + 16, CY - 2, 33], 3, BODY);
    limb(
        &mut g,
        [CX - 10, CY - 1, 24],
        [CX - 15, CY - 3, 33],
        2,
        GOLD,
    );
    limb(
        &mut g,
        [CX + 10, CY - 1, 24],
        [CX + 15, CY - 3, 33],
        2,
        GOLD,
    );
    g
}

/// Capital Reaper orbiting dual glowing K-line stock candlestick bars.
const fn kline_halo() -> Scratch {
    let mut g = blank();
    // Tall blazing crimson bull candle + upper/lower wick.
    block(&mut g, [22, 26, 4], [26, 30, 14], BODY);
    block(&mut g, [23, 27, 6], [25, 29, 12], BODY_HI);
    block(&mut g, [24, 28, 1], [24, 28, 18], GOLD);
    // Adjacent emerald hedge candle + wick.
    block(&mut g, [29, 26, 2], [33, 30, 9], TRIM);
    block(&mut g, [30, 27, 4], [32, 29, 7], TRIM_HI);
    block(&mut g, [31, 28, 0], [31, 28, 13], GLOW);
    g
}

/// Tri-Phase Alchemist brass-and-emerald tri-lens alchemy goggles.
const fn alch_goggles() -> Scratch {
    let mut g = blank();
    // Dark leather head strap & brass bridge
    block(&mut g, [19, 21, 3], [36, 24, 5], STEEL_LO);
    block(&mut g, [25, 19, 3], [30, 21, 5], GOLD);
    // Left emerald lens housing + glowing cyan ocular
    block(&mut g, [20, 18, 2], [25, 21, 7], GOLD);
    block(&mut g, [21, 17, 3], [24, 19, 6], ACCENT);
    put(&mut g, 22, 17, 5, EYE);
    // Right amber lens housing + glowing catalyst ocular
    block(&mut g, [30, 18, 2], [35, 21, 7], GOLD);
    block(&mut g, [31, 17, 3], [34, 19, 6], BODY);
    put(&mut g, 32, 17, 5, GLOW);
    // Center flip-up magnifying loupe on brow
    block(&mut g, [26, 18, 7], [29, 20, 10], TRIM);
    put(&mut g, 27, 17, 8, GLOW);
    g
}

/// Tri-Phase Alchemist triple glass reagent canisters strapped to the back.
const fn alch_canisters() -> Scratch {
    let mut g = blank();
    // Brass manifold harness frame
    block(&mut g, [19, 25, 3], [36, 28, 15], STEEL_LO);
    block(&mut g, [20, 25, 5], [35, 28, 6], GOLD);
    block(&mut g, [20, 25, 13], [35, 28, 14], GOLD);
    // Left cryo vial (cyan), center catalyst vial (emerald glow), right coffee vial (amber)
    block(&mut g, [20, 27, 3], [23, 30, 16], ACCENT);
    block(&mut g, [21, 28, 4], [22, 29, 15], GLOW);
    block(&mut g, [26, 27, 4], [29, 31, 18], BODY);
    block(&mut g, [27, 28, 5], [28, 30, 17], BODY_HI);
    block(&mut g, [32, 27, 3], [35, 30, 16], TRIM);
    block(&mut g, [33, 28, 4], [34, 29, 15], TRIM_HI);
    // Top pressure caps
    put(&mut g, 21, 28, 17, GOLD);
    put(&mut g, 27, 29, 19, EYE);
    put(&mut g, 33, 28, 17, GOLD);
    g
}

/// Tri-Phase Alchemist hovering crystalline reagent flask orbiter.
const fn alch_flask() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 5], [4, 4, 4], 2, BODY);
    blob(&mut g, [CX, CY, 5], [2, 2, 2], 2, GLOW);
    block(&mut g, [26, 26, 9], [29, 29, 13], STEEL);
    block(&mut g, [26, 26, 13], [29, 29, 14], GOLD);
    put(&mut g, 27, 26, 6, EYE);
    g
}

/// Void Kernel floating jagged obsidian-magenta singularity crown.
const fn void_crown() -> Scratch {
    let mut g = blank();
    ring(&mut g, [CX, CY], [7, 7], [10, 10], 2, 4, BODY_LO);
    // Four tall obsidian spires with glowing cyan event-horizon tips
    block(&mut g, [26, 18, 4], [29, 20, 13], BODY);
    put(&mut g, 27, 18, 14, GLOW);
    block(&mut g, [26, 35, 4], [29, 37, 11], BODY_LO);
    put(&mut g, 27, 36, 12, ACCENT_HI);
    block(&mut g, [18, 26, 4], [20, 29, 11], BODY);
    put(&mut g, 19, 27, 12, ACCENT);
    block(&mut g, [35, 26, 4], [37, 29, 11], BODY);
    put(&mut g, 36, 27, 12, ACCENT);
    // Floating center singularity core orb
    blob(&mut g, [CX, CY, 9], [3, 3, 3], 2, INK);
    ring(&mut g, [CX, CY], [3, 3], [4, 4], 9, 9, GLOW);
    g
}

/// Void Kernel vertical obsidian gravitational halo ring behind shoulders.
const fn void_ring() -> Scratch {
    let mut g = blank();
    // Vertical glowing accretion arc (x = 16..39, z = 2..24)
    block(&mut g, [18, 27, 6], [20, 29, 19], BODY_LO);
    block(&mut g, [35, 27, 6], [37, 29, 19], BODY_LO);
    block(&mut g, [20, 27, 3], [35, 29, 5], BODY);
    block(&mut g, [20, 27, 20], [35, 29, 22], BODY);
    // Glowing inner cyan-magenta rift rim
    block(&mut g, [20, 27, 7], [21, 28, 18], TRIM_HI);
    block(&mut g, [34, 27, 7], [35, 28, 18], TRIM_HI);
    block(&mut g, [22, 27, 5], [33, 28, 6], GLOW);
    block(&mut g, [22, 27, 19], [33, 28, 20], GLOW);
    g
}

/// Void Kernel hovering obsidian reality-tear crystal shard orbiter.
const fn void_shard() -> Scratch {
    let mut g = blank();
    cone(&mut g, [CX, CY], [3, 3], [1, 1], 7, 15, BODY);
    cone(&mut g, [CX, CY], [1, 1], [3, 3], 1, 7, BODY_LO);
    ring(&mut g, [CX, CY], [3, 3], [4, 4], 7, 8, GLOW);
    put(&mut g, 27, 26, 11, EYE);
    g
}

/// 996 Overdrive swept crimson-gold twin turbo exhaust horns.
const fn overdrive_horns() -> Scratch {
    let mut g = blank();
    // Sleek racing brow visor band
    block(&mut g, [20, 19, 2], [35, 22, 5], BODY_LO);
    block(&mut g, [22, 18, 3], [33, 19, 4], GLOW);
    // Swept twin crimson-gold overclock horns angling fiercely outward & back
    limb(&mut g, [CX - 7, CY - 4, 5], [CX - 15, CY + 2, 12], 3, BODY);
    limb(
        &mut g,
        [CX - 15, CY + 2, 12],
        [CX - 19, CY + 7, 18],
        2,
        GOLD,
    );
    limb(&mut g, [CX + 7, CY - 4, 5], [CX + 15, CY + 2, 12], 3, BODY);
    limb(
        &mut g,
        [CX + 15, CY + 2, 12],
        [CX + 19, CY + 7, 18],
        2,
        GOLD,
    );
    put(&mut g, 12, 34, 18, EYE);
    put(&mut g, 43, 34, 18, EYE);
    g
}

/// 996 Overdrive twin jet-turbine crimson overclock thrusters on the back.
const fn turbo_booster() -> Scratch {
    let mut g = blank();
    // Armored center turbine spine
    block(&mut g, [24, 25, 5], [31, 29, 15], STEEL_LO);
    block(&mut g, [26, 28, 7], [29, 30, 13], GOLD);
    // Twin angled crimson jet pods
    block(&mut g, [17, 25, 4], [23, 32, 16], BODY);
    block(&mut g, [18, 26, 15], [22, 31, 18], STEEL);
    block(&mut g, [32, 25, 4], [38, 32, 16], BODY);
    block(&mut g, [33, 26, 15], [37, 31, 18], STEEL);
    // Blazing incandescent plasma nozzles underneath each pod
    block(&mut g, [18, 26, 1], [22, 31, 3], TRIM_HI);
    block(&mut g, [19, 27, 0], [21, 30, 2], GLOW);
    block(&mut g, [33, 26, 1], [37, 31, 3], TRIM_HI);
    block(&mut g, [34, 27, 0], [36, 30, 2], GLOW);
    g
}

/// 996 Overdrive blazing turbine spark drone orbiter.
const fn overdrive_spark() -> Scratch {
    let mut g = blank();
    blob(&mut g, [CX, CY, 7], [3, 3, 3], 2, BODY);
    ring(&mut g, [CX, CY], [4, 4], [6, 6], 6, 8, GOLD);
    blob(&mut g, [CX, CY, 7], [2, 2, 2], 2, GLOW);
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
voxel_model!(
    CAT_EARS,
    cat_ears(),
    256,
    slots(Palette::new([34, 24, 58], [236, 72, 180], [68, 242, 255]))
);
voxel_model!(
    CYBER_TAIL,
    cyber_tail(),
    256,
    slots(Palette::new([48, 30, 84], [236, 72, 180], [68, 242, 255]))
);
voxel_model!(
    LASER_CAT,
    laser_cat(),
    256,
    slots(Palette::new(
        [242, 236, 255],
        [236, 72, 180],
        [68, 242, 255]
    ))
);
voxel_model!(
    AGI_VISOR,
    agi_visor(),
    256,
    slots(Palette::new([24, 36, 66], [142, 92, 246], [56, 238, 255]))
);
voxel_model!(
    NEURAL_WINGS,
    neural_wings(),
    256,
    slots(Palette::new([36, 82, 174], [164, 108, 255], [64, 244, 255]))
);
voxel_model!(
    NEURAL_NODE,
    neural_node(),
    256,
    slots(Palette::new([132, 86, 244], [34, 50, 92], [64, 244, 255]))
);
voxel_model!(
    TANGERINE,
    tangerine(),
    256,
    slots(Palette::new([252, 146, 28], [64, 206, 86], [255, 224, 96]))
);
voxel_model!(
    LOTUS_HALO,
    lotus_halo(),
    256,
    slots(Palette::new(
        [252, 208, 76],
        [92, 224, 168],
        [255, 244, 176]
    ))
);
voxel_model!(
    ZEN_ORB,
    zen_orb(),
    256,
    slots(Palette::new(
        [252, 168, 48],
        [92, 224, 168],
        [255, 244, 176]
    ))
);
voxel_model!(
    MECH_HELM,
    mech_helm(),
    256,
    slots(Palette::new([214, 44, 44], [250, 198, 56], [255, 168, 48]))
);
voxel_model!(
    MECH_PAULDRONS,
    mech_pauldrons(),
    256,
    slots(Palette::new([214, 44, 44], [250, 198, 56], [255, 152, 44]))
);
voxel_model!(
    EXEC_SHADES,
    exec_shades(),
    256,
    slots(Palette::new([26, 24, 34], [250, 204, 72], [248, 68, 68]))
);
voxel_model!(
    CAPITAL_CAPE,
    capital_cape(),
    256,
    slots(Palette::new([30, 26, 40], [250, 204, 72], [232, 48, 64]))
);
voxel_model!(
    KLINE_HALO,
    kline_halo(),
    256,
    slots(Palette::new([242, 54, 68], [52, 214, 132], [255, 214, 76]))
);
voxel_model!(
    ALCH_GOGGLES,
    alch_goggles(),
    256,
    slots(Palette::new([64, 224, 164], [248, 158, 56], [88, 242, 255]))
);
voxel_model!(
    ALCH_CANISTERS,
    alch_canisters(),
    256,
    slots(Palette::new([64, 224, 164], [244, 152, 54], [84, 238, 255]))
);
voxel_model!(
    ALCH_FLASK,
    alch_flask(),
    256,
    slots(Palette::new(
        [68, 236, 174],
        [248, 174, 62],
        [112, 250, 255]
    ))
);
voxel_model!(
    VOID_CROWN,
    void_crown(),
    256,
    slots(Palette::new([68, 34, 128], [218, 66, 228], [92, 242, 255]))
);
voxel_model!(
    VOID_RING,
    void_ring(),
    256,
    slots(Palette::new([52, 28, 108], [216, 68, 238], [88, 244, 255]))
);
voxel_model!(
    VOID_SHARD,
    void_shard(),
    256,
    slots(Palette::new([98, 48, 186], [232, 74, 226], [96, 248, 255]))
);
voxel_model!(
    OVERDRIVE_HORNS,
    overdrive_horns(),
    256,
    slots(Palette::new([236, 48, 88], [255, 162, 46], [255, 228, 92]))
);
voxel_model!(
    TURBO_BOOSTER,
    turbo_booster(),
    256,
    slots(Palette::new([232, 46, 86], [255, 138, 42], [255, 232, 112]))
);
voxel_model!(
    OVERDRIVE_SPARK,
    overdrive_spark(),
    256,
    slots(Palette::new([244, 58, 96], [255, 168, 52], [255, 242, 136]))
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
        Accessory::CatEars => &CAT_EARS,
        Accessory::CyberTail => &CYBER_TAIL,
        Accessory::LaserCat => &LASER_CAT,
        Accessory::AgiVisor => &AGI_VISOR,
        Accessory::NeuralWings => &NEURAL_WINGS,
        Accessory::NeuralNode => &NEURAL_NODE,
        Accessory::Tangerine => &TANGERINE,
        Accessory::LotusHalo => &LOTUS_HALO,
        Accessory::ZenOrb => &ZEN_ORB,
        Accessory::MechHelm => &MECH_HELM,
        Accessory::MechPauldrons => &MECH_PAULDRONS,
        Accessory::ExecShades => &EXEC_SHADES,
        Accessory::CapitalCape => &CAPITAL_CAPE,
        Accessory::KlineHalo => &KLINE_HALO,
        Accessory::AlchGoggles => &ALCH_GOGGLES,
        Accessory::AlchCanisters => &ALCH_CANISTERS,
        Accessory::AlchFlask => &ALCH_FLASK,
        Accessory::VoidCrown => &VOID_CROWN,
        Accessory::VoidRing => &VOID_RING,
        Accessory::VoidShard => &VOID_SHARD,
        Accessory::OverdriveHorns => &OVERDRIVE_HORNS,
        Accessory::TurboBooster => &TURBO_BOOSTER,
        Accessory::OverdriveSpark => &OVERDRIVE_SPARK,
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
