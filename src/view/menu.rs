//! Title-screen voxel stage: the whole cast stands around the title panel.
//!
//! Ten heroes crowd the ground either side of the panel, four enemies prowl
//! the far ground behind it and the six meme mobs mill about in front of and
//! beside the heroes. Every one of them breathes, turns to the pointer
//! and hops when the logo is kicked, while a slow camera sway keeps the ground
//! moving. The members only exist while the title screen is up, so any other
//! screen pays nothing for the stage.
//!
//! The cast is authored against a fixed world width ([`WORLD_WIDTH`]) and the
//! camera scale adapts to the viewport, so the layout holds from the 400x225
//! headless size up to a desktop window; a compact viewport drops the slots
//! that would not fit.

use core::cell::RefCell;

use mirui::core::model::ModelHandle;
use mirui::input::event::PointerCursor;
use mirui::input::event::input::Key;
use mirui::prelude::*;
use mirui::ui::{ComputedRect, IgnoreHitTest};
use mirui_sprite_stack::{
    Camera, Geometry, Pose, SampledVisual, StackStage, StackStageCommands, StackStageHandle,
    StackViewport, StackVisual,
};

use crate::data::{CharacterId, EnemyId};
use crate::model::{Game, GameHandle, Screen};
use crate::ui::achievements;
use crate::ui::codex::{self, meta_ui};
use crate::ui::title;
use crate::ui::widgets::is_compact;
use crate::view::arena::paint::ArenaPainter;
use crate::view::arena::stage::facing_yaw;
use crate::view::models::{self, EntryKind, ModelKind, entry_prop, unknown_prop, visual};

/// Stage members the title cast may hold at once.
const STAGE_CAPACITY: usize = 24;
/// Slots in [`SLOTS`].
const SLOT_COUNT: usize = 20;
/// World width the camera frames. The layout is authored against it and the
/// camera scale is derived from it, so the cast keeps its place at any size.
const WORLD_WIDTH: i32 = 356;
/// Depth the layout is authored against, in world units either side of the
/// camera: a viewport that shows less squeezes the far rows in.
const LAYOUT_DEPTH: i32 = 189;
/// Camera tilt: low enough that the cast reads as standing on the ground.
const PITCH_DEG: i32 = 32;
/// Camera sway amplitude and period: a slow drift, never a swing. A compact
/// viewport halves it, because the cast stands much closer to the panel there.
const SWAY_DEG: i32 = 8;
const SWAY_COMPACT_DEG: i32 = 4;
const SWAY_PERIOD_MS: u64 = 10_000;
/// The stage's clock grid. The viewport re-rasterises the whole cast whenever
/// the camera or any member's pose changes, so the cast only moves on this
/// grid: between ticks nothing changes and the viewport reuses its cached
/// frame. Everything on stage is slow — sway, breathing, patrol — so a coarse
/// tick reads the same, and it halves the stage's cost per frame.
const STAGE_TICK_MS: u64 = 33;

/// Snap a clock reading to the stage's tick grid.
fn stage_tick(clock_ms: u64) -> u64 {
    clock_ms / STAGE_TICK_MS * STAGE_TICK_MS
}

/// Idle breathing: one vertical cycle per period.
const BREATH_PERIOD_MS: u64 = 2_600;
/// Enemy patrol: one pass across the far ground per period.
const WANDER_PERIOD_MS: u64 = 7_400;
/// Logo kick: one hop, then a small settle. Each slot lags the last a little.
const HOP_MS: u64 = 420;
const SETTLE_MS: u64 = 260;
const HOP_HEIGHT: i32 = 13;
const HOP_STAGGER_MS: u64 = 18;
/// How close the pointer has to come before a skittish enemy backs off, and
/// how far it backs off.
const RECOIL_REACH: i32 = 72;
const RECOIL_PUSH: i32 = 14;
/// Turning toward the pointer: time constant and top rate, per millisecond.
const TURN_TAU_MS: i32 = 140;
const TURN_RATE: i32 = 6;
/// Ground shadows: a wide soft disc under each member.
const SHADOW_SOFT: Color = Color::rgba(8, 6, 14, 46);

/// One cast member: what it is and where it stands.
struct Slot {
    kind: ModelKind,
    /// Ground position in the wide layout, in world units (x right, z away).
    wide: [i32; 2],
    /// Ground position on a compact viewport, or `None` when the slot is
    /// dropped there to keep the cast clear of the panel.
    compact: Option<[i32; 2]>,
    /// Breathing and patrol phase, in milliseconds.
    phase_ms: i32,
    /// Patrol amplitude along x, in world units; zero stands still.
    wander: i32,
    /// Whether a nearby pointer makes it back away.
    skittish: bool,
}

/// The cast: five heroes either side of the panel, four enemies behind it.
const SLOTS: [Slot; SLOT_COUNT] = [
    Slot {
        kind: ModelKind::Player(CharacterId::Allrounder),
        wide: [-160, -34],
        compact: Some([-106, -110]),
        phase_ms: 0,
        wander: 0,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Player(CharacterId::Mage),
        wide: [-130, -34],
        compact: Some([-72, -110]),
        phase_ms: 410,
        wander: 0,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Player(CharacterId::Ranger),
        wide: [-100, -34],
        compact: None,
        phase_ms: 830,
        wander: 0,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Player(CharacterId::Tank),
        wide: [-145, 34],
        compact: None,
        phase_ms: 1_240,
        wander: 0,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Player(CharacterId::Healer),
        wide: [-115, 34],
        compact: None,
        phase_ms: 1_650,
        wander: 0,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Player(CharacterId::Warrior),
        wide: [100, -34],
        compact: Some([72, -110]),
        phase_ms: 260,
        wander: 0,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Player(CharacterId::Assassin),
        wide: [130, -34],
        compact: Some([106, -110]),
        phase_ms: 690,
        wander: 0,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Player(CharacterId::Hunter),
        wide: [160, -34],
        compact: None,
        phase_ms: 1_100,
        wander: 0,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Player(CharacterId::Guardian),
        wide: [115, 34],
        compact: None,
        phase_ms: 1_520,
        wander: 0,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Player(CharacterId::Engineer),
        wide: [145, 34],
        compact: None,
        phase_ms: 1_930,
        wander: 0,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Enemy(EnemyId::Chaser),
        wide: [-118, 118],
        compact: Some([-140, -110]),
        phase_ms: 300,
        wander: 22,
        skittish: true,
    },
    Slot {
        kind: ModelKind::Enemy(EnemyId::Wraith),
        wide: [-38, 132],
        compact: Some([140, -110]),
        phase_ms: 1_700,
        wander: 30,
        skittish: true,
    },
    Slot {
        kind: ModelKind::Enemy(EnemyId::Exploder),
        wide: [36, 132],
        compact: None,
        phase_ms: 2_400,
        wander: 26,
        skittish: true,
    },
    Slot {
        kind: ModelKind::Enemy(EnemyId::Tyrant),
        wide: [122, 116],
        compact: None,
        phase_ms: 900,
        wander: 8,
        skittish: false,
    },
    // The meme crew: scattered around the heroes and in front of the panel,
    // each with its own patrol so they read as a crowd, not a lineup.
    Slot {
        kind: ModelKind::Enemy(EnemyId::Hakimi),
        wide: [-96, -70],
        compact: Some([-40, -110]),
        phase_ms: 210,
        wander: 12,
        skittish: true,
    },
    Slot {
        kind: ModelKind::Enemy(EnemyId::MaoDie),
        wide: [96, -70],
        compact: Some([40, -110]),
        phase_ms: 640,
        wander: 10,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Enemy(EnemyId::MilkFrog),
        wide: [-120, 6],
        compact: Some([0, -110]),
        phase_ms: 1_050,
        wander: 16,
        skittish: true,
    },
    Slot {
        kind: ModelKind::Enemy(EnemyId::Capybara),
        wide: [120, 6],
        compact: None,
        phase_ms: 1_480,
        wander: 5,
        skittish: false,
    },
    Slot {
        kind: ModelKind::Enemy(EnemyId::Malou),
        wide: [-60, -110],
        compact: None,
        phase_ms: 1_890,
        wander: 22,
        skittish: true,
    },
    Slot {
        kind: ModelKind::Enemy(EnemyId::Mambo),
        wide: [60, -110],
        compact: None,
        phase_ms: 2_320,
        wander: 18,
        skittish: false,
    },
];

/// Where the cast stands once the records panel joins the page: four heroes
/// and all six memes in the free bands beside and above the panels, so nothing
/// hides behind the records. `None` drops the slot while records are up.
const RECORDS_HOMES: [Option<[i32; 2]>; SLOT_COUNT] = [
    Some([-150, -10]), // Allrounder
    Some([-120, 45]),  // Mage
    None,              // Ranger
    None,              // Tank
    None,              // Healer
    Some([150, -10]),  // Warrior
    Some([120, 45]),   // Assassin
    None,              // Hunter
    None,              // Guardian
    None,              // Engineer
    None,              // Chaser
    None,              // Wraith
    None,              // Exploder
    None,              // Tyrant
    Some([-95, -45]),  // Hakimi
    Some([95, -45]),   // MaoDie
    Some([-150, 60]),  // MilkFrog
    Some([160, 60]),   // Capybara
    Some([-110, 80]),  // Malou
    Some([110, 80]),   // Mambo
];

/// Everything the stage draws from: the camera, the layout in use and the eased
/// per-slot state. Written once per tick by [`reconcile`] and read by the member
/// visuals and the shadow view, so both always agree.
struct Cast {
    camera: Camera,
    /// Widget pixels per frame pixel, used to turn the pointer back into world
    /// units and to size the ground shadows.
    frame_scale: Fixed,
    /// How much of the layout's depth the viewport can show, at most one.
    depth_fit: Fixed,
    compact: bool,
    records: bool,
    /// Slots currently on stage.
    live: [bool; SLOT_COUNT],
    /// Eased facing per slot, in sim radians (0 = +x, 90 degrees = +z).
    facing: [Fixed; SLOT_COUNT],
    /// Eased back-off per slot, in world units.
    recoil: [[Fixed; 2]; SLOT_COUNT],
    last_ms: u64,
}

impl Cast {
    const fn new() -> Self {
        Self {
            camera: Camera {
                center: [Fixed::ZERO; 3],
                yaw: Fixed::ZERO,
                pitch: Fixed::from_int(PITCH_DEG),
                scale: Fixed::ONE,
                focal_distance: None,
                range: Fixed::from_int(460),
            },
            frame_scale: Fixed::ONE,
            depth_fit: Fixed::ONE,
            compact: false,
            records: false,
            live: [false; SLOT_COUNT],
            facing: [Fixed::ZERO; SLOT_COUNT],
            recoil: [[Fixed::ZERO; 2]; SLOT_COUNT],
            last_ms: 0,
        }
    }

    /// Advance the eased state one tick and return the slots that should be on
    /// stage.
    fn step(
        &mut self,
        clock_ms: u64,
        rect: Rect,
        pointer: [Fixed; 2],
        present: bool,
        on_title: bool,
        records: bool,
    ) -> [bool; SLOT_COUNT] {
        let clock_ms = stage_tick(clock_ms);
        let dt = clock_ms.saturating_sub(self.last_ms).min(64) as i32;
        self.last_ms = clock_ms;
        let (width, height, frame_scale) = frame_of(rect);
        self.frame_scale = frame_scale;
        self.compact = is_compact(rect.w);
        self.records = records;
        // The integer-resolution frame may be larger than the surface, so the
        // camera frames the part of it that can actually be seen.
        let visible = (
            width.min(rect.w / frame_scale),
            height.min(rect.h / frame_scale),
        );
        self.camera = camera_for(visible.0, clock_ms, self.compact);
        self.depth_fit = (visible.1
            / (self.camera.scale * 2 * Fixed::sin_deg(self.camera.pitch))
            / Fixed::from_int(LAYOUT_DEPTH))
        .min(Fixed::ONE);
        let ground = present.then(|| pointer_ground(self.camera, rect, frame_scale, pointer));
        let mut desired = [false; SLOT_COUNT];
        for slot in 0..SLOT_COUNT {
            let spec = &SLOTS[slot];
            let [x, z] = ground_of(slot, clock_ms, self.compact, self.depth_fit, records);
            let (x, z) = (x + self.recoil[slot][0], z + self.recoil[slot][1]);
            let target = match ground {
                Some(point) if point[0] != x || point[1] != z => {
                    Fixed::atan2(point[1] - z, point[0] - x)
                }
                _ => default_facing(slot),
            };
            let delta = wrap_pi(target - self.facing[slot]);
            let top = Fixed::from_ratio(dt * TURN_RATE, 1_000);
            let step = (delta * Fixed::from_ratio(dt, TURN_TAU_MS)).clamp(-top, top);
            self.facing[slot] = wrap_pi(self.facing[slot] + step);
            self.recoil[slot] = recoil_target(spec, self.recoil[slot], ground, x, z, dt);
            desired[slot] = on_title
                && (!self.compact || spec.compact.is_some())
                && (!records || RECORDS_HOMES[slot].is_some());
        }
        self.live = desired;
        desired
    }
}

thread_local! {
    static CAST: RefCell<Cast> = const { RefCell::new(Cast::new()) };
    static STAGE: RefCell<Option<StackStageHandle>> = const { RefCell::new(None) };
}

/// Register the title stage: its own `StackStage`, the shadow view and the
/// system that keeps the cast in step with the title screen.
///
/// Without this the stage still composes — it simply has no members.
pub fn install<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, game: &GameHandle) {
    let stage = app.add_model(StackStage::bounded(STAGE_CAPACITY)).finish();
    STAGE.with(|slot| *slot.borrow_mut() = Some(stage));
    app.with_widget(paint_shadows::view());
    app.add_system(reconcile::system(game.clone()));
    // One one-member stage per card slot, made once: a card re-rasterises only
    // its own model, and a page turn swaps members instead of rebuilding them.
    let mut stages = Vec::with_capacity(CARD_SLOTS);
    for _ in 0..CARD_SLOTS {
        stages.push(Some(app.add_model(StackStage::bounded(1)).finish()));
    }
    CARD_STAGES.with(|slots| *slots.borrow_mut() = stages);
    app.with_widget(paint_card_glow::view());
    // The arena's off-screen boss arrow lives with the plate it serves; its
    // view registers here because this is the one install the app calls.
    app.with_widget(crate::ui::arena::paint_boss_arrow::view());
    app.add_system(reconcile_cards::system(game.clone()));
    // A node-level `on Key` only fires while the node is focused, so the
    // collection screens' shortcuts hang off an App-level listener instead.
    app.on_event(Key::EVENT, meta_key::callback(game.clone()));
}

/// Route a key press to the collection screens: their own keys while one is
/// open, the two title entries otherwise. Returns `true` when it handled the
/// press, which keeps it from the game's own key handling.
#[event]
fn meta_key(event: event!(Key), game: model!(Game)) -> bool {
    let state = meta_ui().get();
    if state.open {
        return codex::meta_key(event, state.achievements, game);
    }
    if game.read(|game| game.screen) != Screen::Title {
        return false;
    }
    title::title_key(event)
}

/// The title screen's voxel stage: ground shadows, then the voxel cast over
/// them. Transparent, so the title backdrop shows through, and it never takes
/// input.
#[compose]
pub fn menu_stage(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            visible: ${ game.screen() == Screen::Title }
        ) [IgnoreHitTest] {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                MenuShadows { game: game.clone() },
            ]
            StackViewport (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                stage: ${ stage_handle(&game) },
                camera: ${ stage_camera(&game) },
                resolution: title_resolution()
            )
        }
    }
}

/// Marks a stage member and the slot it plays.
#[component]
struct MenuMember {
    slot: u8,
}

/// Keeps the cast in step with the title screen: eases every facing, decides
/// which slots belong on stage and spawns or despawns to match. Nothing is
/// allocated once the set has settled.
#[system(order = Normal)]
fn reconcile(
    game: model!(Game),
    views: query!(MenuShadows, ComputedRect),
    members: query!(Entity, MenuMember, StackVisual),
    commands: commands!(),
) {
    let Some((_, computed)) = views.into_iter().next() else {
        return;
    };
    let rect = computed.0;
    let (clock_ms, on_title, pointer, present, records) = game.read(|state| {
        (
            state.clock_ms,
            state.screen == Screen::Title,
            state.input.pointer,
            state.input.pointer_present,
            state.save.runs() > 0,
        )
    });
    let desired = CAST.with(|cast| {
        cast.borrow_mut()
            .step(clock_ms, rect, pointer, present, on_title, records)
    });
    let mut mounted = 0u32;
    for (entity, member, _) in members {
        let slot = usize::from(member.slot);
        if slot < SLOT_COUNT && desired[slot] {
            mounted |= 1 << slot;
        } else {
            commands.despawn(entity);
        }
    }
    let stage = stage_handle(game);
    for (slot, &wanted) in desired.iter().enumerate() {
        if wanted && mounted & (1 << slot) == 0 {
            commands.stage(&stage).spawn(
                MenuMember { slot: slot as u8 },
                StackVisual::from_model(game, move |handle| {
                    handle.revision();
                    handle.read(|state| member_visual(state, slot))
                }),
            );
        }
    }
}

/// Soft ground shadows, painted under the stage.
#[component]
pub struct MenuShadows {
    pub game: model!(Game),
}

#[view(component = MenuShadows, invalidation = Visual)]
pub fn paint_shadows(game: model!(component.game, watch(revision)), paint: paint!()) {
    let rect = paint.rect();
    let (camera, frame_scale, depth_fit, compact, records, live) = CAST.with(|cast| {
        let cast = cast.borrow();
        (
            cast.camera,
            cast.frame_scale,
            cast.depth_fit,
            cast.compact,
            cast.records,
            cast.live,
        )
    });
    let px_per_unit = camera.scale * frame_scale;
    let squash = Fixed::sin_deg(camera.pitch);
    let clock_ms = stage_tick(game.clock_ms);
    let mut painter = ArenaPainter::new(paint);
    for slot in 0..SLOT_COUNT {
        if !live[slot] {
            continue;
        }
        let model = models::model(SLOTS[slot].kind);
        let [x, z] = ground_of(slot, clock_ms, compact, depth_fit, records);
        let Some(feet) = project_title(camera, rect, [x, Fixed::ZERO, z]) else {
            continue;
        };
        // A hop lifts the body off the ground, so its shadow shrinks and fades.
        let lift = hop(clock_ms, game.logo_kick_ms, slot);
        let shrink = Fixed::ONE - (lift / Fixed::from_int(48)).clamp(Fixed::ZERO, Fixed::ONE) / 2;
        let rx = model.radius * px_per_unit * shrink;
        let ry = rx * squash;
        painter.ellipse(feet, rx, ry, SHADOW_SOFT);
    }
}

/// The title stage's handle. It is installed once and never changes, so this
/// reads no model revision on purpose: a `stage:` binding that re-evaluates
/// every frame makes `StackViewport` advance its stamp and re-rasterise the
/// whole cast even when nothing moved.
fn stage_handle(game: &GameHandle) -> StackStageHandle {
    STAGE
        .with(|slot| slot.borrow().clone())
        .unwrap_or_else(|| game.stage())
}

fn stage_camera(game: &GameHandle) -> Camera {
    let _ = game.revision();
    CAST.with(|cast| cast.borrow().camera)
}

fn member_visual(game: &Game, slot: usize) -> StackVisual {
    let model = models::model(SLOTS[slot].kind);
    let (compact, depth_fit, records, facing, recoil) = CAST.with(|cast| {
        let cast = cast.borrow();
        (
            cast.compact,
            cast.depth_fit,
            cast.records,
            cast.facing[slot],
            cast.recoil[slot],
        )
    });
    let clock_ms = stage_tick(game.clock_ms);
    let [x, z] = ground_of(slot, clock_ms, compact, depth_fit, records);
    let lift = breath(clock_ms, &SLOTS[slot]) + hop(clock_ms, game.logo_kick_ms, slot);
    StackVisual::new(Geometry::Sampled(model.stack)).at(Pose {
        position: [x + recoil[0], lift, z + recoil[1]],
        yaw: facing_yaw(facing),
        pitch: Fixed::ZERO,
        roll: Fixed::ZERO,
    })
}

/// The title stage renders at a coarser internal frame than the arena: twenty
/// cast members repainting every frame must stay inside the frame budget, and
/// the pixel-art look tolerates the softer cell grid.
fn title_resolution() -> mirui_sprite_stack::Resolution {
    mirui_sprite_stack::Resolution::Integer {
        limit: [
            core::num::NonZeroU16::new(480).unwrap(),
            core::num::NonZeroU16::new(270).unwrap(),
        ],
        minimum: [240, 135],
        scale: core::num::NonZeroU16::new(2).unwrap(),
    }
}

/// World → widget projection for the title frame, mirroring the placement the
/// `StackViewport` uses with [`title_resolution`] so shadows sit under feet.
fn project_title(cam: Camera, rect: Rect, world: [Fixed; 3]) -> Option<Point> {
    let pixels = [
        rect.w.to_int().clamp(0, u16::MAX as i32) as u16,
        rect.h.to_int().clamp(0, u16::MAX as i32) as u16,
    ];
    let frame = title_resolution().fit(pixels);
    let px = frame.pixels();
    if px.contains(&0) {
        return None;
    }
    let (origin, sx, sy) = match frame.integer_scale() {
        Some(scale) => {
            let s = Fixed::from(scale.get());
            let w = Fixed::from(px[0]) * s;
            let h = Fixed::from(px[1]) * s;
            (
                Point::new(
                    rect.x + ((rect.w - w) / 2).round(),
                    rect.y + ((rect.h - h) / 2).round(),
                ),
                s,
                s,
            )
        }
        None => (
            Point::new(rect.x, rect.y),
            rect.w / Fixed::from(px[0].max(1)),
            rect.h / Fixed::from(px[1].max(1)),
        ),
    };
    let projection = mirui_sprite_stack::raster::Projection {
        perspective: mirui::types::Fixed64::ZERO,
        slope: Fixed::ZERO,
        scale: cam.scale,
        center: [Fixed::from(px[0]) / 2, Fixed::from(px[1]) / 2],
    };
    let x = world[0] - cam.center[0];
    let y = world[1] - cam.center[1];
    let z = world[2] - cam.center[2];
    let (s, c) = (Fixed::sin_deg(cam.yaw), Fixed::cos_deg(cam.yaw));
    let (sp, cp) = (Fixed::sin_deg(cam.pitch), Fixed::cos_deg(cam.pitch));
    let forward = x * s + z * c;
    let right = x * c - z * s;
    let depth = forward * cp - y * sp;
    let up = y * cp + forward * sp;
    let [fx, fy, _, _] = projection.project_camera(right, up, depth)?;
    Some(Point::new(origin.x + fx * sx, origin.y + fy * sy))
}

/// Where a slot stands: its home in the current layout plus its patrol.
fn ground_of(
    slot: usize,
    clock_ms: u64,
    compact: bool,
    depth_fit: Fixed,
    records: bool,
) -> [Fixed; 2] {
    let spec = &SLOTS[slot];
    let home = if compact {
        spec.compact.unwrap_or(spec.wide)
    } else if records {
        RECORDS_HOMES[slot].unwrap_or(spec.wide)
    } else {
        spec.wide
    };
    let patrol = if spec.wander == 0 {
        Fixed::ZERO
    } else {
        let phase = (clock_ms + spec.phase_ms as u64 * 3) % WANDER_PERIOD_MS;
        Fixed::sin_deg(Fixed::from_ratio(
            phase as i32 * 360,
            WANDER_PERIOD_MS as i32,
        )) * Fixed::from_int(spec.wander)
    };
    [
        Fixed::from_int(home[0]) + patrol,
        Fixed::from_int(home[1]) * depth_fit,
    ]
}

fn breath(clock_ms: u64, spec: &Slot) -> Fixed {
    let phase = (clock_ms + spec.phase_ms as u64) % BREATH_PERIOD_MS;
    Fixed::sin_deg(Fixed::from_ratio(
        phase as i32 * 360,
        BREATH_PERIOD_MS as i32,
    )) * Fixed::from_ratio(3, 2)
}

/// The logo kick: one hop, then a small settle. Each slot lags the last.
fn hop(clock_ms: u64, kick_ms: u64, slot: usize) -> Fixed {
    if kick_ms == 0 {
        return Fixed::ZERO;
    }
    let since = clock_ms.saturating_sub(kick_ms + slot as u64 % 5 * HOP_STAGGER_MS);
    let (span, height) = if since < HOP_MS {
        (since, HOP_HEIGHT)
    } else if since < HOP_MS + SETTLE_MS {
        (since - HOP_MS, HOP_HEIGHT / 4)
    } else {
        return Fixed::ZERO;
    };
    let limit = if since < HOP_MS { HOP_MS } else { SETTLE_MS };
    let u = Fixed::from_ratio(span as i32, limit as i32);
    Fixed::from_int(height) * Fixed::from_int(4) * u * (Fixed::ONE - u)
}

/// The camera: one world width framed at any viewport size, a low tilt and a
/// slow sway around the cast.
fn camera_for(visible_width: Fixed, clock_ms: u64, compact: bool) -> Camera {
    let phase = (clock_ms % SWAY_PERIOD_MS) as i32 * 360;
    let sway = if compact { SWAY_COMPACT_DEG } else { SWAY_DEG };
    Camera {
        center: [Fixed::ZERO; 3],
        yaw: Fixed::sin_deg(Fixed::from_ratio(phase, SWAY_PERIOD_MS as i32))
            * Fixed::from_int(sway),
        pitch: Fixed::from_int(PITCH_DEG),
        scale: visible_width / Fixed::from_int(WORLD_WIDTH),
        focal_distance: None,
        range: Fixed::from_int(460),
    }
}

/// Frame geometry for a viewport, read back through the shared projection so
/// the stage never re-derives the resolution placement: the frame size in frame
/// pixels, and how many widget pixels one frame pixel covers.
fn frame_of(rect: Rect) -> (Fixed, Fixed, Fixed) {
    let pixels = [
        rect.w.to_int().clamp(0, u16::MAX as i32) as u16,
        rect.h.to_int().clamp(0, u16::MAX as i32) as u16,
    ];
    let frame = title_resolution().fit(pixels);
    let px = frame.pixels();
    let scale = match frame.integer_scale() {
        Some(s) => Fixed::from(s.get()),
        None => rect.w / Fixed::from(px[0].max(1)),
    };
    (Fixed::from(px[0]), Fixed::from(px[1]), scale)
}

/// The pointer's point on the ground plane, in world units.
fn pointer_ground(
    camera: Camera,
    rect: Rect,
    frame_scale: Fixed,
    pointer: [Fixed; 2],
) -> [Fixed; 2] {
    let px_per_unit = camera.scale * frame_scale;
    let right = (pointer[0] - rect.x - rect.w / 2) / px_per_unit;
    let forward =
        -(pointer[1] - rect.y - rect.h / 2) / (px_per_unit * Fixed::sin_deg(camera.pitch));
    let (sin, cos) = (Fixed::sin_deg(camera.yaw), Fixed::cos_deg(camera.yaw));
    [right * cos + forward * sin, -right * sin + forward * cos]
}

/// Where a skittish slot wants to stand: pushed directly away from a pointer
/// that has come within reach, eased toward it.
fn recoil_target(
    spec: &Slot,
    current: [Fixed; 2],
    ground: Option<[Fixed; 2]>,
    x: Fixed,
    z: Fixed,
    dt: i32,
) -> [Fixed; 2] {
    let mut goal = [Fixed::ZERO; 2];
    if spec.skittish
        && let Some(point) = ground
    {
        let (dx, dz) = (x - point[0], z - point[1]);
        let distance = (dx * dx + dz * dz).sqrt();
        let reach = Fixed::from_int(RECOIL_REACH);
        if distance < reach && distance > Fixed::ONE {
            let push = (reach - distance) / reach * Fixed::from_int(RECOIL_PUSH);
            goal = [dx / distance * push, dz / distance * push];
        }
    }
    let ease = Fixed::from_ratio(dt, 160);
    [
        current[0] + (goal[0] - current[0]) * ease,
        current[1] + (goal[1] - current[1]) * ease,
    ]
}

/// Without a pointer the cast faces the viewer, turned a little toward the
/// panel in the middle.
fn default_facing(slot: usize) -> Fixed {
    let inward = if SLOTS[slot].wide[0] < 0 { 1 } else { -1 };
    Fixed::atan2(Fixed::from_int(-4), Fixed::from_int(inward))
}

/// Fold an angle into (-pi, pi].
fn wrap_pi(mut angle: Fixed) -> Fixed {
    let turn = Fixed::PI * 2;
    while angle > Fixed::PI {
        angle -= turn;
    }
    while angle < -Fixed::PI {
        angle += turn;
    }
    angle
}

// --- Collection cards ------------------------------------------------------
//
// The codex and the achievements screen give every entry a model. Each card
// owns a one-member stage and a viewport no bigger than its model slot, so a
// card re-rasterises only its own model and the hovered one grows by moving
// its own camera. The stages are made once in [`install`]; the members are
// reconciled against the cards that are mounted, so a page turn swaps models
// and never rebuilds a stage.

/// Card slots a collection page can hold at once: the codex's widest page.
const CARD_SLOTS: usize = 24;
/// The collection screens repaint on this grid, so the models only move on it.
const CARD_TICK_MS: u64 = 50;
/// One turn of a model's idle spin, and the gap between neighbouring models
/// so a row does not turn in step.
const SPIN_MS: u64 = 6_400;
const SPIN_STAGGER_MS: u64 = 263;
/// How far from a card the pointer still tilts its model, in widget pixels,
/// and the most it tilts.
const TILT_REACH: i32 = 340;
const TILT_MAX_DEG: i32 = 26;
/// Easing time constants, in milliseconds.
const TILT_TAU_MS: i32 = 130;
const ZOOM_TAU_MS: i32 = 110;
/// A model's share of its slot at rest and while hovered, in percent.
const ZOOM_REST: i32 = 80;
const ZOOM_HOVER: i32 = 100;
/// How far a hovered model is mixed toward white, in percent.
const FLASH_HOVER: i32 = 12;
/// The halo a hovered card paints behind its model.
const GLOW_COLOR: Color = Color::rgba(255, 208, 112, 64);
/// How much of the full halo a rarity-coloured one shows at rest, in percent.
const RARITY_GLOW_REST: i32 = 62;
/// The camera looks a little down on a model so it reads as solid.
const CARD_PITCH_DEG: i32 = 14;
/// No card.
const NO_SLOT: u8 = u8::MAX;

/// Marks a collection card and the slot it fills.
/// Whether a card's screen is up. A card on a screen that is down keeps its
/// last rect, so the card system asks the screen instead of measuring it.
pub type CardLive = fn(&Game) -> bool;

#[component]
pub struct CardSlot {
    pub slot: u8,
    pub live: CardLive,
}

/// Marks a card's stage member, and the screen that put it there.
#[component]
struct CardMember {
    slot: u8,
    /// Address of the resolver the member was spawned for. Screens share slot
    /// numbers, so a member another screen left on a slot does not count as
    /// this screen's model.
    owner: usize,
}

/// What one card slot shows, read from the model every tick so a rerolled
/// offer, a new choice or a changed pick swaps the model without recomposing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotEntryData {
    pub kind: EntryKind,
    /// Rarity tier `1..=4` for the halo behind the model; `0` for none.
    pub tier: u8,
    /// Whether the entry draws in its own colours; `false` is the grey
    /// silhouette a locked hero or a sold offer gets.
    pub met: bool,
    /// Whether this is the screen's current pick: the halo and the zoom stay
    /// on while it is.
    pub picked: bool,
}

/// How a screen names the entry in one of its card slots. `None` is a slot
/// with nothing to show this tick, such as a stat upgrade.
pub type SlotEntry = fn(&Game, u8) -> Option<SlotEntryData>;

/// Marks a card that names its own entry rather than the open codex page. The
/// resolver travels beside [`CardSlot`] so the codex's own cards, which name
/// their entry by page position, keep their shape.
#[component]
pub struct CardEntry {
    pub slot: u8,
    pub resolve: SlotEntry,
}

/// A card's model slot: the halo under the viewport its entry's model turns
/// in. The viewport never takes input, so the card's own tap still pins.
#[compose]
pub fn card_model(game: model!(Game), slot: u8, size: i32, left: i32, top: i32) -> Entity {
    ui! {
        card_model_entry (game.clone(), slot, None, size, left, top)
    }
}

/// The same slot for a card that names its own entry. `resolve` is `None` for
/// the codex, which names its entry by page position.
#[compose]
pub fn card_model_entry(
    game: model!(Game),
    slot: u8,
    resolve: Option<SlotEntry>,
    size: i32,
    left: i32,
    top: i32,
) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            left: Dimension::px(left),
            top: Dimension::px(top),
            width: Dimension::px(size),
            height: Dimension::px(size)
        ) [
            CardGlow { slot, game: game.clone(), resolve },
        ] {
            StackViewport (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                stage: ${ card_stage(slot) },
                camera: ${ card_camera_entry(&game, slot, resolve, size) },
                resolution: mirui_sprite_stack::Resolution::Native
            ) [IgnoreHitTest]
        }
    }
}

/// The desktop half of a card whose layout switches by width. A `@width`
/// binding cannot capture a parameter, so each size is its own slot.
#[compose]
pub fn card_model_wide(
    game: model!(Game),
    slot: u8,
    resolve: Option<SlotEntry>,
    size: i32,
    left: i32,
    top: i32,
) -> Entity {
    ui! {
        View (
            visible: @width { !is_compact(width) },
            position: Position::Absolute,
            left: Dimension::px(left),
            top: Dimension::px(top),
            width: Dimension::px(size),
            height: Dimension::px(size)
        ) [
            CardGlow { slot, game: game.clone(), resolve },
        ] {
            StackViewport (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                stage: ${ card_stage(slot) },
                camera: ${ card_camera_entry(&game, slot, resolve, size) },
                resolution: mirui_sprite_stack::Resolution::Native
            ) [IgnoreHitTest]
        }
    }
}

/// The compact half of a card whose layout switches by width.
#[compose]
pub fn card_model_compact(
    game: model!(Game),
    slot: u8,
    resolve: Option<SlotEntry>,
    size: i32,
    left: i32,
    top: i32,
) -> Entity {
    ui! {
        View (
            visible: @width { is_compact(width) },
            position: Position::Absolute,
            left: Dimension::px(left),
            top: Dimension::px(top),
            width: Dimension::px(size),
            height: Dimension::px(size)
        ) [
            CardGlow { slot, game: game.clone(), resolve },
        ] {
            StackViewport (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                stage: ${ card_stage(slot) },
                camera: ${ card_camera_entry(&game, slot, resolve, size) },
                resolution: mirui_sprite_stack::Resolution::Native
            ) [IgnoreHitTest]
        }
    }
}

/// The halo behind a card's model, painted under its viewport.
#[component]
pub struct CardGlow {
    pub slot: u8,
    pub game: model!(Game),
    /// How the card names its entry; `None` is the codex's page slot.
    pub resolve: Option<SlotEntry>,
}

/// The eased state every card model reads.
struct Cards {
    /// The card under the pointer, and the one a tap pinned.
    hover: u8,
    pinned: u8,
    /// Whether the mounted cards are the compact layout's.
    compact: bool,
    /// Eased tilt per slot, in degrees: `[pitch, roll]`.
    tilt: [[Fixed; 2]; CARD_SLOTS],
    /// Eased zoom per slot, as a share of the slot.
    zoom: [Fixed; CARD_SLOTS],
    /// Eased hover per slot, 0..=1.
    glow: [Fixed; CARD_SLOTS],
    /// Slots that were mounted last tick, to notice a page turn.
    mounted: u32,
    /// The screen that owns the model on each slot this tick.
    member_resolvers: [Option<SlotEntry>; CARD_SLOTS],
    last_ms: u64,
}

impl Cards {
    const fn new() -> Self {
        Self {
            hover: NO_SLOT,
            pinned: NO_SLOT,
            compact: false,
            tilt: [[Fixed::ZERO; 2]; CARD_SLOTS],
            zoom: [Fixed::from_ratio(ZOOM_REST, 100); CARD_SLOTS],
            glow: [Fixed::ZERO; CARD_SLOTS],
            mounted: 0,
            member_resolvers: [None; CARD_SLOTS],
            last_ms: 0,
        }
    }
}

thread_local! {
    static CARDS: RefCell<Cards> = const { RefCell::new(Cards::new()) };
    static CARD_STAGES: RefCell<Vec<Option<StackStageHandle>>> = const { RefCell::new(Vec::new()) };
}

/// Snap a clock reading to the collection screens' repaint grid.
fn card_tick(clock_ms: u64) -> u64 {
    clock_ms / CARD_TICK_MS * CARD_TICK_MS
}

/// The stage a card slot draws its model in.
pub fn card_stage(slot: u8) -> StackStageHandle {
    CARD_STAGES
        .with(|stages| stages.borrow().get(usize::from(slot)).cloned().flatten())
        .unwrap_or_else(fallback_stage)
}

thread_local! {
    static FALLBACK: RefCell<Option<StackStageHandle>> = const { RefCell::new(None) };
}

/// A stage for a slot that was never installed, so a card still composes.
fn fallback_stage() -> StackStageHandle {
    FALLBACK.with(|slot| {
        slot.borrow().clone().unwrap_or_else(|| {
            // The title stage stands in: it is installed with the app and holds
            // members nobody draws while a collection screen is open.
            STAGE.with(|stage| stage.borrow().clone().expect("stage installed"))
        })
    })
}

/// A card slot's camera: framed on the model so it fills its `size`-pixel
/// slot at full zoom, and zoomed by the eased hover. Framing on the model's
/// largest side keeps a tall spear and a squat coin both inside the card.
pub fn card_camera(game: &GameHandle, slot: u8, size: i32) -> Camera {
    card_camera_entry(game, slot, None, size)
}

/// The same camera for a card that names its own entry.
pub fn card_camera_entry(
    game: &GameHandle,
    slot: u8,
    resolve: Option<SlotEntry>,
    size: i32,
) -> Camera {
    let _ = game.revision();
    let index = usize::from(slot);
    let kind = slot_kind(game, index, resolve).unwrap_or(EntryKind::Trophy(0));
    let model = entry_prop(kind).model;
    let layers = i32::from(model.layers);
    // Frame on the model's largest side, not its height alone: a ring or a
    // coin is two voxels tall and would otherwise fill a third of its card.
    let [width, depth, height] = model.stack.extent();
    let extent = i32::from(width.max(depth).max(height));
    CARDS.with(|cards| {
        let cards = cards.borrow();
        let zoom = cards.zoom.get(index).copied().unwrap_or(Fixed::ONE);
        Camera {
            center: [Fixed::ZERO, Fixed::from_int(layers / 2), Fixed::ZERO],
            yaw: Fixed::ZERO,
            pitch: Fixed::from_int(CARD_PITCH_DEG),
            scale: Fixed::from_int(size.max(1)) / Fixed::from_int(extent + 4) * zoom,
            focal_distance: None,
            range: Fixed::from_int(64),
        }
    })
}

/// The card a description belongs to: the pinned one, else the hovered one.
pub fn card_focus() -> Option<u8> {
    CARDS.with(|cards| {
        let cards = cards.borrow();
        let slot = if cards.pinned != NO_SLOT {
            cards.pinned
        } else {
            cards.hover
        };
        (slot != NO_SLOT).then_some(slot)
    })
}

/// Whether the mounted cards are the compact layout's.
pub fn cards_compact() -> bool {
    CARDS.with(|cards| cards.borrow().compact)
}

/// Pin a card's description, or let go of it when it is already pinned.
pub fn pin_card(slot: u8) {
    CARDS.with(|cards| {
        let mut cards = cards.borrow_mut();
        cards.pinned = if cards.pinned == slot { NO_SLOT } else { slot };
    });
}

/// Keeps one model on every mounted card: eases the tilt, zoom and glow,
/// and spawns or despawns members to match the cards. Nothing is allocated
/// once the page has settled.
#[system(order = Normal)]
fn reconcile_cards(
    game: model!(Game),
    cursor: res!(PointerCursor),
    cards: query!(Entity, CardSlot, ComputedRect),
    fixed: query!(Entity, CardEntry, CardSlot),
    members: query!(Entity, CardMember, StackVisual),
    commands: commands!(),
) {
    // A card that names its own entry resolves it every tick; the codex's
    // page-positioned cards name theirs by page position instead. Only a card
    // on a screen that is up may claim a slot: two screens share slot numbers,
    // and the codex's last card would otherwise borrow the boss portrait's.
    let mut resolvers: [Option<SlotEntry>; CARD_SLOTS] = [None; CARD_SLOTS];
    for (_, entry, card) in fixed {
        let slot = usize::from(entry.slot);
        if slot < CARD_SLOTS && game.read(|state| (card.live)(state)) {
            resolvers[slot] = Some(entry.resolve);
        }
    }
    // The app's own cursor, in widget pixels: the same space the card rects
    // are measured in. The game's mirrored pointer only moves on a real
    // device, so a headless run would never tilt a model.
    let (present, pointer) = (cursor.present, [cursor.x, cursor.y]);
    let clock_ms = card_tick(game.read(|state| state.clock_ms));

    // Where each mounted card sits, and which one the pointer is over.
    let mut mounted = 0u32;
    let mut hover = NO_SLOT;
    let mut compact = false;
    let mut centres = [(Fixed::ZERO, Fixed::ZERO); CARD_SLOTS];
    let mut entries: [Option<SlotEntryData>; CARD_SLOTS] = [None; CARD_SLOTS];
    for (_, card, computed) in cards {
        let slot = usize::from(card.slot);
        if slot >= CARD_SLOTS || !game.read(|state| (card.live)(state)) {
            continue;
        }
        // A card that is up but not laid out yet has no rect to frame.
        let rect = computed.0;
        if rect.w <= Fixed::ZERO || rect.h <= Fixed::ZERO {
            continue;
        }
        let Some(data) = slot_data(game, slot, resolvers[slot]) else {
            continue;
        };
        entries[slot] = Some(data);
        mounted |= 1 << slot;
        compact = is_compact(rect.w);
        centres[slot] = (rect.x + rect.w / 2, rect.y + rect.h / 2);
        if present
            && pointer[0] >= rect.x
            && pointer[0] <= rect.x + rect.w
            && pointer[1] >= rect.y
            && pointer[1] <= rect.y + rect.h
        {
            hover = card.slot;
        }
    }

    CARDS.with(|cards| {
        let mut cards = cards.borrow_mut();
        let dt = clock_ms.saturating_sub(cards.last_ms).min(200) as i32;
        cards.last_ms = clock_ms;
        // A page turn or a closed screen drops the pin: it named another entry.
        if mounted != cards.mounted {
            cards.pinned = NO_SLOT;
        }
        cards.mounted = mounted;
        cards.hover = hover;
        cards.compact = compact;
        let tilt_ease = Fixed::from_ratio(dt, TILT_TAU_MS);
        let zoom_ease = Fixed::from_ratio(dt, ZOOM_TAU_MS);
        let reach = Fixed::from_int(TILT_REACH);
        let top = Fixed::from_int(TILT_MAX_DEG);
        for slot in 0..CARD_SLOTS {
            let live = mounted & (1 << slot) != 0;
            let focused = live
                && (hover == slot as u8
                    || cards.pinned == slot as u8
                    || entries[slot].is_some_and(|data| data.picked));
            // Lean toward the pointer, less the further away it is.
            let mut goal = [Fixed::ZERO; 2];
            if live && present {
                let (dx, dy) = (pointer[0] - centres[slot].0, pointer[1] - centres[slot].1);
                let distance = (dx * dx + dy * dy).sqrt();
                if distance < reach && distance > Fixed::ONE {
                    let fall = top * (Fixed::ONE - distance / reach);
                    goal = [dy / distance * fall, -dx / distance * fall];
                }
            }
            for axis in 0..2 {
                let current = cards.tilt[slot][axis];
                cards.tilt[slot][axis] = current + (goal[axis] - current) * tilt_ease;
            }
            let zoom_goal = Fixed::from_ratio(if focused { ZOOM_HOVER } else { ZOOM_REST }, 100);
            let zoom = cards.zoom[slot];
            cards.zoom[slot] = zoom + (zoom_goal - zoom) * zoom_ease;
            let glow_goal = if focused { Fixed::ONE } else { Fixed::ZERO };
            let eased = cards.glow[slot];
            cards.glow[slot] = eased + (glow_goal - eased) * zoom_ease;
        }
    });

    let mut present_mask = 0u32;
    let mut owners: [Option<SlotEntry>; CARD_SLOTS] = [None; CARD_SLOTS];
    for (entity, member, _) in members {
        let slot = usize::from(member.slot);
        if slot < CARD_SLOTS
            && mounted & (1 << slot) != 0
            && member.owner == resolver_id(resolvers[slot])
        {
            present_mask |= 1 << slot;
            owners[slot] = resolvers[slot];
        } else {
            commands.despawn(entity);
        }
    }
    for (slot, resolve) in resolvers.iter().enumerate() {
        if mounted & (1 << slot) != 0 && present_mask & (1 << slot) == 0 {
            let stage = card_stage(slot as u8);
            let resolve = *resolve;
            owners[slot] = resolve;
            commands.stage(&stage).spawn(
                CardMember {
                    slot: slot as u8,
                    owner: resolver_id(resolve),
                },
                StackVisual::from_model(game, move |handle| {
                    handle.revision();
                    card_visual(handle, slot, resolve)
                }),
            );
        }
    }
    CARDS.with(|cards| cards.borrow_mut().member_resolvers = owners);
}

/// Which screen a resolver belongs to: its address, zero for the codex's
/// page-positioned cards.
fn resolver_id(resolve: Option<SlotEntry>) -> usize {
    resolve.map_or(0, |resolve| resolve as usize)
}

/// The screen whose resolver owns the model mounted on a slot this tick, or
/// `None` when the slot mounts nothing. Two screens that share a slot number
/// answer with different resolvers.
pub fn mounted_card_resolver(slot: u8) -> Option<SlotEntry> {
    CARDS.with(|cards| {
        cards
            .borrow()
            .member_resolvers
            .get(usize::from(slot))
            .copied()
            .flatten()
    })
}

/// How many card slots mount a model this tick.
pub fn mounted_cards() -> u32 {
    CARDS.with(|cards| cards.borrow().mounted.count_ones())
}

/// One card's model: spinning on its own, leaning toward the pointer and
/// brightening while it is hovered.
fn card_visual(game: &GameHandle, slot: usize, resolve: Option<SlotEntry>) -> SampledVisual {
    let data = slot_data(game, slot, resolve).unwrap_or(SlotEntryData {
        kind: EntryKind::Trophy(0),
        tier: 0,
        met: true,
        picked: false,
    });
    let prop = if data.met {
        entry_prop(data.kind)
    } else {
        unknown_prop(data.kind)
    };
    let (tilt, glow) = CARDS.with(|cards| {
        let cards = cards.borrow();
        (cards.tilt[slot], cards.glow[slot])
    });
    let clock_ms = card_tick(game.read(|state| state.clock_ms));
    let phase = (clock_ms + slot as u64 * SPIN_STAGGER_MS) % SPIN_MS;
    let yaw = Fixed::from_ratio(phase as i32 * 360, SPIN_MS as i32);
    visual(
        prop,
        Pose {
            position: [Fixed::ZERO; 3],
            yaw,
            pitch: tilt[0],
            roll: tilt[1],
        },
        Fixed::ONE,
        glow * Fixed::from_ratio(FLASH_HOVER, 100),
    )
}

/// What a slot shows this tick: the screen's own entry, or the codex page's.
fn slot_data(game: &GameHandle, slot: usize, resolve: Option<SlotEntry>) -> Option<SlotEntryData> {
    match resolve {
        Some(resolve) => game.read(|state| resolve(state, slot as u8)),
        None => {
            let (kind, met) = slot_entry(game, slot);
            Some(SlotEntryData {
                kind,
                tier: 0,
                met,
                picked: false,
            })
        }
    }
}

/// The entry a slot's camera frames, when it has one.
fn slot_kind(game: &GameHandle, slot: usize, resolve: Option<SlotEntry>) -> Option<EntryKind> {
    slot_data(game, slot, resolve).map(|data| data.kind)
}

/// What a card slot shows: the entry's model kind, and whether it has been met.
fn slot_entry(game: &GameHandle, slot: usize) -> (EntryKind, bool) {
    let state = meta_ui().get();
    let compact = CARDS.with(|cards| cards.borrow().compact);
    if state.achievements {
        achievements::slot_entry(game, slot, compact)
    } else {
        codex::slot_entry(game, slot, compact)
    }
}

/// The halo behind a card's model: always on in the entry's rarity colour,
/// brighter while the card is hovered, pinned or the screen's pick.
#[view(component = CardGlow, invalidation = Visual)]
pub fn paint_card_glow(
    card: component!(),
    game: model!(component.game, watch(revision)),
    paint: paint!(),
) {
    let _ = game.clock_ms;
    let slot = usize::from(card.slot);
    let glow = CARDS.with(|cards| {
        cards
            .borrow()
            .glow
            .get(slot)
            .copied()
            .unwrap_or(Fixed::ZERO)
    });
    let data = card.resolve.and_then(|resolve| resolve(game, card.slot));
    let (tier, picked) = data.map_or((0, false), |data| (data.tier, data.picked));
    let base = if picked {
        Fixed::ONE
    } else if tier > 0 {
        Fixed::from_ratio(RARITY_GLOW_REST, 100)
    } else {
        Fixed::ZERO
    };
    let level = base + (Fixed::ONE - base) * glow;
    if level < Fixed::from_ratio(2, 100) {
        return;
    }
    let color = if tier > 0 {
        crate::theme::RARITY_GLOW[usize::from(tier.min(4)) - 1]
    } else {
        GLOW_COLOR
    };
    let rect = paint.rect();
    let mut painter = ArenaPainter::new(paint);
    let radius = rect.w.min(rect.h) / 2 * level;
    painter.ellipse(
        Point::new(rect.x + rect.w / 2, rect.y + rect.h / 2),
        radius,
        radius,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(width: i32, height: i32) -> Rect {
        Rect::new(
            Fixed::ZERO,
            Fixed::ZERO,
            Fixed::from_int(width),
            Fixed::from_int(height),
        )
    }

    /// The camera for a viewport, framed the way the stage frames it.
    fn framed(rect: Rect, clock_ms: u64) -> Camera {
        let (width, _height, scale) = frame_of(rect);
        camera_for(width.min(rect.w / scale), clock_ms, is_compact(rect.w))
    }

    /// Every slot that belongs on a viewport stands inside it, at rest and at
    /// both ends of the camera sway.
    #[test]
    fn the_cast_stands_inside_the_viewport() {
        for (width, height) in [(1280, 720), (400, 225)] {
            let rect = view(width, height);
            let compact = is_compact(rect.w);
            for clock_ms in [0, SWAY_PERIOD_MS / 4, SWAY_PERIOD_MS * 3 / 4] {
                let camera = framed(rect, clock_ms);
                for records in [false, true] {
                    for (slot, spec) in SLOTS.iter().enumerate() {
                        if compact && spec.compact.is_none() {
                            continue;
                        }
                        if records && RECORDS_HOMES[slot].is_none() {
                            continue;
                        }
                        let [x, z] = ground_of(slot, clock_ms, compact, Fixed::ONE, records);
                        let feet = project_title(camera, rect, [x, Fixed::ZERO, z])
                            .expect("feet on screen");
                        let head = project_title(camera, rect, [x, Fixed::from_int(30), z])
                            .expect("head on screen");
                        assert!(
                            feet.x >= rect.x
                                && feet.x <= rect.x + rect.w
                                && head.y >= rect.y
                                && feet.y <= rect.y + rect.h,
                            "slot {slot} leaves the {width}x{height} view at {clock_ms}ms: {feet:?} {head:?}"
                        );
                    }
                }
            }
        }
    }

    /// A pointer over the surface unprojects to the ground point that projects
    /// back onto it. The fixed-point sine and cosine pair is only unit length to
    /// a fraction of a percent, so a swayed camera drifts a pixel or two.
    #[test]
    fn the_pointer_round_trips_through_the_ground() {
        let rect = view(1280, 720);
        let (_, _, scale) = frame_of(rect);
        for (clock_ms, drift) in [(0, Fixed::ONE), (SWAY_PERIOD_MS / 4, Fixed::from_int(3))] {
            let camera = framed(rect, clock_ms);
            for pointer in [
                [Fixed::from_int(120), Fixed::from_int(600)],
                [Fixed::from_int(1100), Fixed::from_int(90)],
            ] {
                let ground = pointer_ground(camera, rect, scale, pointer);
                let back = project_title(camera, rect, [ground[0], Fixed::ZERO, ground[1]])
                    .expect("on screen");
                assert!(
                    (back.x - pointer[0]).abs() < drift && (back.y - pointer[1]).abs() < drift,
                    "{pointer:?} came back as {back:?} at {clock_ms}ms"
                );
            }
        }
    }

    /// The cast turns toward a pointer on the far side of the screen.
    #[test]
    fn the_cast_turns_toward_the_pointer() {
        let rect = view(1280, 720);
        let mut cast = Cast::new();
        let pointer = [Fixed::from_int(60), Fixed::from_int(360)];
        for step in 0..240u64 {
            cast.step(step * 16, rect, pointer, true, true, false);
        }
        // The right-hand crowd faces away from a pointer on the left edge.
        assert!(
            cast.facing[5].abs() > Fixed::from_int(2),
            "facing {} did not turn toward the pointer",
            cast.facing[5]
        );
    }

    /// The logo kick lifts the cast once and lets it settle, and later slots
    /// lag the first.
    #[test]
    fn the_logo_kick_hops_and_settles() {
        let kick = 900;
        assert_eq!(hop(kick + HOP_MS / 2, 0, 0), Fixed::ZERO);
        assert!(hop(kick + HOP_MS / 2, kick, 0) > Fixed::from_int(HOP_HEIGHT - 1));
        assert!(hop(kick + HOP_MS / 2, kick, 0) > hop(kick + HOP_MS / 2, kick, 4));
        assert_eq!(hop(kick + HOP_MS, kick, 0), Fixed::ZERO);
        assert_eq!(hop(kick + HOP_MS + SETTLE_MS, kick, 0), Fixed::ZERO);
    }
}
