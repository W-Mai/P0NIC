//! 16 Bosses x 3 Phases = 48 corporate banter quips.

use mirui::core::i18n::Phrase;

use crate::data::EnemyId;
use crate::sim::BossRole;

pub const BOSS_BANTER_MS: u32 = 2_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BossBanterView {
    pub boss: EnemyId,
    pub role: BossRole,
    pub phase: u8, // 1..=3 (1-based)
    pub remaining_ms: u32,
}

/// Return the bilingual corporate banter quip for a boss at 1-based `phase` (`1..=3`).
/// Special `BossRole` encounters take priority over the shared hull `EnemyId`.
pub fn boss_banter_phrase(boss: EnemyId, role: BossRole, phase: u8) -> Phrase {
    let idx = usize::from(phase.clamp(1, 3) - 1);
    let triad: [Phrase; 3] = match role {
        BossRole::DebtCollector => [
            Phrase::new(
                "Tech debt overdue. Audit starts now.",
                "技术债已逾期，现在强制审计！",
            ),
            Phrase::new(
                "Interest doubled. Locking your ring!",
                "利息翻倍，冻结你的六环槽位！",
            ),
            Phrase::new(
                "Defaulted! Liquidating your badge!",
                "彻底违约，当场没收你的工牌！",
            ),
        ],
        BossRole::NasdaqBehemoth => [
            Phrase::new(
                "Bell rings! Pump the valuation!",
                "敲钟上市！把估值给我拉满！",
            ),
            Phrase::new(
                "Bubble expanding! Buy the hype!",
                "泡沫翻倍膨胀，全员加仓追高！",
            ),
            Phrase::new(
                "Market crash! Short everything now!",
                "全线崩盘清算，做空你的全部！",
            ),
        ],
        BossRole::Undefined404 => [
            Phrase::new(
                "Error 404: Your salary not found.",
                "404错误：找不到年终奖！",
            ),
            Phrase::new(
                "Undefined behavior. Reality broken!",
                "未定义触发，规则全部失效！",
            ),
            Phrase::new(
                "Null pointer to soul. Dereferencing!",
                "空指针强行解引用，删掉你！",
            ),
        ],
        BossRole::LegacyMonolith => [
            Phrase::new(
                "Written in 1999. Do not touch me.",
                "九九年祖传代码，谁敢动我？",
            ),
            Phrase::new(
                "Zero docs. One edit breaks all!",
                "文档全无，改一行就全站崩溃！",
            ),
            Phrase::new(
                "Core DB locked. I outlive everyone!",
                "核心库死锁，你们全会被淘汰！",
            ),
        ],
        BossRole::MergeIncoming => merge_hell_lines(),
        BossRole::Standard | BossRole::Phantom => match boss {
            EnemyId::Butcher => [
                Phrase::new(
                    "996 is a blessing. Clock in now!",
                    "996是福报，现在打卡干活！",
                ),
                Phrase::new(
                    "Weekend overtime approved for you!",
                    "周末加班已批，别想准点溜走！",
                ),
                Phrase::new(
                    "007 mode! Sleep is deprecated!",
                    "切换007模式，睡觉已废弃！",
                ),
            ],
            EnemyId::Brood => [
                Phrase::new(
                    "Just one tiny tweak before lunch.",
                    "午饭前就改一个很小的需求。",
                ),
                Phrase::new(
                    "Ten bugs hatched from your fix!",
                    "修完一个洞，孵化十只新虫子！",
                ),
                Phrase::new(
                    "Backlog overflow! Ship them all!",
                    "需求池彻底爆炸，全部塞给你！",
                ),
            ],
            EnemyId::Golem => [
                Phrase::new(
                    "If it compiles, never refactor it.",
                    "只要还能跑，就绝对不许重构。",
                ),
                Phrase::new(
                    "Armor plated in ten years of hacks!",
                    "十年补丁叠成重甲，你打不动！",
                ),
                Phrase::new(
                    "Core meltdown! Rollback is blocked!",
                    "核心熔毁，回滚通道已经锁死！",
                ),
            ],
            EnemyId::Tyrant => [
                Phrase::new(
                    "Your KPI is red. Sync in my office.",
                    "KPI亮红灯，进来对齐一下。",
                ),
                Phrase::new(
                    "No raise. Double the target instead!",
                    "加薪免谈，下季目标直接翻倍！",
                ),
                Phrase::new(
                    "PIP signed! Escort them out now!",
                    "优化名单签字，马上请他毕业！",
                ),
            ],
            EnemyId::TheDeadline => [
                Phrase::new(
                    "Ship by 6 PM. No excuses allowed.",
                    "今晚六点必须上线，不听借口。",
                ),
                Phrase::new(
                    "Countdown red! Alarms going live!",
                    "倒计时标红，全员拉响警报！",
                ),
                Phrase::new(
                    "Zero seconds left! Push to prod!",
                    "还剩零秒！立刻强推到线上！",
                ),
            ],
            EnemyId::ScopeCreep => [
                Phrase::new(
                    "Can we also add AI by tomorrow?",
                    "明天上线前，顺手加个AI吧？",
                ),
                Phrase::new(
                    "The board wants a color pivot too!",
                    "老板刚说，主题色和方案全换！",
                ),
                Phrase::new(
                    "Everything is P0! Build it all!",
                    "全是P0最高优，今晚全做完！",
                ),
            ],
            EnemyId::TheBurnout => [
                Phrase::new(
                    "Fifth iced coffee. Heart rate max!",
                    "第五杯冰美式下肚，心率拉满！",
                ),
                Phrase::new(
                    "Brain overheating! Feel my crunch!",
                    "大脑红温过载，感受燃尽热浪！",
                ),
                Phrase::new(
                    "Ashes to ashes. Burn the sprint!",
                    "彻底烧干精力，把这季燃尽！",
                ),
            ],
            EnemyId::MergeHell => merge_hell_lines(),
            EnemyId::ProdOutage => [
                Phrase::new(
                    "P0 alert! Prod is down at 3 AM!",
                    "凌晨三点P0告警，线上全挂！",
                ),
                Phrase::new(
                    "Lights out! Roll back the servers!",
                    "机房彻底断电，快去抢修机柜！",
                ),
                Phrase::new(
                    "Postmortem ready. You take the blame!",
                    "复盘写好了，这口黑锅归你背！",
                ),
            ],
            EnemyId::KunIdol => [
                Phrase::new(
                    "Trained 2.5 years for this debut!",
                    "练习两年半，今天正式出道！",
                ),
                Phrase::new(
                    "Sing, dance, rap, and dodge this!",
                    "唱跳说唱篮球，接我这记暴扣！",
                ),
                Phrase::new(
                    "Encore solo! Golden ball overdrive!",
                    "返场独舞时间，金球全速过载！",
                ),
            ],
            EnemyId::MilkFrogKing => [
                Phrase::new(
                    "Ribbit! The big green frog arrives!",
                    "呱呱大笑！奶蛙之王隆重登场！",
                ),
                Phrase::new(
                    "Totems up! Hear my viral laugh!",
                    "图腾全开，听我魔性笑声震场！",
                ),
                Phrase::new(
                    "Mega leap incoming! Mind your head!",
                    "超级泰山压顶，小心头顶别躲！",
                ),
            ],
            EnemyId::PieChartOverlord => [
                Phrase::new(
                    "Next year options will make you rich!",
                    "明年期权翻十倍，先吃大饼！",
                ),
                Phrase::new("Check my PPT! Synergy up 500%!", "看我新PPT，赋能翻五倍！"),
                Phrase::new(
                    "Big pie barrage! Believe the dream!",
                    "大饼全屏轰炸，相信公司愿景！",
                ),
            ],
            _ => [
                Phrase::new("Sync on KPIs right now!", "现在立刻对齐一下KPI！"),
                Phrase::new("Second review starts now!", "第二轮绩效复审开始！"),
                Phrase::new("Final quarter push now!", "最后冲刺，全员加压！"),
            ],
        },
    };
    triad[idx]
}

const fn merge_hell_lines() -> [Phrase; 3] {
    [
        Phrase::new(
            "412 conflicts found on main branch.",
            "主分支爆出四百条合并冲突！",
        ),
        Phrase::new(
            "Incoming branch split! Resolve both!",
            "双分支分裂，有本事一起解！",
        ),
        Phrase::new(
            "Force pushing over all your commits!",
            "强推覆盖主干，清空你的提交！",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn is_forbidden_char(ch: char) -> bool {
        if matches!(ch, '\u{300C}' | '\u{300D}' | '\u{300E}' | '\u{300F}') {
            return true;
        }
        let cp = ch as u32;
        // Reject Emoji / pictograph / dingbat blocks.
        (0x1F300..=0x1FAFF).contains(&cp)
            || (0x2600..=0x27BF).contains(&cp)
            || (0xFE00..=0xFE0F).contains(&cp)
    }

    #[test]
    fn all_16_bosses_have_48_distinct_clean_quips() {
        let standard_bosses: Vec<EnemyId> = EnemyId::ALL
            .into_iter()
            .filter(|id| id.def().boss)
            .collect();
        assert_eq!(
            standard_bosses.len(),
            12,
            "expected exactly 12 EnemyId bosses"
        );

        let special_roles = [
            BossRole::DebtCollector,
            BossRole::NasdaqBehemoth,
            BossRole::Undefined404,
            BossRole::LegacyMonolith,
        ];

        let mut all_en = HashSet::new();
        let mut all_zh = HashSet::new();
        let mut checked = 0usize;

        for boss in standard_bosses {
            let mut phase_en = HashSet::new();
            let mut phase_zh = HashSet::new();
            for phase in 1..=3u8 {
                let p = boss_banter_phrase(boss, BossRole::Standard, phase);
                assert!(!p.en.is_empty(), "{boss:?} p{phase} en empty");
                assert!(!p.zh.is_empty(), "{boss:?} p{phase} zh empty");
                assert!(
                    p.en.chars().count() <= 38,
                    "{boss:?} p{phase} en too long ({}): {}",
                    p.en.chars().count(),
                    p.en
                );
                assert!(
                    p.zh.chars().count() <= 14,
                    "{boss:?} p{phase} zh too long ({}): {}",
                    p.zh.chars().count(),
                    p.zh
                );
                assert!(
                    !p.en.chars().any(is_forbidden_char) && !p.zh.chars().any(is_forbidden_char),
                    "{boss:?} p{phase} contains forbidden char/emoji"
                );
                assert!(phase_en.insert(p.en), "{boss:?} duplicate en phase {phase}");
                assert!(phase_zh.insert(p.zh), "{boss:?} duplicate zh phase {phase}");
                assert!(all_en.insert(p.en), "global duplicate en: {}", p.en);
                assert!(all_zh.insert(p.zh), "global duplicate zh: {}", p.zh);
                checked += 1;
            }
        }

        for role in special_roles {
            let mut phase_en = HashSet::new();
            let mut phase_zh = HashSet::new();
            for phase in 1..=3u8 {
                // Special roles share the Tyrant hull and must override EnemyId::Tyrant.
                let p = boss_banter_phrase(EnemyId::Tyrant, role, phase);
                let tyrant = boss_banter_phrase(EnemyId::Tyrant, BossRole::Standard, phase);
                assert_ne!(p.en, tyrant.en, "{role:?} must override Tyrant");
                assert_ne!(p.zh, tyrant.zh, "{role:?} must override Tyrant");
                assert!(!p.en.is_empty(), "{role:?} p{phase} en empty");
                assert!(!p.zh.is_empty(), "{role:?} p{phase} zh empty");
                assert!(
                    p.en.chars().count() <= 38,
                    "{role:?} p{phase} en too long ({}): {}",
                    p.en.chars().count(),
                    p.en
                );
                assert!(
                    p.zh.chars().count() <= 14,
                    "{role:?} p{phase} zh too long ({}): {}",
                    p.zh.chars().count(),
                    p.zh
                );
                assert!(
                    !p.en.chars().any(is_forbidden_char) && !p.zh.chars().any(is_forbidden_char),
                    "{role:?} p{phase} contains forbidden char/emoji"
                );
                assert!(phase_en.insert(p.en), "{role:?} duplicate en phase {phase}");
                assert!(phase_zh.insert(p.zh), "{role:?} duplicate zh phase {phase}");
                assert!(all_en.insert(p.en), "global duplicate en: {}", p.en);
                assert!(all_zh.insert(p.zh), "global duplicate zh: {}", p.zh);
                checked += 1;
            }
        }

        assert_eq!(checked, 48, "expected 16 bosses x 3 phases = 48 entries");
        assert_eq!(all_en.len(), 48);
        assert_eq!(all_zh.len(), 48);
    }

    #[test]
    fn phase_clamps_gracefully_out_of_range() {
        assert_eq!(
            boss_banter_phrase(EnemyId::Butcher, BossRole::Standard, 0).zh,
            boss_banter_phrase(EnemyId::Butcher, BossRole::Standard, 1).zh
        );
        assert_eq!(
            boss_banter_phrase(EnemyId::Butcher, BossRole::Standard, 9).zh,
            boss_banter_phrase(EnemyId::Butcher, BossRole::Standard, 3).zh
        );
    }
}
