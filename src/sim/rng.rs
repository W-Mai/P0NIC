//! Seedable, deterministic PRNG (xorshift64*). Same seed + same call sequence
//! reproduces a run exactly. No heap, no platform entropy.

use mirui::types::Fixed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng {
    pub(super) state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        // xorshift needs a non-zero state; map 0 to a fixed odd constant.
        let state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Rng { state }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform fixed-point value in `[0, 1)`.
    pub fn next_fixed(&mut self) -> Fixed {
        // 24 random bits scaled by 2^-24; the ratio keeps the Q24.8 layout private.
        Fixed::from_ratio((self.next_u64() >> 40) as i32, 1 << 24)
    }

    /// Uniform integer in `[0, n)`; returns 0 when `n == 0`.
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as u32
        }
    }

    /// Uniform fixed-point value in `[lo, hi)`.
    pub fn range_i32(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        lo + self.below((hi - lo) as u32) as i32
    }

    pub fn range(&mut self, lo: Fixed, hi: Fixed) -> Fixed {
        lo + (hi - lo) * self.next_fixed()
    }

    /// True with probability `p` (clamped to `[0, 1]`).
    pub fn chance(&mut self, p: Fixed) -> bool {
        self.next_fixed() < p.clamp(Fixed::ZERO, Fixed::ONE)
    }

    /// Weighted pick over `(item, weight)` pairs; `None` for an empty slice.
    pub fn weighted<'a, T>(&mut self, items: &'a [(T, u16)]) -> Option<&'a T> {
        let total: u32 = items.iter().map(|(_, w)| *w as u32).sum();
        if total == 0 {
            return None;
        }
        let mut roll = self.below(total);
        for (item, w) in items {
            let w = *w as u32;
            if roll < w {
                return Some(item);
            }
            roll -= w;
        }
        items.last().map(|(item, _)| item)
    }
}
