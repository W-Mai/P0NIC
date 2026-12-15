//! Short impact and material cues stay separate from the
//! ascending answer on a kill. Each layer is mixed into its cached cue.
use super::{Clip, KILL_NOTES, dsp::hz, voice_rate};
use crate::audio::*;
use synth::{HOLLOW, Layers, MALLET, SAW, SINE, TRI, fm, pulse};

mod synth;

pub(super) fn render(id: CueId, take: usize) -> Option<Clip> {
    let mut s = Layers::new(8145 + u32::from(id.get()) * 13 + take as u32 * 9297);
    let pitch = [1., 1.049, 0.969, 1.031, 0.942, 1.018][take % 6];
    let side = if take.is_multiple_of(2) { 0.28 } else { -0.28 };
    match id {
        _ if super::shot(id) => s.launch(id, pitch, side),
        CONTACT_SOFT | HEAVY_HIT => s.contact(id == HEAVY_HIT, take, pitch),
        MELEE_HIT | CONTACT_METAL | CONTACT_CRYSTAL => {
            let crystal = id == CONTACT_CRYSTAL;
            let f = hz(if crystal { 83 } else { 79 });
            s.thud(0., 63., 271., 0.65);
            s.ring(2., 119., f, 0.51, 0.19, false);
            s.ring(
                11.,
                147.,
                f * if crystal { 1.497 } else { 2.43 },
                0.43,
                -0.27,
                false,
            );
            if crystal {
                s.ring(49., 133., f * 2., 0.22, 0.37, false);
            }
        }
        SWING | SLASH | JUST_DODGE => {
            s.noise((0, 111), [1180., 6150.], 0.71, (17., 0.61), -0.35, 0.);
            s.noise((19, 80), [2560., 11300.], 0.56, (16., 0.47), 0.4, 0.);
            s.note(
                3.,
                84.,
                543. * pitch,
                0.42,
                TRI.decay(0.73).glide(2.21, 0.93).attack(12.),
                0.,
            );
            if id == JUST_DODGE {
                s.ring(83., 143., hz(88), 0.46, 0.31, false);
            }
        }
        BLAST | BIG_BLAST => s.blast(id == BIG_BLAST, pitch),
        ENEMY_DEATH => s.kill(take, pitch, side),
        CRIT | WEAKPOINT => {
            s.ring(9., 147., hz(86), 0.63, -0.22, false);
            s.ring(37., 155., hz(91), 0.51, 0.22, false);
            s.noise((2, 44), [1970., 8970.], 0.58, (0.45, 0.32), 0., 0.);
            s.note(7., 81., 1237., 0.51, fm(2., 1.5).glide(0.5, 5.), 0.);
        }
        PICKUP => {
            let key = [88, 91, 90, 95, 88, 91][take];
            s.ring(3., 157., hz(key - 12), 0.69, side, false);
            s.ring(15., 119., hz(key), 0.54, -side, false);
            s.note(12., 59., hz(key - 5), 0.42, TRI.glide(1.03, 1.), 0.);
        }
        LEVEL_UP => s.level_up(),
        SHIELD_HIT | SHIELD_BREAK | STAGGER => {
            s.noise((2, 74), [1860., 8410.], 0.53, (0.45, 0.27), 0., 16830.);
            let notes: &[u8] = if id == SHIELD_HIT {
                &[83, 90]
            } else {
                &[93, 90, 86, 81]
            };
            for (i, &key) in notes.iter().enumerate() {
                let pan = if i % 2 == 0 { 0.39 } else { -0.39 };
                s.ring(
                    5. + 28. * i as f32,
                    130.,
                    hz(key),
                    0.51 * 0.87_f32.powi(i as i32),
                    pan,
                    false,
                );
            }
            s.thud(0., 86., 285., 0.67);
        }
        _ => {
            // Follow the pitch of each hero's original vocal.
            let rate = voice_rate(id)?;
            let f = match id {
                HURT_TANK => 298.,
                HURT_RUBBER_DUCK => 458.,
                _ => 362. * rate,
            };
            s.hurt(if take == 0 { f } else { 0.938 * f });
        }
    }
    Some(s.finish())
}

impl Layers {
    // Higher partials die away first. Wood has inharmonic modes and
    // settles a little below its starting pitch.
    fn ring(&mut self, at: f32, ms: f32, hz: f32, gain: f32, pan: f32, wood: bool) {
        let modes = if wood {
            [1., 2.72, 4.32, 6.15]
        } else {
            [1., 2.003, 3.001, 5.03]
        };
        for (i, mode) in modes.into_iter().enumerate() {
            let f = mode * hz;
            if f > 9800. {
                break;
            }
            let amp = [0.95, 0.42, 0.21, 0.13][i];
            let len = [1., 0.54, 0.39, 0.33][i];
            let end = if i == 0 && wood { 0.936 } else { 0.998 };
            let tone = SINE
                .decay(0.26)
                .attack(0.37 + i as f32 * 0.24)
                .glide(end, 11.);
            self.note(
                at + i as f32 * 0.16,
                ms * len,
                f,
                gain * amp,
                tone,
                if i % 2 == 0 { pan } else { -0.8 * pan },
            );
        }
    }

    fn thud(&mut self, at: f32, ms: f32, f: f32, gain: f32) {
        self.note(
            at,
            ms,
            f * 1.69,
            gain,
            MALLET.decay(0.32).attack(0.44).glide(0.565, 6.),
            0.,
        );
        self.note(
            at + 6.,
            ms * 0.85,
            f * 0.94,
            gain * 0.32,
            HOLLOW.decay(0.43).glide(0.987, 1.),
            0.,
        );
    }

    fn launch(&mut self, id: CueId, pitch: f32, side: f32) {
        let f = pitch
            * match id {
                RANGED_SHOT => 683.,
                BOW => 721.,
                VOLLEY => 592.,
                FROST => 884.,
                ORB => 610.,
                KEYCAP => 659.,
                BEAM => 781.,
                _ => 0.,
            };
        self.noise((1, 32), [1950., 8450.], 0.31, (0.45, 0.28), 0., 17640.);
        match id {
            RANGED_SHOT => {
                self.note(
                    3.,
                    66.,
                    f * 2.,
                    0.57,
                    pulse(0.285).decay(0.43).glide(0.39, 3.7),
                    0.,
                );
                self.note(
                    9.,
                    105.,
                    f * 0.98,
                    0.47,
                    TRI.decay(0.34).glide(0.45, 2.9),
                    -side,
                );
                self.ring(14., 65., f * 0.97, 0.32, side, true);
                self.note(
                    6.,
                    128.,
                    963. * pitch,
                    0.74,
                    MALLET.decay(0.45).glide(0.334, 2.08),
                    0.,
                );
                self.note(
                    25.,
                    126.,
                    602. * pitch,
                    0.37,
                    pulse(0.29).glide(0.4, 3.),
                    side,
                );
                self.note(15., 82., 1390. * pitch, 0.4, TRI.glide(1.412, 4.), 0.18);
            }
            BOW => {
                self.ring(2., 119., f, 0.77, side, false);
                self.ring(7., 119., f * 0.67, 0.55, -side, false);
                self.note(
                    4.,
                    126.,
                    599. * pitch,
                    0.82,
                    MALLET.decay(0.37).glide(1.31, 6.),
                    0.,
                );
                self.note(10., 76., f * 2., 0.38, TRI.glide(0.46, 4.), 0.13);
            }
            VOLLEY => {
                for i in 0..3 {
                    self.noise(
                        (i * 16, 37),
                        [1100. + 250. * i as f32, 6100.],
                        0.36,
                        (0.45, 0.32),
                        -0.43 + 0.43 * i as f32,
                        14000.,
                    );
                    self.note(
                        15. * i as f32,
                        47.,
                        f * 1.87,
                        0.4,
                        pulse(0.34).glide(0.35, 4.),
                        -0.24 + 0.24 * i as f32,
                    );
                }
            }
            FLAME => {
                for i in 0..4 {
                    self.noise(
                        (i * 25, 62),
                        [910. + i as f32 * 180., 7210.],
                        0.46,
                        (0.45, 0.4),
                        if i % 2 == 0 { 0.33 } else { -0.33 },
                        11987.,
                    );
                }
                self.note(24., 96., 788., 0.38, SAW.glide(0.43, 1.), 0.);
            }
            FROST | ORB | BEAM => {
                let (root, high) = if id == FROST {
                    (987.77, 1479.98)
                } else {
                    (f, hz(83))
                };
                self.ring(8., 155., root, 0.6, 0.11, false);
                self.ring(37., 137., high, 0.27, -0.23, false);
                let end = if id == BEAM { 0.47 } else { 2.41 };
                self.note(13., 106., f * 0.7, 0.41, MALLET.glide(end, 3.), 0.);
            }
            SPARK => {
                self.note(
                    12.,
                    103.,
                    864. * pitch,
                    0.61,
                    MALLET.decay(0.44).glide(0.48, 2.21),
                    0.,
                );
                self.note(
                    1.,
                    57.,
                    1944. * pitch,
                    0.55,
                    pulse(0.21).glide(0.26, 2.34),
                    -0.22,
                );
                self.note(
                    35.,
                    52.,
                    748. * pitch,
                    0.44,
                    fm(2.41, 1.5).glide(1.47, 1.74),
                    0.27,
                );
                for at in [0, 27, 54] {
                    self.noise((at, 21), [2040., 8440.], 0.37, (0.45, 0.3), 0., 11640.);
                }
            }
            KEYCAP => {
                self.ring(1., 37., f * 1.68, 0.59, side, true);
                self.ring(38., 55., f * 0.83, 0.69, -side, true);
                self.thud(9., 49., f * 0.46, 0.43);
                self.noise((37, 18), [1131., 6400.], 0.33, (0.45, 0.27), 0., 17800.);
            }
            _ => unreachable!(),
        }
    }

    fn contact(&mut self, heavy: bool, take: usize, pitch: f32) {
        let f = pitch
            * if heavy {
                392.
            } else {
                [487., 587., 431., 544., 462., 613.][take]
            };
        self.noise((1, 29), [1460., 7630.], 0.52, (0.45, 0.28), 0., 16800.);
        if heavy {
            self.thud(4., 106., 165., 0.92);
            self.ring(3., 85., f, 0.5, 0.13, true);
        } else {
            self.thud(4., 82., f * 0.423, 0.92);
            self.ring(3., 46., f, 0.5, 0.13, true);
        }
        match if heavy { 0 } else { take % 3 } {
            0 => {
                self.note(
                    1.6,
                    55.,
                    f * 2.17,
                    0.74,
                    MALLET.decay(0.53).glide(0.361, 2.51),
                    0.,
                );
                self.noise((13, 65), [931., 3002.], 0.47, (0.45, 0.28), -0.12, 7480.);
            }
            1 => {
                self.note(
                    3.,
                    83.,
                    1336. * pitch,
                    0.78,
                    fm(1.88, 1.).glide(0.33, 4.1),
                    -0.16,
                );
                self.noise((13, 58), [1840., 5720.], 0.69, (0.45, 0.42), 0.21, 12110.);
            }
            _ => {
                self.note(1., 53., f * 1.81, 0.69, pulse(0.34).glide(0.412, 3.4), 0.);
                self.note(23., 61., f * 0.623, 0.46, SINE.glide(1.49, 4.1), 0.18);
                self.noise((0, 21), [2660., 11440.], 0.43, (0.45, 0.27), 0., 0.);
            }
        }
        self.note(
            10.,
            81.,
            f * 2.,
            0.38,
            TRI.decay(0.41).glide(0.375, 2.31),
            0.,
        );
        if heavy {
            self.noise((23, 101), [881., 5680.], 0.48, (0.45, 0.29), 0.18, 14160.);
            self.ring(28., 97., 493., 0.49, -0.18, true);
            self.note(
                3.,
                142.,
                330.,
                0.98,
                MALLET.decay(0.44).glide(0.452, 7.),
                0.,
            );
            self.noise((19, 89), [246., 1540.], 0.6, (0.45, 0.51), -0.19, 0.);
        }
    }

    fn blast(&mut self, big: bool, pitch: f32) {
        self.thud(2., 137., pitch * if big { 133. } else { 163. }, 0.84);
        self.note(
            3.,
            184.,
            321. * pitch,
            1.15,
            MALLET.decay(0.45).glide(0.32, 6.7),
            0.,
        );
        self.noise((25, 131), [185., 1760.], 0.76, (0.45, 0.37), 0., 11440.);
        self.note(
            21.,
            144.,
            191. * pitch,
            0.63,
            fm(1.84, 1.).decay(0.51).glide(0.49, 2.58),
            0.,
        );
        self.note(
            3.,
            114.,
            714. * pitch,
            0.49,
            fm(2.34, 1.53).glide(0.405, 5.),
            0.,
        );
        self.noise((2, 91), [715., 5030.], 0.83, (0.45, 0.32), 0., 17770.);
        let debris = [(19, 84), (42, 92), (84, 71), (136, 54), (167, 45)];
        for (i, time) in debris.into_iter().enumerate() {
            let side = if i % 2 == 0 { 1. } else { -1. };
            let j = i as f32;
            self.noise(
                time,
                [1240. + j * 174., 8190.],
                0.72 * 0.77_f32.powi(i as i32),
                (0.45, 0.33),
                side * (0.18 + j * 0.09),
                18660. - 1407. * j,
            );
            self.ring(
                time.0 as f32 + 6.,
                61.,
                (652. + j * 118.) * pitch,
                0.29 * 0.78_f32.powi(i as i32),
                side * 0.33,
                true,
            );
        }
    }

    fn kill(&mut self, take: usize, pitch: f32, side: f32) {
        self.thud(1., 90., 257. * pitch, 0.81);
        let steps = [1047., 786., 525., 393.].map(|f| f * pitch);
        self.steps(3., 74., &steps, 0.42, pulse(0.32).decay(0.4), 0.);
        self.noise((2, 42), [1930., 8030.], 0.49, (0.45, 0.24), 0., 13980.);
        let degree = take.min(KILL_NOTES.len() - 1);
        let f = hz(KILL_NOTES[degree]);
        let last = degree == KILL_NOTES.len() - 1;
        self.ring(43., 258., f, 0.61, side, false);
        self.note(
            41.,
            163.,
            f * 0.5,
            if last { 0.38 } else { 0.68 },
            MALLET.decay(0.43).attack(3.4),
            -0.15,
        );
        self.note(48., 169., f, 0.33, pulse(0.25).decay(0.37).attack(7.6), 0.);
        self.note(51., 162., f * 2., 0.21, SINE.decay(0.35).attack(5.2), -side);
        let overtone = SINE.decay(0.36).attack(2.);
        self.note(63., 222., f * 1.007, 0.21, overtone, -0.4);
        // The last G rings repeatedly. Align its second unison with
        // the mallet so it doesn't disappear on a mono phone speaker.
        let start = if last { 65. + 500. / f } else { 65. };
        self.note(start, 222., f * 0.998, 0.198, overtone, 0.43);
        if degree == 2 || degree >= 4 {
            self.ring(89., 245., f * 1.5, 0.235, -side, false);
        }
    }

    fn level_up(&mut self) {
        for (i, key) in [76, 79, 84, 88, 91, 88, 96].into_iter().enumerate() {
            let pan = if i % 2 == 0 { 0.25 } else { -0.25 };
            self.ring(4. + 60. * i as f32, 162., hz(key), 0.6, pan, false);
        }
        for (i, key) in [60, 67, 72, 76, 79].into_iter().enumerate() {
            let pan = if i % 2 == 0 { 0.24 } else { -0.24 };
            self.note(
                13. + 96. * i as f32,
                153.,
                hz(key),
                0.43,
                TRI.decay(0.43),
                pan,
            );
        }
        for (at, key, pan) in [(370., 79, -0.32), (386., 84, 0.33), (402., 88, 0.04)] {
            self.ring(at, 258., hz(key), 0.4, pan, false);
        }
    }

    fn hurt(&mut self, f: f32) {
        self.thud(1., 67., 223., 0.81);
        self.noise((0, 47), [1610., 7650.], 0.43, (0.45, 0.27), 0., 0.);
        self.note(
            8.,
            53.,
            f * 1.8,
            0.74,
            MALLET.decay(0.95).glide(1.12, 2.),
            0.,
        );
        self.note(
            46.,
            123.,
            f * 2.,
            0.63,
            MALLET.decay(0.52).glide(0.5, 1.54).vibrato(0.027),
            0.,
        );
        self.note(
            17.,
            144.,
            f * 1.02,
            0.79,
            pulse(0.33).decay(0.66).glide(0.575, 1.65).vibrato(0.037),
            0.,
        );
        self.note(
            27.,
            148.,
            f * 1.51,
            0.53,
            HOLLOW.decay(0.54).glide(0.66, 1.52).vibrato(0.033),
            0.,
        );
        self.note(
            43.,
            103.,
            f * 3.01,
            0.33,
            TRI.decay(0.38).glide(0.5, 1.5),
            0.,
        );
    }
}
