//! The same width and safe inset as vitals. The context button at the
//! bottom remains the only way to opt in to a further elite wave.
use super::*;
use crate::sim::{RoomBeat::*, RoomCue, RoomKind};

fn lines(cue: Option<RoomCue>, n: u8) -> [Phrase; 2] {
    use Phrase as P;
    match cue {
        Some(RoomCue::Door(RoomKind::CombatMeeting)) => [
            P::new("Meeting · mic", "会议室 · 话筒"),
            P::new("Stop the next wave", "打断可取消增援"),
        ],
        Some(RoomCue::Door(RoomKind::CombatPantry)) => [
            P::new("Pantry · circuit", "茶水间 · 电路"),
            P::new("Shock to escape", "短路可提前开门"),
        ],
        Some(RoomCue::Door(RoomKind::ServerRack)) => [
            P::new("Server · salvage", "机房 · 回收"),
            P::new("Save core or zap", "保机柜或清整列"),
        ],
        Some(RoomCue::Door(RoomKind::EliteTrial)) => [
            P::new("Elite trial", "精英试炼"),
            P::new("Exit between waves", "每拨后可离开"),
        ],
        Some(RoomCue::Active(Speech)) => [
            P::new("Silence the mic", "击杀话筒持有者"),
            P::new("Next wave", "增援倒计时"),
        ],
        Some(RoomCue::Active(Interrupted)) => [
            P::new("Mic off", "发言已打断"),
            P::new("Wave cancelled", "增援已取消"),
        ],
        Some(RoomCue::Active(Called)) => [
            P::new("Backup called", "增援已到场"),
            P::new("Collect their loot", "清场多收材料"),
        ],
        Some(RoomCue::Active(Circuit)) if n == 2 => [
            P::new("Foes in coffee", "敌人已踩咖啡"),
            P::new("Mark the battery!", "集火电池开门！"),
        ],
        Some(RoomCue::Active(Circuit)) if n == 1 => [
            P::new("Lure into coffee", "引敌踩咖啡"),
            P::new("Then hit battery", "再击碎电池"),
        ],
        Some(RoomCue::Active(Circuit)) => [
            P::new("Break a brewer", "击碎咖啡机"),
            P::new("Restore circuit", "补充导电咖啡"),
        ],
        Some(RoomCue::Active(Shorted)) => [
            P::new("Exit open", "门禁已短路"),
            P::new("Stay for loot", "留下清场领奖"),
        ],
        Some(RoomCue::Active(Spent)) => [
            P::new("Battery spent", "电池已耗尽"),
            P::new("Clear to exit", "清场开门"),
        ],
        Some(RoomCue::Active(Powered)) => [
            P::new("Mark to clear lane", "集火清除整列"),
            P::new("Spare for module", "保住机柜拿插件"),
        ],
        Some(RoomCue::Active(Salvage)) => [
            P::new("Core preserved", "机柜已保全"),
            P::new("Free module", "免费领取插件"),
        ],
        Some(RoomCue::Active(Overload)) => [
            P::new("Core spent", "机柜已过载"),
            P::new("Lane discharged", "通道已放电"),
        ],
        Some(RoomCue::Active(Trial)) => [
            P::new("Elite trial", "精英试炼"),
            P::new("Clear for a break", "清完本拨可离开"),
        ],
        Some(RoomCue::Active(Break)) => [
            P::new("Banked", "本轮已收"),
            P::new("Leave or continue", "出门或主动加班"),
        ],
        Some(RoomCue::Active(Left)) => [
            P::new("Walked out", "已提前离开"),
            P::new("No clear bonus", "放弃清场奖励"),
        ],
        Some(RoomCue::Ledger) => [
            P::new("Keep for rerolls", "留碎纸机可重抽"),
            P::new("Break · -15 debt", "击碎降债 15%"),
        ],
        Some(RoomCue::Active(Paid)) => [
            P::new("Ledger shredded", "账本已粉碎"),
            P::new("Debt reduced", "技术债已减少"),
        ],
        _ => [P::new("", ""); 2],
    }
}

fn detail(h: crate::model::HudView) -> String {
    let [_, line] = lines(h.room_cue, h.room_signal);
    if h.room_cue == Some(RoomCue::Active(Speech)) {
        format!("{}  {}s", line.get(), h.room_signal)
    } else {
        line.get().to_string()
    }
}
fn heading(h: crate::model::HudView) -> String {
    let [line, _] = lines(h.room_cue, h.room_signal);
    if h.room_cue == Some(RoomCue::Active(Break)) {
        format!("{}  +{}", line.get(), h.room_signal)
    } else {
        line.get().to_string()
    }
}
fn field_tip(h: crate::model::HudView) -> Phrase {
    use crate::data::EnemyId;
    use crate::sim::FieldCue::*;
    match h.field_cue {
        Some(Row | Column) => Phrase::new("Cross the strip", "横穿断电带"),
        Some(Echo) => Phrase::new("Lure foes in", "引敌入圈后撤"),
        Some(Relay) => match h.boss_name {
            Some(EnemyId::TheBurnout) => Phrase::new("Pad 0.5s · Cool", "站绿圈半秒降温"),
            Some(EnemyId::Golem) => Phrase::new("Pad 0.5s · Stop", "绿圈半秒断扫射"),
            Some(EnemyId::MergeHell) => Phrase::new("Pad 0.5s · Break", "绿圈半秒破架势"),
            Some(EnemyId::Tyrant) if h.max_shield > 0 => {
                Phrase::new("Pad 0.5s · +5", "绿圈半秒回护盾")
            }
            _ => Phrase::new("Hold pad 0.5s", "绿圈站半秒消弹"),
        },
        Some(Carrier) => Phrase::new("Kill purple mark", "击破紫标消弹"),
        None => Phrase::new("", ""),
    }
}

#[compose]
pub(super) fn field(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${
                game.hud().field_cue.is_some() && !game.stats_panel()
                    && game.cine() == crate::model::Cine::None
            },
            width: @width { header_pick(width, 127, 233) },
            padding: Padding::hv_px(5, 4),
            align: AlignItems::Stretch
        ) [
            Surface {
                skin: Skin::Plate,
                accent: theme::METER_SHIELD,
            },
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            IgnoreHitTest,
        ] {
            Text (
                style: LABEL,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                height: @width { pick(width, 16, 22) },
                text_color: ColorToken::OnSurface,
                text: ${ field_tip(game.hud()).get().to_string() },
                capacity: 64
            )
        }
    }
}

#[compose]
pub(super) fn brief(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${
                game.hud().room_cue.is_some() && !game.stats_panel()
                    && game.hud().boss_name.is_none()
            },
            width: @width { header_pick(width, 127, 233) },
            padding: Padding::hv_px(5, 4),
            gap: 2,
            align: AlignItems::Stretch
        ) [
            Surface {
                skin: Skin::Plate,
                accent: theme::METER_SHIELD,
            },
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            IgnoreHitTest,
        ] {
            Text (
                style: LABEL,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                height: @width { pick(width, 16, 22) },
                text_color: theme::COIN,
                text: ${ heading(game.hud()) },
                capacity: 96
            )
            Text (
                style: LABEL,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                height: @width { pick(width, 16, 22) },
                text_color: ColorToken::OnSurface,
                text: ${ detail(game.hud()) },
                capacity: 96
            )
        }
    }
}
