//! Classic contracts share one focus order across keyboard, controller and
//! touch. The short layout uses the same rules and rewards as the wide one.
use super::*;
use crate::data::{EnemyId, ItemId, WAVES};
use crate::sim::route_fork::BOUNTY_SECONDS;
use crate::ui::safe_area;
use crate::ui::widgets::{is_compact, pick};
use mirui::ui::layout::FlexDirection;

const PICK: Phrase = Phrase::new("Choose a route", "选择路线");
const KEYS: Phrase = Phrase::new(
    "1 / 2 / 3  Start wave     Esc  Back",
    "1 / 2 / 3  直接开战     Esc  返回",
);
const PAD: Phrase = Phrase::new(
    "D-pad  Choose     A  Start     B  Back",
    "方向键  选择     A  开战     B  返回",
);
const TAP: Phrase = Phrase::new("Tap a route to start", "点选路线，立即开战");

fn duration(wave: u32) -> i32 {
    WAVES
        .get(wave as usize)
        .map_or(0, |next| next.duration.to_int())
}

fn rule(game: &GameHandle, i: usize) -> String {
    use RouteForkKind::*;
    match (game.route_forks()[i], game.lang()) {
        (StandardSprint, Lang::Zh) => "普通敌群，场内有 3 件补给".into(),
        (StandardSprint, Lang::En) => "Normal wave · 3 supplies".into(),
        (EliteBounty, lang) => {
            let sec = duration(game.hud().wave).min(BOUNTY_SECONDS);
            match lang {
                Lang::Zh => format!("{sec} 秒内击杀 2 名标记精英"),
                Lang::En => format!("Kill 2 marked elites in {sec}s"),
            }
        }
        (PantryIncident, Lang::Zh) => "守住中心 4 秒，离开会回退".into(),
        (PantryIncident, Lang::En) => "Hold center 4s · leaving drains it".into(),
        (CapitalGamble, Lang::Zh) => "敌人移速 +25% · 生命 +30%".into(),
        (CapitalGamble, Lang::En) => "Foes gain 25% speed, 30% HP".into(),
        (ServerAnomaly, Lang::Zh) => "液氮和电池的反应伤害翻倍".into(),
        (ServerAnomaly, Lang::En) => "Ice and battery damage x2".into(),
        (DoubleTrouble, Lang::Zh) => "击杀两位首领，各有 65% 生命".into(),
        (DoubleTrouble, Lang::En) => "Kill both bosses at 65% HP each".into(),
    }
}

fn prize(kind: RouteForkKind) -> Phrase {
    use RouteForkKind::*;
    match kind {
        StandardSprint => Phrase::new("+15% on wave income", "本波收入 +15%"),
        EliteBounty => Phrase::new("T3 plugin or macro / 40 coins", "T3 插件，满槽转宏或 40 币"),
        PantryIncident => Phrase::new("Full shield + T2-T4 item", "回满护盾 + T2~T4 道具"),
        CapitalGamble => Phrase::new(
            "+100 coins · -25% debt · 30% off",
            "+100 币 · 清 25% 债 · 商店七折",
        ),
        ServerAnomaly => Phrase::new("Double XP · shield +50%", "双倍经验 · 回 50% 护盾"),
        DoubleTrouble => Phrase::new("2 T4 drops · auto-loot at end", "2 件 T4，波末自动拾取"),
    }
}

fn art_live(g: &Game) -> bool {
    g.screen == Screen::Arena && g.hud.phase == Phase::Shop && g.route_picker.is_some()
}

fn art(game: &Game, slot: u8) -> Option<SlotEntryData> {
    use RouteForkKind::*;
    let (kind, tier) = match *game.route_forks.get(usize::from(slot))? {
        StandardSprint => (EntryKind::Item(ItemId::Interest), 1),
        EliteBounty => (EntryKind::Enemy(EnemyId::Runner), 3),
        PantryIncident => (EntryKind::Item(ItemId::CatCoffee), 2),
        CapitalGamble => (
            EntryKind::SpecialBoss(crate::sim::BossRole::DebtCollector),
            3,
        ),
        ServerAnomaly => (EntryKind::Item(ItemId::IceSeed), 2),
        DoubleTrouble => (EntryKind::Enemy(EnemyId::Butcher), 4),
    };
    Some(SlotEntryData {
        kind,
        tier,
        met: true,
        picked: game.route_picker == Some(slot),
    })
}

// Narrow phones get three horizontal rows, landscape gets three columns.
fn safe_height() -> i32 {
    safe_area::current().content_height()
}

fn stacked(width: Fixed) -> bool {
    width < Fixed::from_int(660)
}

fn compact(width: Fixed) -> bool {
    is_compact(width) || stacked(width)
}

// Size the actual voxel viewport too. A tall phone can afford a larger
// portrait in each row while a short landscape must leave space for 2 lines.
fn portrait_size(width: Fixed) -> i32 {
    match (stacked(width), safe_height()) {
        (true, 400..) if width >= Fixed::from_int(354) => 76,
        (true, _) | (false, ..=249) => 44,
        (false, 250..=329) => 76,
        (false, _) => 104,
    }
}

#[compose]
pub(super) fn route_picker(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.route_picker().is_some() },
            position: Position::Absolute,
            top: ${ safe_area::current().top },
            left: ${ safe_area::current().left },
            width: ${ safe_area::current().width() },
            height: ${ safe_area::current().height() },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            container: true
        ) [
            HitTarget,
        ] {
            Column (
                width: @width { Dimension::px((width.to_int() - 12).clamp(1, 982)) },
                height: ${ Dimension::px((safe_height() - 12).clamp(184, 440)) },
                padding: @width { Padding::px(if compact(width) { 6 } else { 16 }) },
                row_gap: @width { if compact(width) { 4 } else { 12 } },
                column_gap: @width { if compact(width) { 4 } else { 12 } },
                align: AlignItems::Stretch,
                container: true
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: ColorToken::Primary,
                },
            ] {
                Row (width: Dimension::FULL, gap: 8, align: AlignItems::Center, shrink: 0) {
                    Text (
                        style: LABEL,
                        text_color: theme::COIN,
                        font_size: @width { if compact(width) { theme::TEXT_BODY } else { theme::TEXT_HEADLINE } },
                        height: @width { if compact(width) { 24 } else { 36 } },
                        text: ${ PICK }
                    )
                    Text (
                        style: STAT_LABEL,
                        min_width: 0,
                        height: Dimension::px(18),
                        text: ${ format_args!("W{}  /  {}s", game.hud().wave + 1, duration(game.hud().wave)) },
                        capacity: 28
                    )
                    View (
                        width: @width { if compact(width) { 66 } else { 104 } },
                        height: ${ if safe_height() < 300 { 24 } else { 36 } },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Secondary,
                            accent: ColorToken::Primary,
                        },
                        InteractionFeedback,
                    ] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: 18,
                            text: ${ i18n::BACK }
                        )
                    } on Tap { game.close_routes(); }
                }
                Row (
                    width: Dimension::FULL,
                    grow: 1,
                    min_height: 0,
                    direction: @width { if stacked(width) { FlexDirection::Column } else { FlexDirection::Row } },
                    row_gap: @width { if compact(width) { 4 } else { 12 } },
                    column_gap: @width { if compact(width) { 4 } else { 12 } },
                    align: AlignItems::Stretch
                ) {
                    walk ${ 0..3usize } with i by i {
                        route_card (game.clone(), i)
                    }
                }
                Text (
                    visible: ${ safe_height() >= 300 },
                    style: CAPTION,
                    height: Dimension::px(20),
                    shrink: 0,
                    text: ${
                        match game.input_mode() {
                            InputMode::Touch => TAP,
                            InputMode::Gamepad => PAD,
                            _ => KEYS,
                        }
                    }
                )
            }
        }
    }
}

#[compose]
fn route_card(game: model!(Game), i: usize) -> Entity {
    ui! {
        Row (
            grow: 1,
            min_width: 0,
            min_height: 0,
            direction: @width { if stacked(width) { FlexDirection::Row } else { FlexDirection::Column } },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            row_gap: @width { if compact(width) { 4 } else { 14 } },
            column_gap: @width { if compact(width) { 4 } else { 14 } },
            padding: @width { Padding::px(if compact(width) { 3 } else { 12 }) }
        ) [
            Surface {
                skin: Skin::Card,
                accent: ColorToken::Primary,
            },
            CardSlot {
                slot: i as u8,
                live: art_live,
            },
            CardEntry {
                slot: i as u8,
                resolve: art,
            },
            InteractionFeedback,
        ] {
            View (
                visible: ${ game.route_picker() == Some(i as u8) && game.input_mode() != InputMode::Touch },
                position: Position::Absolute,
                left: 0,
                top: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                Surface {
                    skin: Skin::CardSelected,
                    accent: theme::COIN,
                },
                Pulse {
                    game: game.clone(),
                    accent: theme::COIN,
                    period_ms: 1400,
                },
                IgnoreHitTest,
            ]
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: @width { if stacked(width) { Dimension::px(3) } else { Dimension::FULL } },
                height: @width { if stacked(width) { Dimension::FULL } else { Dimension::px(3) } },
                bg_color: ${ fork_meta(game.route_forks()[i]).2 }
            ) [
                IgnoreHitTest,
            ]
            View (
                width: @width { portrait_size(width) },
                height: @width {
                    if stacked(width) {
                        portrait_size(width)
                    } else {
                        (safe_height() - 185).clamp(portrait_size(width), 142)
                    }
                },
                shrink: 0,
                justify: JustifyContent::Center,
                align: AlignItems::Center
            ) [
                IgnoreHitTest,
            ] {
                View (visible: @width { portrait_size(width) == 44 }, width: 44, height: 44) [
                    IgnoreHitTest,
                ] {
                    card_model_entry (game.clone(), i as u8, Some(art), 44, 0, 0)
                }
                View (visible: @width { portrait_size(width) == 76 }, width: 76, height: 76) [
                    IgnoreHitTest,
                ] {
                    card_model_entry (game.clone(), i as u8, Some(art), 76, 0, 0)
                }
                View (visible: @width { portrait_size(width) == 104 }, width: 104, height: 104) [
                    IgnoreHitTest,
                ] {
                    card_model_entry (game.clone(), i as u8, Some(art), 104, 0, 0)
                }
            }
            Column (
                grow: 1,
                width: @width { if stacked(width) { Dimension::Auto } else { Dimension::FULL } },
                min_width: 0,
                min_height: 0,
                align: AlignItems::Stretch,
                justify: JustifyContent::Center,
                row_gap: @width {
                    if stacked(width) {
                        (safe_height() / 56 - 5).clamp(0, 6)
                    } else {
                        pick(width, 4, 12)
                    }
                }
            ) [
                IgnoreHitTest,
            ] {
                Row (
                    width: Dimension::FULL,
                    gap: 6,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) {
                    View (
                        visible: ${ game.input_mode() == InputMode::Keyboard && safe_height() >= 300 }
                    ) {
                        digit_cap ((i + 1) as u8)
                    }
                    Text (
                        style: LABEL,
                        height: ${
                            Dimension::px(
                                line_box(
                                    if safe_height() < 300 { theme::TEXT_CAPTION } else { theme::TEXT_BODY },
                                ),
                            )
                        },
                        font_size: ${ if safe_height() < 300 { theme::TEXT_CAPTION } else { theme::TEXT_BODY } },
                        text_color: ${ fork_meta(game.route_forks()[i]).2 },
                        text: ${ fork_meta(game.route_forks()[i]).0 }
                    )
                }
                Text (
                    style: CARD_NOTE,
                    width: Dimension::FULL,
                    height: @width { if stacked(width) { (safe_height() / 16).clamp(15, 28) } else { pick(width, 32, 40) } },
                    font_size: @width { if compact(width) { theme::TEXT_CAPTION } else { theme::TEXT_BODY } },
                    text_color: ColorToken::OnSurface,
                    text: ${ rule(&game, i) },
                    capacity: 128
                )
                View (
                    width: Dimension::FULL,
                    height: @width { if stacked(width) { (safe_height() / 14).clamp(16, 32) } else { pick(width, 36, 50) } },
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Well,
                        accent: ColorToken::Primary,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: CARD_NOTE,
                        width: Dimension::FULL,
                        height: Dimension::FULL,
                        font_size: @width { if compact(width) { theme::TEXT_CAPTION } else { theme::TEXT_BODY } },
                        text_color: theme::COIN,
                        text: ${ prize(game.route_forks()[i]) }
                    )
                }
            }
        } on Tap { game.start_route(i); }
    }
}
