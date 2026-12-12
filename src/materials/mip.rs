//! Repeat-filter each material independently. A one-texel gutter copies the
//! opposite edge of the same tile, so filtering never reads a neighbouring
//! atlas entry. RGBA channels occupy separate 16-bit lanes during interpolation.

const LANES: u64 = 0x00ff_00ff_00ff_00ff;
const ROUND: u64 = 0x0080_0080_0080_0080;

#[derive(Default)]
pub(crate) struct Tile {
    pixels: Vec<u64>,
}

#[derive(Clone, Copy)]
struct Level {
    side: usize,
    start: usize,
}

impl Level {
    fn next(self) -> Self {
        Self {
            side: (self.side / 2).max(1),
            start: self.start + (self.side + 2).pow(2),
        }
    }
}

/// Compute once per scanline for the floor. The last level of a 48px tile
/// averages all nine texels of the 3x3 level rather than dropping the edges.
#[derive(Clone, Copy)]
pub(crate) struct Filter {
    level: Level,
    mix: u64,
    sharpness: i32,
}

impl Filter {
    pub fn new(side: u16, footprint: f64) -> Self {
        let mut level = Level {
            side: usize::from(side),
            start: 0,
        };
        let mut span = footprint;
        while level.side > 1 && span >= (level.side as f64 / level.next().side as f64) {
            span *= level.next().side as f64 / level.side as f64;
            level = level.next();
        }
        let mix = if span > 1.0 && level.side > 1 {
            ((span - 1.0) * 256.0 / (level.side as f64 / level.next().side as f64 - 1.0)) as u64
        } else {
            0
        };
        // Keep magnified pixels flat in the centre, filtering only the part
        // of each texel boundary covered by a destination pixel.
        let sharpness = (256.0 / footprint.clamp(0.125, 1.0)) as i32;
        Self {
            level,
            mix,
            sharpness,
        }
    }

    #[inline]
    pub fn sample(self, tile: &Tile, u: usize, v: usize) -> [u8; 4] {
        let a = tile.bilinear(self.level, u, v, self.sharpness);
        let c = if self.mix == 0 {
            a
        } else {
            lerp(a, tile.bilinear(self.level.next(), u, v, 256), self.mix)
        };
        [c as u8, (c >> 16) as u8, (c >> 32) as u8, (c >> 48) as u8]
    }
}

#[inline]
fn lerp(a: u64, b: u64, t: u64) -> u64 {
    ((a * (256 - t) + b * t + ROUND) >> 8) & LANES
}

impl Tile {
    pub fn ready(&self) -> bool {
        !self.pixels.is_empty()
    }

    pub fn rebuild(&mut self, rgba: &[u8], side: u16) {
        let mut level = Level {
            side: usize::from(side),
            start: 0,
        };
        self.pixels.clear();
        if rgba.len() != level.side * level.side * 4 {
            return;
        }
        let mut previous = level;
        loop {
            let n = level.side;
            for y in 0..n + 2 {
                for x in 0..n + 2 {
                    let x = (x + n - 1) % n;
                    let y = (y + n - 1) % n;
                    let pixel = if level.start == 0 {
                        let i = (y * n + x) * 4;
                        u64::from(rgba[i])
                            | (u64::from(rgba[i + 1]) << 16)
                            | (u64::from(rgba[i + 2]) << 32)
                            | (u64::from(rgba[i + 3]) << 48)
                    } else {
                        let stride = previous.side + 2;
                        let k = previous.side / n;
                        let start = previous.start + (y * k + 1) * stride + x * k + 1;
                        let mut sum = 0u64;
                        for j in 0..k {
                            for i in 0..k {
                                sum += self.pixels[start + j * stride + i];
                            }
                        }
                        let count = (k * k) as u64;
                        let mut avg = 0;
                        for shift in [0, 16, 32, 48] {
                            avg |= ((((sum >> shift) & 0xffff) + count / 2) / count) << shift;
                        }
                        avg
                    };
                    self.pixels.push(pixel);
                }
            }
            if n == 1 {
                break;
            }
            previous = level;
            level = level.next();
        }
    }

    #[inline]
    fn bilinear(&self, level: Level, u: usize, v: usize, sharpness: i32) -> u64 {
        let axis = |t: usize| {
            let q = (t & 65535) * level.side + 32768;
            let fraction = ((q >> 8) & 255) as i32;
            (
                q >> 16,
                (128 + (((fraction - 128) * sharpness) >> 8)).clamp(0, 256) as u64,
            )
        };
        let (x, fx) = axis(u);
        let (y, fy) = axis(v);
        let stride = level.side + 2;
        let i = level.start + y * stride + x;
        let p = &self.pixels[i..i + stride + 2];
        lerp(lerp(p[0], p[1], fx), lerp(p[stride], p[stride + 1], fx), fy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receding_checkerboard_stays_stable_under_camera_motion() {
        for side in [32u16, 48] {
            let mut tile = Tile::default();
            let pixels: Vec<_> = (0..side * side)
                .flat_map(|i| {
                    let bit = ((i / side + i % side) % 2) as u8;
                    [bit * 255, (1 - bit) * 255, 16, 255]
                })
                .collect();
            tile.rebuild(&pixels, side);
            // At least two texels per pixel: a moving checker averages to
            // the same colour at every fractional offset and every LOD.
            for footprint in [2., 2.25, 7., 16., 31., 48., 100.] {
                let filter = Filter::new(side, footprint);
                for i in 0..1024 {
                    assert_eq!(filter.sample(&tile, i * 129, i * 63), [128, 128, 16, 255]);
                }
            }
            let near = Filter::new(side, 0.2);
            let center = 32768 / usize::from(side);
            assert_eq!(near.sample(&tile, center, center), [0, 255, 16, 255]);
            assert_eq!(near.sample(&tile, 0, center), [128, 128, 16, 255]);
        }
    }

    #[test]
    fn fractional_lod_blends_across_levels_and_includes_last_three_by_three() {
        let mut tile = Tile::default();
        let pixels: Vec<_> = (0..48 * 48)
            .flat_map(|i| [if i % 48 >= 32 { 240 } else { 0 }, 153, 0, 255])
            .collect();
        tile.rebuild(&pixels, 48);
        let sample = |span| Filter::new(48, span).sample(&tile, 54614, 8192);
        assert_eq!(sample(16.), [240, 153, 0, 255]);
        assert_eq!(sample(32.), [160, 153, 0, 255]);
        assert_eq!(sample(48.), [80, 153, 0, 255]);
        for span in [1., 2., 4., 8., 16., 48.] {
            assert!(sample(span - 0.0001)[0].abs_diff(sample(span + 0.0001)[0]) <= 1);
        }
        tile.rebuild(&[255, 0, 255, 255].repeat(48 * 48), 48);
        assert_eq!(Filter::new(48, 32.).sample(&tile, 0, 0), [255, 0, 255, 255]);
    }
}
