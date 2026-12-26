//! A separate page, so accepting a practice fight never steals the
//! ordinary restart, hotfix or return-to-title gestures.
use super::*;
use crate::ui::surface::SurfaceTrim;
use crate::ui::widgets::{PROMPT_BACK, PROMPT_CONFIRM, PROMPT_TAINTED, prompt_cap};

fn zh(g: &GameHandle) -> bool {
    g.lang() == crate::i18n::Lang::Zh
}
fn h(g: &GameHandle) -> i32 {
    if loss(g) {
        return (safe_area::current().content_height() - 12)
            .clamp(1, if w() < 460 { 338 } else { 278 });
    }
    (safe_area::current().content_height() - 12).clamp(1, if w() < 380 { 324 } else { 248 })
}
fn w() -> i32 {
    (safe_area::current().content_width() - 12).clamp(1, 592)
}
fn available(g: &GameHandle) -> bool {
    g.screen() == Screen::Results && g.read(Game::has_review)
}
fn hint_phrase(g: &GameHandle) -> Phrase {
    if loss(g) {
        if compact() {
            Phrase::new("Review", "战败复盘")
        } else {
            Phrase::new("Last hits", "受击复盘")
        }
    } else if compact() && g.shift().is_none() {
        if safe_area::current().content_width() < 420 {
            Phrase::new("Win · OT", "打卡加班")
        } else {
            Phrase::new("Win · OT", "打卡 · 加班")
        }
    } else if g.shift().is_some() {
        Phrase::new("OT rank", "加班榜")
    } else {
        Phrase::new("Overtime", "自愿加班")
    }
}

#[compose]
pub(super) fn receipt(game: model!(Game), small: bool) -> Entity {
    ui! {
        Row (
            visible: ${ !small || available(&game) || !crate::ui::widgets::is_portrait() },
            width: ${
                if small {
                    Dimension::px(if safe_area::current().content_width() < 420 { 104 } else { 114 })
                } else {
                    Dimension::FULL
                }
            },
            height: ${ if small { Dimension::FULL } else { Dimension::px(line_box(theme::TEXT_HEADLINE)) } },
            gap: 4,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) {
            // Landscape compact keeps outcome title visible when review is absent; portrait
            // shows a dedicated full-width Victory/Defeat headline above the tabs row!
            Text (
                visible: ${ !small || (!available(&game) && !crate::ui::widgets::is_portrait()) },
                style: TITLE,
                font_size: ${ FontSize::pixels(if small { theme::TEXT_BODY } else { theme::TEXT_HEADLINE }) },
                height: ${ Dimension::px(line_box(if small { theme::TEXT_BODY } else { theme::TEXT_HEADLINE })) },
                text_color: ${ outcome(&game).1 },
                text: ${ outcome(&game).0 }
            )
            Row (
                visible: ${ available(&game) },
                width: ${ if small { Dimension::FULL } else { Dimension::px(164) } },
                min_width: 0,
                padding: Padding::hv_px(6, 0),
                height: Dimension::FULL,
                gap: 4,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Card,
                    accent: theme::COIN,
                },
                SurfaceTrim {
                    accent_edge: Some(true),
                    ..Default::default()
                },
                InteractionFeedback,
            ] {
                Text (
                    style: CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ hint_phrase(&game) }
                )
                View (visible: ${ !small && game.input_mode() != InputMode::Touch }) {
                    prompt_cap (game.clone(), PROMPT_TAINTED)
                }
            } on Tap { game.update(Game::open_review); }
        }
    }
}

fn record(g: &GameHandle) -> String {
    if !g.review_open() {
        return String::new();
    }
    let scores = g.read(|s| s.sim.meta.overtime);
    let mut board = String::new();
    for (i, score) in scores.into_iter().enumerate() {
        if i != 0 {
            board.push_str("   ");
        }
        board.push_str(&format!(
            "#{}  {}",
            i + 1,
            if score == 0 {
                "-".into()
            } else {
                score.to_string()
            }
        ));
    }
    board
}
fn status(g: &GameHandle) -> String {
    if loss(g) {
        return g.read(|s| s.sim.final_hit()).map_or_else(String::new, |h| {
            format!(
                "{}   ·   {}",
                Phrase::new("Last hit", "最后一击").get(),
                reason(h.threat).get()
            )
        });
    }
    if let Some(s) = g.shift() {
        let result = if !s.survived {
            Phrase::new("No score posted", "未计入加班榜")
        } else if !s.saved {
            Phrase::new("Save pending", "等待存档写入")
        } else if s.posted {
            Phrase::new("On the board", "已上榜")
        } else {
            Phrase::new("Shift completed", "加班完成")
        };
        return if zh(g) {
            format!("加班击杀 {}   ·   {}", s.kills, result.get())
        } else {
            format!("{} kills   ·   {}", s.kills, result.get())
        };
    }
    let left = g.read(|s| (s.sim.wave_len - s.sim.wave_time).ceil().to_int().max(0));
    if zh(g) {
        format!("暴君已倒下   ·   提前 {left} 秒打卡")
    } else {
        format!("Tyrant down   ·   Clocked out {left}s early")
    }
}
fn start_phrase(g: &GameHandle) -> Phrase {
    if loss(g) {
        Phrase::new("Try dodge", "重练一次")
    } else {
        Phrase::new("Start 30s", "加班 30 秒")
    }
}
fn can_start(g: &GameHandle) -> bool {
    if loss(g) {
        return g.retry_result().is_none()
            && !g.hud().daily_run
            && g.read(|s| s.sim.final_hit().is_some_and(|h| h.threat.can_practice()));
    }
    g.shift().is_none() && available(g)
}

#[compose]
pub(super) fn review(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.review_open() && game.screen() == Screen::Results },
            style: ${ safe_area::inset_style() },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            HitTarget,
        ] {
            Column (
                width: ${ Dimension::px(w()) },
                height: ${ Dimension::px(h(&game)) },
                padding: Padding::px(10),
                gap: 6,
                align: AlignItems::Stretch
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: theme::METER_SHIELD,
                },
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_BODY,
                    text_color: theme::COIN,
                    text: ${ status(&game) },
                    capacity: 160
                )
                results_build_badges (game.clone())
                Scroll (width: Dimension::FULL, grow: 1, min_height: 0, clip_children: true) {
                    last_hits (game.clone())
                    Column (
                        visible: ${ !loss(&game) },
                        width: Dimension::FULL,
                        shrink: 0,
                        height: Dimension::Content,
                        align: AlignItems::Stretch,
                        gap: 8
                    ) {
                        Text (
                            style: LABEL,
                            text_color: ColorToken::Success,
                            text: ${ Phrase::new("Victory and rewards are safe", "通关与奖励已保留") }
                        )
                        Text (
                            style: CAPTION,
                            text: ${
                                Phrase::new(
                                    "One 30s shift with your current build and HP. Only kills from a completed shift count. Exiting or dying forfeits this score.",
                                    "保留当前装备与生命，再战 30 秒。每局可加班一次，撑到结束才计击杀。中途离开或倒下只放弃本次加班成绩。",
                                )
                            }
                        )
                        Text (
                            style: LABEL,
                            text_color: theme::METER_SHIELD,
                            text: ${ Phrase::new("Overtime   /   Local best kills", "加班榜   /   本机击杀前五") }
                        )
                        Text (
                            style: LABEL,
                            text_color: theme::COIN,
                            text: ${ record(&game) },
                            capacity: 160
                        )
                    }
                }
                Row (
                    height: ${ Dimension::px(if h(&game) < 300 { 32 } else { 40 }) },
                    shrink: 0,
                    gap: 6,
                    align: AlignItems::Stretch
                ) {
                    Row (
                        grow: 1,
                        min_width: 0,
                        gap: 6,
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Quiet,
                            accent: theme::METER_SHIELD,
                        },
                        InteractionFeedback,
                    ] {
                        Text (
                            style: LABEL,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text: ${ Phrase::new("Results", "返回结算") }
                        )
                        View (visible: ${ w() >= 460 && game.input_mode() != InputMode::Touch }) {
                            prompt_cap (game.clone(), PROMPT_BACK)
                        }
                    } on Tap { game.update(Game::close_review); }
                    Row (
                        grow: 1,
                        min_width: 0,
                        visible: ${ can_start(&game) },
                        gap: 6,
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Card,
                            accent: theme::COIN,
                        },
                        SurfaceTrim {
                            accent_edge: Some(true),
                            ..Default::default()
                        },
                        InteractionFeedback,
                    ] {
                        Text (
                            style: LABEL,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: theme::COIN,
                            text: ${ start_phrase(&game) }
                        )
                        View (visible: ${ w() >= 460 && game.input_mode() != InputMode::Touch }) {
                            prompt_cap (game.clone(), PROMPT_CONFIRM)
                        }
                    } on Tap { game.update(Game::start_exercise); }
                }
            }
        }
    }
}

use crate::sim::{FieldEvent, HazardKind, Injury, ProjStyle, SkyKind, Threat};

fn loss(g: &GameHandle) -> bool {
    g.hud().phase == Phase::Defeat && g.screen() == Screen::Results
}
fn reason(t: Threat) -> Phrase {
    use Phrase as P;
    match t {
        Threat::Body(e) => match e.boss_role {
            crate::sim::BossRole::DebtCollector => i18n::DEBT_COLLECTOR,
            crate::sim::BossRole::NasdaqBehemoth => i18n::NASDAQ_BEHEMOTH,
            crate::sim::BossRole::LegacyMonolith => i18n::LEGACY_MONOLITH,
            crate::sim::BossRole::Undefined404 => i18n::UNDEFINED_404,
            _ => i18n::phrase(e.kind.def().name),
        },
        Threat::Shot(p) => match p.style {
            ProjStyle::InterestChain => P::new("Interest chain", "利息锁链"),
            ProjStyle::Basketball => P::new("Basketball", "反弹篮球"),
            ProjStyle::Laser | ProjStyle::CurveLaser => P::new("Beam shot", "激光弹"),
            ProjStyle::Spore | ProjStyle::Venom => P::new("Toxic shot", "毒液弹"),
            ProjStyle::Star => P::new("Star shot", "星形弹"),
            ProjStyle::Kunai => P::new("Kunai", "苦无"),
            ProjStyle::BossOrb | ProjStyle::BigOrb => P::new("Orb", "能量球"),
            _ => P::new("Projectile", "敌方弹幕"),
        },
        Threat::Area(a) => match (a.kind, a.sky) {
            (HazardKind::Field(FieldEvent::Row(..) | FieldEvent::Column(..)), _) => {
                P::new("Power cut", "断电带")
            }
            (HazardKind::Field(FieldEvent::Echo), _) => P::new("Echo", "回放落点"),
            (HazardKind::Intercept(_), _) => P::new("Intercept", "预判落点"),
            (_, Some(SkyKind::AuditStamp)) => P::new("Audit stamp", "审计盖章"),
            (_, Some(SkyKind::StickyNote)) => P::new("Sticky note", "便签坠落"),
            (_, Some(SkyKind::Boulder)) => P::new("Falling rock", "落石"),
            (_, Some(SkyKind::Basketball)) => P::new("Slam dunk", "篮球空砸"),
            (_, Some(SkyKind::FrogCrown)) => P::new("Frog crown", "蛙王冠坠"),
            (_, Some(SkyKind::PieSlice)) => P::new("Empty promise", "天降大饼"),
            (_, Some(_)) => P::new("Skyfall", "空袭"),
            (HazardKind::Slam, _) => P::new("Slam", "重砸"),
            (HazardKind::Spore, _) => P::new("Spore", "孢子"),
            (HazardKind::BossRing, _) => P::new("Shock ring", "冲击环"),
            (HazardKind::Laugh, _) => P::new("Laugh wave", "笑声冲击"),
            _ => P::new("Blast", "爆炸"),
        },
        Threat::Grid(_) => P::new("KPI grid", "绩效棋盘"),
        Threat::Sweep(_) => P::new("Laser sweep", "旋转激光"),
        Threat::Link(..) => P::new("Egg link", "虫卵连线"),
        Threat::GitTether(..) => P::new("Git conflict tether", "Git 冲突激光"),
        Threat::Heat => P::new("Overheat", "过热"),
        Threat::Backfire => P::new("Legacy bug", "祖传 Bug 反噬"),
    }
}

fn advice(g: &GameHandle) -> Phrase {
    if !g.review_open() {
        return NOTHING;
    }
    use Phrase as P;
    let Some(hit) = g.read(|s| s.sim.final_hit()) else {
        return NOTHING;
    };
    match hit.threat {
        Threat::Body(e)
            if e.kind == crate::data::EnemyId::Butcher
                && e.boss_role == crate::sim::BossRole::Standard
                && e.phase >= 1 =>
        {
            P::new(
                "Step aside and lead the charge into a striped pillar.",
                "横移让开冲锋路线，把屠夫引向带警示条的柱子。",
            )
        }
        Threat::Body(e)
            if e.kind == crate::data::EnemyId::Butcher
                && e.boss_role == crate::sim::BossRole::Standard =>
        {
            P::new(
                "Sidestep the crimson charge lane before Butcher launches.",
                "在屠夫起冲前横移让开红道冲锋路线。",
            )
        }
        Threat::Body(_) => P::new(
            "Cross the approach at an angle. A short sideways dash opens a gap.",
            "斜着横移拉开身位，快接触时向侧面闪避。",
        ),
        Threat::Shot(p) if p.style == ProjStyle::InterestChain => P::new(
            "Dash across the chain to prevent the slot lock.",
            "横向闪过利息锁链，避免装备槽被锁。",
        ),
        Threat::Shot(_) => P::new(
            "Move across the incoming line. Retreating along it keeps you in danger.",
            "横穿来弹轨迹，顺着弹道后退仍会被追上。",
        ),
        Threat::Area(a)
            if matches!(
                a.kind,
                HazardKind::Field(FieldEvent::Row(..) | FieldEvent::Column(..))
            ) =>
        {
            P::new(
                "Cross the strip before the lights meet. Lead pursuers into it to slow them.",
                "亮线合拢前横穿断电带。把追兵引进带内可以减速。",
            )
        }
        Threat::Area(a) if matches!(a.kind, HazardKind::Field(FieldEvent::Echo)) => P::new(
            "Keep moving out of the circles. Let pursuers follow your old path.",
            "落点会记录你走过的位置。离开预警圈，让追兵跟进来。",
        ),
        Threat::Area(a) if matches!(a.kind, HazardKind::Intercept(_)) => P::new(
            "Reverse as soon as the mark locks. A gold note can take the stamp.",
            "落点锁定就折返。若场上有金色急件，可以先把盖章引到急件上。",
        ),
        Threat::Area(_) => P::new(
            "Leave by the nearest edge of the warning circle before impact.",
            "沿最短路线离开预警圈。来不及时，在落地瞬间闪避。",
        ),
        Threat::Link(..) => P::new(
            "Cross the link quickly. Focus its egg to remove it in a fight.",
            "迅速横穿连线，实战中可集火末端的虫卵切断它。",
        ),
        Threat::GitTether(..) => P::new(
            "Dash across the red-cyan Git laser, or stagger one branch to sever it.",
            "用闪避穿过红青冲突激光，或集火击破任一分支切断连线。",
        ),
        Threat::Heat => P::new(
            "Head into a cool zone. In combat, break a cooler for relief.",
            "向冷却区移动。实战中也能击破冷饮机让首领硬直。",
        ),
        Threat::Sweep(_) => P::new(
            "Stand behind a pillar or dash across the beam.",
            "退到柱子的背光侧，或迎着扫来的激光闪过去。",
        ),
        Threat::Grid(_) => P::new(
            "Move one tile sideways, or step into a green approval pad.",
            "横移一格离开亮区，也可以站进绿色审批区。",
        ),
        Threat::Backfire => P::new(
            "This item costs HP directly. Keep a reserve or sell it at the shop.",
            "这件物品会直接扣生命，护盾和闪避都无效。留出血量或在商店卖掉它。",
        ),
    }
}

fn decimal(n: Fixed) -> String {
    let t = (n * 10).ceil().to_int().max(0);
    if t % 10 == 0 {
        format!("{}", t / 10)
    } else {
        format!("{}.{}", t / 10, t % 10)
    }
}

fn last_line(g: &GameHandle, i: usize) -> String {
    let Some((h, now, mode)) =
        g.read(|s| s.sim.injuries[i].map(|h| (h, s.sim.time, s.sim.tower.active)))
    else {
        return String::new();
    };
    let spot = if mode {
        format!("{}F", h.stage)
    } else {
        format!("W{}", h.stage)
    };
    let when = if i == 0 {
        Phrase::new("Final", "致命").get().to_string()
    } else {
        format!("-{}s", decimal(now - h.time))
    };
    let source = reason(h.threat).get();
    format!(
        "{when}   {spot}   {source}   -{} HP   ({}, {})",
        decimal(h.loss),
        h.px.to_int(),
        h.py.to_int()
    )
}

fn impact(g: &GameHandle) -> String {
    if !g.review_open() {
        return String::new();
    }
    let Some(Injury {
        threat,
        px,
        py,
        dash_cd,
        ..
    }) = g.read(|s| s.sim.final_hit())
    else {
        return String::new();
    };
    let x = zh(g);
    let info = match threat {
        Threat::Area(a)
            if matches!(
                a.kind,
                HazardKind::Field(FieldEvent::Row(..) | FieldEvent::Column(..))
            ) =>
        {
            let (sx, sy) = a.closest(px, py);
            let w = (a.radius * 2).to_int();
            if x {
                format!("带内 ({}, {})  宽度 {w}", sx.to_int(), sy.to_int())
            } else {
                format!("Strip ({}, {})  width {w}", sx.to_int(), sy.to_int())
            }
        }
        Threat::Area(a) => {
            let r = a.radius.to_int();
            if x {
                format!("落点 ({}, {})  半径 {r}", a.x.to_int(), a.y.to_int())
            } else {
                format!("Impact ({}, {})  radius {r}", a.x.to_int(), a.y.to_int())
            }
        }
        Threat::Grid(p) => {
            if x {
                format!("危险格组 {}", p + 1)
            } else {
                format!("Grid {}", p + 1)
            }
        }
        Threat::Heat => Phrase::new("Heat 100%", "热量 100%").get().into(),
        Threat::Backfire => {
            return Phrase::new("HP cost · no dodge window", "生命代价 · 无法闪避")
                .get()
                .into();
        }
        _ => {
            if let Some((dx, dy)) = threat.source(px, py) {
                let name = if dx.abs() > dy.abs() {
                    if dx > Fixed::ZERO {
                        Phrase::new("East", "东侧")
                    } else {
                        Phrase::new("West", "西侧")
                    }
                } else if dy > Fixed::ZERO {
                    Phrase::new("South", "南侧")
                } else {
                    Phrase::new("North", "北侧")
                };
                if x {
                    format!("来袭方向  {}", name.get())
                } else {
                    format!("From the {}", name.get())
                }
            } else {
                Phrase::new("Contact", "接触").get().into()
            }
        }
    };
    let dash = if dash_cd.is_zero() {
        Phrase::new("Dash ready", "闪避就绪").get().into()
    } else {
        format!(
            "{} {}s",
            Phrase::new("Dash in", "闪避冷却").get(),
            decimal(dash_cd)
        )
    };
    format!("{info}   ·   {dash}")
}

fn retry_info(g: &GameHandle) -> Phrase {
    use crate::model::RetryResult::*;
    if g.hud().daily_run {
        return Phrase::new("Daily · review only", "每日挑战仅供复盘");
    }
    if !g.read(|s| s.sim.final_hit().is_some_and(|h| h.threat.can_practice())) {
        return NOTHING;
    }
    match g.retry_result() {
        Some(Avoided) => Phrase::new("Avoided · results unchanged", "已躲开 · 正式成绩不变"),
        Some(Hit) => Phrase::new("Hit again · results unchanged", "再次命中 · 正式成绩不变"),
        Some(Exited) => Phrase::new(
            "Practice ended · results unchanged",
            "已退出重练 · 正式成绩不变",
        ),
        None => Phrase::new(
            "One try at the final impact. Move or dash. Shots follow their final heading. No score or loot.",
            "单独重练最后一击，闪避已就绪。弹幕按命中时方向接近，不计成绩和掉落。",
        ),
    }
}

#[compose]
fn last_hits(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ loss(&game) },
            width: Dimension::FULL,
            shrink: 0,
            height: Dimension::Content,
            align: AlignItems::Stretch,
            gap: 6
        ) {
            Text (
                style: LABEL,
                text_color: theme::METER_SHIELD,
                text: ${ impact(&game) },
                capacity: 196
            )
            Text (style: CAPTION, text_color: ColorToken::OnSurface, text: ${ advice(&game) })
            Column (
                width: Dimension::FULL,
                height: Dimension::Content,
                shrink: 0,
                padding: Padding::px(8),
                gap: 6,
                align: AlignItems::Stretch
            ) [
                Surface {
                    skin: Skin::Well,
                    accent: theme::METER_SHIELD,
                },
            ] {
                Text (
                    style: CAPTION,
                    text_color: theme::METER_SHIELD,
                    text: ${ Phrase::new("HP lost   /   most recent first", "最近受击   /   从近到远") }
                )
                hit_row (game.clone(), 0)
                hit_row (game.clone(), 1)
                hit_row (game.clone(), 2)
            }
            Text (style: CAPTION, text_color: theme::METER_SHIELD, text: ${ retry_info(&game) })
        }
    }
}

#[compose]
fn hit_row(game: model!(Game), i: usize) -> Entity {
    ui! {
        Text (
            visible: ${ game.review_open() && loss(&game) && game.read(|g| g.sim.injuries[i].is_some()) },
            style: CAPTION,
            shrink: 0,
            text_color: ${ if i == 0 { theme::COIN } else { ColorToken::OnSurface } },
            text: ${ if game.review_open() { last_line(&game, i) } else { String::new() } },
            capacity: 240
        )
    }
}
