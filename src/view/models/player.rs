//! The ten playable potatoes: one shared builder, ten builds.
//!
//! A hero is a tapered potato body with boots, stubby arms, a face, a hat and
//! an accessory. The `CharacterLook` supplies the three colours plus the hat
//! and accessory family; the per-hero numbers below set the build and pick the
//! variant inside each family, so every hero reads differently from above.

use super::palette::{
    ACCENT, ACCENT_HI, BODY, BODY_HI, BODY_LO, BONE, EYE, GLOW, GOLD, INK, PUPIL, STEEL, STEEL_LO,
    TRIM, TRIM_HI, slots,
};
use super::sculpt::{
    CX, CY, H, Scratch, bands, blank, blob, blob_z, block, cell, cone, cyl, eyes, limb, paint_back,
    paint_front, paint_plate, paint_top, put, ring, voxel_model,
};
use crate::data::{Accessory, CharacterId, CharacterLook, Hat};

/// Compile-time `CharacterId` to `CharacterLook`. The data table is a `static`,
/// which a const context cannot read, so the mapping is repeated here and
/// `tests::baked_looks_match_the_data_tables` keeps it honest.
pub(super) const fn look(id: CharacterId) -> CharacterLook {
    match id {
        CharacterId::Allrounder => CharacterLook::Squire,
        CharacterId::Warrior => CharacterLook::Brute,
        CharacterId::Mage => CharacterLook::Mage,
        CharacterId::Ranger => CharacterLook::Ranger,
        CharacterId::Tank => CharacterLook::Bulwark,
        CharacterId::Assassin => CharacterLook::Shadow,
        CharacterId::Guardian => CharacterLook::Warden,
        CharacterId::Healer => CharacterLook::Medic,
        CharacterId::Engineer => CharacterLook::Tinker,
        CharacterId::Hunter => CharacterLook::Stalker,
        CharacterId::Intern => CharacterLook::Squire,
        CharacterId::OvertimeMonk => CharacterLook::Warden,
        CharacterId::Burnout => CharacterLook::Brute,
        CharacterId::NightOwl => CharacterLook::Ranger,
        CharacterId::RubberDuck => CharacterLook::Tinker,
        CharacterId::StackFrame => CharacterLook::Mage,
        CharacterId::NullPointer => CharacterLook::Shadow,
        CharacterId::GarbageCollector => CharacterLook::Stalker,
    }
}

/// One hero's build. Lengths are half-cells; `lift` is the boot height in
/// cells and `eye` is `[cells from the centre line, width, height]`.
#[derive(Clone, Copy)]
struct Hero {
    look: CharacterLook,
    body: [i32; 3],
    lift: i32,
    power: i32,
    taper: i32,
    arms: i32,
    boots: i32,
    eye: [i32; 3],
    hat_style: i32,
    accessory_style: i32,
}

const fn max_i(a: i32, b: i32) -> i32 {
    if a > b { a } else { b }
}

const fn min_i(a: i32, b: i32) -> i32 {
    if a < b { a } else { b }
}

const fn build(h: Hero) -> Scratch {
    build_posed(h, 0)
}

/// Builds a hero in neutral (`stride == 0`), left-foot-forward (`stride == -1`),
/// or right-foot-forward (`stride == +1`) running stride pose with alternating
/// lifted boots and counter-swinging arms.
const fn build_posed(h: Hero, stride: i32) -> Scratch {
    let mut g = blank();
    let rz = h.body[2];
    let cz = 2 * h.lift + rz;
    blob_z(
        &mut g,
        [CX, CY, cz],
        h.body,
        h.power,
        h.taper,
        h.lift,
        H as i32 - 1,
        BODY,
    );
    bands(
        &mut g,
        BODY,
        BODY_HI,
        BODY_LO,
        cell(cz + rz / 3),
        cell(cz - rz / 2),
    );
    // potato spots on the crown, before the hat covers them
    paint_top(&mut g, 21, 23, 31, 33, 0, BODY_LO);
    paint_top(&mut g, 32, 34, 25, 27, 0, BODY_LO);
    paint_top(&mut g, 27, 29, 34, 36, 0, BODY_LO);
    // Tactile waist belt & gleaming gold buckle painted cleanly on the lower torso.
    let belt_z = max_i(h.lift + 2, 2);
    paint_front(&mut g, 21, 34, belt_z, belt_z + 1, 0, STEEL_LO);
    paint_front(&mut g, 27, 28, belt_z, belt_z + 1, 1, GOLD);
    if h.boots > 0 {
        boots_posed(&mut g, h, stride);
    }
    if h.arms > 0 {
        arms_posed(&mut g, h, cz, stride);
    }
    // The face sits in the upper middle of the body and the hat seats itself on
    // the first layer above it, so a brim shades the eyes instead of hiding them.
    let ez = cell(cz + rz / 4) - 1;
    let crown = ez + h.eye[2] + 1;
    hat(&mut g, h, crown);
    face(&mut g, h, ez);
    accessory(&mut g, h, cz, ez);
    g
}

/// Boots sit where the lower front of the body is widest, so they read as feet
/// under a potato instead of floating in front of it. `stride` steps one foot
/// forward & up while planting the trailing foot back.
const fn boots_posed(g: &mut Scratch, h: Hero, stride: i32) {
    let base_fy = CY - h.body[1] * 7 / 10;
    let mut side = -1;
    while side <= 1 {
        let fx = CX + side * h.body[0] * 45 / 100;
        let step_dir = side * stride; // +1 = leading foot, -1 = trailing foot
        let fy = base_fy - step_dir * 4;
        let lift_z = if step_dir > 0 { 2 } else { 0 };
        blob(
            g,
            [fx, fy, h.lift + 3 + lift_z * 2],
            [h.boots, h.boots, h.lift + 4],
            2,
            TRIM,
        );
        // Reinforced dark-iron sole & gleaming metallic toe cap glint.
        let bx = cell(fx);
        let by = cell(fy);
        block(
            g,
            [bx - 1, by - 1, lift_z],
            [bx + 1, by + 1, lift_z + 1],
            STEEL_LO,
        );
        put(
            g,
            bx,
            max_i(by - 1, 0),
            min_i(h.lift + 1 + lift_z, H as i32 - 1),
            GOLD,
        );
        side += 2;
    }
}

const fn arms_posed(g: &mut Scratch, h: Hero, cz: i32, stride: i32) {
    let az = cz + h.body[2] / 5;
    let mut side = -1;
    while side <= 1 {
        let ax = CX + side * (h.body[0] - 1);
        // Arms swing opposite to feet (`-side * stride`): leading arm reaches forward & up!
        let swing = -side * stride;
        limb(
            g,
            [ax, CY - 2, az],
            [
                ax + side * (h.arms / 2 + 1),
                CY - 5 - swing * 5,
                az - h.arms * 2 + swing * 4,
            ],
            h.arms,
            BODY_LO,
        );
        side += 2;
    }
}

const fn face(g: &mut Scratch, h: Hero, ez: i32) {
    let [dx, ew, eh] = h.eye;
    eyes(g, ez, dx, ew, eh, 1);
    paint_plate(g, 26, 29, ez - 2, ez - 2, 1, INK);
}

const fn hat(g: &mut Scratch, h: Hero, base: i32) {
    match h.look.hat() {
        Hat::None => {}
        Hat::Cap => cap(g, h, base, h.hat_style),
        Hat::Helm => helm(g, h, base, h.hat_style),
        Hat::Hood => hood(g, h, base, h.hat_style),
        Hat::Crown => crown(g, h, base),
        Hat::Wizard => wizard(g, h, base),
    }
}

/// Cap: a crown with a brim. Style 1 adds a medic cross, style 2 an antenna.
const fn cap(g: &mut Scratch, h: Hero, base: i32, style: i32) {
    let rx = h.body[0] * 3 / 4;
    let ry = h.body[1] * 3 / 4;
    blob_z(
        g,
        [CX, CY, 2 * base + 3],
        [rx, ry, 10],
        2,
        0,
        base,
        H as i32 - 1,
        TRIM,
    );
    blob(g, [CX, CY - ry + 1, 2 * base + 1], [rx, 4, 2], 2, TRIM_HI);
    // Gleaming metallic badge pin on cap front crown.
    paint_front(g, 27, 28, base + 2, base + 3, 1, GOLD);
    if style == 1 {
        paint_top(g, 27, 28, 23, 32, 0, ACCENT);
        paint_top(g, 23, 32, 27, 28, 0, ACCENT);
        paint_top(g, 27, 28, 27, 28, 0, EYE);
    } else if style == 2 {
        limb(
            g,
            [CX, CY, 2 * base + 12],
            [CX, CY, 2 * base + 18],
            2,
            STEEL,
        );
        blob(g, [CX, CY, 2 * base + 20], [4, 4, 4], 2, GLOW);
        put(g, 27, 27, min_i(base + 11, H as i32 - 1), EYE);
    } else {
        blob(g, [CX, CY, 2 * base + 12], [3, 4, 4], 2, ACCENT);
        put(g, 27, 26, min_i(base + 7, H as i32 - 1), EYE);
    }
}

/// Helm: steel over the crown. Style 0 is horned, style 1 a flat-topped great
/// helm in the secondary colour, style 2 a crested helm.
const fn helm(g: &mut Scratch, h: Hero, base: i32, style: i32) {
    let rx = h.body[0] * 4 / 5;
    let ry = h.body[1] * 4 / 5;
    if style == 1 {
        blob_z(
            g,
            [CX, CY, 2 * base + 3],
            [rx, ry, 12],
            4,
            0,
            base,
            H as i32 - 1,
            TRIM,
        );
        ring(
            g,
            [CX, CY],
            [rx - 3, ry - 3],
            [rx + 1, ry + 1],
            base,
            base + 1,
            GOLD,
        );
        paint_front(g, 24, 31, base + 2, base + 2, 1, INK);
        block(
            g,
            [27, cell(CY - ry), base + 10],
            [28, cell(CY + ry), base + 12],
            ACCENT,
        );
        put(
            g,
            27,
            cell(CY - ry) + 2,
            min_i(base + 12, H as i32 - 1),
            EYE,
        );
    } else {
        blob_z(
            g,
            [CX, CY, 2 * base + 3],
            [rx, ry, 11],
            2,
            0,
            base,
            H as i32 - 1,
            STEEL,
        );
        // Gilded brow band + crisp steel specular glint on helmet dome.
        ring(
            g,
            [CX, CY],
            [rx - 2, ry - 2],
            [rx + 1, ry + 1],
            base,
            base,
            GOLD,
        );
        paint_front(g, 27, 28, base - 4, base - 1, 1, STEEL);
        paint_front(g, 23, 24, base + 4, base + 5, 1, EYE);
        if style == 0 {
            limb(
                g,
                [CX - rx + 1, CY, 2 * base + 6],
                [CX - rx - 6, CY - 2, 2 * base + 16],
                4,
                BONE,
            );
            limb(
                g,
                [CX + rx - 1, CY, 2 * base + 6],
                [CX + rx + 6, CY - 2, 2 * base + 16],
                4,
                BONE,
            );
        } else {
            block(
                g,
                [27, cell(CY - ry) + 2, base + 8],
                [28, cell(CY + ry) - 2, base + 14],
                ACCENT,
            );
        }
    }
}

/// Hood: a cowl set back from the face so the eyes stay on the body. Style 0
/// has a peak at the back, style 1 a deeper brow, style 2 ear points.
const fn hood(g: &mut Scratch, h: Hero, base: i32, style: i32) {
    let rx = h.body[0] + 1;
    let ry = h.body[1] + 1;
    blob_z(
        g,
        [CX, CY + 3, 2 * base + 2],
        [rx, ry, 14],
        2,
        0,
        base - 3,
        H as i32 - 1,
        TRIM,
    );
    if style == 1 {
        blob_z(
            g,
            [CX, CY - 4, 2 * base + 6],
            [rx, ry - 4, 6],
            2,
            0,
            base + 2,
            H as i32 - 1,
            TRIM_HI,
        );
    } else if style == 0 {
        limb(
            g,
            [CX, CY + 8, 2 * base + 10],
            [CX, CY + 16, 2 * base + 18],
            4,
            TRIM,
        );
    } else {
        limb(
            g,
            [CX - 8, CY, 2 * base + 12],
            [CX - 11, CY, 2 * base + 20],
            3,
            TRIM,
        );
        limb(
            g,
            [CX + 8, CY, 2 * base + 12],
            [CX + 11, CY, 2 * base + 20],
            3,
            TRIM,
        );
    }
}

/// Crown: a gold band with points. No current look wears it; the variant
/// exists so the data enum stays fully covered.
const fn crown(g: &mut Scratch, h: Hero, base: i32) {
    let r = h.body[0] * 3 / 4;
    ring(g, [CX, CY], [r - 4, r - 4], [r, r], base, base + 3, GOLD);
    const POINTS: [[i32; 2]; 8] = [
        [10, 0],
        [7, 7],
        [0, 10],
        [-7, 7],
        [-10, 0],
        [-7, -7],
        [0, -10],
        [7, -7],
    ];
    let mut i = 0;
    while i < 8 {
        let x = cell(CX + POINTS[i][0] * r / 10);
        let y = cell(CY + POINTS[i][1] * r / 10);
        block(g, [x, y, base + 4], [x, y, base + 6], GOLD);
        i += 1;
    }
}

/// Wizard hat: a wide brim, a tall cone with a band and a bent tip.
const fn wizard(g: &mut Scratch, h: Hero, base: i32) {
    let brim = h.body[1] + 5;
    ring(g, [CX, CY], [0, 0], [brim, brim], base, base + 1, TRIM_HI);
    let cone_r = h.body[0] * 2 / 3;
    let top = H as i32 - 1;
    cone(g, [CX, CY], [cone_r, cone_r], [3, 3], base + 2, top, TRIM);
    ring(
        g,
        [CX, CY],
        [0, 0],
        [cone_r + 1, cone_r + 1],
        base + 2,
        base + 3,
        ACCENT,
    );
    // Gleaming gold wizard hat buckle + arcane starlight glints on the cone.
    paint_front(g, 26, 29, base + 2, base + 3, 1, GOLD);
    paint_front(g, 27, 28, base + 2, base + 3, 2, EYE);
    paint_front(
        g,
        24,
        24,
        min_i(base + 6, top),
        min_i(base + 6, top),
        1,
        GLOW,
    );
    paint_front(
        g,
        31,
        31,
        min_i(base + 8, top),
        min_i(base + 8, top),
        1,
        EYE,
    );
    limb(g, [CX, CY, 2 * top - 2], [CX + 7, CY + 3, 2 * top], 2, TRIM);
}

const fn accessory(g: &mut Scratch, h: Hero, cz: i32, ez: i32) {
    match h.look.accessory() {
        Accessory::None => {}
        Accessory::Scarf => scarf(g, h, ez, h.accessory_style),
        Accessory::Pack => backpack(g, h, cz, h.accessory_style),
        Accessory::Charm => charm(g, h, cz, h.accessory_style),
        Accessory::Visor => visor(g, ez),
    }
}

/// Scarf: a band under the chin with a tail down the back. Style 1 pulls it up
/// over the lower face as a mask.
const fn scarf(g: &mut Scratch, h: Hero, ez: i32, style: i32) {
    ring(
        g,
        [CX, CY],
        [0, 0],
        [h.body[0] + 2, h.body[1] + 2],
        ez - 5,
        ez - 4,
        ACCENT,
    );
    let back = cell(CY + h.body[1]);
    block(
        g,
        [24, back - 1, ez - 10],
        [26, back + 2, ez - 4],
        ACCENT_HI,
    );
    if style == 1 {
        paint_front(g, 19, 36, ez - 6, ez - 1, 1, ACCENT);
    }
}

/// Pack: style 0 a bedroll and a bag, style 1 a medkit with a cross, style 2 a
/// quiver.
const fn backpack(g: &mut Scratch, h: Hero, cz: i32, style: i32) {
    let top = cell(cz + h.body[2]) - 1;
    let back = cell(CY + h.body[1]);
    let z0 = cell(cz);
    if style == 0 {
        block(g, [22, back - 2, z0], [33, back + 3, top - 4], TRIM);
        cyl(
            g,
            0,
            [2 * (back + 2) + 1, 2 * (top - 3) + 1],
            5,
            20,
            35,
            ACCENT,
        );
    } else if style == 1 {
        block(g, [22, back - 2, z0], [33, back + 3, top - 3], EYE);
        paint_back(g, 27, 28, z0 + 1, top - 1, 1, ACCENT);
        let mid = cell(cz + h.body[2] / 4);
        paint_back(g, 24, 31, mid, mid + 1, 1, ACCENT);
    } else {
        limb(
            g,
            [CX + 8, CY + h.body[1] - 2, 2 * z0],
            [CX + 2, CY + h.body[1] + 2, 2 * top + 4],
            5,
            TRIM,
        );
        put(g, cell(CX + 2) - 1, cell(CY + h.body[1] + 2), top + 3, BONE);
        put(g, cell(CX + 2) + 1, cell(CY + h.body[1] + 2), top + 3, BONE);
    }
}

/// Charm: style 0 a gem floating beside the head, style 1 a shield plate on
/// the chest.
const fn charm(g: &mut Scratch, h: Hero, cz: i32, style: i32) {
    if style == 0 {
        let z = cz + h.body[2] / 2;
        blob(g, [CX + h.body[0] + 9, CY - 2, z], [4, 4, 5], 2, GLOW);
        put(
            g,
            cell(CX + h.body[0] + 9),
            cell(CY - 2),
            cell(z) + 5,
            ACCENT_HI,
        );
        put(g, cell(CX + h.body[0] + 8), cell(CY - 4), cell(z) + 2, EYE);
    } else {
        let ez = cell(cz + h.body[2] / 8);
        paint_front(g, 23, 32, ez - 8, ez - 2, 1, GOLD);
        paint_front(g, 24, 31, ez - 7, ez - 3, 1, STEEL);
        paint_front(g, 26, 29, ez - 6, ez - 4, 1, GLOW);
    }
}

/// Visor: a brushed-steel band across the eyes with glowing neon lenses & specular catchlights.
const fn visor(g: &mut Scratch, ez: i32) {
    paint_front(g, 19, 36, ez, ez + 1, 1, STEEL_LO);
    paint_front(g, 20, 35, ez, ez + 1, 1, ACCENT);
    paint_front(g, 22, 24, ez, ez + 1, 2, GLOW);
    paint_front(g, 31, 33, ez, ez + 1, 2, GLOW);
    paint_front(g, 22, 22, ez + 1, ez + 1, 2, EYE);
    paint_front(g, 31, 31, ez + 1, ez + 1, 2, EYE);
    paint_front(g, 23, 23, ez, ez + 1, 0, PUPIL);
    paint_front(g, 32, 32, ez, ez + 1, 0, PUPIL);
}

const ALLROUNDER_HERO: Hero = Hero {
    look: look(CharacterId::Allrounder),
    body: [24, 22, 16],
    lift: 2,
    power: 2,
    taper: 8,
    arms: 4,
    boots: 4,
    eye: [3, 4, 4],
    hat_style: 0,
    accessory_style: 0,
};
const WARRIOR_HERO: Hero = Hero {
    look: look(CharacterId::Warrior),
    body: [26, 22, 18],
    lift: 2,
    power: 2,
    taper: 12,
    arms: 5,
    boots: 5,
    eye: [3, 4, 4],
    hat_style: 0,
    accessory_style: 0,
};
const MAGE_HERO: Hero = Hero {
    look: look(CharacterId::Mage),
    body: [20, 19, 16],
    lift: 0,
    power: 2,
    taper: 16,
    arms: 3,
    boots: 0,
    eye: [3, 4, 4],
    hat_style: 0,
    accessory_style: 0,
};
const RANGER_HERO: Hero = Hero {
    look: look(CharacterId::Ranger),
    body: [21, 20, 17],
    lift: 2,
    power: 2,
    taper: 6,
    arms: 3,
    boots: 3,
    eye: [3, 4, 4],
    hat_style: 0,
    accessory_style: 0,
};
const TANK_HERO: Hero = Hero {
    look: look(CharacterId::Tank),
    body: [26, 22, 18],
    lift: 2,
    power: 4,
    taper: 4,
    arms: 5,
    boots: 5,
    eye: [3, 4, 4],
    hat_style: 1,
    accessory_style: 0,
};
const ASSASSIN_HERO: Hero = Hero {
    look: look(CharacterId::Assassin),
    body: [19, 18, 19],
    lift: 3,
    power: 2,
    taper: 4,
    arms: 3,
    boots: 3,
    eye: [3, 4, 4],
    hat_style: 1,
    accessory_style: 1,
};
const GUARDIAN_HERO: Hero = Hero {
    look: look(CharacterId::Guardian),
    body: [23, 21, 17],
    lift: 2,
    power: 2,
    taper: 8,
    arms: 5,
    boots: 4,
    eye: [3, 4, 4],
    hat_style: 2,
    accessory_style: 1,
};
const HEALER_HERO: Hero = Hero {
    look: look(CharacterId::Healer),
    body: [22, 20, 17],
    lift: 2,
    power: 2,
    taper: 8,
    arms: 3,
    boots: 4,
    eye: [3, 4, 4],
    hat_style: 1,
    accessory_style: 1,
};
const ENGINEER_HERO: Hero = Hero {
    look: look(CharacterId::Engineer),
    body: [23, 21, 15],
    lift: 2,
    power: 2,
    taper: 10,
    arms: 4,
    boots: 4,
    eye: [3, 4, 4],
    hat_style: 2,
    accessory_style: 0,
};
const HUNTER_HERO: Hero = Hero {
    look: look(CharacterId::Hunter),
    body: [20, 19, 18],
    lift: 3,
    power: 2,
    taper: 6,
    arms: 3,
    boots: 3,
    eye: [3, 4, 4],
    hat_style: 2,
    accessory_style: 2,
};

voxel_model!(
    ALLROUNDER,
    build(ALLROUNDER_HERO),
    256,
    slots(ALLROUNDER_HERO.look.palette())
);
voxel_model!(
    WARRIOR,
    build(WARRIOR_HERO),
    256,
    slots(WARRIOR_HERO.look.palette())
);
voxel_model!(MAGE, build(MAGE_HERO), 256, slots(MAGE_HERO.look.palette()));
voxel_model!(
    RANGER,
    build(RANGER_HERO),
    256,
    slots(RANGER_HERO.look.palette())
);
voxel_model!(TANK, build(TANK_HERO), 256, slots(TANK_HERO.look.palette()));
voxel_model!(
    ASSASSIN,
    build(ASSASSIN_HERO),
    256,
    slots(ASSASSIN_HERO.look.palette())
);
voxel_model!(
    GUARDIAN,
    build(GUARDIAN_HERO),
    256,
    slots(GUARDIAN_HERO.look.palette())
);
voxel_model!(
    HEALER,
    build(HEALER_HERO),
    256,
    slots(HEALER_HERO.look.palette())
);
voxel_model!(
    ENGINEER,
    build(ENGINEER_HERO),
    256,
    slots(ENGINEER_HERO.look.palette())
);
voxel_model!(
    HUNTER,
    build(HUNTER_HERO),
    256,
    slots(HUNTER_HERO.look.palette())
);

/// Core hero index `0..10` for the ten potato-builder heroes.
pub(super) const fn core_hero_index(id: CharacterId) -> Option<usize> {
    Some(match id {
        CharacterId::Allrounder => 0,
        CharacterId::Warrior => 1,
        CharacterId::Mage => 2,
        CharacterId::Ranger => 3,
        CharacterId::Tank => 4,
        CharacterId::Assassin => 5,
        CharacterId::Guardian => 6,
        CharacterId::Healer => 7,
        CharacterId::Engineer => 8,
        CharacterId::Hunter => 9,
        _ => return None,
    })
}

const CORE_HEROES: [Hero; 10] = [
    ALLROUNDER_HERO,
    WARRIOR_HERO,
    MAGE_HERO,
    RANGER_HERO,
    TANK_HERO,
    ASSASSIN_HERO,
    GUARDIAN_HERO,
    HEALER_HERO,
    ENGINEER_HERO,
    HUNTER_HERO,
];

/// Lazily baked 2-frame running stride poses (`WalkL` / `WalkR`) for all 10
/// core potato heroes with stepping boots and counter-swinging arms.
pub fn hero_stride_model(id: CharacterId, right_lead: bool) -> Option<&'static super::VoxelModel> {
    static STRIDES: std::sync::OnceLock<[std::sync::OnceLock<super::VoxelModel>; 20]> =
        std::sync::OnceLock::new();
    let idx = core_hero_index(id)?;
    let slot = idx * 2 + usize::from(right_lead);
    let pool = STRIDES.get_or_init(|| core::array::from_fn(|_| std::sync::OnceLock::new()));
    Some(pool[slot].get_or_init(|| {
        let h = CORE_HEROES[idx];
        let step = if right_lead { 1 } else { -1 };
        super::sculpt::bake_runtime(build_posed(h, step), 256, slots(h.look.palette()))
    }))
}
