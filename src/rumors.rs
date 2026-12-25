//! Contextual Office Rumors ("公司传闻"): 12 bite-sized diegetic hints pointing
//! players toward hidden Tower floors, Tainted characters, 6-Ring resonance,
//! 3-piece transformations, OOM resonance, and secret endings without popups.

use mirui::core::i18n::Phrase;

use crate::data::{ItemId, MiddlewareId, TransformTag};
use crate::sim::meta::{
    MetaState, RUMOR_BIT_ANGEL_PANTRY, RUMOR_BIT_BLACK_MARKET, RUMOR_BIT_CLOSED_LOOP,
    RUMOR_BIT_SHOP_ROBBED, RUMOR_BIT_TAINTED_CLOSET, RUMOR_BIT_TRANSFORMED, STAMP_5F_NASDAQ,
    STAMP_404_VOID, STAMP_B2_DROP_DB,
};
use crate::sim::{EndingId, Sim};

pub const RUMOR_COUNT: usize = 12;

#[derive(Clone, Copy, Debug)]
pub struct RumorDef {
    pub id: u8,
    pub text: Phrase,
}

pub const RUMORS: [RumorDef; RUMOR_COUNT] = [
    RumorDef {
        id: 0,
        text: Phrase::new(
            "Rumor: A cracked wall on 3F or 4F hides your overtime alter ego. Blast it open.",
            "传闻：3F 与 4F 有裂缝的墙后藏着加班黑化的自己，炸开试试。",
        ),
    },
    RumorDef {
        id: 1,
        text: Phrase::new(
            "Rumor: Bring 150 funds, beat the Auditor, or run D3+ to ride the 4F rift up to 5F.",
            "传闻：带足 150 经费、打过审计官或选 D3+，4F 裂隙能直通 5F。",
        ),
    },
    RumorDef {
        id: 2,
        text: Phrase::new(
            "Rumor: Breach the 4F secret wall or trigger 2 OOM blasts to collapse the rift to 404.",
            "传闻：4F 炸穿秘墙或单局攒出 2 次 OOM 核爆，裂隙会坍缩成 404 虚空。",
        ),
    },
    RumorDef {
        id: 3,
        text: Phrase::new(
            "Rumor: Clear 4F under 30% debt or with 3 middlewares to dive into B2 Drop DB.",
            "传闻：4F 债务低于 30% 或装满 3 枚中间件，裂隙可下潜 B2 删库跑路。",
        ),
    },
    RumorDef {
        id: 4,
        text: Phrase::new(
            "Rumor: Survive 3s at 100% debt to summon the Ultimate Auditor. Beat him to wipe debt.",
            "传闻：技术债爆仓 100% 撑过 3 秒，终极审计官亲自查账，反杀可平账爆神装。",
        ),
    },
    RumorDef {
        id: 5,
        text: Phrase::new(
            "Rumor: Beat a Boss below 30% debt with zero real HP lost to open Angel Pantry.",
            "传闻：债务低于 30% 且仅靠蓝盾无伤过 Boss，会开门请进天使茶水间三选一。",
        ),
    },
    RumorDef {
        id: 6,
        text: Phrase::new(
            "Rumor: Clearing a room over 70% debt tears open a Black Market rift with T3+ plugins.",
            "传闻：技术债飙过 70% 清房会撕开黑市裂隙，刷出高阶中间件（可赊账）。",
        ),
    },
    RumorDef {
        id: 7,
        text: Phrase::new(
            "Rumor: Link 4 chains across the 6-Ring to trigger Closed Loop (-15% all cooldowns).",
            "传闻：6 环同时连出 4 条传递链会触发闭环超频，全槽冷却直降 15%。",
        ),
    },
    RumorDef {
        id: 8,
        text: Phrase::new(
            "Rumor: Equip 3 distinct pieces of one tag to trigger a 3D mech transformation.",
            "传闻：凑齐 3 件同系标签装备（不重样）会当场 3D 机甲变身，且能多套叠穿。",
        ),
    },
    RumorDef {
        id: 9,
        text: Phrase::new(
            "Rumor: Hold both Memory Leak item and plugin to detonate OOM Supernova at 160 shots.",
            "传闻：同时持有【内存泄漏】道具与中间件，满屏 160 弹即可提前引爆 OOM 核弹。",
        ),
    },
    RumorDef {
        id: 10,
        text: Phrase::new(
            "Rumor: Manually shoot the Atrium Shopkeeper 3 times (or drag Aim stick) for free loot.",
            "传闻：空大厅手动瞄准朝店主连开三枪（手机拖瞄准摇杆），货白拿但法务堵门。",
        ),
    },
    RumorDef {
        id: 11,
        text: Phrase::new(
            "Rumor: Clear 4F while keeping debt under 30% all run for the Zen Slacker ending.",
            "传闻：全程把债务压在 30% 以下通关 4F，可解锁传说中的“禅系摆烂王”结局。",
        ),
    },
];

/// Whether the player has already discovered/solved rumor `id` in their profile.
pub fn solved(meta: &MetaState, id: u8) -> bool {
    match id {
        0 => (meta.rumors_mask & RUMOR_BIT_TAINTED_CLOSET) != 0,
        1 => meta.char_stamps.iter().any(|&s| (s & STAMP_5F_NASDAQ) != 0),
        2 => meta.char_stamps.iter().any(|&s| (s & STAMP_404_VOID) != 0),
        3 => meta
            .char_stamps
            .iter()
            .any(|&s| (s & STAMP_B2_DROP_DB) != 0),
        4 => meta.collectors_slain_total > 0 || meta.item_discovered(ItemId::Disclaimer),
        5 => (meta.rumors_mask & RUMOR_BIT_ANGEL_PANTRY) != 0,
        6 => (meta.rumors_mask & RUMOR_BIT_BLACK_MARKET) != 0 || meta.max_debt_survived >= 70,
        7 => (meta.rumors_mask & RUMOR_BIT_CLOSED_LOOP) != 0,
        8 => (meta.rumors_mask & RUMOR_BIT_TRANSFORMED) != 0,
        9 => meta.oom_fusions_total > 0,
        10 => (meta.rumors_mask & RUMOR_BIT_SHOP_ROBBED) != 0,
        11 => meta.has_ending(EndingId::ZenSlacker),
        _ => true,
    }
}

/// Number of solved rumors (`0..=12`).
pub fn count_solved(meta: &MetaState) -> usize {
    (0..RUMOR_COUNT as u8)
        .filter(|&id| solved(meta, id))
        .count()
}

/// Look up rumor text by id.
pub fn rumor_phrase(id: u8) -> Option<Phrase> {
    RUMORS.get(usize::from(id)).map(|r| r.text)
}

/// Map one of the 3 signature Records ending seals to its guiding rumor.
pub fn rumor_for_ending(ending: EndingId) -> Option<Phrase> {
    let id = match ending {
        EndingId::HostileTakeover => 1,
        EndingId::DropDbEscape => 3,
        EndingId::InfiniteLap => 2,
        EndingId::ZenSlacker => 11,
        _ => return None,
    };
    rumor_phrase(id)
}

/// Pick the most contextually relevant unsolved rumor for a finished run
/// (returns `None` once all 12 rumors are solved).
pub fn pick_rumor(meta: &MetaState, sim: Option<&Sim>, salt: u64) -> Option<u8> {
    let mut best_id: Option<u8> = None;
    let mut best_score: i32 = -1;

    for r in &RUMORS {
        if solved(meta, r.id) {
            continue;
        }
        let mut score: i32 = 10;
        if let Some(s) = sim {
            let mw_count = s.middlewares.iter().flatten().count();
            let near_transform = (0..TransformTag::COUNT).any(|t| s.tag_counts[t] == 2);
            let has_leak_item = s.items.iter().any(|it| it.def == ItemId::MemLeak);
            let has_leak_mw = s
                .middlewares
                .iter()
                .flatten()
                .any(|m| m.id == MiddlewareId::MemoryLeak);
            let reached_4f = s.tower.active && s.tower.floor >= 4;
            let peak_debt = s.peak_debt();

            let bonus = match r.id {
                0 if s.tower.active && s.tower.floor >= 3 && !s.tower.secret_breached => 85,
                1 if reached_4f && s.tower.floor < 5 => 80,
                2 if reached_4f || s.oom_fusions_count == 1 => 82,
                3 if reached_4f && (s.debt.pct < 40 || mw_count >= 2) => 78,
                4 if peak_debt >= 70 && s.phase == crate::sim::Phase::Defeat => 95,
                5 if s.tower.active && s.player.real_hp_lost_wave > mirui::types::Fixed::ZERO => 65,
                6 if s.tower.active && (40..70).contains(&peak_debt) => 72,
                7 if (2..=3).contains(&s.ring_link_count) => 90,
                8 if near_transform => 92,
                9 if has_leak_item ^ has_leak_mw => 96,
                10 if s.tower.active && s.player.materials < 30 => 45,
                11 if reached_4f && peak_debt >= 30 => 76,
                _ => 0,
            };
            score += bonus;
        }
        // Deterministic tie-break rotated by salt so repeated views vary gracefully.
        let tie = ((salt.wrapping_add(u64::from(r.id) * 7)) % 12) as i32;
        let total = score * 16 + tie;
        if total > best_score {
            best_score = total;
            best_id = Some(r.id);
        }
    }
    best_id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::meta::{
        RUMOR_BIT_ANGEL_PANTRY, RUMOR_BIT_BLACK_MARKET, RUMOR_BIT_CLOSED_LOOP,
        RUMOR_BIT_SHOP_ROBBED, RUMOR_BIT_TAINTED_CLOSET, RUMOR_BIT_TRANSFORMED,
    };

    #[test]
    fn all_twelve_rumors_flip_precisely_and_exhaust_cleanly() {
        let mut meta = MetaState::default();
        assert_eq!(count_solved(&meta), 0);
        assert!(pick_rumor(&meta, None, 0).is_some());

        meta.rumors_mask |= RUMOR_BIT_TAINTED_CLOSET;
        assert!(solved(&meta, 0));
        meta.char_stamps[0] |= STAMP_5F_NASDAQ;
        assert!(solved(&meta, 1));
        meta.char_stamps[0] |= STAMP_404_VOID;
        assert!(solved(&meta, 2));
        meta.char_stamps[0] |= STAMP_B2_DROP_DB;
        assert!(solved(&meta, 3));
        meta.collectors_slain_total = 1;
        assert!(solved(&meta, 4));
        meta.rumors_mask |= RUMOR_BIT_ANGEL_PANTRY;
        assert!(solved(&meta, 5));
        meta.rumors_mask |= RUMOR_BIT_BLACK_MARKET;
        assert!(solved(&meta, 6));
        meta.rumors_mask |= RUMOR_BIT_CLOSED_LOOP;
        assert!(solved(&meta, 7));
        meta.rumors_mask |= RUMOR_BIT_TRANSFORMED;
        assert!(solved(&meta, 8));
        meta.oom_fusions_total = 1;
        assert!(solved(&meta, 9));
        meta.rumors_mask |= RUMOR_BIT_SHOP_ROBBED;
        assert!(solved(&meta, 10));
        meta.record_ending(EndingId::ZenSlacker);
        assert!(solved(&meta, 11));

        assert_eq!(count_solved(&meta), RUMOR_COUNT);
        assert_eq!(pick_rumor(&meta, None, 42), None);
    }
}
