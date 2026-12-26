//! Headless screenshot sweep. Renders every screen — including the ones this
//! module does not own — into `.local/ui/` at the desktop size and at the
//! 400x225 size the headless tests use, in both languages.
//!
//! Usage: `cargo run --example ui_shots [-- <scene> ...]`
//! With no arguments every scene is rendered. Output: `.local/ui/<scene>_<w>x<h>_<lang>.png`.

use std::cell::RefCell;
use std::rc::Rc;

use mirui::anim::ease;
use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::input::event::sim::{SimAction, SimTimeline, sim_timeline_system};
use mirui::prelude::{App, RendererFactory, Surface};
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect, Point};
use p0nic::data::{CharacterId, EnemyId, ItemId, WeaponId};
use p0nic::i18n::Lang;
use p0nic::input::TurnControl;
use p0nic::install;
use p0nic::model::{Autoplay, GameHandle};
use p0nic::sim::{
    AiState, Enemy, Hazard, HazardKind, ItemInst, MetaState, Offer, OfferKind, Phase, Pickup,
    PickupKind, ProjStyle, Projectile, SimEvent, SkyKind, WeaponInst,
};

/// A late-run inventory: what the results scenes dress the hero in and lay
/// out on its shelf.
const RESULTS_ITEMS: [(ItemId, u8); 20] = [
    (ItemId::AlreadyCrying, 0),
    (ItemId::BigLifeStone, 3),
    (ItemId::LifeStone, 0),
    (ItemId::LieFlat, 0),
    (ItemId::Revive, 0),
    (ItemId::Magnet, 0),
    (ItemId::FireSeed, 0),
    (ItemId::ArmorRing, 0),
    (ItemId::LuckRing, 0),
    (ItemId::ShitMountain, 0),
    (ItemId::DropDb, 0),
    (ItemId::HairLoss, 0),
    (ItemId::Thorns, 0),
    (ItemId::DodgeRing, 0),
    (ItemId::RegenRing, 0),
    (ItemId::SpeedRing, 0),
    (ItemId::CritRing, 0),
    (ItemId::MoveRing, 0),
    (ItemId::BlastRing, 0),
    (ItemId::VitalRing, 0),
];

const SIZES: [(u16, u16); 2] = [(1280, 720), (400, 225)];
const LANGS: [Lang; 2] = [Lang::Zh, Lang::En];
const SCENES: [&str; 52] = [
    "title",
    "settings",
    "title_records",
    "title_hover",
    "codex_items",
    "codex_weapons",
    "codex_enemies",
    "codex_heroes",
    "achievements",
    "codex_items_hover",
    "codex_enemies_hover",
    "achievements_hover",
    "charselect",
    "charselect_alt",
    "charselect_hover",
    "charselect_roster",
    "charselect_last",
    "charselect_locked",
    "weaponselect",
    "weaponselect_alt",
    "weaponselect_mage",
    "weaponselect_after_chars",
    "arena",
    "ranger",
    "ranger_tp",
    "memes",
    "decals",
    "danmaku",
    "bosses",
    "bosses_tp",
    "meme_arsenal",
    "meme_arsenal_tp",
    "thirdperson",
    "thirdperson_orbs",
    "thirdperson_turn",
    "thirdperson_auto",
    "transition",
    "levelup",
    "shop",
    "shop_catalogue",
    "shop_broke",
    "shop_worst",
    "pause",
    "results",
    "results_look_right",
    "results_look_left",
    "results_look_front",
    "results_unlocks",
    "results_full",
    "results_win",
    "bossbar",
    "readme_hero",
];
const FRAMES: u32 = 8;
/// The collection scenes read a save injected after install; the menu's 50 ms
/// repaint grid needs longer than the usual settle to recompute every binding.
const META_FRAMES: u32 = 40;

/// Whether `scene` is one of the collection screens.
fn is_meta_scene(scene: &str) -> bool {
    matches!(
        scene,
        "codex_items"
            | "codex_weapons"
            | "codex_enemies"
            | "codex_heroes"
            | "achievements"
            | "codex_items_hover"
            | "codex_enemies_hover"
            | "achievements_hover"
    )
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let scenes: Vec<&str> = if wanted.is_empty() {
        SCENES.to_vec()
    } else {
        SCENES
            .iter()
            .copied()
            .filter(|scene| wanted.iter().any(|name| name == scene))
            .collect()
    };
    if let Err(error) = std::fs::create_dir_all(".local/ui") {
        panic!("create .local/ui: {error}");
    }

    let _clock = mock::install();
    mock::set_ms(0);

    for scene in scenes {
        for lang in LANGS {
            for (width, height) in SIZES {
                let pixels = render(width, height, lang, scene);
                let path = format!(".local/ui/{scene}_{width}x{height}_{}.png", lang_tag(lang));
                write_png(&path, u32::from(width), u32::from(height), &pixels);
                println!("wrote {path}");
            }
        }
    }
}

fn lang_tag(lang: Lang) -> &'static str {
    match lang {
        Lang::Zh => "zh",
        Lang::En => "en",
    }
}

fn render(width: u16, height: u16, lang: Lang, scene: &str) -> Vec<u8> {
    let last = Rc::new(RefCell::new(Vec::<u8>::new()));
    let sink = Rc::clone(&last);
    let surface = FramebufSurface::new(width, height, move |buf: &[u8], _area: PhysicalRect| {
        if let Ok(mut slot) = sink.try_borrow_mut() {
            slot.clear();
            slot.extend_from_slice(buf);
        }
    });
    let mut app = App::new(surface);
    let game = install(&mut app);
    game.set_lang(lang);
    drive(scene, &mut app, &game, width, height);
    // Let clock-driven entrance animations finish: the snapshot shows the
    // settled screen, not the middle of a deal.
    mock::advance_ms(900);
    app.tick();
    let frames = if is_meta_scene(scene) {
        META_FRAMES
    } else {
        FRAMES
    };
    for _ in 0..frames {
        mock::advance_ms(16);
        app.tick();
    }
    let pixels = last.borrow();
    assert_eq!(
        pixels.len(),
        width as usize * height as usize * 4,
        "framebuffer size for {scene}"
    );
    pixels.clone()
}

/// A save with progress: discoveries, kills, runs and a few achievements.
/// A meta that clears every roster unlock rule: enough runs, bosses and
/// discoveries for the characters the scenes select.
fn unlocked_meta() -> MetaState {
    let mut meta = MetaState {
        runs: 99,
        boss_kills: 99,
        ..MetaState::default()
    };
    for count in meta.item_count.iter_mut().take(20) {
        *count = 1;
    }
    meta
}

fn progress_meta() -> MetaState {
    let mut meta = MetaState {
        runs: 9,
        wins: 2,
        playtime_ms: 3_600_000,
        best_wave: 14,
        boss_kills: 1,
        graze: 120,
        ..MetaState::default()
    };
    for (index, id) in ItemId::ALL.iter().enumerate().take(40) {
        meta.record_item(*id, 1 + (index % 4) as u8);
    }
    for (index, id) in WeaponId::ALL.iter().enumerate().take(20) {
        meta.record_weapon(*id, 1 + (index % 3) as u8);
    }
    for (index, id) in EnemyId::ALL.iter().enumerate().take(12) {
        meta.record_enemy_seen(*id);
        for _ in 0..(index as u32 * 7 + 3) {
            meta.record_enemy_kill(*id, false);
        }
    }
    for (index, _) in CharacterId::ALL.iter().enumerate() {
        meta.char_runs[index] = index as u16 + 1;
        meta.char_wins[index] = index as u16 / 3;
        meta.char_best[index] = 4 + index as u16 * 2;
    }
    meta.ach[0] = 0b1011;
    meta
}

fn drive<B: Surface, F: RendererFactory<B>>(
    scene: &str,
    app: &mut App<B, F>,
    game: &GameHandle,
    width: u16,
    height: u16,
) {
    match scene {
        "title" => {}
        "settings" => {
            // The settings overlay over the title, as the title's entry opens it.
            game.settings_ui().update(|state| state.open = true);
        }
        "codex_items"
        | "codex_weapons"
        | "codex_enemies"
        | "codex_heroes"
        | "achievements"
        | "codex_items_hover"
        | "codex_enemies_hover"
        | "achievements_hover" => {
            // A save with progress, so the screens show discovered entries,
            // figures and reached achievements rather than an empty list.
            let meta = progress_meta();
            game.update(|state| {
                state.save.update(|save| save.meta_bytes = meta.encode());
                state.sim.set_meta(meta);
            });
            // Open the collection screen on its tab. The signal is shared with
            // the title's two entries, so this is what a tap there does.
            let tab = match scene {
                "codex_weapons" => 1,
                "codex_enemies" | "codex_enemies_hover" => 2,
                "codex_heroes" => 3,
                _ => 0,
            };
            game.meta_ui().update(|state| {
                state.show(scene.starts_with("achievements"));
                state.tab = tab;
            });
            if scene.ends_with("_hover") {
                // Park the pointer on the first card of the first row and let
                // the tilt, the zoom and the glow settle. Absolute points:
                // percentage points do not resolve in a headless surface.
                let (w, h) = (i32::from(width), i32::from(height));
                let (fx, fy) = if width >= 560 { (205, 344) } else { (150, 420) };
                app.add_system(sim_timeline_system::system());
                app.add_resource(SimTimeline::new(vec![
                    SimAction::move_to(
                        Point::new(Fixed::from_int(w / 2), Fixed::from_int(h * 95 / 100)),
                        Point::new(
                            Fixed::from_int(w * fx / 1000),
                            Fixed::from_int(h * fy / 1000),
                        ),
                        200,
                        ease::ease_out_quad,
                    ),
                    SimAction::wait(5000),
                ]));
                for _ in 0..30 {
                    mock::advance_ms(33);
                    app.tick();
                }
            }
        }
        "title_records" => {
            // Seed a few finished runs so the records panel has something to show.
            game.update(|state| {
                state.save.update(|save| {
                    for (i, character) in CharacterId::ALL.iter().enumerate() {
                        save.record_run(
                            *character,
                            20 - (i as u32 % 9) * 2,
                            180 + i as u32 * 37,
                            i % 4 == 0,
                        );
                    }
                });
            });
        }
        "title_hover" => {
            // Park the pointer on the start button and let the hover settle.
            // Absolute points: percentage points do not resolve in a headless
            // surface, and the pointer then never leaves (0, 0).
            let (w, h) = (i32::from(width), i32::from(height));
            app.add_system(sim_timeline_system::system());
            app.add_resource(SimTimeline::new(vec![
                SimAction::move_to(
                    Point::new(Fixed::from_int(w / 2), Fixed::from_int(h * 95 / 100)),
                    Point::new(Fixed::from_int(w / 2), Fixed::from_int(h * 55 / 100)),
                    200,
                    ease::ease_out_quad,
                ),
                SimAction::wait(5000),
            ]));
            for _ in 0..30 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "charselect" => game.confirm(),
        "charselect_alt" => {
            game.confirm();
            // Tank starts with one weapon, so its hidden weapon chips must stay harmless.
            game.select_character(CharacterId::Tank);
            game.set_danger(3);
        }
        "charselect_locked" => {
            // A fresh save: the first six are open, the rest are locked.
            game.confirm();
        }
        "charselect_roster" => {
            // A roster addition: a character the old ten did not have, so the
            // scene needs a meta that has unlocked it.
            game.update(|state| state.set_meta(unlocked_meta()));
            game.confirm();
            game.select_character(CharacterId::RubberDuck);
        }
        "charselect_last" => {
            // The last card of the last row, where the arrows have to reach.
            game.update(|state| state.set_meta(unlocked_meta()));
            game.confirm();
            game.select_character(CharacterId::GarbageCollector);
        }
        "charselect_hover" => {
            // Park the pointer on the second character card, which is not
            // selected. The coordinates follow the six-column grid: the second
            // card of the first row at each size.
            game.confirm();
            let (w, h) = (i32::from(width), i32::from(height));
            let (fx, fy) = if width >= 560 { (257, 272) } else { (275, 271) };
            app.add_system(sim_timeline_system::system());
            app.add_resource(SimTimeline::new(vec![
                SimAction::move_to(
                    Point::new(Fixed::from_int(w / 2), Fixed::from_int(h * 95 / 100)),
                    Point::new(
                        Fixed::from_int(w * fx / 1000),
                        Fixed::from_int(h * fy / 1000),
                    ),
                    200,
                    ease::ease_out_quad,
                ),
                SimAction::wait(5000),
            ]));
            for _ in 0..30 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "weaponselect" => {
            game.confirm();
            game.confirm();
        }
        "weaponselect_alt" => {
            game.update(|state| state.set_meta(unlocked_meta()));
            game.confirm();
            game.select_character(CharacterId::Hunter);
            game.confirm();
        }
        "weaponselect_mage" => {
            game.update(|state| state.set_meta(unlocked_meta()));
            game.confirm();
            game.select_character(CharacterId::Mage);
            game.confirm();
        }
        "weaponselect_after_chars" => {
            // Walk the menus the way a player does: character select, weapon
            // select, back to the title, forward again. Every card screen is
            // laid out by the second visit, so a screen that mounts a slot
            // another screen already holds must swap the model rather than
            // keep it.
            game.update(|state| state.set_meta(unlocked_meta()));
            game.confirm();
            for _ in 0..30 {
                mock::advance_ms(33);
                app.tick();
            }
            game.select_character(CharacterId::Mage);
            game.confirm();
            for _ in 0..20 {
                mock::advance_ms(33);
                app.tick();
            }
            game.back();
            for _ in 0..10 {
                mock::advance_ms(33);
                app.tick();
            }
            game.back();
            for _ in 0..10 {
                mock::advance_ms(33);
                app.tick();
            }
            game.confirm();
            for _ in 0..20 {
                mock::advance_ms(33);
                app.tick();
            }
            game.select_character(CharacterId::Mage);
            game.confirm();
        }
        "arena" => {
            enter_arena(game);
            for _ in 0..90 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "ranger" | "ranger_tp" => {
            game.confirm();
            game.select_character(CharacterId::Ranger);
            game.confirm();
            game.select_weapon(WeaponId::ShortArrow);
            game.confirm();
            game.confirm();
            game.confirm();
            game.set_autoplay(Autoplay::Move);
            if scene == "ranger_tp" {
                game.toggle_camera();
                for _ in 0..30 {
                    mock::advance_ms(33);
                    app.tick();
                }
            }
            // Stop on a frame with an arrow in flight.
            let shots = std::cell::Cell::new(0usize);
            for _ in 0..900 {
                mock::advance_ms(33);
                app.tick();
                game.update(|state| shots.set(state.sim.projectiles.len()));
                if shots.get() > 0 {
                    break;
                }
            }
        }
        "memes" => {
            enter_arena(game);
            for _ in 0..30 {
                mock::advance_ms(33);
                app.tick();
            }
            game.update(|state| {
                let (px, pz) = (state.sim.player.x, state.sim.player.y);
                let cast = [
                    (EnemyId::Hakimi, 10, -120, -40),
                    (EnemyId::MaoDie, 17, -60, 70),
                    (EnemyId::MilkFrog, 13, 0, -90),
                    (EnemyId::Capybara, 18, 70, 60),
                    (EnemyId::Malou, 9, 130, -30),
                    (EnemyId::Mambo, 17, -150, 50),
                ];
                for (i, (kind, radius, dx, dz)) in cast.into_iter().enumerate() {
                    state.sim.enemies.push(Enemy {
                        uid: 900_100 + i as u32,
                        kind,
                        x: px + Fixed::from_int(dx),
                        y: pz + Fixed::from_int(dz),
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kb_vx: Fixed::ZERO,
                        kb_vy: Fixed::ZERO,
                        hp: Fixed::from_int(500),
                        max_hp: Fixed::from_int(500),
                        radius: Fixed::from_int(radius),
                        facing: Fixed::ZERO,
                        elite: false,
                        state: AiState::Idle,
                        state_time: Fixed::ZERO,
                        attack_cd: Fixed::ZERO,
                        hit_flash: Fixed::ZERO,
                        burn: Fixed::ZERO,
                        burn_dps: Fixed::ZERO,
                        burn_slot: p0nic::sim::NO_RING_SLOT,
                        chill: Fixed::ZERO,
                        anim: Fixed::ZERO,
                        phase: 0,
                        dash_x: Fixed::ZERO,
                        dash_y: Fixed::ZERO,
                        alive: true,
                        boss_role: p0nic::sim::BossRole::Standard,
                        posture: Fixed::ZERO,
                        stagger_timer: Fixed::ZERO,
                        stagger_count: 0,
                        dps_window: Fixed::ZERO,
                        phase_invuln: Fixed::ZERO,
                        charge_combo: 0,
                        charge_total: 0,
                        prop_ambush: false,
                    });
                }
            });
            for _ in 0..12 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "decals" => {
            // Regression frame: all three decal kinds at old / mid / fresh age,
            // plus a fresh shock ring, a burrow mound and a death stain.
            enter_arena(game);
            game.set_autoplay(Autoplay::Off);
            let (px, pz) = game.read(|g| (g.sim.player.x, g.sim.player.y));
            let at = |dx: i32, dz: i32| (px + Fixed::from_int(dx), pz + Fixed::from_int(dz));
            let trio = [
                (0u32, [(-160, -90), (-40, -120), (90, -90)]),
                (45, [(-170, 20), (-30, 40), (100, 10)]),
                (85, [(-150, 120), (-20, 140), (110, 110)]),
            ];
            for i in 0..100 {
                mock::advance_ms(33);
                app.tick();
                game.update(|state| {
                    for (tick, spots) in trio {
                        if tick != i {
                            continue;
                        }
                        let (ax, az) = at(spots[0].0, spots[0].1);
                        state.fx.ingest(&SimEvent::Explosion {
                            x: ax,
                            y: az,
                            radius: Fixed::from_int(60),
                            friendly: true,
                        });
                        let (bx, bz) = at(spots[1].0, spots[1].1);
                        state.fx.ingest(&SimEvent::Chain {
                            x0: bx,
                            y0: bz,
                            x1: bx + Fixed::from_int(40),
                            y1: bz + Fixed::from_int(20),
                            friendly: true,
                        });
                        let (cx, cz) = at(spots[2].0, spots[2].1);
                        state.fx.ingest(&SimEvent::EnemyHit {
                            uid: 1,
                            x: cx,
                            y: cz,
                            amount: Fixed::from_int(5),
                            crit: false,
                            weapon: Some(WeaponId::IceShard),
                        });
                    }
                    if i == 96 {
                        let (jx, jz) = at(0, -40);
                        state.fx.ingest(&SimEvent::Explosion {
                            x: jx,
                            y: jz,
                            radius: Fixed::from_int(50),
                            friendly: true,
                        });
                        let (kx, kz) = at(60, 60);
                        state.fx.ingest(&SimEvent::EnemySpawned {
                            uid: 900_400,
                            kind: EnemyId::Burrower,
                            x: kx,
                            y: kz,
                        });
                        let (lx, lz) = at(-80, -40);
                        state.fx.ingest(&SimEvent::EnemyKilled {
                            uid: 900_401,
                            kind: EnemyId::Hakimi,
                            x: lx,
                            y: lz,
                            boss: false,
                        });
                    }
                });
            }
        }
        "danmaku" => {
            // One frame with every danmaku bullet type, both lasers, a boss
            // spell circle and a graze burst.
            enter_arena(game);
            game.set_autoplay(Autoplay::Off);
            let (px, pz) = game.read(|g| (g.sim.player.x, g.sim.player.y));
            game.update(|state| {
                state.sim.enemies.push(Enemy {
                    uid: 900_500,
                    kind: EnemyId::Butcher,
                    x: px,
                    y: pz - Fixed::from_int(150),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(5000),
                    max_hp: Fixed::from_int(5000),
                    radius: Fixed::from_int(30),
                    facing: Fixed::ZERO,
                    elite: false,
                    state: AiState::Idle,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::from_int(99),
                    hit_flash: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    burn_dps: Fixed::ZERO,
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::ZERO,
                    phase: 1,
                    dash_x: Fixed::ZERO,
                    dash_y: Fixed::ZERO,
                    alive: true,
                    boss_role: p0nic::sim::BossRole::Standard,
                    posture: Fixed::ZERO,
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
            });
            let styles = [
                ProjStyle::Rice,
                ProjStyle::Kunai,
                ProjStyle::Scale,
                ProjStyle::Star,
                ProjStyle::Heart,
                ProjStyle::Butterfly,
                ProjStyle::Ofuda,
                ProjStyle::Magatama,
                ProjStyle::Needle,
                ProjStyle::Ring,
                ProjStyle::BigOrb,
                ProjStyle::Laser,
                ProjStyle::CurveLaser,
            ];
            for i in 0..100 {
                mock::advance_ms(33);
                app.tick();
                game.update(|state| {
                    state.sim.player.hp = Fixed::from_int(400);
                    state.sim.player.max_hp = Fixed::from_int(400);
                    if i == 90 {
                        state.fx.ingest(&SimEvent::BossPhase {
                            kind: EnemyId::Butcher,
                            phase: 1,
                        });
                    }
                    if i == 96 {
                        let (px, py) = (state.sim.player.x, state.sim.player.y);
                        for (k, style) in styles.into_iter().enumerate() {
                            for n in 0..6i32 {
                                let a = Fixed::from_int(k as i32 * 27 + n * 7);
                                let (sn, cs) = (Fixed::sin_deg(a), Fixed::cos_deg(a));
                                let d = Fixed::from_int(70 + n * 14);
                                state.sim.projectiles.push(Projectile {
                                    x: px + cs * d,
                                    y: py + sn * d,
                                    vx: -sn * Fixed::from_int(40),
                                    vy: cs * Fixed::from_int(40),
                                    radius: Fixed::from_int(if style == ProjStyle::BigOrb {
                                        8
                                    } else {
                                        5
                                    }),
                                    damage: Fixed::from_int(5),
                                    crit: false,
                                    pierce_left: 0,
                                    life: Fixed::from_int(4),
                                    from_player: true,
                                    weapon: None,
                                    style,
                                    explosion: Fixed::ZERO,
                                    burn: Fixed::ZERO,
                                    chill: Fixed::ZERO,
                                    chain: 0,
                                    last_hit: 0,
                                    hit_count: 0,
                                    len: Fixed::ZERO,
                                    path: [(Fixed::ZERO, Fixed::ZERO); 8],
                                    path_n: 0,
                                    accel: Fixed::ZERO,
                                    sway: Fixed::ZERO,
                                    delay: Fixed::ZERO,
                                    ast: p0nic::sim::AstFlags::EMPTY,
                                    slot: 0,
                                    recurse_depth: 0,
                                    bounce_left: 0,
                                    orbit_timer: Fixed::ZERO,
                                    orbit_angle: Fixed::ZERO,
                                });
                            }
                        }
                    }
                    if i == 98 {
                        let (px, py) = (state.sim.player.x, state.sim.player.y);
                        state.fx.graze(px + Fixed::from_int(14), py);
                    }
                });
            }
        }
        "bosses" | "bosses_tp" => {
            // Nine bosses at their grown scale, all nine sky-fall payloads,
            // two palm claps and the keyboard warrior's spectacle.
            enter_arena(game);
            game.set_autoplay(Autoplay::Off);
            for _ in 0..30 {
                mock::advance_ms(33);
                app.tick();
            }
            let (px, pz) = game.read(|g| (g.sim.player.x, g.sim.player.y));
            game.update(|state| {
                state.sim.player.hp = Fixed::from_int(4000);
                state.sim.player.max_hp = Fixed::from_int(4000);
                state.sim.weapons.clear();
                state.sim.weapons.push(WeaponInst {
                    def: WeaponId::KeyboardWarrior,
                    tier: 3,
                    ring_slot: 0,
                    cooldown: Fixed::ZERO,
                    cooldown_total: Fixed::ONE,
                    aim: Fixed::ZERO,
                    swing: Fixed::ZERO,
                    swing_dir: Fixed::ZERO,
                    idle_angle: Fixed::ZERO,
                });
                let bosses = [
                    EnemyId::Butcher,
                    EnemyId::Brood,
                    EnemyId::Golem,
                    EnemyId::Tyrant,
                    EnemyId::TheDeadline,
                    EnemyId::ScopeCreep,
                    EnemyId::TheBurnout,
                    EnemyId::MergeHell,
                    EnemyId::ProdOutage,
                ];
                for (i, kind) in bosses.into_iter().enumerate() {
                    let gx = (i as i32 % 3) * 150 - 150;
                    let gz = (i as i32 / 3) * 110 - 190;
                    state.sim.enemies.push(Enemy {
                        uid: 900_600 + i as u32,
                        kind,
                        x: px + Fixed::from_int(gx),
                        y: pz + Fixed::from_int(gz),
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kb_vx: Fixed::ZERO,
                        kb_vy: Fixed::ZERO,
                        hp: Fixed::from_int(9000),
                        max_hp: Fixed::from_int(9000),
                        radius: kind.def().radius,
                        facing: Fixed::ZERO,
                        elite: false,
                        state: AiState::Idle,
                        state_time: Fixed::ZERO,
                        attack_cd: Fixed::from_int(99),
                        hit_flash: Fixed::ZERO,
                        burn: Fixed::ZERO,
                        burn_dps: Fixed::ZERO,
                        burn_slot: p0nic::sim::NO_RING_SLOT,
                        chill: Fixed::ZERO,
                        anim: Fixed::ZERO,
                        phase: 0,
                        dash_x: Fixed::ZERO,
                        dash_y: Fixed::ZERO,
                        alive: true,
                        boss_role: p0nic::sim::BossRole::Standard,
                        posture: Fixed::ZERO,
                        stagger_timer: Fixed::ZERO,
                        stagger_count: 0,
                        dps_window: Fixed::ZERO,
                        phase_invuln: Fixed::ZERO,
                        charge_combo: 0,
                        charge_total: 0,
                        prop_ambush: false,
                    });
                }
                let skies = [
                    SkyKind::Cleaver,
                    SkyKind::Egg,
                    SkyKind::Boulder,
                    SkyKind::Sword,
                    SkyKind::Calendar,
                    SkyKind::StickyNote,
                    SkyKind::Ember,
                    SkyKind::CodeBlock,
                    SkyKind::Pager,
                ];
                for (i, kind) in skies.into_iter().enumerate() {
                    let gx = (i as i32 % 3) * 110 - 110;
                    let gz = (i as i32 / 3) * 90 + 130;
                    state.sim.hazards.push(Hazard {
                        x: px + Fixed::from_int(gx),
                        y: pz + Fixed::from_int(gz),
                        radius: Fixed::from_int(26),
                        delay: Fixed::from_ratio(6, 10) + Fixed::from_int(i as i32) / 20,
                        total: Fixed::from_int(2),
                        damage: Fixed::ZERO,
                        kind: HazardKind::Slam,
                        sky: Some(kind),
                        palm: false,
                        prop_ambush: false,
                    });
                }
                for s in [-1i32, 1] {
                    state.sim.hazards.push(Hazard {
                        x: px + Fixed::from_int(s * 260),
                        y: pz + Fixed::from_int(150),
                        radius: Fixed::from_int(40),
                        delay: Fixed::from_ratio(8, 10),
                        total: Fixed::from_int(2),
                        damage: Fixed::ZERO,
                        kind: HazardKind::Slam,
                        sky: None,
                        palm: true,
                        prop_ambush: false,
                    });
                }
            });
            game.update(|state| {
                eprintln!(
                    "post-push enemies {} hazards {}",
                    state.sim.enemies.len(),
                    state.sim.hazards.len()
                )
            });
            if scene == "bosses_tp" {
                game.toggle_camera();
            }
            for i in 0..70 {
                mock::advance_ms(33);
                app.tick();
                game.update(|state| {
                    state.sim.player.hp = Fixed::from_int(4000);
                    for h in state.sim.hazards.iter_mut() {
                        // keep the payloads hanging for the capture frame
                        h.delay = h.delay.max(Fixed::from_ratio(3, 10));
                    }
                    if i == 69 {
                        eprintln!("late enemies {}", state.sim.enemies.len());
                    }
                    if i == 60 {
                        state.fx.ingest(&SimEvent::BossPhase {
                            kind: EnemyId::Butcher,
                            phase: 1,
                        });
                    }
                });
            }
        }
        "meme_arsenal" => {
            let pins = stage_meme_arsenal(game);
            for i in 0..100 {
                mock::advance_ms(33);
                app.tick();
                if i == 95 {
                    spray_meme_styles(game, &pins);
                }
                pin_meme_arsenal(game, &pins);
            }
        }
        "meme_arsenal_tp" => {
            let pins = stage_meme_arsenal(game);
            game.toggle_camera();
            for i in 0..100 {
                mock::advance_ms(33);
                app.tick();
                if i == 95 {
                    spray_meme_styles(game, &pins);
                }
                pin_meme_arsenal(game, &pins);
            }
        }
        "thirdperson" => {
            enter_arena(game);
            for _ in 0..60 {
                mock::advance_ms(33);
                app.tick();
            }
            game.toggle_camera();
            for _ in 0..70 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "thirdperson_orbs" => {
            enter_arena(game);
            for _ in 0..60 {
                mock::advance_ms(33);
                app.tick();
            }
            game.toggle_camera();
            for _ in 0..70 {
                mock::advance_ms(33);
                app.tick();
            }
            // A ring of pickups at six depths, so every heading and distance
            // gets an orb: none of them may collapse to a dot.
            game.update(|state| {
                let (px, py) = (state.sim.player.x, state.sim.player.y);
                for i in 0..24 {
                    let angle = Fixed::from_int(i * 15) * Fixed::PI / Fixed::from_int(180);
                    let reach = Fixed::from_int(70 + (i % 6) * 45);
                    state.sim.pickups.push(Pickup {
                        x: px + Fixed::cos_rad(angle) * reach,
                        y: py + Fixed::sin_rad(angle) * reach,
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kind: match i % 3 {
                            0 => PickupKind::Material,
                            1 => PickupKind::Health,
                            _ => PickupKind::Crate,
                        },
                        value: 1,
                        age: Fixed::ZERO,
                        magnet: false,
                    });
                }
            });
            mock::advance_ms(33);
            app.tick();
        }
        "thirdperson_turn" => {
            enter_arena(game);
            for _ in 0..60 {
                mock::advance_ms(33);
                app.tick();
            }
            game.toggle_camera();
            for _ in 0..40 {
                mock::advance_ms(33);
                app.tick();
            }
            game.update(|state| state.input.set_turn(TurnControl::Right, true));
            for _ in 0..30 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "thirdperson_auto" => {
            enter_arena(game);
            for _ in 0..60 {
                mock::advance_ms(33);
                app.tick();
            }
            // Face west, then hold the pack east: the camera has to swing round.
            game.update(|state| state.sim.player.facing = Fixed::PI);
            game.toggle_camera();
            for _ in 0..150 {
                cluster_east(game);
                mock::advance_ms(33);
                app.tick();
            }
        }
        "transition" => {
            enter_arena(game);
            for _ in 0..60 {
                mock::advance_ms(33);
                app.tick();
            }
            game.toggle_camera();
            mock::advance_ms(33);
            app.tick();
        }
        "levelup" => {
            enter_arena(game);
            advance_to_phase(app, game, Phase::LevelUp);
        }
        "shop" => {
            enter_arena(game);
            advance_to_phase(app, game, Phase::LevelUp);
            take_upgrades(game);
            // Fund one purchase, then leave the rest out of reach.
            game.update(|state| state.sim.player.materials = 120);
            game.buy(0);
            game.toggle_lock(1);
            game.update(|state| state.sim.player.materials = 17);
        }
        "shop_catalogue" => {
            // Four catalogue items, so a card's line and stat rows can be
            // checked against what the item really does.
            enter_arena(game);
            advance_to_phase(app, game, Phase::Shop);
            game.update(|state| {
                state.sim.player.materials = 200;
                state.sim.offers.clear();
                for (id, tier) in [
                    (ItemId::CatVitalSpark, 2),
                    (ItemId::CatX1Q84, 1),
                    (ItemId::CatKafkaOnTheShore, 3),
                    (ItemId::CatVitalThunder2, 4),
                ] {
                    state.sim.offers.push(Offer {
                        kind: OfferKind::Item(id, tier),
                        price: id.def().price[usize::from(tier - 1)],
                        locked: false,
                        sold: false,
                    });
                }
            });
            game.toggle_lock(3);
        }
        "shop_worst" => {
            enter_arena(game);
            advance_to_phase(app, game, Phase::Shop);
            game.update(|state| {
                state.sim.player.materials = 120;
                // Fill the loadout: the starter plus five more, longest names first.
                for def in [
                    WeaponId::ShockArrow,
                    WeaponId::MultiArrow,
                    WeaponId::FireStrike,
                    WeaponId::ShortClub,
                    WeaponId::HeavyClub,
                ] {
                    state.sim.weapons.push(WeaponInst {
                        def,
                        tier: 4,
                        ring_slot: 0,
                        cooldown: Fixed::ZERO,
                        cooldown_total: Fixed::ONE,
                        aim: Fixed::ZERO,
                        swing: Fixed::ZERO,
                        swing_dir: Fixed::ZERO,
                        idle_angle: Fixed::ZERO,
                    });
                }
                // One past the model's capacity, so the list is full once the
                // sell below has synced it.
                for slot in 0..65usize {
                    state.sim.items.push(ItemInst {
                        def: ItemId::ALL[slot % ItemId::ALL.len()],
                        tier: slot as u8 % 4 + 1,
                    });
                }
                // A boss on the field, so its meter is lit behind the overlay.
                state.sim.enemies.push(Enemy {
                    uid: 900_001,
                    kind: EnemyId::Butcher,
                    x: Fixed::from_int(200),
                    y: Fixed::from_int(120),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(200),
                    max_hp: Fixed::from_int(200),
                    radius: Fixed::from_int(30),
                    facing: Fixed::ZERO,
                    elite: false,
                    state: AiState::Idle,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::ZERO,
                    hit_flash: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    burn_dps: Fixed::ZERO,
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::ZERO,
                    phase: 0,
                    dash_x: Fixed::ZERO,
                    dash_y: Fixed::ZERO,
                    alive: true,
                    boss_role: p0nic::sim::BossRole::Standard,
                    posture: Fixed::ZERO,
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                state.sim.boss_uid = Some(900_001);
            });
            // Selling one item is what syncs the model's item view: 64 remain.
            game.sell_item(0);
        }
        "shop_broke" => {
            enter_arena(game);
            advance_to_phase(app, game, Phase::LevelUp);
            take_upgrades(game);
            game.update(|state| state.sim.player.materials = 120);
            game.buy(0);
            game.update(|state| state.sim.player.materials = 0);
        }
        "pause" => {
            enter_arena(game);
            game.toggle_pause();
        }
        "results" => {
            enter_arena(game);
            game.abandon();
        }
        "results_look_right" | "results_look_left" | "results_look_front" => {
            // The results hero watches the pointer: park it to one side of the
            // portrait and let the turn settle.
            enter_arena(game);
            game.abandon();
            let (w, h) = (i32::from(width), i32::from(height));
            let (to_x, to_y) = match scene {
                "results_look_right" => (w * 92 / 100, h * 45 / 100),
                "results_look_left" => (w * 4 / 100, h * 45 / 100),
                _ => (w * 30 / 100, h * 97 / 100),
            };
            app.add_system(sim_timeline_system::system());
            app.add_resource(SimTimeline::new(vec![
                SimAction::move_to(
                    Point::new(Fixed::from_int(w / 2), Fixed::from_int(h * 95 / 100)),
                    Point::new(Fixed::from_int(to_x), Fixed::from_int(to_y)),
                    200,
                    ease::ease_out_quad,
                ),
                SimAction::wait(5000),
            ]));
            for _ in 0..40 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "results_full" | "results_win" => {
            // A late-run loadout, so the results screen shows the dressed hero
            // and a full shelf of what the run collected.
            enter_arena(game);
            game.update(|state| {
                state.sim.weapons.clear();
                for (index, def) in [
                    WeaponId::Missile,
                    WeaponId::FireStrike,
                    WeaponId::MultiArrow,
                    WeaponId::ShockArrow,
                    WeaponId::HeavyClub,
                    WeaponId::KeyboardWarrior,
                ]
                .into_iter()
                .enumerate()
                {
                    state.sim.weapons.push(WeaponInst {
                        def,
                        tier: index as u8 % 4 + 1,
                        ring_slot: 0,
                        cooldown: Fixed::ZERO,
                        cooldown_total: Fixed::ONE,
                        aim: Fixed::ZERO,
                        swing: Fixed::ZERO,
                        swing_dir: Fixed::ZERO,
                        idle_angle: Fixed::ZERO,
                    });
                }
                for (def, tier) in RESULTS_ITEMS {
                    state.sim.items.push(ItemInst { def, tier });
                }
                if scene == "results_win" {
                    state.sim.phase = Phase::Victory;
                }
            });
            if scene != "results_win" {
                game.abandon();
            }
        }
        "bossbar" => {
            // A boss in its second phase, so the segmented meter shows one
            // phase spent, one being fought and one still to come.
            enter_arena(game);
            game.set_autoplay(Autoplay::Off);
            game.update(|state| {
                state.sim.enemies.push(Enemy {
                    uid: 900_002,
                    kind: EnemyId::MergeHell,
                    x: Fixed::from_int(610),
                    y: Fixed::from_int(360),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(198),
                    max_hp: Fixed::from_int(440),
                    radius: Fixed::from_int(52),
                    facing: Fixed::ZERO,
                    elite: false,
                    state: AiState::Idle,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::ZERO,
                    hit_flash: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    burn_dps: Fixed::ZERO,
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::ZERO,
                    phase: 1,
                    dash_x: Fixed::ZERO,
                    dash_y: Fixed::ZERO,
                    alive: true,
                    boss_role: p0nic::sim::BossRole::Standard,
                    posture: Fixed::ZERO,
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                state.sim.boss_uid = Some(900_002);
            });
        }
        "results_unlocks" => {
            // A first run on a fresh save: settling it opens the one-run hero.
            game.set_meta(MetaState::default());
            enter_arena(game);
            game.abandon();
            game.update(|state| {
                state.sim.settle_meta();
                state.unlocks = state.sim.unlocks;
            });
        }
        "readme_hero" => {
            // Showcase frame for README & OpenGraph: mutated hero, segmented
            // MergeHell boss bar, multi-stage explosions with glowing craters,
            // meme weapons + danmaku spiral + sky-fall hazards + kill streak.
            let pins = stage_meme_arsenal(game);
            let (px, pz) = pins[0];
            game.update(|state| {
                state.sim.wave = 15;
                state.sim.wave_len = Fixed::from_int(60);
                state.sim.wave_time = Fixed::from_ratio(165, 10);
                state.sim.kills = 128;
                state.sim.player.level = 14;
                state.sim.player.xp = 38;
                state.sim.player.materials = 404;
                state.sim.player.hp = Fixed::from_int(156);
                state.sim.player.max_hp = Fixed::from_int(180);
                for &(def, tier) in RESULTS_ITEMS.iter().take(6) {
                    state.sim.items.push(ItemInst { def, tier });
                }
                state.sim.weapons.clear();
                for (def, tier) in [
                    (WeaponId::KeyboardWarrior, 4),
                    (WeaponId::MergeConflict, 4),
                    (WeaponId::Bsod, 3),
                    (WeaponId::TuiTuiTui, 3),
                    (WeaponId::PoDing, 4),
                    (WeaponId::Missile, 3),
                ] {
                    state.sim.weapons.push(WeaponInst {
                        def,
                        tier,
                        ring_slot: 0,
                        cooldown: Fixed::from_ratio(2, 10),
                        cooldown_total: Fixed::ONE,
                        aim: Fixed::ZERO,
                        swing: Fixed::ZERO,
                        swing_dir: Fixed::ZERO,
                        idle_angle: Fixed::ZERO,
                    });
                }
                state.sim.enemies.push(Enemy {
                    uid: 900_888,
                    kind: EnemyId::MergeHell,
                    x: px + Fixed::from_int(165),
                    y: pz - Fixed::from_int(42),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(1860),
                    max_hp: Fixed::from_int(4200),
                    radius: EnemyId::MergeHell.def().radius,
                    facing: Fixed::from_int(180),
                    elite: true,
                    state: AiState::Idle,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::from_int(99),
                    hit_flash: Fixed::from_ratio(3, 10),
                    burn: Fixed::ONE,
                    burn_dps: Fixed::from_int(12),
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::ZERO,
                    phase: 1,
                    dash_x: Fixed::ZERO,
                    dash_y: Fixed::ZERO,
                    alive: true,
                    boss_role: p0nic::sim::BossRole::Standard,
                    posture: Fixed::ZERO,
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                state.sim.boss_uid = Some(900_888);

                for (i, (dx, dz, sky, palm)) in [
                    (-185, -95, Some(SkyKind::CodeBlock), false),
                    (220, 95, Some(SkyKind::Cleaver), false),
                    (-150, 115, Some(SkyKind::Pager), false),
                    (165, -135, None, true),
                ]
                .into_iter()
                .enumerate()
                {
                    state.sim.hazards.push(Hazard {
                        x: px + Fixed::from_int(dx),
                        y: pz + Fixed::from_int(dz),
                        radius: Fixed::from_int(if palm { 36 } else { 26 }),
                        delay: Fixed::from_ratio(6 + i as i32, 10),
                        total: Fixed::from_int(2),
                        damage: Fixed::ZERO,
                        kind: HazardKind::Slam,
                        sky,
                        palm,
                        prop_ambush: false,
                    });
                }
            });

            let blast_schedule: &[(u32, i32, i32, i32)] = &[
                (10, -210, -80, 62),
                (25, 95, 110, 56),
                (42, -120, 95, 58),
                (64, 210, -90, 68),
                (86, -75, -105, 68),
                (92, 115, 48, 76),
                (96, -135, 18, 74),
                (98, 165, -42, 92),
            ];
            for i in 0..100 {
                mock::advance_ms(33);
                app.tick();
                game.update(|state| {
                    state.sim.phase = Phase::Arena;
                    state.sim.wave_time = Fixed::from_ratio(172, 10);
                    state.sim.wave_len = Fixed::from_int(60);
                    for &(tick, dx, dz, rad) in blast_schedule {
                        if tick == i {
                            state.fx.ingest(&SimEvent::Explosion {
                                x: px + Fixed::from_int(dx),
                                y: pz + Fixed::from_int(dz),
                                radius: Fixed::from_int(rad),
                                friendly: true,
                            });
                        }
                    }
                    if i == 93 {
                        state.fx.ingest(&SimEvent::BossPhase {
                            kind: EnemyId::MergeHell,
                            phase: 1,
                        });
                    }
                    if i == 96 {
                        let styles = [
                            ProjStyle::Star,
                            ProjStyle::Kunai,
                            ProjStyle::Ofuda,
                            ProjStyle::Magatama,
                            ProjStyle::BigOrb,
                            ProjStyle::Ring,
                        ];
                        for (k, style) in styles.into_iter().enumerate() {
                            for n in 0..4i32 {
                                let a = Fixed::from_int(k as i32 * 60 + n * 12 + 15);
                                let (sn, cs) = (Fixed::sin_deg(a), Fixed::cos_deg(a));
                                let d = Fixed::from_int(78 + n * 22);
                                state.sim.projectiles.push(Projectile {
                                    x: px + cs * d,
                                    y: pz + sn * d,
                                    vx: -sn * Fixed::from_int(45),
                                    vy: cs * Fixed::from_int(45),
                                    radius: Fixed::from_int(if style == ProjStyle::BigOrb {
                                        8
                                    } else {
                                        5
                                    }),
                                    damage: Fixed::from_int(18),
                                    crit: n % 2 == 0,
                                    pierce_left: 0,
                                    life: Fixed::from_int(4),
                                    from_player: true,
                                    weapon: None,
                                    style,
                                    explosion: Fixed::ZERO,
                                    burn: Fixed::ZERO,
                                    chill: Fixed::ZERO,
                                    chain: 0,
                                    last_hit: 0,
                                    hit_count: 0,
                                    len: Fixed::ZERO,
                                    path: [(Fixed::ZERO, Fixed::ZERO); 8],
                                    path_n: 0,
                                    accel: Fixed::ZERO,
                                    sway: Fixed::ZERO,
                                    delay: Fixed::ZERO,
                                    ast: p0nic::sim::AstFlags::EMPTY,
                                    slot: 0,
                                    recurse_depth: 0,
                                    bounce_left: 0,
                                    orbit_timer: Fixed::ZERO,
                                    orbit_angle: Fixed::ZERO,
                                });
                            }
                        }
                        for (dx0, dz0, dx1, dz1) in
                            [(0, 0, 165, -42), (165, -42, 70, 60), (-90, -40, -130, 30)]
                        {
                            state.fx.ingest(&SimEvent::Chain {
                                x0: px + Fixed::from_int(dx0),
                                y0: pz + Fixed::from_int(dz0),
                                x1: px + Fixed::from_int(dx1),
                                y1: pz + Fixed::from_int(dz1),
                                friendly: true,
                            });
                        }
                        for (uid, dx, dz, dmg, crit, wep) in [
                            (900_888, 160, -48, 256, true, WeaponId::KeyboardWarrior),
                            (900_301, 72, 56, 128, true, WeaponId::MergeConflict),
                            (900_300, -88, -42, 94, false, WeaponId::Bsod),
                            (900_303, 112, -22, 184, true, WeaponId::PoDing),
                        ] {
                            state.fx.ingest(&SimEvent::EnemyHit {
                                uid,
                                x: px + Fixed::from_int(dx),
                                y: pz + Fixed::from_int(dz),
                                amount: Fixed::from_int(dmg),
                                crit,
                                weapon: Some(wep),
                            });
                        }
                    }
                    for h in state.sim.hazards.iter_mut() {
                        h.delay = h.delay.max(Fixed::from_ratio(4, 10));
                    }
                });
                if i == 95 {
                    spray_meme_styles(game, &pins);
                }
                pin_meme_arsenal(game, &pins);
                game.update(|state| {
                    state.sim.player.hp = Fixed::from_int(156);
                    state.sim.player.max_hp = Fixed::from_int(180);
                    if let Some(boss) = state.sim.enemies.iter_mut().find(|e| e.uid == 900_888) {
                        boss.x = px + Fixed::from_int(165);
                        boss.y = pz - Fixed::from_int(42);
                        boss.hp = Fixed::from_int(1860);
                        boss.max_hp = Fixed::from_int(4200);
                        boss.phase = 1;
                    }
                });
            }
        }
        other => panic!("unknown scene {other:?}"),
    }
}

/// Keep every live enemy in a tight pack east of the player, so the camera has
/// one obvious direction to drift toward.
fn cluster_east(game: &GameHandle) {
    game.update(|state| {
        state.sim.player.hp = state.sim.player.max_hp;
        let (px, pz) = (state.sim.player.x, state.sim.player.y);
        for (i, enemy) in state.sim.enemies.iter_mut().enumerate() {
            if !enemy.alive {
                continue;
            }
            enemy.x = px + Fixed::from_int(150 + (i % 5) as i32 * 16);
            enemy.y = pz + Fixed::from_int((i % 7) as i32 * 16 - 48);
            enemy.hp = enemy.max_hp;
        }
    });
}

/// Enter the arena with a ranged starter and the built-in bot steering: the
/// bot keeps its distance, so only a ranged weapon actually reaches the
/// level-up and shop phases before the first wave ends.
/// Clear every queued level-up so the shop phase opens.
fn take_upgrades(game: &GameHandle) {
    for _ in 0..16 {
        if game.hud().phase != Phase::LevelUp {
            return;
        }
        game.choose_upgrade(0);
    }
}

fn enter_arena(game: &GameHandle) {
    game.select_weapon(WeaponId::Missile);
    game.confirm();
    game.confirm();
    game.confirm();
    game.set_autoplay(Autoplay::Move);
}

/// Stage all eight meme weapons against a frozen cast so one frame shows every
/// meme projectile style at once: cooldowns are staggered to fire 2-5 ticks
/// before the capture, leaving each shot mid-flight (or its blast still open).
fn stage_meme_arsenal(game: &GameHandle) -> [(Fixed, Fixed); 9] {
    enter_arena(game);
    game.set_autoplay(Autoplay::Off);
    let (px, pz) = game.read(|g| (g.sim.player.x, g.sim.player.y));
    let offsets = [
        (-90i32, -40i32),
        (70, 60),
        (0, -110),
        (110, -20),
        (-130, 30),
        (40, 120),
        (-40, 90),
        (130, 90),
    ];
    let mut pins = [(px, pz); 9];
    for (i, (dx, dz)) in offsets.into_iter().enumerate() {
        pins[i + 1] = (px + Fixed::from_int(dx), pz + Fixed::from_int(dz));
    }
    game.update(|state| {
        state.sim.player.hp = Fixed::from_int(400);
        state.sim.player.max_hp = Fixed::from_int(400);
        // Only the two blast weapons fit the loadout cap; the six projectile
        // styles are injected mid-flight by the scene loop instead.
        state.sim.weapons.clear();
        let loadout = [(WeaponId::TuiTuiTui, 3u8), (WeaponId::PoDing, 5)];
        for (def, lead) in loadout {
            state.sim.weapons.push(WeaponInst {
                def,
                tier: 3,
                ring_slot: 0,
                cooldown: Fixed::from_int(i32::from(lead)) / 30,
                cooldown_total: Fixed::ONE,
                aim: Fixed::ZERO,
                swing: Fixed::ZERO,
                swing_dir: Fixed::ZERO,
                idle_angle: Fixed::ZERO,
            });
        }
        let kinds = [
            EnemyId::Hakimi,
            EnemyId::MaoDie,
            EnemyId::MilkFrog,
            EnemyId::Capybara,
            EnemyId::Malou,
            EnemyId::Mambo,
            EnemyId::Hakimi,
            EnemyId::Capybara,
        ];
        for (i, kind) in kinds.into_iter().enumerate() {
            state.sim.enemies.push(Enemy {
                uid: 900_300 + i as u32,
                kind,
                x: pins[i + 1].0,
                y: pins[i + 1].1,
                vx: Fixed::ZERO,
                vy: Fixed::ZERO,
                kb_vx: Fixed::ZERO,
                kb_vy: Fixed::ZERO,
                hp: Fixed::from_int(200 + i as i32 * 60),
                max_hp: Fixed::from_int(200 + i as i32 * 60),
                radius: kind.def().radius,
                facing: Fixed::ZERO,
                elite: false,
                state: AiState::Idle,
                state_time: Fixed::ZERO,
                attack_cd: Fixed::from_int(5),
                hit_flash: Fixed::ZERO,
                burn: Fixed::ZERO,
                burn_dps: Fixed::ZERO,
                burn_slot: p0nic::sim::NO_RING_SLOT,
                chill: Fixed::ZERO,
                anim: Fixed::ZERO,
                phase: 0,
                dash_x: Fixed::ZERO,
                dash_y: Fixed::ZERO,
                alive: true,
                boss_role: p0nic::sim::BossRole::Standard,
                posture: Fixed::ZERO,
                stagger_timer: Fixed::ZERO,
                stagger_count: 0,
                dps_window: Fixed::ZERO,
                phase_invuln: Fixed::ZERO,
                charge_combo: 0,
                charge_total: 0,
                prop_ambush: false,
            });
        }
    });
    pins
}

/// Inject one mid-flight volley of every projectile meme style 4 ticks before
/// capture, so a single frame shows all eight styles together (the loadout cap
/// cannot hold eight weapons).
fn spray_meme_styles(game: &GameHandle, pins: &[(Fixed, Fixed); 9]) {
    game.update(|state| {
        let (px, py) = (state.sim.player.x, state.sim.player.y);
        // (style, weapon, speed, damage, target pin index, fan offset deg)
        let shots = [
            (
                ProjStyle::Keycap,
                WeaponId::KeyboardWarrior,
                600,
                7,
                1usize,
                -14i32,
            ),
            (ProjStyle::Keycap, WeaponId::KeyboardWarrior, 600, 7, 1, -7),
            (ProjStyle::Keycap, WeaponId::KeyboardWarrior, 600, 7, 1, 0),
            (ProjStyle::Keycap, WeaponId::KeyboardWarrior, 600, 7, 1, 7),
            (ProjStyle::Keycap, WeaponId::KeyboardWarrior, 600, 7, 1, 14),
            (ProjStyle::Copy, WeaponId::CopyPaste, 550, 11, 2, -4),
            (ProjStyle::Copy, WeaponId::CopyPaste, 550, 11, 2, 4),
            (ProjStyle::Bsod, WeaponId::Bsod, 450, 13, 3, 0),
            (ProjStyle::Regex, WeaponId::Regex, 600, 11, 4, 0),
            (ProjStyle::Regex, WeaponId::Regex, 600, 0, 5, 0),
            (ProjStyle::Merge, WeaponId::MergeConflict, 550, 13, 6, 0),
            (ProjStyle::CtrlF, WeaponId::CtrlF, 900, 26, 8, 0),
        ];
        for (style, weapon, speed, damage, target, off) in shots {
            let (tx, ty) = pins[target];
            let aim = Fixed::atan2(ty - py, tx - px) + Fixed::from_int(off) * Fixed::PI / 180;
            let (sn, cs) = (Fixed::sin_rad(aim), Fixed::cos_rad(aim));
            let speed = Fixed::from_int(speed);
            state.sim.projectiles.push(Projectile {
                x: px + cs * Fixed::from_int(20),
                y: py + sn * Fixed::from_int(20),
                vx: cs * speed,
                vy: sn * speed,
                radius: Fixed::from_int(4),
                damage: Fixed::from_int(damage),
                crit: false,
                pierce_left: if style == ProjStyle::Regex { 255 } else { 0 },
                life: Fixed::ONE,
                from_player: true,
                weapon: Some(weapon),
                style,
                explosion: if style == ProjStyle::Bsod {
                    Fixed::from_int(70)
                } else {
                    Fixed::ZERO
                },
                burn: Fixed::ZERO,
                chill: if style == ProjStyle::Bsod {
                    Fixed::from_ratio(3, 5)
                } else {
                    Fixed::ZERO
                },
                chain: 0,
                last_hit: 0,
                hit_count: 0,
                len: Fixed::ZERO,
                path: [(Fixed::ZERO, Fixed::ZERO); 8],
                path_n: 0,
                accel: Fixed::ZERO,
                sway: Fixed::ZERO,
                delay: Fixed::ZERO,
                ast: p0nic::sim::AstFlags::EMPTY,
                slot: 0,
                recurse_depth: 0,
                bounce_left: 0,
                orbit_timer: Fixed::ZERO,
                orbit_angle: Fixed::ZERO,
            });
        }
    });
}

/// Re-pin the cast and the player so the capture frame keeps the staged
/// geometry: without this the foes chase and every shot lands before capture.
fn pin_meme_arsenal(game: &GameHandle, pins: &[(Fixed, Fixed); 9]) {
    game.update(|state| {
        state.sim.player.x = pins[0].0;
        state.sim.player.y = pins[0].1;
        state.sim.player.hp = Fixed::from_int(400);
        for e in state.sim.enemies.iter_mut() {
            if e.uid >= 900_300 && e.uid < 900_308 {
                let p = pins[(e.uid - 900_300) as usize + 1];
                e.x = p.0;
                e.y = p.1;
                e.vx = Fixed::ZERO;
                e.vy = Fixed::ZERO;
                e.attack_cd = Fixed::from_int(5);
            }
        }
    });
}

/// Advance until `phase`, taking the first upgrade and starting the next wave
/// exactly as a player would. Gives up if the run ends first.
fn advance_to_phase<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    game: &GameHandle,
    phase: Phase,
) {
    for _ in 0..12_000 {
        let now = game.hud().phase;
        if now == phase || game.screen() == p0nic::model::Screen::Results {
            return;
        }
        if now == Phase::LevelUp {
            game.choose_upgrade(0);
            continue;
        }
        if now == Phase::Shop {
            game.next_wave();
            continue;
        }
        mock::advance_ms(33);
        app.tick();
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc = table[((crc ^ byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    let mut crc_input = Vec::with_capacity(4 + body.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(body);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

/// Minimal PNG writer using stored (uncompressed) deflate blocks.
fn write_png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    let mut raw = Vec::with_capacity((w as usize * 4 + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0);
        let row = &rgba[y * w as usize * 4..(y + 1) * w as usize * 4];
        raw.extend_from_slice(row);
    }

    let mut zlib = vec![0x78, 0x01];
    let mut offset = 0;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(65_535);
        let last_block = offset + len == raw.len();
        zlib.push(u8::from(last_block));
        zlib.extend_from_slice(&(len as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(len as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png).expect("write png");
}
