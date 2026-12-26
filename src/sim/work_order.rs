//! Tower Work Order choice encounters (opt-in floor beacon, private RNG).

use mirui::types::Fixed;

use crate::data::{
    HotfixMacroId, ItemEffect, ItemId, ItemPool, MiddlewareId, RETIRED_ITEMS, Stat, item_pool,
};

use super::props::PropKind;
use super::shop::OfferKind;
use super::tower::{MAX_ROOMS, RoomDef, RoomKind, TOWER_TILE, TileKind, TowerState};
use super::{
    InternAlly, InternEventKind, MAX_WEAPONS, Mobility, Phase, Rng, Sim, SimEvent, dist,
    intern_max_hp,
};

const WORK_ORDER_SALT: u64 = 0x574F_524B_4F52_4445;
const WORK_ORDER_RESOLVE_SALT: u64 = 0x574F_5245_534F_4C56;
const WORK_ORDER_INTERACT_RADIUS: Fixed = Fixed::from_int(78);
const WORK_ORDER_CLEARANCE: Fixed = Fixed::from_int(64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum WorkOrderKind {
    #[default]
    HrInterview = 0,
    DualDirectorPoach = 1,
    CanaryRollout = 2,
    OutsourcingContract = 3,
    DebtSecuritization = 4,
    ShadowSpecReview = 5,
}

impl WorkOrderKind {
    pub const ALL: [Self; 6] = [
        Self::HrInterview,
        Self::DualDirectorPoach,
        Self::CanaryRollout,
        Self::OutsourcingContract,
        Self::DebtSecuritization,
        Self::ShadowSpecReview,
    ];

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::HrInterview),
            1 => Some(Self::DualDirectorPoach),
            2 => Some(Self::CanaryRollout),
            3 => Some(Self::OutsourcingContract),
            4 => Some(Self::DebtSecuritization),
            5 => Some(Self::ShadowSpecReview),
            _ => None,
        }
    }

    pub const fn name(self) -> (&'static str, &'static str) {
        match self {
            Self::HrInterview => ("HR Interview Room", "HR谈话室"),
            Self::DualDirectorPoach => ("Dual Director Poach", "双总监抢人"),
            Self::CanaryRollout => ("Canary Rollout Switch", "灰度发布开关"),
            Self::OutsourcingContract => ("Outsourcing Contract", "外包血汗合同"),
            Self::DebtSecuritization => ("Debt Securitization", "技术债证券化"),
            Self::ShadowSpecReview => ("Shadow Spec Review", "神秘需求评审"),
        }
    }

    pub const fn subtitle(self) -> (&'static str, &'static str) {
        match self {
            Self::HrInterview => (
                "HR slides two folders across the desk.",
                "HR推来两份文件夹, 让你当场二选一.",
            ),
            Self::DualDirectorPoach => (
                "Two VPs offer headcount and enemy turf.",
                "两位总监抢着挖你, 另一边必来找茬.",
            ),
            Self::CanaryRollout => (
                "Traffic flag sits on the prod switch.",
                "生产环境灰度开关就在眼前.",
            ),
            Self::OutsourcingContract => (
                "Headcount freeze meets urgent sprint.",
                "编制冻结, 但需求今晚必须上线.",
            ),
            Self::DebtSecuritization => (
                "Finance wants to repackage your bugs.",
                "财务想把你的技术债打包上市.",
            ),
            Self::ShadowSpecReview => (
                "Unlisted PRD leaks from the floor printer.",
                "打印机吐出一份未公开的需求文档.",
            ),
        }
    }

    pub const fn option_label(self, opt: u8) -> (&'static str, &'static str) {
        match (self, opt) {
            (Self::HrInterview, 0) => ("Take N+1 Severance", "拿N+1赔偿"),
            (Self::HrInterview, 1) => ("Sign Non-Compete", "硬签竞业协议"),
            (Self::HrInterview, _) => ("Leave On Read", "已读不回"),

            (Self::DualDirectorPoach, 0) => ("Side With Arch VP", "站队架构总监"),
            (Self::DualDirectorPoach, 1) => ("Side With Biz VP", "站队业务总监"),
            (Self::DualDirectorPoach, _) => ("Play Dumb", "两边装傻"),

            (Self::CanaryRollout, 0) => ("Full Canary Load", "全量灰度加压"),
            (Self::CanaryRollout, 1) => ("Emergency Rollback", "紧急回滚止损"),
            (Self::CanaryRollout, _) => ("Hold Baseline", "维持现状"),

            (Self::OutsourcingContract, 0) => ("Sign Outsourced Intern", "签外包实习生"),
            (Self::OutsourcingContract, 1) => ("Crunch Solo", "自己卷到底"),
            (Self::OutsourcingContract, _) => ("Reject Ticket", "退回流程"),

            (Self::DebtSecuritization, 0) => ("Sell Debt Bundle", "打包卖给投资人"),
            (Self::DebtSecuritization, 1) => ("Cash Buyback", "现金回购降杠杆"),
            (Self::DebtSecuritization, _) => ("Hold Position", "暂不操作"),

            (Self::ShadowSpecReview, 0) => ("Refactor T1 Stack", "重构低阶库存"),
            (Self::ShadowSpecReview, 1) => ("Leak Blueprints", "潜入拿机密"),
            (Self::ShadowSpecReview, _) => ("Quietly Adjourn", "低调散会"),
        }
    }

    pub const fn option_detail(self, opt: u8) -> (&'static str, &'static str) {
        match (self, opt) {
            (Self::HrInterview, 0) => (
                "Clear Debt + Gold, lose 1 item",
                "清零债务+大额材料, 拆1件被动",
            ),
            (Self::HrInterview, 1) => (
                "+35% Debt, gain T3/T4 RuleBreaker",
                "+35%债, 立得T3/T4破局道具",
            ),
            (Self::HrInterview, _) => ("Heal 15% Max HP", "回复15%最大生命"),

            (Self::DualDirectorPoach, 0) => (
                "Gain T2-T4 Middleware, +2 next elites",
                "得高阶中间件, 下房+2精英",
            ),
            (Self::DualDirectorPoach, 1) => (
                "Upgrade 1 weapon + 60 Gold, +2 elites",
                "随机武器升阶+60材料, 下房+2精英",
            ),
            (Self::DualDirectorPoach, _) => ("+12 Shield", "+12蓝盾离开"),

            (Self::CanaryRollout, 0) => (
                "Floor DMG +20%, 2x elites + Hotfix",
                "本层伤害+20%, 精英掉箱翻倍+热修宏",
            ),
            (Self::CanaryRollout, 1) => (
                "Heal 60% + Full Shield, floor Gold -20%",
                "回60%血+满盾, 剩余房材料-20%",
            ),
            (Self::CanaryRollout, _) => ("+25 Gold", "+25材料离开"),

            (Self::OutsourcingContract, 0) => (
                "-65 Gold (or +20% Debt), recruit/upgrade Intern",
                "65材料(不足+20%债), 招募/升级实习生",
            ),
            (Self::OutsourcingContract, 1) => (
                "Perm +12% ASPD/SPD, Max HP -10%",
                "永久+12%攻速移速, 最大生命-10%",
            ),
            (Self::OutsourcingContract, _) => ("+10 Shield", "+10蓝盾离开"),

            (Self::DebtSecuritization, 0) => (
                "+28 Gold per 10% Debt, Auditor ambush",
                "每10%债换+28材料, 下房审计官来袭",
            ),
            (Self::DebtSecuritization, 1) => (
                "-50 Gold: -30% Debt & +12 Max Shield",
                "50材料: -30%债 +12最大蓝盾",
            ),
            (Self::DebtSecuritization, _) => ("+20 Gold", "+20材料离开"),

            (Self::ShadowSpecReview, 0) => (
                "Upgrade all T1 items to random T2",
                "全部T1道具原位升级为随机T2",
            ),
            (Self::ShadowSpecReview, 1) => (
                "Reveal entire floor map + 1 Blueprint",
                "点亮本层全图含密室 +1蓝图碎片",
            ),
            (Self::ShadowSpecReview, _) => ("+25 Gold", "+25材料离开"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkOrderState {
    pub active: bool,
    pub resolved: bool,
    pub room_id: u8,
    pub kind: WorkOrderKind,
    pub x: Fixed,
    pub y: Fixed,
    pub poached_elites: u8,
    pub canary_mode: u8,
}

impl Sim {
    /// Reset per-floor Work Order state and deterministically select this floor's
    /// `WorkOrderKind` using a private local `Rng` (never consumes `self.rng` / `self.meta_rng`).
    pub(crate) fn prepare_floor_work_order(&mut self, floor: u8, lap: u8) {
        self.work_order = WorkOrderState::default();
        if self.sandbox.active {
            return;
        }
        let mut rng =
            Rng::new(self.config.seed ^ WORK_ORDER_SALT ^ (u64::from(floor) << 8) ^ u64::from(lap));
        let idx = rng.below(WorkOrderKind::ALL.len() as u32) as usize;
        self.work_order.kind = WorkOrderKind::ALL[idx];
    }

    /// Activate the floor's Work Order beacon on clearing the 1st eligible combat room
    /// (non-Atrium, non-Vault, non-Boss), safely avoiding `EliteTrial` pedestals and
    /// north-wall `BlackMarketRift` anchors (`>= 64u` clearance).
    pub(crate) fn try_activate_work_order(&mut self, ri: usize) {
        if !self.tower.active
            || self.sandbox.active
            || self.work_order.active
            || self.work_order.resolved
            || ri >= usize::from(self.tower.room_count)
        {
            return;
        }
        let room = self.tower.rooms[ri];
        if !matches!(
            room.kind,
            RoomKind::CombatPantry
                | RoomKind::CombatCubicles
                | RoomKind::CombatMeeting
                | RoomKind::ServerRack
                | RoomKind::EliteTrial
        ) {
            return;
        }
        let (wx, wy) = self.pick_work_order_beacon_pos(room);
        self.work_order.active = true;
        self.work_order.room_id = room.id;
        self.work_order.x = wx;
        self.work_order.y = wy;
    }

    fn work_order_spot_valid(&self, room: RoomDef, x: Fixed, y: Fixed, strict_props: bool) -> bool {
        let (c, r) = TowerState::world_to_tile(x, y);
        let in_interior = c > usize::from(room.x0)
            && c + 1 < usize::from(room.x0 + room.w)
            && r > usize::from(room.y0)
            && r + 1 < usize::from(room.y0 + room.h);
        if !in_interior
            || self.tower.tile(c, r) != TileKind::Floor
            || !self.tower.fits(x, y, Fixed::from_int(16), Mobility::Ground)
        {
            return false;
        }
        // Avoid room center (EliteTrial pedestal spot) and north wall BlackMarketRift spot.
        let (rcx, rcy) = room.center_world();
        let rift_y = Fixed::from_int((i32::from(room.y0) + 1) * TOWER_TILE + 44);
        if dist(x, y, rcx, rcy) < WORK_ORDER_CLEARANCE
            || dist(x, y, rcx, rift_y) < WORK_ORDER_CLEARANCE
        {
            return false;
        }
        if self.tower.black_market_rift_spawned
            && dist(
                x,
                y,
                self.tower.black_market_rift_x,
                self.tower.black_market_rift_y,
            ) < WORK_ORDER_CLEARANCE
        {
            return false;
        }
        for ped in &self.world_props.pedestals {
            if ped.active && dist(x, y, ped.x, ped.y) < WORK_ORDER_CLEARANCE {
                return false;
            }
        }
        for prop in &self.world_props.props {
            if !prop.active {
                continue;
            }
            let is_interact = matches!(
                prop.kind,
                PropKind::GlitchRift
                    | PropKind::Shopkeeper
                    | PropKind::VendingShredder
                    | PropKind::PerformanceRoulette
                    | PropKind::RefactorTerminal
                    | PropKind::InternDesk
                    | PropKind::ElevatorPortal
            );
            if is_interact && dist(x, y, prop.x, prop.y) < WORK_ORDER_CLEARANCE {
                return false;
            }
            if strict_props
                && prop.blocks_actor()
                && dist(x, y, prop.x, prop.y) < prop.radius + Fixed::from_int(20)
            {
                return false;
            }
        }
        true
    }

    fn pick_work_order_beacon_pos(&self, room: RoomDef) -> (Fixed, Fixed) {
        let (rcx, rcy) = room.center_world();
        let preferred = [
            (rcx - Fixed::from_int(96), rcy + Fixed::from_int(48)),
            (rcx + Fixed::from_int(96), rcy + Fixed::from_int(48)),
            (rcx, rcy + Fixed::from_int(88)),
        ];
        for &(cx, cy) in &preferred {
            if self.work_order_spot_valid(room, cx, cy, true) {
                return (cx, cy);
            }
        }
        // Fallback pass 1: interior floor tile clearing all pedestals/rifts/facilities + blocking props.
        for strict in [true, false] {
            for r in room.y0 + 1..room.y0 + room.h - 1 {
                for c in room.x0 + 1..room.x0 + room.w - 1 {
                    let x = Fixed::from_int(i32::from(c) * TOWER_TILE + TOWER_TILE / 2);
                    let y = Fixed::from_int(i32::from(r) * TOWER_TILE + TOWER_TILE / 2);
                    if self.work_order_spot_valid(room, x, y, strict) {
                        return (x, y);
                    }
                }
            }
        }
        // Ultimate fallback: interior walkable floor maximizing clearance from center/pedestals/rifts.
        let rift_y = Fixed::from_int((i32::from(room.y0) + 1) * TOWER_TILE + 44);
        let mut best = (rcx, rcy);
        let mut best_min_d = Fixed::ZERO;
        for r in room.y0 + 1..room.y0 + room.h - 1 {
            for c in room.x0 + 1..room.x0 + room.w - 1 {
                if self.tower.tile(usize::from(c), usize::from(r)) != TileKind::Floor {
                    continue;
                }
                let x = Fixed::from_int(i32::from(c) * TOWER_TILE + TOWER_TILE / 2);
                let y = Fixed::from_int(i32::from(r) * TOWER_TILE + TOWER_TILE / 2);
                let mut min_d = dist(x, y, rcx, rcy).min(dist(x, y, rcx, rift_y));
                for ped in &self.world_props.pedestals {
                    if ped.active {
                        min_d = min_d.min(dist(x, y, ped.x, ped.y));
                    }
                }
                if min_d > best_min_d {
                    best_min_d = min_d;
                    best = (x, y);
                }
            }
        }
        best
    }

    /// True while the player stands near an active, unresolved Work Order beacon
    /// in a cleared Tower room with no live enemies.
    pub fn near_work_order(&self) -> bool {
        if !self.tower.active
            || self.sandbox.active
            || self.phase != Phase::Arena
            || !self.work_order.active
            || self.work_order.resolved
            || self.tower.active_combat_room.is_some()
            || self.enemies.iter().any(|e| e.alive)
        {
            return false;
        }
        dist(
            self.player.x,
            self.player.y,
            self.work_order.x,
            self.work_order.y,
        ) <= WORK_ORDER_INTERACT_RADIUS
    }

    /// True when the Work Order choice modal may be opened from the ground beacon.
    pub fn open_work_order(&self) -> bool {
        self.near_work_order()
    }

    /// Whether option `0..=2` of the active Work Order is currently selectable.
    pub fn work_order_option_enabled(&self, option: u8) -> bool {
        if !self.work_order.active || self.work_order.resolved || option > 2 {
            return false;
        }
        match (self.work_order.kind, option) {
            (WorkOrderKind::HrInterview, 0) => self.refactor_candidate().is_some(),
            (WorkOrderKind::HrInterview, 1) => self.debt.pct < 100,
            (WorkOrderKind::OutsourcingContract, 0) => {
                self.player.materials >= 65 || self.debt.pct < 100
            }
            (WorkOrderKind::DebtSecuritization, 0) => self.debt.pct >= 20,
            (WorkOrderKind::DebtSecuritization, 1) => {
                self.player.materials >= 50 && self.debt.pct > 0
            }
            (WorkOrderKind::ShadowSpecReview, 0) => self.items.iter().any(|it| it.tier == 1),
            _ => true,
        }
    }

    /// Pick an eligible item from `pool` (or Core+RuleBreaker when `pool == None`)
    /// using ONLY private `rng` (never touches `self.rng` / `self.meta_rng`).
    fn work_order_pick_item(&self, rng: &mut Rng, pool: Option<ItemPool>) -> ItemId {
        let eligible = |id: ItemId| -> bool {
            if id == ItemId::Disclaimer || RETIRED_ITEMS.contains(&id) {
                return false;
            }
            let p = item_pool(id);
            let pool_ok = match pool {
                Some(want) => p == want,
                None => matches!(p, ItemPool::CoreUtility | ItemPool::RuleBreaker),
            };
            pool_ok
                && match id.def().owner {
                    Some(o) => o == self.config.character,
                    None => true,
                }
        };
        let mut count = 0u32;
        for id in ItemId::ALL {
            if eligible(id) {
                count += 1;
            }
        }
        if count == 0 {
            return ItemId::LifeStone;
        }
        let mut pick = rng.below(count);
        for id in ItemId::ALL {
            if !eligible(id) {
                continue;
            }
            if pick == 0 {
                return id;
            }
            pick -= 1;
        }
        ItemId::LifeStone
    }

    /// Atomic in-place +1 tier weapon upgrade using private `rng` (zero `self.rng` use).
    fn work_order_upgrade_weapon(&mut self, rng: &mut Rng) -> bool {
        self.normalize_ring_slots();
        let mut eligible = [0usize; MAX_WEAPONS];
        let mut n = 0usize;
        for (i, w) in self.weapons.iter().enumerate() {
            if w.tier < 4 && n < eligible.len() {
                eligible[n] = i;
                n += 1;
            }
        }
        if n == 0 {
            return false;
        }
        let mut idx = eligible[rng.below(n as u32) as usize];
        let def = self.weapons[idx].def;
        let mut tier = (self.weapons[idx].tier + 1).min(4);
        self.weapons[idx].tier = tier;
        self.weapons[idx].cooldown_total =
            def.def().cooldown[(tier.saturating_sub(1) as usize).min(3)];
        self.meta.record_weapon(def, tier);
        self.emit(SimEvent::WeaponMerged { weapon: def, tier });

        while tier < 4 {
            let Some(other) = self
                .weapons
                .iter()
                .enumerate()
                .position(|(i, w)| i != idx && w.def == def && w.tier == tier)
            else {
                break;
            };
            let other_slot = usize::from(self.weapons[other].ring_slot);
            let keep_slot = usize::from(self.weapons[idx].ring_slot);
            let (t, e) = self.damage_ledger.take_slot(other_slot);
            self.damage_ledger.fold_into(keep_slot, t, e);
            let last = self.weapons.len() - 1;
            self.weapons.swap_remove(other);
            if idx == last {
                idx = other;
            }
            tier = (tier + 1).min(4);
            self.weapons[idx].tier = tier;
            self.weapons[idx].cooldown_total =
                def.def().cooldown[(tier.saturating_sub(1) as usize).min(3)];
            self.meta.record_weapon(def, tier);
            self.emit(SimEvent::WeaponMerged { weapon: def, tier });
        }
        self.compile_ring();
        true
    }

    fn work_order_anti_abyss_guard(&mut self) {
        if self.tower.active
            && !self.tower.fits(
                self.player.x,
                self.player.y,
                self.player.radius,
                self.mobility(),
            )
        {
            let (sx, sy) = self.safe_floor_near(
                self.player.x,
                self.player.y,
                self.player.radius,
                self.mobility(),
                false,
            );
            self.player.x = sx;
            self.player.y = sy;
        }
    }

    /// Resolve option `0..=2` of the active floor Work Order using a private
    /// deterministic `Rng` (NEVER touches `self.rng` or `self.meta_rng`).
    pub fn resolve_work_order(&mut self, option: u8) -> bool {
        if !self.work_order_option_enabled(option) {
            return false;
        }
        let kind = self.work_order.kind;
        let floor = self.tower.floor;
        let lap = self.tower.lap;
        let mut rng = Rng::new(
            self.config.seed
                ^ WORK_ORDER_RESOLVE_SALT
                ^ (u64::from(floor) << 8)
                ^ (u64::from(lap) << 4)
                ^ u64::from(option),
        );

        match (kind, option) {
            // 0. HR Interview Room
            (WorkOrderKind::HrInterview, 0) => {
                let Some((item_idx, _, _)) = self.refactor_candidate() else {
                    return false;
                };
                self.remove_item(item_idx);
                self.recompute_stats();
                self.work_order_anti_abyss_guard();
                let cur_debt = self.debt.pct;
                self.reduce_tech_debt(cur_debt);
                self.gain_materials(90 + i32::from(floor) * 25);
            }
            (WorkOrderKind::HrInterview, 1) => {
                self.add_tech_debt(35, true);
                let item_id = self.work_order_pick_item(&mut rng, Some(ItemPool::RuleBreaker));
                let tier = if floor >= 3 || rng.below(3) == 0 {
                    4
                } else {
                    3
                };
                self.grant_crate(item_id, tier);
            }
            (WorkOrderKind::HrInterview, _) => {
                let heal = (self.player.max_hp * Fixed::from_ratio(15, 100)).max(Fixed::ONE);
                self.heal_player(heal);
            }

            // 1. Dual Director Poach
            (WorkOrderKind::DualDirectorPoach, 0) => {
                let mw = MiddlewareId::ALL[rng.below(MiddlewareId::COUNT as u32) as usize];
                let tier = (floor + 1).clamp(2, 4);
                if !self.grant_middleware(mw, tier) {
                    self.spawn_pedestal(
                        OfferKind::Middleware(mw, tier),
                        self.work_order.x,
                        self.work_order.y,
                        0,
                        self.work_order.room_id,
                        false,
                        false,
                    );
                }
                self.work_order.poached_elites = self.work_order.poached_elites.saturating_add(2);
            }
            (WorkOrderKind::DualDirectorPoach, 1) => {
                if !self.work_order_upgrade_weapon(&mut rng) {
                    self.upgrade_bonus[Stat::Damage as usize] += 14;
                    self.recompute_stats();
                }
                self.gain_materials(60);
                self.work_order.poached_elites = self.work_order.poached_elites.saturating_add(2);
            }
            (WorkOrderKind::DualDirectorPoach, _) => {
                self.add_shield(Fixed::from_int(12));
            }

            // 2. Canary Rollout Switch
            (WorkOrderKind::CanaryRollout, 0) => {
                self.work_order.canary_mode = 1;
                let mid = HotfixMacroId::ALL[rng.below(HotfixMacroId::COUNT as u32) as usize];
                self.grant_hotfix_macro(mid);
                self.emit(SimEvent::MacroGained { macro_id: mid });
            }
            (WorkOrderKind::CanaryRollout, 1) => {
                let heal = (self.player.max_hp * Fixed::from_ratio(60, 100)).max(Fixed::ONE);
                self.heal_player(heal);
                self.player.shield = self.player.max_shield;
                self.work_order.canary_mode = 2;
            }
            (WorkOrderKind::CanaryRollout, _) => {
                self.gain_materials(25);
            }

            // 3. Outsourcing Contract
            (WorkOrderKind::OutsourcingContract, 0) => {
                if self.player.materials >= 65 {
                    self.spend_materials(65);
                } else {
                    self.add_tech_debt(20, true);
                }
                if !self.intern.active {
                    let (sx, sy) = self.safe_floor_near(
                        self.player.x,
                        self.player.y + Fixed::from_int(32),
                        Fixed::from_int(14),
                        Mobility::Ground,
                        false,
                    );
                    let max_hp = intern_max_hp(1);
                    self.intern = InternAlly {
                        active: true,
                        x: sx,
                        y: sy,
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        facing: Fixed::ZERO,
                        hp: max_hp,
                        max_hp,
                        level: 1,
                        rooms_cleared: 0,
                        shoot_cd: Fixed::from_ratio(3, 10),
                        hurt_cd: Fixed::ONE,
                        graduated: false,
                    };
                    self.emit(SimEvent::InternEvent {
                        kind: InternEventKind::Recruited,
                        x: sx,
                        y: sy,
                        level: 1,
                    });
                } else if self.intern.level < 3 {
                    let next_lv = (self.intern.level + 1).min(3);
                    let max_hp = intern_max_hp(next_lv);
                    self.intern.level = next_lv;
                    self.intern.max_hp = max_hp;
                    self.intern.hp = max_hp;
                    self.intern.graduated = false;
                    self.emit(SimEvent::InternEvent {
                        kind: InternEventKind::Promoted,
                        x: self.intern.x,
                        y: self.intern.y,
                        level: next_lv,
                    });
                } else {
                    self.intern.hp = self.intern.max_hp;
                    self.upgrade_bonus[Stat::AttackSpeed as usize] += 15;
                    self.recompute_stats();
                }
            }
            (WorkOrderKind::OutsourcingContract, 1) => {
                let cur_max = self.stat(Stat::MaxHp);
                if cur_max > 10 {
                    let cut = (cur_max / 10).max(1).min(cur_max - 10);
                    self.upgrade_bonus[Stat::MaxHp as usize] -= cut;
                }
                self.upgrade_bonus[Stat::AttackSpeed as usize] += 12;
                self.upgrade_bonus[Stat::Speed as usize] += 12;
                self.recompute_stats();
            }
            (WorkOrderKind::OutsourcingContract, _) => {
                self.add_shield(Fixed::from_int(10));
            }

            // 4. Debt Securitization
            (WorkOrderKind::DebtSecuritization, 0) => {
                let bundles = i32::from(self.debt.pct / 10);
                self.gain_materials(bundles * 28);
                self.pending_code_auditor = true;
            }
            (WorkOrderKind::DebtSecuritization, 1) => {
                self.spend_materials(50);
                self.reduce_tech_debt(30);
                self.extra_shield_bonus += Fixed::from_int(12);
                self.recompute_stats();
                self.add_shield(Fixed::from_int(12));
            }
            (WorkOrderKind::DebtSecuritization, _) => {
                self.gain_materials(20);
            }

            // 5. Shadow Spec Review
            (WorkOrderKind::ShadowSpecReview, 0) => {
                for idx in 0..self.items.len() {
                    if self.items[idx].tier != 1 {
                        continue;
                    }
                    let old_id = self.items[idx].def;
                    if old_id.def().effects.contains(&ItemEffect::Revive) {
                        self.player.revives = self.player.revives.saturating_sub(1);
                    }
                    let new_id = self.work_order_pick_item(&mut rng, None);
                    self.items[idx].def = new_id;
                    self.items[idx].tier = 2;
                    if new_id.def().effects.contains(&ItemEffect::Revive) {
                        self.player.revives = self.player.revives.saturating_add(1);
                    }
                    self.meta.record_item(new_id, 2);
                }
                self.recompute_stats();
                self.work_order_anti_abyss_guard();
            }
            (WorkOrderKind::ShadowSpecReview, 1) => {
                let rc = usize::from(self.tower.room_count).min(MAX_ROOMS);
                for r in &mut self.tower.rooms[..rc] {
                    if r.active {
                        r.discovered = true;
                    }
                }
                self.tower.survey.secret_hint = true;
                self.gain_blueprint_frags(1);
            }
            (WorkOrderKind::ShadowSpecReview, _) => {
                self.gain_materials(25);
            }
        }

        self.work_order.resolved = true;
        self.work_order.active = false;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{CharacterId, EnemyId, WeaponId};
    use crate::sim::{FIXED_DT, MoveInput, RunConfig, RunMode};

    fn tower_sim(seed: u64, floor: u8) -> Sim {
        let mut s = Sim::new_with_mode(
            RunConfig {
                character: CharacterId::Allrounder,
                weapon: WeaponId::Missile,
                danger: 0,
                seed,
            },
            RunMode::Tower,
        );
        if floor > 1 {
            s.enter_tower_floor(floor, 0);
        }
        s
    }

    fn combat_room_indices(sim: &Sim) -> Vec<usize> {
        (0..usize::from(sim.tower.room_count))
            .filter(|&i| {
                matches!(
                    sim.tower.rooms[i].kind,
                    RoomKind::CombatPantry
                        | RoomKind::CombatCubicles
                        | RoomKind::CombatMeeting
                        | RoomKind::ServerRack
                        | RoomKind::EliteTrial
                )
            })
            .collect()
    }

    fn clear_room(sim: &mut Sim, ri: usize) {
        let (cx, cy) = sim.tower.rooms[ri].center_world();
        sim.player.x = cx;
        sim.player.y = cy;
        let idle = MoveInput {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
        };
        sim.step(FIXED_DT, idle);
        sim.tower.rooms[ri].combat_waves_left = 0;
        sim.enemies.clear();
        sim.step(FIXED_DT, idle);
    }

    #[test]
    fn floor_work_order_activates_on_first_combat_room_and_avoids_pedestals_and_rifts() {
        for seed in 1u64..=12 {
            let mut sim = tower_sim(seed, 2);
            sim.debt.pct = 75; // Triggers BlackMarketRift on 1st cleared room!
            let elite_ri = (0..usize::from(sim.tower.room_count))
                .find(|&i| sim.tower.rooms[i].kind == RoomKind::EliteTrial)
                .expect("2F has an EliteTrial room");
            let rng_before_clear_wo_check = sim.work_order.kind;
            assert!(!sim.work_order.active);

            clear_room(&mut sim, elite_ri);

            assert!(
                sim.work_order.active,
                "seed {seed}: beacon must activate on 1st cleared combat room"
            );
            assert_eq!(sim.work_order.kind, rng_before_clear_wo_check);
            assert_eq!(sim.work_order.room_id, elite_ri as u8);

            let room = sim.tower.rooms[elite_ri];
            let (rcx, rcy) = room.center_world();
            let rift_y = Fixed::from_int((i32::from(room.y0) + 1) * TOWER_TILE + 44);
            let (wx, wy) = (sim.work_order.x, sim.work_order.y);

            assert!(
                dist(wx, wy, rcx, rcy) >= WORK_ORDER_CLEARANCE,
                "seed {seed}: beacon must clear EliteTrial center pedestal by >= 64u"
            );
            assert!(
                dist(wx, wy, rcx, rift_y) >= WORK_ORDER_CLEARANCE,
                "seed {seed}: beacon must clear north-wall BlackMarketRift by >= 64u"
            );
            for ped in &sim.world_props.pedestals {
                if ped.active {
                    assert!(
                        dist(wx, wy, ped.x, ped.y) >= WORK_ORDER_CLEARANCE,
                        "seed {seed}: beacon must clear active pedestal by >= 64u"
                    );
                }
            }
            assert!(
                sim.tower
                    .fits(wx, wy, Fixed::from_int(14), Mobility::Ground),
                "seed {seed}: beacon must sit on walkable floor"
            );

            // Proximity check: far away -> false; standing on beacon -> true.
            sim.player.x = rcx;
            sim.player.y = rcy;
            sim.phase = Phase::Arena;
            assert!(!sim.near_work_order() || dist(rcx, rcy, wx, wy) <= WORK_ORDER_INTERACT_RADIUS);
            sim.player.x = wx;
            sim.player.y = wy;
            assert!(sim.near_work_order());
            assert!(sim.open_work_order());
        }
    }

    #[test]
    fn private_rng_never_consumes_sim_rng_or_meta_rng() {
        let mut sim = tower_sim(77, 2);
        let rooms = combat_room_indices(&sim);
        clear_room(&mut sim, rooms[0]);
        assert!(sim.work_order.active);

        for kind in WorkOrderKind::ALL {
            for opt in 0..=2u8 {
                let mut s = sim.clone();
                s.phase = Phase::Arena;
                s.work_order.kind = kind;
                s.work_order.active = true;
                s.work_order.resolved = false;
                s.debt.pct = 40;
                s.player.materials = 200;
                s.grant_item(ItemId::LifeStone, 1);
                s.blueprint_frags = 0;

                let rng_before = s.rng;
                let meta_rng_before = s.meta_rng;
                assert!(
                    s.work_order_option_enabled(opt),
                    "{kind:?} opt {opt} should be enabled in fixture"
                );
                assert!(s.resolve_work_order(opt), "{kind:?} opt {opt} must resolve");
                assert_eq!(
                    s.rng, rng_before,
                    "{kind:?} opt {opt} must NEVER consume sim.rng"
                );
                assert_eq!(
                    s.meta_rng, meta_rng_before,
                    "{kind:?} opt {opt} must NEVER consume sim.meta_rng"
                );
                assert!(s.work_order.resolved);
                assert!(!s.work_order.active);
            }
        }
    }

    #[test]
    fn all_six_work_orders_option_disable_rules_and_effects() {
        let mut base = tower_sim(19, 2);
        let rooms = combat_room_indices(&base);
        clear_room(&mut base, rooms[0]);
        base.phase = Phase::Arena;

        // 0. HrInterview
        {
            let mut s = base.clone();
            s.work_order.kind = WorkOrderKind::HrInterview;
            s.items.clear();
            assert!(!s.work_order_option_enabled(0));
            s.debt.pct = 100;
            assert!(!s.work_order_option_enabled(1));
            assert!(s.work_order_option_enabled(2));

            // Option 0: clears debt, grants 90 + floor*25 materials, removes 1 non-core item.
            s.debt.pct = 65;
            s.grant_item(ItemId::LifeStone, 1);
            let mat_before = s.player.materials;
            assert!(s.work_order_option_enabled(0));
            assert!(s.resolve_work_order(0));
            assert_eq!(s.debt.pct, 0);
            assert_eq!(s.player.materials, mat_before + 90 + 2 * 25);
            assert!(s.items.is_empty());

            // Option 1: +35% debt + T3/T4 RuleBreaker.
            let mut s1 = base.clone();
            s1.work_order.kind = WorkOrderKind::HrInterview;
            s1.debt.pct = 10;
            assert!(s1.resolve_work_order(1));
            assert_eq!(s1.debt.pct, 45);
            assert!(
                s1.items
                    .iter()
                    .any(|it| it.tier >= 3 && item_pool(it.def) == ItemPool::RuleBreaker)
            );
        }

        // 1. DualDirectorPoach + poached_elites cross-room spawn
        {
            let mut s = base.clone();
            s.work_order.kind = WorkOrderKind::DualDirectorPoach;
            assert!(s.resolve_work_order(0));
            assert_eq!(s.work_order.poached_elites, 2);
            assert!(s.middlewares.iter().any(|m| m.is_some()));

            // Entering next combat room adds 2 extra elites and resets poached_elites to 0!
            let next_ri = rooms[1];
            let (nx, ny) = s.tower.rooms[next_ri].center_world();
            s.player.x = nx;
            s.player.y = ny;
            s.step(
                FIXED_DT,
                MoveInput {
                    x: Fixed::ZERO,
                    y: Fixed::ZERO,
                },
            );
            assert_eq!(s.work_order.poached_elites, 0);
            assert!(s.enemies.iter().filter(|e| e.elite).count() >= 2);

            // Option 1: weapon upgrade (or +14% DMG fallback if all T4) + 60 gold.
            let mut s1 = base.clone();
            s1.work_order.kind = WorkOrderKind::DualDirectorPoach;
            s1.weapons[0].tier = 4;
            let dmg_before = s1.upgrade_bonus[Stat::Damage as usize];
            let mat_before = s1.player.materials;
            assert!(s1.resolve_work_order(1));
            assert_eq!(s1.upgrade_bonus[Stat::Damage as usize], dmg_before + 14);
            assert_eq!(s1.player.materials, mat_before + 60);
            assert_eq!(s1.work_order.poached_elites, 2);
        }

        // 2. CanaryRollout + floor DMG +20% / rollback -20% drops / floor reset
        {
            let mut s = base.clone();
            s.work_order.kind = WorkOrderKind::CanaryRollout;
            s.active.macro_slot = None;
            let dmg_before = s.effective_weapon_stats(WeaponId::Missile, 1).dmg_per_hit;
            assert!(s.resolve_work_order(0));
            assert_eq!(s.work_order.canary_mode, 1);
            assert!(s.active.macro_slot.is_some());
            let dmg_after = s.effective_weapon_stats(WeaponId::Missile, 1).dmg_per_hit;
            assert!(dmg_after > dmg_before, "canary_mode 1 must grant +20% DMG");

            // Rollback option 1: heal 60% + full shield + canary_mode = 2
            let mut s1 = base.clone();
            s1.work_order.kind = WorkOrderKind::CanaryRollout;
            s1.player.hp = Fixed::ONE;
            s1.player.shield = Fixed::ZERO;
            assert!(s1.resolve_work_order(1));
            assert_eq!(s1.work_order.canary_mode, 2);
            assert!(s1.player.hp > Fixed::ONE);
            assert_eq!(s1.player.shield, s1.player.max_shield);

            // Floor change resets canary_mode & poached_elites cleanly!
            s.enter_tower_floor(3, 0);
            assert_eq!(s.work_order.canary_mode, 0);
            assert_eq!(s.work_order.poached_elites, 0);
            assert!(!s.work_order.active);
            assert!(!s.work_order.resolved);
        }

        // 3. OutsourcingContract
        {
            let mut s = base.clone();
            s.work_order.kind = WorkOrderKind::OutsourcingContract;
            s.player.materials = 0;
            s.debt.pct = 100;
            assert!(!s.work_order_option_enabled(0));

            s.debt.pct = 20;
            assert!(s.work_order_option_enabled(0));
            assert!(s.resolve_work_order(0));
            assert_eq!(s.debt.pct, 40);
            assert!(s.intern.active);
            assert_eq!(s.intern.level, 1);

            // Option 1: +12% ASPD/SPD, Max HP -10% (min 10 HP)
            let mut s1 = base.clone();
            s1.work_order.kind = WorkOrderKind::OutsourcingContract;
            let aspd_before = s1.stat(Stat::AttackSpeed);
            let spd_before = s1.stat(Stat::Speed);
            assert!(s1.resolve_work_order(1));
            assert_eq!(s1.stat(Stat::AttackSpeed), aspd_before + 12);
            assert_eq!(s1.stat(Stat::Speed), spd_before + 12);
            assert!(s1.player.max_hp >= Fixed::from_int(10));
        }

        // 4. DebtSecuritization + pending_code_auditor reuse even at 30% debt
        {
            let mut s = base.clone();
            s.work_order.kind = WorkOrderKind::DebtSecuritization;
            s.debt.pct = 10;
            s.player.materials = 40;
            assert!(!s.work_order_option_enabled(0));
            assert!(!s.work_order_option_enabled(1));

            s.debt.pct = 35;
            let mat_before = s.player.materials;
            assert!(s.work_order_option_enabled(0));
            assert!(s.resolve_work_order(0));
            assert_eq!(s.player.materials, mat_before + 3 * 28);
            assert!(s.pending_code_auditor);

            // Entering next combat room deploys Code Auditor cleanly even below 70% debt!
            let next_ri = rooms[1];
            let (nx, ny) = s.tower.rooms[next_ri].center_world();
            s.player.x = nx;
            s.player.y = ny;
            s.step(
                FIXED_DT,
                MoveInput {
                    x: Fixed::ZERO,
                    y: Fixed::ZERO,
                },
            );
            assert!(!s.pending_code_auditor);
            assert!(
                s.enemies
                    .iter()
                    .any(|e| e.alive && e.elite && e.kind == EnemyId::Wraith),
                "DebtSecuritization opt 0 must trigger Code Auditor ambush in next combat room"
            );

            // Option 1: -50 materials, -30% debt, +12 max shield.
            let mut s1 = base.clone();
            s1.work_order.kind = WorkOrderKind::DebtSecuritization;
            s1.debt.pct = 45;
            s1.player.materials = 60;
            let max_sh_before = s1.player.max_shield;
            assert!(s1.resolve_work_order(1));
            assert_eq!(s1.player.materials, 10);
            assert_eq!(s1.debt.pct, 15);
            assert_eq!(s1.player.max_shield, max_sh_before + Fixed::from_int(12));
        }

        // 5. ShadowSpecReview
        {
            let mut s = base.clone();
            s.work_order.kind = WorkOrderKind::ShadowSpecReview;
            s.items.clear();
            assert!(!s.work_order_option_enabled(0));

            s.grant_item(ItemId::LifeStone, 1);
            s.grant_item(ItemId::ArmorRing, 1);
            s.grant_item(ItemId::CritRing, 3);
            assert!(s.work_order_option_enabled(0));
            assert!(s.resolve_work_order(0));
            assert_eq!(s.items.iter().filter(|it| it.tier == 1).count(), 0);
            assert_eq!(s.items.iter().filter(|it| it.tier == 2).count(), 2);
            assert_eq!(s.items.iter().filter(|it| it.tier == 3).count(), 1);

            // Option 1: reveals entire floor map + blueprint frag +1.
            let mut s1 = base.clone();
            s1.work_order.kind = WorkOrderKind::ShadowSpecReview;
            let frags_before = s1.blueprint_frags;
            assert!(s1.resolve_work_order(1));
            let rc = usize::from(s1.tower.room_count);
            assert!(
                s1.tower.rooms[..rc]
                    .iter()
                    .filter(|r| r.active)
                    .all(|r| r.discovered),
                "ShadowSpecReview opt 1 must reveal all rooms on the floor"
            );
            assert!(s1.tower.survey.secret_hint);
            assert_eq!(s1.blueprint_frags, frags_before + 1);
        }
    }
}
