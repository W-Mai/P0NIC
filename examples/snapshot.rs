//! Headless snapshot tool. Renders a named scene into an in-memory RGBA
//! framebuffer and writes a PNG for visual inspection.
//!
//! Usage: `cargo run --example snapshot -- out.png <scene> [--lang zh|en] [--frames N] [--scale N] [--crop N] [--facing DEG]`
//! Scenes include title, charselect, weaponselect, arena, levelup, shop, pause,
//! results, clocks and clocks_3d (use --frames 6 for the tell, 48 for the volley).
//! The model is driven into each scene through its public methods.
//! `--scale N` renders at N× physical pixels (HiDPI), e.g. `--scale 2` for Retina.
//! `--crop N` writes only the centred N×N physical block; `--facing DEG` pins the
//! player's facing (0 = +x, 90 = +y) to check the rendered pose.

use std::cell::RefCell;
use std::rc::Rc;

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::{App, RendererFactory, Surface};
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::Fixed;
use mirui::types::PhysicalRect;
use p0nic::i18n::Lang;
use p0nic::install;
use p0nic::model::{Autoplay, Game, GameHandle, fixed};
use p0nic::sim::{self, FIXED_DT, MoveInput, Phase};

const W: u16 = 1280;
const H: u16 = 720;

fn main() {
    let mut out = String::from("snapshot.png");
    let mut scene = String::from("title");
    let mut lang = Lang::Zh;
    let mut frames: u32 = 8;
    let mut scale: u16 = 1;
    let mut width: u16 = W;
    let mut height: u16 = H;
    let mut facing: Option<i32> = None;
    let mut crop: Option<u16> = None;
    let mut positional = 0;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--lang" => {
                lang = match args.next().as_deref() {
                    Some("en") => Lang::En,
                    _ => Lang::Zh,
                };
            }
            "--frames" => {
                frames = args.next().and_then(|v| v.parse().ok()).unwrap_or(8);
            }
            "--scale" => {
                scale = args.next().and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
            }
            "--width" => {
                width = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(W)
                    .max(240);
            }
            "--height" => {
                height = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(H)
                    .max(240);
            }
            "--facing" => {
                facing = args.next().and_then(|v| v.parse().ok());
            }
            "--crop" => {
                crop = args.next().and_then(|v| v.parse().ok());
            }
            _ => {
                if positional == 0 {
                    out = arg;
                } else if positional == 1 {
                    scene = arg;
                }
                positional += 1;
            }
        }
    }

    let _clock = mock::install();
    mock::set_ms(0);

    let last = Rc::new(RefCell::new(Vec::<u8>::new()));
    let sink = Rc::clone(&last);
    let phys_w = width * scale;
    let phys_h = height * scale;
    let surface =
        FramebufSurface::builder(phys_w, phys_h, move |buf: &[u8], _area: PhysicalRect| {
            if let Ok(mut slot) = sink.try_borrow_mut() {
                slot.clear();
                slot.extend_from_slice(buf);
            }
        })
        .scale(Fixed::from_int(i32::from(scale)))
        .build();
    let mut app = App::new(surface);
    let game = install(&mut app);
    game.set_lang(lang);

    match scene.as_str() {
        "title" => {
            // Advance slightly so entrance stagger settles cleanly for inspection.
            for _ in 0..24 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "title_classic" => {
            game.set_mode(p0nic::sim::RunMode::Classic);
            for _ in 0..24 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "title_returning" => {
            game.update(|g| {
                g.sim.meta.runs = 14;
                g.sim.meta.wins = 4;
                g.sim.meta.best_wave = 20;
                g.sim.meta.tower_best_floor = 7;
                g.sim
                    .meta
                    .record_ending(p0nic::sim::EndingId::HostileTakeover);
                g.sim.meta.record_ending(p0nic::sim::EndingId::DropDbEscape);
                g.sim.meta.tainted_unlocked = 0b101101;
                for (i, ch) in p0nic::data::CharacterId::ALL.iter().enumerate() {
                    g.sim.meta.char_runs[i] = (i as u16 + 1) * 2;
                    g.sim.meta.char_wins[i] = i as u16 % 3;
                    g.sim.meta.char_best[i] = (6 + (i as u16 * 3) % 15).min(20);
                    g.save
                        .record_run(*ch, u32::from(g.sim.meta.char_best[i]), 320, i % 4 == 0);
                }
                for id in p0nic::data::ItemId::ALL.iter().take(48) {
                    g.sim.meta.record_item(*id, 2);
                }
                for id in p0nic::data::WeaponId::ALL.iter().take(18) {
                    g.sim.meta.record_weapon(*id, 2);
                }
                g.sim.meta.ach[0] = 0b1101_0111_0011;
                g.sim.meta.last_mode = 2;
                g.sim.meta.last_character = p0nic::data::CharacterId::Mage as u8;
                g.sim.meta.last_weapon =
                    p0nic::data::CharacterId::Mage.def().start_weapons[0] as u8;
                g.sim.meta.last_danger = 2;
                let encoded = g.sim.meta.encode();
                g.save.update(|s| s.meta_bytes = encoded);
                g.selected_mode = p0nic::sim::RunMode::Tower;
                g.selected_character = p0nic::data::CharacterId::Mage;
                g.selected_weapon = g.selected_character.def().start_weapons[0];
                g.danger = 2;
                g.focus_index = g.default_title_focus();
            });
            // Advance past 1.6s so entrance settles and an ambient stage speech bubble pops up.
            for _ in 0..56 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "records" | "records_history" => {
            let show_history = scene == "records_history";
            game.update(|g| {
                g.sim.meta.runs = 18;
                g.sim.meta.wins = 5;
                g.sim.meta.best_wave = 20;
                g.sim.meta.tower_best_floor = 7;
                g.sim
                    .meta
                    .record_ending(p0nic::sim::EndingId::HostileTakeover);
                g.sim.meta.record_ending(p0nic::sim::EndingId::DropDbEscape);
                g.sim.meta.tainted_unlocked = 0b101101;
                let day = p0nic::sim::daily_day_code();
                g.sim.meta.record_daily_result(day, 6_420, true);
                for (i, ch) in p0nic::data::CharacterId::ALL.iter().enumerate() {
                    g.sim.meta.char_runs[i] = (i as u16 + 1) * 2;
                    g.sim.meta.char_wins[i] = i as u16 % 3;
                    g.sim.meta.char_best[i] = (6 + (i as u16 * 3) % 15).min(20);
                    g.save
                        .record_run(*ch, u32::from(g.sim.meta.char_best[i]), 320, i % 4 == 0);
                }
                for i in 0..8usize {
                    let mut flags = if i % 3 == 0 {
                        p0nic::sim::HIST_FLAG_TOWER | p0nic::sim::HIST_FLAG_DAILY
                    } else if i % 2 == 0 {
                        p0nic::sim::HIST_FLAG_TOWER
                    } else {
                        0
                    };
                    if i % 2 == 0 {
                        flags |= p0nic::sim::HIST_FLAG_VICTORY;
                    }
                    if i % 4 == 1 {
                        flags |= p0nic::sim::HIST_FLAG_TAINTED;
                    }
                    g.sim.meta.push_history(p0nic::sim::RunHistoryEntry {
                        character: (i * 2) as u8,
                        mode_flags: flags,
                        reached: if (flags & p0nic::sim::HIST_FLAG_TOWER) != 0 {
                            (3 + (i % 5)) as u16
                        } else {
                            (12 + i) as u16
                        },
                        kills: 180 + (i as u32) * 75,
                        ending: (i % 6) as u8,
                        score: 2_800 + (i as u32) * 910,
                    });
                }
            });
            game.meta_ui().update(|s| {
                s.show_records();
                if show_history {
                    s.records_tab = 1;
                }
            });
            for _ in 0..6 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "splash_spin" | "splash_blink" | "splash_final" => {
            let target_ms: u64 = match scene.as_str() {
                "splash_spin" => 1_040,
                "splash_blink" => 1_570,
                _ => 2_820,
            };
            game.enter_splash();
            app.tick();
            let steps = (target_ms / 16).max(1);
            for _ in 0..steps {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "charselect" => game.confirm(),
        "weaponselect" => {
            game.confirm();
            game.confirm();
        }
        "arena" => {
            enter_arena(&game);
            play_until(&mut app, &game, |g| g.sim.enemies.len() >= 6, 20_000);
        }
        "crowd" => {
            enter_arena(&game);
            play_until(
                &mut app,
                &game,
                |g| {
                    g.sim.wave >= 2
                        && g.sim.enemies.len() >= 25
                        && g.sim.phase == Phase::Arena
                        && g.sim.wave_time < g.sim.wave_len / Fixed::from_int(2)
                },
                60_000,
            );
        }
        "boss" => {
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            play_until(
                &mut app,
                &game,
                |g| g.sim.boss_uid.is_some() && g.sim.phase == Phase::Arena,
                90_000,
            );
        }
        "levelup" | "levelup_touch" => {
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            advance_to_phase(&mut app, &game, Phase::LevelUp);
            if scene == "levelup_touch" {
                game.set_input_mode(p0nic::input::InputMode::Touch);
            }
        }
        "routes" | "routes_late" | "routes_risk" | "bounty" | "bounty_3d" | "pantry" | "twins"
        | "route_result" => {
            use sim::RouteForkKind::*;
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                g.sim.phase = Phase::Shop;
                g.sim.wave = if matches!(scene.as_str(), "routes_late" | "twins") {
                    10
                } else {
                    1
                };
                g.sim.route_fork.choices = match scene.as_str() {
                    "routes_late" | "twins" => [StandardSprint, ServerAnomaly, DoubleTrouble],
                    "routes_risk" => [StandardSprint, EliteBounty, CapitalGamble],
                    _ => [StandardSprint, EliteBounty, PantryIncident],
                };
                if width < 960 || height < 540 {
                    g.set_input_mode(p0nic::input::InputMode::Touch);
                }
            });
            mock::advance_ms(16);
            app.tick();
            game.request_next_wave();
            if !scene.starts_with("routes") {
                game.start_route(if matches!(scene.as_str(), "pantry" | "twins") {
                    2
                } else {
                    1
                });
                if scene == "twins" {
                    // Skip advances the intro into its return pan. Let that
                    // finish before checking both indicators and the HUD.
                    for _ in 0..48 {
                        mock::advance_ms(17);
                        app.tick();
                        game.update(|g| {
                            g.skip_cine();
                        });
                    }
                }
                if scene == "bounty_3d" {
                    game.toggle_camera();
                }
                game.update(|g| {
                    g.skip_cine();
                    if scene == "pantry" {
                        g.sim.route_fork.pantry_progress = Fixed::from_int(2);
                    } else if scene == "route_result" {
                        for e in &mut g.sim.enemies {
                            e.hp = Fixed::ZERO;
                        }
                        g.sim.wave_time = g.sim.wave_len;
                        g.sim.player.xp_next = 200;
                    } else if scene.starts_with("bounty") {
                        let (x, y) = (g.sim.player.x, g.sim.player.y);
                        for (i, e) in g.sim.enemies.iter_mut().enumerate() {
                            e.x = x + Fixed::from_int(if i == 0 { -180 } else { 200 });
                            e.y = y - Fixed::from_int(if i == 0 { 70 } else { 140 });
                        }
                    }
                });
            }
        }
        "plan" | "plan_swap" | "plan_trial" | "plan_done" => {
            use p0nic::data::WeaponId::*;
            game.set_mode(sim::RunMode::Classic);
            game.set_run_seed(23);
            game.start_run();
            game.update(|g| {
                g.skip_cine();
                if width < 960 || height < 540 {
                    g.set_input_mode(p0nic::input::InputMode::Touch);
                }
                g.sim.phase = Phase::Shop;
                g.sim.wave = 10;
                g.sim.weapons.clear();
                g.sim.offers = vec![
                    sim::Offer {
                        kind: sim::OfferKind::Weapon(Missile, 1),
                        price: 0,
                        locked: false,
                        sold: false
                    };
                    4
                ];
                for w in [Missile, FireStrike, HeavyClub, IceShard, Sweep, Swing] {
                    g.sim.offers[0].kind = sim::OfferKind::Weapon(w, 1);
                    g.sim.offers[0].sold = false;
                    assert!(g.sim.buy(0));
                }
                g.sim.offers[0] = sim::Offer {
                    kind: sim::OfferKind::Weapon(MultiArrow, 2),
                    price: 58,
                    locked: false,
                    sold: false,
                };
                g.sim.player.materials = 342;
                g.toggle_lock(0);
                if scene == "plan_swap" {
                    g.plan_open(None);
                    g.plan_slot(2);
                    g.plan_slot(3);
                } else {
                    g.smart_buy(0);
                    g.plan_slot(2);
                    if scene == "plan_trial" || scene == "plan_done" {
                        g.test_plan();
                        for _ in 0..180 {
                            g.tick(g.clock_ms + 17);
                        }
                        if scene == "plan_done" {
                            g.finish_practice();
                        }
                    }
                }
            });
        }
        "shop" => {
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            advance_to_phase(&mut app, &game, Phase::LevelUp);
            game.choose_upgrade(0);
            game.buy(0);
        }
        "pause" => {
            enter_arena(&game);
            game.toggle_pause();
        }
        "stats" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.sim.player.shield = Fixed::from_int(14);
                g.sim.player.max_shield = Fixed::from_int(24);
                g.sim.stats.values[p0nic::data::Stat::Damage as usize] = 35;
                g.sim.stats.values[p0nic::data::Stat::AttackSpeed as usize] = 22;
                g.sim.stats.values[p0nic::data::Stat::CritChance as usize] = 18;
                g.sim.stats.values[p0nic::data::Stat::Armor as usize] = 6;
                g.sim.stats.values[p0nic::data::Stat::Dodge as usize] = 25;
                g.sim.stats.values[p0nic::data::Stat::Speed as usize] = -8;
                g.sim.stats.values[p0nic::data::Stat::Luck as usize] = 15;
                g.sim.items.push(p0nic::sim::ItemInst {
                    def: p0nic::data::ItemId::Overclock,
                    tier: 2,
                });
                g.sim.items.push(p0nic::sim::ItemInst {
                    def: p0nic::data::ItemId::BlameShield,
                    tier: 3,
                });
                g.sim.items.push(p0nic::sim::ItemInst {
                    def: p0nic::data::ItemId::LieFlat,
                    tier: 2,
                });
                g.sim.debt.pct = 24;
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::MemoryLeak, 2);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::GcBlackHole, 2);
                for tag in p0nic::data::TransformTag::ALL {
                    g.sim.tag_counts[tag as usize] = 3;
                    g.sim.transformations |= tag.bit();
                }
                g.sim.ring_closed_loop = true;
                g.sim.active.macro_slot = Some(p0nic::data::HotfixMacroId::HotfixShield);
            });
            game.toggle_stats();
            for _ in 0..24 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "results" => {
            enter_arena(&game);
            game.abandon();
        }
        "touch_arrival" | "touch_arrival_404" | "touch_arrival_b2" => {
            game.set_mode(sim::RunMode::Tower);
            game.set_run_seed(1);
            game.start_run();
            game.update(|g| {
                g.skip_cine();
                g.set_input_mode(p0nic::input::InputMode::Touch);
                match scene.as_str() {
                    "touch_arrival_404" => g.sim.enter_tower_floor(6, 0),
                    "touch_arrival_b2" => g.sim.enter_tower_floor(7, 0),
                    _ => {
                        // The former collector spawn clamped onto this corner.
                        g.sim.player.x = Fixed::from_int(1640);
                        g.sim.player.y = Fixed::from_int(1560);
                    }
                }
                g.sim.add_tech_debt(100, false);
            });
            for _ in 0..24 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "meeting" | "circuit" | "server" | "trial_break" | "server_3d" => {
            use sim::RoomKind::*;
            game.set_mode(sim::RunMode::Tower);
            game.set_run_seed(123);
            game.start_run();
            game.update(|g| {
                g.skip_cine();
                if width < 960 || height < 540 {
                    g.set_input_mode(p0nic::input::InputMode::Touch);
                }
                let kind = match scene.as_str() {
                    "meeting" => CombatMeeting,
                    "circuit" => CombatPantry,
                    "trial_break" => EliteTrial,
                    _ => ServerRack,
                };
                g.sim.enter_tower_floor(
                    if matches!(kind, EliteTrial | ServerRack) {
                        3
                    } else {
                        1
                    },
                    0,
                );
                let r = g
                    .sim
                    .tower
                    .rooms
                    .iter()
                    .find(|r| r.active && r.kind == kind)
                    .copied()
                    .unwrap();
                let (cx, cy) = r.center_world();
                // Two tiles sideways can be a glass divider on upper floors.
                (g.sim.player.x, g.sim.player.y) = (cx, cy);
                g.sim.step(
                    FIXED_DT,
                    MoveInput {
                        x: Fixed::ZERO,
                        y: Fixed::ZERO,
                    },
                );
                assert_eq!(g.sim.tower.active_combat_room, Some(r.id));
                let beat = match kind {
                    CombatMeeting => sim::RoomBeat::Speech,
                    CombatPantry => sim::RoomBeat::Circuit,
                    ServerRack => sim::RoomBeat::Powered,
                    _ => sim::RoomBeat::Trial,
                };
                assert_eq!(g.sim.room_task.beat, beat);
                g.sim.player.x = cx + Fixed::from_int(82);
                if scene == "trial_break" {
                    g.sim.enemies.clear();
                }
                if scene == "circuit" {
                    g.sim.enemies[0].x = cx;
                    g.sim.enemies[0].y = cy;
                }
                if scene == "server_3d" {
                    g.toggle_camera();
                    g.fx.rig.turn(Fixed::from_int(20));
                    for _ in 0..50 {
                        g.fx.rig.step(16);
                    }
                }
                g.phase_ms = 0;
            });
        }
        "pier" | "pier_3d" | "pier_cutaway_3d" | "partition_3d" | "lab" | "lab_3d"
        | "skybridge" | "skybridge_3d" | "landing" | "landing_3d" | "shaft" | "shaft_3d" => {
            use sim::{RoomKind, TileKind};
            let (floor, kind, focus) = match scene.trim_end_matches("_3d") {
                "skybridge" | "landing" => (6, RoomKind::CombatCubicles, TileKind::Gap),
                "shaft" => (2, RoomKind::ServerRack, TileKind::Gap),
                "lab" => (3, RoomKind::CombatMeeting, TileKind::ArmoredGlass),
                _ => (3, RoomKind::EliteTrial, TileKind::Pillar),
            };
            game.set_mode(sim::RunMode::Tower);
            game.set_run_seed(7);
            game.start_run();
            game.update(|g| {
                g.skip_cine();
                if width < 960 || height < 540 {
                    g.set_input_mode(p0nic::input::InputMode::Touch);
                }
                g.sim.enter_tower_floor(floor, 0);
                let r = g
                    .sim
                    .tower
                    .rooms
                    .iter()
                    .find(|r| r.active && r.kind == kind)
                    .copied()
                    .unwrap();
                let (col, row) = (r.y0..r.y0 + r.h)
                    .flat_map(|row| (r.x0..r.x0 + r.w).map(move |col| (col as usize, row as usize)))
                    .find(|&(x, y)| g.sim.tower.tile(x, y) == focus)
                    .unwrap();
                let f = Fixed::from_int;
                let centre = |i: usize| f(i as i32 * sim::TOWER_TILE + sim::TOWER_TILE / 2);
                let (x, y) = (centre(col), centre(row));
                g.sim.tower.rooms[usize::from(r.id)].cleared = true;
                g.sim.tower.current_room = r.id;
                let cut = matches!(scene.as_str(), "pier_cutaway_3d" | "partition_3d");
                if scene == "partition_3d" {
                    g.sim.tower.set_tile(col, row, TileKind::WallSolid);
                }
                g.sim.player.x = x;
                g.sim.player.y = if cut { y + f(68) } else { y - f(104) };
                g.sim.player.facing = Fixed::PI * Fixed::HALF;
                if kind == RoomKind::CombatCubicles {
                    g.sim.weapons[0].def = p0nic::data::WeaponId::LevitationStone;
                    g.sim.compile_ring();
                    if scene.starts_with("landing") {
                        g.sim.player.y = y - f(40) - g.sim.player.radius;
                        g.sim.step(
                            FIXED_DT,
                            MoveInput {
                                x: Fixed::ZERO,
                                y: Fixed::ONE,
                            },
                        );
                        assert!(g.sim.flight_left() > Fixed::ZERO);
                        g.sim.player.y = y;
                        for _ in 0..220 {
                            g.sim.step(
                                FIXED_DT,
                                MoveInput {
                                    x: Fixed::ZERO,
                                    y: Fixed::ZERO,
                                },
                            );
                        }
                    }
                }
                if scene.ends_with("_3d") {
                    g.toggle_camera();
                    if !cut {
                        g.fx.rig.turn(f(if kind == RoomKind::EliteTrial {
                            -28
                        } else {
                            22
                        }));
                    }
                    for _ in 0..70 {
                        g.fx.rig.step(16);
                    }
                }
                g.phase_ms = 2800;
            });
        }
        "tower1f" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                if width < 560 {
                    g.set_input_mode(p0nic::input::InputMode::Touch);
                }
                g.sim
                    .equip_active_artifact(p0nic::data::ActiveArtifactId::SudoRmRfTerminal);
                g.sim.active.macro_slot = Some(p0nic::data::HotfixMacroId::DockerComposeUp);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::RecurseProxy, 2);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::MemoryLeak, 2);
            });
            for _ in 0..45 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "tower2f_top" | "tower2f_3p" | "tower2f_3p_yaw" | "tower1f_3p" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                if scene == "tower1f_3p" && width < 560 {
                    g.set_input_mode(p0nic::input::InputMode::Touch);
                }
                if scene != "tower1f_3p" {
                    g.sim.enter_tower_floor(2, 0);
                }
                let (cx, cy) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = cx + Fixed::from_int(if scene == "tower1f_3p" { 0 } else { 110 });
                g.sim.player.y = cy + Fixed::from_int(if scene == "tower1f_3p" { -60 } else { 30 });
                g.sim.active.macro_slot = Some(p0nic::data::HotfixMacroId::HotfixShield);
            });
            if scene != "tower2f_top" {
                game.toggle_camera();
                let deg = match scene.as_str() {
                    "tower2f_3p_yaw" => 145,
                    "tower1f_3p" => 175,
                    _ => -25,
                };
                game.update(|g| g.fx.rig.turn(Fixed::from_int(deg)));
            }
            for _ in 0..75 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
            }
        }
        "arena_3p" => {
            enter_arena(&game);
            game.toggle_camera();
            for _ in 0..75 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
            }
        }
        "tower3f" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.sim.enter_tower_floor(3, 0);
                g.sim
                    .equip_active_artifact(p0nic::data::ActiveArtifactId::GitRevertHourglass);
                g.sim.active.macro_slot = Some(p0nic::data::HotfixMacroId::GitCherryPick);
                if let Some(rm) = g
                    .sim
                    .tower
                    .rooms
                    .iter()
                    .take(usize::from(g.sim.tower.room_count))
                    .find(|rm| matches!(rm.kind, p0nic::sim::RoomKind::CombatCubicles))
                {
                    let (cx, cy) = rm.center_world();
                    g.sim.player.x = cx;
                    g.sim.player.y = cy;
                }
            });
            for _ in 0..60 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
            }
        }
        "tower5f" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.sim.enter_tower_floor(5, 0);
                g.sim
                    .equip_active_artifact(p0nic::data::ActiveArtifactId::VoidProjector);
                g.sim.active.macro_slot = Some(p0nic::data::HotfixMacroId::SudoSu);
            });
            for _ in 0..50 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
            }
        }
        "tower_boss" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.sim.enter_tower_floor(4, 0);
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim
                    .equip_active_artifact(p0nic::data::ActiveArtifactId::CtrlZDice);
                g.sim.active.macro_slot = Some(p0nic::data::HotfixMacroId::Chmod777);
                if let Some(rm) = g
                    .sim
                    .tower
                    .rooms
                    .iter()
                    .take(usize::from(g.sim.tower.room_count))
                    .find(|rm| rm.kind == p0nic::sim::RoomKind::BossHall)
                {
                    let (cx, cy) = rm.center_world();
                    g.sim.player.x = cx;
                    g.sim.player.y = cy + Fixed::from_int(96);
                }
            });
            for _ in 0..140 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.sim.player.hp = g.sim.player.max_hp;
                });
            }
        }
        "tower_shop" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.sim.player.materials = 450;
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::RecurseProxy, 2);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::PointerBus, 2);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::GcBlackHole, 3);
            });
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
            game.interact_primary();
            game.update(|g| {
                if g.sim.offers.len() >= 4 {
                    g.sim.offers[0].kind = p0nic::sim::OfferKind::Middleware(
                        p0nic::data::MiddlewareId::HotReloadBeam,
                        2,
                    );
                    g.sim.offers[0].sold = false;
                    g.sim.offers[1].kind = p0nic::sim::OfferKind::ActiveArtifact(
                        p0nic::data::ActiveArtifactId::SudoRmRfTerminal,
                    );
                    g.sim.offers[1].sold = false;
                    g.sim.offers[2].kind = p0nic::sim::OfferKind::Middleware(
                        p0nic::data::MiddlewareId::EspressoPump,
                        2,
                    );
                    g.sim.offers[2].sold = false;
                    g.sim.offers[3].kind =
                        p0nic::sim::OfferKind::Item(p0nic::data::ItemId::WorksOnMyMachine, 2);
                    g.sim.offers[3].sold = false;
                }
            });
            game.tap_ring_slot(1);
            for _ in 0..24 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "codex_tech" | "codex_tech_p2" => {
            game.meta_ui().update(|s| {
                s.show(false);
                s.tab = 4;
                s.page = if scene == "codex_tech_p2" { 1 } else { 0 };
            });
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
            p0nic::view::menu::pin_card(0);
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "boss_collector_3d" | "boss_collector_intro" | "boss_nasdaq_3d" | "boss_404_3d" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                let floor = match scene.as_str() {
                    "boss_nasdaq_3d" => 5,
                    "boss_404_3d" => 6,
                    _ => 2,
                };
                g.sim.enter_tower_floor(floor, 0);
                let (cx, cy) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy - Fixed::from_int(70);
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                let bx = cx;
                let by = cy + Fixed::from_int(60);
                match scene.as_str() {
                    "boss_collector_3d" | "boss_collector_intro" => {
                        g.sim.debt.pct = 100;
                        g.sim.spawn_debt_collector();
                    }
                    "boss_nasdaq_3d" => {
                        g.sim.spawn_nasdaq_behemoth(bx, by);
                    }
                    _ => {
                        g.sim.spawn_undefined_404(bx, by);
                    }
                }
                if let Some(e) = g
                    .sim
                    .enemies
                    .iter_mut()
                    .find(|e| e.alive && e.boss_role != p0nic::sim::BossRole::Standard)
                {
                    e.x = bx;
                    e.y = by;
                    e.state = p0nic::sim::AiState::Chase;
                }
            });
            game.toggle_camera();
            for step in 0..75 {
                mock::advance_ms(16);
                app.tick();
                if step == 12 && scene != "boss_collector_intro" {
                    game.update(|g| {
                        g.skip_cine();
                    });
                }
                game.update(|g| {
                    g.sim.player.hp = g.sim.player.max_hp;
                    if let Some(e) = g
                        .sim
                        .enemies
                        .iter_mut()
                        .find(|e| e.alive && e.boss_role != p0nic::sim::BossRole::Standard)
                    {
                        let (cx, cy) = g.sim.tower.rooms[0].center_world();
                        e.x = cx;
                        e.y = cy + Fixed::from_int(60);
                    }
                });
            }
        }
        "boss_milkfrog_king_3d" | "boss_kun_3d" | "boss_lineup_3d" => {
            use p0nic::data::EnemyId;
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            let is_lineup = scene == "boss_lineup_3d";
            let is_kun = scene == "boss_kun_3d";
            game.update(|g| {
                g.skip_cine();
                g.sim.enter_tower_floor(2, 0);
                let (cx, cy) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy + Fixed::from_int(if is_lineup { 130 } else { 95 });
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.weapons.clear();
                g.sim.enemies.clear();
                g.sim.hazards.clear();
                g.sim.projectiles.clear();
                g.sim.boss_arena.clear_arena();
            });
            game.toggle_camera();
            for _ in 0..75 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                    g.sim.player.hp = g.sim.player.max_hp;
                    g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                });
            }
            game.update(|g| {
                let (cx, cy) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy + Fixed::from_int(if is_lineup { 130 } else { 95 });
                g.sim.enemies.clear();
                g.sim.hazards.clear();
                g.sim.projectiles.clear();
                let specs: &[(EnemyId, i32, i32, Fixed)] = if is_lineup {
                    &[
                        (EnemyId::MilkFrogKing, -155, -25, Fixed::PI * Fixed::HALF),
                        (EnemyId::KunIdol, -52, -25, Fixed::PI * Fixed::HALF),
                        (EnemyId::Tyrant, 55, -25, Fixed::PI * Fixed::HALF),
                        (EnemyId::Butcher, 160, -25, Fixed::PI * Fixed::HALF),
                    ]
                } else if is_kun {
                    &[
                        (EnemyId::KunIdol, -70, -20, Fixed::PI * Fixed::HALF),
                        (
                            EnemyId::KunIdol,
                            70,
                            -20,
                            Fixed::PI * Fixed::HALF + Fixed::from_ratio(5, 10),
                        ),
                    ]
                } else {
                    &[
                        (EnemyId::MilkFrogKing, -75, -20, Fixed::PI * Fixed::HALF),
                        (
                            EnemyId::MilkFrogKing,
                            75,
                            -20,
                            Fixed::PI * Fixed::HALF - Fixed::from_ratio(6, 10),
                        ),
                    ]
                };
                for (i, &(kind, dx, dy, face)) in specs.iter().enumerate() {
                    let uid = 9700 + i as u32;
                    g.sim.enemies.push(sim::Enemy {
                        uid,
                        kind,
                        x: cx + Fixed::from_int(dx),
                        y: cy + Fixed::from_int(dy),
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kb_vx: Fixed::ZERO,
                        kb_vy: Fixed::ZERO,
                        hp: kind.def().hp,
                        max_hp: kind.def().hp,
                        radius: kind.def().radius,
                        facing: face,
                        elite: false,
                        state: sim::AiState::Idle,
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
                        boss_role: sim::BossRole::Standard,
                        posture: Fixed::ZERO,
                        stagger_timer: Fixed::ZERO,
                        stagger_count: 0,
                        dps_window: Fixed::ZERO,
                        phase_invuln: Fixed::ZERO,
                        charge_combo: 0,
                        charge_total: 0,
                        prop_ambush: false,
                    });
                    if i == 0 {
                        g.sim.boss_uid = Some(uid);
                    }
                }
            });
            for _ in 0..3 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "cam_boss_framing" | "cam_boss_offscreen" => {
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            let boss_dx = if scene == "cam_boss_offscreen" {
                620
            } else {
                370
            };
            let boss_dy = if scene == "cam_boss_offscreen" {
                120
            } else {
                0
            };
            game.update(|g| {
                g.skip_cine();
                g.sim.enemies.clear();
                g.sim.hazards.clear();
                g.sim.player.x = Fixed::from_int(560);
                g.sim.player.y = Fixed::from_int(500);
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                let uid = 9001;
                let def = p0nic::data::EnemyId::Butcher.def();
                g.sim.enemies.push(sim::Enemy {
                    uid,
                    kind: p0nic::data::EnemyId::Butcher,
                    x: Fixed::from_int(560 + boss_dx),
                    y: Fixed::from_int(500 + boss_dy),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(5000),
                    max_hp: Fixed::from_int(5000),
                    radius: def.radius,
                    facing: Fixed::PI,
                    elite: false,
                    state: sim::AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::from_int(9),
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
                    boss_role: sim::BossRole::Standard,
                    posture: Fixed::ZERO,
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                g.sim.boss_uid = Some(uid);
            });
            for _ in 0..80 {
                game.update(|g| {
                    g.skip_cine();
                    g.sim.player.x = Fixed::from_int(560);
                    g.sim.player.y = Fixed::from_int(500);
                    g.sim.player.hp = g.sim.player.max_hp;
                    if let Some(b) = g
                        .sim
                        .enemies
                        .iter_mut()
                        .find(|e| e.alive && e.kind.def().boss)
                    {
                        b.x = Fixed::from_int(560 + boss_dx);
                        b.y = Fixed::from_int(500 + boss_dy);
                    }
                });
                mock::advance_ms(16);
                app.tick();
            }
        }
        "xform_new_sets_3d" => {
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.skip_cine();
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.player.facing = Fixed::PI * Fixed::HALF;
                g.sim.transformations = p0nic::data::TransformTag::ElementalAlch.bit()
                    | p0nic::data::TransformTag::VoidKernel.bit()
                    | p0nic::data::TransformTag::CrunchOverdrive.bit();
                g.transform_banner_tag = None;
                g.sim.enemies.clear();
            });
            game.toggle_camera();
            for _ in 0..20 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.transform_banner_tag = None;
                });
            }
        }
        "elements_3d" | "pause_ring" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.sim.enter_tower_floor(2, 0);
                let (cx, cy) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy - Fixed::from_int(70);
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                for mw in [
                    p0nic::data::MiddlewareId::RecurseProxy,
                    p0nic::data::MiddlewareId::EspressoPump,
                    p0nic::data::MiddlewareId::PointerBus,
                    p0nic::data::MiddlewareId::CryoPipe,
                    p0nic::data::MiddlewareId::FlameBarrel,
                ] {
                    g.sim.grant_middleware(mw, 2);
                }
                g.sim.active.macro_slot = Some(p0nic::data::HotfixMacroId::HotfixShield);
                g.sim
                    .equip_active_artifact(p0nic::data::ActiveArtifactId::CtrlZDice);
                use p0nic::sim::SurfaceKind;
                let spots = [
                    (SurfaceKind::Coffee, -110, 45),
                    (SurfaceKind::Oil, -35, 60),
                    (SurfaceKind::Cryo, 40, 60),
                    (SurfaceKind::BurningOil, 115, 45),
                    (SurfaceKind::SteamMist, -75, 115),
                    (SurfaceKind::IcedAmericano, 75, 115),
                ];
                for (kind, dx, dy) in spots {
                    g.sim.spawn_surface(
                        kind,
                        cx + Fixed::from_int(dx),
                        cy + Fixed::from_int(dy),
                        Fixed::from_int(36),
                    );
                }
                if let Some(p) = g.sim.world_props.patches.first_mut() {
                    p.shock_flash = Fixed::from_ratio(5, 10);
                }
            });
            game.toggle_camera();
            for step in 0..75 {
                mock::advance_ms(16);
                app.tick();
                if step == 12 {
                    game.update(|g| {
                        g.skip_cine();
                    });
                }
                game.update(|g| {
                    g.sim.player.hp = g.sim.player.max_hp;
                    if let Some(p) = g.sim.world_props.patches.first_mut() {
                        p.shock_flash = Fixed::from_ratio(5, 10);
                    }
                });
            }
            if scene == "pause_ring" {
                game.toggle_pause();
                game.tap_ring_slot(1);
                for _ in 0..8 {
                    mock::advance_ms(16);
                    app.tick();
                }
            }
        }
        "tower_conduit_2d" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.sim.enter_tower_floor(2, 0);
                let (cx, cy) = g.sim.tower.rooms[3].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy;
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
            });
            for _ in 0..35 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
            }
        }
        "b2_monolith_3d" | "b2_monolith_intro" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.skip_cine();
                g.sim.enter_tower_floor(7, 0);
                let boss_room = g
                    .sim
                    .tower
                    .rooms
                    .iter()
                    .position(|r| r.active && r.kind == p0nic::sim::RoomKind::BossHall)
                    .unwrap_or(6);
                let (cx, cy) = g.sim.tower.rooms[boss_room].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy + Fixed::from_int(170);
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.player.shield = Fixed::from_int(20);
                g.sim.player.max_shield = Fixed::from_int(20);
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                for kind in [
                    p0nic::sim::OfferKind::Weapon(p0nic::data::WeaponId::Fireball, 3),
                    p0nic::sim::OfferKind::Weapon(p0nic::data::WeaponId::ShortArrow, 3),
                ] {
                    let (px, py) = (g.sim.player.x, g.sim.player.y);
                    g.sim.spawn_pedestal(kind, px, py, 0, 0, false, false);
                    g.sim.interact_nearest_pedestal(false);
                }
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::HomingRouter, 3);
                g.sim.spawn_legacy_monolith(cx, cy - Fixed::from_int(40));
                if let Some(bi) =
                    g.sim.enemies.iter().position(|e| {
                        e.alive && e.boss_role == p0nic::sim::BossRole::LegacyMonolith
                    })
                {
                    g.sim.enemies[bi].state = p0nic::sim::AiState::Chase;
                    g.sim.enemies[bi].facing = Fixed::PI * Fixed::HALF;
                }
            });
            if scene == "b2_monolith_3d" {
                game.toggle_camera();
                for step in 0..90 {
                    mock::advance_ms(48);
                    app.tick();
                    if step == 4 || step == 12 {
                        game.update(|g| {
                            g.skip_cine();
                            g.transform_banner_tag = None;
                        });
                    }
                    game.update(|g| {
                        g.sim.player.hp = g.sim.player.max_hp;
                        g.sim.player.real_hp_lost_wave = Fixed::ZERO;
                    });
                }
            } else {
                for _ in 0..145 {
                    mock::advance_ms(16);
                    app.tick();
                    game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
                }
            }
        }
        "debt_locked_hud" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                g.sim.enter_tower_floor(3, 0);
                let (cx, cy) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy + Fixed::from_int(90);
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.debt.pct = 100;
                for kind in [
                    p0nic::sim::OfferKind::Weapon(p0nic::data::WeaponId::Fireball, 3),
                    p0nic::sim::OfferKind::Weapon(p0nic::data::WeaponId::ShortArrow, 3),
                ] {
                    let (px, py) = (g.sim.player.x, g.sim.player.y);
                    g.sim.spawn_pedestal(kind, px, py, 0, 0, false, false);
                    g.sim.interact_nearest_pedestal(false);
                }
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::CritCompiler, 3);
                let uid = g.sim.spawn_debt_collector();
                if let Some(bi) = g.sim.enemies.iter().position(|e| e.uid == uid) {
                    g.sim.enemies[bi].x = cx;
                    g.sim.enemies[bi].y = cy - Fixed::from_int(75);
                    g.sim.enemies[bi].state = p0nic::sim::AiState::Chase;
                }
                g.sim.boss_arena.locked_ring_slot = Some(1);
                g.sim.boss_arena.locked_slot_timer = Fixed::from_int(3);
            });
            for step in 0..75 {
                mock::advance_ms(32);
                app.tick();
                if step == 3 || step == 10 {
                    game.update(|g| {
                        g.skip_cine();
                        g.transform_banner_tag = None;
                    });
                }
                game.update(|g| {
                    g.sim.player.hp = g.sim.player.max_hp;
                    g.sim.debt.pct = 100;
                    g.sim.boss_arena.locked_ring_slot = Some(1);
                    g.sim.boss_arena.locked_slot_timer = Fixed::from_int(3);
                });
            }
        }
        "b2_rift_card" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                g.sim.enter_tower_floor(4, 0);
                g.sim.debt.pct = 18;
                g.sim.player.materials = 240;
                g.sim.oom_fusions_count = 2;
                let boss_room = g
                    .sim
                    .tower
                    .rooms
                    .iter()
                    .position(|r| r.active && r.kind == p0nic::sim::RoomKind::BossHall)
                    .unwrap_or(6);
                let (cx, cy) = g.sim.tower.rooms[boss_room].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy;
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
            });
            // Trigger boss hall, let BossIntro complete naturally, then clear cleanly to pop Angel Pantry + 3-branch 4F Glitch Rift!
            for _ in 0..260 {
                mock::advance_ms(20);
                app.tick();
                game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
            }
            game.update(|g| {
                g.sim.player.real_hp_lost_wave = Fixed::ZERO;
                g.sim.enemies.clear();
            });
            for _ in 0..4 {
                mock::advance_ms(20);
                app.tick();
            }
            game.update(|g| {
                g.sim.player.x = g.sim.tower.glitch_rift_x;
                g.sim.player.y = g.sim.tower.glitch_rift_y + Fixed::from_int(42);
            });
            for _ in 0..12 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "manual_aim_ghost_3d" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.sim.enter_tower_floor(2, 0);
                let (cx, cy) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy - Fixed::from_int(75);
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.player.facing = Fixed::PI * Fixed::HALF;
                g.sim.toggle_aim_mode();
                g.sim
                    .set_manual_aim(cx + Fixed::from_int(95), cy + Fixed::from_int(55));
                g.sim
                    .grant_hotfix_macro(p0nic::data::HotfixMacroId::GitCherryPick);
                g.sim.trigger_hotfix_macro();
            });
            game.toggle_camera();
            for step in 0..85 {
                mock::advance_ms(48);
                app.tick();
                if step == 8 {
                    game.update(|g| {
                        g.skip_cine();
                    });
                }
                game.update(|g| {
                    g.sim.player.hp = g.sim.player.max_hp;
                    g.sim.active.aim_mode = p0nic::sim::AimMode::Manual;
                    let (cx, cy) = g.sim.tower.rooms[0].center_world();
                    g.sim
                        .set_manual_aim(cx + Fixed::from_int(95), cy + Fixed::from_int(55));
                });
            }
        }
        "tainted_blueprint_hud" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            game.update(|g| {
                g.sim.meta.unlock_tainted(p0nic::data::CharacterId::Tank);
                g.selected_character = p0nic::data::CharacterId::Tank;
                g.selected_weapon = p0nic::data::WeaponId::Missile;
                g.selected_tainted = true;
            });
            game.start_run();
            for _ in 0..80 {
                mock::advance_ms(80);
                app.tick();
                game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
            }
            game.update(|g| {
                let sk = g
                    .sim
                    .world_props
                    .props
                    .iter()
                    .copied()
                    .find(|p| p.active && p.kind == p0nic::sim::PropKind::Shopkeeper);
                if let Some(sk) = sk {
                    for _ in 0..3 {
                        g.sim.hit_world_prop(
                            sk.x,
                            sk.y,
                            Fixed::from_int(30),
                            Fixed::from_int(10),
                            false,
                        );
                        for _ in 0..5 {
                            g.sim.step(
                                Fixed::from_ratio(1, 10),
                                MoveInput {
                                    x: Fixed::ZERO,
                                    y: Fixed::ZERO,
                                },
                            );
                        }
                    }
                }
                g.sim.blueprint_frags = 3;
            });
            for _ in 0..10 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
            }
        }
        "clocks" | "clocks_3d" => {
            use mirui::input::event::input::PhysicalKey;
            use p0nic::data::{EnemyId, WeaponId};
            let f = Fixed::from_int;
            game.set_mode(sim::RunMode::Classic);
            game.select_weapon(WeaponId::Missile);
            game.start_run();
            game.update(|g| {
                g.skip_cine();
                g.sim.player.facing = Fixed::PI * Fixed::HALF;
                if scene.ends_with("_3d") {
                    g.fx.rig.toggle(f(90));
                    for _ in 0..180 {
                        g.fx.rig.step(16);
                    }
                }
                // Spawn via real hazards to exercise scaled elite collision
                // radii, behaviour, telegraph and both presentation paths.
                g.sim.wave = 11;
                g.sim.wave_len = f(45);
                g.sim.weapons[0].cooldown = f(2);
                let row = if scene.ends_with("_3d") { 188 } else { 129 };
                for (kind, elite, x, y) in [
                    (EnemyId::CrossClock, false, -154, 92),
                    (EnemyId::SkewClock, false, 142, 115),
                    (EnemyId::Tank, false, -44, row),
                    (EnemyId::Tank, true, 54, row),
                    (EnemyId::Chaser, false, -110, -42),
                    (EnemyId::Chaser, true, 106, -42),
                ] {
                    g.sim.hazards.push(sim::Hazard {
                        x: g.sim.player.x + f(x),
                        y: g.sim.player.y + f(y),
                        radius: kind.def().radius,
                        delay: Fixed::ZERO,
                        total: FIXED_DT,
                        damage: Fixed::ZERO,
                        kind: sim::HazardKind::Spawn(kind, elite),
                        sky: None,
                        palm: false,
                        prop_ambush: false,
                    });
                }
                g.sim.step(
                    FIXED_DT,
                    MoveInput {
                        x: Fixed::ZERO,
                        y: Fixed::ZERO,
                    },
                );
                g.sim.drain_events().for_each(drop);
                for e in &mut g.sim.enemies {
                    e.state = sim::AiState::Idle;
                    e.attack_cd = if e.kind == EnemyId::CrossClock {
                        Fixed::from_ratio(4, 10)
                    } else {
                        Fixed::from_ratio(65, 100)
                    };
                }
                if width < 960 || height < 540 {
                    g.set_input_mode(p0nic::input::InputMode::Touch);
                } else {
                    g.on_key(PhysicalKey::ArrowRight, true, false);
                }
            });
        }
        "field_row" | "field_row_3d" | "field_column" | "field_column_3d" | "field_echo"
        | "field_echo_3d" | "field_relay" | "field_relay_3d" | "field_carrier"
        | "field_carrier_3d" => {
            use p0nic::data::EnemyId;
            let f = Fixed::from_int;
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            if scene.ends_with("_3d") {
                game.toggle_camera();
            }
            if width < 1000 {
                game.set_input_mode(p0nic::input::InputMode::Touch);
            }
            for _ in 0..100 {
                mock::advance_ms(24);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                });
            }
            // Let the actual scheduler issue each warning, including the
            // target UID, cover limits and stagger between old positions.
            game.update(|g| {
                g.skip_cine();
                let s = &mut g.sim;
                let (wave, time) = match scene.trim_end_matches("_3d") {
                    "field_column" => (14, 12),
                    "field_echo" => (16, 4),
                    "field_relay" => (13, 4),
                    "field_carrier" => (19, 4),
                    _ => (14, 4),
                };
                s.wave = wave;
                s.wave_time = f(time) - FIXED_DT;
                s.wave_len = p0nic::data::WAVES[(wave - 1) as usize].duration;
                s.enemies.clear();
                s.projectiles.clear();
                s.hazards.clear();
                for w in &mut s.weapons {
                    w.cooldown = f(8);
                }
                for (kind, x, y) in [
                    (EnemyId::Chaser, 875, 680),
                    (EnemyId::Runner, 742, 713),
                    (EnemyId::Shooter, 643, 585),
                    (EnemyId::Tank, 990, 570),
                ] {
                    s.hazards.push(sim::Hazard {
                        x: f(x),
                        y: f(y),
                        radius: kind.def().radius,
                        delay: FIXED_DT,
                        total: FIXED_DT,
                        damage: Fixed::ZERO,
                        kind: sim::HazardKind::Spawn(kind, false),
                        sky: None,
                        palm: false,
                        prop_ambush: false,
                    });
                }
                let (x, y) = match scene.trim_end_matches("_3d") {
                    "field_echo" => (665, 586),
                    "field_column" => (866, 500),
                    "field_relay" => (750, 566),
                    _ => (800, 572),
                };
                s.player.x = f(x);
                s.player.y = f(y);
                let stop = MoveInput {
                    x: Fixed::ZERO,
                    y: Fixed::ZERO,
                };
                s.step(FIXED_DT, stop);
                if wave == 16 {
                    for (x, y) in [(724, 548), (793, 540)] {
                        s.player.x = f(x);
                        s.player.y = f(y);
                        for _ in 0..29 {
                            s.step(FIXED_DT, stop);
                        }
                    }
                }
                assert!(s.field_cue().is_some());
                s.drain_events().for_each(drop);
                (s.player.x, s.player.y) = (f(800), f(475));
                s.player.facing = Fixed::PI / 2;
            });
        }
        "vfx_showcase" | "vfx_showcase_3d" => {
            let third_person = scene == "vfx_showcase_3d";
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            if third_person {
                game.toggle_camera();
            }
            for _ in 0..45 {
                mock::advance_ms(24);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                    g.sim.player.hp = g.sim.player.max_hp;
                });
            }
            game.update(|g| {
                g.skip_cine();
                g.sim.player.x = Fixed::from_int(800);
                g.sim.player.y = Fixed::from_int(520);
                g.sim.player.max_hp = Fixed::from_int(100);
                g.sim.player.hp = Fixed::from_int(74);
                g.sim.player.max_shield = Fixed::from_int(40);
                g.sim.player.shield = Fixed::from_int(28);
                g.sim.debt.pct = 42;
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                g.sim.enemies.clear();
                g.sim.projectiles.clear();
                for p in &mut g.sim.world_props.patches {
                    p.active = false;
                }
                for bh in &mut g.sim.black_holes {
                    bh.active = false;
                }

                // 1. BurningOil puddle with animated 4-frame dancing flames (lower-left).
                g.sim.spawn_surface(
                    p0nic::sim::SurfaceKind::BurningOil,
                    Fixed::from_int(665),
                    Fixed::from_int(560),
                    Fixed::from_int(64),
                );
                // 1b. Cryo frost puddle with twinkling 2px crystalline glints (front-left).
                g.sim.spawn_surface(
                    p0nic::sim::SurfaceKind::Cryo,
                    Fixed::from_int(755),
                    Fixed::from_int(595),
                    Fixed::from_int(56),
                );
                // 2. Electrified Coffee puddle with crackling multi-segment arcs (lower-right).
                g.sim.spawn_surface(
                    p0nic::sim::SurfaceKind::Coffee,
                    Fixed::from_int(940),
                    Fixed::from_int(555),
                    Fixed::from_int(60),
                );
                for p in &mut g.sim.world_props.patches {
                    if p.active && p.kind == p0nic::sim::SurfaceKind::Coffee {
                        p.shock_flash = Fixed::from_int(2);
                    }
                }
                // 3. GC Singularity Black Hole swirling accretion vortex (right-middle).
                g.sim.black_holes[0] = p0nic::sim::BlackHole {
                    active: true,
                    x: Fixed::from_int(935),
                    y: Fixed::from_int(445),
                    radius: Fixed::from_int(68),
                    life: Fixed::from_int(4),
                    damage: Fixed::from_int(20),
                    absorbed: 6,
                    origin_slot: p0nic::sim::NO_RING_SLOT,
                };
                // 4. Burning Tank (left), Chilled Tank (right), and pale Capybara (center-left)
                // showcasing 48-slot baked cool/warm shading + grounded silhouette rims!
                for (uid, kind, ex, ey, burn, chill) in [
                    (
                        7101u32,
                        p0nic::data::EnemyId::Tank,
                        700,
                        485,
                        Fixed::from_int(5),
                        Fixed::ZERO,
                    ),
                    (
                        7102u32,
                        p0nic::data::EnemyId::Tank,
                        895,
                        490,
                        Fixed::ZERO,
                        Fixed::from_int(5),
                    ),
                    (
                        7103u32,
                        p0nic::data::EnemyId::Capybara,
                        745,
                        520,
                        Fixed::ZERO,
                        Fixed::ZERO,
                    ),
                ] {
                    g.sim.enemies.push(sim::Enemy {
                        uid,
                        kind,
                        x: Fixed::from_int(ex),
                        y: Fixed::from_int(ey),
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kb_vx: Fixed::ZERO,
                        kb_vy: Fixed::ZERO,
                        hp: Fixed::from_int(500),
                        max_hp: Fixed::from_int(500),
                        radius: Fixed::from_int(22),
                        facing: Fixed::ZERO,
                        elite: false,
                        state: sim::AiState::Chase,
                        state_time: Fixed::ZERO,
                        attack_cd: Fixed::from_int(9),
                        hit_flash: Fixed::ZERO,
                        burn,
                        burn_dps: Fixed::from_int(1),
                        burn_slot: p0nic::sim::NO_RING_SLOT,
                        chill,
                        anim: Fixed::ZERO,
                        phase: 0,
                        dash_x: Fixed::ZERO,
                        dash_y: Fixed::ZERO,
                        alive: true,
                        boss_role: sim::BossRole::Standard,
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
                // Stage 4 staggered elemental explosions so we inspect multiple animation frames simultaneously!
                // (a) Fire explosion at late smoke-crown stage (t ≈ F4): triggered first and ticked 240ms.
                g.fx.ingest(&sim::SimEvent::Explosion {
                    x: Fixed::from_int(735),
                    y: Fixed::from_int(385),
                    radius: Fixed::from_int(74),
                    friendly: true,
                });
                // (b) Void OOM Supernova explosion at mid stage (t ≈ F3):
                g.fx.ingest(&sim::SimEvent::OomFusion {
                    x: Fixed::from_int(600),
                    y: Fixed::from_int(420),
                    absorbed: 12,
                });
                g.fx.tick(180);
                // (c) Fire explosion at peak mushroom fireball stage (t ≈ F2):
                g.fx.ingest(&sim::SimEvent::Explosion {
                    x: Fixed::from_int(815),
                    y: Fixed::from_int(410),
                    radius: Fixed::from_int(78),
                    friendly: true,
                });
                // (d) Cryo Shatter explosion (Cryo palette!) at F2:
                g.fx.ingest(&sim::SimEvent::SurfaceReaction {
                    kind: p0nic::sim::ElementReactionKind::CryoShatter,
                    x: Fixed::from_int(935),
                    y: Fixed::from_int(365),
                });
                g.fx.tick(96);
                // (e) Electric CoffeeShock explosion (Electric palette!) at fresh F1 + Enemy Death Poof!
                g.fx.ingest(&sim::SimEvent::SurfaceReaction {
                    kind: p0nic::sim::ElementReactionKind::CoffeeShock,
                    x: Fixed::from_int(1025),
                    y: Fixed::from_int(435),
                });
                g.fx.ingest(&sim::SimEvent::EnemyKilled {
                    uid: 7999,
                    kind: p0nic::data::EnemyId::Swarm,
                    x: Fixed::from_int(665),
                    y: Fixed::from_int(445),
                    boss: false,
                });
                // (f) Tapered wide crescent melee slash + crackling forked chain lightning + sparks!
                g.fx.ingest(&sim::SimEvent::MeleeSwing {
                    slot: 0,
                    weapon: p0nic::data::WeaponId::BalanceBlade,
                    x: Fixed::from_int(800),
                    y: Fixed::from_int(520),
                    aim: -Fixed::PI * Fixed::HALF,
                    arc: Fixed::from_ratio(22, 10),
                    thrust: false,
                });
                g.fx.ingest(&sim::SimEvent::Chain {
                    x0: Fixed::from_int(800),
                    y0: Fixed::from_int(515),
                    x1: Fixed::from_int(895),
                    y1: Fixed::from_int(490),
                    friendly: true,
                });
                g.fx.ingest(&sim::SimEvent::Chain {
                    x0: Fixed::from_int(895),
                    y0: Fixed::from_int(490),
                    x1: Fixed::from_int(940),
                    y1: Fixed::from_int(555),
                    friendly: true,
                });
                // (g) Spent brass shell casings & keycaps (some settled on floor, some bouncing mid-air)
                // + 2px dash footstep dust trailing behind the hero's heels!
                if let Some(pistol) = p0nic::data::WeaponId::ALL
                    .into_iter()
                    .find(|w| w.def().look == p0nic::data::WeaponLook::Pistol)
                {
                    for k in 0..4i32 {
                        g.fx.ingest(&sim::SimEvent::ShotFired {
                            x: Fixed::from_int(795 + k * 6),
                            y: Fixed::from_int(524),
                            weapon: if k == 2 {
                                p0nic::data::WeaponId::KeyboardWarrior
                            } else {
                                pistol
                            },
                            aim: -Fixed::PI * Fixed::HALF + Fixed::from_ratio(k - 1, 4),
                            slot: 0,
                        });
                        g.fx.tick(64);
                    }
                }
                let (bw, bh) = g.sim.world_bounds();
                g.fx.follow(
                    [Fixed::from_int(792), Fixed::ZERO, Fixed::from_int(526)],
                    [fixed(400.0), fixed(400.0)],
                    [bw, bh],
                    16,
                );
                g.fx.follow(
                    [Fixed::from_int(800), Fixed::ZERO, Fixed::from_int(520)],
                    [fixed(400.0), fixed(400.0)],
                    [bw, bh],
                    16,
                );
                g.fx.tick(48);
                let target = [Fixed::from_int(800), Fixed::ZERO, Fixed::from_int(475)];
                g.fx.follow(target, [fixed(400.0), fixed(400.0)], [bw, bh], 1000);
            });
            for _ in 0..2 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "audit_inbound" | "audit_volley" | "audit_volley_3d" | "audit_lock" | "audit_cleared" => {
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            if scene.ends_with("_3d") {
                game.toggle_camera();
            }
            for _ in 0..32 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                });
            }
            game.update(|g| {
                let s = &mut g.sim;
                s.enemies.clear();
                s.projectiles.clear();
                s.hazards.clear();
                s.add_tech_debt(100, false);
                if scene != "audit_inbound" {
                    let uid = s.spawn_debt_collector();
                    let boss = s.enemies.iter_mut().find(|e| e.uid == uid).unwrap();
                    let yaw = if scene.ends_with("_3d") {
                        g.fx.rig.yaw()
                    } else {
                        Fixed::ZERO
                    };
                    if scene.ends_with("_3d") {
                        boss.x = s.player.x + Fixed::from_int(210) * Fixed::sin_deg(yaw)
                            - Fixed::from_int(105) * Fixed::cos_deg(yaw);
                        boss.y = s.player.y
                            + Fixed::from_int(210) * Fixed::cos_deg(yaw)
                            + Fixed::from_int(105) * Fixed::sin_deg(yaw);
                    } else {
                        boss.x = s.player.x + Fixed::from_int(182);
                        boss.y = s.player.y + Fixed::from_int(40);
                    }
                    boss.state = sim::AiState::Chase;
                    s.boss_arena.gimmick_timer = Fixed::ZERO;
                    if scene == "audit_cleared" {
                        boss.hp = Fixed::ZERO;
                    }
                    s.player.invuln = Fixed::ZERO;
                    if scene == "audit_lock" {
                        s.player.max_hp = Fixed::from_int(100);
                        s.player.hp = s.player.max_hp;
                    }
                    s.weapons[0].cooldown = Fixed::from_int(2);
                    s.drain_events().for_each(drop);
                }
            });
            if scene == "audit_lock" {
                for _ in 0..47 {
                    mock::advance_ms(16);
                    app.tick();
                }
            }
        }
        "vfx_boss_auras" | "vfx_boss_auras_3d" => {
            let third_person = scene == "vfx_boss_auras_3d";
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            p0nic::settings::set_transform_cine(false);
            if third_person {
                game.toggle_camera();
            }
            for _ in 0..45 {
                mock::advance_ms(24);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                    g.sim.player.hp = g.sim.player.max_hp;
                });
            }
            game.update(|g| {
                g.skip_cine();
                g.sim.player.x = Fixed::from_int(800);
                g.sim.player.y = Fixed::from_int(550);
                g.sim.player.vx = Fixed::ZERO;
                g.sim.player.vy = Fixed::ZERO;
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                g.sim.enemies.clear();
                g.sim.projectiles.clear();
                g.sim.pickups.clear();
                for n in &mut g.sim.boss_arena.nodes {
                    n.active = false;
                }

                // 1. Player floor auras: Zen Capybara Lotus + Rollback Shield
                //    + Panic Dash velocity chevron afterimages + CherryGhost holographic prism!
                g.sim.transformations = p0nic::data::TransformTag::SlackHeal.bit();
                g.sim.active.rollback_shield_timer = Fixed::from_int(4);
                g.sim.active.cherry_ghost = p0nic::sim::CherryGhost {
                    active: true,
                    weapon: Some(p0nic::data::WeaponId::Missile),
                    tier: 3,
                    timer: Fixed::from_int(11),
                    cooldown: Fixed::from_int(2),
                };
                g.sim.dash.afterimages = [
                    (
                        Fixed::from_int(740),
                        Fixed::from_int(580),
                        Fixed::from_ratio(4, 10),
                    ),
                    (
                        Fixed::from_int(760),
                        Fixed::from_int(570),
                        Fixed::from_ratio(3, 10),
                    ),
                    (
                        Fixed::from_int(780),
                        Fixed::from_int(560),
                        Fixed::from_ratio(2, 10),
                    ),
                ];

                // 2. Staggered LegacyMonolith Boss with floor aura + Spell-Card circle strictly BELOW
                //    and crackling BSOD short-circuit lightning + glitch bars + cyan spark ABOVE!
                let boss_uid = 8801u32;
                g.sim.boss_uid = Some(boss_uid);
                g.sim.enemies.push(sim::Enemy {
                    uid: boss_uid,
                    kind: p0nic::data::EnemyId::Deadline,
                    x: Fixed::from_int(800),
                    y: Fixed::from_int(385),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(1800),
                    max_hp: Fixed::from_int(3000),
                    radius: Fixed::from_int(46),
                    facing: Fixed::PI * Fixed::HALF,
                    elite: false,
                    state: sim::AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::from_int(9),
                    hit_flash: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    burn_dps: Fixed::ZERO,
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::from_int(2),
                    phase: 1,
                    dash_x: Fixed::ZERO,
                    dash_y: Fixed::ZERO,
                    alive: true,
                    boss_role: sim::BossRole::LegacyMonolith,
                    posture: Fixed::from_int(100),
                    stagger_timer: Fixed::from_int(3),
                    stagger_count: 1,
                    dps_window: Fixed::from_int(3),
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                // Two DbShard emerald pylons streaming live energy tethers into LegacyMonolith!
                g.sim.boss_arena.nodes[0] = p0nic::sim::BossNode {
                    active: true,
                    kind: p0nic::sim::BossNodeKind::DbShard,
                    x: Fixed::from_int(660),
                    y: Fixed::from_int(425),
                    radius: Fixed::from_int(18),
                    hp: Fixed::from_int(160),
                    max_hp: Fixed::from_int(220),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
                g.sim.boss_arena.nodes[1] = p0nic::sim::BossNode {
                    active: true,
                    kind: p0nic::sim::BossNodeKind::DbShard,
                    x: Fixed::from_int(940),
                    y: Fixed::from_int(425),
                    radius: Fixed::from_int(18),
                    hp: Fixed::from_int(220),
                    max_hp: Fixed::from_int(220),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
                // Ground-plane spell-card magic circle under the Boss!
                g.fx.ingest(&sim::SimEvent::BossPhase {
                    kind: p0nic::data::EnemyId::Deadline,
                    phase: 1,
                });
                // 3. Crate & Health pickups with rarity ground rings + twinkling pixel sparkles!
                g.sim.pickups.push(p0nic::sim::Pickup {
                    x: Fixed::from_int(685),
                    y: Fixed::from_int(520),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kind: p0nic::sim::PickupKind::Crate,
                    value: 1,
                    age: Fixed::from_ratio(5, 10),
                    magnet: false,
                });
                g.sim.pickups.push(p0nic::sim::Pickup {
                    x: Fixed::from_int(915),
                    y: Fixed::from_int(520),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kind: p0nic::sim::PickupKind::Health,
                    value: 12,
                    age: Fixed::from_ratio(8, 10),
                    magnet: false,
                });
                // 4. Upgraded danmaku & tactical projectiles: Scale (5-seg crescent), Star, Kunai,
                //    BigOrb, Laser (with travelling plasma beads), Grenade (flickering fuse spark)!
                let make_proj = |x: i32,
                                 y: i32,
                                 vx: i32,
                                 vy: i32,
                                 r: i32,
                                 style: p0nic::sim::ProjStyle,
                                 from_player: bool| {
                    p0nic::sim::Projectile {
                        x: Fixed::from_int(x),
                        y: Fixed::from_int(y),
                        vx: Fixed::from_int(vx),
                        vy: Fixed::from_int(vy),
                        radius: Fixed::from_int(r),
                        damage: Fixed::from_int(18),
                        crit: false,
                        pierce_left: 0,
                        life: Fixed::from_int(3),
                        from_player,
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
                        ast: p0nic::sim::AstFlags::default(),
                        slot: 0,
                        recurse_depth: 0,
                        bounce_left: 0,
                        orbit_timer: Fixed::ZERO,
                        orbit_angle: Fixed::ZERO,
                    }
                };
                g.sim.projectiles.push(make_proj(
                    710,
                    440,
                    -80,
                    140,
                    10,
                    p0nic::sim::ProjStyle::Scale,
                    false,
                ));
                g.sim.projectiles.push(make_proj(
                    755,
                    435,
                    -40,
                    150,
                    9,
                    p0nic::sim::ProjStyle::Star,
                    false,
                ));
                g.sim.projectiles.push(make_proj(
                    845,
                    435,
                    40,
                    150,
                    9,
                    p0nic::sim::ProjStyle::Kunai,
                    false,
                ));
                g.sim.projectiles.push(make_proj(
                    890,
                    440,
                    90,
                    140,
                    11,
                    p0nic::sim::ProjStyle::BigOrb,
                    false,
                ));
                g.sim.projectiles.push(make_proj(
                    655,
                    475,
                    0,
                    420,
                    6,
                    p0nic::sim::ProjStyle::Laser,
                    false,
                ));
                g.sim.projectiles.push(make_proj(
                    945,
                    480,
                    -30,
                    80,
                    9,
                    p0nic::sim::ProjStyle::Grenade,
                    true,
                ));

                // 5. Crisp drop-shadow damage numbers (normal, golden crit with `+` glint)!
                g.fx.ingest(&sim::SimEvent::EnemyHit {
                    uid: boss_uid,
                    x: Fixed::from_int(775),
                    y: Fixed::from_int(365),
                    amount: Fixed::from_int(142),
                    crit: false,
                    weapon: None,
                });
                g.fx.ingest(&sim::SimEvent::EnemyHit {
                    uid: boss_uid,
                    x: Fixed::from_int(835),
                    y: Fixed::from_int(355),
                    amount: Fixed::from_int(988),
                    crit: true,
                    weapon: None,
                });
                g.fx.ingest(&sim::SimEvent::PlayerHealed {
                    amount: Fixed::from_int(24),
                });
                g.fx.tick(48);
                let target = [Fixed::from_int(800), Fixed::ZERO, Fixed::from_int(470)];
                let (bw, bh) = g.sim.world_bounds();
                g.fx.follow(target, [fixed(400.0), fixed(400.0)], [bw, bh], 1000);
            });
            for _ in 0..2 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                });
            }
        }
        "prod_outage_blackout" | "prod_outage_blackout_3d" => {
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.update(|g| {
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.add_shield(Fixed::from_int(20));
                g.sim.enemies.clear();
                let (bx, by) = (Fixed::from_int(860), Fixed::from_int(520));
                let uid = 9001u32;
                g.sim.enemies.push(sim::Enemy {
                    uid,
                    kind: p0nic::data::EnemyId::ProdOutage,
                    x: bx,
                    y: by,
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(1400),
                    max_hp: Fixed::from_int(2400),
                    radius: Fixed::from_int(48),
                    facing: Fixed::ZERO,
                    elite: false,
                    state: sim::AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::from_int(5),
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
                    boss_role: sim::BossRole::Standard,
                    posture: Fixed::from_int(40),
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                g.sim.boss_uid = Some(uid);
                g.sim.boss_arena.blackout = true;
                let racks = [
                    (
                        Fixed::from_int(600),
                        Fixed::from_int(560),
                        Fixed::from_ratio(9, 10),
                        Fixed::ZERO,
                    ),
                    (
                        Fixed::from_int(760),
                        Fixed::from_int(580),
                        Fixed::ZERO,
                        Fixed::ZERO,
                    ),
                    (
                        Fixed::from_int(920),
                        Fixed::from_int(560),
                        Fixed::from_ratio(3, 2),
                        Fixed::ONE,
                    ),
                ];
                for (i, (rx, ry, timer, aux)) in racks.into_iter().enumerate() {
                    g.sim.boss_arena.nodes[i] = sim::BossNode {
                        active: true,
                        kind: sim::BossNodeKind::ServerRack,
                        x: rx,
                        y: ry,
                        radius: Fixed::from_int(26),
                        hp: Fixed::from_int(999),
                        max_hp: Fixed::from_int(999),
                        timer,
                        aux,
                    };
                }
                g.sim.player.x = Fixed::from_int(740);
                g.sim.player.y = Fixed::from_int(430);
                g.sim.player.facing = Fixed::PI * Fixed::HALF;
                g.skip_cine();
            });
            if scene == "prod_outage_blackout_3d" {
                game.toggle_camera();
            }
            for step in 0..24 {
                mock::advance_ms(24);
                app.tick();
                if step == 4 {
                    game.update(|g| {
                        g.skip_cine();
                    });
                }
                game.update(|g| {
                    g.sim.boss_arena.blackout = true;
                    g.sim.boss_arena.nodes[0].timer = Fixed::from_ratio(9, 10);
                });
            }
        }
        "golem_laser_shadows" => {
            enter_arena(&game);
            game.update(|g| {
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.enemies.clear();
                let (bx, by) = (Fixed::from_int(800), Fixed::from_int(500));
                let uid = 9002u32;
                g.sim.enemies.push(sim::Enemy {
                    uid,
                    kind: p0nic::data::EnemyId::Golem,
                    x: bx,
                    y: by,
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(1500),
                    max_hp: Fixed::from_int(2600),
                    radius: Fixed::from_int(52),
                    facing: Fixed::ZERO,
                    elite: false,
                    state: sim::AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::from_int(5),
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
                    boss_role: sim::BossRole::Standard,
                    posture: Fixed::from_int(55),
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                g.sim.boss_uid = Some(uid);
                let pillars = [
                    (bx + Fixed::from_int(155), by + Fixed::from_int(78)),
                    (bx - Fixed::from_int(165), by + Fixed::from_int(60)),
                    (bx + Fixed::from_int(20), by - Fixed::from_int(155)),
                ];
                for (i, (px, py)) in pillars.into_iter().enumerate() {
                    g.sim.boss_arena.nodes[i] = sim::BossNode {
                        active: true,
                        kind: sim::BossNodeKind::StonePillar,
                        x: px,
                        y: py,
                        radius: Fixed::from_int(34),
                        hp: Fixed::from_int(999),
                        max_hp: Fixed::from_int(999),
                        timer: Fixed::ZERO,
                        aux: Fixed::ZERO,
                    };
                }
                g.sim.boss_arena.laser_uid = Some(uid);
                g.sim.boss_arena.laser = sim::BossLaser {
                    active: true,
                    origin_x: bx,
                    origin_y: by,
                    angle: Fixed::from_ratio(46, 100),
                    angular_vel: Fixed::from_ratio(4, 10),
                    charge_timer: Fixed::ZERO,
                    active_timer: Fixed::from_int(5),
                    length: Fixed::from_int(860),
                    width: Fixed::from_int(22),
                    tick_cd: Fixed::from_int(5),
                    oscillate: false,
                    half_time: Fixed::ZERO,
                };
                g.sim.player.x = bx - Fixed::from_int(235);
                g.sim.player.y = by + Fixed::from_int(92);
                g.skip_cine();
            });
            for step in 0..20 {
                mock::advance_ms(20);
                app.tick();
                if step == 4 {
                    game.update(|g| {
                        g.skip_cine();
                    });
                }
                game.update(|g| {
                    g.sim.boss_arena.laser.active = true;
                    g.sim.boss_arena.laser.charge_timer = Fixed::ZERO;
                    g.sim.boss_arena.laser.active_timer = Fixed::from_int(5);
                    g.sim.boss_arena.laser.angle = Fixed::from_ratio(46, 100);
                });
            }
        }
        "shop_refactor_bench" => {
            enter_arena(&game);
            advance_to_phase(&mut app, &game, Phase::LevelUp);
            game.choose_upgrade(0);
            game.update(|g| {
                g.sim.player.materials = 180;
                g.sim.debt.pct = 65;
                g.sim.items.push(sim::ItemInst {
                    def: p0nic::data::ItemId::CatOkr,
                    tier: 1,
                });
                g.sim.items.push(sim::ItemInst {
                    def: p0nic::data::ItemId::CatWeeklyReport,
                    tier: 1,
                });
                g.sim.items.push(sim::ItemInst {
                    def: p0nic::data::ItemId::CatStandup,
                    tier: 1,
                });
                g.sim.items.push(sim::ItemInst {
                    def: p0nic::data::ItemId::Overclock,
                    tier: 2,
                });
            });
            game.buy_clearance_box();
            for _ in 0..16 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "pantry_coffee_top" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                let pantry = (0..usize::from(g.sim.tower.room_count))
                    .find(|&i| g.sim.tower.rooms[i].kind == p0nic::sim::RoomKind::CombatPantry)
                    .unwrap_or(1);
                let (cx, cy) = g.sim.tower.rooms[pantry].center_world();
                g.sim.tower.rooms[pantry].cleared = true;
                g.sim.tower.rooms[pantry].entered = true;
                g.sim.player.x = cx + Fixed::from_int(30);
                g.sim.player.y = cy;
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                // Smash both CoffeeMachines in CombatPantry — exact repro of user screenshot!
                let machines: Vec<(Fixed, Fixed)> = g
                    .sim
                    .world_props
                    .props
                    .iter()
                    .filter(|p| p.active && p.kind == p0nic::sim::PropKind::CoffeeMachine)
                    .map(|p| (p.x, p.y))
                    .collect();
                for (mx, my) in machines {
                    g.sim
                        .hit_world_prop(mx, my, Fixed::from_int(28), Fixed::from_int(200), true);
                }
                g.skip_cine();
            });
            for _ in 0..24 {
                mock::advance_ms(20);
                app.tick();
            }
        }
        "char_select_tainted" => {
            game.confirm();
            game.update(|g| {
                g.sim.meta.tainted_unlocked |= 1u32 << (p0nic::data::CharacterId::Assassin as u8);
                g.select_character(p0nic::data::CharacterId::Assassin);
                g.set_tainted(true);
            });
            for _ in 0..8 {
                mock::advance_ms(24);
                app.tick();
            }
        }
        "mobile_touch_hud" => {
            enter_arena(&game);
            game.update(|g| {
                g.input_mode = p0nic::input::InputMode::Touch;
                g.sim
                    .equip_active_artifact(p0nic::data::ActiveArtifactId::RollbackShield);
                g.sim.active.charge = g.sim.active.max_charge;
                g.sim.active.macro_slot = Some(p0nic::data::HotfixMacroId::ALL[0]);
                g.skip_cine();
            });
            for _ in 0..12 {
                mock::advance_ms(24);
                app.tick();
            }
        }
        "mobile_boss_hud" => {
            enter_arena(&game);
            game.update(|g| {
                g.sim.player.max_hp = Fixed::from_int(120);
                g.sim.player.hp = Fixed::from_int(96);
                g.sim.add_shield(Fixed::from_int(20));
                g.sim.debt.pct = 55;
                g.sim.enemies.clear();
                let uid = 9003u32;
                g.sim.enemies.push(sim::Enemy {
                    uid,
                    kind: p0nic::data::EnemyId::TheDeadline,
                    x: Fixed::from_int(860),
                    y: Fixed::from_int(480),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(1800),
                    max_hp: Fixed::from_int(2200),
                    radius: Fixed::from_int(48),
                    facing: Fixed::ZERO,
                    elite: false,
                    state: sim::AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::from_int(5),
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
                    boss_role: sim::BossRole::Standard,
                    posture: Fixed::from_int(62),
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                g.sim.boss_uid = Some(uid);
                g.skip_cine();
            });
            for step in 0..24 {
                mock::advance_ms(24);
                app.tick();
                if step == 4 {
                    game.update(|g| {
                        g.skip_cine();
                    });
                }
            }
        }
        "xform_cat_3d" => {
            enter_arena(&game);
            game.toggle_camera();
            game.update(|g| {
                g.sim.enemies.clear();
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.player.facing = Fixed::from_int(-65) * Fixed::PI / Fixed::from_int(180);
                g.sim.transformations = p0nic::data::TransformTag::MemeCat.bit();
                g.skip_cine();
            });
            for _ in 0..36 {
                mock::advance_ms(20);
                app.tick();
                game.update(|g| {
                    g.sim.enemies.clear();
                    g.sim.transformations = p0nic::data::TransformTag::MemeCat.bit();
                    g.skip_cine();
                });
            }
        }
        "xform_mech_3d" => {
            enter_arena(&game);
            game.toggle_camera();
            game.update(|g| {
                g.sim.enemies.clear();
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.player.facing = Fixed::from_int(-65) * Fixed::PI / Fixed::from_int(180);
                g.sim.transformations = p0nic::data::TransformTag::HardwareOps.bit();
                g.skip_cine();
            });
            for _ in 0..36 {
                mock::advance_ms(20);
                app.tick();
                game.update(|g| {
                    g.sim.enemies.clear();
                    g.sim.transformations = p0nic::data::TransformTag::HardwareOps.bit();
                    g.skip_cine();
                });
            }
        }
        "xform_capy_3d" => {
            enter_arena(&game);
            game.toggle_camera();
            game.update(|g| {
                g.sim.enemies.clear();
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.player.facing = Fixed::from_int(-65) * Fixed::PI / Fixed::from_int(180);
                g.sim.transformations = p0nic::data::TransformTag::SlackHeal.bit();
                g.skip_cine();
            });
            for _ in 0..36 {
                mock::advance_ms(20);
                app.tick();
                game.update(|g| {
                    g.sim.enemies.clear();
                    g.sim.transformations = p0nic::data::TransformTag::SlackHeal.bit();
                    g.skip_cine();
                });
            }
        }
        "tower_pedestal_card" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.toggle_camera();
            game.update(|g| {
                g.sim.tower = p0nic::sim::tower::TowerState::generate_with_layout(2, 0, 4, false);
                g.sim.world_props.clear();
                let (ax, ay) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = ax;
                g.sim.player.y = ay - Fixed::from_int(72);
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.player.materials = 120;
                g.sim.spawn_pedestal(
                    p0nic::sim::OfferKind::Middleware(p0nic::data::MiddlewareId::RecurseProxy, 3),
                    ax + Fixed::from_int(26),
                    ay - Fixed::from_int(92),
                    85,
                    0,
                    false,
                    false,
                );
                g.skip_cine();
            });
            for _ in 0..40 {
                mock::advance_ms(20);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                });
            }
        }
        "steam_hero" => {
            // Iconic B2 Core Prod DB 3D Boss showdown with realistic endgame stats,
            // layered 3D transformation armor & closed-loop 6-ring circuit.
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.skip_cine();
                g.sim.enter_tower_floor(7, 0);
                let boss_room = g
                    .sim
                    .tower
                    .rooms
                    .iter()
                    .position(|r| r.active && r.kind == p0nic::sim::RoomKind::BossHall)
                    .unwrap_or(6);
                let (cx, cy) = g.sim.tower.rooms[boss_room].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy + Fixed::from_int(168);
                g.sim.player.max_hp = Fixed::from_int(140);
                g.sim.player.hp = Fixed::from_int(140);
                g.sim.player.shield = Fixed::from_int(20);
                g.sim.player.max_shield = Fixed::from_int(20);
                g.sim.player.level = 12;
                g.sim.player.xp = 4;
                g.sim.player.materials = 268;
                g.sim.kills = 247;
                g.sim.debt.pct = 26;
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                for kind in [
                    p0nic::sim::OfferKind::Weapon(p0nic::data::WeaponId::Fireball, 4),
                    p0nic::sim::OfferKind::Weapon(p0nic::data::WeaponId::ShortArrow, 3),
                ] {
                    let (px, py) = (g.sim.player.x, g.sim.player.y);
                    g.sim.spawn_pedestal(kind, px, py, 0, 0, false, false);
                    g.sim.interact_nearest_pedestal(false);
                }
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::RecurseProxy, 4);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::HomingRouter, 3);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::PointerBus, 3);
                g.sim.transformations = p0nic::data::TransformTag::HardwareOps.bit()
                    | p0nic::data::TransformTag::AiCode.bit();
                g.sim.spawn_legacy_monolith(cx, cy - Fixed::from_int(40));
                if let Some(bi) =
                    g.sim.enemies.iter().position(|e| {
                        e.alive && e.boss_role == p0nic::sim::BossRole::LegacyMonolith
                    })
                {
                    g.sim.enemies[bi].state = p0nic::sim::AiState::Chase;
                    g.sim.enemies[bi].facing = Fixed::PI * Fixed::HALF;
                }
                g.toasts = Default::default();
            });
            game.toggle_camera();
            for step in 0..90 {
                mock::advance_ms(48);
                app.tick();
                if step == 4 || step == 12 {
                    game.update(|g| {
                        g.skip_cine();
                        g.transform_banner_tag = None;
                    });
                }
                game.update(|g| {
                    g.sim.player.max_hp = Fixed::from_int(140);
                    g.sim.player.hp = Fixed::from_int(128);
                    g.sim.player.shield = Fixed::from_int(18);
                    g.sim.player.real_hp_lost_wave = Fixed::ZERO;
                    g.sim.transformations = p0nic::data::TransformTag::HardwareOps.bit()
                        | p0nic::data::TransformTag::AiCode.bit();
                    g.transform_banner_tag = None;
                    g.toasts = Default::default();
                });
            }
        }
        "steam_tower_3d" => {
            // 3D Tower exploration inside a real furnished big-tech office room with
            // clustered glowing workstations, laser vault gate, background wall murals,
            // and a live 3D pedestal hover card.
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.toggle_camera();
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.skip_cine();
                g.sim.enter_tower_floor(2, 0);
                let rm = g
                    .sim
                    .tower
                    .rooms
                    .iter()
                    .take(usize::from(g.sim.tower.room_count))
                    .find(|rm| rm.kind == p0nic::sim::RoomKind::CombatCubicles)
                    .copied()
                    .unwrap_or(g.sim.tower.rooms[0]);
                let rid = usize::from(rm.id);
                g.sim.tower.rooms[rid].cleared = true;
                g.sim.tower.rooms[rid].discovered = true;
                g.sim.tower.rooms[rid].entered = true;
                g.sim.tower.rooms[rid].combat_waves_left = 0;
                g.sim.tower.current_room = rm.id;
                g.sim.tower.active_combat_room = None;
                g.sim.enemies.clear();
                let (cx, cy) = rm.center_world();
                g.sim.player.x = cx - Fixed::from_int(22);
                g.sim.player.y = cy + Fixed::from_int(38);
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                g.sim.player.max_hp = Fixed::from_int(120);
                g.sim.player.hp = Fixed::from_int(104);
                g.sim.player.shield = Fixed::from_int(16);
                g.sim.player.max_shield = Fixed::from_int(20);
                g.sim.player.level = 6;
                g.sim.player.xp = 4;
                g.sim.player.materials = 145;
                g.sim.kills = 86;
                g.sim.debt.pct = 18;
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::EspressoPump, 2);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::PointerBus, 2);
                g.sim.spawn_pedestal(
                    p0nic::sim::OfferKind::Middleware(p0nic::data::MiddlewareId::RecurseProxy, 3),
                    cx + Fixed::from_int(18),
                    cy + Fixed::from_int(12),
                    85,
                    rm.id,
                    false,
                    false,
                );
                g.toasts = Default::default();
            });
            for _ in 0..46 {
                mock::advance_ms(20);
                app.tick();
                game.update(|g| {
                    g.sim.player.max_hp = Fixed::from_int(120);
                    g.sim.player.hp = Fixed::from_int(104);
                    g.skip_cine();
                    g.transform_banner_tag = None;
                    g.toasts = Default::default();
                });
            }
        }
        "steam_elements" => {
            // Live 3D combat in the full clustered open-plan office: layered 3-piece
            // 3D transformation armor, electrified coffee + burning oil + cryo mist,
            // glowing workstation islands, and a candid mixed office horde mid-clash.
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            game.toggle_camera();
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.skip_cine();
                g.sim.wave_time = Fixed::from_int(14);
                let cx = p0nic::sim::ARENA_W * Fixed::HALF;
                let cy = p0nic::sim::ARENA_H * Fixed::HALF;
                g.sim.player.x = cx - Fixed::from_int(8);
                g.sim.player.y = cy + Fixed::from_int(12);
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                g.sim.player.max_hp = Fixed::from_int(130);
                g.sim.player.hp = Fixed::from_int(116);
                g.sim.player.shield = Fixed::from_int(20);
                g.sim.player.max_shield = Fixed::from_int(20);
                g.sim.player.level = 9;
                g.sim.player.xp = 4;
                g.sim.player.materials = 192;
                g.sim.kills = 154;
                g.sim.debt.pct = 38;
                for kind in [
                    p0nic::sim::OfferKind::Weapon(p0nic::data::WeaponId::Fireball, 3),
                    p0nic::sim::OfferKind::Weapon(p0nic::data::WeaponId::Shock, 3),
                ] {
                    let (px, py) = (g.sim.player.x, g.sim.player.y);
                    g.sim.spawn_pedestal(kind, px, py, 0, 0, false, false);
                    g.sim.interact_nearest_pedestal(false);
                }
                for mw in [
                    p0nic::data::MiddlewareId::RecurseProxy,
                    p0nic::data::MiddlewareId::EspressoPump,
                    p0nic::data::MiddlewareId::CryoPipe,
                ] {
                    g.sim.grant_middleware(mw, 3);
                }
                g.sim.transformations = p0nic::data::TransformTag::HardwareOps.bit()
                    | p0nic::data::TransformTag::MemeCat.bit();
                g.sim
                    .world_props
                    .patches
                    .iter_mut()
                    .for_each(|p| p.active = false);
                g.sim.spawn_surface(
                    p0nic::sim::SurfaceKind::BurningOil,
                    cx - Fixed::from_int(104),
                    cy - Fixed::from_int(86),
                    Fixed::from_int(56),
                );
                g.sim.spawn_surface(
                    p0nic::sim::SurfaceKind::Coffee,
                    cx + Fixed::from_int(92),
                    cy - Fixed::from_int(74),
                    Fixed::from_int(60),
                );
                g.sim.spawn_surface(
                    p0nic::sim::SurfaceKind::Cryo,
                    cx - Fixed::from_int(12),
                    cy - Fixed::from_int(148),
                    Fixed::from_int(58),
                );
                if let Some(p) = g
                    .sim
                    .world_props
                    .patches
                    .iter_mut()
                    .find(|p| p.active && p.kind == p0nic::sim::SurfaceKind::Coffee)
                {
                    p.shock_flash = Fixed::ONE;
                }
                // Candid mixed office encounter weaving around the workstation islands.
                g.sim.enemies.clear();
                for (uid, kind, dx, dy, ang, laugh) in [
                    (
                        8101u32,
                        p0nic::data::EnemyId::MilkFrog,
                        -102,
                        -114,
                        Fixed::from_ratio(11, 10),
                        false,
                    ),
                    (
                        8102u32,
                        p0nic::data::EnemyId::Hakimi,
                        84,
                        -124,
                        Fixed::from_ratio(22, 10),
                        false,
                    ),
                    (
                        8103u32,
                        p0nic::data::EnemyId::MilkFrog,
                        86,
                        -46,
                        Fixed::from_ratio(25, 10),
                        true,
                    ),
                    (
                        8104u32,
                        p0nic::data::EnemyId::Runner,
                        -148,
                        -56,
                        Fixed::from_ratio(4, 10),
                        false,
                    ),
                    (
                        8105u32,
                        p0nic::data::EnemyId::Shooter,
                        18,
                        -180,
                        Fixed::PI * Fixed::HALF,
                        false,
                    ),
                ] {
                    let def = kind.def();
                    g.sim.enemies.push(sim::Enemy {
                        uid,
                        kind,
                        x: cx + Fixed::from_int(dx),
                        y: cy + Fixed::from_int(dy),
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kb_vx: Fixed::ZERO,
                        kb_vy: Fixed::ZERO,
                        hp: def.hp * Fixed::from_int(6),
                        max_hp: def.hp * Fixed::from_int(6),
                        radius: def.radius,
                        facing: ang,
                        elite: false,
                        state: if laugh {
                            sim::AiState::Laugh
                        } else {
                            sim::AiState::Chase
                        },
                        state_time: Fixed::from_ratio(2, 10),
                        attack_cd: Fixed::from_int(3),
                        hit_flash: Fixed::ZERO,
                        burn: if uid == 8104 {
                            Fixed::from_int(2)
                        } else {
                            Fixed::ZERO
                        },
                        burn_dps: Fixed::from_int(3),
                        burn_slot: p0nic::sim::NO_RING_SLOT,
                        chill: if uid == 8102 {
                            Fixed::from_int(2)
                        } else {
                            Fixed::ZERO
                        },
                        anim: Fixed::from_ratio((uid % 5) as i32, 3),
                        phase: 0,
                        dash_x: Fixed::ZERO,
                        dash_y: Fixed::ZERO,
                        alive: true,
                        boss_role: sim::BossRole::Standard,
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
                g.toasts = Default::default();
            });
            // Advance clock past wave-start banner fade before stepping combat.
            mock::advance_ms(3200);
            for step in 0..34 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.sim.player.max_hp = Fixed::from_int(130);
                    g.sim.player.hp = Fixed::from_int(116);
                    g.sim.transformations = p0nic::data::TransformTag::HardwareOps.bit()
                        | p0nic::data::TransformTag::MemeCat.bit();
                    g.transform_banner_tag = None;
                    g.skip_cine();
                    g.toasts = Default::default();
                    if step == 30
                        && let Some(p) = g
                            .sim
                            .world_props
                            .patches
                            .iter_mut()
                            .find(|p| p.active && p.kind == p0nic::sim::SurfaceKind::Coffee)
                    {
                        p.shock_flash = Fixed::ONE;
                    }
                });
            }
        }
        "steam_boss404" => {
            // 404 Void 3D Boss fight in the real 404 BossHall with pixel-tear scanlines,
            // layered Singularity + VoidKernel armor, and zero obstructing toast banners.
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.toggle_camera();
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.sim.enter_tower_floor(6, 0);
                let boss_room = g
                    .sim
                    .tower
                    .rooms
                    .iter()
                    .position(|r| r.active && r.kind == p0nic::sim::RoomKind::BossHall)
                    .unwrap_or(6);
                let (cx, cy) = g.sim.tower.rooms[boss_room].center_world();
                g.sim.tower.current_room = boss_room as u8;
                g.sim.player.x = cx;
                g.sim.player.y = cy + Fixed::from_int(112);
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                g.sim.player.max_hp = Fixed::from_int(120);
                g.sim.player.hp = Fixed::from_int(94);
                g.sim.player.shield = Fixed::from_int(14);
                g.sim.player.max_shield = Fixed::from_int(20);
                g.sim.player.level = 11;
                g.sim.player.xp = 4;
                g.sim.player.materials = 215;
                g.sim.kills = 208;
                g.sim.debt.pct = 64;
                for kind in [
                    p0nic::sim::OfferKind::Weapon(p0nic::data::WeaponId::Missile, 4),
                    p0nic::sim::OfferKind::Weapon(p0nic::data::WeaponId::Shock, 3),
                ] {
                    let (px, py) = (g.sim.player.x, g.sim.player.y);
                    g.sim
                        .spawn_pedestal(kind, px, py, 0, boss_room as u8, false, false);
                    g.sim.interact_nearest_pedestal(false);
                }
                for mw in [
                    p0nic::data::MiddlewareId::RecurseProxy,
                    p0nic::data::MiddlewareId::PointerBus,
                    p0nic::data::MiddlewareId::MemoryLeak,
                ] {
                    g.sim.grant_middleware(mw, 3);
                }
                g.sim.transformations = p0nic::data::TransformTag::AiCode.bit()
                    | p0nic::data::TransformTag::VoidKernel.bit();
                g.sim.spawn_undefined_404(cx, cy - Fixed::from_int(52));
                g.toasts = Default::default();
                g.skip_cine();
            });
            for _ in 0..42 {
                mock::advance_ms(20);
                app.tick();
                game.update(|g| {
                    g.sim.player.max_hp = Fixed::from_int(120);
                    g.sim.player.hp = Fixed::from_int(94);
                    g.sim.transformations = p0nic::data::TransformTag::AiCode.bit()
                        | p0nic::data::TransformTag::VoidKernel.bit();
                    g.transform_banner_tag = None;
                    g.toasts = Default::default();
                    g.skip_cine();
                });
            }
        }
        "shop_synergy_pills" => {
            enter_arena(&game);
            advance_to_phase(&mut app, &game, Phase::LevelUp);
            game.choose_upgrade(0);
            game.update(|g| {
                g.sim.player.materials = 240;
                g.sim.debt.pct = 45;
                g.sim.items.push(sim::ItemInst {
                    def: p0nic::data::ItemId::MemLeak,
                    tier: 2,
                });
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::RecurseProxy, 3);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::PointerBus, 3);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::MemoryLeak, 4);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::EventLoop, 3);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::GcBlackHole, 4);
            });
            game.tap_ring_slot(1);
            for _ in 0..16 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "shop_v2_idle" | "shop_v2_hover_ring" | "shop_v2_hover_wb" => {
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.update(|g| {
                g.sim.wave = 3;
                g.sim.phase = Phase::Shop;
                g.sim.player.materials = 500;
                g.sim.debt.pct = 42;
                g.sim.weapons.clear();
                g.sim.offers.clear();
                for (w, t) in [
                    (p0nic::data::WeaponId::ShortClub, 2),
                    (p0nic::data::WeaponId::Missile, 2),
                    (p0nic::data::WeaponId::Shock, 1),
                ] {
                    g.sim.offers.push(sim::Offer {
                        kind: sim::OfferKind::Weapon(w, t),
                        price: 0,
                        locked: false,
                        sold: false,
                    });
                }
                g.sim.buy(0);
                g.sim.buy(1);
                g.sim.buy(2);
                g.sim.player.materials = 185;
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::RecurseProxy, 3);
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::EventLoop, 2);
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::EspressoPump, 2);
                let items = [
                    (p0nic::data::ItemId::LifeStone, 1),
                    (p0nic::data::ItemId::MemLeak, 2),
                    (p0nic::data::ItemId::Overclock, 2),
                    (p0nic::data::ItemId::Slacking, 3),
                    (p0nic::data::ItemId::SpeedRing, 1),
                    (p0nic::data::ItemId::DamageRing, 2),
                    (p0nic::data::ItemId::StackOverflow, 3),
                    (p0nic::data::ItemId::PiePromise, 2),
                    (p0nic::data::ItemId::CritRing, 1),
                    (p0nic::data::ItemId::Breakpoint, 4),
                ];
                for (id, t) in items {
                    g.sim.items.push(sim::ItemInst { def: id, tier: t });
                }
                g.sim.compile_ring();
                g.sim.offers.clear();
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Weapon(p0nic::data::WeaponId::ShortClub, 2),
                    price: 55,
                    locked: false,
                    sold: false,
                });
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Middleware(p0nic::data::MiddlewareId::HomingRouter, 3),
                    price: 108,
                    locked: true,
                    sold: false,
                });
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Item(p0nic::data::ItemId::UndoCtrlZ, 2),
                    price: 42,
                    locked: false,
                    sold: false,
                });
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::ActiveArtifact(
                        p0nic::data::ActiveArtifactId::GitRevertHourglass,
                    ),
                    price: 260,
                    locked: false,
                    sold: false,
                });
                g.focus_index = 5;
                g.selected_ring_slot = None;
                g.selected_item_index = None;
            });
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
            match scene.as_str() {
                "shop_v2_hover_ring" => {
                    game.set_shop_tab(1);
                    game.set_shop_hover(Some(p0nic::ui::circuit::RING_FOCUS_BASE + 3));
                    game.bump_ui_revision();
                }
                "shop_v2_hover_wb" => {
                    game.set_shop_tab(0);
                    game.set_shop_hover(Some(p0nic::ui::shop::SHOP_FOCUS_MERGE));
                    game.bump_ui_revision();
                }
                _ => {
                    game.set_shop_tab(0);
                    game.clear_shop_hover();
                }
            }
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "shop_v2_empty_items" => {
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.update(|g| {
                g.sim.wave = 1;
                g.sim.phase = Phase::Shop;
                g.sim.player.materials = 45;
                g.sim.debt.pct = 0;
                g.sim.items.clear();
                g.sim.compile_ring();
                g.focus_index = 5;
                g.selected_ring_slot = None;
                g.selected_item_index = None;
            });
            game.clear_shop_hover();
            for _ in 0..10 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "shop_ring_inspect" => {
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.update(|g| {
                g.sim.wave = 3;
                g.sim.phase = Phase::Shop;
                g.sim.player.materials = 500;
                g.sim.debt.pct = 42;
                g.sim.weapons.clear();
                g.sim.offers.clear();
                for (w, t) in [
                    (p0nic::data::WeaponId::ShortClub, 2),
                    (p0nic::data::WeaponId::Missile, 2),
                    (p0nic::data::WeaponId::Shock, 1),
                ] {
                    g.sim.offers.push(sim::Offer {
                        kind: sim::OfferKind::Weapon(w, t),
                        price: 0,
                        locked: false,
                        sold: false,
                    });
                }
                g.sim.buy(0);
                g.sim.buy(1);
                g.sim.buy(2);
                g.sim.player.materials = 185;
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::RecurseProxy, 3);
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::EventLoop, 2);
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::EspressoPump, 2);
                let items = [
                    (p0nic::data::ItemId::LifeStone, 1),
                    (p0nic::data::ItemId::MemLeak, 2),
                    (p0nic::data::ItemId::Overclock, 2),
                    (p0nic::data::ItemId::Slacking, 3),
                    (p0nic::data::ItemId::SpeedRing, 1),
                    (p0nic::data::ItemId::DamageRing, 2),
                    (p0nic::data::ItemId::StackOverflow, 3),
                    (p0nic::data::ItemId::PiePromise, 2),
                    (p0nic::data::ItemId::CritRing, 1),
                    (p0nic::data::ItemId::Breakpoint, 4),
                ];
                for (id, t) in items {
                    g.sim.items.push(sim::ItemInst { def: id, tier: t });
                }
                g.sim.compile_ring();
                g.sim.offers.clear();
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Weapon(p0nic::data::WeaponId::ShortClub, 2),
                    price: 55,
                    locked: false,
                    sold: false,
                });
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Middleware(p0nic::data::MiddlewareId::HomingRouter, 3),
                    price: 108,
                    locked: true,
                    sold: false,
                });
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Item(p0nic::data::ItemId::UndoCtrlZ, 2),
                    price: 42,
                    locked: false,
                    sold: false,
                });
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::ActiveArtifact(
                        p0nic::data::ActiveArtifactId::GitRevertHourglass,
                    ),
                    price: 260,
                    locked: false,
                    sold: false,
                });
            });
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
            game.switch_shop_tab(1);
            game.tap_ring_slot(0);
            for _ in 0..10 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "shop_item_inspect" => {
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.update(|g| {
                g.set_input_mode(p0nic::input::InputMode::Gamepad);
                g.sim.wave = 3;
                g.sim.phase = Phase::Shop;
                g.sim.player.materials = 80;
                g.sim.debt.pct = 55;
                let items = [
                    (p0nic::data::ItemId::MemLeak, 2),
                    (p0nic::data::ItemId::Overclock, 3),
                    (p0nic::data::ItemId::LifeStone, 1),
                    (p0nic::data::ItemId::Slacking, 3),
                    (p0nic::data::ItemId::SpeedRing, 1),
                    (p0nic::data::ItemId::DamageRing, 2),
                    (p0nic::data::ItemId::StackOverflow, 3),
                    (p0nic::data::ItemId::PiePromise, 2),
                    (p0nic::data::ItemId::CritRing, 1),
                ];
                for (id, t) in items {
                    g.sim.items.push(sim::ItemInst { def: id, tier: t });
                }
                g.sim.compile_ring();
                g.sim.offers.clear();
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Item(p0nic::data::ItemId::UndoCtrlZ, 2),
                    price: 42,
                    locked: false,
                    sold: false,
                });
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Middleware(p0nic::data::MiddlewareId::HomingRouter, 3),
                    price: 108,
                    locked: false,
                    sold: false,
                });
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Weapon(p0nic::data::WeaponId::ShortClub, 1),
                    price: 35,
                    locked: false,
                    sold: false,
                });
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Item(p0nic::data::ItemId::Overclock, 2),
                    price: 95,
                    locked: false,
                    sold: false,
                });
            });
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
            game.switch_shop_tab(1);
            game.select_owned_item(1);
            game.update(|g| {
                g.focus_index = p0nic::ui::shop::SHOP_FOCUS_ITEM_BASE + 1;
                g.push_toast(p0nic::model::ToastKind::WeaponMerged {
                    weapon: p0nic::data::WeaponId::ShortClub,
                    tier: 3,
                });
            });
            for _ in 0..10 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "arena_clarity_gamepad" => {
            game.set_mode(sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                g.set_input_mode(p0nic::input::InputMode::Gamepad);
                g.sim.enemies.clear();
                let (cx, cy) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy;
                g.sim.player.materials = 60;
                g.sim.debt.pct = 38;
                g.sim.active.artifact = Some(p0nic::data::ActiveArtifactId::CtrlZDice);
                g.sim.active.charge = 6;
                g.sim.active.max_charge = 6;
                g.sim.active.macro_slot = Some(p0nic::data::HotfixMacroId::HotfixShield);
                // Put player on an Iced Americano puddle for live surface buff pills!
                g.sim
                    .spawn_surface(sim::SurfaceKind::IcedAmericano, cx, cy, Fixed::from_int(90));
                // Put a 3D Pedestal right beside the player to show enriched Set + Gamepad [A]/[X] prompts!
                g.sim.tag_counts[p0nic::data::TransformTag::MemeCat as usize] = 2;
                g.sim.spawn_pedestal(
                    sim::OfferKind::Middleware(p0nic::data::MiddlewareId::OrbitMiddleware, 3),
                    cx + Fixed::from_int(42),
                    cy,
                    75,
                    0,
                    false,
                    false,
                );
                g.push_toast(p0nic::model::ToastKind::SurfaceReaction(
                    sim::ElementReactionKind::IcedAmericano,
                ));
                g.push_toast(p0nic::model::ToastKind::ItemGained {
                    item: p0nic::data::ItemId::Overclock,
                    tier: 3,
                });
            });
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "fx_layer_check" => {
            // Verify ground-plane FX (XP gems, heal hearts, crates, and active 4-frame
            // pixel explosion blasts) render strictly UNDER the 3D voxel hero!
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                g.sim.enemies.clear();
                let (px, py) = (Fixed::from_int(800), Fixed::from_int(500));
                g.sim.player.x = px;
                g.sim.player.y = py;
                g.sim.player.facing = Fixed::PI * Fixed::HALF;
                g.sim.player.pickup_range = Fixed::ZERO;
                g.sim.pickups.clear();
                for (dx, dy, kind) in [
                    (-22, 6, sim::PickupKind::Material),
                    (22, 6, sim::PickupKind::Health),
                    (-18, -16, sim::PickupKind::Crate),
                    (20, -14, sim::PickupKind::Material),
                    (0, 22, sim::PickupKind::Health),
                    (-6, -22, sim::PickupKind::Material),
                ] {
                    g.sim.pickups.push(sim::Pickup {
                        x: px + Fixed::from_int(dx),
                        y: py + Fixed::from_int(dy),
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kind,
                        value: 3,
                        age: Fixed::from_ratio(1, 2),
                        magnet: false,
                    });
                }
                g.fx.ingest(&sim::SimEvent::Explosion {
                    x: px,
                    y: py + Fixed::from_int(2),
                    radius: Fixed::from_int(72),
                    friendly: true,
                });
            });
            for _ in 0..4 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "transform_cine_stage1" => {
            // Mid-assembly Stage 1: headgear dropping down from above the hero in 3D close-up!
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                g.sim.enemies.clear();
                g.sim.player.x = Fixed::from_int(800);
                g.sim.player.y = Fixed::from_int(500);
                g.sim.transformations = p0nic::data::TransformTag::HardwareOps.bit();
            });
            // Advance ~600ms into `Cine::Transform` so Headgear is mid-drop above crown.
            for _ in 0..38 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "transform_cine_stage2" => {
            // Mid-assembly Stage 2: head locked on & back neural wings sweeping in behind hero!
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                g.sim.enemies.clear();
                g.sim.player.x = Fixed::from_int(800);
                g.sim.player.y = Fixed::from_int(500);
                g.sim.transformations = p0nic::data::TransformTag::AiCode.bit();
            });
            // Advance ~1250ms into `Cine::Transform` (Head locked, Back Wings mid-flight!).
            for _ in 0..78 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "transform_cine_stage3" => {
            // Full-resonance Stage 3: all 3 Cyber Cat God modules locked on + showcase title plate!
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                g.sim.enemies.clear();
                g.sim.player.x = Fixed::from_int(800);
                g.sim.player.y = Fixed::from_int(500);
                g.sim.transformations = p0nic::data::TransformTag::MemeCat.bit();
            });
            // Advance ~2500ms into `Cine::Transform` for full locked-on hero pose & completed title plate.
            for _ in 0..156 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "boss_nodes_3d_pixel" => {
            // Showcase real 3D voxel BossArena structures (StonePillar, ServerRack, CryoCooler)
            // alongside crisp pixel-art sprites (Alarm, Sticky, GoldSticky, BugEgg, BillDrone, PayRaise, Decoy, Turret)!
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                g.sim.enemies.clear();
                let (cx, cy) = (Fixed::from_int(800), Fixed::from_int(500));
                g.sim.player.x = cx;
                g.sim.player.y = cy + Fixed::from_int(115);
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                let nodes: [(sim::BossNodeKind, i32, i32, i32); 9] = [
                    (sim::BossNodeKind::StonePillar, -180, -60, 34),
                    (sim::BossNodeKind::ServerRack, 0, -80, 26),
                    (sim::BossNodeKind::CryoCooler, 180, -60, 24),
                    (sim::BossNodeKind::AlarmNode, -180, 45, 22),
                    (sim::BossNodeKind::StickyNote, -95, 45, 22),
                    (sim::BossNodeKind::GoldStickyNote, -10, 45, 24),
                    (sim::BossNodeKind::BugEgg, 80, 45, 20),
                    (sim::BossNodeKind::BillDrone, 165, 45, 20),
                    (sim::BossNodeKind::PayRaisePack, 0, 12, 24),
                ];
                for (i, (kind, dx, dy, rad)) in nodes.into_iter().enumerate() {
                    g.sim.boss_arena.nodes[i] = sim::BossNode {
                        active: true,
                        kind,
                        x: cx + Fixed::from_int(dx),
                        y: cy + Fixed::from_int(dy),
                        radius: Fixed::from_int(rad),
                        hp: Fixed::from_int(45),
                        max_hp: Fixed::from_int(60),
                        timer: Fixed::from_ratio(9, 10),
                        aux: Fixed::ZERO,
                    };
                }
                g.sim.active.decoy.active = true;
                g.sim.active.decoy.x = cx - Fixed::from_int(105);
                g.sim.active.decoy.y = cy + Fixed::from_int(115);
                g.sim.active.decoy.timer = Fixed::from_int(6);
                g.sim.active.turrets[0].active = true;
                g.sim.active.turrets[0].x = cx + Fixed::from_int(105);
                g.sim.active.turrets[0].y = cy + Fixed::from_int(115);
                g.sim.active.turrets[0].timer = Fixed::from_int(8);
            });
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "xform_combat_juice" => {
            // Showcase Zen Capybara rotating 8-petal lotus mandala + AGI scan-wave +
            // Cyber Cat God pixel laser-cat missiles + Capital Reaper gold coin fountain!
            enter_arena(&game);
            game.read(|g| g.save.clone())
                .update(|s| s.set_transform_cine(false));
            game.update(|g| {
                g.skip_cine();
                g.sim.enemies.clear();
                let (cx, cy) = (Fixed::from_int(800), Fixed::from_int(500));
                g.sim.player.x = cx;
                g.sim.player.y = cy;
                g.sim.player.vx = Fixed::ZERO;
                g.sim.player.vy = Fixed::ZERO;
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                g.sim.transformations = p0nic::data::TransformTag::SlackHeal.bit();
                // Fire AGI scan-wave + Capital Reaper coin fountain + MiniCat missiles on screen!
                g.fx.ingest(&sim::SimEvent::TransformPulse {
                    tag: p0nic::data::TransformTag::AiCode,
                    x: cx,
                    y: cy,
                });
                g.fx.ingest(&sim::SimEvent::TransformPulse {
                    tag: p0nic::data::TransformTag::CapitalDebt,
                    x: cx + Fixed::from_int(95),
                    y: cy - Fixed::from_int(20),
                });
                for (dx, dy) in [(-90, -40), (85, 35), (-70, 50)] {
                    g.sim.projectiles.push(sim::Projectile {
                        x: cx + Fixed::from_int(dx),
                        y: cy + Fixed::from_int(dy),
                        vx: Fixed::from_int(260),
                        vy: Fixed::from_int(-80),
                        radius: Fixed::from_int(8),
                        damage: Fixed::from_int(24),
                        crit: false,
                        pierce_left: 0,
                        life: Fixed::from_int(2),
                        from_player: true,
                        weapon: None,
                        style: sim::ProjStyle::MiniCat,
                        explosion: Fixed::from_int(48),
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
                        ast: sim::AstFlags::HOMING,
                        slot: 0,
                        recurse_depth: 0,
                        bounce_left: 0,
                        orbit_timer: Fixed::ZERO,
                        orbit_angle: Fixed::ZERO,
                    });
                }
            });
            for _ in 0..4 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "settings_transform_cine" => {
            // Settings overlay showing the new `Transform intro` / `变身运镜动画` toggle cleanly.
            game.settings_ui().update(|s| s.open = true);
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "multi_set_5x_hero" => {
            game.set_mode(sim::RunMode::Tower);
            enter_arena(&game);
            game.toggle_camera();
            game.update(|g| {
                g.skip_cine();
                g.sim.enter_tower_floor(3, 0);
                let (cx, cy) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy + Fixed::from_int(30);
                g.sim.player.facing = Fixed::from_int(-65) * Fixed::PI / Fixed::from_int(180);
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.enemies.clear();
                let mut all_sets = 0u8;
                for tag in p0nic::data::TransformTag::ALL {
                    all_sets |= tag.bit();
                }
                g.save.update(|s| s.transform_cine = false);
                g.sim.transformations = all_sets;
                g.fast_speed = true;
                g.transform_banner_tag = None;
                g.skip_cine();
            });
            for _ in 0..42 {
                mock::advance_ms(20);
                app.tick();
                game.update(|g| {
                    g.sim.enemies.clear();
                    g.transform_banner_tag = None;
                    g.skip_cine();
                });
            }
        }
        "codex_redesign" => {
            game.update(|g| {
                // Populate realistic discoveries across all 4 tiers & exclusive items.
                for (i, &id) in p0nic::data::ItemId::ALL.iter().enumerate() {
                    if i % 3 != 2 {
                        g.sim.meta.record_item(id, ((i % 4) + 1) as u8);
                    }
                }
                for (i, &id) in p0nic::data::WeaponId::ALL.iter().enumerate() {
                    if i % 2 == 0 {
                        g.sim.meta.record_weapon(id, ((i % 4) + 1) as u8);
                    }
                }
            });
            game.meta_ui().update(|m| m.show(false));
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
            p0nic::view::menu::pin_card(1);
            for _ in 0..6 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "achievements_redesign" | "achievements_touch" => {
            game.update(|g| {
                if scene == "achievements_touch" {
                    g.set_input_mode(p0nic::input::InputMode::Touch);
                }
                // Unlock a realistic subset of achievements so both done & locked cards show.
                for id in [0u16, 1, 2, 3, 5, 8, 12, 17, 24, 31, 40, 48] {
                    if scene == "achievements_touch" && id > 2 {
                        break;
                    }
                    g.sim.meta.ach[usize::from(id) / 64] |= 1u64 << (usize::from(id) % 64);
                }
                if scene == "achievements_touch" {
                    g.sim.meta.enemy_kills[0] = 745;
                    g.sim.meta.playtime_ms = 264_000;
                    g.sim.meta.best_wave = 4;
                    g.sim.meta.runs = 3;
                } else {
                    g.sim.meta.boss_kills = 6;
                    g.sim.meta.runs = 14;
                    g.sim.meta.wins = 3;
                    g.sim.meta.best_wave = 18;
                }
            });
            game.meta_ui().update(|m| m.show(true));
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
            p0nic::view::menu::pin_card(if scene == "achievements_touch" { 2 } else { 0 });
            for _ in 0..6 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "arena_2x_materials_3d" => {
            game.set_mode(sim::RunMode::Tower);
            enter_arena(&game);
            game.toggle_camera();
            game.update(|g| {
                g.skip_cine();
                g.sim.enter_tower_floor(2, 0);
                let (cx, cy) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = cx - Fixed::from_int(40);
                g.sim.player.y = cy + Fixed::from_int(70);
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                g.sim.player.max_hp = Fixed::from_int(140);
                g.sim.player.hp = Fixed::from_int(128);
                g.sim.add_shield(Fixed::from_int(20));
                g.fast_speed = true;
                g.skip_cine();
            });
            for _ in 0..42 {
                mock::advance_ms(20);
                app.tick();
                game.update(|g| {
                    g.sim.player.hp = Fixed::from_int(128);
                    g.skip_cine();
                });
            }
        }
        "hud_toast_and_bottom_full" => {
            game.set_mode(sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.skip_cine();
                g.sim.enter_tower_floor(3, 0);
                let (cx, cy) = g.sim.tower.rooms[0].center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy;
                g.sim.player.max_hp = Fixed::from_int(140);
                g.sim.player.hp = Fixed::from_int(128);
                g.sim.add_shield(Fixed::from_int(20));
                g.sim.weapons.clear();
                for (w, t) in [
                    (p0nic::data::WeaponId::ShortClub, 3),
                    (p0nic::data::WeaponId::Missile, 3),
                    (p0nic::data::WeaponId::Shock, 2),
                ] {
                    g.sim
                        .spawn_pedestal(sim::OfferKind::Weapon(w, t), cx, cy, 0, 0, false, false);
                    g.sim.interact_nearest_pedestal(false);
                }
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::RecurseProxy, 4);
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::EventLoop, 3);
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::EspressoPump, 3);
                g.sim.compile_ring();
                g.sim
                    .equip_active_artifact(p0nic::data::ActiveArtifactId::VoidProjector);
                g.sim.active.charge = g.sim.active.max_charge;
                g.sim
                    .grant_hotfix_macro(p0nic::data::HotfixMacroId::HotfixShield);
                g.sim.enemies.clear();
                g.skip_cine();
            });
            for _ in 0..16 {
                mock::advance_ms(20);
                app.tick();
                game.update(|g| {
                    g.sim.enemies.clear();
                    g.skip_cine();
                });
            }
            mock::advance_ms(2500);
            app.tick();
            game.update(|g| {
                let (px, py) = (g.sim.player.x, g.sim.player.y);
                g.sim
                    .spawn_surface(sim::SurfaceKind::IcedAmericano, px, py, Fixed::from_int(60));
                let now = g.clock_ms.max(2500);
                g.toasts = [
                    p0nic::model::ToastEntry {
                        kind: p0nic::model::ToastKind::ItemGained {
                            item: p0nic::data::ItemId::CatStrikeBow,
                            tier: 4,
                        },
                        at_ms: now.saturating_sub(420).max(1),
                    },
                    p0nic::model::ToastEntry {
                        kind: p0nic::model::ToastKind::MiddlewareInstalled {
                            id: p0nic::data::MiddlewareId::RecurseProxy,
                            tier: 3,
                            slot: 3,
                        },
                        at_ms: now.saturating_sub(1100).max(1),
                    },
                    p0nic::model::ToastEntry {
                        kind: p0nic::model::ToastKind::SurfaceReaction(
                            sim::ElementReactionKind::CoffeeShock,
                        ),
                        at_ms: now.saturating_sub(1800).max(1),
                    },
                ];
            });
            for _ in 0..4 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "last_hits" | "retry" | "retry_result" | "retry_entry" => {
            game.set_mode(sim::RunMode::Classic);
            game.start_run();
            game.update(|g| {
                g.skip_cine();
                if width < 960 || height < 540 {
                    g.set_input_mode(p0nic::input::InputMode::Touch);
                }
                let f = Fixed::from_int;
                let s = &mut g.sim;
                s.wave = 8;
                s.wave_len = f(45);
                s.player.hp = f(16);
                for (i, kind) in [
                    sim::HazardKind::Slam,
                    sim::HazardKind::Spore,
                    sim::HazardKind::Intercept(777),
                ]
                .into_iter()
                .enumerate()
                {
                    s.player.invuln = Fixed::ZERO;
                    s.time += f(4);
                    s.hazards.push(sim::Hazard {
                        x: s.player.x + f(22),
                        y: s.player.y + f(10),
                        radius: f(76),
                        delay: FIXED_DT,
                        total: Fixed::ONE,
                        damage: if i == 2 { f(40) } else { f(4) },
                        kind,
                        sky: None,
                        palm: false,
                        prop_ambush: false,
                    });
                    s.step(
                        FIXED_DT,
                        MoveInput {
                            x: Fixed::ZERO,
                            y: Fixed::ZERO,
                        },
                    );
                }
                assert_eq!(s.phase, Phase::Defeat);
            });
            mock::advance_ms(16);
            app.tick();
            game.update(|g| {
                assert!(g.has_review());
                if scene != "retry_entry" {
                    g.open_review();
                }
                if scene.starts_with("retry") && scene != "retry_entry" {
                    g.start_exercise();
                    assert!(g.sim.drill.is_some());
                }
                if scene == "retry_result" {
                    for _ in 0..190 {
                        g.tick(g.clock_ms + 17);
                    }
                }
            });
        }
        "clockout" | "overtime" | "overtime_live" | "overtime_score" => {
            game.set_mode(sim::RunMode::Classic);
            game.start_run();
            game.update(|g| {
                g.skip_cine();
                if width < 960 || height < 540 {
                    g.set_input_mode(p0nic::input::InputMode::Touch);
                }
                g.sim.wave = 20;
                g.sim.wave_len = Fixed::from_int(60);
                g.sim.wave_time = Fixed::from_int(23);
                g.sim.kills = 431;
                g.sim.clocked_out = true;
                g.sim.meta.overtime = [88, 65, 56, 38, 0];
                g.sim.phase = Phase::Victory;
            });
            mock::advance_ms(16);
            app.tick();
            game.update(|g| {
                assert_eq!(g.screen, p0nic::model::Screen::Results);
                if scene != "clockout" {
                    g.open_review();
                }
                if scene == "overtime_live" || scene == "overtime_score" {
                    g.start_exercise();
                }
                if scene == "overtime_score" {
                    g.sim.kills += 95;
                    g.sim.phase = Phase::Victory;
                    g.finish_practice();
                }
            });
        }
        "results_zen" | "results_repaid" => {
            game.set_mode(sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                let s = &mut g.sim;
                s.enter_tower_floor(4, 0);
                s.add_tech_debt(if scene == "results_zen" { 29 } else { 79 }, false);
                s.reduce_tech_debt(100);
                let hall = s
                    .tower
                    .rooms
                    .iter()
                    .position(|r| r.kind == sim::RoomKind::BossHall)
                    .unwrap();
                s.tower.rooms[hall].combat_waves_left = 0;
                s.tower.active_combat_room = Some(hall as u8);
                s.step(
                    sim::FIXED_DT,
                    sim::MoveInput {
                        x: Fixed::ZERO,
                        y: Fixed::ZERO,
                    },
                );
                assert!(s.take_tower_elevator(false));
            });
            if width < 960 || height < 540 {
                game.set_input_mode(p0nic::input::InputMode::Touch);
            }
            for _ in 0..30 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "milkfrog_and_cubicles_3d" => {
            game.set_mode(sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                g.sim.enter_tower_floor(2, 0);
                let rm = g
                    .sim
                    .tower
                    .rooms
                    .iter()
                    .take(usize::from(g.sim.tower.room_count))
                    .find(|rm| rm.kind == sim::RoomKind::CombatCubicles)
                    .copied()
                    .unwrap_or(g.sim.tower.rooms[0]);
                let (cx, cy) = rm.center_world();
                g.sim.player.x = cx;
                g.sim.player.y = cy + Fixed::from_int(72);
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                // Equip closed-loop 6-Ring with our new T4 middlewares to inspect pulse marquee!
                let prev_phase = g.sim.phase;
                g.sim.phase = Phase::Shop;
                g.sim.offers.clear();
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Weapon(p0nic::data::WeaponId::Missile, 2),
                    price: 0,
                    locked: false,
                    sold: false,
                });
                g.sim.offers.push(sim::Offer {
                    kind: sim::OfferKind::Weapon(p0nic::data::WeaponId::Fireball, 2),
                    price: 0,
                    locked: false,
                    sold: false,
                });
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::MirrorProxy, 4);
                g.sim.buy(0);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::KillPipeline, 4);
                g.sim.buy(1);
                g.sim
                    .grant_middleware(p0nic::data::MiddlewareId::QuantumSync, 4);
                g.sim.phase = prev_phase;
                // Clear existing enemies and spawn 3 MilkFrogs at front & 3/4 angles in front of camera.
                g.sim.enemies.clear();
                let mf_def = p0nic::data::EnemyId::MilkFrog.def();
                for (idx, (dx, dy, ang)) in [
                    (-68, -42, Fixed::PI * Fixed::HALF),
                    (0, -56, Fixed::from_ratio(11, 10)),
                    (66, -34, Fixed::from_ratio(20, 10)),
                ]
                .into_iter()
                .enumerate()
                {
                    g.sim.enemies.push(sim::Enemy {
                        uid: 7100 + idx as u32,
                        kind: p0nic::data::EnemyId::MilkFrog,
                        x: cx + Fixed::from_int(dx),
                        y: cy + Fixed::from_int(dy),
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kb_vx: Fixed::ZERO,
                        kb_vy: Fixed::ZERO,
                        hp: Fixed::from_int(9999),
                        max_hp: Fixed::from_int(9999),
                        radius: mf_def.radius,
                        facing: ang,
                        elite: false,
                        state: sim::AiState::Chase,
                        state_time: Fixed::ZERO,
                        attack_cd: Fixed::from_int(9),
                        hit_flash: Fixed::ZERO,
                        burn: Fixed::ZERO,
                        burn_dps: Fixed::ZERO,
                        burn_slot: p0nic::sim::NO_RING_SLOT,
                        chill: Fixed::ZERO,
                        anim: Fixed::from_ratio(idx as i32, 3),
                        phase: 0,
                        dash_x: Fixed::ZERO,
                        dash_y: Fixed::ZERO,
                        alive: true,
                        boss_role: sim::BossRole::Standard,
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
            game.toggle_camera();
            game.update(|g| g.fx.rig.turn(Fixed::from_int(178)));
            for _ in 0..32 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                    g.sim.player.hp = g.sim.player.max_hp;
                });
            }
            // Pin 3 resculpted MilkFrogs directly in front of the player & North wall murals right before capture!
            game.update(|g| {
                let px = g.sim.player.x;
                let py = g.sim.player.y;
                g.sim.enemies.clear();
                let mf_def = p0nic::data::EnemyId::MilkFrog.def();
                for (idx, (dx, dy, ang)) in [
                    (-64, -76, Fixed::PI * Fixed::HALF),
                    (0, -88, Fixed::from_ratio(11, 10)),
                    (66, -72, Fixed::from_ratio(20, 10)),
                ]
                .into_iter()
                .enumerate()
                {
                    g.sim.enemies.push(sim::Enemy {
                        uid: 7200 + idx as u32,
                        kind: p0nic::data::EnemyId::MilkFrog,
                        x: px + Fixed::from_int(dx),
                        y: py + Fixed::from_int(dy),
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kb_vx: Fixed::ZERO,
                        kb_vy: Fixed::ZERO,
                        hp: Fixed::from_int(9999),
                        max_hp: Fixed::from_int(9999),
                        radius: mf_def.radius,
                        facing: ang,
                        elite: false,
                        state: sim::AiState::Chase,
                        state_time: Fixed::ZERO,
                        attack_cd: Fixed::from_int(9),
                        hit_flash: Fixed::ZERO,
                        burn: Fixed::ZERO,
                        burn_dps: Fixed::ZERO,
                        burn_slot: p0nic::sim::NO_RING_SLOT,
                        chill: Fixed::ZERO,
                        anim: Fixed::from_ratio(idx as i32, 3),
                        phase: 0,
                        dash_x: Fixed::ZERO,
                        dash_y: Fixed::ZERO,
                        alive: true,
                        boss_role: sim::BossRole::Standard,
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
            for _ in 0..4 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "classic_act1_full_floor"
        | "classic_act1_3d"
        | "classic_act1_dept"
        | "classic_act2_conference"
        | "classic_act4_exec" => {
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            let target_wave = match scene.as_str() {
                "classic_act2_conference" => 6,
                "classic_act4_exec" => 16,
                _ => 1,
            };
            game.update(|g| {
                g.skip_cine();
                if target_wave > 1 {
                    g.sim.phase = Phase::Shop;
                    g.sim.wave = target_wave - 1;
                    g.sim.next_wave();
                    g.skip_cine();
                }
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                // Keep player right at real Frame-1 center spawn (or NW department wing) to verify office density!
                let (ox, oy) = if scene == "classic_act1_dept" {
                    (-340, -180)
                } else {
                    (0, 0)
                };
                g.sim.player.x = sim::ARENA_W / Fixed::from_int(2) + Fixed::from_int(ox);
                g.sim.player.y = sim::ARENA_H / Fixed::from_int(2) + Fixed::from_int(oy);
            });
            if scene == "classic_act1_3d" {
                game.toggle_camera();
            }
            for _ in 0..24 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                    g.sim.player.hp = g.sim.player.max_hp;
                });
            }
        }
        "classic_act3_datacenter" => {
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                g.sim.phase = Phase::Shop;
                g.sim.wave = 11;
                g.sim.next_wave();
                g.skip_cine();
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.sim.player.x = sim::ARENA_W / Fixed::from_int(2);
                g.sim.player.y = sim::ARENA_H / Fixed::from_int(2);
                // Shatter a nearby prop so 3D bouncing voxel debris cubes scatter across the datacenter floor!
                let px = g.sim.player.x;
                let py = g.sim.player.y;
                if let Some(p) = g
                    .sim
                    .world_props
                    .props
                    .iter()
                    .copied()
                    .filter(|p| {
                        p.active
                            && !matches!(
                                p.kind,
                                sim::PropKind::StonePillar | sim::PropKind::Shopkeeper
                            )
                    })
                    .min_by_key(|p| {
                        let dx = (p.x - px).to_int();
                        let dy = (p.y - py).to_int();
                        dx * dx + dy * dy
                    })
                {
                    g.sim
                        .hit_world_prop(p.x, p.y, Fixed::from_int(42), Fixed::from_int(999), true);
                }
                g.fx.combo_count = 28;
                g.fx.combo_ms = 3400;
            });
            for _ in 0..10 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                    g.sim.player.hp = g.sim.player.max_hp;
                    g.fx.combo_count = 28;
                    g.fx.combo_ms = 3400;
                });
            }
        }
        "char_select_stamps" => {
            game.update(|g| {
                let ch = g.selected_character;
                let mask = sim::meta::STAMP_TOWER_4F
                    | sim::meta::STAMP_5F_NASDAQ
                    | sim::meta::STAMP_B2_DROP_DB
                    | sim::meta::STAMP_CLEAN_ARCH
                    | sim::meta::STAMP_BOSS_RUSH;
                g.sim.meta.record_stamps(ch, mask);
                let encoded = g.sim.meta.encode();
                g.save.update(|s| s.meta_bytes = encoded);
            });
            game.confirm();
            for _ in 0..18 {
                mock::advance_ms(33);
                app.tick();
            }
        }
        "boss_rush_arena" => {
            game.set_mode(sim::RunMode::BossRush);
            enter_arena(&game);
            for _ in 0..42 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                    g.sim.player.max_hp = Fixed::from_int(9999);
                    g.sim.player.hp = g.sim.player.max_hp;
                });
            }
        }
        "results_rich" | "results_defeat" | "results_build" | "results_disclaimer"
        | "results_records" => {
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.update(|g| {
                g.skip_cine();
                let all = p0nic::data::ItemId::ALL;
                let step = (all.len() / 18).max(1);
                for slot in 0..18 {
                    let reward = scene == "results_disclaimer" && slot == 12;
                    let id = if reward {
                        p0nic::data::ItemId::Disclaimer
                    } else {
                        all[(slot * step) % all.len()]
                    };
                    g.sim.items.push(p0nic::sim::ItemInst {
                        def: id,
                        tier: if reward { 4 } else { ((slot % 4) + 1) as u8 },
                    });
                }
                if scene != "results_rich" {
                    g.sim.wave = 12;
                    g.sim.kills = 1234;
                    g.sim.time = Fixed::from_int(612);
                    g.sim.damage_dealt = Fixed::from_int(25154);
                    g.sim.damage_taken = Fixed::from_int(212);
                    g.sim.player.materials = 154;
                    g.sim.player.level = 19;
                    g.sim.player.hp = Fixed::ZERO;
                    g.sim.phase = Phase::Defeat;
                }
            });
            if scene == "results_rich" {
                game.abandon();
            }
            for _ in 0..24 {
                mock::advance_ms(16);
                app.tick();
            }
            match scene.as_str() {
                "results_build" | "results_disclaimer" => {
                    game.show_results_tab(p0nic::model::ResultsTab::Gear(2));
                    for _ in 0..6 {
                        mock::advance_ms(16);
                        app.tick();
                    }
                    p0nic::view::menu::pin_card(6);
                }
                "results_records" => game.show_results_tab(p0nic::model::ResultsTab::Records),
                _ => {}
            }
        }
        "results_5x_paged" => {
            enter_arena(&game);
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.skip_cine();
                let (px, py) = (g.sim.player.x, g.sim.player.y);
                g.sim.spawn_pedestal(
                    sim::OfferKind::Weapon(p0nic::data::WeaponId::Missile, 4),
                    px,
                    py,
                    0,
                    0,
                    false,
                    false,
                );
                g.sim.interact_nearest_pedestal(false);
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::RecurseProxy, 4);
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::EventLoop, 3);
                let _ = g
                    .sim
                    .grant_middleware(p0nic::data::MiddlewareId::FlameBarrel, 4);
                g.sim.compile_ring();
                g.sim.transformations = 0b11111;
                g.sim.wave = 24;
                g.sim.kills = 528;
                g.sim.player.level = 25;
                g.sim.player.materials = 2975;
                let all = p0nic::data::ItemId::ALL;
                let step = (all.len() / 42).max(1);
                for slot in 0..42 {
                    let id = all[(slot * step) % all.len()];
                    g.sim.items.push(p0nic::sim::ItemInst {
                        def: id,
                        tier: ((slot % 4) + 1) as u8,
                    });
                }
                g.sim.phase = p0nic::sim::Phase::Victory;
                g.sim.settle_meta();
            });
            // Advance frames so `finish_run` & count-up animation reach final figures.
            for _ in 0..48 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "survey_start" | "survey_map" | "survey_memory" | "survey_memory_3d" | "vault_gate"
        | "vault_gate_3d" | "vault_gate_touch" | "vault_rewards" | "vault_chip"
        | "vault_chip_3d" | "office_atrium" | "office_atrium_3d" | "office_meeting"
        | "office_meeting_3d" | "office_pantry" | "office_pantry_3d" | "office_server"
        | "office_server_3d" | "office_cubicles" | "office_cubicles_3d" | "office_lounge"
        | "office_trial" | "office_boss" => {
            use p0nic::sim::TOWER_TILE;
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.skip_cine();
                g.sim.enter_tower_floor(4, 0);
                let s = &mut g.sim;
                if scene.starts_with("office_") {
                    let id = match scene.trim_end_matches("_3d") {
                        "office_atrium" => 0,
                        "office_meeting" => 3,
                        "office_pantry" => 2,
                        "office_cubicles" => 5,
                        "office_server" => 7,
                        "office_trial" => 8,
                        "office_lounge" => 9,
                        _ => 6,
                    };
                    let room = &mut s.tower.rooms[id];
                    room.cleared = true;
                    room.discovered = true;
                    room.entered = true;
                    room.combat_waves_left = 0;
                    (s.player.x, s.player.y) = room.center_world();
                    s.tower.current_room = id as u8;
                    for weapon in &mut s.weapons {
                        weapon.cooldown = Fixed::from_int(8);
                    }
                    if scene.ends_with("_3d") {
                        s.player.y -= Fixed::from_int(70);
                        s.player.facing = Fixed::PI / 2;
                    }
                } else if scene.starts_with("vault_") {
                    let (host, gate, approach) = s.tower.vault_entrance().unwrap();
                    let room = &mut s.tower.rooms[usize::from(host)];
                    room.cleared = true;
                    room.discovered = true;
                    room.entered = true;
                    room.combat_waves_left = 0;
                    let tile = |v: usize| Fixed::from_int(v as i32 * TOWER_TILE + TOWER_TILE / 2);
                    (s.player.x, s.player.y) = (tile(approach.0), tile(approach.1));
                    s.tower.current_room = host;
                    if scene.starts_with("vault_chip") {
                        s.active.aim_mode = p0nic::sim::AimMode::Manual;
                        s.damage_tower_wall(
                            tile(gate.0),
                            tile(gate.1),
                            Fixed::ONE,
                            Fixed::from_int(93),
                            false,
                        );
                        s.active.aim_mode = p0nic::sim::AimMode::Auto;
                    }
                    if scene == "vault_rewards" {
                        s.unlock_vault_doors();
                        (s.player.x, s.player.y) = s.tower.rooms[1].center_world();
                        s.player.x -= Fixed::from_int(66);
                    } else if scene.ends_with("_3d") {
                        let heading = if gate.0 > approach.0 {
                            90
                        } else if gate.0 < approach.0 {
                            -90
                        } else if gate.1 < approach.1 {
                            180
                        } else {
                            0
                        };
                        s.player.facing = Fixed::from_int(90 - heading) * Fixed::PI / 180;
                    }
                } else if scene != "survey_start" {
                    let room = &mut s.tower.rooms[2];
                    room.discovered = true;
                    room.entered = true;
                    room.cleared = true;
                    room.combat_waves_left = 0;
                    (s.player.x, s.player.y) = room.center_world();
                }
            });
            if scene.ends_with("_3d") {
                game.toggle_camera();
            }
            if scene.ends_with("_touch") {
                game.set_input_mode(p0nic::input::InputMode::Touch);
            }
            for _ in 0..85 {
                mock::advance_ms(16);
                app.tick();
            }
            if matches!(scene.as_str(), "survey_start" | "survey_map") {
                game.toggle_full_map();
            }
        }
        "boss_mobility" | "boss_mobility_3d" => {
            use p0nic::data::EnemyId;
            use p0nic::sim::{AiState, BossRole, Enemy};
            let is_3d = scene == "boss_mobility_3d";
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            if is_3d {
                game.toggle_camera();
            }
            for _ in 0..36 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                });
            }
            game.update(|g| {
                let s = &mut g.sim;
                s.enemies.clear();
                s.projectiles.clear();
                s.hazards.clear();
                let f = Fixed::from_int;
                s.player.x = f(760);
                s.player.y = if is_3d { f(680) } else { f(470) };
                s.player.facing = -Fixed::PI * Fixed::HALF;
                s.player.invuln = f(5);
                for w in &mut s.weapons {
                    w.cooldown = f(9);
                }
                let make_boss = |uid: u32, kind: EnemyId, x: Fixed, y: Fixed| Enemy {
                    uid,
                    kind,
                    x,
                    y,
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: f(2000),
                    max_hp: f(2000),
                    radius: kind.def().radius,
                    facing: Fixed::ZERO,
                    elite: false,
                    state: AiState::Chase,
                    state_time: Fixed::from_ratio(3, 10),
                    attack_cd: f(9),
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
                    boss_role: BossRole::Standard,
                    posture: Fixed::ZERO,
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                };
                // Left: Butcher winding up a long crimson hazard bull-rush corridor.
                let mut charger = make_boss(
                    9001,
                    EnemyId::Butcher,
                    f(510),
                    if is_3d { f(500) } else { f(430) },
                );
                charger.state = AiState::Windup;
                charger.state_time = Fixed::from_ratio(7, 20);
                charger.dash_x = Fixed::from_ratio(96, 100);
                charger.dash_y = Fixed::from_ratio(28, 100);
                charger.facing = Fixed::atan2(charger.dash_y, charger.dash_x);
                s.enemies.push(charger);
                // Top-left: Tyrant mid-bull-rush leaving a roaring scorch/flame wake + magma bow-wave.
                let mut dasher = make_boss(
                    9003,
                    EnemyId::Tyrant,
                    if is_3d { f(620) } else { f(680) },
                    if is_3d { f(430) } else { f(590) },
                );
                dasher.state = AiState::Dash;
                dasher.state_time = Fixed::from_ratio(2, 10);
                dasher.dash_x = Fixed::from_ratio(94, 100);
                dasher.dash_y = Fixed::from_ratio(-34, 100);
                dasher.facing = Fixed::atan2(dasher.dash_y, dasher.dash_x);
                s.enemies.push(dasher);
                // Right: MergeHell tearing a spatial rift across the right flank.
                let mut blinker = make_boss(
                    9002,
                    EnemyId::MergeHell,
                    f(995),
                    if is_3d { f(415) } else { f(365) },
                );
                blinker.state = AiState::Blink;
                blinker.state_time = Fixed::from_ratio(7, 20);
                blinker.dash_x = f(905);
                blinker.dash_y = if is_3d { f(545) } else { f(560) };
                blinker.facing =
                    Fixed::atan2(blinker.dash_y - blinker.y, blinker.dash_x - blinker.x);
                s.enemies.push(blinker);
                s.boss_uid = Some(9001);
            });
            for _ in 0..2 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "vfx_boss_butcher_p2" => {
            use p0nic::data::EnemyId;
            use p0nic::sim::{
                AiState, BossNode, BossNodeKind, BossRole, Enemy, Hazard, HazardKind, SkyKind,
            };
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            for _ in 0..32 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                });
            }
            game.update(|g| {
                let s = &mut g.sim;
                s.enemies.clear();
                s.projectiles.clear();
                s.hazards.clear();
                s.boss_arena.clear_arena();
                let f = Fixed::from_int;
                s.player.x = f(830);
                s.player.y = f(470);
                s.player.invuln = f(5);
                for w in &mut s.weapons {
                    w.cooldown = f(9);
                }
                let mut butcher = Enemy {
                    uid: 9101,
                    kind: EnemyId::Butcher,
                    x: f(520),
                    y: f(440),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: f(1180),
                    max_hp: f(2000),
                    radius: EnemyId::Butcher.def().radius,
                    facing: Fixed::ZERO,
                    elite: false,
                    state: AiState::Windup,
                    state_time: Fixed::from_ratio(1, 4),
                    attack_cd: f(9),
                    hit_flash: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    burn_dps: Fixed::ZERO,
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::ZERO,
                    phase: 1,
                    dash_x: Fixed::from_ratio(96, 100),
                    dash_y: Fixed::from_ratio(28, 100),
                    alive: true,
                    boss_role: BossRole::Standard,
                    posture: f(58),
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 2,
                    charge_total: 3,
                    prop_ambush: false,
                };
                butcher.facing = Fixed::atan2(butcher.dash_y, butcher.dash_x);
                s.enemies.push(butcher);
                s.boss_uid = Some(9101);
                for (i, (px, py)) in [(690, 495), (960, 350), (640, 620), (980, 610)]
                    .into_iter()
                    .enumerate()
                {
                    s.boss_arena.nodes[i] = BossNode {
                        active: true,
                        kind: BossNodeKind::SupportPillar,
                        x: f(px),
                        y: f(py),
                        radius: f(30),
                        hp: f(999),
                        max_hp: f(999),
                        timer: Fixed::ZERO,
                        aux: Fixed::ZERO,
                    };
                }
                for (ox, oy) in [(0, -80), (0, 80), (-80, 0), (80, 0)] {
                    s.hazards.push(Hazard {
                        x: s.player.x + f(ox),
                        y: s.player.y + f(oy),
                        radius: f(36),
                        delay: Fixed::from_ratio(35, 100),
                        total: Fixed::ONE,
                        damage: Fixed::ZERO,
                        kind: HazardKind::Slam,
                        sky: Some(SkyKind::Cleaver),
                        palm: false,
                        prop_ambush: false,
                    });
                }
            });
            for _ in 0..2 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "vfx_tyrant_field_2d" | "vfx_tyrant_field_3d" => {
            use p0nic::data::EnemyId;
            use p0nic::sim::{
                AiState, BossCheckerboard, BossNode, BossNodeKind, BossRole, Enemy, FieldEvent,
                Hazard, HazardKind,
            };
            let is_3d = scene == "vfx_tyrant_field_3d";
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            if is_3d {
                game.toggle_camera();
            }
            for _ in 0..32 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                });
            }
            game.update(|g| {
                let s = &mut g.sim;
                s.enemies.clear();
                s.projectiles.clear();
                s.hazards.clear();
                s.boss_arena.clear_arena();
                let f = Fixed::from_int;
                s.player.x = f(760);
                s.player.y = if is_3d { f(620) } else { f(490) };
                s.player.vx = Fixed::ZERO;
                s.player.vy = Fixed::ZERO;
                s.player.facing = -Fixed::PI * Fixed::HALF;
                s.player.invuln = f(5);
                s.transformations |= p0nic::data::TransformTag::SlackHeal.bit();
                g.save.update(|s| s.transform_cine = false);
                for w in &mut s.weapons {
                    w.cooldown = f(9);
                }
                s.enemies.push(Enemy {
                    uid: 9102,
                    kind: EnemyId::Tyrant,
                    x: f(760),
                    y: f(360),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: f(1100),
                    max_hp: f(2000),
                    radius: EnemyId::Tyrant.def().radius,
                    facing: Fixed::PI * Fixed::HALF,
                    elite: false,
                    state: AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: f(9),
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
                    boss_role: BossRole::Standard,
                    posture: f(44),
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                s.boss_uid = Some(9102);
                s.boss_arena.board = BossCheckerboard {
                    active: true,
                    parity: 0,
                    warn_timer: Fixed::from_ratio(28, 100),
                    fire_flash: Fixed::from_ratio(18, 100),
                };
                s.boss_arena.nodes[0] = BossNode {
                    active: true,
                    kind: BossNodeKind::ApprovalZone,
                    x: f(620),
                    y: f(470),
                    radius: f(68),
                    hp: Fixed::ONE,
                    max_hp: Fixed::ONE,
                    timer: f(4),
                    aux: Fixed::ONE,
                };
                s.hazards.push(Hazard {
                    x: f(760),
                    y: f(540),
                    radius: f(54),
                    delay: Fixed::from_ratio(5, 10),
                    total: Fixed::from_ratio(14, 10),
                    damage: Fixed::ZERO,
                    kind: HazardKind::Field(FieldEvent::Row(f(480), f(1040))),
                    sky: None,
                    palm: false,
                    prop_ambush: false,
                });
                s.hazards.push(Hazard {
                    x: f(940),
                    y: f(440),
                    radius: f(48),
                    delay: Fixed::from_ratio(6, 10),
                    total: Fixed::from_ratio(14, 10),
                    damage: Fixed::ZERO,
                    kind: HazardKind::Field(FieldEvent::Carrier(0)),
                    sky: None,
                    palm: false,
                    prop_ambush: false,
                });
                s.hazards.push(Hazard {
                    x: f(880),
                    y: f(550),
                    radius: f(42),
                    delay: Fixed::from_ratio(4, 10),
                    total: Fixed::ONE,
                    damage: Fixed::ZERO,
                    kind: HazardKind::Field(FieldEvent::Echo),
                    sky: None,
                    palm: false,
                    prop_ambush: false,
                });
            });
            for _ in 0..2 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "vfx_blackout_outage" => {
            use p0nic::data::EnemyId;
            use p0nic::sim::{AiState, BossNode, BossNodeKind, BossRole, Enemy};
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            for _ in 0..32 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                });
            }
            game.update(|g| {
                let s = &mut g.sim;
                s.enemies.clear();
                s.projectiles.clear();
                s.hazards.clear();
                s.boss_arena.clear_arena();
                let f = Fixed::from_int;
                s.player.x = f(735);
                s.player.y = f(515);
                s.player.invuln = f(5);
                for w in &mut s.weapons {
                    w.cooldown = f(9);
                }
                s.enemies.push(Enemy {
                    uid: 9103,
                    kind: EnemyId::ProdOutage,
                    x: f(880),
                    y: f(395),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: f(1020),
                    max_hp: f(2000),
                    radius: EnemyId::ProdOutage.def().radius,
                    facing: Fixed::ZERO,
                    elite: false,
                    state: AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: f(9),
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
                    boss_role: BossRole::Standard,
                    posture: f(32),
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                s.boss_uid = Some(9103);
                s.boss_arena.blackout = true;
                let racks = [
                    (535, 445, Fixed::ONE, Fixed::ZERO),
                    (740, 345, Fixed::ZERO, Fixed::from_ratio(9, 10)),
                    (970, 520, Fixed::ZERO, Fixed::ZERO),
                ];
                for (i, (rx, ry, aux, timer)) in racks.into_iter().enumerate() {
                    s.boss_arena.nodes[i] = BossNode {
                        active: true,
                        kind: BossNodeKind::ServerRack,
                        x: f(rx),
                        y: f(ry),
                        radius: f(26),
                        hp: f(999),
                        max_hp: f(999),
                        timer,
                        aux,
                    };
                }
            });
            for _ in 0..2 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "vfx_burnout_hud" => {
            use p0nic::data::EnemyId;
            use p0nic::sim::{AiState, BossNode, BossNodeKind, BossRole, Enemy};
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            for _ in 0..32 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                });
            }
            game.update(|g| {
                let s = &mut g.sim;
                s.enemies.clear();
                s.projectiles.clear();
                s.hazards.clear();
                s.boss_arena.clear_arena();
                let f = Fixed::from_int;
                s.player.x = f(640);
                s.player.y = f(490);
                s.player.invuln = f(5);
                for w in &mut s.weapons {
                    w.cooldown = f(9);
                }
                s.enemies.push(Enemy {
                    uid: 9104,
                    kind: EnemyId::TheBurnout,
                    x: f(860),
                    y: f(440),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: f(520),
                    max_hp: f(2000),
                    radius: EnemyId::TheBurnout.def().radius,
                    facing: Fixed::PI,
                    elite: false,
                    state: AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: f(9),
                    hit_flash: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    burn_dps: Fixed::ZERO,
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::ZERO,
                    phase: 2,
                    dash_x: Fixed::ZERO,
                    dash_y: Fixed::ZERO,
                    alive: true,
                    boss_role: BossRole::Standard,
                    posture: f(68),
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                s.boss_uid = Some(9104);
                s.boss_arena.heat_pct = f(88);
                s.boss_arena.player_in_cool_zone = false;
                s.boss_arena.nodes[0] = BossNode {
                    active: true,
                    kind: BossNodeKind::CoolZone,
                    x: f(860),
                    y: f(580),
                    radius: f(68),
                    hp: Fixed::ONE,
                    max_hp: Fixed::ONE,
                    timer: f(10),
                    aux: Fixed::HALF,
                };
                s.boss_arena.nodes[1] = BossNode {
                    active: true,
                    kind: BossNodeKind::CryoCooler,
                    x: f(980),
                    y: f(420),
                    radius: f(24),
                    hp: f(60),
                    max_hp: f(60),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
            });
            for _ in 0..2 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "vfx_golem_laser_3d" => {
            use p0nic::data::EnemyId;
            use p0nic::sim::{AiState, BossLaser, BossNode, BossNodeKind, BossRole, Enemy};
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            game.toggle_camera();
            for _ in 0..32 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                });
            }
            game.update(|g| {
                let s = &mut g.sim;
                s.enemies.clear();
                s.projectiles.clear();
                s.hazards.clear();
                s.boss_arena.clear_arena();
                let f = Fixed::from_int;
                s.player.x = f(760);
                s.player.y = f(640);
                s.player.facing = -Fixed::PI * Fixed::HALF;
                s.player.invuln = f(5);
                for w in &mut s.weapons {
                    w.cooldown = f(9);
                }
                s.enemies.push(Enemy {
                    uid: 9105,
                    kind: EnemyId::Golem,
                    x: f(760),
                    y: f(360),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: f(1150),
                    max_hp: f(2000),
                    radius: EnemyId::Golem.def().radius,
                    facing: Fixed::PI * Fixed::HALF,
                    elite: false,
                    state: AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: f(9),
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
                    boss_role: BossRole::Standard,
                    posture: f(40),
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                });
                s.boss_uid = Some(9105);
                for (i, (px, py)) in [(650, 480), (880, 490), (760, 520)].into_iter().enumerate() {
                    s.boss_arena.nodes[i] = BossNode {
                        active: true,
                        kind: BossNodeKind::StonePillar,
                        x: f(px),
                        y: f(py),
                        radius: f(34),
                        hp: f(999),
                        max_hp: f(999),
                        timer: Fixed::ZERO,
                        aux: Fixed::ZERO,
                    };
                }
                s.boss_arena.laser_uid = Some(9105);
                s.boss_arena.laser = BossLaser {
                    active: true,
                    origin_x: f(760),
                    origin_y: f(360),
                    angle: Fixed::from_ratio(115, 100),
                    angular_vel: Fixed::from_ratio(7, 5),
                    charge_timer: Fixed::ZERO,
                    active_timer: f(4),
                    length: f(950),
                    width: f(22),
                    tick_cd: f(5),
                    oscillate: false,
                    half_time: Fixed::ZERO,
                };
            });
            for _ in 0..2 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "sky_drops" | "sky_drops_3d" => {
            use p0nic::sim::{Hazard, HazardKind, SkyKind};
            game.set_mode(p0nic::sim::RunMode::Classic);
            enter_arena(&game);
            if scene == "sky_drops_3d" {
                game.toggle_camera();
            }
            for _ in 0..32 {
                mock::advance_ms(16);
                app.tick();
                game.update(|g| {
                    g.skip_cine();
                });
            }
            game.update(|g| {
                let s = &mut g.sim;
                s.enemies.clear();
                s.projectiles.clear();
                s.hazards.clear();
                let f = Fixed::from_int;
                s.player.x = f(760);
                s.player.y = f(470);
                s.player.invuln = f(5);
                for w in &mut s.weapons {
                    w.cooldown = f(9);
                }
                let items: [(i32, i32, Option<SkyKind>, bool, i32); 12] = [
                    // Prominent Butcher's Cleavers (left & right tilt) near centre-left.
                    (-185, 95, Some(SkyKind::Cleaver), false, 48),
                    (-90, 75, Some(SkyKind::Cleaver), false, 44),
                    // Top row of falling boss hazards.
                    (15, 95, Some(SkyKind::Sword), false, 44),
                    (115, 95, Some(SkyKind::Egg), false, 44),
                    (215, 95, Some(SkyKind::Boulder), false, 46),
                    // Mid/bottom row of corporate & elemental falling hazards (clear of hero).
                    (-210, -70, Some(SkyKind::Calendar), false, 44),
                    (-115, -70, Some(SkyKind::StickyNote), false, 44),
                    (-15, -70, Some(SkyKind::Ember), false, 44),
                    (95, -70, Some(SkyKind::CodeBlock), false, 44),
                    (205, -70, Some(SkyKind::Pager), false, 44),
                    (-265, 25, Some(SkyKind::AuditStamp), false, 44),
                    // Giant clapping palms on the bottom-right.
                    (185, -165, None, true, 78),
                ];
                for (i, (ox, oy, sky, palm, rad)) in items.into_iter().enumerate() {
                    let delay = if palm {
                        Fixed::from_ratio(45, 100)
                    } else if i % 2 == 0 {
                        Fixed::from_ratio(38, 100)
                    } else {
                        Fixed::from_ratio(28, 100)
                    };
                    s.hazards.push(Hazard {
                        x: s.player.x + f(ox),
                        y: s.player.y + f(oy),
                        radius: f(rad),
                        delay,
                        total: Fixed::ONE,
                        damage: f(1),
                        kind: HazardKind::Slam,
                        sky,
                        palm,
                        prop_ambush: false,
                    });
                }
            });
            for _ in 0..4 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "tower_floor4_map" => {
            game.set_mode(p0nic::sim::RunMode::Tower);
            enter_arena(&game);
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.skip_cine();
                g.sim.enter_tower_floor(4, 0);
                // Discover every non-secret room on 4F so the full 11-room blueprint shows clearly.
                let n = usize::from(g.sim.tower.room_count);
                for rm in g.sim.tower.rooms.iter_mut().take(n) {
                    if rm.kind != p0nic::sim::RoomKind::Secret {
                        rm.discovered = true;
                    }
                }
                g.sim.tower.rooms[2].cleared = true;
                g.sim.tower.rooms[7].cleared = true;
            });
            game.toggle_full_map();
            for _ in 0..8 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        "boss_kun" | "boss_milkfrog_king" | "boss_pie" | "boss_merge_tether"
        | "boss_deadline_dial" => {
            use p0nic::data::EnemyId;
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.skip_cine();
                g.sim.enemies.clear();
                g.sim.hazards.clear();
                g.sim.projectiles.clear();
                g.sim.boss_arena.clear_arena();
                let (cx, cy) = (Fixed::from_int(800), Fixed::from_int(480));
                g.sim.player.x = cx - Fixed::from_int(180);
                g.sim.player.y = cy + Fixed::from_int(95);
                g.sim.player.facing = Fixed::ZERO;
                g.sim.player.max_hp = Fixed::from_int(140);
                g.sim.player.hp = Fixed::from_int(128);
                g.sim.add_shield(Fixed::from_int(28));

                let make_boss = |uid: u32,
                                 kind: EnemyId,
                                 x: Fixed,
                                 y: Fixed,
                                 role: sim::BossRole,
                                 phase: u8| sim::Enemy {
                    uid,
                    kind,
                    x,
                    y,
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: kind.def().hp * Fixed::from_ratio(3, 5),
                    max_hp: kind.def().hp,
                    radius: kind.def().radius,
                    facing: Fixed::PI * Fixed::HALF,
                    elite: false,
                    state: sim::AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::from_int(8),
                    hit_flash: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    burn_dps: Fixed::ZERO,
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::ZERO,
                    phase,
                    dash_x: Fixed::ZERO,
                    dash_y: Fixed::ZERO,
                    alive: true,
                    boss_role: role,
                    posture: Fixed::from_int(48),
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                };

                match scene.as_str() {
                    "boss_kun" => {
                        let uid = 9501u32;
                        g.sim.enemies.push(make_boss(
                            uid,
                            EnemyId::KunIdol,
                            cx + Fixed::from_int(20),
                            cy - Fixed::from_int(20),
                            sim::BossRole::Standard,
                            1,
                        ));
                        g.sim.boss_uid = Some(uid);
                        g.sim.boss_arena.nodes[0] = sim::BossNode {
                            active: true,
                            kind: sim::BossNodeKind::GoldenBall,
                            x: cx + Fixed::from_int(170),
                            y: cy - Fixed::from_int(30),
                            radius: Fixed::from_int(22),
                            hp: Fixed::from_int(42),
                            max_hp: Fixed::from_int(42),
                            timer: Fixed::from_int(10),
                            aux: Fixed::ZERO,
                        };
                        g.sim.hazards.push(sim::Hazard {
                            x: cx - Fixed::from_int(70),
                            y: cy - Fixed::from_int(55),
                            radius: Fixed::from_int(44),
                            delay: Fixed::from_ratio(4, 10),
                            total: Fixed::from_ratio(9, 10),
                            damage: Fixed::from_int(10),
                            kind: sim::HazardKind::Slam,
                            sky: Some(sim::SkyKind::Basketball),
                            palm: false,
                            prop_ambush: false,
                        });
                    }
                    "boss_milkfrog_king" => {
                        let uid = 9502u32;
                        let mut king = make_boss(
                            uid,
                            EnemyId::MilkFrogKing,
                            cx + Fixed::from_int(20),
                            cy - Fixed::from_int(20),
                            sim::BossRole::Standard,
                            1,
                        );
                        king.state = sim::AiState::Laugh;
                        g.sim.enemies.push(king);
                        g.sim.boss_uid = Some(uid);
                        let spots = [(-135, -75), (175, -75), (90, 95)];
                        for (k, (ox, oy)) in spots.into_iter().enumerate() {
                            g.sim.boss_arena.nodes[k] = sim::BossNode {
                                active: true,
                                kind: sim::BossNodeKind::FrogTotem,
                                x: cx + Fixed::from_int(ox),
                                y: cy + Fixed::from_int(oy),
                                radius: Fixed::from_int(24),
                                hp: Fixed::from_int(52),
                                max_hp: Fixed::from_int(52),
                                timer: Fixed::ZERO,
                                aux: Fixed::from_int(k as i32),
                            };
                        }
                        g.sim.hazards.push(sim::Hazard {
                            x: cx - Fixed::from_int(45),
                            y: cy + Fixed::from_int(25),
                            radius: Fixed::from_int(42),
                            delay: Fixed::from_ratio(4, 10),
                            total: Fixed::from_ratio(9, 10),
                            damage: Fixed::from_int(10),
                            kind: sim::HazardKind::Slam,
                            sky: Some(sim::SkyKind::FrogCrown),
                            palm: false,
                            prop_ambush: false,
                        });
                    }
                    "boss_pie" => {
                        let uid = 9503u32;
                        g.sim.enemies.push(make_boss(
                            uid,
                            EnemyId::PieChartOverlord,
                            cx + Fixed::from_int(20),
                            cy - Fixed::from_int(20),
                            sim::BossRole::Standard,
                            1,
                        ));
                        g.sim.boss_uid = Some(uid);
                        g.sim.boss_arena.pie_angle = Fixed::from_ratio(2, 5);
                        let spots = [(-130, -45), (175, -20)];
                        for (k, (ox, oy)) in spots.into_iter().enumerate() {
                            g.sim.boss_arena.nodes[k] = sim::BossNode {
                                active: true,
                                kind: sim::BossNodeKind::PieSlice,
                                x: cx + Fixed::from_int(ox),
                                y: cy + Fixed::from_int(oy),
                                radius: Fixed::from_int(23),
                                hp: Fixed::from_int(46),
                                max_hp: Fixed::from_int(46),
                                timer: Fixed::from_ratio(11, 5),
                                aux: Fixed::from_int(k as i32),
                            };
                        }
                        g.sim.hazards.push(sim::Hazard {
                            x: cx - Fixed::from_int(20),
                            y: cy + Fixed::from_int(75),
                            radius: Fixed::from_int(44),
                            delay: Fixed::from_ratio(4, 10),
                            total: Fixed::from_ratio(9, 10),
                            damage: Fixed::from_int(10),
                            kind: sim::HazardKind::Slam,
                            sky: Some(sim::SkyKind::PieSlice),
                            palm: false,
                            prop_ambush: false,
                        });
                    }
                    "boss_merge_tether" => {
                        let uid1 = 9504u32;
                        let uid2 = 9505u32;
                        g.sim.enemies.push(make_boss(
                            uid1,
                            EnemyId::MergeHell,
                            cx - Fixed::from_int(105),
                            cy - Fixed::from_int(25),
                            sim::BossRole::Standard,
                            1,
                        ));
                        g.sim.enemies.push(make_boss(
                            uid2,
                            EnemyId::MergeHell,
                            cx + Fixed::from_int(145),
                            cy - Fixed::from_int(25),
                            sim::BossRole::MergeIncoming,
                            1,
                        ));
                        g.sim.boss_uid = Some(uid1);
                        g.sim.boss_arena.merge_split_done = true;
                    }
                    _ => {
                        let uid = 9506u32;
                        g.sim.enemies.push(make_boss(
                            uid,
                            EnemyId::TheDeadline,
                            cx + Fixed::from_int(20),
                            cy - Fixed::from_int(25),
                            sim::BossRole::Standard,
                            1,
                        ));
                        g.sim.boss_uid = Some(uid);
                        let spots = [(-150, -60), (165, -50), (40, 105)];
                        for (k, (ox, oy)) in spots.into_iter().enumerate() {
                            g.sim.boss_arena.nodes[k] = sim::BossNode {
                                active: true,
                                kind: sim::BossNodeKind::AlarmNode,
                                x: cx + Fixed::from_int(ox),
                                y: cy + Fixed::from_int(oy),
                                radius: Fixed::from_int(22),
                                hp: Fixed::from_int(45),
                                max_hp: Fixed::from_int(45),
                                timer: Fixed::ZERO,
                                aux: Fixed::ZERO,
                            };
                        }
                    }
                }
                let (bw, bh) = g.sim.world_bounds();
                g.fx.follow(
                    [cx, Fixed::ZERO, cy],
                    [fixed(260.0), fixed(260.0)],
                    [bw, bh],
                    1000,
                );
            });
            for _ in 0..8 {
                mock::advance_ms(32);
                app.tick();
            }
        }
        "rig_flagships_3d"
        | "rig_flagships_td"
        | "rig_bosses_action_3d"
        | "rig_endgame_3d"
        | "rig_more_bosses_3d" => {
            use p0nic::data::{EnemyId, WeaponId};
            let is_3d = scene != "rig_flagships_td";
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.set_autoplay(Autoplay::Off);
            // Point the hero north (-PI/2) BEFORE blending into 3D so the 3D
            // over-the-shoulder camera faces straight north at the side-by-side lineup!
            game.update(|g| {
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
            });
            if is_3d {
                game.toggle_camera();
            }
            for _ in 0..45 {
                game.update(|g| {
                    g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                });
                mock::advance_ms(24);
                app.tick();
            }
            game.update(|g| {
                g.save.update(|s| s.transform_cine = false);
                g.skip_cine();
                g.sim.phase = Phase::Arena;
                g.sim.enemies.clear();
                g.sim.projectiles.clear();
                g.sim.hazards.clear();
                g.sim.world_props.clear();
                g.sim.boss_arena.clear_arena();
                let cx = fixed(800.0);
                let cy = fixed(500.0);
                g.sim.player.x = cx;
                g.sim.player.y = cy + Fixed::from_int(140);
                g.sim.player.vx = Fixed::from_int(80);
                g.sim.player.vy = Fixed::ZERO;
                g.sim.player.walk_cycle = Fixed::from_ratio(11, 10);
                g.sim.player.facing = -Fixed::PI * Fixed::HALF;
                g.sim.player.hp = g.sim.player.max_hp;
                // Equip 4 varied 3D weapons (melee sweep slash, pistol recoil, fireball, thrust spear)!
                g.sim.weapons.clear();
                let loadout = [
                    (
                        WeaponId::Sweep,
                        2u8,
                        Fixed::from_ratio(10, 100),
                        Fixed::from_ratio(6, 10),
                        Fixed::from_ratio(6, 10),
                    ),
                    (
                        WeaponId::Missile,
                        2u8,
                        Fixed::ZERO,
                        Fixed::from_ratio(54, 100),
                        Fixed::from_ratio(6, 10),
                    ),
                    (
                        WeaponId::Fireball,
                        2u8,
                        Fixed::ZERO,
                        Fixed::from_ratio(55, 100),
                        Fixed::from_ratio(6, 10),
                    ),
                    (
                        WeaponId::Thrust,
                        2u8,
                        Fixed::from_ratio(9, 100),
                        Fixed::from_ratio(6, 10),
                        Fixed::from_ratio(6, 10),
                    ),
                ];
                for (i, (def, tier, swing, cd, cd_tot)) in loadout.into_iter().enumerate() {
                    g.sim.weapons.push(sim::WeaponInst {
                        def,
                        tier,
                        ring_slot: i as u8,
                        cooldown: cd,
                        cooldown_total: cd_tot,
                        aim: Fixed::from_ratio(-157, 100),
                        swing,
                        swing_dir: Fixed::ONE,
                        idle_angle: Fixed::ZERO,
                    });
                }

                let make = |uid: u32,
                            kind: EnemyId,
                            role: sim::BossRole,
                            x: Fixed,
                            y: Fixed,
                            state: sim::AiState,
                            state_time: Fixed,
                            anim: Fixed,
                            phase: u8| {
                    sim::Enemy {
                        uid,
                        kind,
                        x,
                        y,
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kb_vx: Fixed::ZERO,
                        kb_vy: Fixed::ZERO,
                        hp: Fixed::from_int(5000),
                        max_hp: Fixed::from_int(5000),
                        radius: kind.def().radius,
                        // In 3D over-the-shoulder view looking along -y, bosses
                        // stand at y = cy - 45 facing +PI/2 (south, straight at camera!).
                        facing: Fixed::PI * Fixed::HALF,
                        elite: false,
                        state,
                        state_time,
                        attack_cd: Fixed::from_int(10),
                        hit_flash: Fixed::ZERO,
                        burn: Fixed::ZERO,
                        burn_dps: Fixed::ZERO,
                        burn_slot: p0nic::sim::NO_RING_SLOT,
                        chill: Fixed::ZERO,
                        anim,
                        phase,
                        dash_x: Fixed::ZERO,
                        dash_y: Fixed::ZERO,
                        alive: true,
                        boss_role: role,
                        posture: Fixed::ZERO,
                        stagger_timer: Fixed::ZERO,
                        stagger_count: 0,
                        dps_window: Fixed::ZERO,
                        phase_invuln: Fixed::ZERO,
                        charge_combo: 0,
                        charge_total: 0,
                        prop_ambush: false,
                    }
                };

                match scene.as_str() {
                    "rig_flagships_3d" | "rig_flagships_td" => {
                        let y = cy - Fixed::from_int(45);
                        g.sim.enemies.push(make(
                            9801,
                            EnemyId::KunIdol,
                            sim::BossRole::Standard,
                            cx - Fixed::from_int(175),
                            y,
                            sim::AiState::Chase,
                            Fixed::ZERO,
                            Fixed::from_ratio(8, 10),
                            0,
                        ));
                        g.sim.enemies.push(make(
                            9802,
                            EnemyId::KunIdol,
                            sim::BossRole::Standard,
                            cx - Fixed::from_int(58),
                            y,
                            sim::AiState::Dash,
                            Fixed::from_ratio(15, 100),
                            Fixed::from_ratio(15, 10),
                            1,
                        ));
                        g.sim.enemies.push(make(
                            9803,
                            EnemyId::MilkFrogKing,
                            sim::BossRole::Standard,
                            cx + Fixed::from_int(62),
                            y,
                            sim::AiState::Laugh,
                            Fixed::ZERO,
                            Fixed::from_ratio(4, 10),
                            0,
                        ));
                        g.sim.enemies.push(make(
                            9804,
                            EnemyId::MilkFrogKing,
                            sim::BossRole::Standard,
                            cx + Fixed::from_int(178),
                            y,
                            sim::AiState::Dash,
                            Fixed::from_ratio(31, 100),
                            Fixed::from_ratio(10, 10),
                            1,
                        ));
                        g.sim.boss_uid = Some(9803);
                    }
                    "rig_bosses_action_3d" => {
                        let y = cy - Fixed::from_int(45);
                        g.sim.boss_arena.pie_angle = Fixed::from_ratio(11, 10);
                        g.sim.enemies.push(make(
                            9811,
                            EnemyId::Butcher,
                            sim::BossRole::Standard,
                            cx - Fixed::from_int(180),
                            y,
                            sim::AiState::Windup,
                            Fixed::from_ratio(3, 10),
                            Fixed::ZERO,
                            0,
                        ));
                        g.sim.enemies.push(make(
                            9812,
                            EnemyId::TheDeadline,
                            sim::BossRole::Standard,
                            cx - Fixed::from_int(60),
                            y,
                            sim::AiState::Chase,
                            Fixed::ZERO,
                            Fixed::from_ratio(10, 10),
                            2,
                        ));
                        g.sim.enemies.push(make(
                            9813,
                            EnemyId::PieChartOverlord,
                            sim::BossRole::Standard,
                            cx + Fixed::from_int(62),
                            y,
                            sim::AiState::Windup,
                            Fixed::from_ratio(3, 10),
                            Fixed::from_ratio(12, 10),
                            1,
                        ));
                        g.sim.enemies.push(make(
                            9814,
                            EnemyId::Tyrant,
                            sim::BossRole::Standard,
                            cx + Fixed::from_int(182),
                            y,
                            sim::AiState::Windup,
                            Fixed::from_ratio(3, 10),
                            Fixed::ZERO,
                            1,
                        ));
                        g.sim.boss_uid = Some(9812);
                    }
                    "rig_endgame_3d" => {
                        let y = cy - Fixed::from_int(45);
                        g.sim.boss_arena.nasdaq_bull = true;
                        g.sim.boss_arena.sql_grid.active = true;
                        g.sim.enemies.push(make(
                            9821,
                            EnemyId::Tyrant,
                            sim::BossRole::DebtCollector,
                            cx - Fixed::from_int(180),
                            y,
                            sim::AiState::Windup,
                            Fixed::from_ratio(3, 10),
                            Fixed::ZERO,
                            0,
                        ));
                        g.sim.enemies.push(make(
                            9822,
                            EnemyId::Golem,
                            sim::BossRole::NasdaqBehemoth,
                            cx - Fixed::from_int(60),
                            y,
                            sim::AiState::Dash,
                            Fixed::from_ratio(2, 10),
                            Fixed::from_ratio(7, 10),
                            0,
                        ));
                        g.sim.enemies.push(make(
                            9823,
                            EnemyId::TheDeadline,
                            sim::BossRole::Undefined404,
                            cx + Fixed::from_int(62),
                            y,
                            sim::AiState::Chase,
                            Fixed::ZERO,
                            Fixed::from_ratio(12, 10),
                            1,
                        ));
                        g.sim.enemies.push(make(
                            9824,
                            EnemyId::Golem,
                            sim::BossRole::LegacyMonolith,
                            cx + Fixed::from_int(182),
                            y,
                            sim::AiState::Chase,
                            Fixed::ZERO,
                            Fixed::from_ratio(10, 10),
                            1,
                        ));
                        g.sim.boss_uid = Some(9824);
                    }
                    _ => {
                        let y = cy - Fixed::from_int(45);
                        g.sim.boss_arena.blackout = false;
                        g.sim.enemies.push(make(
                            9831,
                            EnemyId::Golem,
                            sim::BossRole::Standard,
                            cx - Fixed::from_int(180),
                            y,
                            sim::AiState::Windup,
                            Fixed::from_ratio(3, 10),
                            Fixed::ZERO,
                            0,
                        ));
                        g.sim.enemies.push(make(
                            9832,
                            EnemyId::ProdOutage,
                            sim::BossRole::Standard,
                            cx - Fixed::from_int(60),
                            y,
                            sim::AiState::Chase,
                            Fixed::ZERO,
                            Fixed::from_ratio(9, 10),
                            1,
                        ));
                        g.sim.enemies.push(make(
                            9833,
                            EnemyId::ScopeCreep,
                            sim::BossRole::Standard,
                            cx + Fixed::from_int(62),
                            y,
                            sim::AiState::Windup,
                            Fixed::from_ratio(3, 10),
                            Fixed::from_ratio(6, 10),
                            0,
                        ));
                        g.sim.enemies.push(make(
                            9834,
                            EnemyId::TheBurnout,
                            sim::BossRole::Standard,
                            cx + Fixed::from_int(182),
                            y,
                            sim::AiState::Chase,
                            Fixed::ZERO,
                            Fixed::from_ratio(11, 10),
                            2,
                        ));
                        // Foreground signature animated mobs: MilkFrog (Laugh), Capybara (Tangerine)!
                        g.sim.enemies.push(make(
                            9835,
                            EnemyId::MilkFrog,
                            sim::BossRole::Standard,
                            cx - Fixed::from_int(105),
                            cy + Fixed::from_int(55),
                            sim::AiState::Laugh,
                            Fixed::ZERO,
                            Fixed::from_ratio(4, 10),
                            0,
                        ));
                        g.sim.enemies.push(make(
                            9836,
                            EnemyId::Capybara,
                            sim::BossRole::Standard,
                            cx + Fixed::from_int(105),
                            cy + Fixed::from_int(55),
                            sim::AiState::Chase,
                            Fixed::ZERO,
                            Fixed::from_ratio(8, 10),
                            0,
                        ));
                        g.sim.boss_uid = Some(9831);
                    }
                }
                let (bw, bh) = g.sim.world_bounds();
                g.fx.follow(
                    [cx, Fixed::ZERO, cy + Fixed::from_int(35)],
                    [fixed(260.0), fixed(260.0)],
                    [bw, bh],
                    1000,
                );
            });
            mock::advance_ms(32);
            app.tick();
        }
        "qa_boss_intro" => {
            use p0nic::data::EnemyId;
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.set_autoplay(Autoplay::Off);
            game.update(|g| {
                g.sim.enemies.clear();
                g.sim.hazards.clear();
                g.sim.projectiles.clear();
                let cx = fixed(800.0);
                let cy = fixed(500.0);
                g.sim.player.x = cx;
                g.sim.player.y = cy + Fixed::from_int(110);
                g.sim.player.facing = Fixed::PI * Fixed::HALF;
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                let boss = sim::Enemy {
                    uid: 9950,
                    kind: EnemyId::Tyrant,
                    radius: EnemyId::Tyrant.def().radius,
                    x: cx,
                    y: cy - Fixed::from_int(20),
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(99_999),
                    max_hp: Fixed::from_int(99_999),
                    facing: -Fixed::PI * Fixed::HALF,
                    elite: false,
                    state: sim::AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::from_int(10),
                    hit_flash: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    burn_dps: Fixed::ZERO,
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::from_ratio(8, 10),
                    phase: 1,
                    dash_x: Fixed::ZERO,
                    dash_y: Fixed::ZERO,
                    alive: true,
                    boss_role: sim::BossRole::Undefined404,
                    posture: Fixed::ZERO,
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                };
                g.sim.boss_uid = Some(boss.uid);
                g.sim.enemies.push(boss);
                g.cine = p0nic::model::Cine::BossIntro {
                    boss: EnemyId::Tyrant,
                    major: true,
                };
                g.cine_role = Some(sim::BossRole::Undefined404);
                g.cine_ms = 650;
                g.cine_len_ms = 1_800;
            });
            mock::advance_ms(16);
            app.tick();
        }
        "qa_3d_occlusion" => {
            use p0nic::data::EnemyId;
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.set_autoplay(Autoplay::Off);
            let px = fixed(800.0);
            let py = fixed(380.0);
            let bx = fixed(800.0);
            let by = fixed(525.0);
            game.update(|g| {
                g.skip_cine();
                g.sim.enemies.clear();
                g.sim.hazards.clear();
                g.sim.projectiles.clear();
                g.sim.player.x = px;
                g.sim.player.y = py;
                g.sim.player.facing = Fixed::PI * Fixed::HALF;
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                let boss = sim::Enemy {
                    uid: 9960,
                    kind: EnemyId::TheDeadline,
                    radius: EnemyId::TheDeadline.def().radius,
                    x: bx,
                    y: by,
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(99_999),
                    max_hp: Fixed::from_int(99_999),
                    facing: -Fixed::PI * Fixed::HALF,
                    elite: false,
                    state: sim::AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::from_int(10),
                    hit_flash: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    burn_dps: Fixed::ZERO,
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::from_ratio(6, 10),
                    phase: 1,
                    dash_x: Fixed::ZERO,
                    dash_y: Fixed::ZERO,
                    alive: true,
                    boss_role: sim::BossRole::Standard,
                    posture: Fixed::ZERO,
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                };
                g.sim.boss_uid = Some(boss.uid);
                g.sim.enemies.push(boss);
                // 3 AlarmNodes activate the 3D orbiting mechanic-shell halo around TheDeadline.
                for (i, (dx, dy)) in [(-140, 40), (140, 40), (0, 145)].into_iter().enumerate() {
                    g.sim.boss_arena.nodes[i] = sim::BossNode {
                        active: true,
                        kind: sim::BossNodeKind::AlarmNode,
                        x: bx + Fixed::from_int(dx),
                        y: by + Fixed::from_int(dy),
                        radius: Fixed::from_int(18),
                        hp: Fixed::from_int(120),
                        max_hp: Fixed::from_int(120),
                        timer: Fixed::ZERO,
                        aux: Fixed::ZERO,
                    };
                }
            });
            game.toggle_camera();
            for _ in 0..85 {
                game.update(|g| {
                    g.sim.player.x = px;
                    g.sim.player.y = py;
                    g.sim.player.hp = g.sim.player.max_hp;
                    if let Some(b) = g.sim.enemies.first_mut() {
                        b.x = bx;
                        b.y = by;
                        b.vx = Fixed::ZERO;
                        b.vy = Fixed::ZERO;
                    }
                    g.sim.projectiles.clear();
                    g.sim.hazards.clear();
                });
                mock::advance_ms(16);
                app.tick();
            }
            // Inject explicit depth-test fixtures right before render:
            // - Cyan laser beam + bright fireballs STRICTLY BEHIND the Boss (y = by + 48) -> MUST be occluded behind Boss!
            // - Warm gold laser beam + plasma orbs STRICTLY IN FRONT of the Boss (y = by - 44) -> MUST paint over Boss!
            game.update(|g| {
                let make_proj =
                    |x: Fixed, y: Fixed, vx: Fixed, style: sim::ProjStyle, len: Fixed| {
                        sim::Projectile {
                            x,
                            y,
                            vx,
                            vy: Fixed::ZERO,
                            radius: Fixed::from_int(10),
                            damage: Fixed::ZERO,
                            crit: false,
                            pierce_left: 0,
                            life: Fixed::from_int(5),
                            from_player: true,
                            weapon: None,
                            style,
                            explosion: Fixed::ZERO,
                            burn: Fixed::ZERO,
                            chill: Fixed::ZERO,
                            chain: 0,
                            last_hit: 0,
                            hit_count: 0,
                            len,
                            path: [(Fixed::ZERO, Fixed::ZERO); 8],
                            path_n: 0,
                            accel: Fixed::ZERO,
                            sway: Fixed::ZERO,
                            delay: Fixed::ZERO,
                            ast: sim::AstFlags::default(),
                            slot: 0,
                            recurse_depth: 0,
                            bounce_left: 0,
                            orbit_timer: Fixed::ZERO,
                            orbit_angle: Fixed::ZERO,
                        }
                    };
                // BEHIND Boss (y = by + 48): bright horizontal cyan laser & fireballs passing behind torso!
                g.sim.projectiles.push(make_proj(
                    bx,
                    by + Fixed::from_int(48),
                    Fixed::from_int(850),
                    sim::ProjStyle::Laser,
                    Fixed::from_int(240),
                ));
                for dx in [-85, -45, -10, 25, 65] {
                    g.sim.projectiles.push(make_proj(
                        bx + Fixed::from_int(dx),
                        by + Fixed::from_int(42),
                        Fixed::from_int(10),
                        sim::ProjStyle::Fireball,
                        Fixed::ZERO,
                    ));
                }
                // IN FRONT of Boss (y = by - 44): crimson laser & glowing orbs crossing cleanly over Boss!
                let mut front_laser = make_proj(
                    bx,
                    by - Fixed::from_int(44),
                    Fixed::from_int(800),
                    sim::ProjStyle::Laser,
                    Fixed::from_int(220),
                );
                front_laser.from_player = false;
                g.sim.projectiles.push(front_laser);
                for dx in [-60, -15, 30] {
                    let mut orb = make_proj(
                        bx + Fixed::from_int(dx),
                        by - Fixed::from_int(38),
                        Fixed::from_int(10),
                        sim::ProjStyle::BigOrb,
                        Fixed::ZERO,
                    );
                    orb.from_player = false;
                    g.sim.projectiles.push(orb);
                }
                // Active Boss rotating laser pointing diagonally BEHIND-RIGHT (+60 deg from +x = away from camera!)
                g.sim.boss_arena.laser = sim::BossLaser {
                    active: true,
                    origin_x: bx,
                    origin_y: by,
                    angle: Fixed::from_ratio(105, 100), // ~60° into +x/+y (receding behind Boss!)
                    angular_vel: Fixed::ZERO,
                    charge_timer: Fixed::ZERO,
                    active_timer: Fixed::from_int(3),
                    length: Fixed::from_int(340),
                    width: Fixed::from_int(18),
                    tick_cd: Fixed::ZERO,
                    oscillate: false,
                    half_time: Fixed::ZERO,
                };
                g.sim.boss_arena.laser_uid = Some(9960);
            });
            mock::advance_ms(16);
            app.tick();
        }
        "qa_3d_pitch_far" | "qa_3d_pitch_close" | "qa_3d_pitch_leap" => {
            use p0nic::data::EnemyId;
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.set_autoplay(Autoplay::Off);
            let dist = if scene == "qa_3d_pitch_far" { 340 } else { 90 };
            let leap = scene == "qa_3d_pitch_leap";
            let px = fixed(800.0);
            let py = fixed(340.0);
            let bx = fixed(800.0);
            let by = py + Fixed::from_int(dist);
            game.update(|g| {
                g.skip_cine();
                g.sim.enemies.clear();
                g.sim.hazards.clear();
                g.sim.projectiles.clear();
                g.sim.player.x = px;
                g.sim.player.y = py;
                g.sim.player.facing = Fixed::PI * Fixed::HALF;
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                let boss = sim::Enemy {
                    uid: 9970,
                    kind: EnemyId::MilkFrogKing,
                    radius: EnemyId::MilkFrogKing.def().radius,
                    x: bx,
                    y: by,
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(99_999),
                    max_hp: Fixed::from_int(99_999),
                    facing: -Fixed::PI * Fixed::HALF,
                    elite: false,
                    state: if leap {
                        sim::AiState::Dash
                    } else {
                        sim::AiState::Chase
                    },
                    state_time: if leap {
                        Fixed::from_ratio(31, 100)
                    } else {
                        Fixed::ZERO
                    },
                    attack_cd: Fixed::from_int(10),
                    hit_flash: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    burn_dps: Fixed::ZERO,
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::from_ratio(7, 10),
                    phase: 1,
                    dash_x: Fixed::ZERO,
                    dash_y: Fixed::ZERO,
                    alive: true,
                    boss_role: sim::BossRole::Standard,
                    posture: Fixed::ZERO,
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                };
                g.sim.boss_uid = Some(boss.uid);
                g.sim.enemies.push(boss);
            });
            game.toggle_camera();
            for _ in 0..100 {
                game.update(|g| {
                    g.sim.player.x = px;
                    g.sim.player.y = py;
                    g.sim.player.hp = g.sim.player.max_hp;
                    g.sim.projectiles.clear();
                    g.sim.hazards.clear();
                    if let Some(b) = g.sim.enemies.first_mut() {
                        b.x = bx;
                        b.y = by;
                        b.vx = Fixed::ZERO;
                        b.vy = Fixed::ZERO;
                        b.state = if leap {
                            sim::AiState::Dash
                        } else {
                            sim::AiState::Chase
                        };
                        b.state_time = if leap {
                            Fixed::from_ratio(31, 100)
                        } else {
                            Fixed::ZERO
                        };
                    }
                });
                mock::advance_ms(16);
                app.tick();
            }
        }
        "qa_3d_toasts" => {
            use p0nic::data::EnemyId;
            game.set_mode(sim::RunMode::Classic);
            enter_arena(&game);
            game.set_autoplay(Autoplay::Off);
            let px = fixed(800.0);
            let py = fixed(380.0);
            let bx = fixed(800.0);
            let by = fixed(565.0);
            game.update(|g| {
                g.skip_cine();
                g.sim.enemies.clear();
                g.sim.hazards.clear();
                g.sim.projectiles.clear();
                g.sim.player.x = px;
                g.sim.player.y = py;
                g.sim.player.facing = Fixed::PI * Fixed::HALF;
                g.sim.player.max_hp = Fixed::from_int(9999);
                g.sim.player.hp = Fixed::from_int(9999);
                g.fx.combo_count = 82;
                g.fx.combo_ms = 4_000;
                let boss = sim::Enemy {
                    uid: 9980,
                    kind: EnemyId::Brood,
                    radius: EnemyId::Brood.def().radius,
                    x: bx,
                    y: by,
                    vx: Fixed::ZERO,
                    vy: Fixed::ZERO,
                    kb_vx: Fixed::ZERO,
                    kb_vy: Fixed::ZERO,
                    hp: Fixed::from_int(1200),
                    max_hp: Fixed::from_int(6000),
                    facing: -Fixed::PI * Fixed::HALF,
                    elite: false,
                    state: sim::AiState::Chase,
                    state_time: Fixed::ZERO,
                    attack_cd: Fixed::from_int(10),
                    hit_flash: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    burn_dps: Fixed::ZERO,
                    burn_slot: p0nic::sim::NO_RING_SLOT,
                    chill: Fixed::ZERO,
                    anim: Fixed::from_ratio(5, 10),
                    phase: 2,
                    dash_x: Fixed::ZERO,
                    dash_y: Fixed::ZERO,
                    alive: true,
                    boss_role: sim::BossRole::Standard,
                    posture: Fixed::ZERO,
                    stagger_timer: Fixed::ZERO,
                    stagger_count: 0,
                    dps_window: Fixed::ZERO,
                    phase_invuln: Fixed::ZERO,
                    charge_combo: 0,
                    charge_total: 0,
                    prop_ambush: false,
                };
                g.sim.boss_uid = Some(boss.uid);
                g.sim.enemies.push(boss);
            });
            game.toggle_camera();
            for _ in 0..90 {
                game.update(|g| {
                    g.skip_cine();
                    g.sim.player.x = px;
                    g.sim.player.y = py;
                    g.sim.player.hp = g.sim.player.max_hp;
                    g.fx.combo_count = 82;
                    g.fx.combo_ms = 4_000;
                    if let Some(b) = g.sim.enemies.first_mut() {
                        b.x = bx;
                        b.y = by;
                        b.vx = Fixed::ZERO;
                        b.vy = Fixed::ZERO;
                    }
                    g.sim.projectiles.clear();
                    g.sim.hazards.clear();
                });
                mock::advance_ms(16);
                app.tick();
            }
            game.update(|g| {
                g.push_toast(p0nic::model::ToastKind::SurfaceReaction(
                    sim::ElementReactionKind::IcedAmericano,
                ));
                g.push_toast(p0nic::model::ToastKind::SurfaceReaction(
                    sim::ElementReactionKind::BurningOil,
                ));
                g.push_toast(p0nic::model::ToastKind::SurfaceReaction(
                    sim::ElementReactionKind::SteamMist,
                ));
            });
            for _ in 0..3 {
                mock::advance_ms(16);
                app.tick();
            }
        }
        other => panic!("unknown scene {other:?}"),
    }

    // Pin the player's facing (degrees, sim space: 0 = +x, 90 = +y) so the
    // rendered pose can be checked against the movement direction.
    if let Some(deg) = facing {
        game.set_autoplay(Autoplay::Off);
        game.update(|g| {
            g.sim.player.facing = Fixed::from_int(deg) * Fixed::PI / Fixed::from_int(180);
        });
    }

    for _ in 0..frames {
        mock::advance_ms(16);
        app.tick();
    }

    let pixels = last.borrow();
    assert_eq!(
        pixels.len(),
        phys_w as usize * phys_h as usize * 4,
        "framebuffer size"
    );
    if let Some(parent) = std::path::Path::new(&out).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // `--crop N` keeps only the centred N×N physical block, so one actor can be
    // inspected closely without writing a full-size frame.
    let cropped = crop.map(|n| {
        let n = n.min(phys_w).min(phys_h);
        let x0 = (phys_w - n) / 2;
        let y0 = (phys_h - n) / 2;
        let mut buf = Vec::with_capacity(n as usize * n as usize * 4);
        for row in 0..n {
            let start = ((y0 + row) as usize * phys_w as usize + x0 as usize) * 4;
            buf.extend_from_slice(&pixels[start..start + n as usize * 4]);
        }
        (n, buf)
    });
    let (out_w, out_h, data) = match &cropped {
        Some((n, buf)) => (u32::from(*n), u32::from(*n), buf.as_slice()),
        None => (u32::from(phys_w), u32::from(phys_h), pixels.as_slice()),
    };
    write_png(&out, out_w, out_h, data);
    println!(
        "wrote {out} ({out_w}x{out_h}, scale={scale}, scene={scene}, lang={lang:?}, {frames} frames)"
    );
}

fn enter_arena(game: &GameHandle) {
    game.confirm();
    game.confirm();
    game.confirm();
}

/// Fast-forward the simulation through the public sim API (no rendering), letting
/// the bot steer and clear menus, until `pred` holds; then render a few frames.
fn play_until<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    game: &GameHandle,
    pred: impl Fn(&Game) -> bool,
    max_steps: usize,
) {
    game.set_autoplay(Autoplay::All);
    game.update(|g| {
        for _ in 0..max_steps {
            if pred(g) {
                break;
            }
            let input = sim::bot_move(&g.sim);
            g.sim.step(FIXED_DT, input);
            for event in g.sim.drain_events() {
                g.fx.ingest(&event);
            }
            sim::bot_menu(&mut g.sim);
            g.fx.tick(16);
            // Snapshot setup: keep the bot alive so it reaches the target wave.
            g.sim.player.hp = g.sim.player.max_hp;
        }
        // Gather: centre the player, bring the boss on-screen, let actors converge.
        g.sim.player.x = fixed(800.0);
        g.sim.player.y = fixed(500.0);
        if let Some(boss) = g.sim.boss_uid
            && let Some(enemy) = g.sim.enemies.iter_mut().find(|e| e.uid == boss)
        {
            enemy.x = fixed(980.0);
            enemy.y = fixed(380.0);
        }
        for _ in 0..30 {
            g.sim.step(
                FIXED_DT,
                MoveInput {
                    x: Fixed::ZERO,
                    y: Fixed::ZERO,
                },
            );
            for event in g.sim.drain_events() {
                g.fx.ingest(&event);
            }
            g.fx.tick(16);
            g.sim.player.hp = g.sim.player.max_hp;
        }
        let target = [fixed(800.0), Fixed::ZERO, fixed(500.0)];
        let (bw, bh) = g.sim.world_bounds();
        g.fx.follow(target, [fixed(400.0), fixed(400.0)], [bw, bh], 1000);
    });
    for _ in 0..30 {
        mock::advance_ms(16);
        app.tick();
    }
}

fn advance_to_phase<B: Surface, F: RendererFactory<B>>(
    app: &mut App<B, F>,
    game: &GameHandle,
    phase: Phase,
) {
    for _ in 0..4000 {
        if game.hud().phase == phase {
            return;
        }
        game.update(|g| g.sim.player.hp = g.sim.player.max_hp);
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
