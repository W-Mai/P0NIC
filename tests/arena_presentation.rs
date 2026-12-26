//! Arena presentation tests: actor batch and member cap, follow-camera
//! centring, projection consistency, and the fixed-capacity effect pools.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::ui::ComputedRect;
use mirui_sprite_stack::StackVisual;
use p0nic::install;
use p0nic::model::{Autoplay, GameHandle, fixed};
use p0nic::sim::{self, FIXED_DT, Phase, SimEvent};
use p0nic::view::Fx;
use p0nic::view::arena::camera::{self, project};
use p0nic::view::arena::ground::ArenaGround;

fn enter_arena(game: &GameHandle) {
    game.set_mode(sim::RunMode::Classic);
    game.confirm();
    game.confirm();
    game.confirm();
}

fn tick<B: Surface, F: RendererFactory<B>>(app: &mut App<B, F>, frames: u32) {
    for _ in 0..frames {
        mock::advance_ms(16);
        app.tick();
    }
}

#[test]
fn fx_pools_ingest_and_decay_without_allocating() {
    let mut fx = Fx::new();
    fx.ingest(&SimEvent::EnemyHit {
        uid: 1,
        x: fixed(100.0),
        y: fixed(100.0),
        amount: fixed(12.0),
        crit: true,
        weapon: None,
    });
    fx.ingest(&SimEvent::Explosion {
        x: fixed(200.0),
        y: fixed(200.0),
        radius: fixed(60.0),
        friendly: true,
    });
    assert!(fx.numbers().count() >= 1, "hit spawns a damage number");
    assert!(fx.rings().count() >= 1, "explosion spawns a ring");
    assert!(fx.sparks().count() >= 1, "hit spawns sparks");
    assert!(fx.shake > 0.0, "explosion shakes");
    // Long after their lifetimes everything has decayed.
    fx.tick(2000);
    assert_eq!(fx.numbers().count(), 0);
    assert_eq!(fx.rings().count(), 0);
    assert_eq!(fx.sparks().count(), 0);
    assert_eq!(fx.shake, 0.0);
}

#[test]
fn stage_batches_members_and_respects_cap() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    enter_arena(&game);
    tick(&mut app, 12);
    app.render().unwrap();
    assert!(
        game.read(|g| g.fx.actor_stacks().len()) >= 1,
        "player member"
    );

    // Fast-forward through the public sim API so enemies spawn.
    game.set_autoplay(Autoplay::All);
    game.update(|g| {
        for _ in 0..1200 {
            let input = sim::bot_move(&g.sim);
            g.sim.step(FIXED_DT, input);
            for event in g.sim.drain_events() {
                g.fx.ingest(&event);
            }
            sim::bot_menu(&mut g.sim);
            g.sim.player.hp = g.sim.player.max_hp;
        }
    });
    tick(&mut app, 20);
    let members = game.read(|g| g.fx.actor_stacks().len());
    assert!(members >= 1);
    assert!(members <= 128, "member cap exceeded: {members}");
}

#[test]
fn follow_camera_centres_the_player() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    enter_arena(&game);
    // Let the camera converge on the player.
    tick(&mut app, 90);
    app.render().unwrap();

    let rect = app
        .world
        .query::<ComputedRect>()
        .iter()
        .find(|(entity, _)| app.world.has::<ArenaGround>(*entity))
        .map(|(_, rect)| rect.0)
        .expect("ground rect");
    let (cam, px, py) =
        game.read(|g| (g.fx.camera(), fixed(g.sim.player.x), fixed(g.sim.player.y)));
    // The player projects to the viewport centre once the camera has converged.
    let centre = project(cam, rect, [px, Fixed::ZERO, py]).expect("player on screen");
    let cx = rect.x + rect.w / 2;
    let cy = rect.y + rect.h / 2;
    assert!(
        (centre.x - cx).abs() < Fixed::from_int(24),
        "player centred x"
    );
    assert!(
        (centre.y - cy).abs() < Fixed::from_int(40),
        "player centred y"
    );
    // Camera stays inside the arena.
    assert!(cam.center[0] >= Fixed::ZERO && cam.center[0] <= fixed(sim::ARENA_W));
    assert!(cam.center[2] >= Fixed::ZERO && cam.center[2] <= fixed(sim::ARENA_H));
    let _ = camera::resolution();
}

/// Run with `cargo test --release bench_crowded -- --ignored --nocapture`.
#[test]
#[ignore]
fn bench_crowded_frame_time() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    enter_arena(&game);
    game.set_autoplay(Autoplay::All);
    game.update(|g| {
        for _ in 0..20000 {
            if g.sim.wave >= 10 && g.sim.phase == Phase::Arena && g.sim.enemies.len() >= 25 {
                break;
            }
            let input = sim::bot_move(&g.sim);
            g.sim.step(FIXED_DT, input);
            for event in g.sim.drain_events() {
                g.fx.ingest(&event);
            }
            sim::bot_menu(&mut g.sim);
            g.sim.player.hp = g.sim.player.max_hp;
        }
    });
    tick(&mut app, 30);
    let n = 100u32;
    let start = std::time::Instant::now();
    tick(&mut app, n);
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(n);
    let (enemies, members) = (
        game.read(|g| g.sim.enemies.len()),
        game.read(|g| g.fx.actor_stacks().len()),
    );
    println!("crowded frame: {enemies} enemies, {members} members, {ms:.2} ms/frame");
}

#[test]
fn shadows_pair_with_stage_and_boss_bar_sits_above() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    enter_arena(&game);
    game.set_autoplay(Autoplay::All);
    game.update(|g| {
        for _ in 0..4000 {
            if g.sim.boss_uid.is_some() && g.sim.phase == Phase::Arena {
                break;
            }
            let input = sim::bot_move(&g.sim);
            g.sim.step(FIXED_DT, input);
            for event in g.sim.drain_events() {
                g.fx.ingest(&event);
            }
            sim::bot_menu(&mut g.sim);
            g.sim.player.hp = g.sim.player.max_hp;
        }
    });
    tick(&mut app, 20);

    // Every shadow the ground draws comes from the same visible set the stage
    // reconciles, so member count and visible count agree (no orphan shadows).
    let (visible, members) = (
        game.read(|g| g.fx.visible_count),
        game.read(|g| g.fx.actor_stacks().len()),
    );
    assert_eq!(visible, members, "shadows and stage members must pair");
    assert!(visible >= 1);

    // The boss health-bar anchor projects above the boss's ground position.
    let rect = app
        .world
        .query::<ComputedRect>()
        .iter()
        .find(|(e, _)| app.world.has::<ArenaGround>(*e))
        .map(|(_, r)| r.0)
        .expect("ground rect");
    let above = game.read(|g| {
        let boss = g
            .sim
            .boss_uid
            .and_then(|uid| g.sim.enemies.iter().find(|e| e.uid == uid && e.alive))
            .or_else(|| g.sim.enemies.iter().find(|e| e.alive));
        let Some(boss) = boss else { return false };
        let model = p0nic::view::models::model(p0nic::view::models::ModelKind::Enemy(boss.kind));
        let head = Fixed::from_int(i32::from(model.layers))
            * Fixed::from_ratio(model.stack.spacing_q8(), 256);
        let cam = g.fx.camera();
        let bar = project(cam, rect, [fixed(boss.x), head, fixed(boss.y)]);
        let ground = project(cam, rect, [fixed(boss.x), Fixed::ZERO, fixed(boss.y)]);
        match (bar, ground) {
            (Some(b), Some(gr)) => b.y < gr.y,
            _ => false,
        }
    });
    assert!(above, "boss bar anchor must project above the boss");
}

#[test]
fn every_on_screen_actor_has_a_stage_member() {
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    enter_arena(&game);
    game.set_autoplay(Autoplay::All);
    game.update(|g| {
        for _ in 0..20000 {
            if g.sim.wave >= 10 && g.sim.phase == Phase::Arena && g.sim.enemies.len() >= 25 {
                break;
            }
            let input = sim::bot_move(&g.sim);
            g.sim.step(FIXED_DT, input);
            for event in g.sim.drain_events() {
                g.fx.ingest(&event);
            }
            sim::bot_menu(&mut g.sim);
            g.sim.player.hp = g.sim.player.max_hp;
        }
    });
    tick(&mut app, 20);
    let (visible, onscreen) = game.read(|g| {
        let cam = g.fx.camera();
        let half = camera::visible_half(cam, g.fx.view_rect);
        let mut n = 0;
        for e in &g.sim.enemies {
            if !e.alive {
                continue;
            }
            if (fixed(e.x) - cam.center[0]).abs() <= half[0]
                && (fixed(e.y) - cam.center[2]).abs() <= half[1]
            {
                n += 1;
            }
        }
        (g.fx.visible_count, n)
    });
    let mut sampled = game.read(|g| {
        assert_eq!(g.fx.actor_stacks().len(), visible);
        g.fx.actor_stacks()
            .filter(|stack| {
                let level = stack.levels()[0];
                (0..level.layer_count()).any(|z| level.layer(z).is_some_and(|row| !row.is_empty()))
            })
            .count()
    });
    assert_eq!(
        sampled, visible,
        "every visible actor has a populated stack"
    );
    let mut livefield = 0;
    let mut other = 0;
    for (_, v) in app.world.query::<StackVisual>().iter() {
        match v.geometry() {
            mirui_sprite_stack::Geometry::Sampled(_) => sampled += 1,
            mirui_sprite_stack::Geometry::LiveField(_) => livefield += 1,
            _ => other += 1,
        }
    }
    println!(
        "diag: visible={visible} onscreen_enemies={onscreen} sampled={sampled} livefield={livefield} other={other}"
    );
    // Real-world membership: every drawable stage member is a sampled visual,
    // and the member count equals the shared shadow/bar list length plus the
    // decorative card models the HUD mounts (the boss portrait).
    assert_eq!(
        sampled + livefield + other,
        visible + usize::try_from(p0nic::view::menu::mounted_cards()).unwrap()
    );
    assert_eq!(livefield, 0, "no unresolved placeholder members");
    // Every actor inside the camera's visible rect must be in the member list.
    let missing = game.read(|g| {
        let cam = g.fx.camera();
        let half = camera::visible_half(cam, g.fx.view_rect);
        let mut n = 0;
        for e in &g.sim.enemies {
            if !e.alive {
                continue;
            }
            if (fixed(e.x) - cam.center[0]).abs() <= half[0]
                && (fixed(e.y) - cam.center[2]).abs() <= half[1]
                && !g.fx.visible[..g.fx.visible_count].contains(&e.uid)
            {
                n += 1;
            }
        }
        n
    });
    assert_eq!(missing, 0, "on-screen actor without a stage member");
    assert!(visible > onscreen, "player + on-screen enemies listed");
}

#[test]
#[ignore]
fn diag_painted_pixels_per_member() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let _clock = mock::install();
    mock::set_ms(0);
    let last = Rc::new(RefCell::new(Vec::<u8>::new()));
    let sink = Rc::clone(&last);
    let surface =
        mirui::surface::framebuf::FramebufSurface::new(1280, 720, move |buf: &[u8], _| {
            if let Ok(mut slot) = sink.try_borrow_mut() {
                slot.clear();
                slot.extend_from_slice(buf);
            }
        });
    let mut app = App::new(surface);
    let game = install(&mut app);
    enter_arena(&game);
    game.set_autoplay(Autoplay::All);
    game.update(|g| {
        for _ in 0..20000 {
            if g.sim.wave >= 10 && g.sim.phase == Phase::Arena && g.sim.enemies.len() >= 25 {
                break;
            }
            let input = sim::bot_move(&g.sim);
            g.sim.step(FIXED_DT, input);
            for event in g.sim.drain_events() {
                g.fx.ingest(&event);
            }
            sim::bot_menu(&mut g.sim);
            g.sim.player.hp = g.sim.player.max_hp;
        }
        g.sim.player.x = fixed(800.0);
        g.sim.player.y = fixed(500.0);
        g.fx.shake = 0.0;
        for _ in 0..30 {
            g.sim.step(
                FIXED_DT,
                sim::MoveInput {
                    x: Fixed::ZERO,
                    y: Fixed::ZERO,
                },
            );
            g.sim.player.hp = g.sim.player.max_hp;
        }
    });
    tick(&mut app, 30);
    let pixels = last.borrow().clone();
    let rows = game.read(|g| {
        let cam = g.fx.camera();
        let view = g.fx.view_rect;
        let mut out = Vec::new();
        for &uid in &g.fx.visible[..g.fx.visible_count] {
            let (x, y, kind) = if uid == p0nic::view::arena::stage::PLAYER_UID {
                (g.sim.player.x, g.sim.player.y, p0nic::view::models::ModelKind::Player(g.sim.config.character))
            } else {
                match g.sim.enemies.iter().find(|e| e.uid == uid) {
                    Some(e) => (e.x, e.y, p0nic::view::models::ModelKind::Enemy(e.kind)),
                    None => continue,
                }
            };
            let m = p0nic::view::models::model(kind);
            let pivot = project(cam, view, [fixed(x), Fixed::ZERO, fixed(y)]);
            let spacing = Fixed::from_ratio(m.stack.spacing_q8(), 256);
            let head = Fixed::from_int(i32::from(m.layers)) * spacing;
            let top = project(cam, view, [fixed(x), head, fixed(y)]);
            let painted = match (pivot, top) {
                (Some(c), Some(t)) => {
                    let r = m.radius * Fixed::from_int(4);
                    let x0 = (c.x - r).to_int().max(0);
                    let x1 = (c.x + r).to_int().min(1279);
                    let y0 = (t.y - r).to_int().max(0);
                    let y1 = (c.y + r).to_int().min(719);
                    let mut n = 0u32;
                    for py in y0..=y1 {
                        for px in x0..=x1 {
                            let i = (py as usize * 1280 + px as usize) * 4;
                            let rgb = [pixels[i], pixels[i + 1], pixels[i + 2]];
                            let packed = u32::from_le_bytes([rgb[0], rgb[1], rgb[2], 255]);
                            if m.light.contains(&packed) || m.dark.contains(&packed) {
                                n += 1;
                            }
                        }
                    }
                    n
                }
                _ => 0,
            };
            out.push(format!(
                "uid={uid} pos=({x},{y}) pivot={pivot:?} top={top:?} scale={} spacing={spacing} layers={} painted={painted}",
                cam.scale, m.layers
            ));
        }
        out
    });
    for line in rows {
        println!("{line}");
    }
}

#[test]
fn touch_interaction_stays_below_skills_and_is_tappable() {
    use mirui::input::event::input::PointerKind;
    use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
    use mirui::surface::InputEvent;
    use mirui::ui::widgets::Text;
    use p0nic::data::ItemId;
    use p0nic::input::InputMode;

    let _clock = mock::install();
    for (w, h) in [(548, 278), (360, 680)] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        enter_arena(&game);
        game.update(|g| {
            g.skip_cine();
            g.set_input_mode(InputMode::Touch);
            g.set_lang(p0nic::i18n::Lang::En);
            g.sim.player.materials = 100;
            g.sim.active.macro_slot = Some(p0nic::data::HotfixMacroId::HotfixShield);
            let (x, y) = (g.sim.player.x, g.sim.player.y);
            assert!(g.sim.spawn_pedestal(
                sim::OfferKind::Item(ItemId::LifeStone, 1),
                x + Fixed::from_int(40),
                y,
                52,
                0,
                false,
                false
            ));
        });
        tick(&mut app, 5);
        let button = app
            .world
            .query::<Text>()
            .iter()
            .find_map(|(e, t)| {
                let rect = app.world.get::<ComputedRect>(e)?.0;
                (rect.w > Fixed::ZERO && t.resolve(None) == "Buy (52)").then_some(rect)
            })
            .expect("buy price in the touch dock");
        let (x, y) = (button.x + button.w / 2, button.y + button.h / 2);
        // Elevated prominently above the bottom bezel so mobile players immediately
        // notice pickups/shops without overlapping the Touch Action Arc (Dash/Macro).
        assert!(
            button.y + button.h <= Fixed::from(h) - Fixed::from_int(52),
            "{w}x{h}: touch prompt {button:?} should be elevated above the bottom bezel"
        );
        assert!(button.x >= Fixed::ZERO && button.x + button.w <= Fixed::from(w));
        assert!(button.y >= Fixed::ZERO);
        let touch_btn = |role: p0nic::ui::touch_hud::TouchHudRole| {
            app.world
                .query::<p0nic::ui::touch_hud::TouchHudButton>()
                .iter()
                .find_map(|(e, b)| {
                    let rect = app.world.get::<ComputedRect>(e)?.0;
                    (b.role == role && rect.w > Fixed::ZERO).then_some(rect)
                })
                .unwrap_or_else(|| panic!("{w}x{h}: missing touch button {role:?}"))
        };
        let dash = touch_btn(p0nic::ui::touch_hud::TouchHudRole::Dash);
        let macro_btn = touch_btn(p0nic::ui::touch_hud::TouchHudRole::Macro);
        for other in [dash, macro_btn] {
            let disjoint = button.x + button.w <= other.x
                || other.x + other.w <= button.x
                || button.y + button.h <= other.y
                || other.y + other.h <= button.y;
            assert!(
                disjoint,
                "{w}x{h}: touch prompt {button:?} overlaps combat button {other:?}"
            );
        }
        let kind = PointerKind::Touch;
        for event in [
            InputEvent::PointerDown {
                kind,
                id: 0,
                x,
                y,
                button: mirui::input::event::input::PointerButton::Primary,
            },
            InputEvent::PointerUp {
                kind,
                id: 0,
                x,
                y,
                button: mirui::input::event::input::PointerButton::Primary,
            },
        ] {
            app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
            tick(&mut app, 1);
        }
        assert!(game.read(|g| !g.input.stick.active && g.input.stick.look_pointer_id.is_none()));
        assert_eq!(game.read(|g| g.sim.player.materials), 48);
        assert!(game.read(|g| g.sim.nearest_pedestal().is_none()));
    }
}

fn approach_vault(game: &GameHandle) {
    use p0nic::{data::WeaponId, i18n::Lang, input::InputMode};
    let ctr = |n: usize| Fixed::from_int(n as i32 * sim::TOWER_TILE + sim::TOWER_TILE / 2);
    game.set_mode(sim::RunMode::Tower);
    game.set_run_seed(9);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.set_lang(Lang::En);
        g.set_input_mode(InputMode::Keyboard);
        let s = &mut g.sim;
        s.enter_tower_floor(4, 0);
        let (host, (c, r), (a, b)) = s.tower.vault_entrance().unwrap();
        let room = &mut s.tower.rooms[usize::from(host)];
        room.cleared = true;
        room.discovered = true;
        room.entered = true;
        room.combat_waves_left = 0;
        s.tower.current_room = host;
        s.player.x = ctr(a);
        s.player.y = ctr(b);
        s.player.facing = Fixed::atan2(ctr(r) - ctr(b), ctr(c) - ctr(a));
        s.weapons[0].def = WeaponId::Missile;
        s.weapons[0].tier = 2;
        s.weapons[0].cooldown = Fixed::ZERO;
        s.compile_ring();
        s.drain_events().for_each(drop);
    });
}

#[test]
fn a_vault_touch_never_switches_payment_when_credit_runs_out() {
    use mirui::input::event::input::PointerKind;
    use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
    use mirui::surface::InputEvent;
    use mirui::ui::{branch::is_hidden_in_tree, widgets::Text};
    use p0nic::input::InputMode;

    let _clock = mock::install();
    for (w, h) in [(640, 294), (360, 680)] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        approach_vault(&game);
        game.update(|g| g.set_input_mode(InputMode::Touch));
        tick(&mut app, 7);
        let center = |world: &mirui::ecs::World, prefix: &str| {
            world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    let r = world.get::<ComputedRect>(e)?.0;
                    (r.w > Fixed::ZERO
                        && !is_hidden_in_tree(world, e)
                        && t.resolve(None).starts_with(prefix))
                    .then_some((r.x + r.w / 2, r.y + r.h / 2))
                })
                .unwrap_or_else(|| panic!("{w}x{h}: missing {prefix}"))
        };
        let cash = center(&app.world, "Need");
        let credit = center(&app.world, "Debt");
        game.update(|g| {
            g.sim.player.materials = 500;
            g.sim.debt.pct = 92;
        });
        tick(&mut app, 5);
        let price = game.read(|g| g.sim.vault_pay_cost());
        assert_eq!(center(&app.world, "Pay ("), cash);
        assert_eq!(center(&app.world, "No credit"), credit);
        for ((x, y), paid) in [(credit, false), (cash, true)] {
            let kind = PointerKind::Touch;
            for event in [
                InputEvent::PointerDown {
                    kind,
                    id: 0,
                    x,
                    y,
                    button: mirui::input::event::input::PointerButton::Primary,
                },
                InputEvent::PointerUp {
                    kind,
                    id: 0,
                    x,
                    y,
                    button: mirui::input::event::input::PointerButton::Primary,
                },
            ] {
                app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
                tick(&mut app, 1);
            }
            game.read(|g| {
                assert!(!g.input.stick.active && g.input.stick.look_pointer_id.is_none());
                assert_eq!(g.sim.tower.vault_unlocked, paid);
                assert_eq!(g.sim.debt.pct, 92);
                assert_eq!(g.sim.player.materials, if paid { 500 - price } else { 500 });
            });
        }
    }
}

#[test]
fn a_vault_panel_stays_targetable_after_switching_from_keys_to_touch() {
    use mirui::ui::{branch::is_hidden_in_tree, widgets::Text};
    use p0nic::input::InputMode;
    use p0nic::touch::{TouchPhase, TouchSample, apply_sample};
    let _clock = mock::install();
    let ctr = |n: usize| Fixed::from_int(n as i32 * sim::TOWER_TILE + sim::TOWER_TILE / 2);
    for (w, h, mode) in [
        (640, 294, InputMode::Touch),
        (548, 278, InputMode::Keyboard),
        (400, 225, InputMode::Gamepad),
    ] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        approach_vault(&game);
        tick(&mut app, 7);
        game.update(|g| g.set_input_mode(mode));
        tick(&mut app, 5);
        let ((c, r), p, hp) = game.read(|g| {
            let (_, (c, r), _) = g.sim.tower.vault_entrance().unwrap();
            assert!(g.sim.near_vault_door());
            let pos = [ctr(c), Fixed::from_int(12), ctr(r)];
            let p = project(g.fx.camera(), g.fx.view_rect, pos).unwrap();
            ((c, r), p, g.sim.tower.tile_hp[r * sim::TOWER_COLS + c])
        });
        let label = |prefix: &str| {
            app.world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    let rect = app.world.get::<ComputedRect>(e)?.0;
                    if rect.w <= Fixed::ZERO || is_hidden_in_tree(&app.world, e) {
                        return None;
                    }
                    let text = t.resolve(None);
                    if prefix == "Vault" && text.starts_with(prefix) {
                        assert_eq!(text, prefix, "no preview outside the vault");
                    }
                    text.starts_with(prefix).then_some(rect)
                })
                .unwrap_or_else(|| panic!("{w}x{h}: missing {prefix}"))
        };
        let debt = label("Debt");
        let title = label("Vault");
        let need = label("Need");
        if mode == InputMode::Touch {
            assert!(
                title.y + title.h <= debt.y,
                "{w}x{h}: touch vault header {title:?} should sit above action row {debt:?}"
            );
            assert!(
                need.x + need.w <= debt.x,
                "{w}x{h}: vault pay {need:?} and debt {debt:?} must stay side-by-side"
            );
            assert!(
                debt.y + debt.h <= Fixed::from(h) - Fixed::from_int(52),
                "{w}x{h}: touch vault card {debt:?} should float above bottom bezel"
            );
            assert!(title.x >= Fixed::ZERO && debt.x + debt.w <= Fixed::from(w));
        } else {
            assert!(
                (title.y + title.h / 2 - debt.y - debt.h / 2).abs() <= Fixed::ONE,
                "{w}x{h}: {title:?} not centred on {debt:?}"
            );
            assert!(title.x >= Fixed::from_int(9));
            assert!(title.x + title.w < need.x);
            assert!(debt.y >= Fixed::from(h) - Fixed::from_int(52));
            assert!(debt.x + debt.w <= Fixed::from(w));
        }
        game.update(|g| {
            let t = TouchSample {
                phase: TouchPhase::Down,
                id: 2,
                x: p.x,
                y: p.y,
            };
            apply_sample(g, t, 120);
            assert!(apply_sample(
                g,
                TouchSample {
                    phase: TouchPhase::Up,
                    ..t
                },
                200
            ));
            assert_eq!(g.sim.tower.tile_hp[r * sim::TOWER_COLS + c], hp);
        });
        tick(&mut app, 16);
        assert!(game.read(|g| g.sim.tower.tile_hp[r * sim::TOWER_COLS + c] < hp));
    }
}

#[test]
fn third_person_taps_on_hud_controls_never_grab_a_swipe() {
    use mirui::input::event::input::{PointerButton, PointerKind};
    use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
    use mirui::surface::InputEvent;
    use mirui::ui::{branch::is_hidden_in_tree, widgets::Text};
    use p0nic::{i18n::Lang, input::InputMode, ui::minimap::MinimapCanvas};

    let _clock = mock::install();
    for (w, h) in [(360, 240), (390, 758), (548, 280), (710, 369)] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        game.set_mode(sim::RunMode::Tower);
        game.set_run_seed(1);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_input_mode(InputMode::Touch);
            g.set_lang(Lang::En);
            if !g.fx.rig.third_person {
                g.toggle_camera();
            }
        });
        tick(&mut app, 5);
        let send = |app: &mut App<_, _>, event: InputEvent| {
            app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
            tick(app, 1);
        };
        let label = |world: &mirui::ecs::World, name: &str| {
            world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    (t.resolve(None) == name && !is_hidden_in_tree(world, e))
                        .then(|| world.get::<ComputedRect>(e).unwrap().0)
                })
                .unwrap_or_else(|| panic!("{w}x{h}: missing {name}"))
        };
        let map = app
            .world
            .query::<MinimapCanvas>()
            .iter()
            .find_map(|(e, m)| {
                (!m.full && !is_hidden_in_tree(&app.world, e))
                    .then(|| app.world.get::<ComputedRect>(e).unwrap().0)
            })
            .expect("visible minimap");
        let touch_btn = |role: p0nic::ui::touch_hud::TouchHudRole| {
            app.world
                .query::<p0nic::ui::touch_hud::TouchHudButton>()
                .iter()
                .find_map(|(e, b)| {
                    (b.role == role && !is_hidden_in_tree(&app.world, e))
                        .then(|| app.world.get::<ComputedRect>(e).unwrap().0)
                })
                .unwrap_or_else(|| panic!("{w}x{h}: missing touch button {role:?}"))
        };
        let dash = touch_btn(p0nic::ui::touch_hud::TouchHudRole::Dash);
        let buttons = [
            dash,
            label(&app.world, "4/4"),
            touch_btn(p0nic::ui::touch_hud::TouchHudRole::Macro),
            map,
        ];
        // Tapping any visible HUD button hits the HUD control, never the playfield look swipe.
        for b in buttons {
            let (x, y) = (b.x + b.w / 2, b.y + b.h / 2);
            send(
                &mut app,
                InputEvent::PointerDown {
                    kind: PointerKind::Touch,
                    id: 1,
                    button: PointerButton::Primary,
                    x,
                    y,
                },
            );
            game.read(|g| {
                assert_eq!(g.input.stick.look_pointer_id, None, "{w}x{h}: {b:?}");
                assert!(!g.input.stick.active, "{w}x{h}: {b:?}");
            });
            send(
                &mut app,
                InputEvent::PointerCancel {
                    kind: PointerKind::Touch,
                    id: 1,
                    x,
                    y,
                },
            );
        }

        // Swiping the open right playfield grabs look, and releasing over Dash still releases it
        // via RawPointerCapture without leaking a stuck pointer.
        let (rx, ry) = (Fixed::from(w) * 3 / 4, Fixed::from(h) / 2);
        send(
            &mut app,
            InputEvent::PointerDown {
                kind: PointerKind::Touch,
                id: 1,
                button: PointerButton::Primary,
                x: rx,
                y: ry,
            },
        );
        assert_eq!(game.read(|g| g.input.stick.look_pointer_id), Some(1));
        send(
            &mut app,
            InputEvent::PointerUp {
                kind: PointerKind::Touch,
                id: 1,
                button: PointerButton::Primary,
                x: dash.x + dash.w / 2,
                y: dash.y + dash.h / 2,
            },
        );
        assert_eq!(game.read(|g| g.input.stick.look_pointer_id), None);

        // Concurrent multi-touch: thumb 2 holds the left joystick while thumb 1 taps Dash!
        let (lx, ly) = (Fixed::from(w) / 4, Fixed::from(h) / 2);
        send(
            &mut app,
            InputEvent::PointerDown {
                kind: PointerKind::Touch,
                id: 2,
                button: PointerButton::Primary,
                x: lx,
                y: ly,
            },
        );
        assert_eq!(game.read(|g| g.input.stick.pointer_id), Some(2));
        send(
            &mut app,
            InputEvent::PointerDown {
                kind: PointerKind::Touch,
                id: 1,
                button: PointerButton::Primary,
                x: dash.x + dash.w / 2,
                y: dash.y + dash.h / 2,
            },
        );
        assert_eq!(game.read(|g| g.input.stick.pointer_id), Some(2));
        assert_eq!(game.read(|g| g.input.stick.look_pointer_id), None);
        send(
            &mut app,
            InputEvent::PointerCancel {
                kind: PointerKind::Touch,
                id: 1,
                x: dash.x + dash.w / 2,
                y: dash.y + dash.h / 2,
            },
        );
        send(
            &mut app,
            InputEvent::PointerUp {
                kind: PointerKind::Touch,
                id: 2,
                button: PointerButton::Primary,
                x: lx,
                y: ly,
            },
        );

        // Opening full-floor map blocks playfield look swipes.
        game.update(|g| g.toggle_full_map());
        tick(&mut app, 2);
        send(
            &mut app,
            InputEvent::PointerDown {
                kind: PointerKind::Touch,
                id: 3,
                button: PointerButton::Primary,
                x: rx,
                y: ry,
            },
        );
        assert_eq!(game.read(|g| g.input.stick.look_pointer_id), None);
        send(
            &mut app,
            InputEvent::PointerCancel {
                kind: PointerKind::Touch,
                id: 3,
                x: rx,
                y: ry,
            },
        );
        game.update(|g| {
            g.toggle_full_map();
            g.use_macro();
        });
        tick(&mut app, 4);
        assert!(game.read(|g| g.hud.macro_slot.is_none()));
        let old = buttons[2];
        send(
            &mut app,
            InputEvent::PointerDown {
                kind: PointerKind::Touch,
                id: 4,
                button: PointerButton::Primary,
                x: old.x + old.w / 2,
                y: old.y + old.h / 2,
            },
        );
        assert_eq!(
            game.read(|g| g.input.stick.look_pointer_id),
            Some(4),
            "{w}x{h}: spent macro left a dead patch"
        );
        send(
            &mut app,
            InputEvent::PointerUp {
                kind: PointerKind::Touch,
                id: 4,
                button: PointerButton::Primary,
                x: old.x + old.w / 2,
                y: old.y + old.h / 2,
            },
        );

        // Hiding the touch arc (Keyboard mode) immediately releases Dash's screen rect back
        // to the playfield for the next touch.
        game.update(|g| g.set_input_mode(InputMode::Keyboard));
        tick(&mut app, 3);
        send(
            &mut app,
            InputEvent::PointerDown {
                kind: PointerKind::Touch,
                id: 5,
                button: PointerButton::Primary,
                x: dash.x + dash.w / 2,
                y: dash.y + dash.h / 2,
            },
        );
        assert_eq!(
            game.read(|g| g.input.stick.look_pointer_id),
            Some(5),
            "{w}x{h}: hidden dash button swallowed the next touch"
        );
        send(
            &mut app,
            InputEvent::PointerUp {
                kind: PointerKind::Touch,
                id: 5,
                button: PointerButton::Primary,
                x: dash.x + dash.w / 2,
                y: dash.y + dash.h / 2,
            },
        );
    }
}

#[test]
fn floor_titles_clear_the_minimap_and_player_in_all_touch_layouts() {
    use mirui::ui::{InteractionFeedback, Parent, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::{i18n::Lang, input::InputMode, ui::minimap::MinimapCanvas};

    let _clock = mock::install();
    for (w, h) in [
        (320, 624),
        (360, 225),
        (390, 758),
        (400, 240),
        (500, 240),
        (540, 252),
        (548, 280),
        (560, 240),
        (590, 290),
        (640, 294),
        (710, 314),
        (710, 369),
        (1280, 720),
    ] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        game.set_mode(sim::RunMode::Tower);
        game.start_run();
        for (floor, lang, name) in [
            (1, Lang::En, "Tower of Crunch"),
            (7, Lang::En, "Core Prod Database"),
            (6, Lang::Zh, "未定义虚空层"),
        ] {
            game.update(|g| {
                g.skip_cine();
                g.set_input_mode(InputMode::Touch);
                g.set_lang(lang);
                g.sim.enter_tower_floor(floor, 0);
            });
            tick(&mut app, 5);
            let world = &app.world;
            let plate = |child| {
                let parent = world.get::<Parent>(child).unwrap().0;
                world.get::<ComputedRect>(parent).unwrap().0
            };
            let map = world
                .query::<MinimapCanvas>()
                .iter()
                .find(|(e, m)| !m.full && !is_hidden_in_tree(world, *e))
                .map(|(e, _)| plate(e))
                .expect("visible minimap");
            let title = world
                .query::<Text>()
                .iter()
                .find(|(e, t)| t.resolve(None).contains(name) && !is_hidden_in_tree(world, *e))
                .map(|(e, _)| plate(e))
                .unwrap_or_else(|| panic!("{w}x{h}: missing {name}"));
            assert!(title.w > Fixed::ZERO && title.h > Fixed::ZERO);
            assert!(title.x >= Fixed::ZERO && title.x + title.w <= Fixed::from(w));
            let hero = Rect::new(
                Fixed::from(w) / 2 - Fixed::from_int(14),
                Fixed::from(h) / 2 - Fixed::from_int(14),
                28,
                28,
            );
            assert!(
                title.intersect(&hero).is_none(),
                "{w}x{h}: {name} over hero"
            );
            assert!(title.intersect(&map).is_none(), "{w}x{h}: {name} over map");
            for (e, _) in world.query::<InteractionFeedback>().iter() {
                if is_hidden_in_tree(world, e) {
                    continue;
                }
                let Some(ComputedRect(button)) = world.get::<ComputedRect>(e) else {
                    continue;
                };
                assert!(
                    title.intersect(button).is_none(),
                    "{w}x{h}: {name} {title:?} over button {button:?}"
                );
            }
        }
    }
}

#[test]
fn tower_boss_strip_keeps_the_player_and_map_in_view_on_phones() {
    use mirui::ui::{Parent, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::{i18n::Lang, input::InputMode, ui::minimap::MinimapCanvas};

    let _clock = mock::install();
    for (w, h) in [(360, 240), (390, 758), (400, 240), (548, 280), (560, 240)] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        game.set_mode(sim::RunMode::Tower);
        game.set_run_seed(1);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_input_mode(InputMode::Touch);
            g.set_lang(Lang::En);
            g.sim.spawn_debt_collector();
            drop(g.sim.drain_events());
        });
        tick(&mut app, 5);
        let world = &app.world;
        let parent = |e| world.get::<Parent>(e).unwrap().0;
        let map = world
            .query::<MinimapCanvas>()
            .iter()
            .find(|(e, m)| !m.full && !is_hidden_in_tree(world, *e))
            .map(|(e, _)| world.get::<ComputedRect>(parent(e)).unwrap().0)
            .expect("visible minimap");
        let boss = world
            .query::<Text>()
            .iter()
            .find(|(e, t)| t.resolve(None) == "Audit" && !is_hidden_in_tree(world, *e))
            .map(|(e, _)| world.get::<ComputedRect>(parent(parent(e))).unwrap().0)
            .unwrap_or_else(|| panic!("{w}x{h}: missing audit strip"));
        assert!(boss.w > Fixed::ZERO && boss.h > Fixed::ZERO);
        assert!(boss.y + boss.h <= Fixed::from(h) / 2 - Fixed::from_int(16));
        assert!(
            boss.intersect(&map).is_none(),
            "{w}x{h}: {boss:?} vs {map:?}"
        );
    }
}

/// Inspect the composited frame, so a second copy in the transparent stage
/// cannot silently undo the depth test in the wall pass.
#[test]
fn tower_roof_clips_the_hero_progressively() {
    use sim::{TOWER_TILE, TileKind};
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    game.set_mode(sim::RunMode::Tower);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.world_props.clear();
        g.sim.enemies.clear();
        g.fx.rig.toggle(Fixed::from_int(90));
        for _ in 0..80 {
            g.fx.rig.step(30);
        }
    });

    let mut visible = |distance, front, back| {
        game.update(|g| {
            let room = g.sim.tower.rooms[0];
            let row = usize::from(room.y0);
            for col in room.x0 + 1..room.x0 + room.w - 1 {
                g.sim.tower.set_tile(usize::from(col), row, front);
                g.sim.tower.set_tile(usize::from(col), row + 2, back);
            }
            g.sim.player.x = room.center_world().0 - Fixed::from_int(32);
            g.sim.player.y = Fixed::from_int((row as i32 + 1) * TOWER_TILE + distance);
            g.sim.player.facing = Fixed::PI / 2;
        });
        tick(&mut app, 3);
        let foot = game.read(|g| {
            project(
                g.fx.camera(),
                g.fx.view_rect,
                [g.sim.player.x, Fixed::ZERO, g.sim.player.y],
            )
            .unwrap()
        });
        let frame = app.snapshot().unwrap().unwrap();
        let pixels = frame.read_pixels().unwrap();
        // The starting character wears warm gold against the blue steel roof.
        let mut gold = 0;
        let mut locator = 0;
        for y in foot.y.to_int() - 54..foot.y.to_int() + 4 {
            for x in foot.x.to_int() - 32..foot.x.to_int() + 32 {
                let i = (y * 640 + x) as usize * 4;
                let rgb = &pixels.bytes()[i..i + 3];
                if rgb[0] > 125 && rgb[0].saturating_sub(rgb[2]) > 40 {
                    gold += 1;
                }
                if rgb == [87, 255, 214] {
                    locator += 1;
                }
            }
        }
        (gold, locator)
    };
    let (hidden, pin) = visible(21, TileKind::WallSolid, TileKind::Floor);
    let (cracked, pin_cracked) = visible(21, TileKind::WallCracked, TileKind::Floor);
    let (glass, pin_glass) = visible(21, TileKind::WallGlass, TileKind::Floor);
    let (partial, _) = visible(60, TileKind::WallSolid, TileKind::Floor);
    let (clear, pin_clear) = visible(60, TileKind::Floor, TileKind::Floor);
    let (_, pin_cut) = visible(21, TileKind::Pillar, TileKind::Floor);
    let (rear, pin_rear) = visible(60, TileKind::Floor, TileKind::WallSolid);
    // A server is in the actor depth buffer, not in the tile map.
    game.update(|g| {
        let room = g.sim.tower.rooms[0];
        let x = room.center_world().0 - Fixed::from_int(32);
        let y = Fixed::from_int((i32::from(room.y0) + 1) * TOWER_TILE + 140);
        assert!(
            g.sim
                .spawn_prop(sim::PropKind::LootServerBlue, x, y, room.id)
        );
    });
    let (_, pin_rack) = visible(190, TileKind::Floor, TileKind::Floor);
    assert!(
        pin_rack > 0,
        "foreground cabinet should leave a position cue"
    );
    assert_eq!(
        (pin_cut, pin, pin_cracked),
        (0, 0, 0),
        "cut supports and sightline walls already give the player a clear view"
    );
    assert_eq!(
        (pin_glass, pin_clear, pin_rear),
        (0, 0, 0),
        "unobstructed actor"
    );
    assert!(glass > 0, "glass must not hide the whole actor");
    assert!(
        hidden > 0 && cracked > 0,
        "sightline WallSolid/WallCracked must retract to reveal the hero (hidden={hidden}, cracked={cracked})"
    );
    assert!(
        partial > 0 && clear > 0 && rear > 0,
        "partial={partial}, clear={clear}, rear={rear}"
    );
}

#[test]
fn boss_headers_do_not_hide_health_or_speed_controls_in_mid_size_windows() {
    use mirui::ui::{Parent, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::{i18n::Lang, input::InputMode, ui::surface::Surface as GameSurface};
    let _clock = mock::install();
    let mut overlaps = Vec::new();
    for (w, h) in [
        (560, 540),
        (700, 720),
        (880, 600),
        (944, 720),
        (960, 540),
        (1000, 720),
        (1090, 710),
        (1152, 800),
        (1160, 700),
        (1280, 720),
    ] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        enter_arena(&game);
        game.update(|g| {
            g.skip_cine();
            g.set_input_mode(InputMode::Keyboard);
            g.sim.spawn_debt_collector();
            drop(g.sim.drain_events());
        });
        for lang in [Lang::Zh, Lang::En] {
            game.update(|g| g.set_lang(lang));
            tick(&mut app, 4);
            let world = &app.world;
            let plate = |names: &[&str]| {
                let mut e = world
                    .query::<Text>()
                    .iter()
                    .find(|(e, t)| {
                        !is_hidden_in_tree(world, *e) && names.contains(&t.resolve(None).as_ref())
                    })
                    .map(|(e, _)| e)
                    .unwrap_or_else(|| panic!("{w}x{h}: {names:?} not visible"));
                while world.get::<GameSurface>(e).is_none() {
                    e = world.get::<Parent>(e).unwrap().0;
                }
                world.get::<ComputedRect>(e).unwrap().0
            };
            let health = world
                .query::<p0nic::ui::arena::VitalsPlate>()
                .iter()
                .find_map(|(e, _)| {
                    (!is_hidden_in_tree(world, e)).then(|| world.get::<ComputedRect>(e).unwrap().0)
                })
                .unwrap_or_else(|| panic!("{w}x{h}: VitalsPlate not visible"));
            let speed = plate(&["1x"]);
            let boss = plate(&["Debt Collector", "终极审计官", "Audit", "审计官"]);
            let gap = (health.x + health.w, boss.x, boss.x + boss.w, speed.x);
            if boss.w < Fixed::from_int(150)
                || boss.h < Fixed::from_int(30)
                || boss.intersect(&health).is_some()
                || boss.intersect(&speed).is_some()
                || speed.x + speed.w > Fixed::from(w)
            {
                overlaps.push((w, h, lang, gap));
            }
        }
    }
    assert!(overlaps.is_empty(), "{overlaps:?}");
}

#[test]
fn classic_wall_glass_renders_visibly_in_both_2d_and_3d() {
    use sim::{TOWER_TILE, TileKind};
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    enter_arena(&game);
    game.update(|g| {
        g.skip_cine();
        g.sim.phase = Phase::Shop;
        assert!(g.sim.next_wave(), "advance to Classic Wave 2");
        g.sim.world_props.clear();
        g.sim.enemies.clear();
        assert!(!g.sim.tower.active);
        assert!(g.sim.tower.has_floor());
        assert_eq!(g.sim.tower.tile(4, 2), TileKind::WallGlass);
        g.sim.player.x = Fixed::from_int(4 * TOWER_TILE + TOWER_TILE / 2);
        g.sim.player.y = Fixed::from_int(3 * TOWER_TILE + 40);
        g.sim.player.facing = -Fixed::PI / 2;
    });
    tick(&mut app, 4);

    let sample_diff = |app: &mut App<_, _>, game: &GameHandle| -> usize {
        game.update(|g| g.sim.tower.set_tile(4, 2, TileKind::WallGlass));
        tick(app, 2);
        let with_frame = app.snapshot().unwrap().unwrap();
        let with_bytes = with_frame.read_pixels().unwrap().bytes().to_vec();

        game.update(|g| g.sim.tower.set_tile(4, 2, TileKind::Floor));
        tick(app, 2);
        let without_frame = app.snapshot().unwrap().unwrap();
        let without_glass = without_frame.read_pixels().unwrap();
        let without_bytes = without_glass.bytes();

        let center = game.read(|g| {
            project(
                g.fx.camera(),
                g.fx.view_rect,
                [
                    Fixed::from_int(4 * TOWER_TILE + TOWER_TILE / 2),
                    Fixed::from_int(16),
                    Fixed::from_int(2 * TOWER_TILE + TOWER_TILE / 2),
                ],
            )
            .expect("classic glass tile on screen")
        });
        let cx = center.x.to_int().clamp(40, 600);
        let cy = center.y.to_int().clamp(40, 320);
        let mut changed_cyan = 0usize;
        for y in (cy - 36)..(cy + 36) {
            for x in (cx - 36)..(cx + 36) {
                let i = (y * 640 + x) as usize * 4;
                let a = &with_bytes[i..i + 3];
                let b = &without_bytes[i..i + 3];
                if a[2].saturating_sub(b[2]) >= 20 && a[1].saturating_sub(b[1]) >= 15 {
                    changed_cyan += 1;
                }
            }
        }
        changed_cyan
    };

    let diff_2d = sample_diff(&mut app, &game);
    assert!(
        diff_2d >= 120,
        "Classic 2D WallGlass must render visibly (changed cyan px={diff_2d})"
    );

    // Switch to 3D chase camera facing directly South toward (4, 2).
    game.update(|g| {
        g.sim.player.facing = -Fixed::PI / 2;
        g.fx.rig.toggle(Fixed::from_int(180));
        for _ in 0..80 {
            g.fx.rig.step(30);
        }
    });
    tick(&mut app, 4);

    let diff_3d = sample_diff(&mut app, &game);
    assert!(
        diff_3d >= 120,
        "Classic 3D WallGlass must render visibly (changed cyan px={diff_3d})"
    );
}

#[test]
fn tower_3d_wall_glass_is_full_block_and_laser_gate_is_crimson() {
    use sim::{TOWER_TILE, TileKind};
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    game.set_mode(sim::RunMode::Tower);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.world_props.clear();
        g.sim.enemies.clear();
        g.fx.rig.toggle(Fixed::ZERO);
        for _ in 0..80 {
            g.fx.rig.step(30);
        }
    });

    // Place an isolated WallGlass in Room 0 surrounded by walkable floor on all 4 sides,
    // viewed from South looking North (yaw = 0°).
    let (gc, gr) = game.read(|g| {
        let rm = g.sim.tower.rooms[0];
        (usize::from(rm.x0 + rm.w / 2), usize::from(rm.y0 + rm.h / 2))
    });
    game.update(|g| {
        for dr in -1..=1isize {
            for dc in -1..=1isize {
                g.sim.tower.set_tile(
                    (gc as isize + dc) as usize,
                    (gr as isize + dr) as usize,
                    TileKind::Floor,
                );
            }
        }
        g.sim.player.x = Fixed::from_int(gc as i32 * TOWER_TILE + TOWER_TILE / 2);
        g.sim.player.y = Fixed::from_int((gr as i32 - 1) * TOWER_TILE + 20);
        g.sim.player.facing = Fixed::PI / 2;
    });
    tick(&mut app, 4);

    // Baseline without glass vs with isolated WallGlass.
    let base_frame = app.snapshot().unwrap().unwrap();
    let base = base_frame.read_pixels().unwrap().bytes().to_vec();
    game.update(|g| g.sim.tower.set_tile(gc, gr, TileKind::WallGlass));
    tick(&mut app, 2);
    let glass_frame = app.snapshot().unwrap().unwrap();
    let glass_px = glass_frame.read_pixels().unwrap();
    let glass_bytes = glass_px.bytes();

    // Verify both left and right wings of the 80x80 block visibly show frosted glass
    // (a collapsed thin N-S blade only occupies a couple pixels near the center X).
    let (left_pt, right_pt) = game.read(|g| {
        let cam = g.fx.camera();
        let view = g.fx.view_rect;
        let wx0 = Fixed::from_int(gc as i32 * TOWER_TILE);
        let wz0 = Fixed::from_int(gr as i32 * TOWER_TILE);
        (
            project(
                cam,
                view,
                [wx0 + Fixed::from_int(14), Fixed::from_int(22), wz0],
            )
            .unwrap(),
            project(
                cam,
                view,
                [wx0 + Fixed::from_int(66), Fixed::from_int(22), wz0],
            )
            .unwrap(),
        )
    });
    let count_wing = |pt: Point| -> usize {
        let cx = pt.x.to_int().clamp(16, 624);
        let cy = pt.y.to_int().clamp(16, 344);
        let mut n = 0usize;
        for y in (cy - 10)..=(cy + 10) {
            for x in (cx - 10)..=(cx + 10) {
                let i = (y * 640 + x) as usize * 4;
                if glass_bytes[i + 2].saturating_sub(base[i + 2]) >= 18 {
                    n += 1;
                }
            }
        }
        n
    };
    let left_n = count_wing(left_pt);
    let right_n = count_wing(right_pt);
    assert!(
        left_n >= 20 && right_n >= 20,
        "isolated 3D WallGlass must fill full 80x80 width (left={left_n}, right={right_n})"
    );

    // Compare DoorLaser (crimson) vs DoorVault (gold) on Room 0's north rim.
    let north_r = game.read(|g| usize::from(g.sim.tower.rooms[0].y0 + g.sim.tower.rooms[0].h - 1));
    game.update(|g| {
        g.sim.tower.set_tile(gc, gr, TileKind::Floor);
        g.sim.player.y = Fixed::from_int((north_r as i32 - 2) * TOWER_TILE + 40);
    });
    let mut gate_stats = |kind: TileKind| -> (usize, usize) {
        game.update(|g| g.sim.tower.set_tile(gc, north_r, kind));
        tick(&mut app, 2);
        let gate_frame = app.snapshot().unwrap().unwrap();
        let snap = gate_frame.read_pixels().unwrap();
        let bytes = snap.bytes();
        let pt = game.read(|g| {
            project(
                g.fx.camera(),
                g.fx.view_rect,
                [
                    Fixed::from_int(gc as i32 * TOWER_TILE + TOWER_TILE / 2),
                    Fixed::from_int(22),
                    Fixed::from_int(north_r as i32 * TOWER_TILE + TOWER_TILE / 2),
                ],
            )
            .unwrap()
        });
        let cx = pt.x.to_int().clamp(30, 610);
        let cy = pt.y.to_int().clamp(30, 330);
        let mut crimson = 0usize;
        let mut gold = 0usize;
        for y in (cy - 24)..=(cy + 24) {
            for x in (cx - 28)..=(cx + 28) {
                let i = (y * 640 + x) as usize * 4;
                let (r, g, b) = (bytes[i], bytes[i + 1], bytes[i + 2]);
                if r > 180 && r.saturating_sub(g) > 70 {
                    crimson += 1;
                }
                if r > 180 && g > 140 && g.saturating_sub(b) > 55 {
                    gold += 1;
                }
            }
        }
        (crimson, gold)
    };
    let (laser_crimson, laser_gold) = gate_stats(TileKind::DoorLaser);
    let (vault_crimson, vault_gold) = gate_stats(TileKind::DoorVault);
    assert!(
        laser_crimson > 30 && laser_crimson > laser_gold,
        "3D DoorLaser must read crimson (crimson={laser_crimson}, gold={laser_gold})"
    );
    assert!(
        vault_gold > 30 && vault_gold > vault_crimson,
        "3D DoorVault must read gold (crimson={vault_crimson}, gold={vault_gold})"
    );
}

#[test]
fn tower_3d_to_2d_final_settle_has_no_wall_or_floor_pop() {
    use sim::{TOWER_TILE, TileKind};
    let _clock = mock::install();
    mock::set_ms(0);
    let mut app = App::headless(640, 360);
    let game = install(&mut app);
    game.set_mode(sim::RunMode::Tower);
    game.start_run();
    game.update(|g| {
        g.skip_cine();
        g.sim.world_props.clear();
        g.sim.enemies.clear();
        let rm = g.sim.tower.rooms[0];
        let cx = usize::from(rm.x0 + rm.w / 2);
        let cy = usize::from(rm.y0 + rm.h / 2);
        // Place Bulkhead, WallGlass, and ArmoredGlass right next to the hero plus North WallSolid.
        g.sim.tower.set_tile(cx - 2, cy, TileKind::Bulkhead);
        g.sim.tower.set_tile(cx + 2, cy, TileKind::WallGlass);
        g.sim.tower.set_tile(cx, cy + 1, TileKind::ArmoredGlass);
        g.sim.player.x = Fixed::from_int(cx as i32 * TOWER_TILE + TOWER_TILE / 2);
        g.sim.player.y = Fixed::from_int(cy as i32 * TOWER_TILE + TOWER_TILE / 2);
        // Enter 3D with a non-zero yaw, settle, then toggle back to 2D.
        g.fx.rig.toggle(Fixed::ZERO);
        for _ in 0..120 {
            g.fx.rig.step(16);
        }
        g.fx.rig.toggle(Fixed::ZERO);
    });

    // Advance frame-by-frame until the exact frame `is_flat(cam)` transitions false -> true.
    let mut prev_bytes: Option<Vec<u8>> = None;
    let mut transition_stats: Option<(f64, usize, usize, usize)> = None;
    for _ in 0..260 {
        tick(&mut app, 1);
        let cam = game.read(|g| g.fx.camera());
        let flat = camera::is_flat(cam);
        let frame = app.snapshot().unwrap().unwrap();
        let px = frame.read_pixels().unwrap();
        let bytes = px.bytes();
        if flat {
            if let Some(prev) = &prev_bytes {
                // Measure across the central arena region (excluding HUD edges),
                // plus dedicated checks on the floor and North wall bands.
                let mut total_abs = 0u64;
                let mut big_jumps = 0usize;
                let mut floor_jumps = 0usize;
                let mut north_wall_jumps = 0usize;
                let mut count = 0u64;
                for y in 70..290usize {
                    for x in 150..490usize {
                        let i = (y * 640 + x) * 4;
                        let dr = bytes[i].abs_diff(prev[i]) as u64;
                        let dg = bytes[i + 1].abs_diff(prev[i + 1]) as u64;
                        let db = bytes[i + 2].abs_diff(prev[i + 2]) as u64;
                        let sum = dr + dg + db;
                        total_abs += sum;
                        if sum > 90 {
                            big_jumps += 1;
                            if y >= 220 {
                                floor_jumps += 1;
                            } else if y < 86 {
                                north_wall_jumps += 1;
                            }
                        }
                        count += 1;
                    }
                }
                transition_stats = Some((
                    total_abs as f64 / (count as f64 * 3.0),
                    big_jumps,
                    floor_jumps,
                    north_wall_jumps,
                ));
            }
            break;
        }
        prev_bytes = Some(bytes.to_vec());
    }
    let (mean_channel_diff, big_jumps, floor_jumps, north_wall_jumps) =
        transition_stats.expect("camera must settle from !is_flat to is_flat");
    assert!(
        mean_channel_diff < 2.5 && big_jumps < 1800 && floor_jumps == 0 && north_wall_jumps == 0,
        "3D->2D final settle popped visibly: mean_rgb_diff={mean_channel_diff:.2}, big_jumps={big_jumps}, floor_jumps={floor_jumps}, north_wall_jumps={north_wall_jumps}"
    );
}

#[test]
fn v17_hud_wave_feedback_combo_stats_overlay_and_vitals_alignment() {
    use mirui::ui::{branch::is_hidden_in_tree, widgets::Text};
    use p0nic::i18n::Lang;
    use p0nic::input::InputMode;
    use p0nic::ui::arena::VitalsPlate;

    let _clock = mock::install();

    // 1. Mid-width desktop (960x640): [Tab] stats overlay must NOT push GoldCapsule off-screen,
    //    and Combo Heat must localize cleanly in ZH without colliding with wave_feedback.
    mock::set_ms(0);
    let mut app = App::headless(960, 640);
    let game = install(&mut app);
    enter_arena(&game);
    game.update(|g| {
        g.skip_cine();
        g.set_lang(Lang::Zh);
        g.set_input_mode(InputMode::Keyboard);
    });
    tick(&mut app, 2);
    game.update(|g| {
        g.fx.combo_count = 18;
        g.fx.combo_ms = 1800;
        g.sim.player.materials = 1234;
    });
    tick(&mut app, 2);

    let find_text = |app: &App<_, _>, needle: &str| {
        let i18n_res = app.world.resource::<mirui::core::i18n::I18n>();
        app.world
            .query::<Text>()
            .iter()
            .filter(|(e, t)| !is_hidden_in_tree(&app.world, *e) && t.resolve(i18n_res) == needle)
            .filter_map(|(e, _)| app.world.get::<ComputedRect>(e).map(|r| r.0))
            .find(|r| r.w > Fixed::ZERO && r.h > Fixed::ZERO)
    };
    assert_eq!(game.hud().combo_tier, 2);
    let combo_zh = find_text(&app, "回滚").expect("localized ZH Combo Heat tier label");
    assert!(
        find_text(&app, "ROLLBACK").is_none(),
        "must not show hardcoded English ROLLBACK in ZH mode"
    );
    let gold_before = find_text(&app, "1234").expect("GoldCapsule materials readout");
    assert!(gold_before.y + gold_before.h <= combo_zh.y);

    // Open [Tab] stats panel overlay and assert GoldCapsule stays cleanly inside 960px.
    game.toggle_stats();
    tick(&mut app, 4);
    let gold_after = find_text(&app, "1234").expect("GoldCapsule stays visible with stats open");
    assert!(
        gold_after.x + gold_after.w <= Fixed::from_int(960),
        "opening [Tab] stats panel must not push GoldCapsule off-screen: {gold_after:?}"
    );
    assert_eq!(gold_before.x, gold_after.x);

    // 2. Desktop 1280x720: Concept B Vitals width == 233px.
    app.resize(1280, 720);
    game.toggle_stats();
    tick(&mut app, 4);
    let vitals_rect = app
        .world
        .query::<VitalsPlate>()
        .iter()
        .find_map(|(e, _)| {
            (!is_hidden_in_tree(&app.world, e))
                .then(|| app.world.get::<ComputedRect>(e).map(|r| r.0))
                .flatten()
        })
        .expect("VitalsPlate rect");
    assert!(
        vitals_rect.w <= Fixed::from_int(235),
        "desktop Vitals width should match 233px Concept B rail: {vitals_rect:?}"
    );

    // 3. Compact 640x294: Audit Collector countdown badge renders cleanly outside compact Debt rail.
    app.resize(640, 294);
    game.update(|g| {
        g.set_lang(Lang::En);
        g.sim.add_tech_debt(100, false);
    });
    tick(&mut app, 4);
    let i18n_en = app.world.resource::<mirui::core::i18n::I18n>();
    let audit_badge = app
        .world
        .query::<Text>()
        .iter()
        .filter(|(e, t)| {
            !is_hidden_in_tree(&app.world, *e) && t.resolve(i18n_en).starts_with("Audit")
        })
        .filter_map(|(e, _)| app.world.get::<ComputedRect>(e).map(|r| r.0))
        .find(|r| r.w > Fixed::ZERO && r.h > Fixed::ZERO)
        .expect("compact Audit countdown micro-badge");
    // Compact Audit micro-badge must sit cleanly beneath the compact Vitals emblem & Debt rail
    // (Emblem 34 + gap 2 + XP 6 = 42px at y = 6 -> bottom at y = 48px; badge sits at y >= 48px).
    let vitals_compact = app
        .world
        .query::<VitalsPlate>()
        .iter()
        .find_map(|(e, _)| {
            (!is_hidden_in_tree(&app.world, e))
                .then(|| app.world.get::<ComputedRect>(e).map(|r| r.0))
                .flatten()
        })
        .expect("compact VitalsPlate rect");
    let rails_band = mirui::types::Rect {
        x: vitals_compact.x,
        y: vitals_compact.y,
        w: vitals_compact.w,
        h: Fixed::from_int(42),
    };
    assert!(
        audit_badge.intersect(&rails_band).is_none(),
        "compact Audit badge ({audit_badge:?}) must sit clear below the 90px Debt rail band ({rails_band:?})"
    );
}

#[test]
fn v18_boss_banter_bubble_and_kpi_endless_badges_clear_hud_across_viewports() {
    use mirui::ui::{Parent, branch::is_hidden_in_tree, widgets::Text};
    use p0nic::data::EnemyId;
    use p0nic::i18n::Lang;
    use p0nic::input::InputMode;
    use p0nic::sim::{BossRole, KpiProtocol, RunMode};
    use p0nic::ui::arena::{BossBanterBubble, VitalsPlate};
    use p0nic::ui::minimap::MinimapCanvas;
    use p0nic::ui::surface::Surface as GameSurface;

    let _clock = mock::install();
    for (w, h, mode) in [
        (1280, 720, InputMode::Keyboard),
        (960, 640, InputMode::Keyboard),
        (390, 844, InputMode::Touch),
        (640, 294, InputMode::Touch),
        (400, 225, InputMode::Keyboard),
    ] {
        for lang in [Lang::En, Lang::Zh] {
            mock::set_ms(0);
            let mut app = App::headless(w, h);
            let game = install(&mut app);
            game.set_mode(RunMode::Tower);
            game.set_run_seed(7);
            game.toggle_kpi_protocol(KpiProtocol::ELITE_QUOTA);
            game.toggle_kpi_protocol(KpiProtocol::TEMPO_996);
            game.start_run();
            game.update(|g| {
                g.skip_cine();
                g.set_input_mode(mode);
                g.set_lang(lang);
                g.sim.enter_tower_floor(1, 1); // Lap 1 -> EndlessMutator::DoubleQuota
                g.sim.spawn_debt_collector();
                drop(g.sim.drain_events());
                g.fx.trigger_boss_banter(EnemyId::Tyrant, BossRole::DebtCollector, 2);
            });
            tick(&mut app, 4);
            app.render().unwrap();

            let world = &app.world;
            let i18n_res = world.resource::<mirui::core::i18n::I18n>();
            let expected_quip = p0nic::view::arena::banter::boss_banter_phrase(
                EnemyId::Tyrant,
                BossRole::DebtCollector,
                2,
            );
            let expected_str = match lang {
                Lang::En => expected_quip.en,
                Lang::Zh => expected_quip.zh,
            };

            let bubble = world
                .query::<BossBanterBubble>()
                .iter()
                .find_map(|(e, _)| {
                    (!is_hidden_in_tree(world, e))
                        .then(|| world.get::<ComputedRect>(e).map(|r| r.0))
                        .flatten()
                })
                .unwrap_or_else(|| panic!("{w}x{h} {lang:?}: BossBanterBubble not visible"));
            assert!(
                bubble.w > Fixed::ZERO && bubble.h > Fixed::ZERO,
                "{w}x{h} {lang:?}: zero-sized banter bubble {bubble:?}"
            );
            assert!(
                bubble.x >= Fixed::ZERO
                    && bubble.y >= Fixed::ZERO
                    && bubble.x + bubble.w <= Fixed::from(w)
                    && bubble.y + bubble.h <= Fixed::from(h),
                "{w}x{h} {lang:?}: banter bubble {bubble:?} clips outside viewport"
            );

            // Verify actual localized banter text rendered inside the visible UI tree.
            let saw_quip = world.query::<Text>().iter().any(|(e, t)| {
                !is_hidden_in_tree(world, e) && t.resolve(i18n_res).contains(expected_str)
            });
            assert!(
                saw_quip,
                "{w}x{h} {lang:?}: missing banter text {expected_str:?}"
            );

            // Find the visible Boss Plate / Boss Strip rect and assert bubble sits strictly below it.
            let boss_names = ["Debt Collector", "终极审计官", "Audit", "审计官"];
            let boss_plate_rect = world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    if is_hidden_in_tree(world, e) {
                        return None;
                    }
                    if !boss_names.contains(&t.resolve(i18n_res).as_ref()) {
                        return None;
                    }
                    let mut cur = e;
                    while world.get::<GameSurface>(cur).is_none() {
                        cur = world.get::<Parent>(cur)?.0;
                    }
                    world.get::<ComputedRect>(cur).map(|r| r.0)
                })
                .unwrap_or_else(|| panic!("{w}x{h} {lang:?}: boss plate not visible"));
            assert!(
                bubble.y >= boss_plate_rect.y + boss_plate_rect.h,
                "{w}x{h} {lang:?}: banter {bubble:?} must sit below boss plate {boss_plate_rect:?}"
            );

            // Clear of VitalsPlate and Minimap.
            let vitals = world
                .query::<VitalsPlate>()
                .iter()
                .find_map(|(e, _)| {
                    (!is_hidden_in_tree(world, e))
                        .then(|| world.get::<ComputedRect>(e).map(|r| r.0))
                        .flatten()
                })
                .expect("VitalsPlate visible");
            assert!(
                bubble.intersect(&vitals).is_none(),
                "{w}x{h} {lang:?}: banter {bubble:?} overlaps vitals {vitals:?}"
            );
            if let Some(map_rect) = world.query::<MinimapCanvas>().iter().find_map(|(e, m)| {
                (!m.full && !is_hidden_in_tree(world, e))
                    .then(|| world.get::<ComputedRect>(e).map(|r| r.0))
                    .flatten()
            }) {
                assert!(
                    bubble.intersect(&map_rect).is_none(),
                    "{w}x{h} {lang:?}: banter {bubble:?} overlaps minimap {map_rect:?}"
                );
            }

            // KPI Protocol (+50%) & Endless Mutator (LAP 1) micro-badges both render cleanly inside viewport.
            let kpi_rect = world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    (!is_hidden_in_tree(world, e) && t.resolve(i18n_res).starts_with("KPI +50%"))
                        .then(|| world.get::<ComputedRect>(e).map(|r| r.0))
                        .flatten()
                })
                .unwrap_or_else(|| panic!("{w}x{h} {lang:?}: missing KPI +50% micro-badge"));
            let lap_rect = world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    (!is_hidden_in_tree(world, e) && t.resolve(i18n_res).starts_with("LAP 1"))
                        .then(|| world.get::<ComputedRect>(e).map(|r| r.0))
                        .flatten()
                })
                .unwrap_or_else(|| panic!("{w}x{h} {lang:?}: missing LAP 1 mutator micro-badge"));
            for badge in [kpi_rect, lap_rect] {
                assert!(
                    badge.x >= Fixed::ZERO
                        && badge.y >= Fixed::ZERO
                        && badge.x + badge.w <= Fixed::from(w)
                        && badge.y + badge.h <= Fixed::from(h),
                    "{w}x{h} {lang:?}: badge {badge:?} clips viewport"
                );
            }
            assert!(
                kpi_rect.intersect(&lap_rect).is_none(),
                "{w}x{h} {lang:?}: KPI {kpi_rect:?} overlaps LAP {lap_rect:?}"
            );
        }
    }
}

#[test]
fn v18_work_order_modal_renders_cleanly_and_tapping_resolves_enabled_option() {
    use mirui::input::event::input::{PointerButton, PointerKind};
    use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
    use mirui::surface::InputEvent;
    use mirui::ui::{branch::is_hidden_in_tree, widgets::Text};
    use p0nic::i18n::Lang;
    use p0nic::sim::{RunMode, WorkOrderKind};
    use p0nic::ui::work_order::{WorkOrderModal, WorkOrderOptionCard};

    let _clock = mock::install();
    for (w, h, lang) in [
        (1280, 720, Lang::En),
        (1280, 720, Lang::Zh),
        (960, 640, Lang::Zh),
        (390, 844, Lang::En),
        (390, 844, Lang::Zh),
        (844, 390, Lang::En),
        (640, 294, Lang::Zh),
        (400, 225, Lang::En),
    ] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        app.add_system(sim_input_system::system());
        game.set_mode(RunMode::Tower);
        game.start_run();
        game.update(|g| {
            g.skip_cine();
            g.set_lang(lang);
            g.sim.debt.pct = 0; // Makes DebtSecuritization options 0 & 1 locked, option 2 enabled!
            g.sim.player.materials = 10;
            g.sim.enemies.clear();
            g.sim.tower.active_combat_room = None;
            g.sim.work_order.active = true;
            g.sim.work_order.resolved = false;
            g.sim.work_order.kind = WorkOrderKind::DebtSecuritization;
            g.sim.work_order.x = g.sim.player.x;
            g.sim.work_order.y = g.sim.player.y;
        });
        tick(&mut app, 2);
        // Open via the real ground-beacon primary interaction path (`ContextPrompt::WorkOrder`).
        game.interact_primary();
        tick(&mut app, 4);
        app.render().unwrap();

        let world = &app.world;
        let i18n_res = world.resource::<mirui::core::i18n::I18n>();
        let modal = world
            .query::<WorkOrderModal>()
            .iter()
            .find_map(|(e, _)| {
                (!is_hidden_in_tree(world, e))
                    .then(|| world.get::<ComputedRect>(e).map(|r| r.0))
                    .flatten()
            })
            .unwrap_or_else(|| panic!("{w}x{h} {lang:?}: WorkOrderModal not visible"));
        assert!(
            modal.x >= Fixed::ZERO
                && modal.y >= Fixed::ZERO
                && modal.x + modal.w <= Fixed::from(w)
                && modal.y + modal.h <= Fixed::from(h),
            "{w}x{h} {lang:?}: WorkOrderModal {modal:?} clips outside viewport"
        );

        let mut cards = world
            .query::<WorkOrderOptionCard>()
            .iter()
            .filter(|(e, _)| !is_hidden_in_tree(world, *e))
            .filter_map(|(e, c)| Some((c.index, world.get::<ComputedRect>(e)?.0)))
            .collect::<Vec<_>>();
        cards.sort_by_key(|c| c.0);
        assert_eq!(cards.len(), 3, "{w}x{h} {lang:?}: expected 3 option cards");
        for i in 0..3 {
            let (idx, r) = cards[i];
            assert_eq!(idx as usize, i);
            assert!(
                r.w > Fixed::ZERO
                    && r.h > Fixed::ZERO
                    && r.x >= modal.x
                    && r.y >= modal.y
                    && r.x + r.w <= modal.x + modal.w
                    && r.y + r.h <= modal.y + modal.h,
                "{w}x{h} {lang:?}: option {i} {r:?} escapes modal {modal:?}"
            );
            if i > 0 {
                assert!(
                    cards[i - 1].1.y + cards[i - 1].1.h <= r.y,
                    "{w}x{h} {lang:?}: options {} and {} overlap",
                    i - 1,
                    i
                );
            }
        }

        // Verify locked hint appears for disabled options.
        let locked_needle = match lang {
            Lang::En => "Locked",
            Lang::Zh => "条件不足",
        };
        assert!(
            world.query::<Text>().iter().any(|(e, t)| {
                !is_hidden_in_tree(world, e) && t.resolve(i18n_res) == locked_needle
            }),
            "{w}x{h} {lang:?}: missing locked hint {locked_needle:?}"
        );

        let tap = |app: &mut App<_, _>, r: Rect| {
            let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
            for event in [
                InputEvent::PointerDown {
                    kind: PointerKind::Mouse,
                    id: 0,
                    x,
                    y,
                    button: PointerButton::Primary,
                },
                InputEvent::PointerUp {
                    kind: PointerKind::Mouse,
                    id: 0,
                    x,
                    y,
                    button: PointerButton::Primary,
                },
            ] {
                app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
                tick(app, 1);
            }
        };

        // Tapping disabled option 0 leaves modal open and materials unchanged.
        tap(&mut app, cards[0].1);
        assert!(game.hud().work_order_open);
        assert_eq!(game.read(|g| g.sim.player.materials), 10);

        // Tapping enabled option 2 resolves DebtSecuritization (+20 Gold) and closes modal.
        tap(&mut app, cards[2].1);
        tick(&mut app, 2);
        assert!(
            !game.hud().work_order_open,
            "{w}x{h} {lang:?}: tapping enabled option 2 must close Work Order modal"
        );
        assert!(game.read(|g| g.sim.work_order.resolved));
        assert_eq!(game.read(|g| g.sim.player.materials), 30);
    }
}

#[test]
fn v18_sandbox_hud_and_hot_swap_drawer_fit_all_viewports_and_update_state() {
    use mirui::input::event::input::{PointerButton, PointerKind};
    use mirui::input::event::sim::{SimCommand, SimulatedInput, sim_input_system};
    use mirui::surface::InputEvent;
    use mirui::ui::{branch::is_hidden_in_tree, widgets::Text};
    use p0nic::data::{CharacterId, MiddlewareId, WeaponId};
    use p0nic::i18n::Lang;
    use p0nic::sim::RingArchetype;
    use p0nic::ui::arena::VitalsPlate;
    use p0nic::ui::sandbox::{SandboxHotSwapDrawer, SandboxTelemetryBar};

    let _clock = mock::install();
    let tap_center = |app: &mut App<_, _>, r: Rect| {
        let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
        for event in [
            InputEvent::PointerDown {
                kind: PointerKind::Mouse,
                id: 0,
                x,
                y,
                button: PointerButton::Primary,
            },
            InputEvent::PointerUp {
                kind: PointerKind::Mouse,
                id: 0,
                x,
                y,
                button: PointerButton::Primary,
            },
        ] {
            app.add_resource(SimulatedInput::new(vec![SimCommand::at(0, event)]));
            tick(app, 1);
        }
    };

    // 1. Layout check across all 6 canonical viewports (telemetry bar + open hot-swap drawer).
    for (w, h, lang) in [
        (1280, 720, Lang::En),
        (1280, 720, Lang::Zh),
        (960, 640, Lang::Zh),
        (390, 844, Lang::En),
        (390, 844, Lang::Zh),
        (844, 390, Lang::En),
        (640, 294, Lang::Zh),
        (400, 225, Lang::En),
    ] {
        mock::set_ms(0);
        let mut app = App::headless(w, h);
        let game = install(&mut app);
        game.set_lang(lang);
        game.start_sandbox(CharacterId::ALL[0]);
        tick(&mut app, 4);
        app.render().unwrap();

        let bar = app
            .world
            .query::<SandboxTelemetryBar>()
            .iter()
            .find_map(|(e, _)| {
                (!is_hidden_in_tree(&app.world, e))
                    .then(|| app.world.get::<ComputedRect>(e).map(|r| r.0))
                    .flatten()
            })
            .unwrap_or_else(|| panic!("{w}x{h} {lang:?}: SandboxTelemetryBar not visible"));
        let vitals = app
            .world
            .query::<VitalsPlate>()
            .iter()
            .find_map(|(e, _)| {
                (!is_hidden_in_tree(&app.world, e))
                    .then(|| app.world.get::<ComputedRect>(e).map(|r| r.0))
                    .flatten()
            })
            .expect("VitalsPlate visible in sandbox");
        assert!(
            bar.w > Fixed::from_int(200)
                && bar.h > Fixed::from_int(50)
                && bar.x >= Fixed::ZERO
                && bar.y >= Fixed::ZERO
                && bar.x + bar.w <= Fixed::from(w)
                && bar.y + bar.h <= Fixed::from(h),
            "{w}x{h} {lang:?}: SandboxTelemetryBar {bar:?} clips or collapses"
        );
        assert!(
            bar.intersect(&vitals).is_none(),
            "{w}x{h} {lang:?}: SandboxTelemetryBar {bar:?} overlaps VitalsPlate {vitals:?}"
        );

        // Open hot-swap drawer and verify zero clipping across all 6 viewports!
        game.toggle_sandbox_drawer();
        tick(&mut app, 4);
        app.render().unwrap();

        let drawer = app
            .world
            .query::<SandboxHotSwapDrawer>()
            .iter()
            .find_map(|(e, _)| {
                (!is_hidden_in_tree(&app.world, e))
                    .then(|| app.world.get::<ComputedRect>(e).map(|r| r.0))
                    .flatten()
            })
            .unwrap_or_else(|| panic!("{w}x{h} {lang:?}: SandboxHotSwapDrawer not visible"));
        assert!(
            drawer.w > Fixed::from_int(240)
                && drawer.h > Fixed::from_int(120)
                && drawer.x >= Fixed::ZERO
                && drawer.y >= Fixed::ZERO
                && drawer.x + drawer.w <= Fixed::from(w)
                && drawer.y + drawer.h <= Fixed::from(h),
            "{w}x{h} {lang:?}: SandboxHotSwapDrawer {drawer:?} clips or collapses"
        );
        if h >= 540 {
            let bar_with_drawer = app
                .world
                .query::<SandboxTelemetryBar>()
                .iter()
                .find_map(|(e, _)| {
                    (!is_hidden_in_tree(&app.world, e))
                        .then(|| app.world.get::<ComputedRect>(e).map(|r| r.0))
                        .flatten()
                })
                .expect("telemetry bar stays visible on tall screens");
            assert!(
                drawer.intersect(&bar_with_drawer).is_none(),
                "{w}x{h} {lang:?}: drawer {drawer:?} overlaps telemetry bar {bar_with_drawer:?}"
            );
        }
    }

    // 2. Interactive tapping test on 1280x720: Dummy, Debt -> RedHotLeverage, Drawer slot + middleware/weapon swap.
    mock::set_ms(0);
    let mut app = App::headless(1280, 720);
    let game = install(&mut app);
    app.add_system(sim_input_system::system());
    game.set_lang(Lang::En);
    game.start_sandbox(CharacterId::Allrounder);
    tick(&mut app, 4);

    let tap_text = |app: &mut App<_, _>, needle: &str| {
        let rect = {
            let i18n_res = app.world.resource::<mirui::core::i18n::I18n>();
            app.world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    (!is_hidden_in_tree(&app.world, e) && t.resolve(i18n_res) == needle)
                        .then(|| app.world.get::<ComputedRect>(e).map(|r| r.0))
                        .flatten()
                })
                .unwrap_or_else(|| panic!("missing text {needle:?}"))
        };
        tap_center(app, rect);
    };

    // Cycle Dummy 1 -> 2 -> 3
    assert_eq!(game.sandbox_dps().dummy_count, 1);
    tap_text(&mut app, "Dummy 1");
    tick(&mut app, 2);
    assert_eq!(game.sandbox_dps().dummy_count, 2);
    tap_text(&mut app, "Dummy 2");
    tick(&mut app, 2);
    assert_eq!(game.sandbox_dps().dummy_count, 3);

    // Cycle Debt 0% -> 50% -> 80% (updates ring_archetype to RedHotLeverage!)
    assert_eq!(game.sandbox_dps().debt_pct, 0);
    tap_text(&mut app, "Debt 0%");
    tick(&mut app, 2);
    assert_eq!(game.sandbox_dps().debt_pct, 50);
    tap_text(&mut app, "Debt 50%");
    tick(&mut app, 2);
    assert_eq!(game.sandbox_dps().debt_pct, 80);
    assert_eq!(game.hud().ring_archetype, RingArchetype::RedHotLeverage);

    // Open hot-swap drawer, select slot #2, switch to Middlewares, tap first middleware card!
    tap_text(&mut app, "Config Tab");
    tick(&mut app, 3);
    assert!(game.sandbox_drawer_open());

    tap_text(&mut app, "#2 Empty");
    tick(&mut app, 2);
    assert_eq!(game.sandbox_selected_slot(), 1);

    tap_text(&mut app, "Middlewares");
    tick(&mut app, 2);
    let first_mw_name = MiddlewareId::ALL[0].def().name.0;
    tap_text(&mut app, first_mw_name);
    tick(&mut app, 2);
    assert_eq!(
        game.ring_slots()[1].kind,
        p0nic::model::RingSlotKind::Middleware(MiddlewareId::ALL[0])
    );

    // Switch back to Weapons, select T4, tap slot #3 and equip WeaponId::ALL[1] at tier 4!
    let drawer_bounds = app
        .world
        .query::<SandboxHotSwapDrawer>()
        .iter()
        .find_map(|(e, _)| {
            (!is_hidden_in_tree(&app.world, e))
                .then(|| app.world.get::<ComputedRect>(e).map(|r| r.0))
                .flatten()
        })
        .expect("visible SandboxHotSwapDrawer");
    let tap_drawer_text = |app: &mut App<_, _>, needle: &str| {
        let rect = {
            let i18n_res = app.world.resource::<mirui::core::i18n::I18n>();
            app.world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    if is_hidden_in_tree(&app.world, e) || t.resolve(i18n_res) != needle {
                        return None;
                    }
                    let r = app.world.get::<ComputedRect>(e)?.0;
                    (r.w > Fixed::ZERO && r.intersect(&drawer_bounds).is_some()).then_some(r)
                })
                .unwrap_or_else(|| panic!("missing drawer text {needle:?}"))
        };
        tap_center(app, rect);
    };
    tap_drawer_text(&mut app, "Weapons");
    tick(&mut app, 2);
    tap_drawer_text(&mut app, "T4");
    tick(&mut app, 2);
    tap_drawer_text(&mut app, "#3 Empty");
    tick(&mut app, 2);
    let pick_wpn = WeaponId::ALL[1];
    tap_drawer_text(&mut app, pick_wpn.def().name.0);
    tick(&mut app, 2);
    assert_eq!(
        game.ring_slots()[2].kind,
        p0nic::model::RingSlotKind::Weapon(pick_wpn)
    );
    assert_eq!(game.ring_slots()[2].tier, 4);
}
