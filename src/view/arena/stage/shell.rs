//! At phone scale a single pixel can receive dozens of voxel samples.
//! Keep the original surface cells and their submission order. Dropping a
//! cell with just six solid neighbours can expose holes on diagonals, so
//! require a complete 3×3×3 block and leave headroom for subpixel rounding.
use std::sync::OnceLock;

use mirui::types::Fixed;
use mirui_sprite_stack::{PreparedSpriteStack, SparseLevel, StackSample};

use crate::data::EnemyId;
use crate::view::models::{ModelKind, model};

const MAX_CELL: Fixed = Fixed::from_ratio(7, 8);

struct Shell {
    offsets: Box<[usize]>,
    samples: Box<[StackSample]>,
}

/// Only the original, opaque, unit-spaced enemy sculpt belongs in a slot.
/// Variant stacks (squash, hit flash, special bosses) always use their own
/// samples. No camera position or animation state enters this cache.
pub(super) fn select(
    kind: EnemyId,
    stack: &'static PreparedSpriteStack<'static>,
    largest_cell: Fixed,
) -> Option<SparseLevel<'static>> {
    static CACHE: [OnceLock<Shell>; EnemyId::COUNT] = [const { OnceLock::new() }; EnemyId::COUNT];
    if largest_cell > MAX_CELL
        || kind.def().boss
        || !core::ptr::eq(stack, model(ModelKind::Enemy(kind)).stack)
        || stack.extent()[0] > 64
        || stack.spacing_q8() != 256
        || stack.levels()[0].step() != 1
    {
        return None;
    }
    let shell = CACHE[kind as usize].get_or_init(|| build(stack));
    SparseLevel::new(1, &shell.offsets, &shell.samples)
}

fn build(stack: &PreparedSpriteStack<'_>) -> Shell {
    let source = stack.levels()[0];
    let layers = source.layer_count();
    // One bit per column. A zero row around every layer and an empty
    // layer on either side protect the outside, including the roof/feet.
    let stride = usize::from(stack.extent()[1]) + 2;
    let row = |z: usize, y: u8| (z + 1) * stride + usize::from(y) + 1;
    let mut rows = vec![0u64; (layers + 2) * stride];
    let mut count = 0;
    for z in 0..layers {
        let layer = source.layer(z).unwrap_or_default();
        count += layer.len();
        for s in layer {
            rows[row(z, s.y)] |= 1 << s.x;
        }
    }
    // First intersect the three adjacent columns. The remaining 3×3
    // neighbourhood in y,z only needs nine row reads per row.
    for bits in &mut rows {
        *bits &= (*bits << 1) & (*bits >> 1);
    }
    let mut offsets = Vec::with_capacity(layers + 1);
    let mut samples = Vec::with_capacity(count);
    offsets.push(0);
    for z in 0..layers {
        let strip = |i: usize| rows[i - 1] & rows[i] & rows[i + 1];
        let mut last = 0;
        let mut interior = 0;
        for &s in source.layer(z).unwrap_or_default() {
            let i = row(z, s.y);
            if last != i {
                last = i;
                interior = strip(i - stride) & strip(i) & strip(i + stride);
            }
            if interior & (1 << s.x) == 0 {
                samples.push(s);
            }
        }
        offsets.push(samples.len());
    }
    Shell {
        offsets: offsets.into_boxed_slice(),
        samples: samples.into_boxed_slice(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::arena::stage::enemy_stack;

    #[test]
    fn only_fully_enclosed_samples_are_skipped_and_variants_stay_full() {
        let id = EnemyId::Turret;
        let full = enemy_stack(id, Fixed::ONE, false);
        let shell = select(id, full, MAX_CELL).unwrap();
        assert!(select(id, full, MAX_CELL + Fixed::from_bits(1)).is_none());
        assert!(select(id, enemy_stack(id, Fixed::ONE, true), MAX_CELL).is_none());
        assert!(select(id, enemy_stack(id, Fixed::HALF, false), MAX_CELL).is_none());
        let boss = EnemyId::Tyrant;
        assert!(select(boss, enemy_stack(boss, Fixed::ONE, false), MAX_CELL).is_none());

        let level = full.levels()[0];
        let [w, d, h] = full.extent().map(usize::from);
        let mut solid = vec![false; w * d * h];
        let index = |s: &StackSample, z: usize| usize::from(s.x) + w * (usize::from(s.y) + d * z);
        for z in 0..h {
            for s in level.layer(z).unwrap() {
                solid[index(s, z)] = true;
            }
        }
        let mut skipped = 0;
        for z in 0..h {
            let mut retained = shell.layer(z).unwrap().iter();
            for s in level.layer(z).unwrap() {
                let (x, y) = (usize::from(s.x), usize::from(s.y));
                let enclosed = x > 0
                    && x + 1 < w
                    && y > 0
                    && y + 1 < d
                    && z > 0
                    && z + 1 < h
                    && (z - 1..=z + 1).all(|k| {
                        (y - 1..=y + 1).all(|j| (x - 1..=x + 1).all(|i| solid[i + w * (j + d * k)]))
                    });
                if enclosed {
                    skipped += 1;
                } else {
                    assert_eq!(retained.next(), Some(s));
                }
            }
            assert!(retained.next().is_none());
        }
        assert!(skipped > 0);
    }
}
