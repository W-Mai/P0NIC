//! Weapon instances and auto-attack logic (melee sweeps/thrusts, ranged fire).

use mirui::types::Fixed;

use super::active::AimMode;
use super::projectiles::{ProjStyle, Projectile};
use super::stats::{BASE_CRIT, armor_multiplier};
use super::synergy::{AstFlags, SignalKind};
use super::{
    AimInput, MAX_PROJECTILES, MAX_WEAPONS, MoveInput, PropKind, Sim, SimEvent, TileKind,
    angle_diff, deg_to_rad, dist,
};
use crate::data::{ItemEffect, Stat, TransformTag, WeaponId, WeaponKind};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponInspectStats {
    pub dmg_per_hit: i32,
    pub pellets: u8,
    pub shots_per_sec_tenths: u16,
    pub est_dps: i32,
    pub is_melee: bool,
    pub range: i32,
}

impl Sim {
    /// Integer-only effective weapon readout for Shop inspect UI (zero floats).
    pub fn effective_weapon_stats(&self, id: WeaponId, tier: u8) -> WeaponInspectStats {
        let def = id.def();
        let tidx = (tier.saturating_sub(1) as usize).min(3);
        let is_melee = def.kind == WeaponKind::Melee;
        let berserk =
            is_melee && self.tainted_kind() == Some(super::tainted::TaintedKind::BerserkMonk);

        let mut base = def.damage[tidx];
        if berserk {
            base = base * Fixed::from_ratio(9, 5);
        }
        let dmg_pct = Fixed::from_int(self.stat(Stat::Damage)) / 100;
        let kind_stat = if is_melee {
            Stat::MeleeDamage
        } else {
            Stat::RangedDamage
        };
        let kind_pct = Fixed::from_int(self.stat(kind_stat)) / 100;
        let mut dmg = base * (Fixed::ONE + dmg_pct) * (Fixed::ONE + kind_pct);
        dmg = dmg * self.meme_damage_mult();
        if self.has_transformation(TransformTag::CapitalDebt) && self.player.materials >= 50 {
            let stacks = (self.player.materials / 50).min(5);
            dmg = dmg * (Fixed::ONE + Fixed::from_int(stacks * 8) / 100);
        }
        if self.daily_mutator() == Some(super::DailyMutator::HighLeverage) && self.debt.pct >= 5 {
            let bonus = i32::from(self.debt.pct / 5).min(20);
            dmg = dmg * (Fixed::ONE + Fixed::from_int(bonus) / 100);
        }
        if self.tower.active && self.work_order.canary_mode == 1 {
            dmg = dmg * Fixed::from_ratio(6, 5);
        }
        if self.endless_lap_mutator() == Some(super::EndlessMutator::MidnightDeploy)
            && self.debt.pct >= 10
        {
            let bonus = (i32::from(self.debt.pct / 10) * 3).min(30);
            dmg = dmg * (Fixed::ONE + Fixed::from_int(bonus) / 100);
        }
        let dmg = dmg.max(Fixed::ZERO);
        let dmg_per_hit = dmg.round().to_int().max(i32::from(base > Fixed::ZERO));

        let mut pellets = if is_melee { 1 } else { def.pellets.max(1) };
        if !is_melee && self.has_effect(ItemEffect::ExtraProjectile) {
            pellets = pellets.saturating_add(1);
        }

        let as_mult = (Fixed::ONE + Fixed::from_int(self.stat(Stat::AttackSpeed)) / 100)
            .max(Fixed::from_ratio(1, 5))
            * self.meme_as_mult();
        let cd = (def.cooldown[tidx] / as_mult).max(Fixed::from_ratio(1, 20));
        let cd_bits = i64::from(cd.to_bits().max(1));
        let shots_per_sec_tenths =
            ((2560i64 + cd_bits / 2) / cd_bits).clamp(1, i64::from(u16::MAX)) as u16;

        let crit_pct = i64::from(self.crit_percent());
        let glass_crit = if self.kpi_protocol.has(super::KpiProtocol::GLASS_KPI) {
            Fixed::from_ratio(35, 100)
        } else {
            Fixed::ZERO
        };
        let eff_crit_mult = def.crit_mult + self.debt_crit_bonus(false) + glass_crit;
        let extra_crit_q8 = i64::from((eff_crit_mult - Fixed::ONE).max(Fixed::ZERO).to_bits());
        let avg_mult_q8 = 256 + (crit_pct * extra_crit_q8) / 100;
        let hit_q8 = i64::from(dmg.to_bits().max(0));
        let avg_hit_q8 = (hit_q8 * avg_mult_q8 + 128) / 256;
        let mut est_dps = ((avg_hit_q8 * i64::from(pellets) + cd_bits / 2) / cd_bits)
            .clamp(0, i64::from(i32::MAX)) as i32;
        if id == WeaponId::Regex {
            est_dps = (est_dps * 4 + 2) / 5;
        }

        let mut range = def.range + Fixed::from_int(self.stat(Stat::Range));
        if berserk {
            range = range * Fixed::from_ratio(8, 5);
        }
        let range = range.round().to_int().max(0);

        WeaponInspectStats {
            dmg_per_hit,
            pellets,
            shots_per_sec_tenths,
            est_dps,
            is_melee,
            range,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponInst {
    pub def: WeaponId,
    pub tier: u8,
    /// Clockwise slot `0..MAX_WEAPONS` on the 6-Slot Execution Ring.
    pub ring_slot: u8,
    pub cooldown: Fixed,
    pub cooldown_total: Fixed,
    pub aim: Fixed,
    pub swing: Fixed,
    pub swing_dir: Fixed,
    pub idle_angle: Fixed,
}

/// Visual style for a weapon's projectile.
pub fn proj_style(id: WeaponId) -> ProjStyle {
    match id {
        WeaponId::ShortArrow | WeaponId::LongArrow | WeaponId::MultiArrow | WeaponId::IceArrow => {
            ProjStyle::Arrow
        }
        WeaponId::ShockArrow => ProjStyle::Bolt,
        WeaponId::FireArrow | WeaponId::Fireball => ProjStyle::Fireball,
        WeaponId::Missile => ProjStyle::Bullet,
        WeaponId::IceShard => ProjStyle::IceShard,
        WeaponId::SparkOrb => ProjStyle::Spark,
        WeaponId::LightOrb | WeaponId::LevitationStone => ProjStyle::Orb,
        WeaponId::BurstShell => ProjStyle::Grenade,
        WeaponId::KeyboardWarrior => ProjStyle::Keycap,
        WeaponId::CopyPaste => ProjStyle::Copy,
        WeaponId::Bsod => ProjStyle::Bsod,
        WeaponId::TuiTuiTui => ProjStyle::TuiRing,
        WeaponId::PoDing => ProjStyle::PoDing,
        WeaponId::Regex => ProjStyle::Regex,
        WeaponId::MergeConflict => ProjStyle::Merge,
        WeaponId::CtrlF => ProjStyle::CtrlF,
        _ => ProjStyle::Bullet,
    }
}

impl Sim {
    /// True when `(tx, ty)` sits inside the 3D over-the-shoulder frontal focus cone
    /// (`cam_yaw_rad ± half_deg`). Always false in 2D top-down mode.
    pub fn in_3d_focus_cone(&self, tx: Fixed, ty: Fixed, half_deg: i32) -> bool {
        if !self.in_third_person {
            return false;
        }
        let aim = Fixed::atan2(ty - self.player.y, tx - self.player.x);
        angle_diff(aim, self.cam_yaw_rad).abs() <= deg_to_rad(Fixed::from_int(half_deg))
    }

    /// Intent belongs to the shot, including pellets delayed by a pattern.
    /// Changing modes after firing should never arm an old auto shot.
    pub(super) fn fired_flags(&self, mut base: AstFlags) -> AstFlags {
        if self.tower.active && self.aiming_at_gate() {
            base.insert(AstFlags::DIRECTED);
        }
        if self.boss_arena.pie.active && self.boss_arena.pie.gold_buff_active {
            base.insert(AstFlags::GILDED_SHOT);
        }
        base
    }

    pub(crate) fn update_weapons(&mut self, dt: Fixed, input: AimInput) {
        let (px, py) = (self.player.x, self.player.y);
        let mut as_mult = (Fixed::ONE + Fixed::from_int(self.stat(Stat::AttackSpeed)) / 100)
            .max(Fixed::from_ratio(1, 5))
            * self.meme_as_mult();
        if self.world_props.player_iced_americano || self.boss_arena.player_in_cool_zone {
            as_mult = as_mult * Fixed::from_ratio(6, 5);
        } else if self.world_props.player_coffee_haste {
            as_mult = as_mult * Fixed::from_ratio(112, 100);
        }
        let range_bonus = Fixed::from_int(self.stat(Stat::Range));
        for slot in 0..self.weapons.len() {
            let rslot = usize::from(self.weapons[slot].ring_slot).min(MAX_WEAPONS - 1);
            let spec = self.compiled_ring[rslot];
            let slot_as = as_mult
                * if self.ring_hot_cache[rslot] > Fixed::ZERO {
                    Fixed::from_ratio(13, 10)
                } else {
                    Fixed::ONE
                };
            self.weapons[slot].cooldown -= dt;
            self.weapons[slot].swing = (self.weapons[slot].swing - dt).max(Fixed::ZERO);
            if self.weapons[slot].cooldown > Fixed::ZERO {
                continue;
            }
            if self.boss_arena.locked_ring_slot == Some(rslot as u8) {
                continue;
            }
            if !self.meme_can_attack() {
                self.weapons[slot].cooldown = Fixed::ZERO;
                continue;
            }
            let id = self.weapons[slot].def;
            let tier = self.weapons[slot].tier;
            let def = id.def();
            // 3D On-Site Dimensional Shift frontal sniper cone (±35 deg): +30% range!
            let base_range = def.range + range_bonus;
            let scan_range = if self.in_third_person {
                base_range * Fixed::from_ratio(13, 10)
            } else {
                base_range
            };
            let (aim, tx, ty) = if self.active.aim_mode == AimMode::Manual {
                let (mx, my) = (self.active.manual_aim_x, self.active.manual_aim_y);
                // Movement and fast-forward substeps can displace the player
                // after the crosshair was projected. Keep key/stick shots on axis.
                let angle = match input {
                    AimInput::Direction(v) | AimInput::Steer(v) => Fixed::atan2(v.y, v.x),
                    _ => Fixed::atan2(my - py, mx - px),
                };
                (angle, mx, my)
            } else if let Some((x, y)) = self.auto_target(id, base_range, scan_range, input) {
                (Fixed::atan2(y - py, x - px), x, y)
            } else {
                self.weapons[slot].cooldown = Fixed::ZERO;
                continue;
            };
            let range = if self.in_3d_focus_cone(tx, ty, 35) {
                scan_range
            } else {
                base_range
            };
            self.weapons[slot].aim = aim;
            let root_mult = if self.active.root_mode_timer > Fixed::ZERO {
                Fixed::HALF
            } else {
                Fixed::ONE
            };
            let cd =
                (def.cooldown[(tier.saturating_sub(1) as usize).min(3)] * spec.cd_mult * root_mult
                    / slot_as)
                    .max(Fixed::from_ratio(1, 20));
            self.weapons[slot].cooldown = cd;
            self.weapons[slot].cooldown_total = cd;
            if self.meme_fire_special(id, tier, rslot as u8, px, py, tx, ty) {
                continue;
            }
            if def.pattern != 0 {
                self.fire_pattern_in_slot(def.pattern, id, tier, rslot, aim, px, py);
                continue;
            }
            if def.kind == WeaponKind::Melee {
                self.weapons[slot].swing = Fixed::from_ratio(1, 4);
                self.weapons[slot].swing_dir = -self.weapons[slot].swing_dir;
                self.emit(SimEvent::MeleeSwing {
                    slot: rslot as u8,
                    weapon: id,
                    x: px,
                    y: py,
                    aim,
                    arc: deg_to_rad(def.arc_deg),
                    thrust: def.thrust,
                });
                self.melee_hit(id, tier, rslot, aim, range, px, py);
            } else {
                self.emit(SimEvent::ShotFired {
                    slot: rslot as u8,
                    weapon: id,
                    x: px,
                    y: py,
                    aim,
                });
                self.fire_projectiles(id, tier, rslot, aim, px, py);
                if spec.flags.contains(AstFlags::QUANTUM_SYNC) {
                    let side_x = px - Fixed::sin_rad(aim) * Fixed::from_int(16);
                    let side_y = py + Fixed::cos_rad(aim) * Fixed::from_int(16);
                    self.fire_projectiles(id, tier, rslot, aim, side_x, side_y);
                    self.emit_ring_signal(rslot, SignalKind::Crit);
                }
            }
        }
    }

    fn auto_target(
        &self,
        id: WeaponId,
        base: Fixed,
        extended: Fixed,
        input: AimInput,
    ) -> Option<(Fixed, Fixed)> {
        let (px, py) = (self.player.x, self.player.y);
        if let AimInput::Steer(dir) = input {
            // Touch twin-stick manual steering: snap crisply onto enemies or props
            // inside a tight ±26° lane around the thumb vector, and free-fire directly
            // along that vector when leading a target or blasting an empty lane.
            if let Some(i) = self.steer_enemy_target(dir, base, extended, id == WeaponId::CtrlF) {
                return Some((self.enemies[i].x, self.enemies[i].y));
            }
            if let Some(point) = self.directional_prop_target(dir, base, extended) {
                return Some(point);
            }
            let len = (dir.x * dir.x + dir.y * dir.y).sqrt();
            if len > Fixed::ZERO {
                let reach = base.max(Fixed::from_int(120));
                return Some((px + dir.x / len * reach, py + dir.y / len * reach));
            }
        }
        // A held direction temporarily overrides an old mark. Releasing
        // the key restores normal focus without mutating the saved mark.
        let (preferred, fallback) = match input {
            AimInput::Direction(dir) => {
                self.directional_targets(dir, base, extended, id == WeaponId::CtrlF)
            }
            _ => (None, None),
        };
        if let Some(i) = preferred {
            return Some((self.enemies[i].x, self.enemies[i].y));
        }
        if let AimInput::Direction(dir) = input
            && let Some(point) = self.directional_prop_target(dir, base, extended)
        {
            return Some(point);
        }
        if let Some(point) = self.focus_in_range(base, extended) {
            return Some(point);
        }
        if id != WeaponId::CtrlF
            && let Some(point) = self.chain_target(base, extended)
        {
            return Some(point);
        }
        let target = if matches!(input, AimInput::Direction(_)) {
            fallback
        } else {
            let normal = |reach| {
                if id == WeaponId::CtrlF {
                    self.max_hp_enemy(px, py, reach)
                } else {
                    self.nearest_enemy(px, py, reach)
                }
            };
            if input == AimInput::Touch
                && self.in_third_person
                && id.def().kind == WeaponKind::Ranged
                && id != WeaponId::CtrlF
            {
                self.center_target(base, extended)
            } else {
                normal(extended).and_then(|i| {
                    let e = &self.enemies[i];
                    if dist(px, py, e.x, e.y) > base + e.radius
                        && !self.in_3d_focus_cone(e.x, e.y, 35)
                    {
                        normal(base)
                    } else {
                        Some(i)
                    }
                })
            }
        };
        target
            .map(|i| (self.enemies[i].x, self.enemies[i].y))
            .or_else(|| self.nearest_tower_auto_target(base.min(Fixed::from_int(180))))
    }

    /// Tight ±26.5° magnetic aim-assist lane for touch twin-stick bullet steering.
    fn steer_enemy_target(
        &self,
        dir: MoveInput,
        base: Fixed,
        extended: Fixed,
        highest_hp: bool,
    ) -> Option<usize> {
        let (px, py) = (self.player.x, self.player.y);
        let mut best = None;
        let mut best_score = (Fixed::MAX, Fixed::MAX);
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.targetable() {
                continue;
            }
            let (dx, dy) = (e.x - px, e.y - py);
            let forward = dx * dir.x + dy * dir.y;
            let side = (dx * dir.y - dy * dir.x).abs();
            // `side <= forward / 2` => ±26.5° tight cone so off-axis mobs never hijack manual aim.
            if forward <= Fixed::ZERO || side * 2 > forward {
                continue;
            }
            let d = dist(px, py, e.x, e.y);
            if d > extended + e.radius
                || (d > base + e.radius && !self.in_3d_focus_cone(e.x, e.y, 35))
            {
                continue;
            }
            let score = (if highest_hp { -e.hp } else { Fixed::ZERO }, d + side * 2);
            if score < best_score && self.tower.shot_path_clear(px, py, e.x, e.y) {
                best_score = score;
                best = Some(i);
            }
        }
        best
    }

    /// One scan per ready weapon. Split at ±45° around the chosen world
    /// direction, retaining a clear fallback when that quadrant is empty.
    pub(super) fn directional_targets(
        &self,
        dir: MoveInput,
        base: Fixed,
        extended: Fixed,
        highest_hp: bool,
    ) -> (Option<usize>, Option<usize>) {
        let (px, py) = (self.player.x, self.player.y);
        let mut best = [None; 2];
        let mut scores = [(Fixed::MAX, Fixed::MAX); 2];
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.targetable() {
                continue;
            }
            let (dx, dy) = (e.x - px, e.y - py);
            let forward = dx * dir.x + dy * dir.y;
            let side = (dx * dir.y - dy * dir.x).abs();
            let in_lane = forward > Fixed::ZERO && side <= forward;
            let bucket = usize::from(in_lane);
            let d = dist(px, py, e.x, e.y);
            if d > extended + e.radius
                || (d > base + e.radius && !self.in_3d_focus_cone(e.x, e.y, 35))
            {
                continue;
            }
            let cost = if in_lane { d + side } else { d };
            let score = (if highest_hp { -e.hp } else { Fixed::ZERO }, cost);
            if score < scores[bucket] && self.tower.shot_path_clear(px, py, e.x, e.y) {
                scores[bucket] = score;
                best[bucket] = Some(i);
            }
        }
        (best[1], best[0])
    }

    /// When holding an aim direction in Auto mode and no enemy is inside that
    /// ±45° cone, deliberately target shootable boss nodes, destructible 3D
    /// props (including office furnishings as cover you choose to clear), or
    /// cracked/glass walls in that cone. Pure auto-aim never calls this.
    fn directional_prop_target(
        &self,
        dir: MoveInput,
        base: Fixed,
        extended: Fixed,
    ) -> Option<(Fixed, Fixed)> {
        let (px, py) = (self.player.x, self.player.y);
        let in_cone = |tx: Fixed, ty: Fixed, radius: Fixed| -> Option<Fixed> {
            let (dx, dy) = (tx - px, ty - py);
            let forward = dx * dir.x + dy * dir.y;
            let side = (dx * dir.y - dy * dir.x).abs();
            if forward <= Fixed::ZERO || side > forward {
                return None;
            }
            let d = dist(px, py, tx, ty);
            if d > extended + radius || (d > base + radius && !self.in_3d_focus_cone(tx, ty, 35)) {
                return None;
            }
            Some(d + side)
        };

        let mut best: Option<(u8, Fixed, Fixed, Fixed)> = None;
        for n in &self.boss_arena.nodes {
            if !n.shootable() || !self.tower.live_at(n.x, n.y) {
                continue;
            }
            if let Some(cost) = in_cone(n.x, n.y, n.radius)
                && self.tower.shot_path_clear(px, py, n.x, n.y)
                && best.is_none_or(|(p, c, _, _)| (0u8, cost) < (p, c))
            {
                best = Some((0, cost, n.x, n.y));
            }
        }
        for p in &self.world_props.props {
            if !p.destructible()
                || p.kind == PropKind::Shopkeeper
                || self.is_switch(p)
                || !self.tower.live_at(p.x, p.y)
            {
                continue;
            }
            if let Some(cost) = in_cone(p.x, p.y, p.radius)
                && self.tower.shot_path_clear(px, py, p.x, p.y)
                && best.is_none_or(|(pr, c, _, _)| (1u8, cost) < (pr, c))
            {
                best = Some((1, cost, p.x, p.y));
            }
        }
        if let Some((_, _, x, y)) = best {
            return Some((x, y));
        }
        if self.tower.active {
            let reach = extended.min(Fixed::from_int(320));
            let tx = px + dir.x * reach;
            let ty = py + dir.y * reach;
            if let Some(hit) = self.tower.first_cover(px, py, tx, ty) {
                let tk = self.tower.tile(hit.col, hit.row);
                if matches!(tk, TileKind::WallCracked | TileKind::ArmoredGlass) {
                    let cx = super::terrain::tile_center(hit.col);
                    let cy = super::terrain::tile_center(hit.row);
                    if self.tower.live_at(cx, cy) && in_cone(cx, cy, Fixed::from_int(40)).is_some()
                    {
                        return Some((cx, cy));
                    }
                }
            }
        }
        None
    }

    /// Touch has no second stick. Let a deliberate turn pick a visible lane,
    /// without ignoring an enemy already within a step of touching the hero.
    /// Only score on an attack, using the same angles as reach and stagger.
    fn center_target(&self, base: Fixed, extended: Fixed) -> Option<usize> {
        use super::BossRole;
        let (px, py) = (self.player.x, self.player.y);
        let mut best = None;
        let mut rank = (u8::MAX, Fixed::MAX, Fixed::MAX);
        let focus = deg_to_rad(Fixed::from_int(18));
        let reach = deg_to_rad(Fixed::from_int(35));
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.targetable() {
                continue;
            }
            let d = dist(px, py, e.x, e.y);
            if d > extended + e.radius {
                continue;
            }
            let angle = angle_diff(Fixed::atan2(e.y - py, e.x - px), self.cam_yaw_rad).abs();
            if d > base + e.radius && angle > reach {
                continue;
            }
            let score = if d <= self.player.radius + e.radius + Fixed::from_int(12) {
                (0, Fixed::ZERO, d)
            } else if angle <= focus {
                let boss = (e.kind.def().boss || e.boss_role != BossRole::Standard)
                    && e.boss_role != BossRole::Phantom;
                (if boss { 1 } else { 2 }, angle, d)
            } else {
                (3, Fixed::ZERO, d)
            };
            if score < rank && self.tower.shot_path_clear(px, py, e.x, e.y) {
                best = Some(i);
                rank = score;
            }
        }
        best
    }

    pub(crate) fn nearest_enemy(&self, px: Fixed, py: Fixed, range: Fixed) -> Option<usize> {
        let mut best = None;
        let mut best_d = Fixed::MAX;
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.targetable() {
                continue;
            }
            let d = dist(px, py, e.x, e.y);
            if d <= range + e.radius && d < best_d && self.tower.shot_path_clear(px, py, e.x, e.y) {
                best_d = d;
                best = Some(i);
            }
        }
        best
    }

    /// Base damage scaled by Damage% and the melee/ranged%, then a crit roll.
    pub(crate) fn compute_hit(
        &mut self,
        base: Fixed,
        kind: WeaponKind,
        crit_mult: Fixed,
    ) -> (Fixed, bool) {
        self.compute_hit_for_slot(base, kind, crit_mult, 0)
    }

    pub(super) fn crit_percent(&self) -> u32 {
        let mut bonus = if self.active.decoy.active { 40 } else { 0 };
        if self.endless_lap_mutator() == Some(super::EndlessMutator::InfiniteSprint) {
            let extra = i32::from(self.tower.lap.saturating_sub(3)).min(5);
            bonus += extra * 5;
        }
        (super::stats::BASE_CRIT_PERCENT + self.stat(Stat::CritChance) + bonus).clamp(0, 100) as u32
    }

    pub(crate) fn compute_hit_for_slot(
        &mut self,
        base: Fixed,
        kind: WeaponKind,
        crit_mult: Fixed,
        rslot: usize,
    ) -> (Fixed, bool) {
        let dmg_pct = Fixed::from_int(self.stat(Stat::Damage)) / 100;
        let kind_stat = match kind {
            WeaponKind::Melee => Stat::MeleeDamage,
            WeaponKind::Ranged => Stat::RangedDamage,
        };
        let kind_pct = Fixed::from_int(self.stat(kind_stat)) / 100;
        let mut dmg = base * (Fixed::ONE + dmg_pct) * (Fixed::ONE + kind_pct);
        dmg = dmg * self.meme_damage_mult();
        // Capital Reaper rewards a reserve, without making every late shop a DPS loss.
        if self.has_transformation(TransformTag::CapitalDebt) && self.player.materials >= 50 {
            let stacks = (self.player.materials / 50).min(5);
            dmg = dmg * (Fixed::ONE + Fixed::from_int(stacks * 8) / 100);
        }
        if self.daily_mutator() == Some(super::DailyMutator::HighLeverage) && self.debt.pct >= 5 {
            let bonus = i32::from(self.debt.pct / 5).min(20);
            dmg = dmg * (Fixed::ONE + Fixed::from_int(bonus) / 100);
        }
        if self.tower.active && self.work_order.canary_mode == 1 {
            dmg = dmg * Fixed::from_ratio(6, 5);
        }
        if self.endless_lap_mutator() == Some(super::EndlessMutator::MidnightDeploy)
            && self.debt.pct >= 10
        {
            let bonus = (i32::from(self.debt.pct / 10) * 3).min(30);
            dmg = dmg * (Fixed::ONE + Fixed::from_int(bonus) / 100);
        }
        // PieChartOverlord Gold Greed sector: +25% player weapon damage while standing inside!
        if self.boss_arena.pie.active && self.boss_arena.pie.gold_buff_active {
            dmg = dmg * Fixed::from_ratio(5, 4);
        }
        let mut crit_chance = BASE_CRIT + Fixed::from_int(self.stat(Stat::CritChance)) / 100;
        if self.active.decoy.active {
            crit_chance += Fixed::from_ratio(4, 10);
        }
        if self.endless_lap_mutator() == Some(super::EndlessMutator::InfiniteSprint) {
            let extra = i32::from(self.tower.lap.saturating_sub(3)).min(5);
            crit_chance += Fixed::from_int(extra * 5) / 100;
        }
        // The individually truncated 5% and 95% terms sum to 255/256.
        if self.crit_percent() == 100 {
            crit_chance = Fixed::ONE;
        }
        let crit = self.rng.chance(crit_chance);
        if crit {
            let bounty = rslot < MAX_WEAPONS && self.compiled_ring[rslot].bounty_debt_crit;
            let glass_crit = if self.kpi_protocol.has(super::KpiProtocol::GLASS_KPI) {
                Fixed::from_ratio(35, 100)
            } else {
                Fixed::ZERO
            };
            let eff_mult = crit_mult + self.debt_crit_bonus(bounty) + glass_crit;
            dmg = dmg * eff_mult;
        }
        (dmg.max(Fixed::ZERO), crit)
    }

    #[allow(clippy::too_many_arguments)]
    fn melee_hit(
        &mut self,
        id: WeaponId,
        tier: u8,
        rslot: usize,
        aim: Fixed,
        range: Fixed,
        px: Fixed,
        py: Fixed,
    ) {
        let def = id.def();
        let spec = self.compiled_ring[rslot];
        self.pulse_ring_feeders(rslot);
        let berserk = self.tainted_kind() == Some(super::tainted::TaintedKind::BerserkMonk);
        let range = if berserk {
            range * Fixed::from_ratio(8, 5)
        } else {
            range
        };
        let mut base = def.damage[(tier.saturating_sub(1) as usize).min(3)] * spec.dmg_mult;
        if berserk {
            base = base * Fixed::from_ratio(9, 5);
        }
        let half_arc = deg_to_rad(def.arc_deg) / 2;
        let (cos, sin) = (Fixed::cos_rad(aim), Fixed::sin_rad(aim));
        let mut any_crit = false;
        let mut crit_xy = (px, py);
        let mut crit_dmg = Fixed::ZERO;
        let (shock_mult, thermal_bonus) = self.spend_charges(rslot);
        // Melee sweeps also damage shootable Boss Arena Nodes, destructible 3D props, and cracked walls!
        let offset = self.tower.ray_limit(px, py, cos, sin, range * Fixed::HALF);
        let sweep_x = px + cos * offset;
        let sweep_y = py + sin * offset;
        self.hit_boss_node(sweep_x, sweep_y, range * Fixed::HALF, base);
        let breach = spec.flags.contains(AstFlags::BREACH_FORCE);
        let manual_aim = self.active.aim_mode == AimMode::Manual;
        self.hit_world_prop_opts(
            sweep_x,
            sweep_y,
            range * Fixed::HALF,
            base,
            breach,
            manual_aim,
        );
        self.damage_tower_wall(sweep_x, sweep_y, range * Fixed::HALF, base, breach);
        for i in 0..self.enemies.len() {
            if !self.enemies[i].targetable() {
                continue;
            }
            let (ex, ey, er) = (self.enemies[i].x, self.enemies[i].y, self.enemies[i].radius);
            let d = dist(px, py, ex, ey);
            if d > range + er {
                continue;
            }
            let hit = if def.thrust {
                let dx = ex - px;
                let dy = ey - py;
                let forward = dx * cos + dy * sin;
                let perp = (-dx * sin + dy * cos).abs();
                forward >= Fixed::ZERO && forward <= range + er && perp <= er + Fixed::from_int(14)
            } else {
                let ang = Fixed::atan2(ey - py, ex - px);
                angle_diff(ang, aim).abs() <= half_arc
            };
            if !hit || !self.tower.shot_path_clear(px, py, ex, ey) {
                continue;
            }
            let (mut dmg, crit) =
                self.compute_hit_for_slot(base, WeaponKind::Melee, def.crit_mult, rslot);
            dmg = dmg * shock_mult;
            if crit {
                any_crit = true;
                crit_xy = (ex, ey);
                crit_dmg = dmg;
            }
            self.last_hit_slot = rslot as u8;
            let chill = if spec.flags.contains(AstFlags::CRYO_FREEZE) {
                def.chill.max(Fixed::from_ratio(3, 5))
            } else {
                def.chill
            };
            let burn = if spec.flags.contains(AstFlags::OIL_IGNITE) {
                def.burn.max(Fixed::from_int(4))
            } else {
                def.burn
            };
            let explosion = if thermal_bonus {
                (def.explosion_radius * Fixed::from_ratio(3, 2)).max(Fixed::from_int(72))
            } else {
                def.explosion_radius
            };
            self.damage_enemy(
                i,
                dmg,
                crit,
                Some(id),
                def.knockback,
                burn,
                chill,
                def.chain,
                explosion,
                [px, py],
                thermal_bonus || shock_mult > Fixed::ONE,
            );
            if berserk {
                self.tainted_melee_bowling(i, px, py, dmg, Some(rslot as u8));
            }
            if spec.flags.contains(AstFlags::COFFEE_SPLASH) {
                self.emit_ring_signal(rslot, SignalKind::Wet);
            } else if burn > Fixed::ZERO {
                self.emit_ring_signal(rslot, SignalKind::Ignite);
            }
        }
        if any_crit {
            self.on_player_crit(rslot, crit_xy.0, crit_xy.1, crit_dmg);
            self.react_surface_at(
                crit_xy.0,
                crit_xy.1,
                super::props::ElementStimulus::PhysicalCrit,
                crit_dmg,
            );
        }
    }

    fn fire_projectiles(
        &mut self,
        id: WeaponId,
        tier: u8,
        rslot: usize,
        aim: Fixed,
        px: Fixed,
        py: Fixed,
    ) {
        let def = id.def();
        let spec = self.compiled_ring[rslot];
        self.pulse_ring_feeders(rslot);
        let base = def.damage[(tier.saturating_sub(1) as usize).min(3)] * spec.dmg_mult;
        let mut pellets = def.pellets.saturating_add(spec.extra_pellets);
        if self.has_effect(ItemEffect::ExtraProjectile) {
            pellets = pellets.saturating_add(1);
        }
        let mut pierce = def.pierce;
        // 3D On-Site Dimensional Shift frontal cone (±35 deg): +1 pierce!
        if self.in_third_person
            && angle_diff(aim, self.cam_yaw_rad).abs() <= deg_to_rad(Fixed::from_int(35))
        {
            pierce = pierce.saturating_add(1);
        }
        // 死循环: shots keep looping through extra foes.
        if self.has_effect(ItemEffect::LoopPierce) {
            pierce = pierce.saturating_add(2);
        }
        if spec.flags.contains(AstFlags::HOT_RELOAD_RAY) {
            pierce = pierce.max(4);
        }
        let spread = deg_to_rad(def.spread_deg.max(if spec.extra_pellets > 0 {
            Fixed::from_int(18)
        } else {
            Fixed::ZERO
        }));
        let style = if spec.flags.contains(AstFlags::HOT_RELOAD_RAY) {
            ProjStyle::Laser
        } else {
            proj_style(id)
        };
        let speed = if spec.flags.contains(AstFlags::HOT_RELOAD_RAY) {
            (def.projectile_speed * Fixed::from_ratio(8, 5)).max(Fixed::from_int(620))
        } else {
            def.projectile_speed.max(Fixed::ONE)
        };
        let life = (def.range + Fixed::from_int(self.stat(Stat::Range)) + Fixed::from_int(40))
            / speed
            * spec.life_mult;
        let (shock_mult, thermal_bonus) = self.spend_charges(rslot);
        let mut ast = self.fired_flags(spec.flags);
        if thermal_bonus || shock_mult > Fixed::ONE {
            ast.insert(AstFlags::RELAY);
        }
        if self.active.root_mode_timer > Fixed::ZERO {
            ast.insert(AstFlags::BREACH_FORCE);
        }
        let explosion = if thermal_bonus {
            (def.explosion_radius * Fixed::from_ratio(3, 2)).max(Fixed::from_int(72))
        } else {
            def.explosion_radius
        };
        let burn = if ast.contains(AstFlags::OIL_IGNITE) {
            def.burn.max(Fixed::from_int(4))
        } else {
            def.burn
        };
        let chill = if ast.contains(AstFlags::CRYO_FREEZE) {
            def.chill.max(Fixed::from_ratio(3, 5))
        } else {
            def.chill
        };
        for k in 0..pellets {
            if self.projectiles.len() >= MAX_PROJECTILES {
                break;
            }
            let offset = if pellets > 1 {
                (Fixed::from_int(k as i32) / (pellets - 1) as i32 - Fixed::HALF) * spread
            } else {
                Fixed::ZERO
            };
            let a = aim + offset;
            let (mut dmg, crit) =
                self.compute_hit_for_slot(base, WeaponKind::Ranged, def.crit_mult, rslot);
            dmg = dmg * shock_mult;
            // 正则: 20% of matches fail and the shot whiffs.
            if id == WeaponId::Regex && self.rng.chance(Fixed::from_ratio(1, 5)) {
                dmg = Fixed::ZERO;
            }
            let orbit_timer = if ast.contains(AstFlags::ORBITAL_LOCK) {
                Fixed::from_int(2)
            } else if self.loadout.stance == super::Stance::Orbit {
                Fixed::from_ratio(3, 4)
            } else {
                Fixed::ZERO
            };
            let (ux, uy) = (Fixed::cos_rad(a), Fixed::sin_rad(a));
            // The usual launch offset extends past a small hero's footprint.
            // Keep a point-blank shot on our side of cover until it advances.
            let muzzle = self.tower.ray_limit(px, py, ux, uy, Fixed::from_int(20));
            let void_pierce = u8::from(self.has_transformation(TransformTag::VoidKernel));
            self.projectiles.push(Projectile {
                x: px + ux * muzzle,
                y: py + uy * muzzle,
                vx: ux * speed,
                vy: uy * speed,
                radius: def.proj_radius,
                damage: dmg,
                crit,
                pierce_left: pierce.saturating_add(void_pierce),
                life: life + orbit_timer,
                from_player: true,
                weapon: Some(id),
                style,
                explosion,
                burn,
                chill,
                chain: def.chain,
                last_hit: 0,
                hit_count: 0,
                len: if style == ProjStyle::Laser {
                    Fixed::from_int(44)
                } else {
                    Fixed::ZERO
                },
                path: [(Fixed::ZERO, Fixed::ZERO); 8],
                path_n: 0,
                accel: Fixed::ZERO,
                sway: Fixed::ZERO,
                delay: Fixed::ZERO,
                ast,
                slot: rslot as u8,
                recurse_depth: spec.recurse_depth,
                bounce_left: spec.bounce_left,
                orbit_timer,
                orbit_angle: a,
            });
        }
        self.check_oom_fusion();
    }

    /// Full-featured enemy hit: armor, knockback, status, life steal, explosion, chain.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn damage_enemy(
        &mut self,
        idx: usize,
        amount: Fixed,
        crit: bool,
        weapon: Option<WeaponId>,
        knockback: Fixed,
        burn: Fixed,
        chill: Fixed,
        chain: u8,
        explosion: Fixed,
        [from_x, from_y]: [Fixed; 2],
        relay: bool,
    ) {
        if idx >= self.enemies.len() || !self.enemies[idx].alive || amount <= Fixed::ZERO {
            return;
        }
        let armor = self.effective_enemy_armor(idx);
        let dmg = amount * armor_multiplier(armor);
        let (x, y, uid, kb_resist) = (
            self.enemies[idx].x,
            self.enemies[idx].y,
            self.enemies[idx].uid,
            self.enemies[idx].kind.def().knockback_resist,
        );
        let dmg = if self.is_vulnerable(uid) {
            dmg * Fixed::from_ratio(5, 4)
        } else {
            dmg
        };
        let in_antenna_cone = self.in_3d_focus_cone(x, y, 18);
        let weakpoint_3d = in_antenna_cone
            || (self.in_third_person
                && usize::from(self.last_hit_slot) < MAX_WEAPONS
                && self.compiled_ring[usize::from(self.last_hit_slot)]
                    .flags
                    .contains(AstFlags::HOT_RELOAD_RAY));
        let dmg = self.apply_boss_damage_rules(
            idx,
            dmg,
            super::boss_ai::BossHit::Weapon {
                weakpoint: weakpoint_3d,
                relay,
            },
        );
        if dmg <= Fixed::ZERO {
            return;
        }
        let was_alive = self.enemies[idx].hp > Fixed::ZERO;
        self.feats.landed(dmg, self.enemies[idx].hp, Some(crit));
        self.enemies[idx].hp -= dmg;
        if crit && was_alive && self.enemies[idx].hp <= Fixed::ZERO {
            self.tainted_on_crit_kill();
        }
        let contact = super::Contact::new(
            &self.enemies[idx],
            [from_x, from_y],
            crit || explosion > Fixed::ZERO || knockback >= Fixed::from_int(100),
        );
        let origin_slot = super::slot_opt(self.last_hit_slot);
        self.enemies[idx].hit_flash = Fixed::from_ratio(3, 20);
        self.damage_dealt += dmg;
        self.credit_damage(origin_slot, dmg);
        if knockback > Fixed::ZERO {
            let resist = (Fixed::ONE - kb_resist).max(Fixed::ZERO);
            if resist > Fixed::ZERO {
                let d = dist(from_x, from_y, x, y).max(Fixed::ONE);
                // Scale initial velocity so geometric sum at 60Hz with 0.82/step
                // damping matches the legacy `knockback * resist * 0.06` displacement.
                let impulse = knockback * resist * Fixed::from_ratio(66, 100);
                let max_kb = Fixed::from_int(1200);
                self.enemies[idx].kb_vx =
                    (self.enemies[idx].kb_vx + (x - from_x) / d * impulse).clamp(-max_kb, max_kb);
                self.enemies[idx].kb_vy =
                    (self.enemies[idx].kb_vy + (y - from_y) / d * impulse).clamp(-max_kb, max_kb);
            }
        }
        // Venom Kiss and Deadly Poison share the existing three-second
        // burning-venom effect. A fire item alone is not a poison source.
        let burn_on_hit = self.has_effect(ItemEffect::BurnOnHit);
        let venom = weapon == Some(WeaponId::VenomKiss)
            || (burn_on_hit
                && self
                    .items
                    .iter()
                    .any(|it| it.def == crate::data::ItemId::DeadlyPoison));
        let burn = if burn_on_hit || venom {
            burn + super::feats::VENOM_DPS
        } else {
            burn
        };
        let chill = chill
            + if self.has_effect(ItemEffect::ChillOnHit) {
                Fixed::from_ratio(2, 5)
            } else {
                Fixed::ZERO
            };
        let applied_burn = burn > Fixed::ZERO;
        let applied_chill = chill > Fixed::ZERO;
        // Refreshing the same status every pellet must not lock a boss in BSOD.
        let fresh_status = (applied_burn && self.enemies[idx].burn <= Fixed::ZERO)
            || (applied_chill && self.enemies[idx].chill <= Fixed::ZERO);
        if applied_burn {
            self.enemies[idx].burn = Fixed::from_int(3);
            self.enemies[idx].burn_dps = burn;
            self.enemies[idx].burn_slot = origin_slot.unwrap_or(super::NO_RING_SLOT);
            self.feats.set_poisoned(idx, venom);
            self.react_surface_at(x, y, super::props::ElementStimulus::Fire, burn);
        }
        if applied_chill {
            self.enemies[idx].chill = Fixed::from_int(2);
            self.react_surface_at(x, y, super::props::ElementStimulus::Cryo, chill);
        }
        if (applied_burn || applied_chill) && self.enemies[idx].guarded_boss() {
            self.status_posture(idx, fresh_status, dmg);
        }
        if applied_burn || applied_chill {
            self.emit(SimEvent::StatusApplied {
                uid,
                burn: applied_burn,
                chill: applied_chill,
            });
        }
        let ls = Fixed::from_int(self.stat(Stat::LifeSteal)) / 100;
        if ls > Fixed::ZERO && self.rng.chance(ls) {
            self.heal_player(Fixed::ONE);
            self.emit(SimEvent::PlayerHealed { amount: Fixed::ONE });
        }
        self.emit_contact(
            SimEvent::EnemyHit {
                uid,
                x,
                y,
                amount: dmg,
                crit,
                weapon,
            },
            contact,
        );
        if explosion > Fixed::ZERO {
            self.explode_from(x, y, explosion, amount * 3 / 5, weapon, origin_slot);
        }
        if chain > 0 {
            self.chain_lightning(idx, chain, amount / 2, weapon, origin_slot);
        }
        // 甩锅: pass half the hit on to a nearby enemy.
        if self.has_effect(ItemEffect::BuckPass) {
            let mut best = usize::MAX;
            let mut best_d = Fixed::from_int(140);
            for (j, e) in self.enemies.iter().enumerate() {
                if j == idx || !e.targetable() {
                    continue;
                }
                let d = dist(x, y, e.x, e.y);
                if d < best_d && self.tower.shot_path_clear(x, y, e.x, e.y) {
                    best_d = d;
                    best = j;
                }
            }
            if best != usize::MAX {
                self.damage_from_slot(best, dmg / 2, false, weapon, Some([x, y]), origin_slot);
            }
        }
        // 祖传Bug: the ancestral bug occasionally bites back (never during cinematics).
        if !self.cinematic
            && self.has_effect(ItemEffect::LegacyBug)
            && self.rng.chance(Fixed::from_ratio(1, 25))
        {
            self.incoming = None;
            self.record_injury(super::Threat::Backfire, Fixed::ONE);
            let loss = self.player.hp.clamp(Fixed::ZERO, Fixed::ONE);
            self.wave_damage_taken += loss;
            self.player.real_hp_lost_wave += loss;
            self.player.hp = (self.player.hp - Fixed::ONE).max(Fixed::ZERO);
            self.emit(SimEvent::PlayerHit {
                amount: Fixed::ONE,
                x: self.player.x,
                y: self.player.y,
            });
        }
    }

    fn chain_lightning(
        &mut self,
        from_idx: usize,
        chains: u8,
        damage: Fixed,
        weapon: Option<WeaponId>,
        origin_slot: Option<u8>,
    ) {
        let mut hit = [0u32; 11];
        let mut n = 1usize;
        hit[0] = self.enemies[from_idx].uid;
        let mut current = from_idx;
        let mut remaining = chains;
        while remaining > 0 && n < hit.len() {
            let (cx, cy) = (self.enemies[current].x, self.enemies[current].y);
            let mut best = usize::MAX;
            let mut best_d = Fixed::from_int(160);
            for (j, e) in self.enemies.iter().enumerate() {
                if !e.targetable() {
                    continue;
                }
                if e.hp <= Fixed::ZERO || hit[..n].contains(&e.uid) {
                    continue;
                }
                let d = dist(cx, cy, e.x, e.y);
                if d < best_d && self.tower.shot_path_clear(cx, cy, e.x, e.y) {
                    best_d = d;
                    best = j;
                }
            }
            if best == usize::MAX {
                break;
            }
            let (nx, ny) = (self.enemies[best].x, self.enemies[best].y);
            self.emit(SimEvent::Chain {
                x0: cx,
                y0: cy,
                x1: nx,
                y1: ny,
                friendly: true,
            });
            self.damage_from_slot(best, damage, false, weapon, Some([cx, cy]), origin_slot);
            hit[n] = self.enemies[best].uid;
            n += 1;
            current = best;
            remaining -= 1;
        }
        self.feats.scores.high(super::RunStat::Chain, n as u32);
    }
}
