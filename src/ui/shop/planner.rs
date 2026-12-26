//! Shop preview uses the actual alternative simulation. List changes to
//! source/recipient pairs separately from the closed-loop cooldown bonus.
use super::*;
use crate::model::Trade;
use crate::sim::{RingEntry, Sim, Stance};
use crate::ui::circuit::{ring_slot_phrase, slot_telemetry_line};

const BODY: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new().with_align(TextAlign::Start),
};

fn zh(game: &GameHandle) -> bool {
    game.lang() == Lang::Zh
}
fn area() -> crate::ui::safe_area::SafeArea {
    crate::ui::safe_area::current()
}
fn short() -> bool {
    area().content_height() < 390
}
fn narrow() -> bool {
    area().content_width() < 500
}
fn surface_width() -> i32 {
    (area().content_width() - 12).clamp(1, 780)
}
fn picking(g: &GameHandle) -> bool {
    g.plan().is_some_and(|p| p.trade.is_some())
}

fn surface_height(g: &GameHandle) -> i32 {
    let limit = if picking(g) {
        if short() { 200 } else { 269 }
    } else {
        468
    };
    (area().content_height() - 12).clamp(1, limit)
}
fn card_h() -> i32 {
    if area().content_height() < 300 {
        33
    } else if short() {
        42
    } else {
        62
    }
}
fn button_h() -> i32 {
    if short() { 30 } else { 39 }
}

fn title(g: &GameHandle) -> String {
    g.plan()
        .and_then(|p| p.offer)
        .and_then(|i| g.offers().get(usize::from(i)).copied())
        .map_or_else(
            || {
                Phrase::new("Rehearse loadout", "构型试排")
                    .get()
                    .to_string()
            },
            |o| {
                format!(
                    "{}  {}  T{}  ·  {}",
                    if picking(g) {
                        Phrase::new("Trade for", "换入")
                    } else {
                        Phrase::new("Preview", "试装")
                    }
                    .get(),
                    offer_phrase(o).get(),
                    offer_tier(o),
                    o.price
                )
            },
        )
}

fn balance(g: &GameHandle) -> String {
    let Some(p) = g.plan() else {
        return String::new();
    };
    if let Some(quote) = p.trade {
        let message = match quote {
            Trade::Cash(cost) => format!(
                "{}  {} → {}",
                i18n::MATERIALS.get(),
                g.hud().materials,
                g.hud().materials.saturating_sub(cost)
            ),
            Trade::Borrow(debt) => format!(
                "{}  {}% → {}%",
                Phrase::new("Debt", "技术债").get(),
                g.hud().debt_pct,
                g.hud().debt_pct + debt
            ),
            Trade::LastWeapon => Phrase::new("Keep one weapon", "请保留一件武器")
                .get()
                .into(),
            Trade::Short => Phrase::new("Cannot afford", "材料或额度不足").get().into(),
            Trade::Choose => {
                return match g.input_mode() {
                    InputMode::Keyboard => Phrase::new(
                        "1-6 or Q/E to select · Enter to trade",
                        "1-6 或 Q/E 选格，回车换购",
                    ),
                    InputMode::Gamepad => {
                        Phrase::new("D-pad to select · A to trade", "方向键选格，A 换购")
                    }
                    InputMode::Touch => {
                        Phrase::new("Tap a slot to sell & buy", "点选要卖掉的装备，直接换购")
                    }
                }
                .get()
                .into();
            }
        };
        return format!(
            "{} #{}   ·   {message}",
            Phrase::new("Sell", "卖出").get(),
            p.slot + 1
        );
    }
    let zh = zh(g);
    g.read(|game| {
        let s = &game.sim;
        let Some(next) = game.proposal.as_ref() else {
            return if p.replace
                && s.weapons.len() == 1
                && matches!(s.ring_entry(usize::from(p.slot)), RingEntry::Weapon(_))
            {
                Phrase::new("Keep one weapon", "请保留一件武器")
                    .get()
                    .into()
            } else {
                Phrase::new("Cannot afford", "材料或额度不足").get().into()
            };
        };
        let cash = next.player.materials;
        let debt = next.debt.pct;
        if let Some(i) = p.offer {
            let cost = if next.debt.borrowed_count != s.debt.borrowed_count {
                0
            } else {
                s.offers[usize::from(i)].price
            };
            let refund = if p.replace {
                s.ring_slot_sell_value(usize::from(p.slot))
            } else {
                0
            };
            let sell = if p.replace {
                format!("{} #{}   ", Phrase::new("Sell", "卖出").get(), p.slot + 1)
            } else {
                String::new()
            };
            if zh {
                format!(
                    "{sell}材料 {} + {refund} - {cost} = {cash}   债 {}→{debt}%",
                    s.player.materials, s.debt.pct
                )
            } else {
                format!(
                    "{sell}{} + {refund} - {cost} = {cash}   Debt {}→{debt}%",
                    s.player.materials, s.debt.pct
                )
            }
        } else if p.from.is_none() {
            Phrase::new("Choose two slots to swap", "点两格预览换位")
                .get()
                .into()
        } else if p.from == Some(p.slot) {
            Phrase::new("Pick destination", "再选目标格").get().into()
        } else {
            format!("#{} <-> #{}", p.from.unwrap_or_default() + 1, p.slot + 1)
        }
    })
}

fn bonus(g: &GameHandle) -> String {
    let Some(_) = g.plan() else {
        return String::new();
    };
    g.read(|game| {
        let Some(next) = game.proposal.as_deref() else {
            return String::new();
        };
        let label = |sim: &Sim| {
            if sim.ring_closed_loop {
                Phrase::new("CD -15%", "冷却 -15%").get().to_string()
            } else {
                format!("{}/4", sim.ring_link_count)
            }
        };
        format!(
            "{}  {} → {}",
            Phrase::new("Loop", "闭环").get(),
            label(&game.sim),
            label(next)
        )
    })
}

#[derive(Copy, Clone, PartialEq, Eq)]
struct Edge {
    kind: u8,
    from: RingSlotKind,
    to: RingSlotKind,
}

fn edge_list(s: &Sim) -> Vec<Edge> {
    let mut out = Vec::with_capacity(12);
    let part = |i| match s.ring_entry(i) {
        RingEntry::Weapon(w) => RingSlotKind::Weapon(s.weapons[w].def),
        RingEntry::Middleware(m) => RingSlotKind::Middleware(m.id),
        RingEntry::Empty => RingSlotKind::Empty,
    };
    for (i, link) in Game::flows(s).iter().enumerate() {
        let from = part(i);
        let to = part(usize::from(link.to));
        for (kind, on) in [link.heat, link.shock, link.crit].into_iter().enumerate() {
            if on {
                out.push(Edge {
                    kind: kind as u8,
                    from,
                    to,
                })
            }
        }
        for j in 0..6 {
            if link.modifiers & (1 << j) != 0 {
                out.push(Edge {
                    kind: 3,
                    from,
                    to: part(j),
                })
            }
        }
    }
    out
}

fn change(g: &GameHandle, gained: bool) -> String {
    if g.plan().is_none() {
        return String::new();
    }
    let zh = zh(g);
    g.read(|game| {
        let Some(b) = game.proposal.as_deref() else {
            return String::new();
        };
        let (old, new) = if gained {
            (&game.sim, b)
        } else {
            (b, &game.sim)
        };
        let mut existing = edge_list(old);
        let mut lines = String::new();
        for e in edge_list(new) {
            if let Some(i) = existing.iter().position(|l| *l == e) {
                existing.swap_remove(i);
                continue;
            }
            if !lines.is_empty() {
                lines.push_str("   ·   ")
            }
            let label = if zh {
                ["传热", "导电", "暴击加速", "增幅"]
            } else {
                ["Heat", "Shock", "Crit", "Mod"]
            };
            let name = |k| match k {
                RingSlotKind::Weapon(w) => i18n::phrase(w.def().name).get(),
                RingSlotKind::Middleware(m) => i18n::phrase(m.def().name).get(),
                _ => "",
            };
            lines.push_str(&format!(
                "{}  {} → {}",
                label[usize::from(e.kind)],
                name(e.from),
                name(e.to)
            ));
        }
        if lines.is_empty() {
            lines.push('-')
        }
        let prefix = match (gained, zh) {
            (true, true) => "新增",
            (false, true) => "失去",
            (true, false) => "Gain",
            (false, false) => "Lose",
        };
        format!("{prefix}    {lines}")
    })
}

fn report(g: &GameHandle) -> String {
    let Some(p) = g.plan() else {
        return String::new();
    };
    if let Some(t) = p.trial {
        if zh(g) {
            format!(
                "试打   击杀 {}   伤害 {}   联动 {} 次",
                t.kills, t.damage, t.triggers
            )
        } else {
            format!(
                "Trial    {} kills    {} damage    {} triggers",
                t.kills, t.damage, t.triggers
            )
        }
    } else if p.replace {
        Phrase::new(
            "Select the slot to sell. Trials keep no loot.",
            "点选要卖出的格子。试打不带走掉落。",
        )
        .get()
        .into()
    } else if g.hud().daily_run {
        Phrase::new("Daily rules · no trials", "每日挑战沿用固定规则")
            .get()
            .into()
    } else {
        Phrase::new(
            "Triggers last fight · trial loot is discarded",
            "格内为上场触发次数，试打不带走掉落。",
        )
        .get()
        .into()
    }
}

fn stance(g: &GameHandle) -> Phrase {
    match g.plan().unwrap_or_default().stance {
        Stance::Direct => Phrase::new("Direct", "直击"),
        Stance::Orbit => Phrase::new("Orbit", "环卫"),
        Stance::Flashover => Phrase::new("Flashover", "燃尽"),
    }
}

fn style_info(g: &GameHandle) -> Phrase {
    match g.plan().unwrap_or_default().stance {
        Stance::Direct
            if g.read(|s| {
                s.proposal.as_ref().is_some_and(|p| {
                    p.supports_stance(Stance::Orbit) || p.supports_stance(Stance::Flashover)
                })
            }) =>
        {
            Phrase::new(
                "Tap to switch · keep standard attacks",
                "点此切换打法，当前保留常规攻击",
            )
        }
        Stance::Direct => Phrase::new(
            "Direct attacks · no alternative available",
            "常规攻击，当前构型无其他打法",
        ),
        Stance::Orbit => Phrase::new(
            "Shots orbit briefly, then fly off at a tangent",
            "普通远程弹先绕身护卫，再沿切线飞出",
        ),
        Stance::Flashover => Phrase::new(
            "Dash past a burning foe to spend the remaining burn",
            "闪过着火的敌人，立即结算剩余燃烧伤害",
        ),
    }
}

fn color(g: &GameHandle, i: usize) -> ColorToken {
    let Some(p) = g.plan() else {
        return theme::EDGE_SOFT;
    };
    if p.trade == Some(Trade::Choose) {
        theme::EDGE_SOFT
    } else if p.from == Some(i as u8) {
        theme::COIN
    } else if usize::from(p.slot) == i && (p.replace || p.from.is_some()) {
        theme::METER_SHIELD
    } else {
        theme::EDGE_SOFT
    }
}

fn socket_label(g: &GameHandle, i: usize) -> String {
    let p = g.plan().unwrap_or_default();
    if p.trade.is_some() {
        let s = g.ring_slots()[i];
        return format!("{}  {} T{}", i + 1, ring_slot_phrase(s).get(), s.tier);
    }
    let mark = if p.from == Some(i as u8) {
        "> "
    } else if usize::from(p.slot) == i && (p.replace || p.from.is_some()) {
        "* "
    } else {
        ""
    };
    format!(
        "{mark}{}  {}",
        i + 1,
        ring_slot_phrase(g.ring_slots()[i]).get()
    )
}

fn socket_info(g: &GameHandle, slot: usize) -> (String, ColorToken) {
    if !picking(g) {
        return slot_telemetry_line(g, slot);
    }
    match g.read(|s| s.trade_quote(slot)) {
        Some(Trade::LastWeapon) => (
            Phrase::new("Last weapon", "最后的武器").get().into(),
            ColorToken::OnSurfaceVariant,
        ),
        Some(Trade::Borrow(debt)) => (
            format!("{} +{debt}%", Phrase::new("Debt", "挂账").get()),
            ColorToken::Error,
        ),
        Some(Trade::Cash(cost)) if cost < 0 => (
            format!("{} +{}", Phrase::new("Gain", "返还").get(), -cost),
            ColorToken::Success,
        ),
        Some(Trade::Cash(cost)) => (
            format!("{} {cost}", Phrase::new("Pay", "实付").get()),
            theme::COIN,
        ),
        _ => (
            Phrase::new("Short", "不足").get().into(),
            ColorToken::OnSurfaceVariant,
        ),
    }
}

#[compose]
fn socket(game: model!(Game), i: usize) -> Entity {
    ui! {
        Surface (
            skin: Skin::Quiet,
            accent: ${ color(&game, i) },
            direction: FlexDirection::Column,
            grow: 1,
            min_width: 0,
            height: Dimension::FULL,
            padding: Padding::hv_px(4, 0),
            gap: 2,
            justify: JustifyContent::Center,
            align: AlignItems::Stretch
        ) [
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            InteractionFeedback,
        ] {
            Text (
                style: OFFER_ACTION,
                text_color: ${
                    if color(&game, i) == theme::EDGE_SOFT {
                        ColorToken::OnSurface
                    } else {
                        color(&game, i)
                    }
                },
                text: ${ socket_label(&game, i) },
                capacity: 120
            )
            Text (
                style: OFFER_ACTION,
                text_color: ${ socket_info(&game, i).1 },
                text: ${ socket_info(&game, i).0 },
                capacity: 96
            )
        } on Tap {
            game.update(|g| {
                if g.plan.is_some_and(|p| p.trade.is_some()) {
                    g.trade_in_at(i)
                } else {
                    g.plan_slot(i)
                }
            });
        }
    }
}

fn action(g: &GameHandle, i: usize) -> Phrase {
    match i {
        0 => Phrase::new("Cancel", "取消"),
        1 => Phrase::new("Undo", "撤销"),
        2 if picking(g) => Phrase::new("Preview", "试装"),
        2 if g.hud().tower_active => Phrase::new("Try room", "试打房间"),
        2 => Phrase::new("Try 12s", "试打 12 秒"),
        _ if matches!(g.plan().and_then(|p| p.trade), Some(Trade::Borrow(_)))
            || g.read(|s| {
                s.proposal
                    .as_ref()
                    .is_some_and(|p| p.debt.borrowed_count > s.sim.debt.borrowed_count)
            }) =>
        {
            Phrase::new("Take debt", "确认挂账")
        }
        _ if picking(g) => Phrase::new("Trade", "确认换购"),
        _ if g.plan().is_some_and(|p| p.offer.is_some()) => Phrase::new("Buy", "确认购买"),
        _ => Phrase::new("Apply", "确认编排"),
    }
}

#[compose]
fn control(game: model!(Game), i: usize) -> Entity {
    ui! {
        View (
            grow: 1,
            min_width: 0,
            height: Dimension::FULL,
            visible: ${
                match i {
                    1 => {
                        game.undo_order().is_some() && game.plan().is_some_and(|p| p.offer.is_none())
                    }
                    2 => picking(&game) || !game.hud().daily_run,
                    _ => true,
                }
            },
            justify: JustifyContent::Center,
            align: AlignItems::Center
        ) [
            Surface {
                skin: if i == 3 { Skin::Card } else { Skin::Quiet },
                accent: if i == 3 { theme::COIN } else { theme::METER_SHIELD },
            },
            InteractionFeedback,
        ] {
            Text (
                style: OFFER_ACTION,
                text_color: ${
                    if i == 2 && picking(&game) {
                        theme::METER_SHIELD
                    } else if i >= 2 && !game.plan().is_some_and(|p| p.ready) {
                        ColorToken::OnSurfaceVariant
                    } else if i == 3 {
                        theme::COIN
                    } else {
                        ColorToken::OnSurface
                    }
                },
                text: ${ action(&game, i) }
            )
        } on Tap {
            game.update(|g| match i {
                0 => g.plan_cancel(),
                1 => g.undo_swap(),
                2 if g.plan.is_some_and(|p| p.trade.is_some()) => g.expand_trade_in(),
                2 => g.test_plan(),
                _ => g.plan_accept(),
            });
        }
    }
}

#[compose]
pub(super) fn planner(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.plan().is_some() && game.practice().is_none() },
            position: Position::Absolute,
            top: ${ area().top },
            left: ${ area().left },
            width: ${ area().width() },
            height: ${ area().height() },
            justify: JustifyContent::Center,
            align: AlignItems::Center,
            container: true
        ) [
            HitTarget,
        ] {
            Column (
                width: ${ Dimension::px(surface_width()) },
                height: ${ Dimension::px(surface_height(&game)) },
                row_gap: ${ if short() { 3 } else { 7 } },
                padding: @width { Padding::px(if width < Fixed::from_int(680) { 6 } else { 10 }) },
                align: AlignItems::Stretch
            ) [
                Surface {
                    skin: Skin::Plate,
                    accent: theme::METER_SHIELD,
                },
            ] {
                Row (width: Dimension::FULL, shrink: 0, gap: 4, align: AlignItems::Center) {
                    Text (
                        style: CAPTION_START,
                        grow: 1,
                        min_width: 0,
                        text_color: theme::COIN,
                        text: ${ title(&game) },
                        capacity: 120
                    )
                    Text (
                        style: OFFER_ACTION,
                        visible: ${ !narrow() && !picking(&game) },
                        text_color: theme::METER_SHIELD,
                        text: ${ bonus(&game) },
                        capacity: 96
                    )
                }
                Text (style: CAPTION_START, shrink: 0, text: ${ balance(&game) }, capacity: 160)
                Text (
                    style: CAPTION_START,
                    visible: ${ narrow() && !picking(&game) },
                    text_color: theme::METER_SHIELD,
                    text: ${ bonus(&game) },
                    capacity: 96
                )
                walk ${ 0..2usize } with row by row {
                    Row (
                        width: Dimension::FULL,
                        height: ${ Dimension::px(card_h()) },
                        gap: 4,
                        shrink: 0,
                        align: AlignItems::Stretch
                    ) {
                        socket (game.clone(), row * 3)
                        socket (game.clone(), row * 3 + 1)
                        socket (game.clone(), row * 3 + 2)
                    }
                }
                View (
                    visible: ${ picking(&game) },
                    grow: 1,
                    min_height: 0,
                    justify: JustifyContent::Center
                ) {
                    Text (
                        style: CAPTION_START,
                        text_color: theme::COIN,
                        text: ${
                            if game.input_mode() == InputMode::Touch {
                                Phrase::new(
                                    "Net cost includes sale. Confirm debt separately.",
                                    "实付已扣除卖价，挂账需另行确认。",
                                )
                            } else {
                                Phrase::new(
                                    "Click a slot to trade. Confirm debt separately.",
                                    "点击格子直接换购，挂账需另行确认。",
                                )
                            }
                        }
                    )
                }
                Scroll (
                    visible: ${ !picking(&game) },
                    width: Dimension::FULL,
                    grow: 1,
                    min_height: 0,
                    clip_children: true
                ) {
                    Column (
                        width: Dimension::FULL,
                        height: Dimension::Content,
                        gap: 4,
                        shrink: 0,
                        align: AlignItems::Stretch
                    ) {
                        Text (
                            style: BODY,
                            text_color: ColorToken::Success,
                            text: ${ change(&game, true) },
                            capacity: 2048
                        )
                        Text (
                            style: BODY,
                            text_color: ColorToken::Error,
                            text: ${ change(&game, false) },
                            capacity: 2048
                        )
                        Text (
                            style: BODY,
                            text_color: theme::COIN,
                            text: ${ report(&game) },
                            capacity: 256
                        )
                        Text (
                            style: BODY,
                            visible: ${ game.input_mode() != InputMode::Touch && !short() },
                            text_color: ColorToken::OnSurfaceVariant,
                            text: ${
                                if game.input_mode() == InputMode::Gamepad {
                                    Phrase::new(
                                        "D-pad · Y trial · RB stance · A apply · B cancel",
                                        "方向键选格  Y 试打  RB 打法  A 确认  B 取消",
                                    )
                                } else {
                                    Phrase::new(
                                        "Arrows · T trial · Tab stance · Enter apply · Esc cancel",
                                        "方向键选格  T 试打  Tab 打法  回车确认  Esc 取消",
                                    )
                                }
                            }
                        )
                    }
                }
                Row (
                    width: Dimension::FULL,
                    height: ${ Dimension::px(if narrow() { 44 } else { button_h() }) },
                    shrink: 0,
                    padding: Padding::hv_px(8, 0),
                    align: AlignItems::Center,
                    gap: 8,
                    visible: ${ !picking(&game) && !game.hud().daily_run }
                ) [
                    Surface {
                        skin: Skin::Well,
                        accent: theme::METER_SHIELD,
                    },
                    InteractionFeedback,
                ] {
                    Text (
                        style: OFFER_ACTION,
                        text_color: theme::METER_SHIELD,
                        shrink: 0,
                        text: ${ stance(&game) }
                    )
                    Text (
                        style: BODY,
                        text_color: ColorToken::OnSurface,
                        grow: 1,
                        min_width: 0,
                        text: ${ style_info(&game) }
                    )
                } on Tap { game.update(Game::plan_stance); }
                Row (
                    width: Dimension::FULL,
                    height: ${ Dimension::px(button_h()) },
                    shrink: 0,
                    gap: 4,
                    align: AlignItems::Stretch
                ) {
                    walk ${ 0..4usize } with i by i {
                        control (game.clone(), i)
                    }
                }
            }
        }
    }
}
