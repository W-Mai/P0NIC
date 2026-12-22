//! Title-screen interactive 3D voxel showcase stage + collection card stages.
//!
//! On the redesigned asymmetric Title screen, the entire 3D cast lives cleanly
//! inside the open right-hand 62% showcase zone — zero overlap with the left
//! vertical menu or the top-right profile/language strip:
//! - Slot 0: the player's currently/last-selected Hero (1.38× scale) elevated
//!   on a mode-lit pixel turntable pedestal, spin-draggable 360°.
//! - Slot 1: a mode-aware looming Boss in the background (`Legacy Monolith` in
//!   Tower of Crunch, `Tyrant` in Classic 20-Wave).
//! - Slots 2..7: the 6 iconic meme companions arranged in a spacious horseshoe.
//! - Slot 8: the selected starting Weapon floating beside the Hero pedestal.
//!
//! Clicking any cast member triggers an individual hop, UI chime, and a pixel
//! speech bubble projected cleanly above their head.

use core::cell::RefCell;

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::input::event::PointerCursor;
use mirui::prelude::*;
use mirui::render::command::DrawCommand;
use mirui::ui::{ComputedRect, IgnoreHitTest};
use mirui_sprite_stack::{
    Camera, Pose, SampledVisual, StackStage, StackStageCommands, StackStageHandle, StackViewport,
    StackVisual,
};

use crate::audio;
use crate::data::EnemyId;
use crate::i18n;
use crate::model::{Game, GameHandle, Screen};
use crate::sim::{BossRole, RunMode};
use crate::ui::achievements;
use crate::ui::codex::{self, meta_ui};
use crate::ui::settings::settings_ui;
use crate::ui::widgets::is_compact;
use crate::view::arena::paint::ArenaPainter;
use crate::view::arena::stage::facing_yaw;
use crate::view::models::{self, EntryKind, entry_prop, unknown_prop, visual};

/// Stage members the title cast may hold at once.
const STAGE_CAPACITY: usize = 16;
/// Curated slots in [`SLOTS`]: Hero, Boss, 6 Meme companions, floating Weapon.
const SLOT_COUNT: usize = 9;
const SLOT_HERO: usize = 0;
const SLOT_BOSS: usize = 1;
const SLOT_WEAPON: usize = 8;

/// World width the camera frames on desktop/landscape vs tall portrait phones.
const WORLD_WIDTH: i32 = 348;
const WORLD_WIDTH_PORTRAIT: i32 = 204;
/// Depth the layout is authored against, in world units either side of the camera.
const LAYOUT_DEPTH: i32 = 176;
/// Low heroic tilt so the cast reads as standing on a 3D studio floor.
const PITCH_DEG: i32 = 30;
/// Gentle ambient camera sway.
const SWAY_DEG: i32 = 5;
const SWAY_COMPACT_DEG: i32 = 3;
const SWAY_PERIOD_MS: u64 = 11_000;
/// Coarse tick grid for the title stage (saves CPU while staying smooth).
const STAGE_TICK_MS: u64 = 33;

#[inline]
fn stage_tick(clock_ms: u64) -> u64 {
    clock_ms / STAGE_TICK_MS * STAGE_TICK_MS
}

const BREATH_PERIOD_MS: u64 = 2_600;
const WANDER_PERIOD_MS: u64 = 7_600;
const HOP_MS: u64 = 400;
const SETTLE_MS: u64 = 240;
const HOP_HEIGHT: i32 = 14;
const HOP_STAGGER_MS: u64 = 20;
const RECOIL_REACH: i32 = 64;
const RECOIL_PUSH: i32 = 12;
const TURN_TAU_MS: i32 = 140;
const TURN_RATE: i32 = 6;
const SHADOW_SOFT: Color = Color::rgba(4, 3, 12, 82);
const CLICK_BUBBLE_MS: u64 = 4_200;

/// Reactive speech-bubble state projected from the live 3D stage to the Title UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct StageBubble {
    pub visible: bool,
    pub slot: u8,
    pub x: i32,
    pub y: i32,
    pub tower_mode: bool,
}

thread_local! {
    static STAGE_BUBBLE: Signal<StageBubble> = Signal::new(StageBubble::default());
}

/// Shared reactive handle for the Title stage speech bubble.
pub fn stage_bubble() -> Signal<StageBubble> {
    STAGE_BUBBLE.with(|s| s.clone())
}

/// Witty bilingual banter line spoken by one stage cast slot.
pub fn slot_banter(slot: u8, tower_mode: bool) -> Phrase {
    match slot {
        0 => i18n::BANTER_HERO,
        1 => {
            if tower_mode {
                i18n::BANTER_BOSS_TOWER
            } else {
                i18n::BANTER_BOSS_CLASSIC
            }
        }
        2 => i18n::BANTER_HAKIMI,
        3 => i18n::BANTER_MAO_DIE,
        4 => i18n::BANTER_CAPYBARA,
        5 => i18n::BANTER_MILK_FROG,
        6 => i18n::BANTER_MALOU,
        7 => i18n::BANTER_MAMBO,
        _ => i18n::BANTER_HERO,
    }
}

/// What kind of showcase actor occupies a slot.
#[derive(Clone, Copy)]
enum SlotRole {
    SelectedHero,
    ModeBoss,
    Companion(EnemyId),
    SelectedWeapon,
}

struct Slot {
    role: SlotRole,
    /// Ground position in the wide right-side showcase (x right, z away from camera).
    wide: [i32; 2],
    /// Ground position on compact landscape viewports (`None` hides the slot there).
    compact: Option<[i32; 2]>,
    /// Ground position on tall portrait mobile viewports (`None` hides the slot there).
    portrait: Option<[i32; 2]>,
    phase_ms: i32,
    wander: i32,
    skittish: bool,
    zoom_pct: i32,
    base_lift: i32,
}

/// Curated 9-slot showcase layout centred strictly inside the right 62% safe zone
/// on desktop, and centred inside the tall upper-middle showcase stage on portrait phones.
const SLOTS: [Slot; SLOT_COUNT] = [
    // 0: Center-stage Hero on the glowing spotlight pedestal.
    Slot {
        role: SlotRole::SelectedHero,
        wide: [0, -14],
        compact: Some([0, -10]),
        portrait: Some([0, -10]),
        phase_ms: 0,
        wander: 0,
        skittish: false,
        zoom_pct: 136,
        base_lift: 6,
    },
    // 1: Looming mode-aware Boss in the back center (clear below top bar).
    Slot {
        role: SlotRole::ModeBoss,
        wide: [6, 86],
        compact: None,
        portrait: Some([0, 108]),
        phase_ms: 820,
        wander: 6,
        skittish: false,
        zoom_pct: 96,
        base_lift: 0,
    },
    // 2: Hakimi (front-left flank).
    Slot {
        role: SlotRole::Companion(EnemyId::Hakimi),
        wide: [-74, -44],
        compact: None,
        portrait: Some([-62, -24]),
        phase_ms: 210,
        wander: 8,
        skittish: true,
        zoom_pct: 96,
        base_lift: 0,
    },
    // 3: MaoDie (front-right flank).
    Slot {
        role: SlotRole::Companion(EnemyId::MaoDie),
        wide: [74, -38],
        compact: None,
        portrait: None,
        phase_ms: 640,
        wander: 7,
        skittish: false,
        zoom_pct: 96,
        base_lift: 0,
    },
    // 4: Capybara (mid-right).
    Slot {
        role: SlotRole::Companion(EnemyId::Capybara),
        wide: [76, 26],
        compact: Some([36, 30]),
        portrait: Some([62, -16]),
        phase_ms: 1_480,
        wander: 4,
        skittish: false,
        zoom_pct: 96,
        base_lift: 0,
    },
    // 5: MilkFrog (mid-left).
    Slot {
        role: SlotRole::Companion(EnemyId::MilkFrog),
        wide: [-74, 24],
        compact: None,
        portrait: Some([-44, -74]),
        phase_ms: 1_050,
        wander: 9,
        skittish: true,
        zoom_pct: 94,
        base_lift: 0,
    },
    // 6: Malou (foreground left).
    Slot {
        role: SlotRole::Companion(EnemyId::Malou),
        wide: [-44, -76],
        compact: None,
        portrait: None,
        phase_ms: 1_890,
        wander: 10,
        skittish: true,
        zoom_pct: 92,
        base_lift: 0,
    },
    // 7: Mambo (foreground right).
    Slot {
        role: SlotRole::Companion(EnemyId::Mambo),
        wide: [46, -74],
        compact: None,
        portrait: Some([46, -70]),
        phase_ms: 2_320,
        wander: 9,
        skittish: false,
        zoom_pct: 92,
        base_lift: 0,
    },
    // 8: Floating selected starting Weapon hovering beside the Hero pedestal.
    Slot {
        role: SlotRole::SelectedWeapon,
        wide: [24, -20],
        compact: Some([22, -16]),
        portrait: Some([26, -18]),
        phase_ms: 520,
        wander: 0,
        skittish: false,
        zoom_pct: 112,
        base_lift: 14,
    },
];

struct Cast {
    camera: Camera,
    frame_scale: Fixed,
    depth_fit: Fixed,
    compact: bool,
    portrait: bool,
    live: [bool; SLOT_COUNT],
    facing: [Fixed; SLOT_COUNT],
    recoil: [[Fixed; 2]; SLOT_COUNT],
    slot_hop_ms: [u64; SLOT_COUNT],
    last_ms: u64,
    // Interactive stage pointer state (click banter + hero 360° drag spin).
    prev_down: bool,
    dragging_hero: bool,
    drag_start: [Fixed; 2],
    drag_last_x: Fixed,
    drag_moved: bool,
    pinned_bubble_slot: Option<u8>,
    pinned_bubble_ms: u64,
}

impl Cast {
    const fn new() -> Self {
        Self {
            camera: Camera {
                center: [Fixed::ZERO; 3],
                yaw_deg: Fixed::ZERO,
                pitch_deg: Fixed::from_int(PITCH_DEG),
                roll_deg: Fixed::ZERO,
                scale: Fixed::ONE,
                focal_distance: None,
                range: Fixed::from_int(460),
            },
            frame_scale: Fixed::ONE,
            depth_fit: Fixed::ONE,
            compact: false,
            portrait: false,
            live: [false; SLOT_COUNT],
            facing: [Fixed::ZERO; SLOT_COUNT],
            recoil: [[Fixed::ZERO; 2]; SLOT_COUNT],
            slot_hop_ms: [0; SLOT_COUNT],
            last_ms: 0,
            prev_down: false,
            dragging_hero: false,
            drag_start: [Fixed::ZERO; 2],
            drag_last_x: Fixed::ZERO,
            drag_moved: false,
            pinned_bubble_slot: None,
            pinned_bubble_ms: 0,
        }
    }

    fn step(
        &mut self,
        clock_ms: u64,
        rect: Rect,
        pointer: [Fixed; 2],
        present: bool,
        on_title: bool,
    ) -> [bool; SLOT_COUNT] {
        let clock_ms = stage_tick(clock_ms);
        let dt = clock_ms.saturating_sub(self.last_ms).min(64) as i32;
        self.last_ms = clock_ms;
        let (width, height, frame_scale) = frame_of(rect);
        self.frame_scale = frame_scale;
        self.compact = is_compact(rect.w);
        self.portrait =
            rect.w < Fixed::from_int(560) && rect.h >= Fixed::from_int(480) && rect.h > rect.w;
        let visible = (
            width.min(rect.w / frame_scale),
            height.min(rect.h / frame_scale),
        );
        self.camera = camera_for(visible.0, clock_ms, self.compact, self.portrait);
        self.depth_fit = (visible.1
            / (self.camera.scale * 2 * Fixed::sin_deg(self.camera.pitch_deg))
            / Fixed::from_int(LAYOUT_DEPTH))
        .min(Fixed::ONE);
        let ground = present.then(|| pointer_ground(self.camera, rect, frame_scale, pointer));
        let mut desired = [false; SLOT_COUNT];
        for slot in 0..SLOT_COUNT {
            let spec = &SLOTS[slot];
            let [x, z] = ground_of(slot, clock_ms, self.compact, self.portrait, self.depth_fit);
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
                && if self.portrait {
                    spec.portrait.is_some()
                } else {
                    !self.compact || spec.compact.is_some()
                };
        }
        self.live = desired;
        desired
    }
}

thread_local! {
    static CAST: RefCell<Cast> = const { RefCell::new(Cast::new()) };
    static STAGE: RefCell<Option<StackStageHandle>> = const { RefCell::new(None) };
}

/// Register the title stage: its own `StackStage`, the floor/shadow view and
/// the system that keeps the cast & interactive speech bubbles in step.
pub fn install<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, game: &GameHandle) {
    let stage = app.add_model(StackStage::bounded(STAGE_CAPACITY)).finish();
    STAGE.with(|slot| *slot.borrow_mut() = Some(stage));
    app.with_widget(paint_shadows::view());
    app.add_system(reconcile::system(game.clone()));
    let mut stages = Vec::with_capacity(CARD_SLOTS);
    for _ in 0..CARD_SLOTS {
        stages.push(Some(app.add_model(StackStage::bounded(1)).finish()));
    }
    CARD_STAGES.with(|slots| *slots.borrow_mut() = stages);
    app.with_widget(paint_card_glow::view());
    app.with_widget(crate::ui::arena::paint_boss_arrow::view());
    app.add_system(reconcile_cards::system(game.clone()));
}

/// The title screen's voxel stage: grounded 3D perspective studio floor,
/// spotlight pedestal, shadows, and the curated cast over them.
#[compose]
pub fn menu_stage(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            visible: ${ game.screen() == Screen::Title && !meta_ui().get().open }
        ) [
            IgnoreHitTest,
        ] {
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
                stage: ${ stage_handle() },
                camera: ${ stage_camera(&game) },
                resolution: title_resolution()
            )
        }
    }
}

#[component]
struct MenuMember {
    slot: u8,
}

/// Keeps the cast in step with the title screen and handles right-stage clicks
/// (speech bubbles + hop) and 360° horizontal hero dragging.
#[system(order = Normal)]
fn reconcile(
    game: model!(Game),
    cursor: res!(PointerCursor),
    views: query!(MenuShadows, ComputedRect),
    members: query!(Entity, MenuMember, StackVisual),
    commands: commands!(),
) {
    let Some((_, computed)) = views.into_iter().next() else {
        return;
    };
    let rect = computed.0;
    let overlay_open = meta_ui().get().open || settings_ui().get().open;
    let (clock_ms, on_title, pointer, present, tower_mode) = game.read(|state| {
        (
            state.clock_ms,
            state.screen == Screen::Title && !overlay_open,
            state.input.pointer,
            state.input.pointer_present,
            state.selected_mode == RunMode::Tower,
        )
    });
    let mut clicked_slot: Option<usize> = None;
    let mut yaw_delta = Fixed::ZERO;
    let mut next_bubble = StageBubble::default();

    let desired = CAST.with(|cast| {
        let mut c = cast.borrow_mut();
        let desired = c.step(clock_ms, rect, pointer, present, on_title);

        let interactive_stage =
            on_title && ((!c.compact && rect.w > Fixed::from_int(600)) || c.portrait);
        if interactive_stage {
            // Showcase hit zone (right 62% on desktop; unobstructed center band on portrait).
            let (safe_left, safe_top, safe_bottom) = if c.portrait {
                (
                    rect.x + Fixed::from_int(12),
                    rect.y + Fixed::from_int(132),
                    rect.y + rect.h - Fixed::from_int(320),
                )
            } else {
                (
                    rect.x + Fixed::from_int(448),
                    rect.y + Fixed::from_int(62),
                    rect.y + rect.h - Fixed::from_int(44),
                )
            };
            let in_stage = cursor.present
                && cursor.x >= safe_left
                && cursor.y >= safe_top
                && cursor.y <= safe_bottom;
            let down = cursor.down;

            if down && !c.prev_down && in_stage {
                // Allow horizontal hero-spin dragging from anywhere in the 3D stage;
                // short taps without dragging still hop & banter the clicked cast member.
                c.dragging_hero = true;
                c.drag_start = [cursor.x, cursor.y];
                c.drag_last_x = cursor.x;
                c.drag_moved = false;
            } else if down && c.dragging_hero {
                let dx = cursor.x - c.drag_last_x;
                c.drag_last_x = cursor.x;
                if (cursor.x - c.drag_start[0]).abs() > Fixed::from_int(6) {
                    c.drag_moved = true;
                }
                if c.drag_moved && !dx.is_zero() {
                    yaw_delta = dx * Fixed::from_ratio(75, 100);
                }
            } else if !down && c.prev_down && c.dragging_hero {
                if !c.drag_moved {
                    let [hx, hz] = ground_of(
                        SLOT_HERO,
                        stage_tick(clock_ms),
                        c.compact,
                        c.portrait,
                        c.depth_fit,
                    );
                    let hero_pt = project_title(c.camera, rect, [hx, Fixed::from_int(18), hz]);
                    let near_hero = hero_pt.is_some_and(|p| {
                        let dx = cursor.x - p.x;
                        let dy = cursor.y - p.y;
                        dx * dx + dy * dy <= Fixed::from_int(74 * 74)
                    });
                    if near_hero {
                        c.slot_hop_ms[SLOT_HERO] = clock_ms;
                        c.pinned_bubble_slot = Some(SLOT_HERO as u8);
                        c.pinned_bubble_ms = clock_ms;
                        clicked_slot = Some(SLOT_HERO);
                    } else {
                        let mut best: Option<(usize, Fixed)> = None;
                        for (slot, &wanted) in desired.iter().enumerate().take(SLOT_WEAPON).skip(1)
                        {
                            if !wanted {
                                continue;
                            }
                            let [sx, sz] = ground_of(
                                slot,
                                stage_tick(clock_ms),
                                c.compact,
                                c.portrait,
                                c.depth_fit,
                            );
                            if let Some(p) =
                                project_title(c.camera, rect, [sx, Fixed::from_int(12), sz])
                            {
                                let dx = cursor.x - p.x;
                                let dy = cursor.y - p.y;
                                let d2 = dx * dx + dy * dy;
                                if d2 <= Fixed::from_int(58 * 58)
                                    && best.is_none_or(|(_, bd2)| d2 < bd2)
                                {
                                    best = Some((slot, d2));
                                }
                            }
                        }
                        if let Some((hit, _)) = best {
                            c.slot_hop_ms[hit] = clock_ms;
                            c.pinned_bubble_slot = Some(hit as u8);
                            c.pinned_bubble_ms = clock_ms;
                            clicked_slot = Some(hit);
                        }
                    }
                }
                c.dragging_hero = false;
            }
            c.prev_down = down;

            // Resolve active speech bubble (pinned click banter or gentle idle banter).
            let active_slot = if let Some(s) = c.pinned_bubble_slot
                && clock_ms.saturating_sub(c.pinned_bubble_ms) < CLICK_BUBBLE_MS
            {
                Some(usize::from(s))
            } else {
                c.pinned_bubble_slot = None;
                // Gentle idle ambient banter among live cast members.
                let cycle_ms = clock_ms % 5_600;
                if clock_ms > 900 && cycle_ms < 3_800 {
                    if c.portrait {
                        let portrait_talkers = [SLOT_HERO, 2, 4, SLOT_BOSS];
                        let who =
                            portrait_talkers[(clock_ms / 5_600) as usize % portrait_talkers.len()];
                        desired.get(who).copied().unwrap_or(false).then_some(who)
                    } else {
                        let who = 2 + ((clock_ms / 5_600) as usize % 6);
                        desired.get(who).copied().unwrap_or(false).then_some(who)
                    }
                } else {
                    None
                }
            };

            if let Some(slot) = active_slot {
                let [sx, sz] = ground_of(
                    slot,
                    stage_tick(clock_ms),
                    c.compact,
                    c.portrait,
                    c.depth_fit,
                );
                let head_y = if slot == SLOT_HERO {
                    Fixed::from_int(44)
                } else if slot == SLOT_BOSS {
                    Fixed::from_int(46)
                } else {
                    Fixed::from_int(28)
                };
                if let Some(pt) = project_title(c.camera, rect, [sx, head_y, sz]) {
                    let (min_x, max_x, min_y, max_y) = if c.portrait {
                        (
                            12,
                            (rect.w.to_int() - 208).max(12),
                            138,
                            (rect.h.to_int() - 356).max(138),
                        )
                    } else {
                        (
                            460,
                            (rect.w.to_int() - 216).max(460),
                            68,
                            (rect.h.to_int() - 104).max(68),
                        )
                    };
                    let bx = (pt.x.to_int() - 98).clamp(min_x, max_x);
                    let by = (pt.y.to_int() - 36).clamp(min_y, max_y);
                    next_bubble = StageBubble {
                        visible: true,
                        slot: slot as u8,
                        x: bx,
                        y: by,
                        tower_mode,
                    };
                }
            }
        } else {
            c.prev_down = false;
            c.dragging_hero = false;
        }
        desired
    });

    if !yaw_delta.is_zero() {
        game.add_title_showcase_yaw(yaw_delta);
    }
    if clicked_slot.is_some() {
        audio::queue_ui(game, audio::UI_MOVE);
    }
    if STAGE_BUBBLE.with(|s| s.get_untracked() != next_bubble) {
        STAGE_BUBBLE.with(|s| s.set(next_bubble));
    }

    let mut mounted = 0u32;
    for (entity, member, _) in members {
        let slot = usize::from(member.slot);
        if slot < SLOT_COUNT && desired[slot] {
            mounted |= 1 << slot;
        } else {
            commands.despawn(entity);
        }
    }
    let stage = stage_handle();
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

/// Grounded 3D studio floor, spotlight pedestal, drifting pixel motes, and cast
/// shadows painted cleanly underneath the `StackViewport`.
#[component]
pub struct MenuShadows {
    pub game: model!(Game),
}

#[view(component = MenuShadows, invalidation = Visual)]
pub fn paint_shadows(game: model!(component.game, watch(revision)), paint: paint!()) {
    let rect = paint.rect();
    let transform = paint.transform();
    let (camera, frame_scale, depth_fit, compact, portrait, live, slot_hops) = CAST.with(|cast| {
        let cast = cast.borrow();
        (
            cast.camera,
            cast.frame_scale,
            cast.depth_fit,
            cast.compact,
            cast.portrait,
            cast.live,
            cast.slot_hop_ms,
        )
    });
    let px_per_unit = camera.scale * frame_scale;
    let squash = Fixed::sin_deg(camera.pitch_deg);
    let clock_ms = stage_tick(game.clock_ms);
    let tower = game.selected_mode == RunMode::Tower;
    let tainted = game.selected_tainted;

    // Mode-driven atmosphere colors (emerald-gold for Tower, crimson-amber for Classic).
    let (grid_col, rim_col, glow_col, dust_a, dust_b) = if tainted {
        (
            Color::rgba(146, 84, 232, 34),
            Color::rgba(196, 118, 255, 195),
            Color::rgba(156, 76, 240, 28),
            Color::rgb(210, 146, 255),
            Color::rgb(255, 108, 178),
        )
    } else if tower {
        (
            Color::rgba(64, 212, 168, 30),
            Color::rgba(76, 236, 184, 185),
            Color::rgba(52, 206, 164, 24),
            Color::rgb(96, 244, 196),
            Color::rgb(255, 206, 92),
        )
    } else {
        (
            Color::rgba(232, 108, 76, 30),
            Color::rgba(255, 178, 76, 185),
            Color::rgba(236, 94, 68, 24),
            Color::rgb(255, 186, 86),
            Color::rgb(255, 102, 92),
        )
    };

    // 1. Grounded 3D perspective studio floor grid (wide screens & portrait phones).
    if !compact || portrait {
        let step = 32i32;
        let x_min = if portrait { -96i32 } else { -128i32 };
        let x_max = if portrait { 96i32 } else { 128i32 };
        let z_min = if portrait { -96i32 } else { -104i32 };
        let z_max = if portrait { 128i32 } else { 120i32 };
        for gx in (x_min..=x_max).step_by(step as usize) {
            let Some(p1) = project_title(
                camera,
                rect,
                [
                    Fixed::from_int(gx),
                    Fixed::ZERO,
                    Fixed::from_int(z_min) * depth_fit,
                ],
            ) else {
                continue;
            };
            let Some(p2) = project_title(
                camera,
                rect,
                [
                    Fixed::from_int(gx),
                    Fixed::ZERO,
                    Fixed::from_int(z_max) * depth_fit,
                ],
            ) else {
                continue;
            };
            paint.draw(&DrawCommand::Line {
                p1,
                p2,
                transform,
                color: grid_col,
                width: Fixed::ONE,
                opa: 255,
            });
        }
        for gz in (z_min..=z_max).step_by(step as usize) {
            let z = Fixed::from_int(gz) * depth_fit;
            let Some(p1) = project_title(camera, rect, [Fixed::from_int(x_min), Fixed::ZERO, z])
            else {
                continue;
            };
            let Some(p2) = project_title(camera, rect, [Fixed::from_int(x_max), Fixed::ZERO, z])
            else {
                continue;
            };
            paint.draw(&DrawCommand::Line {
                p1,
                p2,
                transform,
                color: grid_col,
                width: Fixed::ONE,
                opa: 255,
            });
        }
    }

    // 2. Hero Spotlight Pedestal & vertical light cone at Slot 0.
    let [hx, hz] = ground_of(SLOT_HERO, clock_ms, compact, portrait, depth_fit);
    if let Some(base) = project_title(camera, rect, [hx, Fixed::ZERO, hz]) {
        let pulse = (Fixed::sin_deg(Fixed::from_ratio((clock_ms % 2_400) as i32 * 360, 2_400))
            + Fixed::ONE)
            / 2;
        let rx_outer = Fixed::from_int(if portrait {
            34
        } else if compact {
            26
        } else {
            38
        }) * px_per_unit;
        let ry_outer = rx_outer * squash;

        // Soft overhead spotlight column.
        if !compact || portrait {
            let beam_w = rx_outer * Fixed::from_ratio(165, 100);
            let beam_top = (base.y - Fixed::from_int(if portrait { 260 } else { 320 })).max(rect.y);
            let beam_h = (base.y - beam_top).max(Fixed::ONE);
            for (mul, a) in [(100i32, 10u8), (68, 14), (38, 18)] {
                let w = beam_w * Fixed::from_ratio(mul, 100);
                paint.draw(&DrawCommand::Fill {
                    area: Rect::new(base.x - w / 2, beam_top, w, beam_h),
                    transform,
                    quad: None,
                    color: Color::rgba(rim_col.r, rim_col.g, rim_col.b, a),
                    radius: Fixed::ZERO,
                    opa: 255,
                });
            }
        }

        let mut painter = ArenaPainter::new(paint);
        // Outer ambient floor aura.
        let aura_r = rx_outer * (Fixed::from_ratio(122, 100) + pulse * Fixed::from_ratio(10, 100));
        painter.ellipse(base, aura_r, aura_r * squash, glow_col);
        // Pedestal extruded base slab (dark metallic obsidian).
        let plinth_drop = Fixed::from_int(if compact && !portrait { 4 } else { 8 });
        painter.ellipse(
            Point::new(base.x, base.y + plinth_drop),
            rx_outer,
            ry_outer,
            Color::rgba(10, 11, 20, 235),
        );
        // Pedestal beveled bright rim.
        painter.ellipse(
            base,
            rx_outer,
            ry_outer,
            Color::rgba(rim_col.r, rim_col.g, rim_col.b, 155),
        );
        // Pedestal dark matte deck top.
        let deck_rx = rx_outer * Fixed::from_ratio(86, 100);
        let deck_ry = ry_outer * Fixed::from_ratio(86, 100);
        painter.ellipse(base, deck_rx, deck_ry, Color::rgba(22, 24, 38, 245));
        // Inner pulsing accent tech ring.
        let inner_rx = rx_outer * Fixed::from_ratio(58, 100);
        let inner_ry = ry_outer * Fixed::from_ratio(58, 100);
        let inner_a = (Fixed::from_int(55) + pulse * Fixed::from_int(65))
            .to_int()
            .clamp(0, 255) as u8;
        painter.ellipse(
            base,
            inner_rx,
            inner_ry,
            Color::rgba(rim_col.r, rim_col.g, rim_col.b, inner_a),
        );
    }

    // 3. Soft ground shadows under every live cast member.
    {
        let mut painter = ArenaPainter::new(paint);
        for slot in 0..SLOT_COUNT {
            if !live[slot] {
                continue;
            }
            let radius = slot_radius(game, slot);
            let [x, z] = ground_of(slot, clock_ms, compact, portrait, depth_fit);
            let lift_base = Fixed::from_int(SLOTS[slot].base_lift);
            let Some(feet) = project_title(
                camera,
                rect,
                [
                    x,
                    if slot == SLOT_HERO {
                        lift_base
                    } else {
                        Fixed::ZERO
                    },
                    z,
                ],
            ) else {
                continue;
            };
            let kick =
                hop(clock_ms, game.logo_kick_ms, slot).max(single_hop(clock_ms, slot_hops[slot]));
            let shrink =
                Fixed::ONE - (kick / Fixed::from_int(48)).clamp(Fixed::ZERO, Fixed::ONE) / 2;
            let zoom = Fixed::from_ratio(SLOTS[slot].zoom_pct, 100);
            let rx = radius * zoom * px_per_unit * shrink;
            let ry = rx * squash;
            painter.ellipse(feet, rx, ry, SHADOW_SOFT);
        }
    }

    // 4. Drifting ambient pixel code/ember motes in the showcase stage.
    if !compact || portrait {
        let (stage_x0, stage_w, stage_bottom, stage_span) = if portrait {
            (
                rect.x + Fixed::from_int(16),
                (rect.w - Fixed::from_int(32)).max(Fixed::from_int(120)),
                rect.y + rect.h - Fixed::from_int(320),
                (rect.h - Fixed::from_int(460)).max(Fixed::from_int(140)),
            )
        } else {
            (
                rect.x + Fixed::from_int(460),
                (rect.w - Fixed::from_int(490)).max(Fixed::from_int(120)),
                rect.y + rect.h - Fixed::from_int(72),
                (rect.h - Fixed::from_int(170)).max(Fixed::from_int(120)),
            )
        };
        for i in 0..14i32 {
            let period = 3_400 + (i as u64 % 5) * 620;
            let p = Fixed::from_ratio(((clock_ms + i as u64 * 410) % period) as i32, period as i32);
            let lane = Fixed::from_ratio((i * 73 + 19) % 100, 100);
            let mx = stage_x0
                + stage_w * lane
                + Fixed::sin_deg(p * Fixed::from_int(360) + Fixed::from_int(i * 47))
                    * Fixed::from_int(10);
            let my = stage_bottom - p * stage_span;
            let fade = Fixed::sin_deg(p * Fixed::from_int(180));
            let a = (fade * Fixed::from_int(175)).to_int().clamp(0, 255) as u8;
            if a == 0 {
                continue;
            }
            let sz = Fixed::from_int(if i % 3 == 0 { 3 } else { 2 });
            let col = if i % 2 == 0 { dust_a } else { dust_b };
            paint.draw(&DrawCommand::Fill {
                area: Rect::new(mx.round(), my.round(), sz, sz),
                transform,
                quad: None,
                color: Color::rgba(col.r, col.g, col.b, a),
                radius: Fixed::ZERO,
                opa: 255,
            });
        }
    }
}

fn slot_prop(game: &Game, slot: usize) -> models::Prop {
    match SLOTS[slot].role {
        SlotRole::SelectedHero => entry_prop(EntryKind::Hero(game.selected_character)),
        SlotRole::ModeBoss => {
            if game.selected_mode == RunMode::Tower {
                entry_prop(EntryKind::SpecialBoss(BossRole::LegacyMonolith))
            } else {
                entry_prop(EntryKind::Enemy(EnemyId::Tyrant))
            }
        }
        SlotRole::Companion(enemy) => entry_prop(EntryKind::Enemy(enemy)),
        SlotRole::SelectedWeapon => entry_prop(EntryKind::Weapon(game.selected_weapon)),
    }
}

fn slot_radius(game: &Game, slot: usize) -> Fixed {
    slot_prop(game, slot).model.radius
}

fn stage_handle() -> StackStageHandle {
    STAGE.with(|slot| slot.borrow().clone().expect("title stage installed"))
}

fn stage_camera(game: &GameHandle) -> Camera {
    let _ = game.revision();
    CAST.with(|cast| cast.borrow().camera)
}

fn member_visual(game: &Game, slot: usize) -> SampledVisual {
    let prop = slot_prop(game, slot);
    let (compact, portrait, depth_fit, facing, recoil, slot_hop) = CAST.with(|cast| {
        let cast = cast.borrow();
        (
            cast.compact,
            cast.portrait,
            cast.depth_fit,
            cast.facing[slot],
            cast.recoil[slot],
            cast.slot_hop_ms[slot],
        )
    });
    let clock_ms = stage_tick(game.clock_ms);
    let [x, z] = ground_of(slot, clock_ms, compact, portrait, depth_fit);
    let hop_lift = hop(clock_ms, game.logo_kick_ms, slot).max(single_hop(clock_ms, slot_hop));
    let lift = Fixed::from_int(SLOTS[slot].base_lift) + breath(clock_ms, &SLOTS[slot]) + hop_lift;
    let yaw = if slot == SLOT_HERO {
        facing_yaw(facing) + game.title_showcase_yaw
    } else if slot == SLOT_WEAPON {
        Fixed::from_ratio(((clock_ms / 18) % 360) as i32, 1)
    } else {
        facing_yaw(facing)
    };
    let zoom_pct = if portrait && slot == SLOT_HERO {
        148
    } else {
        SLOTS[slot].zoom_pct
    };
    let zoom = Fixed::from_ratio(zoom_pct, 100);
    let flash = if slot == SLOT_HERO && game.selected_tainted {
        Fixed::from_ratio(18, 100)
    } else {
        Fixed::ZERO
    };
    visual(
        prop,
        Pose {
            position: [x + recoil[0], lift, z + recoil[1]],
            yaw,
            pitch: Fixed::ZERO,
            roll: Fixed::ZERO,
            scale: [Fixed::ONE; 3],
        },
        zoom,
        flash,
    )
}

fn title_resolution() -> mirui_sprite_stack::Resolution {
    mirui_sprite_stack::Resolution::Integer {
        limit: [
            core::num::NonZeroU16::new(480).unwrap(),
            core::num::NonZeroU16::new(480).unwrap(),
        ],
        minimum: [135, 135],
        scale: core::num::NonZeroU16::new(2).unwrap(),
    }
}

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
    let (s, c) = (Fixed::sin_deg(cam.yaw_deg), Fixed::cos_deg(cam.yaw_deg));
    let (sp, cp) = (Fixed::sin_deg(cam.pitch_deg), Fixed::cos_deg(cam.pitch_deg));
    let forward = x * s + z * c;
    let right = x * c - z * s;
    let depth = forward * cp - y * sp;
    let up = y * cp + forward * sp;
    let [fx, fy, _, _] =
        projection.project_camera(mirui_sprite_stack::CameraPoint::new(right, up, depth))?;
    Some(Point::new(origin.x + fx * sx, origin.y + fy * sy))
}

fn ground_of(
    slot: usize,
    clock_ms: u64,
    compact: bool,
    portrait: bool,
    depth_fit: Fixed,
) -> [Fixed; 2] {
    let spec = &SLOTS[slot];
    let home = if portrait {
        spec.portrait.unwrap_or(spec.wide)
    } else if compact {
        spec.compact.unwrap_or(spec.wide)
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

fn single_hop(clock_ms: u64, hop_ms: u64) -> Fixed {
    if hop_ms == 0 {
        return Fixed::ZERO;
    }
    let since = clock_ms.saturating_sub(hop_ms);
    if since >= HOP_MS + SETTLE_MS {
        return Fixed::ZERO;
    }
    let (span, height, limit) = if since < HOP_MS {
        (since, HOP_HEIGHT + 4, HOP_MS)
    } else {
        (since - HOP_MS, (HOP_HEIGHT + 4) / 4, SETTLE_MS)
    };
    let u = Fixed::from_ratio(span as i32, limit as i32);
    Fixed::from_int(height) * Fixed::from_int(4) * u * (Fixed::ONE - u)
}

/// Camera framed cleanly on the right 62% showcase zone on desktop, or centered
/// in the upper-middle hero stage on tall portrait mobile screens.
fn camera_for(visible_width: Fixed, clock_ms: u64, compact: bool, portrait: bool) -> Camera {
    let phase = (clock_ms % SWAY_PERIOD_MS) as i32 * 360;
    let sway = if compact && !portrait {
        SWAY_COMPACT_DEG
    } else {
        SWAY_DEG
    };
    let (shift_x, shift_z, world_w) = if portrait {
        (0, -24, WORLD_WIDTH_PORTRAIT)
    } else if compact {
        (-68, 0, WORLD_WIDTH)
    } else {
        (-62, -4, WORLD_WIDTH)
    };
    Camera {
        center: [
            Fixed::from_int(shift_x),
            Fixed::ZERO,
            Fixed::from_int(shift_z),
        ],
        yaw_deg: Fixed::sin_deg(Fixed::from_ratio(phase, SWAY_PERIOD_MS as i32))
            * Fixed::from_int(sway),
        pitch_deg: Fixed::from_int(PITCH_DEG),
        roll_deg: Fixed::ZERO,
        scale: visible_width / Fixed::from_int(world_w),
        focal_distance: None,
        range: Fixed::from_int(460),
    }
}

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

fn pointer_ground(
    camera: Camera,
    rect: Rect,
    frame_scale: Fixed,
    pointer: [Fixed; 2],
) -> [Fixed; 2] {
    let px_per_unit = camera.scale * frame_scale;
    let right = (pointer[0] - rect.x - rect.w / 2) / px_per_unit;
    let forward =
        -(pointer[1] - rect.y - rect.h / 2) / (px_per_unit * Fixed::sin_deg(camera.pitch_deg));
    let (sin, cos) = (
        Fixed::sin_deg(camera.yaw_deg),
        Fixed::cos_deg(camera.yaw_deg),
    );
    [
        camera.center[0] + right * cos + forward * sin,
        camera.center[2] - right * sin + forward * cos,
    ]
}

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

fn default_facing(slot: usize) -> Fixed {
    if slot == SLOT_HERO {
        return Fixed::atan2(Fixed::from_int(-10), Fixed::from_int(-2));
    }
    let inward = if SLOTS[slot].wide[0] < 0 { 1 } else { -1 };
    Fixed::atan2(Fixed::from_int(-4), Fixed::from_int(inward))
}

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
const ZOOM_REST: i32 = 86;
const ZOOM_HOVER: i32 = 104;
/// How far a hovered model is mixed toward white, in percent.
const FLASH_HOVER: i32 = 14;
/// The warm museum halo a hovered/picked card paints behind its model.
const GLOW_COLOR: Color = Color::rgba(255, 208, 112, 86);
/// Resting museum backlight for met entries without a rarity tier (codex/trophies).
const MUSEUM_GLOW_COLOR: Color = Color::rgba(132, 152, 224, 54);
/// How much of the full halo a rarity-coloured one shows at rest, in percent.
const RARITY_GLOW_REST: i32 = 68;
/// The camera tilts down enough to reveal top catchlights and 3D side facets.
const CARD_PITCH_DEG: i32 = 20;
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
        card_model_fitted (game.clone(), slot, resolve, [size, left, top])
    }
}

/// A single live slot whose [side, left, top] and camera zoom change together
/// as a card is resized. Do not layer differently sized viewports over it.
#[compose]
pub(crate) fn card_model_fitted(
    game: model!(Game),
    slot: u8,
    resolve: Option<SlotEntry>,
    frame: prop!([i32; 3]),
) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            left: ${ Dimension::px(frame.get()[1]) },
            top: ${ Dimension::px(frame.get()[2]) },
            width: ${ Dimension::px(frame.get()[0]) },
            height: ${ Dimension::px(frame.get()[0]) }
        ) [
            CardGlow {
                slot,
                game: game.clone(),
                resolve,
            },
            IgnoreHitTest,
        ] {
            StackViewport (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                stage: ${ card_stage(slot) },
                camera: ${ card_camera_entry(&game, slot, resolve, frame.get()[0]) },
                resolution: mirui_sprite_stack::Resolution::Native
            ) [
                IgnoreHitTest,
            ]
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
            CardGlow {
                slot,
                game: game.clone(),
                resolve,
            },
            IgnoreHitTest,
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
            ) [
                IgnoreHitTest,
            ]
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
            CardGlow {
                slot,
                game: game.clone(),
                resolve,
            },
            IgnoreHitTest,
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
            ) [
                IgnoreHitTest,
            ]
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
    /// The resolved entry on each mounted slot this tick (used by `CardGlow`
    /// for codex/achievement slots without a direct resolver).
    entries: [Option<SlotEntryData>; CARD_SLOTS],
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
            entries: [None; CARD_SLOTS],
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
            yaw_deg: Fixed::ZERO,
            pitch_deg: Fixed::from_int(CARD_PITCH_DEG),
            roll_deg: Fixed::ZERO,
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

/// A different page can put the very same trophy model in the same slot.
pub(crate) fn clear_card_pin() {
    CARDS.with(|cards| cards.borrow_mut().pinned = NO_SLOT);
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
        compact = game.read(|state| is_compact(state.input.viewport[0]));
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
        let pinned = usize::from(cards.pinned);
        if mounted != cards.mounted
            || (pinned < CARD_SLOTS && cards.entries[pinned] != entries[pinned])
        {
            cards.pinned = NO_SLOT;
        }
        cards.mounted = mounted;
        cards.hover = hover;
        cards.compact = compact;
        cards.entries = entries;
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
            scale: [Fixed::ONE; 3],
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

/// The display halo and contact shadow behind a card's 3D voxel model:
/// a crisp 2-tier pixel-stepped spotlight + glowing display pad rim + grounded
/// shadow disc so every relic reads like a lit museum artifact.
#[view(component = CardGlow, invalidation = Visual)]
pub fn paint_card_glow(
    card: component!(),
    game: model!(component.game, watch(revision)),
    paint: paint!(),
) {
    let _ = game.clock_ms;
    let slot = usize::from(card.slot);
    let (cached, glow) = CARDS.with(|cards| {
        let cards = cards.borrow();
        (
            cards.entries.get(slot).copied().flatten(),
            cards.glow.get(slot).copied().unwrap_or(Fixed::ZERO),
        )
    });
    let Some(data) = card
        .resolve
        .map_or(cached, |resolve| resolve(game, card.slot))
    else {
        return;
    };
    let rect = paint.rect();
    let min_dim = rect.w.min(rect.h);
    if min_dim < Fixed::from_int(8) {
        return;
    }
    let cx = rect.x + rect.w / 2;
    let cy = rect.y + rect.h / 2;
    let half = min_dim / 2;
    let shadow_cy = cy + min_dim * Fixed::from_ratio(28, 100);
    let mut painter = ArenaPainter::new(paint);

    if data.met {
        let (base, color) = if data.tier > 0 {
            let base = if data.picked {
                Fixed::ONE
            } else {
                Fixed::from_ratio(RARITY_GLOW_REST, 100)
            };
            (
                base,
                crate::theme::RARITY_GLOW[usize::from(data.tier.min(4)) - 1],
            )
        } else {
            let base = if data.picked {
                Fixed::ONE
            } else {
                Fixed::from_ratio(48, 100)
            };
            let t = (glow * Fixed::from_int(256)).to_int().clamp(0, 256);
            let mix = |a: u8, b: u8| -> u8 {
                (i32::from(a) + (i32::from(b) - i32::from(a)) * t / 256) as u8
            };
            let color = Color::rgba(
                mix(MUSEUM_GLOW_COLOR.r, GLOW_COLOR.r),
                mix(MUSEUM_GLOW_COLOR.g, GLOW_COLOR.g),
                mix(MUSEUM_GLOW_COLOR.b, GLOW_COLOR.b),
                mix(MUSEUM_GLOW_COLOR.a, GLOW_COLOR.a),
            );
            (base, color)
        };
        let level = base + (Fixed::ONE - base) * glow;
        if level >= Fixed::from_ratio(2, 100) {
            let glow_cy = cy - min_dim * Fixed::from_ratio(4, 100);
            let outer_r = half * (Fixed::from_ratio(24, 100) + Fixed::from_ratio(70, 100) * level);
            let inner_r = outer_r * Fixed::from_ratio(54, 100);
            // Outer soft stepped rarity/museum aura.
            painter.ellipse(
                Point::new(cx, glow_cy),
                outer_r,
                outer_r,
                Color {
                    a: (u16::from(color.a) * 68 / 100) as u8,
                    ..color
                },
            );
            // Brighter jewel spotlight core behind the relic's silhouette.
            painter.ellipse(
                Point::new(cx, glow_cy),
                inner_r,
                inner_r,
                Color::rgba(
                    color.r.saturating_add(30),
                    color.g.saturating_add(24),
                    color.b.saturating_add(14),
                    color.a.saturating_add(16),
                ),
            );
            // Lit holographic display pad rim beneath the hovering model.
            let pad_rx = (half
                * Fixed::from_ratio(72, 100)
                * (Fixed::from_ratio(82, 100) + level * Fixed::from_ratio(18, 100)))
            .max(Fixed::from_int(4));
            let pad_ry = (half * Fixed::from_ratio(22, 100)).max(Fixed::from_int(2));
            painter.ellipse(
                Point::new(cx, shadow_cy),
                pad_rx,
                pad_ry,
                Color {
                    a: (u16::from(color.a) * 58 / 100) as u8,
                    ..color
                },
            );
        }
    }

    // Grounded contact shadow directly underneath the hovering 3D voxel relic.
    let shadow_rx = (half * Fixed::from_ratio(58, 100)).max(Fixed::from_int(4));
    let shadow_ry = (half * Fixed::from_ratio(18, 100)).max(Fixed::from_int(2));
    painter.ellipse(
        Point::new(cx, shadow_cy),
        shadow_rx,
        shadow_ry,
        Color::rgba(4, 3, 12, 128),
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
        let portrait =
            rect.w < Fixed::from_int(560) && rect.h >= Fixed::from_int(480) && rect.h > rect.w;
        camera_for(
            width.min(rect.w / scale),
            clock_ms,
            is_compact(rect.w),
            portrait,
        )
    }

    /// Every slot that belongs on a viewport stands inside it, at rest and at
    /// both ends of the camera sway.
    #[test]
    fn the_cast_stands_inside_the_viewport() {
        for (width, height) in [(1280, 720), (400, 225), (400, 866)] {
            let rect = view(width, height);
            let compact = is_compact(rect.w);
            let portrait =
                rect.w < Fixed::from_int(560) && rect.h >= Fixed::from_int(480) && rect.h > rect.w;
            for clock_ms in [0, SWAY_PERIOD_MS / 4, SWAY_PERIOD_MS * 3 / 4] {
                let camera = framed(rect, clock_ms);
                for (slot, spec) in SLOTS.iter().enumerate() {
                    if portrait {
                        if spec.portrait.is_none() {
                            continue;
                        }
                    } else if compact && spec.compact.is_none() {
                        continue;
                    }
                    let [x, z] = ground_of(slot, clock_ms, compact, portrait, Fixed::ONE);
                    let feet =
                        project_title(camera, rect, [x, Fixed::ZERO, z]).expect("feet on screen");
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
            cast.step(step * 16, rect, pointer, true, true);
        }
        // The right-hand crowd faces toward a pointer on the left edge (angle near ±pi).
        assert!(
            cast.facing[4].abs() > Fixed::from_int(2),
            "facing {} did not turn toward the pointer",
            cast.facing[4]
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
