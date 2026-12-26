//! KPI Heat Protocols (6 toggleable modifiers) and Endless Overtime lap mutators.

use mirui::types::Fixed;

use super::{Phase, RunMode, Sim};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KpiProtocol(pub u8);

impl KpiProtocol {
    pub const NONE: Self = Self(0);
    pub const OTS_LOCK: u8 = 1 << 0;
    pub const LOAN_SHARK: u8 = 1 << 1;
    pub const REFACTOR_FREEZE: u8 = 1 << 2;
    pub const ELITE_QUOTA: u8 = 1 << 3;
    pub const TEMPO_996: u8 = 1 << 4;
    pub const GLASS_KPI: u8 = 1 << 5;
    pub const ALL_MASK: u8 = 0b0011_1111;
    pub const BITS: [u8; 6] = [
        Self::OTS_LOCK,
        Self::LOAN_SHARK,
        Self::REFACTOR_FREEZE,
        Self::ELITE_QUOTA,
        Self::TEMPO_996,
        Self::GLASS_KPI,
    ];

    pub const fn has(self, bit: u8) -> bool {
        (self.0 & bit) != 0
    }

    pub const fn toggle(self, bit: u8) -> Self {
        Self((self.0 ^ bit) & Self::ALL_MASK)
    }

    pub const fn active_count(self) -> u8 {
        (self.0 & Self::ALL_MASK).count_ones() as u8
    }

    /// Total score multiplier percentage (`100..=240`).
    pub const fn score_mult_pct(self) -> u16 {
        let mut pct = 100u16;
        if self.has(Self::OTS_LOCK) {
            pct += 25;
        }
        if self.has(Self::LOAN_SHARK) {
            pct += 20;
        }
        if self.has(Self::REFACTOR_FREEZE) {
            pct += 20;
        }
        if self.has(Self::ELITE_QUOTA) {
            pct += 30;
        }
        if self.has(Self::TEMPO_996) {
            pct += 20;
        }
        if self.has(Self::GLASS_KPI) {
            pct += 25;
        }
        pct
    }

    /// Total KPI heat points (`0..=14`).
    pub const fn heat_points(self) -> u8 {
        let mut heat = 0u8;
        if self.has(Self::OTS_LOCK) {
            heat += 2;
        }
        if self.has(Self::LOAN_SHARK) {
            heat += 2;
        }
        if self.has(Self::REFACTOR_FREEZE) {
            heat += 2;
        }
        if self.has(Self::ELITE_QUOTA) {
            heat += 3;
        }
        if self.has(Self::TEMPO_996) {
            heat += 2;
        }
        if self.has(Self::GLASS_KPI) {
            heat += 3;
        }
        heat
    }

    /// `(en, zh)` short title for one protocol bit.
    pub const fn bit_name(bit: u8) -> (&'static str, &'static str) {
        match bit {
            Self::OTS_LOCK => ("OTS Lock", "强制3D"),
            Self::LOAN_SHARK => ("Loan Shark", "高利技术债"),
            Self::REFACTOR_FREEZE => ("No Refactor", "禁现金重构"),
            Self::ELITE_QUOTA => ("Elite Quota", "全员精英"),
            Self::TEMPO_996 => ("996 Tempo", "996加速"),
            Self::GLASS_KPI => ("Glass KPI", "脆皮绩效"),
            _ => ("None", "无"),
        }
    }

    /// `(en, zh)` effect summary for one protocol bit.
    pub const fn bit_desc(bit: u8) -> (&'static str, &'static str) {
        match bit {
            Self::OTS_LOCK => ("3D camera locked (+25%)", "锁定3D越肩视角 (+25%)"),
            Self::LOAN_SHARK => ("Tech Debt +50% faster (+20%)", "技术债涨幅+50% (+20%)"),
            Self::REFACTOR_FREEZE => (
                "Shop cash refactor disabled (+20%)",
                "商店禁用现金重构 (+20%)",
            ),
            Self::ELITE_QUOTA => (
                "2x elites, Boss HP +25% (+30%)",
                "精英率翻倍, Boss血+25% (+30%)",
            ),
            Self::TEMPO_996 => ("Enemy & shot speed +18% (+20%)", "敌移速与弹速+18% (+20%)"),
            Self::GLASS_KPI => (
                "Max HP -25%, Crit DMG +35% (+25%)",
                "生命-25%, 暴伤+35% (+25%)",
            ),
            _ => ("", ""),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EndlessMutator {
    DoubleQuota = 0,
    CrossDeptSwarm = 1,
    MidnightDeploy = 2,
    InfiniteSprint = 3,
}

impl EndlessMutator {
    pub const fn name(self) -> (&'static str, &'static str) {
        match self {
            Self::DoubleQuota => ("Double Quota", "双倍绩效"),
            Self::CrossDeptSwarm => ("Cross-Dept Swarm", "跨部门联动"),
            Self::MidnightDeploy => ("Midnight Deploy", "通宵发布"),
            Self::InfiniteSprint => ("Infinite Sprint", "无限冲刺"),
        }
    }

    pub const fn desc(self) -> (&'static str, &'static str) {
        match self {
            Self::DoubleQuota => (
                "Swarm +25%, Gold +35%, higher tiers",
                "敌群+25%, 掉金+35%, 高阶上浮",
            ),
            Self::CrossDeptSwarm => ("Mixed elite squads & extra crates", "多精英混编, 掉箱提升"),
            Self::MidnightDeploy => (
                "All units +12% speed, stronger Debt",
                "全员提速+12%, 债效与压力双增",
            ),
            Self::InfiniteSprint => (
                "Escalating HP & loot every lap",
                "每圈持续叠层, 血量与暴击掉率上浮",
            ),
        }
    }
}

impl Sim {
    /// Apply KPI Heat Protocols (Daily runs always force `KpiProtocol::NONE`).
    /// Recomputes derived stats immediately so `GLASS_KPI` max HP takes effect on frame 0.
    pub fn set_kpi_protocol(&mut self, protocol: KpiProtocol) {
        let next = if self.daily_run {
            KpiProtocol::NONE
        } else {
            KpiProtocol(protocol.0 & KpiProtocol::ALL_MASK)
        };
        let was_full = self.player.hp == self.player.max_hp;
        self.kpi_protocol = next;
        self.recompute_stats();
        if was_full {
            self.player.hp = self.player.max_hp;
        }
    }

    /// Boss HP multiplier contributed by `KpiProtocol::ELITE_QUOTA` (`+25%` across all 16 Bosses).
    #[inline]
    pub(crate) fn protocol_boss_hp_mult(&self) -> Fixed {
        if self.kpi_protocol.has(KpiProtocol::ELITE_QUOTA) {
            Fixed::from_ratio(5, 4)
        } else {
            Fixed::ONE
        }
    }

    /// Shared enemy projectile speed multiplier applied across both `projectiles.rs`
    /// and `danmaku.rs` (`118/100` under `TEMPO_996`, else `1`).
    #[inline]
    pub fn enemy_bullet_speed_mult(&self) -> Fixed {
        if self.kpi_protocol.has(KpiProtocol::TEMPO_996) {
            Fixed::from_ratio(118, 100)
        } else {
            Fixed::ONE
        }
    }

    /// Deterministic Endless Overtime lap mutator (`None` for Lap 0, Classic, or Sandbox).
    pub fn endless_lap_mutator(&self) -> Option<EndlessMutator> {
        if !self.tower.active || self.sandbox.active || self.tower.lap == 0 {
            return None;
        }
        Some(match self.tower.lap {
            1 => EndlessMutator::DoubleQuota,
            2 => EndlessMutator::CrossDeptSwarm,
            3 => EndlessMutator::MidnightDeploy,
            _ => EndlessMutator::InfiniteSprint,
        })
    }

    /// Whether the finished run is eligible to continue into True Endless Overtime (`Victory Lap++`).
    pub fn can_continue_endless(&self) -> bool {
        !self.daily_run
            && !self.sandbox.active
            && self.mode == RunMode::Tower
            && self.phase == Phase::Victory
            && self.player.alive
    }

    /// Resume from Tower `Phase::Victory` into `1F` of `lap + 1`, healing `+40%` Max HP
    /// and refilling shield while arming `endless_continued = true` to prevent double settlement.
    pub fn continue_endless_lap(&mut self) -> bool {
        if !self.can_continue_endless() {
            return false;
        }
        self.endless_continued = true;
        self.phase = Phase::Arena;
        self.player.alive = true;
        let heal = (self.player.max_hp * Fixed::from_ratio(2, 5)).max(Fixed::ONE);
        self.heal_player(heal);
        self.player.shield = self.player.max_shield;
        let next_lap = self.tower.lap.saturating_add(1);
        self.enter_tower_floor(1, next_lap);
        self.player.shield = self.player.max_shield;
        true
    }

    /// Pure-integer average DPS for the current encounter from `damage_ledger`.
    pub fn current_encounter_dps(&self) -> u32 {
        let total_q8 = self.damage_ledger.encounter_q8();
        if total_q8 == 0 {
            return 0;
        }
        // Floor denominator at 1.0s (256 Q8 bits) to prevent sub-second spikes.
        let secs_q8 = u64::from(self.damage_ledger.encounter_time.to_bits().max(256) as u32);
        (total_q8 / secs_q8).min(u64::from(u32::MAX)) as u32
    }

    /// Update ONLY Endless Overtime high-water marks (`tower_best_lap`, `best_endless_lap`,
    /// `best_endless_floor`, `best_peak_dps`, `best_protocol_heat`) without double-incrementing
    /// `runs`, `wins`, `total_kills`, or appending duplicate `history` entries.
    pub fn settle_endless_extension(&mut self) {
        if self.sandbox.active {
            return;
        }
        if self.tower.active {
            self.meta.tower_best_floor = self.meta.tower_best_floor.max(self.tower.floor);
            self.meta.best_endless_lap = self.meta.best_endless_lap.max(self.tower.lap);
            self.meta.tower_best_lap = self
                .meta
                .tower_best_lap
                .max(self.tower.lap)
                .max(self.meta.best_endless_lap);
            let floor_mark = self.endless_floors_cleared.max(if self.tower.lap > 0 {
                self.tower.floor
            } else {
                0
            });
            self.meta.best_endless_floor = self.meta.best_endless_floor.max(floor_mark);
        }
        let peak_dps = self.peak_encounter_dps.max(self.current_encounter_dps());
        if peak_dps > 0 {
            self.meta.best_peak_dps = self.meta.best_peak_dps.max(peak_dps);
        }
        if self.kpi_protocol.heat_points() > 0 {
            self.meta.best_protocol_heat = self
                .meta
                .best_protocol_heat
                .max(self.kpi_protocol.heat_points());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{CharacterId, EnemyId, Stat, WeaponId, WeaponKind};
    use crate::sim::danmaku::DanmakuBuf;
    use crate::sim::{FIXED_DT, MoveInput, ProjStyle, RunConfig};

    fn fresh_tower() -> Sim {
        Sim::new_with_mode(
            RunConfig {
                character: CharacterId::Allrounder,
                weapon: WeaponId::Missile,
                danger: 1,
                seed: 2026,
            },
            RunMode::Tower,
        )
    }

    #[test]
    fn protocol_score_heat_daily_protection_and_score_multiplier() {
        let all = KpiProtocol(KpiProtocol::ALL_MASK);
        assert_eq!(all.active_count(), 6);
        assert_eq!(all.score_mult_pct(), 240);
        assert_eq!(all.heat_points(), 14);
        assert_eq!(KpiProtocol::NONE.score_mult_pct(), 100);
        assert_eq!(KpiProtocol::NONE.heat_points(), 0);

        // Daily run forces KpiProtocol::NONE.
        let mut daily = Sim::new_daily(20_261_226);
        daily.set_kpi_protocol(all);
        assert_eq!(daily.kpi_protocol, KpiProtocol::NONE);

        // Normal run applies score_mult_pct() cleanly.
        let mut s = fresh_tower();
        s.kills = 50;
        let base_score = s.run_score();
        s.set_kpi_protocol(KpiProtocol(
            KpiProtocol::OTS_LOCK | KpiProtocol::ELITE_QUOTA,
        ));
        assert_eq!(s.kpi_protocol.score_mult_pct(), 155);
        assert_eq!(s.run_score(), (u64::from(base_score) * 155 / 100) as u32);
    }

    #[test]
    fn all_six_protocol_gameplay_hooks_have_zero_bypasses() {
        let base = fresh_tower();

        // 1. LOAN_SHARK: debt_terms uses base * 3 / 2 and preview_tech_debt matches add_tech_debt 100%.
        let mut loan = base.clone();
        loan.set_kpi_protocol(KpiProtocol(KpiProtocol::LOAN_SHARK));
        assert_eq!(loan.preview_tech_debt(20, true), 30);
        assert_eq!(loan.add_tech_debt(20, true), 30);
        assert_eq!(loan.debt.pct, 30);

        // 2. REFACTOR_FREEZE: disables cash refactor in Shop.
        let mut freeze = base.clone();
        freeze.phase = Phase::Shop;
        freeze.debt.pct = 40;
        freeze.player.materials = 500;
        assert!(freeze.can_refactor_debt());
        freeze.set_kpi_protocol(KpiProtocol(KpiProtocol::REFACTOR_FREEZE));
        assert!(!freeze.can_refactor_debt());
        assert!(!freeze.refactor_debt());

        // 3. ELITE_QUOTA: +25% Boss HP across standard Boss + ALL 4 special Bosses.
        let mut eq_off = base.clone();
        let mut eq_on = base.clone();
        eq_on.set_kpi_protocol(KpiProtocol(KpiProtocol::ELITE_QUOTA));
        let (px, py) = (eq_off.player.x, eq_off.player.y);

        // Standard boss
        eq_off.spawn_enemy(EnemyId::TheDeadline, px, py, false);
        eq_on.spawn_enemy(EnemyId::TheDeadline, px, py, false);
        assert_eq!(
            eq_on.enemies[0].max_hp,
            eq_off.enemies[0].max_hp * Fixed::from_ratio(5, 4)
        );

        // Special Boss 1: DebtCollector
        eq_off.enemies.clear();
        eq_on.enemies.clear();
        eq_off.debt.collector_active = false;
        eq_on.debt.collector_active = false;
        assert_ne!(eq_off.spawn_debt_collector(), 0);
        assert_ne!(eq_on.spawn_debt_collector(), 0);
        assert_eq!(
            eq_on.enemies[0].max_hp,
            eq_off.enemies[0].max_hp * Fixed::from_ratio(5, 4)
        );

        // Special Boss 2: NasdaqBehemoth
        eq_off.enemies.clear();
        eq_on.enemies.clear();
        assert_ne!(eq_off.spawn_nasdaq_behemoth(px, py), 0);
        assert_ne!(eq_on.spawn_nasdaq_behemoth(px, py), 0);
        assert_eq!(
            eq_on.enemies[0].max_hp,
            eq_off.enemies[0].max_hp * Fixed::from_ratio(5, 4)
        );

        // Special Boss 3: Undefined404
        eq_off.enemies.clear();
        eq_on.enemies.clear();
        assert_ne!(eq_off.spawn_undefined_404(px, py), 0);
        assert_ne!(eq_on.spawn_undefined_404(px, py), 0);
        assert_eq!(
            eq_on.enemies[0].max_hp,
            eq_off.enemies[0].max_hp * Fixed::from_ratio(5, 4)
        );

        // Special Boss 4: LegacyMonolith
        eq_off.enemies.clear();
        eq_on.enemies.clear();
        assert_ne!(eq_off.spawn_legacy_monolith(px, py), 0);
        assert_ne!(eq_on.spawn_legacy_monolith(px, py), 0);
        assert_eq!(
            eq_on.enemies[0].max_hp,
            eq_off.enemies[0].max_hp * Fixed::from_ratio(5, 4)
        );

        // 4. TEMPO_996: enemy_bullet_speed_mult() == 118/100 in BOTH projectiles.rs & danmaku.rs, +18% enemy move speed.
        let mut t_off = base.clone();
        let mut t_on = base.clone();
        t_on.set_kpi_protocol(KpiProtocol(KpiProtocol::TEMPO_996));
        assert_eq!(t_off.enemy_bullet_speed_mult(), Fixed::ONE);
        assert_eq!(t_on.enemy_bullet_speed_mult(), Fixed::from_ratio(118, 100));

        t_off.spawn_enemy_shot(
            px,
            py,
            Fixed::ZERO,
            Fixed::from_int(200),
            Fixed::from_int(5),
            ProjStyle::Orb,
        );
        t_on.spawn_enemy_shot(
            px,
            py,
            Fixed::ZERO,
            Fixed::from_int(200),
            Fixed::from_int(5),
            ProjStyle::Orb,
        );
        assert!(t_on.projectiles[0].vx > t_off.projectiles[0].vx);

        let mut buf = DanmakuBuf::default();
        buf.aimed(
            1,
            Fixed::ZERO,
            Fixed::ZERO,
            Fixed::from_int(200),
            ProjStyle::Orb,
        );
        t_off.projectiles.clear();
        t_on.projectiles.clear();
        t_off.emit_danmaku(&buf, px, py, false, Fixed::from_int(5), None);
        t_on.emit_danmaku(&buf, px, py, false, Fixed::from_int(5), None);
        assert!(t_on.projectiles[0].vx > t_off.projectiles[0].vx);

        // Enemy move speed +18%.
        t_off.spawn_enemy(EnemyId::Chaser, px + Fixed::from_int(120), py, false);
        t_on.spawn_enemy(EnemyId::Chaser, px + Fixed::from_int(120), py, false);
        t_off.enemies[0].state = super::super::AiState::Chase;
        t_on.enemies[0].state = super::super::AiState::Chase;
        t_off.update_enemies(FIXED_DT);
        t_on.update_enemies(FIXED_DT);
        assert!(t_on.enemies[0].vx.abs() > t_off.enemies[0].vx.abs());

        // 5. GLASS_KPI: max HP * 75/100 (min 1) AND crit multiplier +35%.
        let mut glass = base.clone();
        let hp_before = glass.player.max_hp;
        glass.set_kpi_protocol(KpiProtocol(KpiProtocol::GLASS_KPI));
        assert_eq!(
            glass.player.max_hp,
            (hp_before * Fixed::from_ratio(75, 100)).max(Fixed::ONE)
        );
        assert_eq!(glass.player.hp, glass.player.max_hp);

        let mut crit_off = base.clone();
        let mut crit_on = base.clone();
        crit_on.set_kpi_protocol(KpiProtocol(KpiProtocol::GLASS_KPI));
        crit_off.upgrade_bonus[Stat::CritChance as usize] = 100;
        crit_on.upgrade_bonus[Stat::CritChance as usize] = 100;
        crit_off.recompute_stats();
        crit_on.recompute_stats();
        let (dmg_off, c_off) = crit_off.compute_hit_for_slot(
            Fixed::from_int(100),
            WeaponKind::Ranged,
            Fixed::from_ratio(3, 2),
            0,
        );
        let (dmg_on, c_on) = crit_on.compute_hit_for_slot(
            Fixed::from_int(100),
            WeaponKind::Ranged,
            Fixed::from_ratio(3, 2),
            0,
        );
        assert!(c_off && c_on);
        // GLASS_KPI adds +0.35 to the crit multiplier (1.50x -> 1.85x).
        let expected_on = dmg_off * Fixed::from_ratio(185, 150);
        assert!(
            (dmg_on - expected_on).abs() <= Fixed::from_int(1),
            "expected GLASS_KPI crit ~{expected_on:?}, got {dmg_on:?} (off={dmg_off:?})"
        );
        assert!(
            crit_on.effective_weapon_stats(WeaponId::Missile, 1).est_dps
                > crit_off
                    .effective_weapon_stats(WeaponId::Missile, 1)
                    .est_dps
        );
    }

    #[test]
    fn endless_overtime_mutators_continue_and_no_double_settlement() {
        let mut sim = fresh_tower();
        assert_eq!(sim.endless_lap_mutator(), None);
        assert!(!sim.can_continue_endless());

        sim.set_kpi_protocol(KpiProtocol(KpiProtocol::OTS_LOCK | KpiProtocol::GLASS_KPI));
        sim.enter_tower_floor(4, 0);
        sim.kills = 42;
        sim.credit_damage(Some(0), Fixed::from_int(600));
        sim.damage_ledger.encounter_time = Fixed::from_int(2);
        sim.phase = Phase::Victory;
        assert!(sim.can_continue_endless());

        // First Victory settlement (once!).
        sim.settle_meta();
        let runs_after_v = sim.meta.runs;
        let wins_after_v = sim.meta.wins;
        let hist_len_after_v = sim.meta.history_len;
        let kills_after_v = sim.meta.enemy_kills;
        assert_eq!(runs_after_v, 1);
        assert_eq!(wins_after_v, 1);
        assert_eq!(hist_len_after_v, 1);
        assert_eq!(sim.meta.best_protocol_heat, 5);
        assert_eq!(sim.meta.best_peak_dps, 300);

        // Continue into Endless Lap 1!
        sim.player.hp = Fixed::ONE;
        sim.player.shield = Fixed::ZERO;
        assert!(sim.continue_endless_lap());
        assert!(sim.endless_continued);
        assert_eq!(sim.phase, Phase::Arena);
        assert_eq!((sim.tower.floor, sim.tower.lap), (1, 1));
        assert_eq!(sim.endless_lap_mutator(), Some(EndlessMutator::DoubleQuota));
        assert!(sim.player.hp > Fixed::ONE);
        assert_eq!(sim.player.shield, sim.player.max_shield);

        // Advance through laps and verify all 4 mutators.
        sim.enter_tower_floor(1, 2);
        assert_eq!(
            sim.endless_lap_mutator(),
            Some(EndlessMutator::CrossDeptSwarm)
        );
        sim.enter_tower_floor(1, 3);
        assert_eq!(
            sim.endless_lap_mutator(),
            Some(EndlessMutator::MidnightDeploy)
        );
        sim.enter_tower_floor(2, 4);
        assert_eq!(
            sim.endless_lap_mutator(),
            Some(EndlessMutator::InfiniteSprint)
        );
        sim.endless_floors_cleared = 9;
        sim.damage_ledger.clear_encounter();
        sim.credit_damage(Some(0), Fixed::from_int(1500));
        sim.damage_ledger.encounter_time = Fixed::from_int(3);
        sim.step(
            FIXED_DT,
            MoveInput {
                x: Fixed::ZERO,
                y: Fixed::ZERO,
            },
        );

        // Endless ends -> settle_endless_extension updates ONLY high-water marks, NEVER double-counts!
        sim.phase = Phase::Defeat;
        sim.settle_endless_extension();
        assert_eq!(
            sim.meta.runs, runs_after_v,
            "runs must NEVER double-increment"
        );
        assert_eq!(
            sim.meta.wins, wins_after_v,
            "wins must NEVER double-increment"
        );
        assert_eq!(
            sim.meta.history_len, hist_len_after_v,
            "history must NEVER append duplicate entries"
        );
        assert_eq!(
            sim.meta.enemy_kills, kills_after_v,
            "kills must NEVER double-increment"
        );
        assert_eq!(sim.meta.tower_best_lap, 4);
        assert_eq!(sim.meta.best_endless_lap, 4);
        assert_eq!(sim.meta.best_endless_floor, 9);
        assert_eq!(sim.meta.best_peak_dps, 500);

        // Daily run cannot continue endless.
        let mut daily = Sim::new_daily(20_261_226);
        daily.phase = Phase::Victory;
        assert!(!daily.can_continue_endless());
        assert!(!daily.continue_endless_lap());
    }

    #[test]
    fn elite_quota_and_endless_mutators_scale_tower_combat_and_loot() {
        // ELITE_QUOTA doubles Tower room elites.
        let mut plain = fresh_tower();
        plain.enter_tower_floor(2, 0);
        let mut quota = fresh_tower();
        quota.enter_tower_floor(2, 0);
        quota.set_kpi_protocol(KpiProtocol(KpiProtocol::ELITE_QUOTA));
        let ri = (0..usize::from(plain.tower.room_count))
            .find(|&i| plain.tower.rooms[i].kind == super::super::RoomKind::CombatPantry)
            .expect("2F CombatPantry");
        plain.spawn_tower_room_wave(ri);
        quota.spawn_tower_room_wave(ri);
        let plain_elites = plain.enemies.iter().filter(|e| e.elite).count();
        let quota_elites = quota.enemies.iter().filter(|e| e.elite).count();
        assert!(
            quota_elites >= plain_elites * 2 && quota_elites >= 2,
            "ELITE_QUOTA should double elites: plain={plain_elites}, quota={quota_elites}"
        );

        // Endless mutators: Lap 1 DoubleQuota increases room swarm size; Lap 2 CrossDeptSwarm increases crate chance;
        // Lap 3 MidnightDeploy amplifies debt terms & crit payoff; Lap 4 InfiniteSprint raises crit% & HP.
        let mut lap0 = fresh_tower();
        lap0.enter_tower_floor(2, 0);
        let mut lap1 = fresh_tower();
        lap1.enter_tower_floor(2, 1);
        lap0.spawn_tower_room_wave(ri);
        lap1.spawn_tower_room_wave(ri);
        assert!(lap1.enemies.len() > lap0.enemies.len());

        let mut lap2 = fresh_tower();
        lap2.enter_tower_floor(2, 2);
        assert!(lap2.crate_chance(false) > lap0.crate_chance(false));

        let mut lap3 = fresh_tower();
        lap3.enter_tower_floor(2, 3);
        assert!(lap3.preview_tech_debt(20, true) > lap0.preview_tech_debt(20, true));
        lap3.debt.pct = 50;
        lap0.debt.pct = 50;
        assert!(lap3.debt_crit_bonus(false) > lap0.debt_crit_bonus(false));

        let mut lap4 = fresh_tower();
        lap4.enter_tower_floor(2, 4);
        assert!(lap4.crit_percent() > lap0.crit_percent());
        assert!(lap4.crate_chance(false) > lap0.crate_chance(false));
    }
}
