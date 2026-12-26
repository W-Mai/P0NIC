//! Contracts use the native-resolution HUD. The same snapshot becomes a
//! receipt in the shop, even if the final kill and wave end share one tick.
use std::fmt;

use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;

use crate::i18n::Lang;
use crate::model::{Game, HudView, RouteView};
use crate::sim::Phase;
use crate::sim::route_fork::BountyPrize;
use crate::theme;
use crate::ui::pixel_bar::PixelBar;
use crate::ui::surface::{Skin, Surface, SurfaceTrim};
use crate::ui::widgets::{LABEL, METER_BAR, is_compact, pick, ratio};

pub(super) struct Label(pub Option<RouteView>, pub Lang, pub bool);

impl fmt::Display for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use RouteView::*;
        let Self(Some(view), lang, receipt) = *self else {
            return Ok(());
        };
        let tr = |en: &'static str, zh: &'static str| if lang == Lang::Zh { zh } else { en };
        match view {
            Sprint { bonus } => write!(f, "{} +{bonus}", tr("Pay", "本波加薪")),
            Bounty { kills, seconds } if seconds == 0 || receipt => {
                write!(f, "{} {kills}/2", tr("Expired", "悬赏超时"))
            }
            Bounty { kills, seconds } => write!(f, "{} {kills}/2  {seconds}s", tr("Hunt", "悬赏")),
            BountyPaid(prize) => f.write_str(match prize {
                BountyPrize::Plugin => tr("T3 installed", "T3 插件入环"),
                BountyPrize::Macro => tr("Hotfix gained", "获得热修复宏"),
                BountyPrize::Credits => tr("Full ring +40", "满槽折现 +40"),
                BountyPrize::None => tr("Bounty paid", "悬赏完成"),
            }),
            Capture { .. } if receipt => f.write_str(tr("Repair failed", "修复未完成")),
            Capture { tenths, inside } => {
                let verb = if inside {
                    tr("Hold", "修复")
                } else {
                    tr("Center", "回中心")
                };
                write!(f, "{verb} {}.{}/4s", tenths / 10, tenths % 10)
            }
            Repaired { tier: 0 } => f.write_str(tr("Repaired", "修复完成")),
            Repaired { tier } => write!(f, "{} + T{tier}", tr("Shield", "满盾")),
            Gamble { repaid: 0 } if receipt => f.write_str(tr("+100 · 30% off", "+100 币 · 七折")),
            Gamble { repaid } if receipt => write!(f, "{} +100  -{repaid}%", tr("Deal", "对赌")),
            Gamble { .. } => f.write_str(tr("Survive +100", "存活 +100 币")),
            Anomaly if receipt => f.write_str(tr("Shield +50%", "护盾 +50%")),
            Anomaly => f.write_str(tr("XP x2 · Env x2", "经验 x2 · 反应 x2")),
            Twins { kills } => write!(
                f,
                "{} {kills}/2",
                if receipt {
                    tr("Failed", "双王未清")
                } else {
                    tr("Bosses", "双王")
                }
            ),
            Drops { remaining } if remaining > 0 => {
                write!(f, "{} T4 x{remaining}", tr("Center", "中心"))
            }
            Drops { .. } => f.write_str(tr("Bosses · T4 x2", "双王已清 · T4 x2")),
        }
    }
}

pub(super) fn color(hud: HudView) -> ColorToken {
    use RouteView::*;
    match hud.route {
        Some(Bounty { seconds: 0..=5, .. }) => ColorToken::Error,
        Some(Capture { .. } | Twins { .. } | Bounty { .. }) if hud.phase != Phase::Arena => {
            ColorToken::Error
        }
        Some(Capture { inside: true, .. } | Repaired { .. } | BountyPaid(_) | Drops { .. }) => {
            ColorToken::Success
        }
        Some(Anomaly | Capture { .. }) => theme::METER_SHIELD,
        Some(Gamble { .. }) => theme::METER_DEBT,
        _ => theme::COIN,
    }
}

fn progress(hud: HudView) -> f32 {
    use RouteView::*;
    match hud.route {
        Some(Bounty { kills, .. } | Twins { kills }) => ratio(kills as i32, 2),
        Some(Capture { tenths, .. }) => ratio(tenths, 40),
        _ => 1.0,
    }
}

#[compose]
pub(super) fn objective(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.hud().phase == Phase::Arena && game.hud().route.is_some() && !game.stats_panel() },
            width: @width { if is_compact(width) || width < Fixed::from_int(940) { 127 } else { 233 } },
            padding: Padding::hv_px(5, 4),
            gap: 2,
            align: AlignItems::Stretch
        ) [
            Surface {
                skin: Skin::Plate,
                accent: ColorToken::Primary,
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
                text_color: ${ color(game.hud()) },
                text: ${ format_args!("{}", Label(game.hud().route, game.lang(), false)) },
                capacity: 72
            )
            PixelBar (
                visible: ${
                    matches!(
                        game.hud().route, Some(RouteView::Capture { .. } | RouteView::Twins { .. } |
                        RouteView::Bounty { seconds : 1.., .. })
                    )
                },
                style: METER_BAR,
                height: 6,
                track_color: theme::TRACK,
                fill_color: ${ color(game.hud()) },
                value: ${ progress(game.hud()) }
            )
        }
    }
}
