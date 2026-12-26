//! 12 corporate 6-Ring build archetypes (pure integer, zero float).

use mirui::types::Fixed;

use crate::data::{
    ActiveArtifactId, HotfixMacroId, ItemId, MiddlewareId, Stat, TransformTag, WeaponKind,
    WeaponTag,
};

use super::Sim;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum RingArchetype {
    #[default]
    StandardPipeline = 0,
    MicroserviceAvalanche = 1,
    InfiniteRecursion = 2,
    DropDbNuke = 3,
    RedHotLeverage = 4,
    MeleeDownsize = 5,
    KpiVolley = 6,
    TriPhaseAlchemist = 7,
    VoidConsumer = 8,
    Overclock996 = 9,
    SlackPerpetual = 10,
    InternOutsourcing = 11,
}

impl RingArchetype {
    pub const ALL: [Self; 12] = [
        Self::StandardPipeline,
        Self::MicroserviceAvalanche,
        Self::InfiniteRecursion,
        Self::DropDbNuke,
        Self::RedHotLeverage,
        Self::MeleeDownsize,
        Self::KpiVolley,
        Self::TriPhaseAlchemist,
        Self::VoidConsumer,
        Self::Overclock996,
        Self::SlackPerpetual,
        Self::InternOutsourcing,
    ];

    /// `(en, zh)` display name for HUD badges, Codex/Sandbox, Results and Receipt PNG.
    pub const fn name(self) -> (&'static str, &'static str) {
        match self {
            Self::StandardPipeline => ("Standard Pipeline", "标准流水线"),
            Self::MicroserviceAvalanche => ("Microservice Avalanche", "微服务雪崩流"),
            Self::InfiniteRecursion => ("Infinite Recursion", "全栈无限递归流"),
            Self::DropDbNuke => ("Drop-DB Nuke", "删库跑路核爆流"),
            Self::RedHotLeverage => ("Red-Hot Leverage", "红温杠杆狂暴流"),
            Self::MeleeDownsize => ("Melee Downsize", "近战连打裁员流"),
            Self::KpiVolley => ("KPI Volley", "箭雨KPI穿刺流"),
            Self::TriPhaseAlchemist => ("Tri-Phase Alchemist", "三相元素炼金流"),
            Self::VoidConsumer => ("Void Consumer", "虚空吞噬黑洞流"),
            Self::Overclock996 => ("996 Overclock", "996极速过载流"),
            Self::SlackPerpetual => ("Slack Perpetual", "摸鱼护盾永动流"),
            Self::InternOutsourcing => ("Intern Outsourcing", "实习生外包人海流"),
        }
    }
}

impl Sim {
    /// Classify the current 6-Ring loadout into one of 12 corporate archetypes
    /// using deterministic priority 1..=12 (pure integer / `Fixed`, zero float).
    pub fn ring_archetype(&self) -> RingArchetype {
        // 1. DropDbNuke: DropDb item, OOM Supernova fusion, or 2+ explosive weapons.
        let explosive_weapons = self
            .weapons
            .iter()
            .filter(|w| w.def.def().tags.contains(&WeaponTag::Explosive))
            .count();
        if self.items.iter().any(|it| it.def == ItemId::DropDb)
            || self.oom_fusions_count > 0
            || explosive_weapons >= 2
        {
            return RingArchetype::DropDbNuke;
        }

        // 2. VoidConsumer: VoidKernel 3-piece transformation or VoidProjector artifact.
        if self.has_transformation(TransformTag::VoidKernel)
            || self.active.artifact == Some(ActiveArtifactId::VoidProjector)
        {
            return RingArchetype::VoidConsumer;
        }

        // 3. TriPhaseAlchemist: ElementalAlch transformation or >= 2 distinct element kinds on the 6-Ring.
        let mut elem_mask = 0u8;
        for w in &self.weapons {
            let def = w.def.def();
            if def.burn > Fixed::ZERO || def.tags.contains(&WeaponTag::Fire) {
                elem_mask |= 1 << 0;
            }
            if def.chill > Fixed::ZERO || def.tags.contains(&WeaponTag::Ice) {
                elem_mask |= 1 << 1;
            }
            if def.chain > 0 || def.tags.contains(&WeaponTag::Lightning) {
                elem_mask |= 1 << 2;
            }
        }
        for m in self.middlewares.iter().flatten() {
            match m.id {
                MiddlewareId::FlameBarrel => elem_mask |= 1 << 0,
                MiddlewareId::CryoPipe => elem_mask |= 1 << 1,
                MiddlewareId::PointerBus => elem_mask |= 1 << 2,
                MiddlewareId::EspressoPump => elem_mask |= 1 << 3,
                _ => {}
            }
        }
        if self.has_transformation(TransformTag::ElementalAlch) || elem_mask.count_ones() >= 2 {
            return RingArchetype::TriPhaseAlchemist;
        }

        // 4 & 5. InfiniteRecursion vs MicroserviceAvalanche:
        // Note `compile_ring()` sets `ring_closed_loop = ring_link_count >= 4`, so we check
        // recursive/fork/loop middlewares first (priority 4 beats 5), then closed-loop with
        // >= 2 non-recursive middlewares (priority 5), then pure link-count >= 4 chains (priority 4).
        let mw_count = self.middlewares.iter().flatten().count();
        let has_recurse_mw = self.middlewares.iter().flatten().any(|m| {
            matches!(
                m.id,
                MiddlewareId::RecurseProxy
                    | MiddlewareId::ForkThread
                    | MiddlewareId::EventLoop
                    | MiddlewareId::MirrorProxy
                    | MiddlewareId::QuantumSync
            )
        });
        if mw_count >= 2 && has_recurse_mw {
            return RingArchetype::InfiniteRecursion;
        }
        if self.ring_closed_loop && mw_count >= 2 {
            return RingArchetype::MicroserviceAvalanche;
        }
        if self.ring_link_count >= 4 {
            return RingArchetype::InfiniteRecursion;
        }

        // 6. RedHotLeverage: debt >= 60%, peak debt >= 75%, or CapitalDebt transformation.
        if self.debt.pct >= 60
            || self.peak_debt() >= 75
            || self.has_transformation(TransformTag::CapitalDebt)
        {
            return RingArchetype::RedHotLeverage;
        }

        // 7. Overclock996: CrunchOverdrive transformation or effective attack speed bonus >= 45.
        if self.has_transformation(TransformTag::CrunchOverdrive)
            || self.stat(Stat::AttackSpeed) >= 45
        {
            return RingArchetype::Overclock996;
        }

        // 8. InternOutsourcing: active InternAlly or summon/turret artifact/macro/turrets.
        if self.intern.active
            || self.active.artifact == Some(ActiveArtifactId::DecoyDummy)
            || self.active.macro_slot == Some(HotfixMacroId::DockerComposeUp)
            || self.active.turrets.iter().any(|t| t.active)
        {
            return RingArchetype::InternOutsourcing;
        }

        // 9. SlackPerpetual: max shield >= 24 or SlackHeal transformation.
        if self.player.max_shield >= Fixed::from_int(24)
            || self.has_transformation(TransformTag::SlackHeal)
        {
            return RingArchetype::SlackPerpetual;
        }

        // 10. MeleeDownsize: >= 2 melee weapons and >= 60% melee ratio.
        let total_weapons = self.weapons.len();
        let melee_count = self
            .weapons
            .iter()
            .filter(|w| w.def.def().kind == WeaponKind::Melee)
            .count();
        let ranged_count = total_weapons.saturating_sub(melee_count);
        if melee_count >= 2 && melee_count * 100 >= total_weapons * 60 {
            return RingArchetype::MeleeDownsize;
        }

        // 11. KpiVolley: >= 2 ranged weapons and >= 60% ranged ratio.
        if ranged_count >= 2 && ranged_count * 100 >= total_weapons * 60 {
            return RingArchetype::KpiVolley;
        }

        // 12. StandardPipeline: default fallback.
        RingArchetype::StandardPipeline
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{CharacterId, WeaponId};
    use crate::sim::RunConfig;

    fn fresh_sim(weapon: WeaponId) -> Sim {
        Sim::new(RunConfig {
            character: CharacterId::Allrounder,
            weapon,
            danger: 0,
            seed: 42,
        })
    }

    #[test]
    fn classifies_all_twelve_archetypes_cleanly() {
        // 12. StandardPipeline (single starter weapon, neutral state)
        let base = fresh_sim(WeaponId::ShortClub);
        assert_eq!(base.ring_archetype(), RingArchetype::StandardPipeline);

        // 11. KpiVolley (>= 2 ranged, >= 60%)
        let mut volley = fresh_sim(WeaponId::ShortArrow);
        assert!(volley.grant_weapon(WeaponId::LongArrow, 1));
        assert_eq!(volley.ring_archetype(), RingArchetype::KpiVolley);

        // 10. MeleeDownsize (>= 2 melee, >= 60%)
        let mut melee = fresh_sim(WeaponId::ShortClub);
        assert!(melee.grant_weapon(WeaponId::Sweep, 1));
        assert_eq!(melee.ring_archetype(), RingArchetype::MeleeDownsize);

        // Mixed 2 melee + 2 ranged (50%/50%) falls through to StandardPipeline
        let mut mixed = fresh_sim(WeaponId::ShortClub);
        assert!(mixed.grant_weapon(WeaponId::Sweep, 1));
        assert!(mixed.grant_weapon(WeaponId::ShortArrow, 1));
        assert!(mixed.grant_weapon(WeaponId::LongArrow, 1));
        assert_eq!(mixed.ring_archetype(), RingArchetype::StandardPipeline);

        // 9. SlackPerpetual (max_shield >= 24 or SlackHeal)
        let mut slack = fresh_sim(WeaponId::ShortClub);
        slack.extra_shield_bonus = Fixed::from_int(4);
        slack.recompute_stats();
        assert_eq!(slack.ring_archetype(), RingArchetype::SlackPerpetual);
        let mut slack_t = fresh_sim(WeaponId::ShortClub);
        slack_t.transformations |= TransformTag::SlackHeal.bit();
        assert_eq!(slack_t.ring_archetype(), RingArchetype::SlackPerpetual);

        // 8. InternOutsourcing (intern.active or DecoyDummy or DockerComposeUp)
        let mut intern = fresh_sim(WeaponId::ShortClub);
        intern.intern.active = true;
        assert_eq!(intern.ring_archetype(), RingArchetype::InternOutsourcing);
        let mut decoy = fresh_sim(WeaponId::ShortClub);
        decoy.equip_active_artifact(ActiveArtifactId::DecoyDummy);
        assert_eq!(decoy.ring_archetype(), RingArchetype::InternOutsourcing);

        // 7. Overclock996 (AttackSpeed >= 45 or CrunchOverdrive)
        let mut fast = fresh_sim(WeaponId::ShortClub);
        fast.upgrade_bonus[Stat::AttackSpeed as usize] = 45;
        fast.recompute_stats();
        assert_eq!(fast.ring_archetype(), RingArchetype::Overclock996);

        // 6. RedHotLeverage (debt >= 60, peak_debt >= 75, or CapitalDebt)
        let mut debt = fresh_sim(WeaponId::ShortClub);
        debt.debt.pct = 60;
        assert_eq!(debt.ring_archetype(), RingArchetype::RedHotLeverage);
        let mut peak = fresh_sim(WeaponId::ShortClub);
        peak.feats.peak_debt = 75;
        assert_eq!(peak.ring_archetype(), RingArchetype::RedHotLeverage);

        // 5. MicroserviceAvalanche (closed loop + >= 2 non-recursive middlewares)
        let mut micro = fresh_sim(WeaponId::ShortClub);
        assert!(micro.grant_weapon(WeaponId::Sweep, 1));
        assert!(micro.grant_weapon(WeaponId::Combo, 1));
        assert!(micro.grant_weapon(WeaponId::Swing, 1));
        assert!(micro.grant_middleware(MiddlewareId::CritCompiler, 2));
        assert!(micro.grant_middleware(MiddlewareId::ShieldProxy, 2));
        assert!(micro.ring_closed_loop);
        assert_eq!(micro.ring_archetype(), RingArchetype::MicroserviceAvalanche);

        // 4. InfiniteRecursion (2+ MW with recursive/fork/loop MW, or 4+ links without 2 non-recurse MW)
        let mut rec = fresh_sim(WeaponId::ShortArrow);
        assert!(rec.grant_middleware(MiddlewareId::RecurseProxy, 2));
        assert!(rec.grant_middleware(MiddlewareId::BountyHook, 2));
        assert_eq!(rec.ring_archetype(), RingArchetype::InfiniteRecursion);

        let mut links_only = fresh_sim(WeaponId::Sweep);
        assert!(links_only.grant_weapon(WeaponId::Combo, 1));
        assert!(links_only.grant_weapon(WeaponId::Swing, 1));
        assert!(links_only.grant_weapon(WeaponId::BalanceBlade, 1));
        assert!(links_only.ring_link_count >= 4);
        assert_eq!(
            links_only.ring_archetype(),
            RingArchetype::InfiniteRecursion
        );

        // 3. TriPhaseAlchemist (ElementalAlch or >= 2 distinct element kinds on 6-Ring)
        let mut alch = fresh_sim(WeaponId::FireArrow);
        assert!(alch.grant_weapon(WeaponId::IceArrow, 1));
        assert_eq!(alch.ring_archetype(), RingArchetype::TriPhaseAlchemist);

        // 2. VoidConsumer (VoidKernel or VoidProjector)
        let mut void_sim = fresh_sim(WeaponId::FireArrow);
        assert!(void_sim.grant_weapon(WeaponId::IceArrow, 1));
        void_sim.equip_active_artifact(ActiveArtifactId::VoidProjector);
        assert_eq!(void_sim.ring_archetype(), RingArchetype::VoidConsumer);

        // 1. DropDbNuke (DropDb, OOM fusion, or 2+ Explosive weapons)
        let mut nuke_item = fresh_sim(WeaponId::ShortClub);
        nuke_item.equip_active_artifact(ActiveArtifactId::VoidProjector);
        nuke_item.grant_item(ItemId::DropDb, 4);
        assert_eq!(nuke_item.ring_archetype(), RingArchetype::DropDbNuke);

        let mut nuke_oom = fresh_sim(WeaponId::ShortClub);
        nuke_oom.oom_fusions_count = 1;
        assert_eq!(nuke_oom.ring_archetype(), RingArchetype::DropDbNuke);

        let mut nuke_wpn = fresh_sim(WeaponId::BurstShell);
        assert!(nuke_wpn.grant_weapon(WeaponId::Burst, 1));
        assert_eq!(nuke_wpn.ring_archetype(), RingArchetype::DropDbNuke);
    }

    #[test]
    fn priority_order_is_strictly_deterministic() {
        let mut sim = fresh_sim(WeaponId::ShortArrow);
        assert!(sim.grant_weapon(WeaponId::LongArrow, 1));
        assert_eq!(sim.ring_archetype(), RingArchetype::KpiVolley);

        // 9 beats 11
        sim.extra_shield_bonus = Fixed::from_int(8);
        sim.recompute_stats();
        assert_eq!(sim.ring_archetype(), RingArchetype::SlackPerpetual);

        // 8 beats 9
        sim.intern.active = true;
        assert_eq!(sim.ring_archetype(), RingArchetype::InternOutsourcing);

        // 7 beats 8
        sim.upgrade_bonus[Stat::AttackSpeed as usize] = 50;
        sim.recompute_stats();
        assert_eq!(sim.ring_archetype(), RingArchetype::Overclock996);

        // 6 beats 7
        sim.debt.pct = 65;
        assert_eq!(sim.ring_archetype(), RingArchetype::RedHotLeverage);

        // 4 beats 6 (and beats 5 even on a closed loop)
        assert!(sim.grant_middleware(MiddlewareId::EventLoop, 2));
        assert!(sim.grant_middleware(MiddlewareId::ShieldProxy, 2));
        assert_eq!(sim.ring_archetype(), RingArchetype::InfiniteRecursion);

        // 3 beats 4
        sim.transformations |= TransformTag::ElementalAlch.bit();
        assert_eq!(sim.ring_archetype(), RingArchetype::TriPhaseAlchemist);

        // 2 beats 3
        sim.transformations |= TransformTag::VoidKernel.bit();
        assert_eq!(sim.ring_archetype(), RingArchetype::VoidConsumer);

        // 1 beats 2
        sim.oom_fusions_count = 1;
        assert_eq!(sim.ring_archetype(), RingArchetype::DropDbNuke);
    }
}
