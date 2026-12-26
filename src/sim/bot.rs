//! Automated player: survival-first kiting and combat-focused menu decisions.

use mirui::types::{Fixed, Fixed64};

use super::boss_ai::BossNodeKind;
use super::upgrades::UpgradeKind;
use super::{ARENA_H, ARENA_W, MoveInput, OfferKind, Phase, Sim, dist};
use crate::data::{ItemId, Stat};

/// Flee the local threat field, loot only when safe, and stay off the walls.
/// Output direction has length <= 1.
///
/// The steering forces are accumulated in Q48.16: the far-field terms are far
/// below one Q24.8 step, and rounding them away would freeze the bot.
pub fn bot_move(sim: &Sim) -> MoveInput {
    let (px, py) = (sim.player.x, sim.player.y);
    let (px64, py64) = (Fixed64::from_fixed(px), Fixed64::from_fixed(py));
    let reach = Fixed::from_int(350);
    let reach64 = Fixed64::from_fixed(reach);
    let mut ax = Fixed64::ZERO;
    let mut ay = Fixed64::ZERO;
    let mut nearest = Fixed::MAX;
    for e in &sim.enemies {
        if !e.targetable() {
            continue;
        }
        let dx = px - e.x;
        let dy = py - e.y;
        let d = dist(px, py, e.x, e.y).max(Fixed::ONE);
        if d < nearest {
            nearest = d;
        }
        if d < reach {
            let d64 = Fixed64::from_fixed(d);
            let w = (reach64 - d64) / reach64;
            let threat = Fixed64::from_fixed(
                e.radius
                    + if e.kind.def().boss {
                        Fixed::from_int(60)
                    } else {
                        Fixed::ZERO
                    },
            ) * 2;
            ax += Fixed64::from_fixed(dx) / d64 * w * threat;
            ay += Fixed64::from_fixed(dy) / d64 * w * threat;
            // Move across a visible lane instead of fleeing down its length.
            // Once the shot leaves the emitter, dodge_path handles it.
            if let Some(pattern) = e.clock_warning() {
                for [ux, uy] in pattern.directions() {
                    let along = dx * ux + dy * uy;
                    let side = dy * ux - dx * uy;
                    if along <= Fixed::ZERO
                        || side.abs() >= sim.player.radius + Fixed::from_int(8)
                        || e.attack_cd + along / pattern.speed() <= sim.player.invuln
                        || along > sim.clock_reach(e, [ux, uy], pattern)
                    {
                        continue;
                    }
                    let push = if side >= Fixed::ZERO { threat } else { -threat };
                    ax -= Fixed64::from_fixed(uy) * push;
                    ay += Fixed64::from_fixed(ux) * push;
                    break;
                }
            }
            // Chargers and rushing bosses commit to a visible straight line before moving.
            // Fleeing along it gets the bot pinned against a wall.
            let is_boss = e.kind.def().boss || e.boss_role != super::BossRole::Standard;
            if matches!(e.state, super::AiState::Windup | super::AiState::Dash)
                && (e.kind.def().behavior == crate::data::EnemyBehavior::Charger || is_boss)
                && dx * e.dash_x + dy * e.dash_y > Fixed::ZERO
            {
                let side = dy * e.dash_x - dx * e.dash_y;
                if side.abs() < e.radius + sim.player.radius + Fixed::from_int(16) {
                    let push = if side >= Fixed::ZERO { threat } else { -threat };
                    ax -= Fixed64::from_fixed(e.dash_y) * push;
                    ay += Fixed64::from_fixed(e.dash_x) * push;
                }
            }
            // Blinking bosses telegraph their exact landing rift in `(dash_x, dash_y)`.
            // Steer clear of the arrival pad before they materialize.
            if e.state == super::AiState::Blink && is_boss {
                let bdx = px - e.dash_x;
                let bdy = py - e.dash_y;
                let bd = dist(px, py, e.dash_x, e.dash_y).max(Fixed::ONE);
                let avoid = e.radius + sim.player.radius + Fixed::from_int(72);
                if bd < avoid {
                    let bd64 = Fixed64::from_fixed(bd);
                    let bw = (Fixed64::from_fixed(avoid) - bd64) / Fixed64::from_fixed(avoid);
                    let push = threat * 2;
                    ax += Fixed64::from_fixed(bdx) / bd64 * bw * push;
                    ay += Fixed64::from_fixed(bdy) / bd64 * bw * push;
                }
            }
        }
    }
    // Step cleanly out of telegraphing damaging hazards (Laugh, BossRing, Slam).
    for h in &sim.hazards {
        if h.damage <= Fixed::ZERO || !h.reaches(sim.mobility()) {
            continue;
        }
        let avoid = h.radius + Fixed::from_int(26);
        let (hx, hy) = h.closest(px, py);
        let (mut dx, mut dy) = (px - hx, py - hy);
        let d = dist(px, py, hx, hy).max(Fixed::ONE);
        if d < avoid && matches!(h.kind, super::HazardKind::Field(_)) {
            if !sim.tower.shot_path_clear(hx, hy, px, py) {
                continue;
            }
            // A new warning falls exactly on the player. Choose the normal
            // towards open ground, including when the bot was stationary.
            let (x, y, w, hgt) = sim.boss_arena_rect();
            if dx.is_zero() && dy.is_zero() {
                if matches!(
                    h.kind,
                    super::HazardKind::Field(super::FieldEvent::Column(..))
                ) {
                    dx = if px < x + w / 2 { d } else { -d };
                } else {
                    dy = if py < y + hgt / 2 { d } else { -d };
                }
            }
            let (fx, fy) = (hx + dx / d * avoid, hy + dy / d * avoid);
            if fx < x
                || fy < y
                || fx > x + w
                || fy > y + hgt
                || !sim.tower.fits(fx, fy, sim.player.radius, sim.mobility())
            {
                dx = -dx;
                dy = -dy;
            }
        }
        if d < avoid {
            let d64 = Fixed64::from_fixed(d);
            let a64 = Fixed64::from_fixed(avoid);
            let w = (a64 - d64) / a64;
            let push = Fixed64::from_int(44);
            ax += Fixed64::from_fixed(dx) / d64 * w * push;
            ay += Fixed64::from_fixed(dy) / d64 * w * push;
        }
    }
    // 2.0 Boss Arena counterplay: step into ApprovalZone / CoolZone / PayRaisePack
    // and sidestep active rotating BossLaser beams (TheDeadline / Golem / Monolith).
    let mut sought_safe_zone = false;
    if sim.boss_arena.laser.active {
        let mut best_zone: Option<(Fixed, Fixed, Fixed)> = None;
        for n in &sim.boss_arena.nodes {
            if n.active && n.kind == BossNodeKind::ApprovalZone {
                let d = dist(px, py, n.x, n.y);
                if best_zone.is_none_or(|(bd, _, _)| d < bd) {
                    best_zone = Some((d, n.x, n.y));
                }
            }
        }
        let approval = best_zone.is_some();
        // Head for the nearest reachable point in a pillar's shadow.
        // Project onto its centre line, so a bot already in cover stays
        // put instead of stepping back into a sweep hidden by the pillar.
        if best_zone.is_none() {
            let l = sim.boss_arena.laser;
            let (ox, oy, w, h) = sim.boss_arena_rect();
            let margin = sim.player.radius;
            for (x, y, r) in sim.laser_cover() {
                let d = dist(x, y, l.origin_x, l.origin_y);
                let near = r + margin + Fixed::from_int(8);
                if d <= Fixed::from_int(16) || d + near >= l.length {
                    continue;
                }
                let (ux, uy) = ((x - l.origin_x) / d, (y - l.origin_y) / d);
                let offset = ((px - x) * ux + (py - y) * uy).clamp(near, l.length - d);
                let (cx, cy) = (x + ux * offset, y + uy * offset);
                let walk = dist(px, py, cx, cy);
                if walk < reach
                    && cx >= ox + margin
                    && cx <= ox + w - margin
                    && cy >= oy + margin
                    && cy <= oy + h - margin
                    && best_zone.is_none_or(|(bd, _, _)| walk < bd)
                    && sim.tower.shot_path_clear(px, py, cx, cy)
                {
                    best_zone = Some((walk, cx, cy));
                }
            }
        }
        if let Some((zd, zx, zy)) = best_zone {
            sought_safe_zone = true;
            if zd > Fixed::from_int(20) {
                let d64 = Fixed64::from_fixed(zd.max(Fixed::ONE));
                // Once a green circle is in reach, commit to crossing its
                // edge. Otherwise repulsion from the caster can cancel the
                // pull just outside the safe zone for the entire sweep.
                if approval && zd < reach && nearest > Fixed::from_int(120) {
                    ax = Fixed64::ZERO;
                    ay = Fixed64::ZERO;
                }
                let pull = Fixed64::from_int(52);
                ax += (Fixed64::from_fixed(zx) - px64) / d64 * pull;
                ay += (Fixed64::from_fixed(zy) - py64) / d64 * pull;
            }
        } else {
            let l = sim.boss_arena.laser;
            let ux = Fixed::cos_rad(l.angle);
            let uy = Fixed::sin_rad(l.angle);
            let rx = px - l.origin_x;
            let ry = py - l.origin_y;
            let proj = rx * ux + ry * uy;
            if proj > Fixed::ZERO
                && proj <= sim.laser_occluded_length(l.origin_x, l.origin_y, l.angle, l.length)
            {
                let signed_perp = rx * (-uy) + ry * ux;
                let ad = signed_perp.abs();
                if ad < Fixed::from_int(120) {
                    let sign = if signed_perp >= Fixed::ZERO {
                        Fixed64::ONE
                    } else {
                        -Fixed64::ONE
                    };
                    let w =
                        (Fixed64::from_int(120) - Fixed64::from_fixed(ad)) / Fixed64::from_int(120);
                    let push = Fixed64::from_int(56) * w;
                    ax += Fixed64::from_fixed(-uy) * sign * push;
                    ay += Fixed64::from_fixed(ux) * sign * push;
                }
            }
        }
    }
    if !sought_safe_zone
        && sim.boss_arena.sql_grid.active
        && sim.boss_arena.sql_grid.warn_timer > Fixed::ZERO
    {
        let g = sim.boss_arena.sql_grid;
        let coord = if g.horizontal { py } else { px };
        let avoid = g.half_width + sim.player.radius + Fixed::from_int(28);
        for &lane in &g.lanes[..usize::from(g.lane_count).min(3)] {
            let diff = coord - lane;
            let ad = diff.abs();
            if ad < avoid {
                let sign = if diff >= Fixed::ZERO {
                    Fixed64::ONE
                } else {
                    -Fixed64::ONE
                };
                let w = (Fixed64::from_fixed(avoid) - Fixed64::from_fixed(ad))
                    / Fixed64::from_fixed(avoid);
                let push = Fixed64::from_int(62) * w;
                if g.horizontal {
                    ay += sign * push;
                } else {
                    ax += sign * push;
                }
            }
        }
    }
    if !sought_safe_zone {
        for r in &sim.boss_arena.void_rifts {
            if !r.active {
                continue;
            }
            let avoid = r.radius + sim.player.radius + Fixed::from_int(26);
            let d = dist(px, py, r.x, r.y).max(Fixed::ONE);
            if d < avoid {
                let d64 = Fixed64::from_fixed(d);
                let a64 = Fixed64::from_fixed(avoid);
                let w = (a64 - d64) / a64;
                let push = Fixed64::from_int(56) * w;
                ax += (px64 - Fixed64::from_fixed(r.x)) / d64 * push;
                ay += (py64 - Fixed64::from_fixed(r.y)) / d64 * push;
            }
        }
    }
    if !sought_safe_zone
        && sim.boss_arena.pie.active
        && sim.boss_arena.pie.active_wedge != 0
        && let Some(pie_boss) = sim.enemies.iter().find(|e| {
            e.alive
                && e.boss_role == super::BossRole::Standard
                && e.kind == crate::data::EnemyId::PieChartOverlord
        })
    {
        let target_sector = if sim.boss_arena.pie.active_wedge == 1 {
            2u8
        } else {
            1u8
        };
        if sim.pie_sector_at(pie_boss.x, pie_boss.y, px, py) == Some(target_sector) {
            let safe_mid = sim.boss_arena.pie_angle
                + super::deg_to_rad(sim.boss_arena.pie.safe_span_deg * Fixed::HALF);
            let sx = pie_boss.x + Fixed::cos_rad(safe_mid) * Fixed::from_int(180);
            let sy = pie_boss.y + Fixed::sin_rad(safe_mid) * Fixed::from_int(180);
            let sd = dist(px, py, sx, sy).max(Fixed::ONE);
            let d64 = Fixed64::from_fixed(sd);
            let pull = Fixed64::from_int(56);
            ax += (Fixed64::from_fixed(sx) - px64) / d64 * pull;
            ay += (Fixed64::from_fixed(sy) - py64) / d64 * pull;
            sought_safe_zone = true;
        }
    }
    if !sought_safe_zone && sim.boss_arena.heat_pct >= Fixed::from_int(50) {
        let mut best_cool: Option<(Fixed, Fixed, Fixed)> = None;
        for n in &sim.boss_arena.nodes {
            if n.active && n.kind == BossNodeKind::CoolZone {
                let d = dist(px, py, n.x, n.y);
                if best_cool.is_none_or(|(bd, _, _)| d < bd) {
                    best_cool = Some((d, n.x, n.y));
                }
            }
        }
        if let Some((cd, cx, cy)) = best_cool
            && cd > Fixed::from_int(22)
        {
            let d64 = Fixed64::from_fixed(cd.max(Fixed::ONE));
            let pull = Fixed64::from_int(42);
            ax += (Fixed64::from_fixed(cx) - px64) / d64 * pull;
            ay += (Fixed64::from_fixed(cy) - py64) / d64 * pull;
        }
    }
    for n in &sim.boss_arena.nodes {
        if n.active && n.kind == BossNodeKind::PayRaisePack {
            let d = dist(px, py, n.x, n.y).max(Fixed::ONE);
            let d64 = Fixed64::from_fixed(d);
            let pull = Fixed64::from_int(30);
            ax += (Fixed64::from_fixed(n.x) - px64) / d64 * pull;
            ay += (Fixed64::from_fixed(n.y) - py64) / d64 * pull;
            break;
        }
    }
    let mut best_d = Fixed::MAX;
    let mut bx = Fixed::ZERO;
    let mut by = Fixed::ZERO;
    let mut have = false;
    for p in &sim.pickups {
        let d = dist(px, py, p.x, p.y);
        if d < best_d {
            best_d = d;
            bx = p.x;
            by = p.y;
            have = true;
        }
    }
    // A coin or the weak drift toward centre should not pull a bot
    // out of cover. Immediate threats can still force a dodge.
    if !sought_safe_zone && have && best_d > Fixed::from_int(15) {
        let d64 = Fixed64::from_fixed(best_d.max(Fixed::ONE));
        ax += (Fixed64::from_fixed(bx) - px64) / d64 * Fixed64::from_int(12);
        ay += (Fixed64::from_fixed(by) - py64) / d64 * Fixed64::from_int(12);
    }
    let (min_x, max_x, min_y, max_y, margin) = if sim.tower.active && sim.tower.room_count > 0 {
        let ri = usize::from(
            sim.tower
                .active_combat_room
                .unwrap_or(sim.tower.current_room),
        )
        .min(usize::from(sim.tower.room_count - 1));
        let rm = sim.tower.rooms[ri];
        let tile = super::tower::TOWER_TILE;
        (
            Fixed::from_int((i32::from(rm.x0) + 1) * tile),
            Fixed::from_int((i32::from(rm.x0 + rm.w) - 1) * tile),
            Fixed::from_int((i32::from(rm.y0) + 1) * tile),
            Fixed::from_int((i32::from(rm.y0 + rm.h) - 1) * tile),
            Fixed::from_int(110),
        )
    } else {
        (
            Fixed::ZERO,
            ARENA_W,
            Fixed::ZERO,
            ARENA_H,
            Fixed::from_int(180),
        )
    };
    let m = Fixed64::from_fixed(margin);
    let push = Fixed64::from_int(110);
    if px < min_x + margin {
        ax += (Fixed64::from_fixed(min_x) + m - px64) / m * push;
    }
    if px > max_x - margin {
        ax -= (px64 - (Fixed64::from_fixed(max_x) - m)) / m * push;
    }
    if py < min_y + margin {
        ay += (Fixed64::from_fixed(min_y) + m - py64) / m * push;
    }
    if py > max_y - margin {
        ay -= (py64 - (Fixed64::from_fixed(max_y) - m)) / m * push;
    }
    if !sought_safe_zone && nearest > reach {
        let cx = (min_x + max_x) * Fixed::HALF;
        let cy = (min_y + max_y) * Fixed::HALF;
        ax += (Fixed64::from_fixed(cx) - px64) / Fixed64::from_int(500);
        ay += (Fixed64::from_fixed(cy) - py64) / Fixed64::from_int(500);
    }
    // Gently skirt the single nearest solid office prop with a tangential glide
    // so the bot slides smoothly around multi-desk islands without summing forces
    // from adjacent props into a local-minimum trap against chasing bosses.
    if !sought_safe_zone {
        let mut closest: Option<(Fixed, Fixed, Fixed, Fixed)> = None;
        for p in &sim.world_props.props {
            if !p.blocks_actor() {
                continue;
            }
            let avoid = p.radius + sim.player.radius + Fixed::from_int(26);
            let dx = px - p.x;
            let dy = py - p.y;
            if dx.abs() >= avoid || dy.abs() >= avoid {
                continue;
            }
            let d = dist(px, py, p.x, p.y).max(Fixed::ONE);
            if d < avoid && closest.is_none_or(|(bd, _, _, _)| d < bd) {
                closest = Some((d, avoid, dx, dy));
            }
        }
        if let Some((d, avoid, dx, dy)) = closest {
            let d64 = Fixed64::from_fixed(d);
            let a64 = Fixed64::from_fixed(avoid);
            let w = (a64 - d64) / a64;
            let nx = Fixed64::from_fixed(dx) / d64;
            let ny = Fixed64::from_fixed(dy) / d64;
            let push = Fixed64::from_int(12) * w;
            ax += nx * push;
            ay += ny * push;
            // Slide along whichever tangent aligns with the current escape heading
            // (`(ax, ay)` already blends enemy threats, hazards, and wall margins).
            let (tx, ty) = (-ny, nx);
            let dot = ax * tx + ay * ty;
            let sign = if dot >= Fixed64::ZERO {
                Fixed64::ONE
            } else {
                -Fixed64::ONE
            };
            ax += tx * sign * push;
            ay += ty * sign * push;
        }
    }
    let len = (ax.mul_wide(ax) + ay.mul_wide(ay)).sqrt();
    let len = len.max(Fixed64::from_fixed(Fixed::from_ratio(1, 256)));
    let wanted = MoveInput {
        x: (ax / len).to_fixed(),
        y: (ay / len).to_fixed(),
    };
    dodge_path(sim, wanted)
}

// Keep the desired route unless it crosses a visible projectile. Try a
// small turn in either direction before a full sidestep. Predict only the
// next quarter second using current headings, including the bot's own.
fn dodge_path(sim: &Sim, wanted: MoveInput) -> MoveInput {
    let hero = &sim.player;
    let speed = (super::BASE_SPEED * (Fixed::ONE + Fixed::from_int(sim.stat(Stat::Speed)) / 100))
        .max(Fixed::from_int(20));
    // In classic a swarm can overwhelm wall repulsion and push both
    // components of the desired direction straight into a corner.
    let gap = hero.radius + speed / 4;
    let edge = !sim.tower.active
        && (hero.x < gap || hero.x > ARENA_W - gap || hero.y < gap || hero.y > ARENA_H - gap);
    let prop_reach = gap + Fixed::from_int(36);
    let near_blocking_prop = sim.world_props.props.iter().any(|v| {
        v.blocks_actor()
            && (v.x - hero.x).abs() < prop_reach + v.radius
            && (v.y - hero.y).abs() < prop_reach + v.radius
    }) || sim.boss_arena.nodes.iter().any(|n| {
        n.active
            && matches!(
                n.kind,
                BossNodeKind::StonePillar | BossNodeKind::SupportPillar
            )
            && (n.x - hero.x).abs() < prop_reach + n.radius
            && (n.y - hero.y).abs() < prop_reach + n.radius
    });
    let tight = sim.tower.active_combat_room.is_some()
        || edge
        || (!sim.tower.active && (sim.tower.has_floor() || near_blocking_prop));
    let check_shots = hero.invuln <= Fixed::ZERO && !sim.projectiles.is_empty();
    if !tight && !check_shots {
        return wanted;
    }
    let clear = |m: MoveInput| {
        let (vx, vy) = (m.x * speed, m.y * speed);
        if tight && !walkable_turn(sim, vx, vy) {
            return false;
        }
        if !check_shots {
            return true;
        }
        for shot in &sim.projectiles {
            if shot.from_player || shot.delay > Fixed::ZERO || shot.life <= Fixed::ZERO {
                continue;
            }
            let (x, y) = (hero.x - shot.x, hero.y - shot.y);
            if x.abs() > Fixed::from_int(260) || y.abs() > Fixed::from_int(260) {
                continue;
            }
            let (rx, ry) = (shot.vx - vx, shot.vy - vy);
            let span = dist(Fixed::ZERO, Fixed::ZERO, rx, ry);
            if span < Fixed::ONE {
                continue;
            }
            let (ux, uy) = (rx / span, ry / span);
            let along = x * ux + y * uy;
            if along > Fixed::ZERO
                && along < span * shot.life.min(Fixed::from_ratio(1, 4))
                && (ux * y - uy * x).abs() < hero.radius + shot.radius + Fixed::from_int(3)
            {
                return false;
            }
        }
        true
    };
    let crowded = tight
        && sim.enemies.iter().any(|e| {
            e.targetable()
                && (e.x - hero.x).abs() < Fixed::from_int(132)
                && (e.y - hero.y).abs() < Fixed::from_int(132)
        });
    if !crowded && clear(wanted) {
        return wanted;
    }
    let idle = wanted.x.is_zero() && wanted.y.is_zero();
    let (x, y) = if idle {
        (Fixed::ONE, Fixed::ZERO)
    } else {
        (wanted.x, wanted.y)
    };
    let k = Fixed::from_ratio(181, 256);
    // If a pack pins us against an obstacle, the first legal step may go
    // straight back into the pack on the following tick. Compare both
    // exits by predicted body clearance while favouring the original course.
    let mut best = None;
    for (i, (dx, dy)) in [
        (x, y),
        ((x - y) * k, (x + y) * k),
        ((x + y) * k, (y - x) * k),
        (-y, x),
        (y, -x),
        ((-x - y) * k, (x - y) * k),
        ((y - x) * k, (-x - y) * k),
        (-x, -y),
    ]
    .into_iter()
    .enumerate()
    {
        // An idle bot has no preferred heading. Its synthetic x axis is
        // only a basis for turns, never a reason to run ahead of a shot.
        if i == 0 && idle && !crowded {
            continue;
        }
        if !tight && i >= 5 {
            break;
        }
        let turn = MoveInput { x: dx, y: dy };
        if !clear(turn) {
            continue;
        }
        if !crowded {
            return turn;
        }
        let (tx, ty) = (hero.x + dx * speed / 4, hero.y + dy * speed / 4);
        let mut gap = Fixed::from_int(88);
        for e in &sim.enemies {
            if !e.targetable()
                || (e.x - tx).abs() > Fixed::from_int(210)
                || (e.y - ty).abs() > Fixed::from_int(210)
            {
                continue;
            }
            let d = dist(tx, ty, e.x + e.vx / 4, e.y + e.vy / 4) - e.radius - hero.radius;
            gap = gap.min(d);
        }
        for h in &sim.hazards {
            if h.damage <= Fixed::ZERO
                || h.delay > Fixed::from_ratio(45, 100)
                || !h.reaches(sim.mobility())
            {
                continue;
            }
            let (hx, hy) = h.closest(tx, ty);
            let d = dist(tx, ty, hx, hy) - h.radius - hero.radius;
            gap = gap.min(d);
        }
        // A short commitment to the previous stride prevents the two
        // equally safe exits from trading places on every simulation tick.
        let momentum = (dx * hero.vx + dy * hero.vy).clamp(-speed, speed) / speed;
        let score = gap + (dx * x + dy * y) * 16 + momentum * 32;
        if best.is_none_or(|(old, _)| score > old) {
            best = Some((score, turn));
        }
    }
    best.map_or(wanted, |(_, v)| v)
}

// A sidestep into a desk or a closed door turns into standing still.
// Check the landing and midpoint, but allow a player already pressed
// against an obstacle to move away from it.
fn walkable_turn(sim: &Sim, vx: Fixed, vy: Fixed) -> bool {
    let p = &sim.player;
    if !sim.tower.active {
        let (x, y) = (p.x + vx / 4, p.y + vy / 4);
        if x < p.radius || x > ARENA_W - p.radius || y < p.radius || y > ARENA_H - p.radius {
            return false;
        }
    }
    for step in [8, 4] {
        let (x, y) = (p.x + vx / step, p.y + vy / step);
        if sim.tower.has_floor() && !sim.tower.fits(x, y, p.radius, sim.mobility()) {
            return false;
        }
        let blocked = |cx: Fixed, cy: Fixed, r: Fixed| {
            let edge = p.radius + r;
            if (x - cx).abs() > edge || (y - cy).abs() > edge {
                return false;
            }
            let d = dist(x, y, cx, cy);
            d < edge && d < dist(p.x, p.y, cx, cy)
        };
        if sim
            .world_props
            .props
            .iter()
            .any(|v| v.blocks_actor() && blocked(v.x, v.y, v.radius))
            || sim.boss_arena.nodes.iter().any(|n| {
                n.active
                    && matches!(
                        n.kind,
                        BossNodeKind::StonePillar | BossNodeKind::SupportPillar
                    )
                    && blocked(n.x, n.y, n.radius)
            })
        {
            return false;
        }
    }
    true
}

fn upgrade_score(kind: UpgradeKind, tier: u8) -> i32 {
    match kind {
        UpgradeKind::Weapon(_, _) => 100 + tier as i32 * 10,
        UpgradeKind::Middleware(_, _) => 95 + tier as i32 * 10,
        UpgradeKind::Stat(s) => match s {
            Stat::Damage | Stat::MeleeDamage | Stat::RangedDamage => 80,
            Stat::AttackSpeed | Stat::CritChance => 70,
            Stat::MaxHp | Stat::Armor | Stat::Dodge | Stat::Speed => 60,
            Stat::HpRegen | Stat::LifeSteal => 50,
            Stat::Explosion => 40,
            _ => 10,
        },
    }
}

fn combat_item(id: ItemId) -> bool {
    let d = id.def();
    use crate::data::EffectSpec as E;
    // Skip meme trade-offs that carry a penalty; the bot only wants upside.
    if d.effects
        .iter()
        .any(|s| matches!(s, E::StatAdd(_, m) if m.iter().any(|&v| v < 0)))
    {
        return false;
    }
    d.effects.iter().any(|s| match s {
        E::StatAdd(st, _) => !matches!(st, Stat::Luck | Stat::Harvest | Stat::Range),
        E::None => false,
        _ => true,
    })
}

/// Spend pending level-ups on the best combat choice, buy weapons then combat
/// items, then advance the wave.
pub fn bot_menu(sim: &mut Sim) {
    match sim.phase {
        Phase::LevelUp => {
            let mut pick = 0;
            let mut best = i32::MIN;
            for (i, c) in sim.choices.iter().enumerate() {
                let s = upgrade_score(c.kind, c.tier);
                if s > best {
                    best = s;
                    pick = i;
                }
            }
            sim.choose_upgrade(pick);
        }
        Phase::Shop => {
            for i in 0..sim.offers.len() {
                if !sim.offers[i].sold
                    && sim.offers[i].price <= sim.player.materials
                    && matches!(sim.offers[i].kind, OfferKind::Weapon(_, _))
                {
                    sim.buy(i);
                }
            }
            // Early-wave survival: if broke with only 1 weapon and still in safe
            // green Tech Debt (< 18%), Force Ship a Tier 1-2 weapon so the bot
            // never enters wave 2-3 under-armed.
            if sim.weapons.len() < 2 && sim.debt.pct < 18 {
                for i in 0..sim.offers.len() {
                    if !sim.offers[i].sold
                        && matches!(sim.offers[i].kind, OfferKind::Weapon(_, t) if t <= 2)
                    {
                        sim.buy_with_debt(i);
                        break;
                    }
                }
            }
            for i in 0..sim.offers.len() {
                if !sim.offers[i].sold
                    && sim.offers[i].price <= sim.player.materials
                    && let OfferKind::Item(id, _) = sim.offers[i].kind
                    && combat_item(id)
                {
                    sim.buy(i);
                }
            }
            sim.next_wave();
        }
        _ => {}
    }
}
