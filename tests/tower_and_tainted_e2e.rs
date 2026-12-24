//! Deep automated end-to-end playthrough tests for Tower of Crunch (1F..4F +
//! 5F Nasdaq + 404 Void), all 5 Tainted Heroes, Atrium Workbench / 6-Ring /
//! Unsafe Cast, and anti-softlock physics invariants.

use mirui::core::model::ModelHandle;
use mirui::core::time::mock;
use mirui::prelude::*;
use mirui::surface::framebuf::FramebufSurface;
use mirui::types::{Fixed, PhysicalRect};
use p0nic::data::{
    ActiveArtifactId, CharacterId, EnemyId, HotfixMacroId, ItemId, MiddlewareId, WeaponId,
};
use p0nic::install;
use p0nic::model::{ContextPrompt, Screen};
use p0nic::sim::props::PropKind;
use p0nic::sim::tower::{RoomKind, RunMode, TOWER_TILE, TileKind, TowerState};
use p0nic::sim::{FIXED_DT, Hazard, HazardKind, MoveInput, OfferKind, Phase, RunConfig, Sim};

type Flush = fn(&[u8], PhysicalRect);
const FLUSH: Flush = |_buf, _area| {};

fn zero_input() -> MoveInput {
    MoveInput {
        x: Fixed::ZERO,
        y: Fixed::ZERO,
    }
}

/// Grant a weapon or item via a real free 3D pedestal pickup right under the player.
fn pickup_offer(sim: &mut Sim, kind: OfferKind) {
    let (px, py) = (sim.player.x, sim.player.y);
    assert!(sim.spawn_pedestal(kind, px, py, 0, 0, false, false));
    assert!(sim.interact_nearest_pedestal(false));
}

fn steer_toward(px: Fixed, py: Fixed, tx: Fixed, ty: Fixed) -> MoveInput {
    let dx = tx - px;
    let dy = ty - py;
    let bx = i64::from(dx.to_bits());
    let by = i64::from(dy.to_bits());
    let d = Fixed::from_bits(((bx * bx + by * by) as u64).isqrt().min(i32::MAX as u64) as i32);
    if d <= Fixed::from_int(6) {
        zero_input()
    } else {
        MoveInput {
            x: (dx / d).clamp(-Fixed::ONE, Fixed::ONE),
            y: (dy / d).clamp(-Fixed::ONE, Fixed::ONE),
        }
    }
}

fn assert_tower_invariants(sim: &Sim, ctx: &str) {
    let (pc, pr) = TowerState::world_to_tile(sim.player.x, sim.player.y);
    assert!(
        sim.tower.tile(pc, pr).admits(sim.mobility()),
        "{ctx}: player stuck on non-walkable tile {:?} at ({pc},{pr}) pos=({},{})",
        sim.tower.tile(pc, pr),
        sim.player.x.to_int(),
        sim.player.y.to_int()
    );
    if let Some(ri) = sim.tower.active_combat_room {
        let room = sim.tower.rooms[usize::from(ri)];
        let min_x = Fixed::from_int(i32::from(room.x0) * TOWER_TILE);
        let max_x = Fixed::from_int(i32::from(room.x0 + room.w) * TOWER_TILE);
        let min_y = Fixed::from_int(i32::from(room.y0) * TOWER_TILE);
        let max_y = Fixed::from_int(i32::from(room.y0 + room.h) * TOWER_TILE);
        for e in &sim.enemies {
            if !e.alive {
                continue;
            }
            let (ec, er) = TowerState::world_to_tile(e.x, e.y);
            assert!(
                sim.tower.tile(ec, er).admits(e.mobility()),
                "{ctx}: enemy {:?} stuck on non-walkable tile {:?} at ({ec},{er})",
                e.kind,
                sim.tower.tile(ec, er)
            );
            assert!(
                e.x >= min_x && e.x <= max_x && e.y >= min_y && e.y <= max_y,
                "{ctx}: enemy {:?} escaped locked room {} (x={}, y={})",
                e.kind,
                ri,
                e.x.to_int(),
                e.y.to_int()
            );
        }
    }
}

/// Walk directly to `(tx, ty)` using real simulation physics (handling any
/// room combat encounter or level-up along the way), asserting zero softlocks.
fn walk_and_fight_to(sim: &mut Sim, tx: Fixed, ty: Fixed, max_steps: usize, ctx: &str) {
    let mut orbit_tick = 0i32;
    for step in 0..max_steps {
        if sim.phase == Phase::LevelUp {
            while sim.phase == Phase::LevelUp {
                assert!(sim.choose_upgrade(0), "{ctx}: levelup choice failed");
            }
            assert_eq!(
                sim.phase,
                Phase::Arena,
                "{ctx}: Tower levelup must return cleanly to Arena"
            );
            continue;
        }
        if sim.phase != Phase::Arena {
            break;
        }
        // Keep test harness alive during topology/anti-softlock endurance sweep
        // (separate mortal balance test below verifies fair survival without heals).
        sim.player.max_hp = sim.player.max_hp.max(Fixed::from_int(120));
        sim.player.hp = sim.player.max_hp;
        if sim.player.shield < sim.player.max_shield * Fixed::HALF {
            sim.player.shield = sim.player.max_shield;
        }
        // A vault can sit beyond an optional trial. Accept its next round
        // deliberately so the route includes combat and the normal clear.
        if sim.can_continue_trial() {
            assert!(sim.continue_trial());
        }
        let input = if let Some(ri) = sim.tower.active_combat_room {
            orbit_tick += 1;
            let (cx, cy) = sim.tower.rooms[usize::from(ri)].center_world();
            let ang = Fixed::from_int(orbit_tick) / Fixed::from_int(30);
            // If we have a live enemy far from center (e.g. Shooter in a tall room corner),
            // bias our orbit anchor toward it so melee heroes close distance reliably.
            let nearest = sim.enemies.iter().filter(|e| e.alive).min_by_key(|e| {
                let dx = (e.x - sim.player.x).to_int().abs();
                let dy = (e.y - sim.player.y).to_int().abs();
                dx + dy
            });
            // A fixed turret on the other side of a pillar won't come to
            // the orbit. Follow the walkable lane to it with real inputs.
            if orbit_tick > 240
                && let Some(e) = nearest
                && (matches!(e.kind, EnemyId::CrossClock | EnemyId::SkewClock)
                    || (sim.player.x - e.x).abs() + (sim.player.y - e.y).abs()
                        > Fixed::from_int(135))
            {
                let input = route_input(sim, e.x, e.y);
                sim.step(FIXED_DT, input);
                sim.drain_events().for_each(drop);
                assert_tower_invariants(sim, ctx);
                continue;
            }
            let (ax, ay) = nearest
                .map(|e| ((cx + e.x) * Fixed::HALF, (cy + e.y) * Fixed::HALF))
                .unwrap_or((cx, cy));
            let gx = ax + Fixed::cos_rad(ang) * Fixed::from_int(80);
            let gy = ay + Fixed::sin_rad(ang) * Fixed::from_int(55);
            if step % 150 == 0 {
                let _ = sim.trigger_dash(steer_toward(sim.player.x, sim.player.y, gx, gy));
            }
            steer_toward(sim.player.x, sim.player.y, gx, gy)
        } else {
            let dx = (sim.player.x - tx).abs();
            let dy = (sim.player.y - ty).abs();
            if dx <= Fixed::from_int(28) && dy <= Fixed::from_int(28) {
                return;
            }
            route_input(sim, tx, ty)
        };
        sim.step(FIXED_DT, input);
        sim.drain_events().for_each(|_| {});
        assert_tower_invariants(sim, ctx);
    }
    let enemy_dump: Vec<String> = sim
        .enemies
        .iter()
        .map(|e| {
            format!(
                "{:?}(hp={},pos=({},{}),state={:?})",
                e.kind,
                e.hp.to_int(),
                e.x.to_int(),
                e.y.to_int(),
                e.state
            )
        })
        .collect();
    panic!(
        "{ctx}: failed to reach ({},{}) within {max_steps} steps; stuck at ({},{}), active_room={:?}, phase={:?}, enemies={enemy_dump:?}",
        tx.to_int(),
        ty.to_int(),
        sim.player.x.to_int(),
        sim.player.y.to_int(),
        sim.tower.active_combat_room,
        sim.phase,
    );
}

/// Follow an A* path with real movement. Furniture can occupy the centre
/// of an otherwise walkable tile or leave a lane only half a tile wide.
/// Replan from the actual position as combat changes cover and doors.
fn route_input(sim: &Sim, tx: Fixed, ty: Fixed) -> MoveInput {
    use p0nic::sim::tower::{TOWER_COLS, TOWER_ROWS};
    use std::{cmp::Reverse, collections::BinaryHeap};
    const STEP: i32 = TOWER_TILE / 4;
    const W: usize = TOWER_COLS * 4;
    const H: usize = TOWER_ROWS * 4;
    let align = |v: Fixed| ((v.to_int() + STEP / 2) / STEP).max(0) as usize;
    let index = |x: Fixed, y: Fixed| align(x).min(W - 1) + W * align(y).min(H - 1);
    let (px, py) = (sim.player.x, sim.player.y);
    let start = index(px, py);
    let goal = index(tx, ty);
    let mut blocked = vec![false; W * H];
    for p in sim.world_props.props.iter().filter(|p| p.blocks_actor()) {
        let margin = (p.radius + sim.player.radius).ceil().to_int() + 2;
        let (x, y) = (align(p.x), align(p.y));
        for j in y.saturating_sub(3)..=(y + 3).min(H - 1) {
            for i in x.saturating_sub(3)..=(x + 3).min(W - 1) {
                let d = (i as i32 * STEP - p.x.to_int()).pow(2)
                    + (j as i32 * STEP - p.y.to_int()).pow(2);
                if d < margin * margin {
                    blocked[i + W * j] = true;
                }
            }
        }
    }
    let mut cost = vec![u16::MAX; W * H];
    let mut prev = vec![u16::MAX; W * H];
    let estimate = |i: usize| ((i % W).abs_diff(goal % W) + (i / W).abs_diff(goal / W)) as u16;
    cost[start] = 0;
    let mut queue = BinaryHeap::from([Reverse((estimate(start), 0u16, start))]);
    let mut end = start;
    while let Some(Reverse((_, d, k))) = queue.pop() {
        if cost[k] != d {
            continue;
        }
        if estimate(k) < estimate(end) {
            end = k;
        }
        if k == goal || estimate(k) == 1 && blocked[goal] {
            break;
        }
        let (x, y) = (k % W, k / W);
        for (i, j) in [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ] {
            if i == 0 || j == 0 || i >= W || j >= H {
                continue;
            }
            let n = i + j * W;
            if cost[n] <= d + 1 || blocked[n] {
                continue;
            }
            // A sample exactly on a seam touches both neighbouring cells.
            if !((j - 1) / 4..=j / 4)
                .all(|b| ((i - 1) / 4..=i / 4).all(|a| sim.tower.tile(a, b).walkable()))
            {
                continue;
            }
            cost[n] = d + 1;
            prev[n] = k as u16;
            queue.push(Reverse((d + 1 + estimate(n), d + 1, n)));
        }
    }
    if end == start {
        return steer_toward(px, py, tx, ty);
    }
    while cost[end] > 1 {
        end = usize::from(prev[end]);
    }
    let at = |v: usize| Fixed::from_int(v as i32 * STEP);
    steer_toward(px, py, at(end % W), at(end / W))
}

#[test]
fn tower_full_ascent_1f_to_404_zero_softlocks() {
    // Test 3 seeds covering multiple floor templates + both mirror_x variants!
    for &seed in &[1u64, 2, 7] {
        let mut sim = Sim::new_with_mode(
            RunConfig {
                character: CharacterId::Allrounder,
                weapon: WeaponId::Missile,
                danger: 0,
                seed,
            },
            RunMode::Tower,
        );
        pickup_offer(&mut sim, OfferKind::Weapon(WeaponId::CopyPaste, 4));
        pickup_offer(&mut sim, OfferKind::Weapon(WeaponId::Fireball, 4));
        sim.grant_middleware(MiddlewareId::HomingRouter, 3);
        sim.grant_middleware(MiddlewareId::CritCompiler, 3);
        sim.player.materials = 300;

        for floor in 1u8..=4 {
            assert_eq!(sim.tower.floor, floor);
            let ctx = format!("seed={seed} floor={floor} layout={}", sim.tower.layout_id);

            // 1. Test Atrium Workbench (opens Shop once with fresh offers; reopening keeps offers).
            let sk = sim
                .world_props
                .props
                .iter()
                .copied()
                .find(|p| p.active && p.kind == PropKind::Shopkeeper)
                .expect("atrium shopkeeper");
            walk_and_fight_to(&mut sim, sk.x, sk.y + Fixed::from_int(40), 600, &ctx);
            assert!(sim.near_shop_workbench(), "{ctx}: should detect workbench");
            assert!(sim.open_tower_workbench(), "{ctx}: workbench should open");
            assert_eq!(sim.phase, Phase::Shop);
            let first_offers = sim.offers.clone();
            assert!(sim.swap_ring_slots(0, 1));
            assert!(sim.next_wave(), "{ctx}: exit workbench back to floor");
            assert_eq!(sim.phase, Phase::Arena);
            assert!(sim.open_tower_workbench());
            assert_eq!(
                sim.offers, first_offers,
                "{ctx}: reopening workbench must not grant free reroll"
            );
            assert!(sim.next_wave());

            // 2. Test all 3 Vault Laser Gate paths across floors + Chmod777!
            let (ax, ay) = sim.tower.rooms[0].center_world();
            let (_, (vc, vr), (ac, ar)) = sim.tower.vault_entrance().expect("vault door");
            let centre = |i: usize| Fixed::from_int(i as i32 * TOWER_TILE + TOWER_TILE / 2);
            walk_and_fight_to(&mut sim, centre(ac), centre(ar), 4000, &ctx);
            assert!(
                sim.near_vault_door(),
                "{ctx}: near vault door at ({vc},{vr}), approach ({ac},{ar}), player ({},{}), room {:?}, combat {:?}, unlocked={}, lockdown={:?}",
                sim.player.x.to_int(),
                sim.player.y.to_int(),
                sim.tower.rooms[usize::from(sim.tower.current_room)],
                sim.tower.active_combat_room,
                sim.tower.vault_unlocked,
                sim.tower.vault_lockdown_timer
            );
            match floor {
                1 => assert!(sim.open_vault_pay(), "{ctx}: Path A pay"),
                2 => assert!(sim.open_vault_debt(), "{ctx}: Path B debt"),
                3 => {
                    // Fire the player's actual weapon at the door. There is
                    // no interaction shortcut, even when standing next to it.
                    sim.active.aim_mode = p0nic::sim::AimMode::Manual;
                    sim.set_manual_aim(centre(vc), centre(vr));
                    for _ in 0..720 {
                        sim.step(FIXED_DT, zero_input());
                        sim.drain_events().for_each(|_| {});
                        if sim.tower.vault_lockdown_timer > Fixed::ZERO {
                            break;
                        }
                    }
                    sim.active.aim_mode = p0nic::sim::AimMode::Auto;
                    assert!(!sim.tower.vault_unlocked);
                    assert!(sim.tower.vault_lockdown_timer > Fixed::ZERO);
                    for _ in 0..900 {
                        if sim.phase == Phase::LevelUp {
                            while sim.phase == Phase::LevelUp {
                                sim.choose_upgrade(0);
                            }
                            continue;
                        }
                        sim.player.hp = sim.player.max_hp;
                        let inp = sim
                            .enemies
                            .first()
                            .map(|e| steer_toward(sim.player.x, sim.player.y, e.x, e.y))
                            .unwrap_or_else(zero_input);
                        sim.step(FIXED_DT, inp);
                        sim.drain_events().for_each(|_| {});
                        assert_tower_invariants(&sim, &ctx);
                        if sim.enemies.is_empty() && sim.tower.vault_unlocked {
                            break;
                        }
                    }
                    assert!(sim.tower.vault_unlocked);
                    assert!(
                        sim.enemies.is_empty(),
                        "{ctx}: Path C lockdown enemies must all be reachable"
                    );
                }
                _ => {
                    sim.grant_hotfix_macro(HotfixMacroId::Chmod777);
                    assert!(sim.trigger_hotfix_macro());
                    assert!(sim.tower.vault_unlocked);
                }
            }
            let (vx, vy) = sim.tower.rooms[1].center_world();
            walk_and_fight_to(&mut sim, vx, vy, 800, &ctx);
            walk_and_fight_to(&mut sim, ax, ay, 3600, &ctx);

            // 3. Walk into secret host room -> fight -> breach WallCracked via Auto-Aim -> Secret!
            let host_idx = usize::from(sim.tower.secret_host_room);
            let (hx, hy) = sim.tower.rooms[host_idx].center_world();
            walk_and_fight_to(&mut sim, hx, hy, 4200, &ctx);
            assert!(
                sim.tower.rooms[host_idx].cleared,
                "{ctx}: secret host must clear"
            );

            let (sx, sy) = sim.tower.rooms[4].center_world();
            // Stand inside the host room right next to the shared cracked wall tile.
            let host_room = sim.tower.rooms[host_idx];
            let mut stand_pt = (hx, hy);
            'find_stand: for r in
                usize::from(host_room.y0 + 1)..usize::from(host_room.y0 + host_room.h - 1)
            {
                for c in usize::from(host_room.x0 + 1)..usize::from(host_room.x0 + host_room.w - 1)
                {
                    if !sim.tower.tile(c, r).walkable() {
                        continue;
                    }
                    let adj_cracked = [
                        (c.wrapping_sub(1), r),
                        (c + 1, r),
                        (c, r.wrapping_sub(1)),
                        (c, r + 1),
                    ]
                    .iter()
                    .any(|&(nc, nr)| sim.tower.tile(nc, nr) == TileKind::WallCracked);
                    if adj_cracked {
                        stand_pt = (
                            Fixed::from_int(c as i32 * TOWER_TILE + TOWER_TILE / 2),
                            Fixed::from_int(r as i32 * TOWER_TILE + TOWER_TILE / 2),
                        );
                        break 'find_stand;
                    }
                }
            }
            walk_and_fight_to(&mut sim, stand_pt.0, stand_pt.1, 1000, &ctx);
            for _ in 0..480 {
                sim.step(FIXED_DT, zero_input());
                sim.drain_events().for_each(|_| {});
                if sim.tower.secret_breached {
                    break;
                }
            }
            assert!(
                sim.tower.secret_breached,
                "{ctx}: default Auto-Aim must naturally breach Cracked Secret Wall!"
            );
            walk_and_fight_to(&mut sim, sx, sy, 1000, &ctx);
            if floor == 3 {
                let closet_x = sim.tower.rooms[4].center_world().0 + Fixed::from_int(80);
                walk_and_fight_to(&mut sim, closet_x, sy, 400, &ctx);
                assert!(
                    sim.meta.has_tainted(CharacterId::Allrounder),
                    "{ctx}: walking near 3F TaintedCloset unlocks Tainted form"
                );
            }
            walk_and_fight_to(&mut sim, ax, ay, 1200, &ctx);

            // 4. Walk through Cubicles -> BossHall and defeat Floor Boss!
            // On 4F layouts where the Outpost (ProdOutage mini-boss) lies on the
            // route from Atrium to Cubicles, this walk clears both rooms sequentially.
            let (cx, cy) = sim.tower.rooms[5].center_world();
            walk_and_fight_to(&mut sim, cx, cy, 6400, &ctx);
            assert!(sim.tower.rooms[5].cleared, "{ctx}: Cubicles must clear");

            let (bx, by) = sim.tower.rooms[6].center_world();
            // Boss Overhaul v2 beefed up 1F–4F bosses (up to ~26k HP 4F Tyrant);
            // allow generous anti-softlock step budget for this un-shopped harness
            // even on seeds where blind `choose_upgrade(0)` rolls zero dmg/aspd.
            walk_and_fight_to(&mut sim, bx, by, 16000, &ctx);
            assert!(
                sim.tower.boss_defeated_this_floor,
                "{ctx}: Floor Boss must be defeated cleanly"
            );
            assert!(sim.tower.elevator_ready, "{ctx}: Elevator must unlock");

            if floor < 4 {
                let (ex, ey) = (sim.tower.elevator_x, sim.tower.elevator_y);
                walk_and_fight_to(&mut sim, ex, ey, 600, &ctx);
                assert!(sim.near_elevator(), "{ctx}: near elevator");
                assert!(sim.take_tower_elevator(false), "{ctx}: ascend floor");
            }
        }

        // 5. After 4F Boss, Hidden Glitch Rift opens -> clear 5F Nasdaq, then 404 Void!
        assert!(sim.tower.glitch_rift_ready);
        assert!(sim.tower.can_enter_nasdaq_5f);
        assert!(sim.tower.can_enter_void_404);
        assert!(sim.enter_hidden_floor(false));
        assert_eq!(sim.tower.floor, 5);
        let (cx5, cy5) = sim.tower.rooms[5].center_world();
        walk_and_fight_to(&mut sim, cx5, cy5, 6400, "5F Cubicles");
        let (bx5, by5) = sim.tower.rooms[6].center_world();
        walk_and_fight_to(&mut sim, bx5, by5, 16000, "5F Nasdaq Boss");
        assert!(sim.tower.boss_defeated_this_floor);

        // Also test 404 Undefined Void floor end-to-end!
        sim.enter_tower_floor(6, 0);
        let (cx6, cy6) = sim.tower.rooms[5].center_world();
        walk_and_fight_to(&mut sim, cx6, cy6, 6400, "404 Cubicles");
        let (bx6, by6) = sim.tower.rooms[6].center_world();
        walk_and_fight_to(&mut sim, bx6, by6, 24000, "404 Undefined Boss");
        assert!(sim.tower.void_404_defeated);

        // Also test B2 Core Prod Database (floor 7) end-to-end with LegacyMonolith!
        sim.enter_tower_floor(7, 0);
        let (cx7, cy7) = sim.tower.rooms[5].center_world();
        walk_and_fight_to(&mut sim, cx7, cy7, 6400, "B2 Cubicles");
        let (bx7, by7) = sim.tower.rooms[6].center_world();
        walk_and_fight_to(&mut sim, bx7, by7, 24000, "B2 LegacyMonolith Boss");
        assert!(sim.tower.prod_b2_defeated);
        assert!(sim.take_tower_elevator(false));
        assert_eq!(sim.phase, Phase::Victory);
    }
}

#[test]
fn all_five_tainted_heroes_playable_in_tower_without_softlocks() {
    let roster = [
        (CharacterId::Allrounder, WeaponId::Missile),
        (CharacterId::Ranger, WeaponId::ShortArrow),
        (CharacterId::Warrior, WeaponId::ShortClub),
        (CharacterId::Engineer, WeaponId::Missile),
        (CharacterId::Mage, WeaponId::Fireball),
        (CharacterId::Tank, WeaponId::Missile),
    ];
    for (ch, w) in roster {
        let mut sim = Sim::new_with_options(
            RunConfig {
                character: ch,
                weapon: w,
                danger: 0,
                seed: 42,
            },
            RunMode::Tower,
            true,
        );
        pickup_offer(&mut sim, OfferKind::Weapon(w, 3));
        let ctx = format!("tainted={ch:?}");

        let (px, py) = sim.tower.rooms[2].center_world();
        walk_and_fight_to(&mut sim, px, py, 3200, &ctx);
        assert!(sim.tower.rooms[2].cleared, "{ctx}: Pantry must clear");

        if ch == CharacterId::Engineer {
            let (ax, ay) = sim.tower.rooms[0].center_world();
            walk_and_fight_to(&mut sim, ax, ay, 3600, &ctx);
            sim.add_tech_debt(100, false);
            assert_eq!(sim.debt.pct, 100);
            for _ in 0..300 {
                sim.step(FIXED_DT, zero_input());
                sim.drain_events().for_each(|_| {});
                assert_tower_invariants(&sim, "LeverageBroker DebtCollector");
                if sim.debt.collector_active {
                    break;
                }
            }
            assert!(
                sim.debt.collector_active,
                "Debt Collector must spawn inside Tower Atrium"
            );
            assert_tower_invariants(&sim, "DebtCollector post-spawn");
        }
    }
}

#[test]
fn tower_edge_cases_git_revert_hazards_and_sudo_rm_rf() {
    let mut sim = Sim::new_with_mode(
        RunConfig {
            character: CharacterId::Allrounder,
            weapon: WeaponId::Missile,
            danger: 0,
            seed: 9,
        },
        RunMode::Tower,
    );

    // 1. GitRevertHourglass inside a locked combat room MUST NOT teleport player out!
    sim.equip_active_artifact(ActiveArtifactId::GitRevertHourglass);
    for _ in 0..90 {
        sim.step(FIXED_DT, zero_input());
    }
    let (px, py) = sim.tower.rooms[2].center_world();
    sim.player.x = px;
    sim.player.y = py;
    sim.step(FIXED_DT, zero_input());
    assert_eq!(sim.tower.active_combat_room, Some(2));
    assert!(sim.trigger_active_artifact());
    assert_eq!(
        sim.tower.room_at(sim.player.x, sim.player.y),
        Some(2),
        "GitRevertHourglass must never teleport player out of a locked combat room!"
    );

    // 2. MilkFrog Laugh push & Boss Palm pull in Tower BossHall (outside Classic 1600x1000)
    //    MUST NOT clamp player back into Classic ARENA_W x ARENA_H!
    let (bx, by) = sim.tower.rooms[6].center_world();
    assert!(
        bx > Fixed::from_int(1600) || by > Fixed::from_int(1000),
        "BossHall must sit outside Classic 1600x1000 bounds, got ({},{})",
        bx.to_int(),
        by.to_int()
    );
    sim.enemies.clear();
    sim.tower.active_combat_room = None;
    sim.player.x = bx;
    sim.player.y = by;
    sim.hazards.push(Hazard {
        x: bx - Fixed::from_int(10),
        y: by - Fixed::from_int(10),
        radius: Fixed::from_int(100),
        delay: Fixed::ZERO,
        total: Fixed::ZERO,
        damage: Fixed::from_int(5),
        kind: HazardKind::Laugh,
        sky: None,
        palm: false,
        prop_ambush: false,
    });
    sim.hazards.push(Hazard {
        x: bx + Fixed::from_int(10),
        y: by + Fixed::from_int(10),
        radius: Fixed::from_int(100),
        delay: Fixed::ZERO,
        total: Fixed::ZERO,
        damage: Fixed::from_int(5),
        kind: HazardKind::Slam,
        sky: None,
        palm: true,
        prop_ambush: false,
    });
    sim.step(FIXED_DT, zero_input());
    assert!(
        (sim.player.x - bx).abs() < Fixed::from_int(260)
            && (sim.player.y - by).abs() < Fixed::from_int(260),
        "Tower BossHall hazard knockback must stay in BossHall, got ({},{}) vs ({},{})",
        sim.player.x.to_int(),
        sim.player.y.to_int(),
        bx.to_int(),
        by.to_int()
    );
    assert_tower_invariants(&sim, "BossHall hazard knockback");

    // 3. SudoRmRfTerminal near WallCracked breaches the Secret Wall!
    let mut cracked_pos = None;
    for r in 0..32 {
        for c in 0..48 {
            if sim.tower.tile(c, r) == TileKind::WallCracked {
                cracked_pos = Some((
                    Fixed::from_int(c as i32 * TOWER_TILE),
                    Fixed::from_int(r as i32 * TOWER_TILE),
                ));
                break;
            }
        }
    }
    let (cx, cy) = cracked_pos.expect("cracked wall exists");
    sim.player.x = cx - Fixed::from_int(100);
    sim.player.y = cy;
    sim.equip_active_artifact(ActiveArtifactId::SudoRmRfTerminal);
    assert!(sim.trigger_active_artifact());
    assert!(
        sim.tower.secret_breached,
        "sudo rm -rf must breach nearby cracked walls"
    );
    assert!(
        sim.tower.rooms[4].kind == RoomKind::Secret && !sim.tower.rooms[4].discovered,
        "a breach should reveal the opening but not explore the room"
    );
}

#[test]
fn game_model_tower_workbench_six_ring_and_unsafe_cast_flow() {
    let mut app = App::new(
        FramebufSurface::builder(1280, 720, FLUSH)
            .scale(Fixed::ONE)
            .build(),
    );
    let _clock = mock::install();
    mock::set_ms(0);
    let game = install(&mut app);
    mock::advance_ms(33);
    app.tick();

    game.set_mode(RunMode::Tower);
    game.confirm(); // Title -> CharSelect
    assert_eq!(game.screen(), Screen::CharSelect);
    game.confirm(); // CharSelect -> WeaponSelect
    game.confirm(); // WeaponSelect -> Arena (Tower 1F!)
    assert_eq!(game.screen(), Screen::Arena);
    assert!(game.hud().tower_active);
    assert_eq!(game.hud().tower_floor, 1);

    // Grant a second T1 weapon + middleware + meme item, stand beside Atrium Shopkeeper!
    game.update(|g| {
        pickup_offer(&mut g.sim, OfferKind::Weapon(WeaponId::ShortArrow, 1));
        g.sim.grant_middleware(MiddlewareId::HomingRouter, 2);
        pickup_offer(&mut g.sim, OfferKind::Item(ItemId::StackOverflow, 2));
        let sk = g
            .sim
            .world_props
            .props
            .iter()
            .copied()
            .find(|p| p.active && p.kind == PropKind::Shopkeeper)
            .expect("shopkeeper");
        g.sim.player.x = sk.x;
        g.sim.player.y = sk.y + Fixed::from_int(40);
    });
    mock::advance_ms(33);
    app.tick();
    assert_eq!(game.hud().context_prompt, ContextPrompt::ShopBench);

    // Press primary interact ([G]) -> opens Shop workbench and renders full 6-Ring UI!
    game.interact_primary();
    mock::advance_ms(33);
    app.tick();
    assert_eq!(game.hud().phase, Phase::Shop);

    // Select slot 0 (T1 weapon) -> Slot Inspector & Unsafe Cast button render -> execute Unsafe Cast!
    game.tap_ring_slot(0);
    mock::advance_ms(33);
    app.tick();
    assert_eq!(game.selected_ring_slot(), Some(0));

    game.unsafe_cast_selected();
    mock::advance_ms(33);
    app.tick();
    assert_eq!(game.selected_ring_slot(), None);
    assert_eq!(game.weapon_count(), 1);
    assert_eq!(game.hud().debt_pct, 20);

    // Exit Workbench cleanly back to Tower 1F Arena!
    game.next_wave();
    mock::advance_ms(33);
    app.tick();
    assert_eq!(game.hud().phase, Phase::Arena);
    assert_eq!(game.hud().tower_floor, 1);
}

#[test]
fn mortal_player_can_clear_tower_1f_combat_room_fairly() {
    // Zero godmode: fresh Allrounder + T1 Missile walks into 1F Pantry and fights
    // using real kiting + dash, verifying 1F Tower enemy damage & HP feel fair!
    let mut sim = Sim::new_with_mode(
        RunConfig {
            character: CharacterId::Allrounder,
            weapon: WeaponId::Missile,
            danger: 0,
            seed: 5,
        },
        RunMode::Tower,
    );
    let (px, py) = sim.tower.rooms[2].center_world();
    // Walk cleanly through the doorway into Pantry before starting the combat kiting loop.
    let (p_col, p_row) = {
        use p0nic::sim::tower::{TOWER_CELLS, TOWER_COLS, TOWER_ROWS};
        let (sc, sr) = TowerState::world_to_tile(sim.player.x, sim.player.y);
        let (gc, gr) = TowerState::world_to_tile(px, py);
        let start = sr * TOWER_COLS + sc;
        let goal = gr * TOWER_COLS + gc;
        let mut prev = [u16::MAX; TOWER_CELLS];
        let mut q = std::collections::VecDeque::new();
        prev[start] = start as u16;
        q.push_back(start);
        while let Some(cur) = q.pop_front() {
            if cur == goal {
                break;
            }
            let c = cur % TOWER_COLS;
            let r = cur / TOWER_COLS;
            for (nc, nr) in [
                (c.wrapping_sub(1), r),
                (c + 1, r),
                (c, r.wrapping_sub(1)),
                (c, r + 1),
            ] {
                if nc < TOWER_COLS && nr < TOWER_ROWS {
                    let ni = nr * TOWER_COLS + nc;
                    if prev[ni] == u16::MAX && sim.tower.tile(nc, nr).walkable() {
                        prev[ni] = cur as u16;
                        q.push_back(ni);
                    }
                }
            }
        }
        let mut path = Vec::new();
        let mut cur = goal;
        while cur != start && prev[cur] != u16::MAX {
            path.push((cur % TOWER_COLS, cur / TOWER_COLS));
            cur = usize::from(prev[cur]);
        }
        path.reverse();
        (path, 0usize)
    };
    let mut wp_idx = p_row;
    for step in 0..3600 {
        if sim.phase == Phase::LevelUp {
            while sim.phase == Phase::LevelUp {
                sim.choose_upgrade(0);
            }
            continue;
        }
        assert_eq!(
            sim.phase,
            Phase::Arena,
            "mortal player died unfairly on 1F Pantry at step {step} (hp={}, shield={})",
            sim.player.hp.to_int(),
            sim.player.shield.to_int()
        );
        let input = if sim.tower.active_combat_room.is_some() {
            let mv = p0nic::sim::bot_move(&sim);
            if step % 150 == 0 {
                let _ = sim.trigger_dash(mv);
            }
            mv
        } else if sim.tower.rooms[2].cleared {
            break;
        } else {
            while wp_idx < p_col.len() {
                let (c, r) = p_col[wp_idx];
                let wx = Fixed::from_int(c as i32 * TOWER_TILE + TOWER_TILE / 2);
                let wy = Fixed::from_int(r as i32 * TOWER_TILE + TOWER_TILE / 2);
                if (sim.player.x - wx).abs() <= Fixed::from_int(24)
                    && (sim.player.y - wy).abs() <= Fixed::from_int(24)
                {
                    wp_idx += 1;
                } else {
                    break;
                }
            }
            let (tx, ty) = p_col
                .get(wp_idx)
                .map(|&(c, r)| {
                    (
                        Fixed::from_int(c as i32 * TOWER_TILE + TOWER_TILE / 2),
                        Fixed::from_int(r as i32 * TOWER_TILE + TOWER_TILE / 2),
                    )
                })
                .unwrap_or((px, py));
            steer_toward(sim.player.x, sim.player.y, tx, ty)
        };
        sim.step(FIXED_DT, input);
        sim.drain_events().for_each(|_| {});
        assert_tower_invariants(&sim, "mortal 1F Pantry");
    }
    assert!(
        sim.tower.rooms[2].cleared,
        "mortal starter hero must be able to clear 1F Pantry"
    );
}
