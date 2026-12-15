//! Physical layers for attacks, surfaces, movement and impacts. The first few
//! milliseconds carry the contact, the lower modes carry its weight.
use super::Sound;
use crate::audio::*;

const STEEL: &[(f32, f32)] = &[
    (1., 1.),
    (1.52, 0.78),
    (2.41, 0.45),
    (3.72, 0.28),
    (5.1, 0.13),
];
const GLASS: &[(f32, f32)] = &[(1., 1.), (1.017, 0.56), (2.65, 0.43), (4.88, 0.18)];

pub(super) fn latch(s: &mut Sound, at: usize, root: f32, level: f32) {
    s.air(at, 760., 6700., 0.1, level * 1.3, 3.6);
    s.modes(
        at,
        root,
        level,
        10.,
        &[(1., 1.), (2.76, 0.64), (5.16, 0.43)],
    );
    s.ring(at + 4, root * 0.52, level * 0.7, 12.);
}

fn strike(s: &mut Sound, pitch: f32, heavy: bool) {
    s.air(0, 650., 5830., 0.11, 1.65, 4.);
    s.rush(1, 1600. * pitch, 174., 1.7, 24.);
    s.sweep(0, 455. * pitch, 134. * pitch, 3.2, 0.88, 28.);
    s.air(4, 90., 975., 0.8, 1.05, 20.);
    s.sweep(
        5,
        177. * pitch,
        77. * pitch,
        9.,
        0.79,
        if heavy { 61. } else { 33. },
    );
    if heavy {
        s.air(19, 125., 2750., 0.2, 0.94, 16.);
        s.ring(23, 157. * pitch, 0.36, 41.);
    }
}

pub(super) fn shards(s: &mut Sound, at: usize, pitch: f32, gain: f32) {
    for (time, root, level) in [
        (0, 1327., 0.6),
        (9, 1891., 0.42),
        (28, 2435., 0.31),
        (42, 1573., 0.32),
        (72, 2167., 0.24),
        (119, 1625., 0.14),
    ] {
        s.air(at + time, 2100., 8100., 0.2, level * gain, 7.);
        s.ring(at + time, root * pitch, level * gain, 32.);
        s.ring(at + time, root * pitch * 2.13, level * gain * 0.38, 11.);
    }
}

pub(super) fn blast(s: &mut Sound, at: usize, pitch: f32, big: bool) {
    let length = if big { 1.8 } else { 1. };
    s.air(at, 700., 6800., 0.18, 1.8, 12.);
    s.sweep(at, 352. * pitch, 65. * pitch, 7., 1.42, 55. * length);
    s.air(at + 4, 50., 710., 1.3, 2.1, 66. * length);
    s.air(at + 9, 230., 2800., 1.4, 1.25, 34. * length);
    s.air(at + 24, 27., 168., 9., 1.7, 94. * length);
    s.rush(at + 9, 993., 148., 2.65, 76. * length);
    for (time, level) in [(37, 0.64), (56, 0.43), (86, 0.3), (147, 0.21), (165, 0.12)] {
        let t = at + (time as f32 * length / pitch) as usize;
        s.air(t, 590., 4200., 0.06, level, 5.);
        s.sweep(t, 207. * pitch, 88. * pitch, 4., level * 0.54, 18.);
    }
    if big {
        s.sweep(at + 48, 111., 42., 32., 0.64, 143.);
        s.air(at + 91, 95., 780., 2., 0.93, 67.);
    }
}

// Return linear peak and room level. Keep shots just below contacts so the
// player can hear whether a volley struck flesh, armour or glass.
pub(super) fn action(s: &mut Sound, id: CueId, p: f32) -> Option<(f32, f32)> {
    let levels = match id {
        RANGED_SHOT | VOLLEY => {
            let wide = id == VOLLEY;
            latch(s, 0, 420. * p, 0.48);
            s.sweep(2, 1140. * p, 176. * p, 3., 0.85, 16.);
            s.air(1, 460., 5300., 0.15, 1.7, 9.);
            s.air(3, 70., 1340., 0.6, 1.39, if wide { 32. } else { 16. });
            s.sweep(4, 263. * p, 91. * p, 6., 0.91, 35.);
            s.rush(4, 1743. * p, 190., 1.4, 27.);
            if wide {
                s.air(19, 340., 4100., 0.3, 1.2, 13.);
                s.sweep(20, 172. * p, 70., 12., 0.72, 39.);
                latch(s, 92, 506. * p, 0.3);
                s.ring(95, 1360. * p, 0.1, 41.);
                (0.37, 0.85)
            } else {
                latch(s, 58, 675. * p, 0.28);
                s.ring(65, 1940. * p, 0.08, 25.);
                (0.272, 0.89)
            }
        }
        BOW => {
            latch(s, 0, 353. * p, 0.6);
            for (ratio, level) in [(1., 0.62), (2.01, 0.38), (3.04, 0.24), (5.15, 0.16)] {
                s.sweep(
                    1,
                    302. * p * ratio,
                    204. * p * ratio,
                    9.,
                    level,
                    70. / ratio,
                );
            }
            s.air(5, 580., 4900., 10., 0.54, 38.);
            s.rush(8, 2840. * p, 320., 1.8, 52.);
            (0.27, 0.61)
        }
        KEYCAP => {
            latch(s, 0, 641. * p, 0.54);
            latch(s, 9, 280. * p, 0.8);
            latch(s, 52, 795. * p, 0.45);
            s.ring(12, 140. * p, 0.36, 18.);
            (0.27, 0.41)
        }
        FLAME => {
            s.sweep(1, 310., 77. * p, 7., 0.66, 41.);
            s.air(0, 64., 1050., 3., 2., 55.);
            s.rush(0, 281., 1620., 1.5, 74.);
            s.air(14, 410., 4600., 5., 0.79, 44.);
            for i in [8, 32, 56, 72, 102, 118, 150] {
                s.air(i, 1300., 6400., 0.2, 0.52, 3.);
            }
            (0.28, 0.66)
        }
        FROST => {
            s.sweep(0, 550., 160., 12., 0.44, 29.);
            s.air(0, 1120., 6700., 1., 0.98, 31.);
            shards(s, 0, p, 0.8);
            s.modes(22, 814. * p, 0.2, 51., GLASS);
            (0.235, 0.92)
        }
        SPARK => {
            for (at, root, level) in [
                (0, 932., 1.),
                (12, 2080., 0.6),
                (28, 650., 0.71),
                (44, 1270., 0.53),
                (69, 938., 0.37),
                (96, 1652., 0.25),
            ] {
                s.air(at, 760., 7500., 0.12, level * 1.58, 4.);
                s.sweep(at, root * p, root * 0.21 * p, 2., level, 7.);
            }
            s.sweep(0, 192., 83., 19., 0.76, 33.);
            (0.258, 0.69)
        }
        BEAM | ORB => {
            let beam = id == BEAM;
            let top = if beam { 1550. } else { 294. };
            let end = if beam { 158. } else { 680. };
            for (ratio, gain) in [(1., 0.77), (1.011, 0.37), (2., 0.21)] {
                s.sweep(0, top * ratio * p, end * ratio * p, 47., gain, 43.);
            }
            s.sweep(1, 352., 89., 10., 0.84, 32.);
            s.air(0, 400., 3900., 0.5, 0.84, 22.);
            (0.219, 0.96)
        }
        SWING | SLASH | DASH | JUST_DODGE => {
            s.rush(0, 2260. * p, 145., 3.35, 36.);
            s.rush(15, 962. * p, 116., 3.7, 41.);
            s.air(0, 180., 1380., 8., 0.84, 36.);
            s.air(8, 870., 5700., 9., 0.81, 18.);
            s.air(18, 95., 675., 3., 1.32, 20.);
            match id {
                SWING => (0.215, 0.61),
                SLASH => {
                    s.sweep(11, 1780. * p, 590. * p, 9., 0.4, 17.);
                    s.modes(18, 1214. * p, 0.235, 42., STEEL);
                    (0.235, 0.62)
                }
                _ => {
                    s.air(33, 70., 790., 9., 1.95, 40.);
                    s.sweep(27, 247. * p, 68., 13., 0.75, 44.);
                    if id == JUST_DODGE {
                        s.modes(42, 659., 0.51, 56., GLASS);
                        s.modes(93, 1318., 0.43, 57., GLASS);
                        (0.376, 1.2)
                    } else {
                        (0.27, 0.7)
                    }
                }
            }
        }
        CONTACT_SOFT | MELEE_HIT | HEAVY_HIT => {
            let heavy = id == HEAVY_HIT;
            strike(s, p, heavy);
            for (at, gain) in [(12, 0.82), (19, 0.51), (32, 0.33), (45, 0.22)] {
                s.air(at, 280., 2730., 0.22, gain, 5.5);
                s.sweep(at, 573. * p, 219. * p, 2., gain * 0.3, 7.);
            }
            (if heavy { 0.411 } else { 0.335 }, 0.48)
        }
        CONTACT_METAL => {
            strike(s, 1.22 * p, false);
            s.modes(1, 675. * p, 0.56, 56., STEEL);
            s.modes(5, 891. * p, 0.37, 73., STEEL);
            s.modes(6, 1480. * p, 0.27, 42., STEEL);
            (0.339, 0.75)
        }
        CONTACT_CRYSTAL | SHIELD_HIT | SHIELD_BREAK => {
            strike(s, p, false);
            if id == CONTACT_CRYSTAL {
                shards(s, 2, p, 0.76);
                s.ring(53, 2226. * p, 0.23, 54.);
                s.modes(0, 1022. * p, 0.45, 65., GLASS);
                (0.31, 0.79)
            } else {
                s.modes(0, 440. * p, 0.73, 51., GLASS);
                s.sweep(6, 504. * p, 897. * p, 21., 0.43, 42.);
                if id == SHIELD_BREAK {
                    shards(s, 23, 0.93, 1.25);
                    shards(s, 94, 0.68, 0.8);
                    s.sweep(47, 842., 92., 24., 0.49, 66.);
                    s.air(37, 350., 6820., 0.5, 1.02, 36.);
                    (0.412, 0.94)
                } else {
                    (0.36, 0.88)
                }
            }
        }
        CRIT | WEAKPOINT => {
            let weak = id == WEAKPOINT;
            s.sweep(0, 268., 72., 4., 1., 41.);
            s.air(0, 730., 6400., 0.3, 1.65, 12.);
            s.modes(3, p * if weak { 1047. } else { 740. }, 0.74, 49., STEEL);
            s.modes(22, p * if weak { 2093. } else { 1109. }, 0.43, 43., GLASS);
            (0.396, 0.83)
        }
        STAGGER => {
            strike(s, 0.77, true);
            s.modes(2, 263., 0.74, 87., STEEL);
            s.air(36, 225., 3600., 2., 1.05, 32.);
            shards(s, 49, 0.62, 0.68);
            s.sweep(49, 185., 47., 21., 0.9, 67.);
            (0.485, 1.02)
        }
        ENEMY_DEATH => {
            s.air(0, 150., 2100., 0.9, 1.19, 32.);
            for (at, pitch, level) in [
                (0, 349., 0.8),
                (30, 246., 0.68),
                (58, 174., 0.52),
                (86, 123., 0.35),
            ] {
                s.sweep(at, pitch * p, pitch * p * 0.6, 7., level, 24.);
                s.air(at, 370., 4500., 0.2, level, 5.);
            }
            (0.281, 0.64)
        }
        BLAST | BIG_BLAST => {
            blast(s, 0, p, id == BIG_BLAST);
            (if id == BIG_BLAST { 0.482 } else { 0.39 }, 1.05)
        }
        _ => return None,
    };
    Some(levels)
}
