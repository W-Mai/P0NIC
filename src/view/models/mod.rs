//! Compile-time voxel models for the arena stage.
//!
//! Each model is a `PreparedSpriteStack` baked at compile time plus the two
//! palette banks the sampled renderer shades it with. [`model`] is a plain
//! match over statics: O(1), no allocation, nothing to build at start-up.
//!
//! # Stage contract
//!
//! * `spacing_q8` is the size of one cell and of one layer in world units, Q8:
//!   256 is one unit per voxel, 512 is two. Render with
//!   `scale = layer_spacing = Fixed::from_ratio(spacing_q8, 256)` to get the
//!   intended world size.
//! * The pivot sits in the middle of the footprint with `z = 0` on the ground,
//!   so a model stands on its actor position. Layer 0 is always the ground
//!   layer, which leaves room for airborne models to keep a gap underneath.
//! * Model `x` runs right, `y` from the camera-facing front to the back and
//!   `z` up. Faces look toward low `y`.
//! * `light` and `dark` are the two `SampledStyle` banks: the stage lights the
//!   left half of a model from `light` and the right half from `dark`.
//! * `radius` is the measured footprint radius in world units (ground shadow)
//!   and `layers` the height in cells.

use crate::data::{CharacterId, EnemyId};
use mirui::types::Fixed;
use mirui_sprite_stack::PreparedSpriteStack;

mod foes;
mod furniture;
mod memes;
mod mutations;
mod palette;
mod player;
mod props;
pub mod rigs;
mod roster;
mod sculpt;
mod special_bosses;

/// One voxel model plus the two palette banks the sampled renderer uses.
pub struct VoxelModel {
    /// Compile-time/lazy stack. Extent <= 64x64 per layer, <= 32 layers for regular
    /// actors (<= 64 layers for towering bosses), palette <= 64 entries, all alpha 255.
    pub stack: &'static PreparedSpriteStack<'static>,
    /// Lit palette, packed RGBA (u32::from_le_bytes([r, g, b, 255])).
    pub light: &'static [u32],
    /// Shaded palette: same length and index order as `light`.
    pub dark: &'static [u32],
    /// Silhouette outline colour, packed RGBA.
    pub outline: u32,
    /// Layer count (height), for health bars and shadows.
    pub layers: u16,
    /// Footprint radius in sim world units, for the ground shadow.
    pub radius: Fixed,
}

/// Bosses are posed at 1.5× their sculpted size, to match the collision
/// radius the sim gives them. Anything that measures a boss footprint — the
/// stage's depth radius, the footprint test — scales by this.
pub const BOSS_SCALE: Fixed = Fixed::from_ratio(3, 2);

pub(crate) use palette::ELITE_COLORS;

pub(crate) fn enemy_scale(e: &crate::sim::Enemy) -> Fixed {
    use crate::sim::BossRole;
    if e.boss_role == BossRole::Phantom {
        Fixed::from_ratio(6, 5)
    } else if e.kind.def().boss || e.boss_role != BossRole::Standard {
        BOSS_SCALE
    } else if e.elite {
        crate::sim::enemies::ELITE_SCALE
    } else {
        Fixed::ONE
    }
}

pub(crate) fn enemy_height(e: &crate::sim::Enemy) -> Fixed {
    let m = enemy_model(e.kind, e.boss_role);
    Fixed::from_int(i32::from(m.layers))
        * Fixed::from_ratio(m.stack.spacing_q8(), 256)
        * enemy_scale(e)
        + if e.kind.flies() {
            Fixed::from_int(8)
        } else {
            Fixed::ZERO
        }
}

pub use props::{EntryKind, Prop, entry_prop, offer_prop, unknown_prop, visual};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelKind {
    Player(CharacterId),
    Enemy(EnemyId),
}

/// The model for `kind`: O(1), no allocation, returns a reference to a compile-time static.
pub use furniture::{
    pedestal_model, prop_model, prop_model_variant, server_rack_burning_model,
    server_rack_online_model, tower_wall_model,
};
pub use mutations::{accessory_model, aura_model, shadow_model, sparkle_model};
pub use player::hero_stride_model;
pub use rigs::{RigModelId, rig_model};
pub use roster::roster_model;
pub use special_bosses::{special_boss_model, special_boss_slot};

/// Resolve the 3D voxel model for a live enemy, honoring dedicated special/hidden
/// boss sculptures (`DebtCollector`, `NasdaqBehemoth`, `Undefined404`).
pub fn enemy_model(kind: EnemyId, role: crate::sim::BossRole) -> &'static VoxelModel {
    special_boss_model(role).unwrap_or_else(|| model(ModelKind::Enemy(kind)))
}

pub fn model(kind: ModelKind) -> &'static VoxelModel {
    match kind {
        ModelKind::Player(id) => match id {
            CharacterId::Allrounder => &player::ALLROUNDER,
            CharacterId::Warrior => &player::WARRIOR,
            CharacterId::Mage => &player::MAGE,
            CharacterId::Ranger => &player::RANGER,
            CharacterId::Tank => &player::TANK,
            CharacterId::Assassin => &player::ASSASSIN,
            CharacterId::Guardian => &player::GUARDIAN,
            CharacterId::Healer => &player::HEALER,
            CharacterId::Engineer => &player::ENGINEER,
            CharacterId::Hunter => &player::HUNTER,
            // The roster heroes ship as prebuilt stacks.
            CharacterId::Intern => roster_stack(100),
            CharacterId::OvertimeMonk => roster_stack(101),
            CharacterId::Burnout => roster_stack(102),
            CharacterId::NightOwl => roster_stack(103),
            CharacterId::RubberDuck => roster_stack(104),
            CharacterId::StackFrame => roster_stack(105),
            CharacterId::NullPointer => roster_stack(106),
            CharacterId::GarbageCollector => roster_stack(107),
        },
        ModelKind::Enemy(id) => match id {
            EnemyId::Chaser => &foes::CHASER,
            EnemyId::Runner => &foes::RUNNER,
            EnemyId::Tank => &foes::TANK,
            EnemyId::Shooter => &foes::SHOOTER,
            EnemyId::Charger => &foes::CHARGER,
            EnemyId::Exploder => &foes::EXPLODER,
            EnemyId::Splitter => &foes::SPLITTER,
            EnemyId::Healer => &foes::HEALER,
            EnemyId::Burrower => &foes::BURROWER,
            EnemyId::Wraith => &foes::WRAITH,
            EnemyId::Turret => &foes::TURRET,
            EnemyId::CrossClock => &foes::CROSS_CLOCK,
            EnemyId::SkewClock => &foes::SKEW_CLOCK,
            EnemyId::Swarm => &foes::SWARM,
            EnemyId::BigSwarm => &foes::BIG_SWARM,
            EnemyId::HeavyChaser => &foes::HEAVY_CHASER,
            EnemyId::Butcher => &foes::BUTCHER,
            EnemyId::Brood => &foes::BROOD,
            EnemyId::Golem => &foes::GOLEM,
            EnemyId::Tyrant => &foes::TYRANT,
            EnemyId::Hakimi => &memes::HAKIMI,
            EnemyId::MaoDie => &memes::MAO_DIE,
            EnemyId::MilkFrog => &memes::MILK_FROG,
            EnemyId::Capybara => &memes::CAPYBARA,
            EnemyId::Malou => &memes::MALOU,
            EnemyId::Mambo => &memes::MAMBO,
            // The roster mobs and bosses ship as prebuilt stacks.
            EnemyId::Deadline => roster_stack(200),
            EnemyId::Meeting => roster_stack(201),
            EnemyId::Inbox => roster_stack(202),
            EnemyId::Ticket => roster_stack(203),
            EnemyId::Ping => roster_stack(204),
            EnemyId::Lag => roster_stack(205),
            EnemyId::Cache => roster_stack(206),
            EnemyId::Leak => roster_stack(207),
            EnemyId::Fragment => roster_stack(208),
            EnemyId::Daemon => roster_stack(209),
            EnemyId::ZombieProc => roster_stack(210),
            EnemyId::OrphanProc => roster_stack(211),
            EnemyId::Semaphore => roster_stack(212),
            EnemyId::Mutex => roster_stack(213),
            EnemyId::RaceCondition => roster_stack(214),
            EnemyId::Overflow => roster_stack(215),
            EnemyId::Underflow => roster_stack(216),
            EnemyId::Segfault => roster_stack(217),
            EnemyId::Panic => roster_stack(218),
            EnemyId::Assert => roster_stack(219),
            EnemyId::Todo => roster_stack(220),
            EnemyId::Fixme => roster_stack(221),
            EnemyId::Deprecated => roster_stack(222),
            EnemyId::Legacy => roster_stack(223),
            EnemyId::TheDeadline => roster_stack(300),
            EnemyId::ScopeCreep => roster_stack(301),
            EnemyId::TheBurnout => roster_stack(302),
            EnemyId::MergeHell => roster_stack(303),
            EnemyId::ProdOutage => roster_stack(304),
            EnemyId::KunIdol => roster_stack(305),
            EnemyId::MilkFrogKing => roster_stack(306),
            EnemyId::PieChartOverlord => roster_stack(307),
        },
    }
}

/// A roster model's static by its roster id. Every call passes a literal that
/// `roster_model` is built for, so the lookup cannot miss.
fn roster_stack(id: u16) -> &'static VoxelModel {
    match roster_model(id) {
        Some(model) => model,
        None => panic!("no roster model for id {id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{CharacterLook, EnemyLook};

    fn all_kinds() -> impl Iterator<Item = ModelKind> {
        CharacterId::ALL
            .into_iter()
            .map(ModelKind::Player)
            .chain(EnemyId::ALL.into_iter().map(ModelKind::Enemy))
    }

    #[test]
    fn every_id_resolves_to_its_own_static() {
        let models: Vec<_> = all_kinds().map(model).collect();
        assert_eq!(models.len(), CharacterId::COUNT + EnemyId::COUNT);
        for (i, a) in models.iter().enumerate() {
            for b in &models[i + 1..] {
                assert!(!std::ptr::eq(*a, *b), "two ids share a model");
            }
        }
    }

    #[test]
    fn baked_looks_match_the_data_tables() {
        for id in CharacterId::ALL {
            assert_eq!(player::look(id), id.def().look, "{id:?}");
        }
        for id in EnemyId::ALL {
            assert_eq!(foes::look(id), id.def().look, "{id:?}");
        }
        assert_eq!(player::look(CharacterId::Allrounder), CharacterLook::Squire);
        assert_eq!(foes::look(EnemyId::Tyrant), EnemyLook::Tyrant);
    }

    #[test]
    fn stacks_fit_the_stage_limits() {
        for kind in all_kinds() {
            let m = model(kind);
            let [w, d, h] = m.stack.extent();
            let max_h = match kind {
                ModelKind::Enemy(id) if id.def().boss => 64,
                _ => 32,
            };
            assert!(
                w <= 64 && d <= 64 && h <= max_h,
                "{kind:?} extent {w}x{d}x{h} (max_h={max_h})"
            );
            assert_eq!(m.layers, h, "{kind:?} layer count");
            assert!(m.stack.spacing_q8() > 0, "{kind:?} spacing");
            let pivot = m.stack.pivot_q8();
            assert_eq!(pivot[0], i32::from(w) * 128, "{kind:?} x pivot");
            assert_eq!(pivot[1], i32::from(d) * 128, "{kind:?} y pivot");
            assert_eq!(pivot[2], 0, "{kind:?} z pivot");
            for level in m.stack.levels() {
                assert_eq!(level.step(), 1, "{kind:?} level step");
            }
        }
    }

    #[test]
    fn banks_match_the_stack_palette() {
        for kind in all_kinds() {
            let m = model(kind);
            let palette = m.stack.palette();
            assert!(
                !palette.is_empty() && palette.len() <= 64,
                "{kind:?} palette size"
            );
            assert_eq!(m.light.len(), palette.len(), "{kind:?} light bank");
            assert_eq!(m.dark.len(), palette.len(), "{kind:?} dark bank");
            for (i, rgba) in palette.iter().enumerate() {
                assert_eq!(rgba[3], 255, "{kind:?} palette alpha");
                assert_eq!(
                    m.light[i],
                    u32::from_le_bytes(*rgba),
                    "{kind:?} lit slot {i}"
                );
                assert_eq!(m.dark[i] >> 24, 255, "{kind:?} shaded alpha");
            }
            assert_eq!(m.outline >> 24, 255, "{kind:?} outline alpha");
        }
    }

    #[test]
    fn every_model_has_voxels_and_a_usable_radius() {
        for kind in all_kinds() {
            let m = model(kind);
            let cells: usize = m
                .stack
                .levels()
                .iter()
                .map(|level| level.layer_count())
                .sum();
            assert!(cells > 0, "{kind:?} has no layers");
            let mut occupied = 0;
            for layer in 0..m.stack.levels()[0].layer_count() {
                occupied += m.stack.levels()[0].layer(layer).map_or(0, <[_]>::len);
            }
            assert!(occupied > 0, "{kind:?} has no voxels");
            assert!(m.radius > Fixed::ZERO, "{kind:?} radius");
        }
    }

    /// The sampled path draws one palette with no lighting banks, so the model
    /// itself carries the top light: the roof cell of a column is never the
    /// darkest tone of its material family.
    #[test]
    fn roofs_are_baked_lighter_than_the_walls_below() {
        const DARKEST_TONES: [u8; 3] = [2, 3, 5];
        for kind in all_kinds() {
            let m = model(kind);
            let [w, d, h] = m.stack.extent();
            let level = m.stack.levels()[0];
            let mut top: Vec<Option<u8>> = vec![None; usize::from(w) * usize::from(d)];
            for z in 0..usize::from(h) {
                for cell in level.layer(z).unwrap_or_default() {
                    top[usize::from(cell.y) * usize::from(w) + usize::from(cell.x)] =
                        Some(cell.color);
                }
            }
            for (column, tone) in top.iter().enumerate() {
                if let Some(tone) = tone {
                    assert!(
                        !DARKEST_TONES.contains(tone),
                        "{kind:?} column {column} keeps darkest tone {tone} on its roof"
                    );
                }
            }
        }
    }

    /// The stage picks the coarsest stored level that fits, so a coarse level
    /// with no samples would make a model rasterize as nothing. Every model
    /// ships exactly one full-resolution level with voxels in it.
    #[test]
    fn every_model_ships_one_non_empty_full_resolution_level() {
        for kind in all_kinds() {
            let m = model(kind);
            let levels = m.stack.levels();
            assert_eq!(levels.len(), 1, "{kind:?} ships {} levels", levels.len());
            assert_eq!(levels[0].step(), 1, "{kind:?} base level step");
            let samples: usize = (0..levels[0].layer_count())
                .map(|layer| levels[0].layer(layer).map_or(0, <[_]>::len))
                .sum();
            assert!(samples > 0, "{kind:?} level 0 has no samples");
        }
    }

    /// Renders every model through the stage's own sampled path (the one that
    /// ignores `SampledStyle`: `scale = 1`, `max_cell_pixels = 1`, plain
    /// `SpriteView::draw`) at the arena's pitch, across the yaws the arena
    /// rotates actors to, and fails if nothing lands.
    #[test]
    fn every_model_rasterizes_through_the_stage_sampled_path() {
        use mirui::types::Fixed64;
        use mirui_sprite_stack::raster::sprites::{ProjectedStack, StackTransform};
        use mirui_sprite_stack::raster::{Frame, Projection, Workspace};

        const SIZE: usize = 320;
        const SENTINEL: u32 = 0x0101_0101;
        let pitch = Fixed::from_int(55);
        let (sin, cos) = (Fixed::sin_deg(pitch), Fixed::cos_deg(pitch));
        let slope = Fixed::from_ratio(sin.to_bits(), cos.to_bits());

        for kind in all_kinds() {
            let m = model(kind);
            for scale in [Fixed::ONE, cos] {
                for yaw in [0, 90, 180, 270] {
                    let angle = Fixed::from_int(yaw);
                    let (sy, cy) = (Fixed::sin_deg(angle), Fixed::cos_deg(angle));
                    let projection = Projection {
                        perspective: Fixed64::ZERO,
                        slope,
                        scale,
                        center: [Fixed::from_int(160), Fixed::from_int(240)],
                    };
                    // `prepare_sampled` builds the transform with `scale = 1` and
                    // takes `spacing_q8` for the layer spacing only.
                    let transform = StackTransform {
                        origin: [Fixed::ZERO, Fixed::ZERO, Fixed::ZERO],
                        axes: [
                            [cy, -sy, Fixed::ZERO],
                            [sy, cy, Fixed::ZERO],
                            [Fixed::ZERO, Fixed::ZERO, Fixed::ONE],
                        ],
                        scale: Fixed::ONE,
                        layer_spacing: Fixed::from_ratio(m.stack.spacing_q8(), 256),
                        depth_radius: Fixed::ZERO,
                    };
                    let mut stack = ProjectedStack::<64>::new(
                        m.stack,
                        transform,
                        &projection,
                        Fixed::ONE,
                        |_, _| Some(Fixed::ZERO),
                    )
                    .unwrap_or_else(|| panic!("{kind:?} does not project at yaw {yaw}"));
                    stack.prepare_regions(&projection);

                    let mut frame = Frame::new(SIZE, SIZE).expect("frame");
                    {
                        let mut pixels = frame.texture.pixels_mut().expect("pixels");
                        for pixel in pixels.bytes_mut().as_chunks_mut::<4>().0 {
                            pixel.copy_from_slice(&SENTINEL.to_le_bytes());
                        }
                    }
                    let mut workspace = Workspace::new(SIZE, SIZE).expect("workspace");
                    let palette = m.stack.palette();
                    workspace.with_canvas(&mut frame, |tile| {
                        tile.clear_depth();
                        stack.view().draw(tile, &projection, |sample| {
                            u32::from_le_bytes(palette[usize::from(sample.color)])
                        });
                    });
                    let painted = frame
                        .texture
                        .read_pixels()
                        .expect("readback")
                        .bytes()
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|pixel| u32::from_le_bytes(**pixel) != SENTINEL)
                        .count();
                    assert!(
                        painted > 0,
                        "{kind:?} rasterized no voxels at yaw {yaw}, scale {scale:?}"
                    );
                }
            }
        }
    }

    /// Footprints are authored against the simulation's collision radii; this
    /// prints the table so drift is visible when a model is reshaped.
    #[test]
    fn footprints_track_collision_radii() {
        for kind in all_kinds() {
            let m = model(kind);
            let sim = match kind {
                ModelKind::Player(_) => crate::sim::stats::PLAYER_RADIUS.to_f32(),
                ModelKind::Enemy(id) => id.def().radius.to_f32(),
            };
            let posed = match kind {
                ModelKind::Player(_) => Fixed::ONE,
                ModelKind::Enemy(id) if id.def().boss => BOSS_SCALE,
                ModelKind::Enemy(_) => Fixed::ONE,
            };
            let radius = (m.radius * posed).to_f32();
            let ratio = radius / sim;
            println!(
                "{kind:?}: footprint {radius:.1} vs collision {sim:.1} ({ratio:.2}), {} layers, spacing {}",
                m.layers,
                m.stack.spacing_q8()
            );
            assert!(
                (0.7..=1.45).contains(&ratio),
                "{kind:?} footprint {radius:.1} is far from collision radius {sim:.1}"
            );
        }
    }
}
