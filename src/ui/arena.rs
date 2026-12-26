//! Arena screen: the four-layer stage (ground, voxel viewport, fx, HUD) plus
//! the stats panel and the level-up / shop / pause overlays.
//!
//! The HUD keeps the battlefield centre clear: vitals and run state sit on a
//! plate along the top edge, the weapon strip along the bottom edge, and the
//! boss meter hangs under the top plate only while a boss is alive.

use mirui::core::i18n::Phrase;
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::widgets::{ParagraphStyle, Text, TextAlign, TextOverflow, TextVerticalAlign};
use mirui::ui::{HitTarget, IgnoreHitTest, InteractionFeedback};

use crate::data::{EnemyId, SPELL_CARDS, SpellCard, Stat, TransformTag};
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::model::{
    ContextPrompt, Game, RingSlotKind, SURFACE_BUFF_AMERICANO, SURFACE_BUFF_COFFEE,
    SURFACE_BUFF_CRYO, SURFACE_BUFF_STEAM, Screen, ToastEntry, ToastKind,
};
use crate::sim::{ElementReactionKind, OfferKind, Phase, PropSurpriseKind};
use crate::theme;
use crate::ui::circuit::{ring_slot_accent, ring_slot_phrase};
use crate::ui::levelup::levelup;
use crate::ui::live::{Glint, Pulse};
use crate::ui::minimap::{full_floor_map, tower_minimap};
use crate::ui::pause::pause;
use crate::ui::pixel_bar::{EmblemDock, GaugeRail, GaugeStyle, GoldCapsule, PixelBar};
use crate::ui::route::objective;
use crate::ui::shop::shop;
use crate::ui::surface::{Skin, Surface, SurfaceTrim};
use crate::ui::touch_hud::{touch_action_arc, touch_quick_turn_button, virtual_joystick};
use crate::ui::widgets::{
    CAPTION, CAPTION_START, HudGlyph, HudGlyphKind, HudGlyphStyle, LABEL, METER_BAR, PROMPT_ACTIVE,
    PROMPT_AIM, PROMPT_CAMERA, PROMPT_DASH, PROMPT_MACRO, PROMPT_PAUSE, PROMPT_STATS, PromptKind,
    TITLE, TechIcon, is_compact, key_cap, line_box, pad, pick, prompt_cap, prompt_text, ratio,
    tier_pips,
};

/// Marker on the top-left vitals plate for layout tests without requiring text headers.
#[component]
pub struct VitalsPlate;

/// Marker on the Boss Banter speech bubble beneath the Boss HP plate/strip.
#[component]
pub struct BossBanterBubble;

fn hud_heart_glyph(game: &Game, theme: &Theme) -> HudGlyphStyle {
    let low = game.hud.max_hp > 0 && game.hud.hp * 10 < game.hud.max_hp * 3;
    let primary = if low {
        theme.resolve(ColorToken::Error)
    } else {
        Color::rgb(255, 86, 118)
    };
    HudGlyphStyle {
        kind: HudGlyphKind::Heart,
        primary,
        highlight: Color::rgb(255, 224, 232),
        shade: Color::rgb(176, 36, 68),
        shadow: Some(Color::rgba(8, 8, 18, 165)),
    }
}

fn hud_shield_glyph(_game: &Game, theme: &Theme) -> HudGlyphStyle {
    let cyan = theme.resolve(theme::METER_SHIELD);
    HudGlyphStyle {
        kind: HudGlyphKind::Shield,
        primary: cyan,
        highlight: Color::rgb(228, 252, 255),
        shade: Color::rgb(42, 126, 168),
        shadow: Some(Color::rgba(8, 8, 18, 165)),
    }
}

fn hud_debt_glyph(game: &Game, theme: &Theme) -> HudGlyphStyle {
    let alarm = game.hud.collector_eta.is_some();
    let primary = if alarm {
        theme.resolve(ColorToken::Error)
    } else {
        Color::rgb(255, 198, 66)
    };
    HudGlyphStyle {
        kind: HudGlyphKind::Debt,
        primary,
        highlight: Color::rgb(22, 14, 24),
        shade: Color::rgb(218, 118, 28),
        shadow: Some(Color::rgba(8, 8, 18, 200)),
    }
}

fn hud_wave_glyph(_game: &Game, theme: &Theme) -> HudGlyphStyle {
    let fg = theme.resolve(ColorToken::OnSurfaceVariant);
    HudGlyphStyle {
        kind: HudGlyphKind::WaveFlag,
        primary: fg,
        highlight: theme.resolve(ColorToken::OnSurface),
        shade: Color::rgb(96, 106, 146),
        shadow: Some(Color::rgba(8, 8, 18, 150)),
    }
}

fn hud_time_or_floor_glyph(game: &Game, theme: &Theme) -> HudGlyphStyle {
    if game.practice.is_none() && game.hud.tower_active && game.hud.tower_lockdown_secs == 0 {
        let cyan = theme.resolve(theme::METER_SHIELD);
        HudGlyphStyle {
            kind: HudGlyphKind::TowerFloor,
            primary: Color::rgb(138, 164, 218),
            highlight: cyan,
            shade: Color::rgb(78, 94, 140),
            shadow: Some(Color::rgba(8, 8, 18, 150)),
        }
    } else {
        let danger = game.hud.tower_lockdown_secs > 0;
        let primary = theme.resolve(if danger {
            ColorToken::Error
        } else {
            ColorToken::OnSurfaceVariant
        });
        HudGlyphStyle {
            kind: HudGlyphKind::Hourglass,
            primary,
            highlight: if danger {
                Color::rgb(255, 212, 160)
            } else {
                theme.resolve(theme::COIN)
            },
            shade: Color::rgb(112, 124, 166),
            shadow: Some(Color::rgba(8, 8, 18, 150)),
        }
    }
}

fn hud_materials_glyph(game: &Game, theme: &Theme) -> HudGlyphStyle {
    let compact = compact_header(Fixed::from_int(
        crate::ui::safe_area::current().content_width(),
    ));
    if game.practice.is_some() && compact {
        hud_kills_glyph(game, theme)
    } else {
        let gold = theme.resolve(theme::COIN);
        HudGlyphStyle {
            kind: HudGlyphKind::Coin,
            primary: gold,
            highlight: Color::rgb(255, 252, 206),
            shade: Color::rgb(176, 124, 34),
            shadow: Some(Color::rgba(8, 8, 18, 155)),
        }
    }
}

fn hud_kills_glyph(_game: &Game, theme: &Theme) -> HudGlyphStyle {
    let fg = theme.resolve(ColorToken::OnSurfaceVariant);
    HudGlyphStyle {
        kind: HudGlyphKind::Skull,
        primary: fg,
        highlight: theme.resolve(ColorToken::OnSurface),
        shade: fg,
        shadow: Some(Color::rgba(8, 8, 18, 150)),
    }
}

fn hud_foes_glyph(game: &Game, theme: &Theme) -> HudGlyphStyle {
    let active = game.hud.enemy_count > 0;
    let primary = if active {
        Color::rgb(246, 108, 118)
    } else {
        theme.resolve(ColorToken::OnSurfaceVariant)
    };
    HudGlyphStyle {
        kind: HudGlyphKind::Foes,
        primary,
        highlight: Color::rgb(255, 232, 182),
        shade: primary,
        shadow: Some(Color::rgba(8, 8, 18, 150)),
    }
}

fn hud_pause_glyph(game: &Game, theme: &Theme) -> HudGlyphStyle {
    let fg = theme.resolve(ColorToken::OnSurface);
    HudGlyphStyle {
        kind: if game.practice.is_some() {
            HudGlyphKind::Exit
        } else {
            HudGlyphKind::Pause
        },
        primary: fg,
        highlight: Color::rgb(255, 248, 224),
        shade: fg,
        shadow: Some(Color::rgba(8, 8, 18, 160)),
    }
}

fn hud_stats_glyph(game: &Game, theme: &Theme) -> HudGlyphStyle {
    let fg = theme.resolve(if game.stats_panel {
        ColorToken::Primary
    } else {
        ColorToken::OnSurface
    });
    let hi = theme.resolve(if game.stats_panel {
        theme::COIN
    } else {
        theme::METER_SHIELD
    });
    HudGlyphStyle {
        kind: HudGlyphKind::Stats,
        primary: fg,
        highlight: hi,
        shade: fg,
        shadow: Some(Color::rgba(8, 8, 18, 160)),
    }
}

fn hud_camera_glyph(game: &Game, theme: &Theme) -> HudGlyphStyle {
    if game.fx.rig.third_person {
        let cyan = theme.resolve(theme::METER_SHIELD);
        HudGlyphStyle {
            kind: HudGlyphKind::Camera3d,
            primary: cyan,
            highlight: Color::rgb(232, 252, 255),
            shade: Color::rgb(46, 128, 168),
            shadow: Some(Color::rgba(8, 10, 22, 170)),
        }
    } else {
        let fg = theme.resolve(ColorToken::OnSurface);
        let gold = theme.resolve(theme::COIN);
        HudGlyphStyle {
            kind: HudGlyphKind::Camera2d,
            primary: fg,
            highlight: gold,
            shade: Color::rgba(148, 164, 212, 160),
            shadow: Some(Color::rgba(8, 10, 22, 170)),
        }
    }
}

fn hud_aim_glyph(game: &Game, theme: &Theme) -> HudGlyphStyle {
    if game.hud.aim_manual {
        let gold = theme.resolve(ColorToken::Primary);
        HudGlyphStyle {
            kind: HudGlyphKind::AimManual,
            primary: gold,
            highlight: Color::rgb(255, 248, 200),
            shade: gold,
            shadow: Some(Color::rgba(8, 8, 18, 160)),
        }
    } else {
        let dim = theme.resolve(ColorToken::OnSurfaceVariant);
        let cyan = theme.resolve(theme::METER_SHIELD);
        HudGlyphStyle {
            kind: HudGlyphKind::AimAuto,
            primary: dim,
            highlight: cyan,
            shade: dim,
            shadow: Some(Color::rgba(8, 8, 18, 160)),
        }
    }
}

fn hud_blueprint_glyph(_game: &Game, theme: &Theme) -> HudGlyphStyle {
    let gold = theme.resolve(theme::COIN);
    HudGlyphStyle {
        kind: HudGlyphKind::Blueprint,
        primary: gold,
        highlight: Color::rgb(255, 252, 224),
        shade: Color::rgb(168, 114, 28),
        shadow: Some(Color::rgba(8, 8, 18, 170)),
    }
}

fn combo_tier_color(tier: u8) -> Color {
    match tier {
        1 => Color::rgb(250, 204, 21),
        2 => Color::rgb(249, 115, 22),
        3 => Color::rgb(232, 121, 249),
        _ => Color::rgb(255, 68, 92),
    }
}

fn combo_tier_phrase(tier: u8) -> Phrase {
    match tier {
        1 => i18n::COMBO_HOTFIX,
        2 => i18n::COMBO_ROLLBACK,
        3 => i18n::COMBO_FORCE_PUSH,
        _ => i18n::COMBO_P0,
    }
}

fn daily_mutator_phrase(mutator: Option<crate::sim::DailyMutator>) -> Phrase {
    match mutator {
        Some(crate::sim::DailyMutator::HighLeverage) => i18n::MUTATOR_HIGH_LEVERAGE,
        Some(crate::sim::DailyMutator::MiddlewareSurge) => i18n::MUTATOR_MIDDLEWARE_SURGE,
        Some(crate::sim::DailyMutator::SprintCadence) => i18n::MUTATOR_SPRINT_CADENCE,
        None => Phrase::new("", ""),
    }
}

fn boss_plate_accent(game: &crate::model::GameHandle) -> ColorToken {
    let hud = game.hud();
    if hud.boss_is_collector {
        ColorToken::Error
    } else if hud.boss_role == crate::sim::BossRole::LegacyMonolith {
        ColorToken::Success
    } else {
        theme::METER_BOSS
    }
}

fn hud_dash_glyph(game: &Game, theme: &Theme) -> HudGlyphStyle {
    let ready = game.hud.dash_ready_pct >= 100;
    let col = theme.resolve(if ready {
        theme::COIN
    } else {
        ColorToken::OnSurfaceVariant
    });
    HudGlyphStyle {
        kind: HudGlyphKind::Dash,
        primary: col,
        highlight: Color::rgb(255, 248, 204),
        shade: col,
        shadow: Some(Color::rgba(8, 8, 18, 160)),
    }
}

fn hud_active_tech_icon(game: &Game, _slot: usize) -> Option<usize> {
    game.hud
        .active_artifact
        .map(crate::materials::active_icon_index)
}

fn hud_macro_tech_icon(game: &Game, _slot: usize) -> Option<usize> {
    game.hud.macro_slot.map(crate::materials::macro_icon_index)
}

fn hud_ring_tech_icon(game: &Game, slot: usize) -> Option<usize> {
    match game.ring_slots.get(slot)?.kind {
        RingSlotKind::Middleware(id) => Some(crate::materials::middleware_icon_index(id)),
        _ => None,
    }
}
use crate::view::arena::paint::ArenaPainter;
use crate::view::arena::{effects::ArenaReadouts, layers};
use crate::view::menu::{CardEntry, CardSlot, SlotEntryData, card_model_entry};
use crate::view::models::EntryKind;

/// Vitals and run state share the top edge; the weapon strip takes the bottom.
const HUD_EDGE: i32 = theme::GAP_MD;
/// How long the opening wave/floor banner stays up, and its fade ramps.
const BANNER_MS: u64 = 3_800;
const BANNER_FADE_IN: u64 = 220;
const BANNER_FADE_OUT: u64 = 450;
/// The boss portrait's edge, and the card slot whose stage it borrows: the
/// last one, which no card screen uses while a fight is on.
const PORTRAIT: i32 = 32;
const BOSS_SLOT: u8 = 23;
/// One phase diamond's edge.
const DIAMOND: i32 = 9;
/// The off-screen boss arrow: how far in from the edge it sits, and its shape.
const ARROW_INSET: i32 = 18;
const ARROW_TIP: i32 = 10;
const ARROW_BACK: i32 = 8;
const ARROW_NOTCH: i32 = 3;
const ARROW_HALF: i32 = 8;

/// Banner opacity: ramp in, hold, ramp out across [`BANNER_MS`].
fn banner_alpha(elapsed: u64) -> u8 {
    let elapsed = elapsed.min(BANNER_MS);
    let a = if elapsed < BANNER_FADE_IN {
        (elapsed * 255 / BANNER_FADE_IN) as i32
    } else if elapsed > BANNER_MS - BANNER_FADE_OUT {
        ((BANNER_MS - elapsed) * 255 / BANNER_FADE_OUT) as i32
    } else {
        255
    };
    a.clamp(0, 255) as u8
}

/// The opening banner's wording, per language.
fn wave_banner_text(
    lang: Lang,
    wave: u32,
    tower: bool,
    floor: u8,
    lap: u8,
    stacked: bool,
) -> String {
    if tower {
        let sep = if stacked { "\n" } else { " · " };
        if floor == 7 {
            return match lang {
                Lang::Zh => format!("B2{sep}核心生产数据库"),
                Lang::En => format!("B2{sep}Core Prod Database"),
            };
        }
        if floor == 6 {
            return match lang {
                Lang::Zh if stacked => "404\n未定义虚空层".to_string(),
                Lang::Zh => "404 未定义虚空层".to_string(),
                Lang::En => format!("Floor 404{sep}Undefined Void"),
            };
        }
        if floor == 5 {
            return match lang {
                Lang::Zh => format!("5F{sep}纳斯达克敲钟塔"),
                Lang::En => format!("5F{sep}Nasdaq Bell Tower"),
            };
        }
        return match (lang, lap > 0) {
            (Lang::Zh, true) => format!("二周目 L{lap}{sep}第 {floor} 层"),
            (Lang::Zh, false) => format!("大厂爬塔{sep}第 {floor} 层"),
            (Lang::En, true) => format!("Victory Lap {lap}{sep}Floor {floor}F"),
            (Lang::En, false) => format!("Tower of Crunch{sep}Floor {floor}F"),
        };
    }
    match lang {
        Lang::Zh => format!("第 {wave} 波"),
        Lang::En => format!("Wave {wave}"),
    }
}

struct BannerLayout {
    left: i32,
    width: i32,
    top: i32,
    size: u16,
    stacked: bool,
}

impl BannerLayout {
    fn text_height(&self) -> i32 {
        line_box(self.size) * if self.stacked { 2 } else { 1 }
    }
}

/// Shared vertical anchor for non-blocking Arena celebration / story banners
/// (`Cine::StoryBeat`, 3-Piece Transform, Clean Architecture, Shop Robbed,
/// Tainted Unlock, and in-combat Achievement banners) so they always sit cleanly
/// below `hud_top`, the portrait Tower minimap, and compact boss strips.
pub(crate) fn arena_overlay_banner_top(game: &crate::model::GameHandle) -> i32 {
    let area = crate::ui::safe_area::current();
    let w = area.content_width();
    let h = area.content_height();
    let width = Fixed::from_int(w);
    if !is_compact(width) {
        return 154;
    }
    if area.portrait() || (w < 460 && h >= 420) {
        if game.hud().tower_active {
            144
        } else if plate_visible(game) {
            110
        } else {
            72
        }
    } else if plate_visible(game) {
        106
    } else if game.hud().tower_active && area.map_beside_timer() {
        80
    } else {
        74
    }
}

fn banner_layout(game: &crate::model::GameHandle) -> BannerLayout {
    let area = crate::ui::safe_area::current();
    let w = area.content_width();
    let width = Fixed::from_int(w);
    let mut layout = BannerLayout {
        left: 0,
        width: w,
        top: pick(width, 64, 154),
        size: crate::ui::widgets::title_size(width),
        stacked: false,
    };
    if !game.hud().tower_active {
        return layout;
    }
    // On short screens the opening plate has to clear the *player* as
    // well as the map. Split longer titles at the floor separator.
    if area.content_height() < 420 {
        let beside = game.input_mode() == InputMode::Touch && area.map_beside_timer();
        let (left, right, top) = if beside {
            // "Materials" replaces "Mats" at the compact width breakpoint.
            let margin = if w < crate::ui::widgets::COMPACT_WIDTH {
                298
            } else {
                326
            };
            (142, w - margin, 8)
        } else {
            // Below the timer, between vitals and the map.
            (142, w - 94, 60)
        };
        let span = right - left;
        return BannerLayout {
            left,
            width: span.max(1),
            top,
            size: if span >= 248 {
                theme::TEXT_BODY
            } else {
                theme::TEXT_CAPTION
            },
            stacked: span < 190,
        };
    }
    (layout.top, layout.size) = match w {
        // In portrait the map sits below the timer, ending at y=136.
        ..=459 => (144, theme::TEXT_CAPTION),
        460..=519 => (64, theme::TEXT_CAPTION),
        520..=959 => (pick(width, 62, 132), theme::TEXT_BODY),
        960..=1119 => (HUD_EDGE, theme::TEXT_BODY),
        _ => (HUD_EDGE, theme::TEXT_HEADLINE),
    };
    layout
}

fn entry_age(game: &crate::model::GameHandle) -> u64 {
    game.entry_title_ms()
        .map_or(u64::MAX, |start| game.clock_ms().saturating_sub(start))
}

/// Opening wave banner: under the HUD plates and above the fight, fading, and
/// never intercepting input.
#[compose]
fn wave_banner(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: ${ banner_layout(&game).top },
            left: ${ banner_layout(&game).left },
            width: ${ Dimension::px(banner_layout(&game).width) },
            align: AlignItems::Center,
            justify: JustifyContent::FlexStart,
            visible: ${
                game.hud().phase == Phase::Arena && game.hud().boss_name.is_none()
                    && game.hud().room_cue.is_none() && game.hud().field_cue.is_none()
                    && game.practice().is_none() && game.cine() == crate::model::Cine::None
                    && entry_age(&game) < BANNER_MS && banner_has_room(&game)
            }
        ) [
            IgnoreHitTest,
        ] {
            View (padding: Padding::hv_px(8, 3), align: AlignItems::Center) [
                IgnoreHitTest,
            ] {
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL,
                    visible: ${ game.hud().tower_active },
                    bg_color: theme::PLATE,
                    opacity: ${ banner_alpha(entry_age(&game)) }
                ) [
                    IgnoreHitTest,
                ]
                Text (
                    style: TITLE,
                    opacity: ${ banner_alpha(entry_age(&game)) },
                    font_size: ${ FontSize::pixels(banner_layout(&game).size) },
                    height: ${ Dimension::px(banner_layout(&game).text_height()) },
                    text: ${
                        wave_banner_text(
                            game.lang(),
                            game.hud().wave,
                            game.hud().tower_active,
                            game.hud().tower_floor,
                            game.hud().tower_lap,
                            banner_layout(&game).stacked,
                        )
                    },
                    capacity: 36
                )
            }
        }
    }
}

#[compose]
pub fn arena(game: model!(Game)) -> Entity {
    ui! {
        View (
            grow: 1,
            width: Dimension::FULL,
            height: Dimension::FULL,
            clip_children: true,
            container: true
        ) {
            layers (game.clone())
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) [
                ArenaReadouts {
                    game: game.clone(),
                },
                IgnoreHitTest,
            ]
            low_health_vignette (game.clone())
            hit_indicator (game.clone())
            combat_hud (game.clone())
            full_floor_map (game.clone())
            if ${ game.hud().phase == Phase::LevelUp } {
                levelup (game.clone())
            }
            if ${ game.hud().phase == Phase::Shop } {
                shop (game.clone())
            }
            loot_toast_feed (game.clone())
            if ${ game.paused() && !game.settings_ui().get().open } {
                pause (game.clone())
            }
        }
    }
}

#[compose]
fn combat_hud(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ !game.aftermath().holding() },
            position: Position::Absolute,
            top: ${ crate::ui::safe_area::current().top },
            left: ${ crate::ui::safe_area::current().left },
            width: ${ crate::ui::safe_area::current().width() },
            height: ${ crate::ui::safe_area::current().height() },
            container: true
        ) [
            IgnoreHitTest,
        ] {
            // Top HUD (vitals, stats inspector, run state & minimap) anchored to top edge.
            Column (
                visible: ${ !game.cine().hides_hud() },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                padding: @width { Padding::px(header_pick(width, 6, HUD_EDGE)) },
                row_gap: @width { header_pick(width, theme::GAP_XS, theme::GAP_SM) },
                column_gap: @width { header_pick(width, theme::GAP_XS, theme::GAP_SM) },
                container: true
            ) [
                IgnoreHitTest,
            ] {
                hud_top (game.clone())
            }
            // Bottom HUD (context interact card, weapon bar & controls) pinned
            // independently to bottom edge so an expanded stats panel can never
            // push the weapon bar off-screen.
            Column (
                visible: ${ !game.cine().hides_hud() },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: @width { Padding::px(pick(width, 6, HUD_EDGE)) },
                row_gap: @width { pick(width, theme::GAP_XS, theme::GAP_SM) },
                column_gap: @width { pick(width, theme::GAP_XS, theme::GAP_SM) },
                justify: JustifyContent::FlexEnd,
                container: true
            ) [
                IgnoreHitTest,
            ] {
                context_hover_card (game.clone())
                hud_bottom (game.clone())
            }
            boss_strip (game.clone())
            boss_banter_compact (game.clone())
            boss_arrow (game.clone())
            virtual_joystick (game.clone())
            touch_action_arc (game.clone())
            touch_quick_turn_button (game.clone())
            touch_context_card (game.clone())
            wave_banner (game.clone())
            transform_banner (game.clone())
            clean_arch_banner (game.clone())
            shop_robbed_banner (game.clone())
            tainted_unlock_banner (game.clone())
            // Centered absolute `[Tab]` stats inspector overlay so opening stats on
            // mid-width desktops (`960-1040px`) never pushes `GoldCapsule` off-screen.
            Column (
                visible: ${ game.stats_panel() && !game.cine().hides_hud() },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                padding: Padding::px(12),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                container: true
            ) [
                IgnoreHitTest,
            ] {
                stats_panel (game.clone())
            }
        }
    }
}

// The combat header has three independent groups. Narrow desktop windows
// can be tall enough for the full menus before they fit all three plates.
fn compact_header(width: Fixed) -> bool {
    is_compact(width) || width < Fixed::from_int(940)
}

fn header_pick<T: Copy>(width: Fixed, small: T, large: T) -> T {
    if compact_header(width) { small } else { large }
}

/// The boss gets the remaining width between vitals and the actual run
/// state, including the current language, counters and keyboard hints.
#[compose]
fn hud_top(game: model!(Game)) -> Entity {
    ui! {
        Row (
            width: Dimension::FULL,
            align: AlignItems::FlexStart,
            justify: JustifyContent::SpaceBetween,
            shrink: 0
        ) [
            IgnoreHitTest,
        ] {
            Column (
                gap: theme::GAP_SM,
                align: AlignItems::FlexStart
            ) [
                IgnoreHitTest,
            ] {
                // Concept-B top-left Vitals Dock: floor/build-themed riveted emblem + bottom XP bar
                // seamlessly paired with 3 floating single-row metallic pixel gauge rails (zero dead box!).
                Column (
                    gap: 3,
                    align: AlignItems::FlexStart,
                    shrink: 0
                ) [
                    VitalsPlate,
                    IgnoreHitTest,
                ] {
                    vitals (game.clone())
                }
                objective (game.clone())
                room_brief (game.clone())
                field_brief (game.clone())
                surface_buff_strip (game.clone())
            }
            Column (
                visible: ${ plate_visible(&game) && boss_strip_width(&game) == 0 },
                grow: 1,
                min_width: 0,
                row_gap: 4,
                padding: (Dimension::px(theme::GAP_SM), Dimension::px(0)),
                align: AlignItems::Center,
                container: true
            ) [
                IgnoreHitTest,
            ] {
                boss_plate (game.clone())
                boss_banter_bubble (game.clone())
            }
            Column (row_gap: 6, column_gap: 4, align: AlignItems::FlexEnd) {
                Row (gap: theme::GAP_XS, align: AlignItems::FlexStart) {
                    tower_minimap (game.clone(), true)
                    // Quick 1x / 2x combat speed toggle chip (`[T]` hotkey or click),
                    // matching Concept-B 1px cut-corner dark-steel hardware language.
                    Surface (
                        skin: Skin::Badge,
                        accent: ${ if game.fast_speed() { theme::COIN } else { theme::EDGE } },
                        height: @width { Dimension::px(header_pick(width, 28, 32)) },
                        padding: @width { Padding::hv_px(header_pick(width, 6, 8), 0) },
                        gap: 4,
                        shrink: 0,
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        InteractionFeedback,
                    ] on Tap { game.toggle_speed(); } {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${ if game.fast_speed() { theme::COIN } else { ColorToken::OnSurfaceVariant } },
                            text: ${ if game.fast_speed() { i18n::SPEED_2X } else { i18n::SPEED_1X } }
                        )
                        View (visible: @width { !compact_header(width) && game.input_mode() == InputMode::Keyboard }) {
                            key_cap ("T")
                        }
                    }
                    // Concept-B single-row floor/state-themed riveted metallic capsule:
                    // inline icon counters + engraved steel divider + integrated [||] Pause & [≡] Stats buttons!
                    Row (
                        height: @width { Dimension::px(header_pick(width, 28, 32)) },
                        padding: @width { Padding::hv_px(header_pick(width, 8, 11), 0) },
                        column_gap: @width { header_pick(width, 6, 9) },
                        row_gap: 0,
                        align: AlignItems::Center,
                        shrink: 0
                    ) [
                        GoldCapsule { game: game.clone() },
                    ] {
                        run_state (game.clone())
                        // Crisp 2px engraved metallic divider separating live counters from action buttons.
                        Row (
                            height: @width { Dimension::px(header_pick(width, 16, 19)) },
                            align: AlignItems::Stretch,
                            shrink: 0
                        ) [
                            IgnoreHitTest,
                        ] {
                            View (
                                width: Dimension::px(1),
                                height: Dimension::FULL,
                                bg_color: Color::rgba(7, 8, 16, 235),
                                shrink: 0
                            ) [
                                IgnoreHitTest,
                            ]
                            View (
                                width: Dimension::px(1),
                                height: Dimension::FULL,
                                bg_color: Color::rgba(118, 128, 174, 175),
                                shrink: 0
                            ) [
                                IgnoreHitTest,
                            ]
                        }
                        Row (gap: 4, align: AlignItems::Center, shrink: 0) {
                            View (
                                height: @width { Dimension::px(header_pick(width, 20, 22)) },
                                padding: @width { Padding::hv_px(header_pick(width, 4, 6), 0) },
                                gap: 4,
                                align: AlignItems::Center,
                                justify: JustifyContent::Center,
                                shrink: 0
                            ) [
                                Surface { skin: Skin::Badge, accent: theme::EDGE },
                                InteractionFeedback,
                            ] on Tap { game.toggle_pause(); } {
                                View (
                                    width: Dimension::px(11),
                                    height: Dimension::px(11),
                                    shrink: 0
                                ) [
                                    HudGlyph {
                                        game: game.clone(),
                                        resolve: hud_pause_glyph,
                                    },
                                    IgnoreHitTest,
                                ]
                                View (visible: @width { !compact_header(width) }) {
                                    prompt_cap (game.clone(), PROMPT_PAUSE)
                                }
                            }
                            View (
                                height: @width { Dimension::px(header_pick(width, 20, 22)) },
                                padding: @width { Padding::hv_px(header_pick(width, 4, 6), 0) },
                                gap: 4,
                                align: AlignItems::Center,
                                justify: JustifyContent::Center,
                                shrink: 0
                            ) [
                                Surface { skin: Skin::Badge, accent: theme::EDGE },
                                InteractionFeedback,
                            ] on Tap { game.toggle_stats(); } {
                                View (
                                    width: Dimension::px(13),
                                    height: Dimension::px(11),
                                    shrink: 0
                                ) [
                                    HudGlyph {
                                        game: game.clone(),
                                        resolve: hud_stats_glyph,
                                    },
                                    IgnoreHitTest,
                                ]
                                View (visible: @width { !compact_header(width) }) {
                                    prompt_cap (game.clone(), PROMPT_STATS)
                                }
                            }
                        }
                    }
                }
                // Ordered vertical column strictly beneath `GoldCapsule` (`gap = 6px`):
                // 0) KPI Heat Protocol & Endless Overtime mutator micro-badges (when active),
                // 1) Classic/BossRush wave progress + low-tier kill chain (`wave_feedback`),
                // 2) Localized Concept-B `Combo Heat` badge + 2px decay bar,
                // 3) Tower minimap — zero coordinate overlap!
                kpi_endless_badges (game.clone())
                wave_feedback (game.clone())
                SurfaceTrim (
                    visible: ${ game.hud().combo_tier > 0 },
                    direction: FlexDirection::Column,
                    accent_edge: Some(true),
                    accent_color: ${ Some(combo_tier_color(game.hud().combo_tier)) },
                    padding: Padding {
                        top: Dimension::px(3),
                        right: Dimension::px(9),
                        bottom: Dimension::px(3),
                        left: Dimension::px(9),
                    },
                    row_gap: 2,
                    align: AlignItems::Stretch
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: ColorToken::Primary,
                    },
                    IgnoreHitTest,
                ] {
                    Row (gap: 6, align: AlignItems::Center, justify: JustifyContent::SpaceBetween) [
                        IgnoreHitTest,
                    ] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                match game.hud().combo_tier {
                                    1 => Color::rgb(254, 240, 138),
                                    2 => Color::rgb(253, 186, 116),
                                    3 => Color::rgb(245, 208, 254),
                                    _ => Color::rgb(255, 198, 92),
                                }
                            },
                            text: ${ combo_tier_phrase(game.hud().combo_tier) }
                        )
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_BODY,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text_color: ColorToken::OnSurface,
                            text: ${ format_args!("{}x", game.hud().combo_count) },
                            capacity: 8
                        )
                    }
                    PixelBar (
                        width: Dimension::FULL,
                        height: Dimension::px(2),
                        border_radius: Fixed::ZERO,
                        track_color: theme::TRACK,
                        fill_color: ${ combo_tier_color(game.hud().combo_tier) },
                        value: ${ ratio(i32::from(game.hud().combo_timer_pct), 100) }
                    )
                }
                tower_minimap (game.clone(), false)
            }
        }
    }
}

fn flight_label(hud: &crate::model::HudView) -> &'static str {
    use crate::sim::Mobility;
    if hud.flight_tenths > 0 && hud.flight_tenths <= 15 {
        i18n::FLIGHT_LANDING.get()
    } else if hud.mobility == Mobility::Flight {
        i18n::FLIGHT_ACTIVE.get()
    } else if hud.flight_charge == Some(true) {
        i18n::FLIGHT_READY.get()
    } else if hud.mobility == Mobility::Hover {
        i18n::HOVER_ACTIVE.get()
    } else {
        i18n::FLIGHT_SPENT.get()
    }
}

/// Concept-B Top-Left Vitals: docked dynamic corporate-escape emblem badge +
/// corner level plate + bottom XP bar on the left, paired with 3 tight floating
/// metallic gauge rails (Segmented HP, Cyan Shield, Diagonal Hazard Tech Debt).
#[compose]
fn vitals(game: model!(Game)) -> Entity {
    ui! {
        Column (row_gap: 3, column_gap: 0, align: AlignItems::FlexStart, shrink: 0) [
            IgnoreHitTest,
        ] {
            Row (gap: 3, align: AlignItems::FlexStart, shrink: 0) [
                IgnoreHitTest,
            ] {
                // Left Column: Riveted Dynamic Emblem Dock (+ bolted corner Level plaque) + Bottom XP Bar.
                Column (row_gap: 2, column_gap: 0, align: AlignItems::Center, shrink: 0) [
                    IgnoreHitTest,
                ] {
                    View (
                        width: @width { Dimension::px(header_pick(width, 34, 52)) },
                        height: @width { Dimension::px(header_pick(width, 34, 52)) },
                        shrink: 0
                    ) [
                        EmblemDock { game: game.clone() },
                        IgnoreHitTest,
                    ]
                    // Slim recessed XP bar hugging the bottom of the emblem dock.
                    View (
                        width: @width { Dimension::px(header_pick(width, 34, 52)) },
                        height: @width { Dimension::px(header_pick(width, 6, 8)) },
                        shrink: 0
                    ) [
                        GaugeRail {
                            game: game.clone(),
                            kind: GaugeStyle::Xp,
                            has_socket: false,
                        },
                        IgnoreHitTest,
                    ]
                }

                // Right Column: 3 tightly stacked interlocking pixel gauge rails with full-width
                // bars and crisp 1px-outlined ArkPixel readouts painted straight over the fill!
                Column (
                    row_gap: @width { header_pick(width, 2, 3) },
                    column_gap: 0,
                    align: AlignItems::FlexStart,
                    shrink: 0
                ) [
                    IgnoreHitTest,
                ] {
                    // 1. Segmented Emerald HP Rail (always visible).
                    View (
                        width: @width { Dimension::px(header_pick(width, 90, 178)) },
                        height: @width { Dimension::px(header_pick(width, 16, 20)) },
                        shrink: 0
                    ) [
                        GaugeRail {
                            game: game.clone(),
                            kind: GaugeStyle::SegmentedHp,
                            has_socket: true,
                        },
                        IgnoreHitTest,
                    ] {
                        View (
                            position: Position::Absolute,
                            top: 0,
                            left: 0,
                            width: Dimension::FULL,
                            height: Dimension::FULL,
                            visible: ${ game.hud().max_hp > 0 && game.hud().hp * 10 < game.hud().max_hp * 3 }
                        ) [
                            Pulse {
                                game: game.clone(),
                                accent: ColorToken::Error,
                                period_ms: 680,
                            },
                            IgnoreHitTest,
                        ]
                        Row (
                            width: Dimension::FULL,
                            height: Dimension::FULL,
                            padding: Padding::px(2),
                            align: AlignItems::Center
                        ) [
                            IgnoreHitTest,
                        ] {
                            View (
                                width: @width { Dimension::px(header_pick(width, 14, 20)) },
                                height: Dimension::FULL,
                                align: AlignItems::Center,
                                justify: JustifyContent::Center,
                                shrink: 0
                            ) [
                                IgnoreHitTest,
                            ] {
                                View (
                                    width: @width { Dimension::px(header_pick(width, 10, 12)) },
                                    height: @width { Dimension::px(header_pick(width, 10, 12)) },
                                    shrink: 0
                                ) [
                                    HudGlyph {
                                        game: game.clone(),
                                        resolve: hud_heart_glyph,
                                    },
                                    IgnoreHitTest,
                                ]
                            }
                        }
                    }

                    // 2. Luminous Cyan Shield Rail (auto-hidden when 0!).
                    View (
                        visible: ${ game.hud().shield > 0 },
                        width: @width { Dimension::px(header_pick(width, 90, 178)) },
                        height: @width { Dimension::px(header_pick(width, 16, 18)) },
                        shrink: 0
                    ) [
                        GaugeRail {
                            game: game.clone(),
                            kind: GaugeStyle::Shield,
                            has_socket: true,
                        },
                        IgnoreHitTest,
                    ] {
                        Row (
                            width: Dimension::FULL,
                            height: Dimension::FULL,
                            padding: Padding::px(2),
                            align: AlignItems::Center
                        ) [
                            IgnoreHitTest,
                        ] {
                            View (
                                width: @width { Dimension::px(header_pick(width, 14, 20)) },
                                height: Dimension::FULL,
                                align: AlignItems::Center,
                                justify: JustifyContent::Center,
                                shrink: 0
                            ) [
                                IgnoreHitTest,
                            ] {
                                View (
                                    width: @width { Dimension::px(header_pick(width, 9, 11)) },
                                    height: @width { Dimension::px(header_pick(width, 9, 11)) },
                                    shrink: 0
                                ) [
                                    HudGlyph {
                                        game: game.clone(),
                                        resolve: hud_shield_glyph,
                                    },
                                    IgnoreHitTest,
                                ]
                            }
                        }
                    }

                    // 3. Diagonal Hazard-Striped Tech Debt Rail (auto-hidden when 0!).
                    View (
                        visible: ${ game.hud().debt_pct > 0 },
                        width: @width { Dimension::px(header_pick(width, 90, 178)) },
                        height: @width { Dimension::px(header_pick(width, 16, 18)) },
                        shrink: 0
                    ) [
                        GaugeRail {
                            game: game.clone(),
                            kind: GaugeStyle::HazardDebt,
                            has_socket: true,
                        },
                        IgnoreHitTest,
                    ] {
                        Row (
                            width: Dimension::FULL,
                            height: Dimension::FULL,
                            padding: Padding::px(2),
                            align: AlignItems::Center
                        ) [
                            IgnoreHitTest,
                        ] {
                            View (
                                width: @width { Dimension::px(header_pick(width, 14, 20)) },
                                height: Dimension::FULL,
                                align: AlignItems::Center,
                                justify: JustifyContent::Center,
                                shrink: 0
                            ) [
                                IgnoreHitTest,
                            ] {
                                View (
                                    width: @width { Dimension::px(header_pick(width, 9, 11)) },
                                    height: @width { Dimension::px(header_pick(width, 9, 11)) },
                                    shrink: 0
                                ) [
                                    HudGlyph {
                                        game: game.clone(),
                                        resolve: hud_debt_glyph,
                                    },
                                    IgnoreHitTest,
                                ]
                            }
                        }
                    }
                }
            }

            // Concept-B 1px cut-corner dark-steel status micro-badges row (wraps cleanly within
            // the 233px / compact vitals footprint; houses audit ETA so compact 90px Debt rail never collides).
            Row (
                visible: ${
                    let hud = game.hud();
                    hud.collector_eta.is_some() || hud.tainted || hud.clean_arch_ready
                        || hud.blueprint_pm || hud.resign_tenths > 0
                        || hud.mobility != crate::sim::Mobility::Ground || hud.flight_charge.is_some()
                        || hud.transformations != 0 || hud.daily_mutator.is_some()
                        || hud.hidden_floor_hint.floor_5f_ready || hud.hidden_floor_hint.floor_404_primed
                        || hud.hidden_floor_hint.floor_b2_primed
                },
                width: @width { Dimension::px(header_pick(width, 127, 233)) },
                wrap: FlexWrap::Wrap,
                row_gap: 3,
                column_gap: 4,
                align: AlignItems::Center
            ) [
                IgnoreHitTest,
            ] {
                // Audit Collector countdown micro-badge (moved outside compact Debt rail to prevent `%` collision!).
                View (
                    visible: ${ game.hud().collector_eta.is_some() },
                    padding: Padding::hv_px(5, 1),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: ColorToken::Error,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::Error,
                        text: ${
                            match game.hud().collector_eta {
                                Some(0) => i18n::AUDIT_STANDBY.get().to_string(),
                                Some(n) => format!("{} {n}s", i18n::AUDIT_INCOMING.get()),
                                None => String::new(),
                            }
                        },
                        capacity: 20
                    )
                }
                View (
                    visible: ${ game.hud().tainted },
                    padding: Padding::hv_px(5, 1),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: ColorToken::Tertiary,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::Tertiary,
                        text: ${ i18n::TAINTED_HUD_PILL }
                    )
                }
                View (
                    visible: ${ game.hud().clean_arch_ready },
                    padding: Padding::hv_px(5, 1),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: ColorToken::Success,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::Success,
                        text: ${ i18n::CLEAN_ARCH_PILL }
                    )
                }
                // Blueprint fragment counter paired with a crisp 9x9 pixel blueprint scroll icon!
                Row (
                    visible: ${ game.hud().blueprint_pm },
                    padding: Padding::hv_px(5, 1),
                    gap: 3,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: theme::COIN,
                    },
                    IgnoreHitTest,
                ] {
                    View (
                        width: Dimension::px(10),
                        height: Dimension::px(10),
                        shrink: 0
                    ) [
                        HudGlyph {
                            game: game.clone(),
                            resolve: hud_blueprint_glyph,
                        },
                        IgnoreHitTest,
                    ]
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${ format_args!("{}/4", game.hud().blueprint_frags) },
                        capacity: 8
                    )
                }
                // Daily Tower deterministic flavor mutator micro-badge.
                View (
                    visible: ${ game.hud().daily_mutator.is_some() },
                    padding: Padding::hv_px(5, 1),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: ColorToken::Tertiary,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::Tertiary,
                        text: ${ daily_mutator_phrase(game.hud().daily_mutator) }
                    )
                }
                // Subtle hidden-floor progress signals (`5F READY`, `404 SIGNAL`, `B2 SIGNAL`).
                View (
                    visible: ${ game.hud().hidden_floor_hint.floor_5f_ready },
                    padding: Padding::hv_px(5, 1),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: theme::COIN,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${ i18n::HINT_5F_READY }
                    )
                }
                View (
                    visible: ${ game.hud().hidden_floor_hint.floor_404_primed },
                    padding: Padding::hv_px(5, 1),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: theme::TIER[2],
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::TIER[2],
                        text: ${ i18n::HINT_404_PRIMED }
                    )
                }
                View (
                    visible: ${ game.hud().hidden_floor_hint.floor_b2_primed },
                    padding: Padding::hv_px(5, 1),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: ColorToken::Secondary,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::Secondary,
                        text: ${ i18n::HINT_B2_PRIMED }
                    )
                }
                Surface (
                    visible: ${
                        game.hud().mobility != crate::sim::Mobility::Ground
                            || game.hud().flight_charge.is_some()
                    },
                    skin: Skin::Badge,
                    accent: ${
                        if (1..=15).contains(&game.hud().flight_tenths) {
                            ColorToken::Error
                        } else {
                            ColorToken::Tertiary
                        }
                    },
                    padding: Padding::hv_px(5, 1),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    IgnoreHitTest,
                ] {
                    Row (gap: 3, align: AlignItems::Center) [
                        IgnoreHitTest,
                    ] {
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${
                                if (1..=15).contains(&game.hud().flight_tenths) {
                                    ColorToken::Error
                                } else {
                                    ColorToken::Tertiary
                                }
                            },
                            text: ${ flight_label(&game.hud()) }
                        )
                        Text (
                            visible: ${ game.hud().flight_tenths > 0 },
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${ if game.hud().flight_tenths <= 15 { ColorToken::Error } else { ColorToken::Success } },
                            text: ${ format_args!("{}.{}s", game.hud().flight_tenths / 10, game.hud().flight_tenths % 10) },
                            capacity: 8
                        )
                    }
                }
                View (
                    visible: ${ game.hud().resign_tenths > 0 },
                    padding: Padding::hv_px(5, 1),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Badge,
                        accent: ColorToken::Tertiary,
                    },
                    IgnoreHitTest,
                ] {
                    Row (gap: 3, align: AlignItems::Center) [
                        IgnoreHitTest,
                    ] {
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::Tertiary,
                            text: ${ i18n::RESIGN_PHASE_PILL }
                        )
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::Tertiary,
                            text: ${ format_args!("{}.{}s", game.hud().resign_tenths / 10, game.hud().resign_tenths % 10) },
                            capacity: 8
                        )
                    }
                }
                walk ${ 0..TransformTag::COUNT } with idx by idx {
                    View (
                        visible: ${ (game.hud().transformations & TransformTag::ALL[idx].bit()) != 0 },
                        padding: Padding::hv_px(5, 1),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Badge,
                            accent: theme::COIN,
                        },
                        IgnoreHitTest,
                    ] {
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: ${ i18n::phrase(TransformTag::ALL[idx].def().short) }
                        )
                    }
                }
            }
        }
    }
}

fn run_state_materials(game: &crate::model::GameHandle) -> i64 {
    let compact = compact_header(Fixed::from_int(
        crate::ui::safe_area::current().content_width(),
    ));
    if game.practice().is_some() && compact {
        i64::from(game.hud().kills)
    } else {
        i64::from(game.hud().materials)
    }
}

/// Concept-B single-row inline counters (`[⚑ 5] · [🏢 2F] · [🪙 185] · [💀 42] · [👾 0]`).
#[compose]
fn run_state(game: model!(Game)) -> Entity {
    ui! {
        Row (
            column_gap: @width { header_pick(width, 5, 8) },
            align: AlignItems::Center,
            shrink: 0
        ) [
            IgnoreHitTest,
        ] {
            // Wave
            Row (gap: 3, align: AlignItems::Center, shrink: 0) {
                View (
                    width: @width { Dimension::px(header_pick(width, 10, 12)) },
                    height: @width { Dimension::px(header_pick(width, 10, 12)) },
                    shrink: 0
                ) [
                    HudGlyph {
                        game: game.clone(),
                        resolve: hud_wave_glyph,
                    },
                    IgnoreHitTest,
                ]
                Text (
                    style: LABEL,
                    font_size: @width { header_pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    height: @width {
                        Dimension::px(
                            header_pick(width, line_box(theme::TEXT_CAPTION), line_box(theme::TEXT_BODY)),
                        )
                    },
                    text: ${ format_args!("{}", game.hud().wave) },
                    capacity: 8
                )
            }
            View (
                width: Dimension::px(2),
                height: Dimension::px(2),
                bg_color: theme::EDGE_SOFT,
                shrink: 0
            ) [
                IgnoreHitTest,
            ]
            // Tower Floor / Timer
            Row (gap: 3, align: AlignItems::Center, shrink: 0) {
                View (
                    width: @width { Dimension::px(header_pick(width, 10, 12)) },
                    height: @width { Dimension::px(header_pick(width, 10, 12)) },
                    shrink: 0
                ) [
                    HudGlyph {
                        game: game.clone(),
                        resolve: hud_time_or_floor_glyph,
                    },
                    IgnoreHitTest,
                ]
                Text (
                    style: LABEL,
                    font_size: @width { header_pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    height: @width {
                        Dimension::px(
                            header_pick(width, line_box(theme::TEXT_CAPTION), line_box(theme::TEXT_BODY)),
                        )
                    },
                    text_color: ${
                        if game.hud().tower_lockdown_secs > 0 {
                            ColorToken::Error
                        } else {
                            ColorToken::OnSurface
                        }
                    },
                    text: ${
                        if game.practice() == Some(crate::model::Exercise::Retry) {
                            let _ = game.revision();
                            game.read(|g| {
                                let d = g
                                    .sim
                                    .drill
                                    .unwrap_or(crate::sim::Rehearsal {
                                        remaining: Fixed::ZERO,
                                        lead: Fixed::ZERO,
                                        avoided: None,
                                    });
                                match d.avoided {
                                    Some(true) => Phrase::new("OK", "躲开").get().into(),
                                    Some(false) => Phrase::new("Hit", "命中").get().into(),
                                    None => {
                                        let t = (d.remaining * 10).ceil().to_int();
                                        format!("{}.{}", t / 10, t % 10)
                                    }
                                }
                            })
                        } else if game.practice() == Some(crate::model::Exercise::Sandbox) {
                            Phrase::new("SANDBOX", "靶场").get().to_string()
                        } else if game.practice().is_some() {
                            format!("{}s", game.practice_seconds())
                        } else if game.hud().tower_active {
                            if game.hud().tower_lockdown_secs > 0 {
                                format!("{}s", game.hud().tower_lockdown_secs)
                            } else {
                                let fl = match game.hud().tower_floor {
                                    7 => "B2".to_string(),
                                    6 => "404".to_string(),
                                    f => format!("{f}F"),
                                };
                                if game.hud().daily_run {
                                    format!("{}·{fl}", i18n::DAILY_HUD_BADGE.get())
                                } else if game.hud().tower_lap > 0 {
                                    format!("L{}·{fl}", game.hud().tower_lap)
                                } else {
                                    fl
                                }
                            }
                        } else {
                            format!(
                                "{}.{}", game.hud().time_left_tenths / 10, game.hud().time_left_tenths % 10
                            )
                        }
                    },
                    capacity: 16
                )
            }
            View (
                width: Dimension::px(2),
                height: Dimension::px(2),
                bg_color: theme::EDGE_SOFT,
                shrink: 0
            ) [
                IgnoreHitTest,
            ]
            // Materials (Gold Coin)
            Row (gap: 3, align: AlignItems::Center, shrink: 0) {
                View (
                    width: @width { Dimension::px(header_pick(width, 10, 12)) },
                    height: @width { Dimension::px(header_pick(width, 10, 12)) },
                    shrink: 0
                ) [
                    HudGlyph {
                        game: game.clone(),
                        resolve: hud_materials_glyph,
                    },
                    IgnoreHitTest,
                ]
                Text (
                    style: LABEL,
                    font_size: @width { header_pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                    height: @width {
                        Dimension::px(
                            header_pick(width, line_box(theme::TEXT_CAPTION), line_box(theme::TEXT_BODY)),
                        )
                    },
                    text_color: theme::COIN,
                    text: ${ format_args!("{}", run_state_materials(& game)) },
                    capacity: 12
                )
            }
            View (
                visible: @width { !compact_header(width) },
                width: Dimension::px(2),
                height: Dimension::px(2),
                bg_color: theme::EDGE_SOFT,
                shrink: 0
            ) [
                IgnoreHitTest,
            ]
            // Kills (Desktop)
            Row (
                visible: @width { !compact_header(width) },
                gap: 3,
                align: AlignItems::Center,
                shrink: 0
            ) {
                View (
                    width: Dimension::px(12),
                    height: Dimension::px(12),
                    shrink: 0
                ) [
                    HudGlyph {
                        game: game.clone(),
                        resolve: hud_kills_glyph,
                    },
                    IgnoreHitTest,
                ]
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_BODY,
                    height: Dimension::px(line_box(theme::TEXT_BODY)),
                    text: ${ format_args!("{}", game.hud().kills) },
                    capacity: 12
                )
            }
            View (
                visible: @width { !compact_header(width) },
                width: Dimension::px(2),
                height: Dimension::px(2),
                bg_color: theme::EDGE_SOFT,
                shrink: 0
            ) [
                IgnoreHitTest,
            ]
            // Active Foes (Desktop)
            Row (
                visible: @width { !compact_header(width) },
                gap: 3,
                align: AlignItems::Center,
                shrink: 0
            ) {
                View (
                    width: Dimension::px(12),
                    height: Dimension::px(12),
                    shrink: 0
                ) [
                    HudGlyph {
                        game: game.clone(),
                        resolve: hud_foes_glyph,
                    },
                    IgnoreHitTest,
                ]
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_BODY,
                    height: Dimension::px(line_box(theme::TEXT_BODY)),
                    text: ${ format_args!("{}", game.hud().enemy_count) },
                    capacity: 12
                )
            }
        }
    }
}

fn boss_title(game: &crate::model::GameHandle) -> Phrase {
    match game.hud().boss_role {
        crate::sim::BossRole::DebtCollector => i18n::DEBT_COLLECTOR,
        crate::sim::BossRole::NasdaqBehemoth => i18n::NASDAQ_BEHEMOTH,
        crate::sim::BossRole::Undefined404 => i18n::UNDEFINED_404,
        crate::sim::BossRole::LegacyMonolith => i18n::LEGACY_MONOLITH,
        _ => boss_name(game),
    }
}

// The full plate obscures the player on a short phone and clips into
// the minimap on a tall one. Use the opening title's space during fights.
fn boss_below_timer() -> bool {
    let area = crate::ui::safe_area::current();
    area.portrait() || area.content_width() < 398
}

fn boss_strip_width(game: &crate::model::GameHandle) -> i32 {
    let area = crate::ui::safe_area::current();
    let w = area.content_width();
    if !compact_header(Fixed::from_int(w)) {
        return 0;
    }
    if boss_below_timer() {
        return (w - if game.hud().tower_active { 230 } else { 146 }).clamp(1, 208);
    }
    let beside =
        game.hud().tower_active && game.input_mode() == InputMode::Touch && area.map_beside_timer();
    let groups = if w < crate::ui::widgets::COMPACT_WIDTH {
        334
    } else {
        366
    };
    (w - groups - if beside { 86 } else { 0 }).min(228)
}

#[compose]
fn boss_strip(game: model!(Game)) -> Entity {
    ui! {
        Surface (
            visible: ${ plate_visible(&game) && boss_strip_width(&game) > 0 },
            skin: Skin::Alert,
            accent: ${ boss_plate_accent(&game) },
            direction: FlexDirection::Column,
            position: Position::Absolute,
            left: 136,
            top: ${ if boss_below_timer() { 60 } else { 6 } },
            width: ${ Dimension::px(boss_strip_width(&game)) },
            height: Dimension::px(42),
            padding: Padding::px(4),
            gap: 2,
            align: AlignItems::Stretch
        ) [
            SurfaceTrim {
                left_pillar: Some(false),
                accent_edge: Some(true),
                accent_band: Some(false),
                ..Default::default()
            },
            IgnoreHitTest,
        ] {
            Row (width: Dimension::FULL, gap: 4, align: AlignItems::Center) {
                Text (
                    visible: ${ !game.hud().boss_staggered },
                    style: CARD_NAME,
                    font_size: theme::TEXT_CAPTION,
                    grow: 1,
                    min_width: 0,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if game.hud().boss_is_collector {
                            ColorToken::Error
                        } else if game.hud().boss_role == crate::sim::BossRole::LegacyMonolith {
                            ColorToken::Success
                        } else {
                            theme::COIN
                        }
                    },
                    text: ${
                        let width = boss_strip_width(&game);
                        if game.hud().boss_is_collector && width < 212 {
                            Phrase::new("Audit", "审计官")
                        } else {
                            boss_title(&game)
                        }
                    },
                    capacity: 48
                )
                Text (
                    visible: ${ game.hud().boss_staggered || boss_strip_width(&game) >= 154 },
                    style: CARD_NAME,
                    font_size: theme::TEXT_CAPTION,
                    grow: 1,
                    min_width: 0,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        if game.hud().boss_staggered {
                            theme::METER_SHIELD
                        } else {
                            ColorToken::OnSurfaceVariant
                        }
                    },
                    text: ${
                        if !game.hud().boss_staggered {
                            active_spell_name(&game)
                        } else if boss_strip_width(&game) < 154 {
                            Phrase::new("x1.6", "x1.6")
                        } else {
                            i18n::BSOD_STAGGER
                        }
                    },
                    capacity: 64
                )
                Text (
                    visible: ${ boss_strip_width(&game) >= 112 || !game.hud().boss_is_collector },
                    style: CAPTION,
                    shrink: 0,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ format_args!("{}", phase_badge(& game)) },
                    capacity: 8
                )
            }
            Row (width: Dimension::FULL, gap: 2) {
                walk ${ 0..meter_segments(&game) } with slot by slot {
                    boss_segment (game.clone(), slot)
                }
            }
            PixelBar (
                width: Dimension::FULL,
                style: METER_BAR,
                height: Dimension::px(theme::METER_H_THIN),
                track_color: theme::TRACK,
                fill_color: ${ if game.hud().boss_staggered { theme::METER_SHIELD } else { theme::COIN } },
                value: ${ ratio(game.hud().boss_posture_pct, 100) }
            )
        }
    }
}

/// Boss meter, centred flush under the top edge while a boss is alive.
/// The boss plate itself: the boss's portrait at the left, its name and
/// current spell card on the top line, and under them a health bar cut into one
/// segment per spell card, so the fight reads as phases instead of one draining
/// line. The plate steps aside while the boss's entrance plays.
#[compose]
fn boss_plate(game: model!(Game)) -> Entity {
    ui! {
        Surface (
            visible: ${ plate_visible(&game) },
            skin: Skin::Alert,
            accent: ${ boss_plate_accent(&game) },
            shrink: 0,
            padding: (Dimension::px(theme::GAP_MD), Dimension::px(theme::GAP_SM)),
            width: Dimension::FULL,
            max_width: 500
        ) [
            SurfaceTrim {
                left_pillar: Some(false),
                accent_edge: Some(true),
                accent_band: Some(true),
                ..Default::default()
            },
            Pulse {
                game: game.clone(),
                accent: ColorToken::Error,
                period_ms: 900,
            },
            IgnoreHitTest,
        ] {
            Row (width: Dimension::FULL, gap: theme::GAP_SM, align: AlignItems::Center) {
                View (visible: @width { width >= Fixed::from_int(320) }, shrink: 0) {
                    boss_portrait (game.clone())
                }
                Column (
                    grow: 1,
                    min_width: 0,
                    gap: theme::GAP_XS,
                    align: AlignItems::Stretch
                ) {
                    Row (width: Dimension::FULL, gap: theme::GAP_SM, align: AlignItems::Center) {
                        Text (
                            style: LABEL,
                            shrink: 0,
                            font_size: theme::TEXT_BODY,
                            text_color: ${
                                if game.hud().boss_is_collector {
                                    ColorToken::Error
                                } else if game.hud().boss_role == crate::sim::BossRole::LegacyMonolith {
                                    ColorToken::Success
                                } else {
                                    theme::COIN
                                }
                            },
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text: ${ boss_title(&game) },
                            capacity: 32
                        )
                        Text (
                            style: CARD_NAME,
                            font_size: theme::TEXT_BODY,
                            grow: 1,
                            min_width: 0,
                            text_color: ColorToken::OnSurfaceVariant,
                            height: Dimension::px(line_box(theme::TEXT_BODY)),
                            text: ${ active_spell_name(&game) },
                            capacity: 32
                        )
                        Row (
                            visible: @width { width >= Fixed::from_int(360) },
                            gap: 4,
                            shrink: 0,
                            align: AlignItems::Center
                        ) {
                            walk ${ 0..boss_segments(&game) } with slot by slot {
                                phase_diamond (game.clone(), slot)
                            }
                        }
                        Text (
                            style: CAPTION,
                            shrink: 0,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text: ${ format_args!("{}", phase_badge(& game)) },
                            capacity: 8
                        )
                    }
                    Row (width: Dimension::FULL, gap: 2, align: AlignItems::Center) {
                        walk ${ 0..meter_segments(&game) } with slot by slot {
                            boss_segment (game.clone(), slot)
                        }
                    }
                    // Gold builds toward a break. Cyan drains until the boss recovers.
                    // Right side carries the live counterplay / multi-charge / objective chip
                    // without overwriting the active spell card name above!
                    Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) {
                        Text (
                            style: CAPTION_START,
                            shrink: 0,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ${ if game.hud().boss_staggered { theme::METER_SHIELD } else { theme::COIN } },
                            text: ${ if game.hud().boss_staggered { i18n::BSOD_STAGGER } else { i18n::POSTURE_LABEL } }
                        )
                        PixelBar (
                            grow: 1,
                            width: Dimension::Auto,
                            min_width: 0,
                            style: METER_BAR,
                            height: Dimension::px(theme::METER_H_THIN),
                            track_color: theme::TRACK,
                            fill_color: ${ if game.hud().boss_staggered { theme::METER_SHIELD } else { theme::COIN } },
                            value: ${ ratio(game.hud().boss_posture_pct, 100) }
                        )
                    }
                }
            }
        }
    }
}

const BANTER_TEXT_SINGLE: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

const BANTER_TEXT_WRAP: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Start)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(2)
        .with_overflow(TextOverflow::Ellipsis),
};

fn boss_banter_accent(game: &crate::model::GameHandle) -> ColorToken {
    match game.hud().boss_banter.map(|(_, _, p)| p) {
        Some(1) => theme::COIN,
        Some(2) => theme::TIER[3],
        _ => ColorToken::Error,
    }
}

fn boss_banter_text(game: &crate::model::GameHandle) -> Phrase {
    match game.hud().boss_banter {
        Some((boss, role, phase)) => {
            crate::view::arena::banter::boss_banter_phrase(boss, role, phase)
        }
        None => Phrase::new("", ""),
    }
}

/// Compact KPI Heat Protocol & Endless Overtime mutator micro-badges docked cleanly
/// beneath the top-right `GoldCapsule` without ever colliding with the minimap or speed toggle.
#[compose]
fn kpi_endless_badges(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: ${
                (!game.hud().sandbox_active && game.hud().kpi_protocol.0 != 0)
                    || game.hud().endless_mutator.is_some()
            },
            gap: 4,
            align: AlignItems::Center,
            justify: JustifyContent::FlexEnd
        ) [
            IgnoreHitTest,
        ] {
            Surface (
                visible: ${ !game.hud().sandbox_active && game.hud().kpi_protocol.0 != 0 },
                skin: Skin::Badge,
                accent: ColorToken::Error,
                height: Dimension::px(18),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                SurfaceTrim {
                    accent_edge: Some(true),
                    ..Default::default()
                },
                IgnoreHitTest,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${
                        let p = game.hud().kpi_protocol;
                        let bonus = p.score_mult_pct().saturating_sub(100);
                        let heat = p.heat_points();
                        let narrow = compact_header(
                            Fixed::from_int(crate::ui::safe_area::current().content_width()),
                        );
                        if narrow {
                            format!("KPI +{bonus}%")
                        } else {
                            match game.lang() {
                                Lang::Zh => format!("KPI +{bonus}% · 热{heat}"),
                                Lang::En => format!("KPI +{bonus}% · H{heat}"),
                            }
                        }
                    },
                    capacity: 24
                )
            }
            Surface (
                visible: ${ game.hud().endless_mutator.is_some() },
                skin: Skin::Badge,
                accent: theme::TIER[2],
                height: Dimension::px(18),
                padding: Padding::hv_px(6, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                SurfaceTrim {
                    accent_edge: Some(true),
                    ..Default::default()
                },
                IgnoreHitTest,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::TIER[2],
                    text: ${
                        if let Some(m) = game.hud().endless_mutator {
                            let (en, zh) = m.name();
                            format!("LAP {} · {}", game.hud().tower_lap, Phrase::new(en, zh).get())
                        } else {
                            String::new()
                        }
                    },
                    capacity: 32
                )
            }
        }
    }
}

/// Sleek Plan-B beveled Boss Banter speech bubble centered directly beneath the
/// desktop Boss HP Plate (`gap: 4`, `IgnoreHitTest`, zero input blocking).
#[compose]
fn boss_banter_bubble(game: model!(Game)) -> Entity {
    ui! {
        Surface (
            visible: ${ plate_visible(&game) && game.hud().boss_banter.is_some() },
            skin: Skin::Plate,
            accent: ${ boss_banter_accent(&game) },
            direction: FlexDirection::Row,
            max_width: 460,
            padding: Padding::hv_px(8, 4),
            gap: 6,
            align: AlignItems::Center,
            shrink: 0
        ) [
            BossBanterBubble,
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            IgnoreHitTest,
        ] {
            View (
                width: Dimension::px(3),
                height: Dimension::px(14),
                bg_color: ${ boss_banter_accent(&game) },
                shrink: 0
            ) [
                IgnoreHitTest,
            ]
            Text (
                style: BANTER_TEXT_SINGLE,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurface,
                text: ${ boss_banter_text(&game) }
            ) [
                IgnoreHitTest,
            ]
        }
    }
}

/// Compact Boss Banter speech bubble anchored directly beneath `boss_strip`
/// on mobile/compact viewports, staying inside the exact boss-strip lane clear
/// of Vitals, Minimap, and the player.
#[compose]
fn boss_banter_compact(game: model!(Game)) -> Entity {
    ui! {
        Surface (
            visible: ${
                plate_visible(&game) && boss_strip_width(&game) > 0
                    && game.hud().boss_banter.is_some()
            },
            skin: Skin::Plate,
            accent: ${ boss_banter_accent(&game) },
            direction: FlexDirection::Row,
            position: Position::Absolute,
            left: 136,
            top: ${ (if boss_below_timer() { 60 } else { 6 }) + 46 },
            width: ${ Dimension::px(boss_strip_width(&game)) },
            height: ${ Dimension::px(if crate::ui::widgets::is_portrait() { 38 } else { 22 }) },
            padding: Padding::hv_px(6, 3),
            gap: 5,
            align: AlignItems::Center
        ) [
            BossBanterBubble,
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            IgnoreHitTest,
        ] {
            View (
                width: Dimension::px(3),
                height: Dimension::px(14),
                bg_color: ${ boss_banter_accent(&game) },
                shrink: 0
            ) [
                IgnoreHitTest,
            ]
            Text (
                visible: ${ crate::ui::widgets::is_portrait() },
                grow: 1,
                min_width: 0,
                style: BANTER_TEXT_WRAP,
                height: Dimension::px(line_box(theme::TEXT_CAPTION) * 2),
                text_color: ColorToken::OnSurface,
                text: ${ boss_banter_text(&game) }
            ) [
                IgnoreHitTest,
            ]
            Text (
                visible: ${ !crate::ui::widgets::is_portrait() },
                grow: 1,
                min_width: 0,
                style: BANTER_TEXT_SINGLE,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurface,
                text: ${ boss_banter_text(&game) }
            ) [
                IgnoreHitTest,
            ]
        }
    }
}

/// Whether the plate shows: a boss is alive and its entrance has played out.
fn plate_live(game: &Game) -> bool {
    !game.cine.hides_hud() && game.screen == Screen::Arena && game.hud.boss_name.is_some()
}

/// The same question, asked from a binding: a binding tracks the handle's own
/// accessors, so it reads them rather than the state behind them.
fn plate_visible(game: &crate::model::GameHandle) -> bool {
    !game.cine().hides_hud() && game.screen() == Screen::Arena && game.hud().boss_name.is_some()
}

/// The boss's voxel portrait at the plate's left edge, on the card system's
/// stage so it turns and leans like every other model.
#[compose]
fn boss_portrait(game: model!(Game)) -> Entity {
    ui! {
        View (
            width: Dimension::px(PORTRAIT),
            height: Dimension::px(PORTRAIT),
            shrink: 0
        ) [
            CardSlot {
                slot: BOSS_SLOT,
                live: plate_live,
            },
            CardEntry {
                slot: BOSS_SLOT,
                resolve: boss_slot,
            },
            IgnoreHitTest,
        ] {
            card_model_entry (game.clone(), BOSS_SLOT, Some(boss_slot), PORTRAIT, 0, 0)
        }
    }
}

/// The boss a portrait slot shows, in its own colours.
fn boss_slot(game: &Game, slot: u8) -> Option<SlotEntryData> {
    let _ = slot;
    let boss = game.hud.boss_name?;
    let kind = if crate::view::models::special_boss_model(game.hud.boss_role).is_some() {
        EntryKind::SpecialBoss(game.hud.boss_role)
    } else {
        EntryKind::Enemy(boss)
    };
    Some(SlotEntryData {
        kind,
        tier: 0,
        met: true,
        picked: false,
    })
}

/// One phase of the fight as a diamond: filled once the fight has reached it.
#[compose]
fn phase_diamond(game: model!(Game), slot: usize) -> Entity {
    ui! {
        View (
            width: Dimension::px(DIAMOND),
            height: Dimension::px(DIAMOND),
            shrink: 0,
            rotate: 45,
            bg_color: ${ if slot <= active_segment(&game) { theme::METER_BOSS } else { theme::TRACK } }
        ) [
            IgnoreHitTest,
        ]
    }
}

/// An arrowhead on the screen edge, pointing at the boss while it is off-screen.
#[component]
pub struct BossArrow {
    pub game: model!(Game),
}

#[view(component = BossArrow, invalidation = Visual)]
pub fn paint_boss_arrow(
    arrow: component!(),
    game: model!(component.game, watch(revision)),
    paint: paint!(),
) {
    let _ = (arrow, game.clock_ms);
    let Some(indicator) = crate::view::arena::camera::boss_indicator() else {
        return;
    };
    if indicator.on_screen {
        return;
    }
    let rect = paint.rect();
    let inset = Fixed::from_int(ARROW_INSET);
    let cx = rect.x + rect.w / 2;
    let cy = rect.y + rect.h / 2;
    let raw_dx = indicator.x - cx;
    let raw_dy = indicator.y - cy;
    let half_w = (rect.w / 2 - inset).max(Fixed::ONE);
    let half_h = (rect.h / 2 - inset).max(Fixed::ONE);
    let tx = if raw_dx.abs() > Fixed::ZERO {
        half_w / raw_dx.abs()
    } else {
        Fixed::MAX
    };
    let ty = if raw_dy.abs() > Fixed::ZERO {
        half_h / raw_dy.abs()
    } else {
        Fixed::MAX
    };
    let t = tx.min(ty).min(Fixed::ONE);
    let x = (cx + raw_dx * t).clamp(rect.x + inset, rect.x + rect.w - inset);
    let y = (cy + raw_dy * t).clamp(rect.y + inset, rect.y + rect.h - inset);
    let (dx, dy) = (x - cx, y - cy);
    let distance = (dx * dx + dy * dy).sqrt();
    if distance <= Fixed::ZERO {
        return;
    }
    let (ux, uy) = (dx / distance, dy / distance);
    let (side_x, side_y) = (
        uy * Fixed::from_int(ARROW_HALF),
        ux * Fixed::from_int(ARROW_HALF),
    );
    let tip = Point::new(
        x + ux * Fixed::from_int(ARROW_TIP),
        y + uy * Fixed::from_int(ARROW_TIP),
    );
    let back = Point::new(
        x - ux * Fixed::from_int(ARROW_BACK),
        y - uy * Fixed::from_int(ARROW_BACK),
    );
    let notch = Point::new(
        x - ux * Fixed::from_int(ARROW_NOTCH),
        y - uy * Fixed::from_int(ARROW_NOTCH),
    );
    let mut painter = ArenaPainter::new(paint);
    let outline = Color::rgba(14, 10, 22, 240);
    let pad = Fixed::from_int(2);
    painter.quad(
        [
            Point::new(tip.x + ux * pad, tip.y + uy * pad),
            Point::new(
                back.x + side_x - ux * pad + uy * pad,
                back.y - side_y - uy * pad - ux * pad,
            ),
            Point::new(notch.x - ux * pad, notch.y - uy * pad),
            Point::new(
                back.x - side_x - ux * pad - uy * pad,
                back.y + side_y - uy * pad + ux * pad,
            ),
        ],
        outline,
    );
    painter.quad(
        [
            tip,
            Point::new(back.x + side_x, back.y - side_y),
            notch,
            Point::new(back.x - side_x, back.y + side_y),
        ],
        theme::BOSS_ARROW,
    );
    let inner_tip = Point::new(x + ux * Fixed::from_int(5), y + uy * Fixed::from_int(5));
    let inner_back = Point::new(x - ux * Fixed::from_int(2), y - uy * Fixed::from_int(2));
    let inner_sx = uy * Fixed::from_int(3);
    let inner_sy = ux * Fixed::from_int(3);
    let core = if ((game.clock_ms / 180) & 1) == 0 {
        Color::rgb(255, 244, 182)
    } else {
        Color::rgb(255, 182, 160)
    };
    painter.quad(
        [
            inner_tip,
            Point::new(inner_back.x + inner_sx, inner_back.y - inner_sy),
            Point::new(x, y),
            Point::new(inner_back.x - inner_sx, inner_back.y + inner_sy),
        ],
        core,
    );
}

/// The arrow's layer: as large as the arena, so the arrow can sit on the screen
/// edge whatever the viewport size.
#[compose]
fn boss_arrow(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL
        ) [
            BossArrow { game: game.clone() },
            IgnoreHitTest,
        ]
    }
}

/// One phase of the boss's health: the band its spell card is up in, scaled
/// proportionally to its exact `(top - bottom)` HP-percentage span so every
/// boss displays its true asymmetric phase structure.
#[compose]
fn boss_segment(game: model!(Game), slot: usize) -> Entity {
    ui! {
        PixelBar (
            style: METER_BAR,
            width: ${ Dimension::Percent(Fixed::from_int(i32::from(segment_span(&game, slot)))) },
            min_width: 0,
            shrink: 1,
            track_color: theme::TRACK,
            fill_color: ${
                if slot == 1 && game.hud().branch_hp.is_some() {
                    theme::METER_SHIELD
                } else {
                    theme::METER_BOSS
                }
            },
            value: ${ segment_fill(&game, slot) }
        )
    }
}

/// A single-line caption for the spell card's name, end aligned: the plate is
/// narrow and the name must never wrap.
const CARD_NAME: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::Primary,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::End)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

/// Most spell cards one boss has.
const MAX_BOSS_CARDS: usize = 4;

/// The spell cards of `kind`, strongest phase first, and how many there are.
fn boss_cards(kind: EnemyId) -> ([Option<&'static SpellCard>; MAX_BOSS_CARDS], usize) {
    let id = kind.roster_id().unwrap_or(kind as u16);
    let mut out: [Option<&'static SpellCard>; MAX_BOSS_CARDS] = [None; MAX_BOSS_CARDS];
    let mut count = 0;
    for card in SPELL_CARDS.iter() {
        if card.boss != id || count == MAX_BOSS_CARDS {
            continue;
        }
        let mut at = count;
        while at > 0 && out[at - 1].is_some_and(|prev| prev.threshold < card.threshold) {
            out[at] = out[at - 1];
            at -= 1;
        }
        out[at] = Some(card);
        count += 1;
    }
    (out, count)
}

/// A card's exact integer HP-percentage threshold (`0..=100`).
fn threshold_pct(card: &SpellCard) -> u8 {
    card.hp_pct.min(100)
}

/// How many segments the bar has: one per spell card, or one for a boss that
/// has none.
fn boss_segments(game: &crate::model::GameHandle) -> usize {
    let hud = game.hud();
    hud.boss_name.map_or(1, |kind| {
        crate::sim::encounter_card_count(hud.boss_role, kind)
    })
}

struct PhaseBadge(usize, usize, i32);
impl core::fmt::Display for PhaseBadge {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.2 > 0 {
            write!(f, "{}s", self.2)
        } else {
            write!(f, "P{}/{}", self.0, self.1)
        }
    }
}
fn phase_badge(game: &crate::model::GameHandle) -> PhaseBadge {
    PhaseBadge(
        active_segment(game) + 1,
        boss_segments(game),
        game.hud().rebase_secs,
    )
}
fn meter_segments(game: &crate::model::GameHandle) -> usize {
    if game.hud().branch_hp.is_some() {
        2
    } else {
        boss_segments(game)
    }
}

/// The health band segment `slot` covers, as percentages: `(top, bottom)`.
fn segment_band(role: crate::sim::BossRole, kind: Option<EnemyId>, slot: usize) -> (u8, u8) {
    let Some(kind) = kind else {
        return (100, 0);
    };
    let count = crate::sim::encounter_card_count(role, kind);
    if count <= 1 {
        return (100, 0);
    }
    let top = crate::sim::encounter_card(role, kind, slot as u8).map_or(100, threshold_pct);
    let bottom = if slot + 1 < count {
        crate::sim::encounter_card(role, kind, (slot + 1) as u8).map_or(0, threshold_pct)
    } else {
        0
    };
    (top, bottom)
}

/// Exact integer HP-percentage span for visual segment `slot` (`slot = 0` is
/// the leftmost final-phase band, rightmost slot is the opening-phase band).
/// Used as flex `grow` so asymmetric phase bands (e.g. `28% | 46% | 26%` for
/// PieChartOverlord, `28% | 50% | 22%` for Butcher) render at true proportional
/// widths on both desktop (`boss_plate`) and compact mobile (`boss_strip`).
fn segment_span_for(
    role: crate::sim::BossRole,
    kind: Option<EnemyId>,
    slot: usize,
    has_branch: bool,
) -> u8 {
    if has_branch {
        return 50;
    }
    let count = kind.map_or(1, |k| crate::sim::encounter_card_count(role, k));
    let card_slot = count.saturating_sub(1).saturating_sub(slot);
    let (top, bottom) = segment_band(role, kind, card_slot);
    top.saturating_sub(bottom).max(1)
}

fn segment_span(game: &crate::model::GameHandle, slot: usize) -> u8 {
    let hud = game.hud();
    segment_span_for(hud.boss_role, hud.boss_name, slot, hud.branch_hp.is_some())
}

/// How full visual segment `slot` is (slot 0 = leftmost final-phase band
/// `0..33%`, rightmost slot = opening-phase band `66..100%`) so the bar drains
/// smoothly right-to-left without leaving a dark gap in the middle.
fn segment_fill(game: &crate::model::GameHandle, slot: usize) -> f32 {
    if let Some(hp) = game.hud().branch_hp {
        return ratio(hp.get(slot).copied().unwrap_or_default(), 100);
    }
    let hud = game.hud();
    let count = boss_segments(game);
    let card_slot = count.saturating_sub(1).saturating_sub(slot);
    let (top, bottom) = segment_band(hud.boss_role, hud.boss_name, card_slot);
    let span = f32::from(top.saturating_sub(bottom)).max(1.0);
    (hud.boss_hp_pct as f32 - f32::from(bottom)).clamp(0.0, span) / span
}

/// The phase the fight is in: reads the authoritative sim `boss_phase` when
/// available so HUD and sim never disagree on percentage rounding boundaries.
fn active_segment(game: &crate::model::GameHandle) -> usize {
    let hud = game.hud();
    let Some(kind) = hud.boss_name else {
        return 0;
    };
    let count = crate::sim::encounter_card_count(hud.boss_role, kind);
    if hud.boss_phase > 0 && count > 0 {
        return usize::from(hud.boss_phase - 1).min(count - 1);
    }
    let (cards, std_count) = boss_cards(kind);
    let hp = hud.boss_hp_pct;
    let mut active = 0;
    for (slot, card) in cards.iter().enumerate().take(std_count) {
        if card.is_some_and(|card| hp <= i32::from(threshold_pct(card))) {
            active = slot;
        }
    }
    active
}

/// Always returns the boss's actual current Spell Card name (never erased by
/// tactical counter hints).
fn active_spell_name(game: &crate::model::GameHandle) -> Phrase {
    let hud = game.hud();
    let Some(kind) = hud.boss_name else {
        return Phrase::new("", "");
    };
    crate::sim::encounter_card(hud.boss_role, kind, hud.boss_phase.saturating_sub(1))
        .map_or(Phrase::new("", ""), |card| i18n::phrase(card.name))
}

/// Bottom strip: the 6-slot Execution Ring (weapons + middlewares) on the left,
/// paired with a crisp 2-row right-aligned tactical dock (top: Hotfix Macro,
/// Aim, Camera; bottom: Dash & Active Artifact) whose height matches the 6-Ring
/// so all pills & keycaps NEVER collide or wrap even with all 6 slots full.
#[compose]
fn hud_bottom(game: model!(Game)) -> Entity {
    ui! {
        Row (width: Dimension::FULL, gap: theme::GAP_SM, align: AlignItems::FlexEnd, shrink: 0) {
            context_dock (game.clone())
            Row (
                visible: ${ !context_docked(&game) },
                column_gap: 0,
                align: AlignItems::Center,
                shrink: 0
            ) [
                IgnoreHitTest,
            ] {
                walk ${ 0..6usize } with slot by slot {
                    weapon_ring_node (game.clone(), slot)
                }
                View (
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL
                ) [
                    CombatRingReturn {
                        game: game.clone(),
                    },
                    IgnoreHitTest,
                ]
                // Closed-loop 6-Ring badge right at the end of the circuit strip.
                View (
                    visible: @width { !is_compact(width) },
                    shrink: 0,
                    padding: Padding {
                        top: Dimension::px(0),
                        right: Dimension::px(0),
                        bottom: Dimension::px(0),
                        left: Dimension::px(4),
                    }
                ) [
                    IgnoreHitTest,
                ] {
                    View (
                        visible: ${ game.hud().ring_closed_loop },
                        shrink: 0,
                        height: Dimension::px(22),
                        padding: Padding::hv_px(8, 0),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center
                    ) [
                        Surface {
                            skin: Skin::Badge,
                            accent: theme::COIN,
                        },
                        Glint {
                            game: game.clone(),
                            period_ms: 2400,
                        },
                        IgnoreHitTest,
                    ] {
                        Text (
                            style: CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: ${ HUD_CLOSED_LOOP },
                            shrink: 0
                        )
                    }
                }
            }
            View (visible: ${ !context_docked(&game) }, grow: 1) [
                IgnoreHitTest,
            ]
            // Right-aligned 2-row tactical dock matching the 6-Ring height (~54px).
            Column (
                row_gap: 4,
                column_gap: 4,
                align: AlignItems::FlexEnd,
                shrink: 0
            ) {
                // Top utility & consumable row: Hotfix Macro + Aim + Camera toggle.
                Row (
                    gap: theme::GAP_XS,
                    align: AlignItems::Center,
                    shrink: 0
                ) {
                    // Hotfix Macro icon chip (R / RB, auto-hidden when empty or in Touch mode).
                    View (
                        visible: ${ game.input_mode() != InputMode::Touch && game.hud().macro_slot.is_some() },
                        height: @width { pick(width, 22, 26) },
                        padding: @width { Padding::hv_px(pick(width, 6, 8), 0) },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        shrink: 0
                    ) [
                        Surface { skin: Skin::Badge, accent: ColorToken::Tertiary },
                        InteractionFeedback,
                    ] on Tap { game.use_macro(); } {
                        Row (gap: theme::GAP_XS, align: AlignItems::Center, shrink: 0) [IgnoreHitTest] {
                            View (
                                width: @width { Dimension::px(pick(width, 16, 18)) },
                                height: @width { Dimension::px(pick(width, 16, 18)) },
                                shrink: 0
                            ) [
                                TechIcon {
                                    game: game.clone(),
                                    slot: 0,
                                    resolve: hud_macro_tech_icon,
                                },
                                IgnoreHitTest,
                            ]
                            View (visible: @width { !is_compact(width) }, shrink: 0) {
                                prompt_cap (game.clone(), PROMPT_MACRO)
                            }
                        }
                    }
                    // Auto / Manual Aim icon toggle (F / R3, hidden in Touch mode).
                    View (
                        visible: ${ game.input_mode() != InputMode::Touch },
                        shrink: 0
                    ) {
                        Surface (
                            visible: @width { !is_compact(width) },
                            skin: Skin::Badge,
                            accent: ${ if game.hud().aim_manual { ColorToken::Primary } else { theme::EDGE } },
                            height: Dimension::px(26),
                            padding: Padding::hv_px(8, 0),
                            align: AlignItems::Center,
                            justify: JustifyContent::Center,
                            shrink: 0
                        ) [
                            InteractionFeedback,
                        ] on Tap { game.toggle_aim(); } {
                            Row (gap: 5, align: AlignItems::Center, shrink: 0) [IgnoreHitTest] {
                                View (
                                    width: Dimension::px(14),
                                    height: Dimension::px(14),
                                    shrink: 0
                                ) [
                                    HudGlyph {
                                        game: game.clone(),
                                        resolve: hud_aim_glyph,
                                    },
                                    IgnoreHitTest,
                                ]
                                prompt_cap (game.clone(), PROMPT_AIM)
                            }
                        }
                    }
                    camera_toggle (game.clone())
                }
                // Bottom core combat skills row: Dash + Active Artifact (hidden in Touch mode).
                Row (
                    visible: ${ game.input_mode() != InputMode::Touch },
                    gap: theme::GAP_XS,
                    align: AlignItems::Center,
                    shrink: 0
                ) {
                    // Panic Dash icon chip + micro cooldown bar (Shift / RT).
                    Surface (
                        skin: Skin::Badge,
                        accent: ${ if game.hud().dash_ready_pct >= 100 { theme::COIN } else { theme::EDGE } },
                        height: @width { pick(width, 22, 26) },
                        padding: @width { Padding::hv_px(pick(width, 6, 8), 0) },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        shrink: 0
                    ) [
                        InteractionFeedback,
                    ] on Tap { game.dash(); } {
                        Row (gap: 5, align: AlignItems::Center, shrink: 0) [IgnoreHitTest] {
                            View (
                                width: Dimension::px(14),
                                height: Dimension::px(10),
                                shrink: 0
                            ) [
                                HudGlyph {
                                    game: game.clone(),
                                    resolve: hud_dash_glyph,
                                },
                                IgnoreHitTest,
                            ]
                            PixelBar (
                                width: Dimension::px(26),
                                height: Dimension::px(4),
                                border_radius: Fixed::ZERO,
                                track_color: theme::TRACK,
                                fill_color: ${
                                    if game.hud().dash_ready_pct >= 100 { theme::COIN } else { ColorToken::OnSurfaceVariant }
                                },
                                value: ${ ratio(game.hud().dash_ready_pct, 100) }
                            )
                            View (visible: @width { !is_compact(width) }, shrink: 0) {
                                prompt_cap (game.clone(), PROMPT_DASH)
                            }
                        }
                    }
                    // Chargeable Active Artifact icon chip (Space / LB).
                    Surface (
                        visible: ${ game.hud().active_artifact.is_some() },
                        skin: Skin::Badge,
                        accent: ${
                            if game.hud().active_charge >= game.hud().active_max_charge && game.hud().active_max_charge > 0 {
                                ColorToken::Secondary
                            } else {
                                theme::EDGE
                            }
                        },
                        height: @width { pick(width, 22, 26) },
                        padding: @width { Padding::hv_px(pick(width, 6, 8), 0) },
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        shrink: 0
                    ) [
                        InteractionFeedback,
                    ] on Tap { game.use_active(); } {
                        Row (gap: theme::GAP_XS, align: AlignItems::Center, shrink: 0) [IgnoreHitTest] {
                            View (
                                width: @width { Dimension::px(pick(width, 14, 18)) },
                                height: @width { Dimension::px(pick(width, 14, 18)) },
                                shrink: 0
                            ) [
                                TechIcon {
                                    game: game.clone(),
                                    slot: 0,
                                    resolve: hud_active_tech_icon,
                                },
                                IgnoreHitTest,
                            ]
                            Text (
                                style: CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ${
                                    if game.hud().active_charge >= game.hud().active_max_charge && game.hud().active_max_charge > 0 {
                                        ColorToken::Secondary
                                    } else {
                                        ColorToken::OnSurfaceVariant
                                    }
                                },
                                text: ${ format_args!("{}/{}", game.hud().active_charge, game.hud().active_max_charge) },
                                capacity: 8,
                                shrink: 0
                            )
                            View (visible: @width { !is_compact(width) }, shrink: 0) {
                                prompt_cap (game.clone(), PROMPT_ACTIVE)
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Camera view toggle: names the current view, and shows the turn keys while
/// the third-person view is up.
#[compose]
fn camera_toggle(game: model!(Game)) -> Entity {
    ui! {
        Row (gap: theme::GAP_XS, align: AlignItems::Center, shrink: 0) {
            View (visible: @width { !is_compact(width) }, shrink: 0) {
                Text (
                    visible: ${
                        {
                            let _ = game.revision();
                            game.input_mode() != InputMode::Touch && game.read(|g| g.fx.rig.third_person)
                        }
                    },
                    style: CAPTION,
                    text: ${
                        crate::ui::widgets::prompt_text_for(
                            game.input_mode(),
                            PromptKind::Turn,
                            &game.read(|g| g.save.clone()).keybinds(),
                        )
                    },
                    capacity: 16,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    shrink: 0
                ) [
                    IgnoreHitTest,
                ]
            }
            Surface (
                skin: Skin::Badge,
                accent: ${
                    let _ = game.revision();
                    if game.read(|g| g.fx.rig.third_person) { theme::METER_SHIELD } else { theme::EDGE }
                },
                height: ${
                    Dimension::px(
                        if game.input_mode() == InputMode::Touch {
                            if crate::ui::widgets::is_portrait() { 30 } else { 26 }
                        } else if is_compact(
                            Fixed::from_int(crate::ui::safe_area::current().content_width()),
                        ) {
                            22
                        } else {
                            26
                        },
                    )
                },
                padding: @width { Padding::hv_px(pick(width, 6, 8), 0) },
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                shrink: 0
            ) [
                Glint {
                    game: game.clone(),
                    period_ms: 2600,
                },
                InteractionFeedback,
            ] {
                Row (gap: 5, align: AlignItems::Center, shrink: 0) [
                    IgnoreHitTest,
                ] {
                    View (
                        width: Dimension::px(14),
                        height: Dimension::px(14),
                        shrink: 0
                    ) [
                        HudGlyph {
                            game: game.clone(),
                            resolve: hud_camera_glyph,
                        },
                        IgnoreHitTest,
                    ]
                    View (visible: @width { !is_compact(width) }, shrink: 0) {
                        prompt_cap (game.clone(), PROMPT_CAMERA)
                    }
                }
            } on Tap { game.toggle_camera(); }
        }
    }
}

const HUD_CLOSED_LOOP: Phrase = Phrase::new("LOOP -15%", "闭环 -15%");

/// Live pixel-art electrical conduit painted between adjacent occupied 6-Ring
/// HUD slots in combat: shows clockwise/counter-clockwise middleware links,
/// continuous flowing packets, and bright discharge surges when firing!
#[component]
pub struct CombatRingConduit {
    pub game: model!(Game),
    pub slot: usize,
}

#[view(component = CombatRingConduit, name = "CombatRingConduit", priority = 64)]
pub fn paint_combat_ring_conduit(
    conduit: component!(),
    game: model!(component.game, watch(clock_ms, revision)),
    paint: paint!(),
) {
    let rect = paint.rect();
    let rw = rect.w.round().to_int();
    let rh = rect.h.round().to_int();
    if rw < 6 || rh < 6 {
        return;
    }
    let rx = rect.x.round().to_int();
    let mid_y = rect.y.round().to_int() + rh / 2;
    let s = conduit.slot;
    if s >= 5 {
        return;
    }
    let flow = game.sim.ring_edge_flow();
    let cw = flow.cw[s] != 0;
    let ccw = flow.ccw[s + 1] != 0;
    let closed = flow.closed_loop;
    let surged = game.sim.ring_pulse[s] > Fixed::ZERO || game.sim.ring_pulse[s + 1] > Fixed::ZERO;
    let transform = paint.transform();

    let px = |p: &mut mirui::ui::view::PaintCtx<'_>, x: i32, y: i32, w: i32, h: i32, col: Color| {
        if w > 0 && h > 0 && col.a > 0 {
            crate::ui::surface::fill(
                p,
                transform,
                Rect::new(
                    Fixed::from_int(x),
                    Fixed::from_int(y),
                    Fixed::from_int(w),
                    Fixed::from_int(h),
                ),
                col,
                Fixed::ZERO,
            );
        }
    };

    if !cw && !ccw && !closed {
        px(
            &mut *paint,
            rx + 1,
            mid_y - 1,
            rw - 2,
            2,
            Color::rgba(68, 78, 114, 125),
        );
        return;
    }

    let bidir = cw && ccw;
    let gold = Color::rgb(255, 214, 88);
    let gold_core = Color::rgb(255, 250, 206);
    let cyan = Color::rgb(82, 232, 255);
    let cyan_core = Color::rgb(232, 254, 255);
    let violet = Color::rgb(206, 134, 255);
    let violet_core = Color::rgb(248, 224, 255);

    if cw || closed {
        let y = if bidir { mid_y - 3 } else { mid_y };
        let trace = if surged {
            gold_core
        } else if closed {
            gold
        } else {
            cyan
        };
        let core = if surged || closed {
            gold_core
        } else {
            cyan_core
        };
        // Surge halo when middleware fires!
        if surged {
            px(
                &mut *paint,
                rx,
                y - 2,
                rw,
                4,
                Color::rgba(255, 214, 92, 115),
            );
        }
        px(&mut *paint, rx, y - 1, rw - 2, 2, trace);
        // Rightward pixel arrowhead (`>`).
        px(&mut *paint, rx + rw - 3, y - 2, 1, 4, trace);
        px(&mut *paint, rx + rw - 2, y - 1, 2, 2, core);
        // Gliding live signal packet (2× faster during firing surge!).
        let period = if surged { 7 } else { 15 };
        let phase = ((game.clock_ms / period + s as u64 * 23) % 100) as i32;
        let pkt_x = rx + ((rw - 3).max(1) * phase) / 100;
        px(
            &mut *paint,
            pkt_x - 1,
            y - 2,
            4,
            4,
            Color::rgba(trace.r, trace.g, trace.b, 145),
        );
        px(&mut *paint, pkt_x, y - 1, 2, 2, core);
    }

    if ccw {
        let y = if bidir { mid_y + 3 } else { mid_y };
        let trace = if surged { gold_core } else { violet };
        let core = if surged { gold_core } else { violet_core };
        px(&mut *paint, rx + 2, y - 1, rw - 2, 2, trace);
        // Leftward pixel arrowhead (`<`).
        px(&mut *paint, rx + 2, y - 2, 1, 4, trace);
        px(&mut *paint, rx, y - 1, 2, 2, core);
        let period = if surged { 7 } else { 15 };
        let phase = ((game.clock_ms / period + s as u64 * 31) % 100) as i32;
        let pkt_x = rx + rw - 2 - ((rw - 3).max(1) * phase) / 100;
        px(
            &mut *paint,
            pkt_x - 1,
            y - 2,
            4,
            4,
            Color::rgba(trace.r, trace.g, trace.b, 145),
        );
        px(&mut *paint, pkt_x, y - 1, 2, 2, core);
    }
}

/// Animated bottom `#6 -> #1` return rail directly underneath the combat 6-ring
/// strip whenever wrap-around or full 6-Ring Closed Loop is active.
#[component]
pub struct CombatRingReturn {
    pub game: model!(Game),
}

#[view(component = CombatRingReturn, name = "CombatRingReturn", priority = 64)]
pub fn paint_combat_ring_return(
    _ret: component!(),
    game: model!(component.game, watch(clock_ms, revision)),
    paint: paint!(),
) {
    let flow = game.sim.ring_edge_flow();
    if flow.cw[5] == 0 && flow.ccw[0] == 0 && !flow.closed_loop {
        return;
    }
    let rect = paint.rect();
    let rx = rect.x.round().to_int();
    let ry = rect.y.round().to_int();
    let rw = rect.w.round().to_int();
    let rh = rect.h.round().to_int();
    if rw < 64 || rh < 20 {
        return;
    }
    let transform = paint.transform();
    let px = |p: &mut mirui::ui::view::PaintCtx<'_>, x: i32, y: i32, w: i32, h: i32, col: Color| {
        if w > 0 && h > 0 && col.a > 0 {
            crate::ui::surface::fill(
                p,
                transform,
                Rect::new(
                    Fixed::from_int(x),
                    Fixed::from_int(y),
                    Fixed::from_int(w),
                    Fixed::from_int(h),
                ),
                col,
                Fixed::ZERO,
            );
        }
    };
    let surged = game.sim.ring_pulse[5] > Fixed::ZERO || game.sim.ring_pulse[0] > Fixed::ZERO;
    let is_ccw_only = flow.cw[5] == 0 && flow.ccw[0] != 0;
    let (trace, core) = if flow.closed_loop || surged {
        (Color::rgb(255, 214, 88), Color::rgb(255, 250, 206))
    } else if is_ccw_only {
        (Color::rgb(206, 134, 255), Color::rgb(248, 224, 255))
    } else {
        (Color::rgb(82, 232, 255), Color::rgb(232, 254, 255))
    };
    // Leave room on the right for the optional `LOOP -15%` badge when present.
    let strip_w = if flow.closed_loop && rw > 180 {
        rw - 76
    } else {
        rw
    };
    let x0 = rx + 12;
    let x1 = (rx + strip_w - 12).max(x0 + 16);
    let span = x1 - x0;
    let y = ry + rh + 1;
    px(
        &mut *paint,
        x0,
        y,
        span,
        2,
        Color::rgba(trace.r, trace.g, trace.b, 205),
    );
    px(&mut *paint, x0, y - 3, 2, 4, trace);
    px(&mut *paint, x1 - 2, y - 3, 2, 4, trace);
    let speed = if surged { 4 } else { 8 };
    let t = ((game.clock_ms / speed) % 256) as i32;
    for k in 0..2 {
        let p = (t + k * 128) & 255;
        let cx = if is_ccw_only {
            x0 + (span * p) / 256
        } else {
            x1 - (span * p) / 256
        };
        px(
            &mut *paint,
            cx - 2,
            y - 1,
            5,
            4,
            Color::rgba(trace.r, trace.g, trace.b, 150),
        );
        px(&mut *paint, cx - 1, y, 3, 2, core);
    }
}

#[compose]
fn weapon_ring_node(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Row (
            visible: ${ game.ring_slots()[slot].kind != RingSlotKind::Empty },
            align: AlignItems::Center,
            gap: 0
        ) [
            IgnoreHitTest,
        ] {
            weapon_slot (game.clone(), slot)
            // Live neon electric pulse conduit between adjacent occupied slots (desktop + mobile!).
            View (
                visible: ${ slot < 5 && game.ring_slots()[slot + 1].kind != RingSlotKind::Empty },
                width: @width { Dimension::px(pick(width, 8, 14)) },
                height: Dimension::px(14),
                shrink: 0
            ) [
                CombatRingConduit {
                    game: game.clone(),
                    slot,
                },
                IgnoreHitTest,
            ]
        }
    }
}

/// Single-line centred caption for 6-Ring HUD slots so narrow widths clip cleanly with ellipsis.
const SLOT_CAPTION: StylePreset<Text> = style! {
    font_size: FontSize::pixels(theme::TEXT_CAPTION),
    text_color: ColorToken::OnSurface,
    paragraph: ParagraphStyle::new()
        .with_align(TextAlign::Center)
        .with_vertical_align(TextVerticalAlign::Center)
        .with_max_lines(1)
        .with_overflow(TextOverflow::Ellipsis),
};

#[compose]
fn weapon_slot(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Surface (
            skin: Skin::Slot,
            accent: ${
                let s = game.ring_slots()[slot];
                if s.locked {
                    ColorToken::Error
                } else if s.pulsed {
                    theme::COIN
                } else {
                    ring_slot_accent(s)
                }
            },
            direction: FlexDirection::Column,
            width: @width {
                if width < Fixed::from_int(420) {
                    Dimension::px(42)
                } else if is_compact(width) {
                    Dimension::px(46)
                } else if width < Fixed::from_int(1120) {
                    Dimension::px(82)
                } else {
                    Dimension::px(108)
                }
            },
            shrink: 0,
            gap: theme::GAP_XS,
            padding: Padding::px(theme::GAP_XS)
        ) [
            IgnoreHitTest,
        ] {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${ game.ring_slots()[slot].locked }
            ) [
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Error,
                    period_ms: 480,
                },
                IgnoreHitTest,
            ]
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL,
                visible: ${
                    !game.ring_slots()[slot].locked
                        && (game.ring_slots()[slot].pulsed || game.ring_slots()[slot].cooldown_pct > 0)
                }
            ) [
                Glint {
                    game: game.clone(),
                    period_ms: 1800,
                },
                IgnoreHitTest,
            ]
            Row (width: Dimension::FULL, gap: 3, align: AlignItems::Center) {
                View (
                    visible: ${
                        !game.ring_slots()[slot].locked
                            && matches!(game.ring_slots() [slot].kind, RingSlotKind::Middleware(_))
                    },
                    width: @width { Dimension::px(pick(width, 12, 16)) },
                    height: @width { Dimension::px(pick(width, 12, 16)) },
                    shrink: 0
                ) [
                    TechIcon {
                        game: game.clone(),
                        slot,
                        resolve: hud_ring_tech_icon,
                    },
                    IgnoreHitTest,
                ]
                Text (
                    grow: 1,
                    min_width: 0,
                    style: SLOT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ${
                        let s = game.ring_slots()[slot];
                        if s.locked {
                            ColorToken::Error
                        } else if matches!(s.kind, RingSlotKind::Middleware(_)) {
                            theme::TIER[2]
                        } else {
                            ColorToken::OnSurface
                        }
                    },
                    text: ${
                        if game.ring_slots()[slot].locked {
                            i18n::RING_SLOT_LOCKED
                        } else {
                            ring_slot_phrase(game.ring_slots()[slot])
                        }
                    }
                )
            }
            tier_pips (${ game.ring_slots()[slot].tier })
            PixelBar (
                style: METER_BAR,
                height: Dimension::px(theme::METER_H_THIN),
                track_color: theme::TRACK,
                fill_color: ${ if game.ring_slots()[slot].locked { ColorToken::Error } else { theme::METER_CHARGE } },
                value: ${
                    let s = game.ring_slots()[slot];
                    if s.locked {
                        ratio(i32::from(game.hud().lock_pct), 100)
                    } else {
                        1.0 - (s.cooldown_pct as f32 / 100.0).clamp(0.0, 1.0)
                    }
                }
            )
        }
    }
}

const STATS_OFFENSE: Phrase = Phrase::new("Offense", "输出");
const STATS_SURVIVAL: Phrase = Phrase::new("Survival", "生存");

const OFFENSE_STATS: [Stat; 7] = [
    Stat::Damage,
    Stat::MeleeDamage,
    Stat::RangedDamage,
    Stat::AttackSpeed,
    Stat::CritChance,
    Stat::Range,
    Stat::Explosion,
];

const SURVIVAL_STATS: [Stat; 8] = [
    Stat::MaxHp,
    Stat::HpRegen,
    Stat::LifeSteal,
    Stat::Armor,
    Stat::Dodge,
    Stat::Speed,
    Stat::Luck,
    Stat::Harvest,
];

const COMPACT_STATS: [Stat; 4] = [Stat::MaxHp, Stat::Damage, Stat::AttackSpeed, Stat::Armor];

fn format_stat_value(stat: Stat, value: i32) -> String {
    let meta = stat.meta();
    if meta.percent {
        if meta.min < 0 && value > 0 {
            format!("+{value}%")
        } else {
            format!("{value}%")
        }
    } else if stat == Stat::MaxHp {
        format!("{value}")
    } else if value > 0 {
        format!("+{value}")
    } else {
        format!("{value}")
    }
}

fn stat_value_color(stat: Stat, value: i32) -> ColorToken {
    let base = stat.meta().base;
    if stat == Stat::MaxHp {
        if value > base {
            ColorToken::Success
        } else if value < base {
            ColorToken::Error
        } else {
            ColorToken::OnSurface
        }
    } else if value > 0 {
        ColorToken::Success
    } else if value < 0 {
        ColorToken::Error
    } else {
        ColorToken::OnSurfaceVariant
    }
}

#[compose]
fn stats_panel(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.stats_panel() },
            shrink: 0,
            width: @width {
                Dimension::px(
                    pick(
                        width,
                        (width.to_int() - 24).clamp(184, 240),
                        (width.to_int() - 32).clamp(480, 668),
                    ),
                )
            },
            padding: @width { pad(width, 6, theme::GAP_MD) },
            row_gap: @width { pick(width, 4, theme::GAP_SM) },
            column_gap: @width { pick(width, 4, theme::GAP_SM) },
            align: AlignItems::Stretch
        ) [
            Surface {
                skin: Skin::Panel,
                accent: ColorToken::Primary,
            },
            IgnoreHitTest,
        ] {
            // Header: title + active hero name on left, [Tab] dismiss cap on right.
            Row (
                width: Dimension::FULL,
                gap: theme::GAP_SM,
                align: AlignItems::Center,
                justify: JustifyContent::SpaceBetween
            ) {
                Row (
                    gap: theme::GAP_SM,
                    align: AlignItems::Center
                ) {
                    Text (
                        style: LABEL,
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                        text_color: ColorToken::Primary,
                        text: ${ i18n::STATS }
                    )
                    Text (
                        visible: @width { !is_compact(width) },
                        style: CAPTION_START,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${ i18n::phrase(game.hud().character.def().name) }
                    )
                }
                View (visible: @width { !is_compact(width) }) {
                    prompt_cap (game.clone(), PROMPT_STATS)
                }
            }
            // Hairline separator below header.
            View (
                width: Dimension::FULL,
                height: Dimension::px(1),
                bg_color: theme::EDGE_SOFT
            )
            // Wide desktop layout: horizontal 2-pane sheet so all 5 Set Combos +
            // Ring resonances fit side-by-side next to Offense/Survival without
            // ever growing past 720p viewport height.
            Row (
                visible: @width { !is_compact(width) },
                width: Dimension::FULL,
                gap: theme::GAP_MD,
                align: AlignItems::Stretch
            ) {
                // Left pane: Offense | Survival stats + Weapon/Item loadout footer.
                Column (
                    width: Dimension::px(284),
                    shrink: 0,
                    row_gap: theme::GAP_SM,
                    column_gap: theme::GAP_SM,
                    align: AlignItems::Stretch,
                    justify: JustifyContent::SpaceBetween
                ) {
                    Row (
                        width: Dimension::FULL,
                        gap: theme::GAP_SM,
                        align: AlignItems::Stretch
                    ) {
                        Column (
                            grow: 1,
                            min_width: 0,
                            row_gap: 2,
                            column_gap: 2,
                            align: AlignItems::Stretch
                        ) {
                            Text (
                                style: CAPTION_START,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::COIN,
                                text: ${ STATS_OFFENSE }
                            )
                            walk ${ OFFENSE_STATS.iter().enumerate() } with entry by entry.0 {
                                stat_row (game.clone(), *entry.1, entry.0)
                            }
                        }
                        View (
                            width: Dimension::px(1),
                            bg_color: theme::EDGE_SOFT
                        )
                        Column (
                            grow: 1,
                            min_width: 0,
                            row_gap: 2,
                            column_gap: 2,
                            align: AlignItems::Stretch
                        ) {
                            Text (
                                style: CAPTION_START,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::METER_HP,
                                text: ${ STATS_SURVIVAL }
                            )
                            walk ${ SURVIVAL_STATS.iter().enumerate() } with entry by entry.0 {
                                stat_row (game.clone(), *entry.1, entry.0)
                            }
                        }
                    }
                    Column (
                        width: Dimension::FULL,
                        row_gap: theme::GAP_XS,
                        column_gap: theme::GAP_XS,
                        align: AlignItems::Stretch
                    ) {
                        View (
                            width: Dimension::FULL,
                            height: Dimension::px(1),
                            bg_color: theme::EDGE_SOFT
                        )
                        Row (
                            width: Dimension::FULL,
                            gap: theme::GAP_MD,
                            align: AlignItems::Center,
                            justify: JustifyContent::SpaceBetween
                        ) {
                            Text (
                                style: CAPTION_START,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::COIN,
                                text: ${ format_args!("{} {}/6", i18n::WEAPON.get(), game.weapon_count()) },
                                capacity: 18
                            )
                            Text (
                                style: CAPTION,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::TIER[1],
                                text: ${ format_args!("{} {}", i18n::ITEM.get(), game.read(| g | g.sim.items.len())) },
                                capacity: 18
                            )
                        }
                        // Live 6-Ring damage share mini-bars (throttled sync every 12 frames).
                        Row (
                            visible: ${ game.ring_telemetry().iter().any(|t| t.total > 0) },
                            width: Dimension::FULL,
                            gap: 3,
                            align: AlignItems::Center
                        ) {
                            walk ${ 0..6usize } with slot by slot {
                                Column (
                                    grow: 1,
                                    min_width: 0,
                                    row_gap: 1,
                                    column_gap: 1,
                                    align: AlignItems::Stretch
                                ) {
                                    Text (
                                        style: CAPTION,
                                        height: Dimension::px(12),
                                        text_color: ${
                                            let all = game.ring_telemetry();
                                            if crate::ui::circuit::mvp_ring_slot(&all) == Some(slot) {
                                                theme::COIN
                                            } else if all[slot].total > 0 {
                                                theme::METER_SHIELD
                                            } else {
                                                ColorToken::OnSurfaceVariant
                                            }
                                        },
                                        text: ${
                                            let t = game.ring_telemetry()[slot];
                                            if t.total > 0 {
                                                format!("#{} {}%", slot + 1, t.share_pct)
                                            } else {
                                                format!("#{}", slot + 1)
                                            }
                                        },
                                        capacity: 10
                                    )
                                    PixelBar (
                                        height: Dimension::px(3),
                                        border_radius: Fixed::ZERO,
                                        track_color: theme::TRACK,
                                        fill_color: ${
                                            let all = game.ring_telemetry();
                                            if crate::ui::circuit::mvp_ring_slot(&all) == Some(slot) {
                                                theme::COIN
                                            } else {
                                                theme::METER_SHIELD
                                            }
                                        },
                                        value: ${ Fixed::from_ratio(i32::from(game.ring_telemetry()[slot].share_pct), 100) }
                                    )
                                }
                            }
                        }
                        Row (
                            visible: ${ game.hud().ring_closed_loop },
                            width: Dimension::FULL,
                            padding: Padding {
                                top: Dimension::px(3),
                                right: Dimension::px(8),
                                bottom: Dimension::px(3),
                                left: Dimension::px(10),
                            },
                            align: AlignItems::Center
                        ) [
                            Surface {
                                skin: Skin::Well,
                                accent: theme::COIN,
                            },
                            IgnoreHitTest,
                        ] {
                            View (
                                position: Position::Absolute,
                                top: 2,
                                left: 2,
                                width: Dimension::px(3),
                                height: Dimension::px(16),
                                bg_color: theme::COIN
                            ) [
                                IgnoreHitTest,
                            ]
                            Text (
                                style: CAPTION_START,
                                grow: 1,
                                min_width: 0,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::COIN,
                                text: ${ i18n::COMBO_CLOSED_LOOP }
                            )
                        }
                        Row (
                            visible: ${ game.hud().oom_disaster_resonance },
                            width: Dimension::FULL,
                            padding: Padding {
                                top: Dimension::px(3),
                                right: Dimension::px(8),
                                bottom: Dimension::px(3),
                                left: Dimension::px(10),
                            },
                            align: AlignItems::Center
                        ) [
                            Surface {
                                skin: Skin::Well,
                                accent: theme::TIER[2],
                            },
                            IgnoreHitTest,
                        ] {
                            View (
                                position: Position::Absolute,
                                top: 2,
                                left: 2,
                                width: Dimension::px(3),
                                height: Dimension::px(16),
                                bg_color: theme::TIER[2]
                            ) [
                                IgnoreHitTest,
                            ]
                            Text (
                                style: CAPTION_START,
                                grow: 1,
                                min_width: 0,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: theme::TIER[2],
                                text: ${ i18n::COMBO_OOM_RESONANCE }
                            )
                        }
                        // Clear Tech Debt threshold & 3D Camera tactical bonus rules right inside Stats!
                        Row (
                            width: Dimension::FULL,
                            padding: Padding {
                                top: Dimension::px(3),
                                right: Dimension::px(8),
                                bottom: Dimension::px(3),
                                left: Dimension::px(10),
                            },
                            align: AlignItems::Center
                        ) [
                            Surface {
                                skin: Skin::Well,
                                accent: theme::METER_DEBT,
                            },
                            IgnoreHitTest,
                        ] {
                            View (
                                position: Position::Absolute,
                                top: 2,
                                left: 2,
                                width: Dimension::px(3),
                                height: Dimension::px(16),
                                bg_color: ${
                                    let d = game.hud().debt_pct;
                                    if d >= 70 {
                                        ColorToken::Error
                                    } else if d >= 30 {
                                        theme::METER_DEBT
                                    } else {
                                        ColorToken::Success
                                    }
                                }
                            ) [
                                IgnoreHitTest,
                            ]
                            Text (
                                style: CAPTION_START,
                                grow: 1,
                                min_width: 0,
                                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                                text_color: ${
                                    let d = game.hud().debt_pct;
                                    if d >= 70 {
                                        ColorToken::Error
                                    } else if d >= 30 {
                                        theme::METER_DEBT
                                    } else {
                                        ColorToken::Success
                                    }
                                },
                                text: ${
                                    let d = game.hud().debt_pct;
                                    let tier = if d >= 100 {
                                        i18n::DEBT_TIER_MAX.get()
                                    } else if d >= 70 {
                                        i18n::DEBT_TIER_HOT.get()
                                    } else if d >= 30 {
                                        i18n::DEBT_TIER_WARN.get()
                                    } else {
                                        i18n::DEBT_TIER_CLEAN.get()
                                    };
                                    format!("{} {}%: {tier}", i18n::TECH_DEBT.get(), d)
                                },
                                capacity: 48
                            )
                        }
                        Text (
                            style: CAPTION_START,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: ColorToken::Secondary,
                            text: ${ i18n::CAMERA_3D_BONUS }
                        )
                    }
                }
                // Vertical separator between Stats pane and Set Combos pane.
                View (
                    width: Dimension::px(1),
                    bg_color: theme::EDGE_SOFT
                )
                // Right pane: Set Combos & 3-Piece Transformation Inspector.
                Column (
                    grow: 1,
                    min_width: 0,
                    row_gap: 2,
                    column_gap: 2,
                    align: AlignItems::Stretch
                ) {
                    Text (
                        style: CAPTION_START,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${ i18n::COMBO_SECTION }
                    )
                    Row (
                        width: Dimension::FULL,
                        gap: 2,
                        align: AlignItems::Center
                    ) {
                        walk ${ TransformTag::ALL[..4].iter().enumerate() } with entry by entry.0 {
                            combo_tag_pill (game.clone(), *entry.1)
                        }
                    }
                    Row (
                        width: Dimension::FULL,
                        gap: 2,
                        align: AlignItems::Center
                    ) {
                        walk ${ TransformTag::ALL[4..].iter().enumerate() } with entry by entry.0 {
                            combo_tag_pill (game.clone(), *entry.1)
                        }
                    }
                    walk ${ TransformTag::ALL.iter().enumerate() } with entry by entry.0 {
                        active_combo_row (game.clone(), *entry.1)
                    }
                    Text (
                        visible: ${ game.hud().transformations == 0 && game.hud().tag_counts.iter().all(|&c| c == 0) },
                        style: CAPTION_START,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${ i18n::COMBO_HINT }
                    )
                }
            }
            // Compact layout: 4 core combat attributes.
            Column (
                visible: @width { is_compact(width) },
                width: Dimension::FULL,
                row_gap: 2,
                column_gap: 2,
                align: AlignItems::Stretch
            ) {
                walk ${ COMPACT_STATS.iter().enumerate() } with entry by entry.0 {
                    stat_row (game.clone(), *entry.1, entry.0)
                }
            }
        }
    }
}

#[compose]
fn combo_tag_pill(game: model!(Game), tag: TransformTag) -> Entity {
    let idx = tag as usize;
    let bit = tag.bit();
    let short = i18n::phrase(tag.def().short);
    ui! {
        Surface (
            skin: Skin::Badge,
            accent: ${
                let hud = game.hud();
                if (hud.transformations & bit) != 0 {
                    theme::COIN
                } else if hud.tag_counts[idx] > 0 {
                    theme::TIER[1]
                } else {
                    theme::EDGE_SOFT
                }
            },
            direction: FlexDirection::Row,
            grow: 1,
            min_width: 0,
            height: Dimension::px(22),
            padding: Padding::hv_px(3, 0),
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            IgnoreHitTest,
        ] {
            Text (
                style: CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    let hud = game.hud();
                    if (hud.transformations & bit) != 0 {
                        theme::COIN
                    } else if hud.tag_counts[idx] > 0 {
                        theme::TIER[1]
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ format_args!("{}{}/3", short.get(), game.hud().tag_counts[idx].min(3)) },
                capacity: 12
            )
        }
    }
}

#[compose]
fn active_combo_row(game: model!(Game), tag: TransformTag) -> Entity {
    let idx = tag as usize;
    let bit = tag.bit();
    let (name, desc) = transform_meta(tag);
    ui! {
        Surface (
            // Show unlocked (3/3) and near-complete (2/3) rows first, plus 1/3 previews while compact.
            visible: ${
                let hud = game.hud();
                let done = (hud.transformations & bit) != 0;
                let count = hud.tag_counts[idx];
                if done || count >= 2 {
                    true
                } else if count == 1 {
                    let priority_rows = TransformTag::ALL
                        .iter()
                        .filter(|t| {
                            (hud.transformations & t.bit()) != 0 || hud.tag_counts[**t as usize] >= 2
                        })
                        .count();
                    priority_rows < 5
                } else {
                    false
                }
            },
            skin: Skin::Well,
            accent: ${ if (game.hud().transformations & bit) != 0 { theme::COIN } else { theme::TIER[1] } },
            direction: FlexDirection::Column,
            width: Dimension::FULL,
            padding: Padding {
                top: Dimension::px(3),
                right: Dimension::px(8),
                bottom: Dimension::px(3),
                left: Dimension::px(11),
            },
            row_gap: 0,
            column_gap: 0,
            align: AlignItems::Stretch
        ) [
            SurfaceTrim {
                accent_edge: Some(true),
                left_pillar: Some(true),
                ..Default::default()
            },
            IgnoreHitTest,
        ] {
            Text (
                style: CAPTION_START,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${ if (game.hud().transformations & bit) != 0 { theme::COIN } else { theme::TIER[1] } },
                text: ${ format_args!("{} ({}/3)", name.get(), game.hud().tag_counts[idx].min(3)) },
                capacity: 32
            )
            Text (
                style: CAPTION_START,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${
                    if (game.hud().transformations & bit) != 0 {
                        ColorToken::OnSurface
                    } else {
                        ColorToken::OnSurfaceVariant
                    }
                },
                text: ${ desc }
            )
        }
    }
}

#[compose]
fn stat_row(game: model!(Game), stat: Stat, row: usize) -> Entity {
    let meta = stat.meta();
    let striped = row.is_multiple_of(2);
    if striped {
        ui! {
            Row (
                width: Dimension::FULL,
                gap: theme::GAP_XS,
                padding: (Dimension::px(5), Dimension::px(2)),
                border_radius: theme::RADIUS_CHIP,
                bg_color: ColorToken::SurfaceVariant,
                align: AlignItems::Center
            ) [
                IgnoreHitTest,
            ] {
                stat_row_inner (game.clone(), stat, meta.name)
            }
        }
    } else {
        ui! {
            Row (
                width: Dimension::FULL,
                gap: theme::GAP_XS,
                padding: (Dimension::px(5), Dimension::px(2)),
                align: AlignItems::Center
            ) [
                IgnoreHitTest,
            ] {
                stat_row_inner (game.clone(), stat, meta.name)
            }
        }
    }
}

#[compose]
fn stat_row_inner(game: model!(Game), stat: Stat, name: crate::data::Text) -> Entity {
    ui! {
        Row (width: Dimension::FULL, gap: theme::GAP_XS, align: AlignItems::Center) [
            IgnoreHitTest,
        ] {
            Text (
                style: CAPTION_START,
                grow: 1,
                min_width: 0,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurface,
                text: ${ i18n::phrase(name) }
            )
            Text (
                style: LABEL,
                shrink: 0,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ${ stat_value_color(stat, game.stats()[stat as usize]) },
                text: ${ format_stat_value(stat, game.stats()[stat as usize]) },
                capacity: 12
            )
        }
    }
}

/// The boss on the field, as a phrase; empty while no boss is alive.
fn boss_name(game: &crate::model::GameHandle) -> Phrase {
    game.hud()
        .boss_name
        .map_or(i18n::BOSS, |kind| i18n::phrase(kind.def().name))
}

// --- combat feedback overlays -------------------------------------------------
//
// Four layers above the fight and under the menus: a red vignette while the
// player is nearly dead, a marker on the screen edge toward the last hit, a
// kill-chain popup beside the kill counter, and the wave's progress bar.
//
// `Game::tick` drains the simulation's events into audio and effects before
// any binding here runs, so the overlays fold the same facts out of the
// simulation's own counters: `damage_taken` rising is a hit, and the nearest
// living enemy at that moment is where it came from.

/// How long a hit marker stays up, and how long a kill chain survives without
/// another kill.
const HIT_SHOW_MS: u64 = 900;
const COMBO_WINDOW_MS: u64 = 1_500;
/// Vignette breath: one period, and the alpha range it sweeps.
const VIGNETTE_PERIOD_MS: u64 = 900;
const VIGNETTE_LO: i32 = 110;
const VIGNETTE_SPAN: i32 = 120;
/// How far out along the hit direction the marker sits, as a percentage of the
/// screen from the centre.
const HIT_REACH: i32 = 46;

/// What the overlays remember between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CombatFeedback {
    /// Whether the counters have been seeded from a first read.
    ready: bool,
    last_damage: i32,
    last_kills: u32,
    exercise: Option<crate::model::Exercise>,
    /// Direction the last hit came from, in degrees, and when it landed.
    hit_deg: i32,
    hit_ms: Option<u64>,
    /// Kills in the current chain, and when the last one landed.
    combo: u32,
    combo_ms: Option<u64>,
}

/// Folds the simulation's counters into [`CombatFeedback`] once per animation step,
/// keeping UI `visible:` / `text:` bindings pure reads with zero side effects.
#[system(order = Animation)]
pub(crate) fn sync_combat_feedback(game: model!(Game)) {
    sync_feedback(game);
}

fn sync_feedback(game: &crate::model::GameHandle) {
    let (damage, kills, source, yaw_deg, signal) = game.read(|g| {
        (
            g.sim.damage_taken.to_int(),
            g.battle_kills(),
            g.sim.incoming,
            if g.fx.rig.third_person {
                g.fx.rig.yaw().to_int()
            } else {
                0
            },
            g.ui.combat_feedback.clone(),
        )
    });
    let now = game.clock_ms();
    let prev = signal.get_untracked();
    let mut state = prev;
    // A new run starts its counters again, so a chain or a marker from the
    // previous one must not survive into it.
    if !state.ready
        || state.exercise != game.practice()
        || damage < state.last_damage
        || kills < state.last_kills
    {
        state = CombatFeedback {
            ready: true,
            last_damage: damage,
            last_kills: kills,
            exercise: game.practice(),
            ..CombatFeedback::default()
        };
    } else {
        if damage > state.last_damage {
            state.last_damage = damage;
            state.hit_ms = source.map(|_| now);
            if let Some((dx, dy)) = source {
                let world_deg = (Fixed::atan2(dy, dx) * Fixed::from_int(180) / Fixed::PI).to_int();
                state.hit_deg = world_deg + yaw_deg;
            }
        }
        let fresh = kills.saturating_sub(state.last_kills);
        if fresh > 0 {
            let chained = state
                .combo_ms
                .is_some_and(|at| now.saturating_sub(at) <= COMBO_WINDOW_MS);
            state.combo = if chained {
                state.combo.saturating_add(fresh)
            } else {
                fresh
            };
            state.combo_ms = Some(now);
            state.last_kills = kills;
        } else if state
            .combo_ms
            .is_some_and(|at| now.saturating_sub(at) > COMBO_WINDOW_MS)
        {
            state.combo = 0;
            state.combo_ms = None;
        }
    }
    if state != prev {
        signal.set(state);
    }
}

fn feedback(game: &crate::model::GameHandle) -> CombatFeedback {
    game.read(|g| g.ui.combat_feedback.clone()).get()
}

/// Whether the player is alive and under 30% health.
fn low_health(game: &crate::model::GameHandle) -> bool {
    let hud = game.hud();
    hud.hp > 0 && hud.max_hp > 0 && hud.hp * 10 < hud.max_hp * 3
}

/// Vignette alpha: a slow breath between [`VIGNETTE_LO`] and full.
fn vignette_alpha(clock_ms: u64) -> u8 {
    let phase = Fixed::from_ratio(
        (clock_ms % VIGNETTE_PERIOD_MS) as i32,
        VIGNETTE_PERIOD_MS as i32,
    );
    let breath = (Fixed::sin_rad(phase * Fixed::PI * 2) + Fixed::ONE) / 2;
    (Fixed::from_int(VIGNETTE_LO) + Fixed::from_int(VIGNETTE_SPAN) * breath)
        .to_int()
        .clamp(0, 255) as u8
}

/// The marker's place on the screen, as percentages of the width and height:
/// sim `+y` is North (top of screen), so screen Y uses `-sin` (not `+sin`).
fn hit_percent(deg: i32) -> (i32, i32) {
    let angle = Fixed::from_int(deg) * Fixed::PI / Fixed::from_int(180);
    let reach = Fixed::from_int(HIT_REACH);
    (
        (Fixed::from_int(50) + Fixed::cos_rad(angle) * reach)
            .to_int()
            .clamp(2, 95),
        (Fixed::from_int(50) - Fixed::sin_rad(angle) * reach)
            .to_int()
            .clamp(2, 95),
    )
}

/// The marker's box: a bar lying along the screen edge it sits on, so a hit
/// from the side reads as a vertical bar and one from above as a horizontal.
fn hit_box(deg: i32) -> (i32, i32) {
    let angle = Fixed::from_int(deg) * Fixed::PI / Fixed::from_int(180);
    let (cos, sin) = (Fixed::cos_rad(angle), Fixed::sin_rad(angle));
    if cos.abs() > sin.abs() {
        (9, 34)
    } else {
        (34, 9)
    }
}

/// Whether the hit marker is on, and how far through its fade it is.
fn hit_fade(game: &crate::model::GameHandle, clock_ms: u64) -> u8 {
    let Some(at) = feedback(game).hit_ms else {
        return 0;
    };
    let age = clock_ms.saturating_sub(at);
    if age >= HIT_SHOW_MS {
        return 0;
    }
    ((HIT_SHOW_MS - age) * 255 / HIT_SHOW_MS) as u8
}

/// The kill chain worth showing: at least two kills, still inside the window.
fn combo_now(game: &crate::model::GameHandle, clock_ms: u64) -> u32 {
    let state = feedback(game);
    let live = state
        .combo_ms
        .is_some_and(|at| clock_ms.saturating_sub(at) <= COMBO_WINDOW_MS);
    if state.combo >= 2 && live {
        state.combo
    } else {
        0
    }
}

fn kill_popup_text(lang: crate::i18n::Lang, combo: u32) -> String {
    match lang {
        crate::i18n::Lang::Zh => format!("{combo} 击杀!"),
        crate::i18n::Lang::En => format!("{combo} kills!"),
    }
}

/// How far through the wave the fight is, 0.0..=1.0.
fn wave_fraction(game: &crate::model::GameHandle) -> f32 {
    let (elapsed, length) = game.read(|g| (g.sim.wave_time, g.sim.wave_len));
    if length <= Fixed::ZERO {
        return 0.0;
    }
    (elapsed / length).to_f32().clamp(0.0, 1.0)
}

/// Red bands along the four screen edges while the player is nearly dead.
#[compose]
fn low_health_vignette(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            visible: ${ low_health(&game) },
            opacity: ${ vignette_alpha(game.clock_ms()) }
        ) [
            IgnoreHitTest,
        ] {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::percent(7),
                bg_color: theme::VIGNETTE
            )
            View (
                position: Position::Absolute,
                top: Dimension::percent(93),
                left: 0,
                width: Dimension::FULL,
                height: Dimension::percent(7),
                bg_color: theme::VIGNETTE
            )
            View (
                position: Position::Absolute,
                top: Dimension::percent(7),
                left: 0,
                width: Dimension::percent(6),
                height: Dimension::percent(86),
                bg_color: theme::VIGNETTE
            )
            View (
                position: Position::Absolute,
                top: Dimension::percent(7),
                left: Dimension::percent(94),
                width: Dimension::percent(6),
                height: Dimension::percent(86),
                bg_color: theme::VIGNETTE
            )
        }
    }
}

/// A short marker on the screen edge, on the side the last hit came from.
#[compose]
fn hit_indicator(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            visible: ${ hit_fade(&game, game.clock_ms()) > 0 },
            opacity: ${ hit_fade(&game, game.clock_ms()) }
        ) [
            IgnoreHitTest,
        ] {
            View (
                position: Position::Absolute,
                left: ${ Dimension::percent(hit_percent(feedback(&game).hit_deg).0) },
                top: ${ Dimension::percent(hit_percent(feedback(&game).hit_deg).1) },
                width: ${ Dimension::px(hit_box(feedback(&game).hit_deg).0) },
                height: ${ Dimension::px(hit_box(feedback(&game).hit_deg).1) },
                border_radius: 0,
                bg_color: theme::HIT_MARK
            )
        }
    }
}

/// The wave's progress and the low-tier kill chain, anchored strictly inside
/// the top-right HUD column directly beneath `GoldCapsule` (`gap = 6px`) so
/// it never drifts away or collides with `Combo Heat`.
#[compose]
fn wave_feedback(game: model!(Game)) -> Entity {
    ui! {
        Column (
            align: AlignItems::FlexEnd,
            row_gap: 3,
            column_gap: 2,
            visible: ${
                game.hud().phase == Phase::Arena && !game.hud().tower_active
                    && !game.cine().hides_hud()
            }
        ) [
            IgnoreHitTest,
        ] {
            View (width: @width { header_pick(width, 108, 224) }) {
                PixelBar (
                    style: METER_BAR,
                    height: Dimension::px(theme::METER_H_THIN),
                    track_color: theme::TRACK,
                    fill_color: theme::METER_XP,
                    value: ${ wave_fraction(&game) }
                )
            }
            Text (
                visible: ${ combo_now(&game, game.clock_ms()) > 0 && game.hud().combo_tier == 0 },
                style: TITLE,
                font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                height: @width {
                    pick(
                        width,
                        Dimension::px(line_box(theme::TEXT_CAPTION)),
                        Dimension::px(line_box(theme::TEXT_BODY)),
                    )
                },
                text_color: ColorToken::Primary,
                text: ${ kill_popup_text(game.lang(), combo_now(&game, game.clock_ms())) },
                capacity: 24
            )
        }
    }
}

fn offer_name(kind: OfferKind) -> Phrase {
    match kind {
        OfferKind::Weapon(w, _) => i18n::phrase(w.def().name),
        OfferKind::Item(it, _) => i18n::phrase(it.def().name),
        OfferKind::Middleware(m, _) => i18n::phrase(m.def().name),
        OfferKind::ActiveArtifact(a) => i18n::phrase(a.def().name),
    }
}

mod rooms;
use rooms::{brief as room_brief, field as field_brief};

fn context_title(prompt: ContextPrompt) -> Phrase {
    match prompt {
        ContextPrompt::Pedestal { kind, .. } => offer_name(kind),
        ContextPrompt::TrialWave => Phrase::new("Elite overtime", "精英加班"),
        ContextPrompt::VaultGate { .. } => i18n::CTX_VAULT_TITLE,
        ContextPrompt::Elevator { .. } => i18n::CTX_ELEV_TITLE,
        ContextPrompt::GlitchRift { .. } => i18n::CTX_RIFT_TITLE,
        ContextPrompt::BlackMarketRift => i18n::CTX_BLACK_RIFT_TITLE,
        ContextPrompt::VendingShredder { .. } => i18n::CTX_SHREDDER_TITLE,
        ContextPrompt::PerformanceRoulette { .. } => i18n::CTX_ROULETTE_TITLE,
        ContextPrompt::RefactorTerminal { .. } => i18n::CTX_REFACTOR_TITLE,
        ContextPrompt::InternDesk { .. } => i18n::CTX_INTERN_TITLE,
        ContextPrompt::ShopBench => i18n::CTX_BENCH_TITLE,
        ContextPrompt::ShopBenchRobbed => i18n::CTX_BENCH_ROBBED_TITLE,
        ContextPrompt::WorkOrder { kind } => {
            let (en, zh) = kind.name();
            Phrase::new(en, zh)
        }
        ContextPrompt::None => Phrase::new("", ""),
    }
}

fn context_subtitle(prompt: ContextPrompt, lang: Lang) -> String {
    match prompt {
        ContextPrompt::Pedestal { kind, .. } => match kind {
            crate::sim::OfferKind::Weapon(w, _) => i18n::phrase(w.def().desc).get().to_owned(),
            crate::sim::OfferKind::Item(it, _) => i18n::phrase(it.def().desc).get().to_owned(),
            crate::sim::OfferKind::Middleware(m, _) => i18n::phrase(m.def().desc).get().to_owned(),
            crate::sim::OfferKind::ActiveArtifact(a) => i18n::phrase(a.def().desc).get().to_owned(),
        },
        ContextPrompt::TrialWave => {
            Phrase::new("Walk out to bank this round", "离开房间，保留本轮收益")
                .get()
                .to_owned()
        }
        ContextPrompt::BlackMarketRift => i18n::CTX_BLACK_RIFT_DESC.get().to_owned(),
        ContextPrompt::VendingShredder { .. } => i18n::CTX_SHREDDER_DESC.get().to_owned(),
        ContextPrompt::PerformanceRoulette { uses_left, .. } => {
            if uses_left == 0 {
                i18n::CTX_ROULETTE_DONE.get().to_owned()
            } else {
                format!("{} ({uses_left}/2)", i18n::CTX_ROULETTE_DESC.get())
            }
        }
        ContextPrompt::RefactorTerminal {
            uses_left,
            candidate,
            ..
        } => {
            if uses_left == 0 {
                i18n::CTX_REFACTOR_DONE.get().to_owned()
            } else if let Some((id, tier)) = candidate {
                let name = i18n::phrase(id.def().name).get();
                match lang {
                    Lang::Zh => format!("目标: {name} T{tier} ({uses_left}/2)"),
                    Lang::En => format!("Target: {name} T{tier} ({uses_left}/2)"),
                }
            } else {
                i18n::CTX_REFACTOR_EMPTY.get().to_owned()
            }
        }
        ContextPrompt::InternDesk {
            uses_left,
            already_maxed,
            graduated,
            has_intern,
            ..
        } => {
            if uses_left == 0 {
                i18n::CTX_INTERN_DONE.get().to_owned()
            } else if graduated {
                i18n::CTX_INTERN_GRADUATED.get().to_owned()
            } else if already_maxed {
                i18n::CTX_INTERN_MAXED.get().to_owned()
            } else if has_intern {
                i18n::CTX_INTERN_DESC_UP.get().to_owned()
            } else {
                i18n::CTX_INTERN_DESC_NEW.get().to_owned()
            }
        }
        ContextPrompt::ShopBenchRobbed => i18n::CTX_BENCH_ROBBED_DESC.get().to_owned(),
        ContextPrompt::WorkOrder { kind } => {
            let (en, zh) = kind.subtitle();
            Phrase::new(en, zh).get().to_owned()
        }
        ContextPrompt::VaultGate { .. }
        | ContextPrompt::Elevator { .. }
        | ContextPrompt::GlitchRift { .. }
        | ContextPrompt::ShopBench
        | ContextPrompt::None => String::new(),
    }
}

fn context_tech_icon(game: &Game, _slot: usize) -> Option<usize> {
    match game.hud.context_prompt {
        ContextPrompt::Pedestal {
            kind: crate::sim::OfferKind::Middleware(id, _),
            ..
        } => Some(crate::materials::middleware_icon_index(id)),
        ContextPrompt::Pedestal {
            kind: crate::sim::OfferKind::ActiveArtifact(id),
            ..
        } => Some(crate::materials::active_icon_index(id)),
        _ => None,
    }
}

fn context_has_tech_icon(prompt: ContextPrompt) -> bool {
    matches!(
        prompt,
        ContextPrompt::Pedestal {
            kind: crate::sim::OfferKind::Middleware(_, _)
                | crate::sim::OfferKind::ActiveArtifact(_),
            ..
        }
    )
}

fn context_pedestal_tier(prompt: ContextPrompt) -> u8 {
    match prompt {
        ContextPrompt::Pedestal { kind, .. } => match kind {
            crate::sim::OfferKind::Weapon(_, t)
            | crate::sim::OfferKind::Item(_, t)
            | crate::sim::OfferKind::Middleware(_, t) => t,
            crate::sim::OfferKind::ActiveArtifact(_) => 3,
        },
        _ => 0,
    }
}

fn context_middleware_scope(prompt: ContextPrompt) -> Option<Phrase> {
    match prompt {
        ContextPrompt::Pedestal {
            kind: crate::sim::OfferKind::Middleware(id, _),
            ..
        } => Some(match id.def().scope {
            crate::data::MiddlewareScope::Downstream => i18n::SCOPE_DOWNSTREAM,
            crate::data::MiddlewareScope::BothNeighbors => i18n::SCOPE_BOTH,
        }),
        _ => None,
    }
}

fn context_accent(prompt: ContextPrompt) -> ColorToken {
    match prompt {
        ContextPrompt::Pedestal { kind, .. } => match kind {
            crate::sim::OfferKind::Middleware(_, _) => theme::TIER[2],
            crate::sim::OfferKind::ActiveArtifact(_) => theme::COIN,
            crate::sim::OfferKind::Weapon(_, t) | crate::sim::OfferKind::Item(_, t) => {
                theme::tier(t)
            }
        },
        ContextPrompt::BlackMarketRift | ContextPrompt::ShopBenchRobbed => ColorToken::Error,
        ContextPrompt::RefactorTerminal { .. } => theme::METER_SHIELD,
        ContextPrompt::InternDesk { .. } => ColorToken::Success,
        ContextPrompt::WorkOrder { .. } => theme::COIN,
        _ => theme::COIN,
    }
}

fn adapt_prompt_key(text: String, mode: InputMode, keybinds: &[u8; 16]) -> String {
    match mode {
        InputMode::Keyboard => {
            let k1 = crate::settings::action_key_label(
                keybinds,
                crate::settings::CombatAction::Interact1,
            );
            let k2 = crate::settings::action_key_label(
                keybinds,
                crate::settings::CombatAction::Interact2,
            );
            text.replace("[G]", &format!("[{k1}]"))
                .replace("[H]", &format!("[{k2}]"))
        }
        InputMode::Gamepad => text.replace("[G]", "[A]").replace("[H]", "[X]"),
        InputMode::Touch => text
            .replace(" [G]", "")
            .replace(" [H]", "")
            .replace(" [B]", ""),
    }
}

fn context_primary_label(prompt: ContextPrompt, mode: InputMode, keybinds: &[u8; 16]) -> String {
    let raw = match prompt {
        ContextPrompt::Pedestal {
            vault_choice: true, ..
        } => Phrase::new("Pick one [G]", "二选一 [G]").get().to_owned(),
        ContextPrompt::Pedestal { price, .. } if price <= 0 => {
            i18n::CTX_PICK_FREE.get().to_string()
        }
        ContextPrompt::Pedestal { price, .. } => format!("{} ({price})", i18n::CTX_BUY.get()),
        ContextPrompt::VaultGate {
            pay_cost,
            can_afford,
            ..
        } => {
            if can_afford {
                format!("{} ({pay_cost})", i18n::CTX_VAULT_PAY.get())
            } else {
                format!("{} {pay_cost}", Phrase::new("Need", "需材料").get())
            }
        }
        ContextPrompt::Elevator { floor, .. } if floor >= 4 => {
            i18n::CTX_ELEV_CLOCKOUT.get().to_string()
        }
        ContextPrompt::Elevator { .. } => i18n::CTX_ELEV_NEXT.get().to_string(),
        ContextPrompt::GlitchRift { can_nasdaq, .. } if can_nasdaq => {
            i18n::CTX_RIFT_NASDAQ.get().to_string()
        }
        ContextPrompt::GlitchRift {
            can_void_404: true, ..
        } => i18n::CTX_RIFT_VOID.get().to_string(),
        ContextPrompt::GlitchRift { .. } => i18n::CTX_RIFT_B2.get().to_string(),
        ContextPrompt::BlackMarketRift => i18n::CTX_BLACK_RIFT_OPEN.get().to_string(),
        ContextPrompt::VendingShredder { cost, .. } => {
            format!("{} ({cost})", i18n::CTX_SHREDDER_USE.get())
        }
        ContextPrompt::PerformanceRoulette {
            uses_shield,
            vital_cost,
            ..
        } => {
            let unit = if uses_shield { "SHD" } else { "HP" };
            format!("{} (-{vital_cost} {unit})", i18n::CTX_ROULETTE_HP.get())
        }
        ContextPrompt::RefactorTerminal { .. } => {
            format!("{} (-25%)", i18n::CTX_REFACTOR_DEBT.get())
        }
        ContextPrompt::InternDesk {
            cost,
            already_maxed,
            graduated,
            has_intern,
            ..
        } => {
            if graduated {
                i18n::CTX_INTERN_GRADUATED.get().to_string()
            } else if already_maxed {
                i18n::CTX_INTERN_MAXED.get().to_string()
            } else if has_intern {
                format!("{} ({cost})", i18n::CTX_INTERN_PROMOTE.get())
            } else {
                i18n::CTX_INTERN_RECRUIT.get().to_string()
            }
        }
        ContextPrompt::TrialWave => Phrase::new("Next wave [G]", "下一拨 [G]").get().to_string(),
        ContextPrompt::ShopBench => i18n::CTX_BENCH_OPEN.get().to_string(),
        ContextPrompt::WorkOrder { .. } => Phrase::new("Open Ticket [G]", "查看工单 [G]")
            .get()
            .to_string(),
        ContextPrompt::ShopBenchRobbed | ContextPrompt::None => String::new(),
    };
    adapt_prompt_key(raw, mode, keybinds)
}

fn context_secondary_label(prompt: ContextPrompt, mode: InputMode, keybinds: &[u8; 16]) -> String {
    let raw = match prompt {
        ContextPrompt::Pedestal { debt_cost, .. } => {
            format!("{} (+{debt_cost}%)", i18n::CTX_DEBT_BUY.get())
        }
        ContextPrompt::VaultGate {
            can_debt: false, ..
        } => Phrase::new("No credit", "额度不足").get().to_owned(),
        ContextPrompt::VaultGate { debt_cost, .. } => {
            format!("{} +{debt_cost}%", i18n::CTX_VAULT_DEBT.get())
        }
        ContextPrompt::Elevator { .. } => i18n::CTX_ELEV_LAP.get().to_string(),
        ContextPrompt::GlitchRift {
            can_void_404: true, ..
        } => i18n::CTX_RIFT_VOID.get().to_string(),
        ContextPrompt::GlitchRift { .. } => i18n::CTX_RIFT_B2.get().to_string(),
        ContextPrompt::PerformanceRoulette {
            debt_cost,
            can_debt,
            ..
        } => {
            if can_debt {
                format!("{} (+{debt_cost}%)", i18n::CTX_ROULETTE_DEBT.get())
            } else {
                Phrase::new("No credit", "额度不足").get().to_owned()
            }
        }
        ContextPrompt::RefactorTerminal { .. } => {
            format!("{} (+8%D/+6%S)", i18n::CTX_REFACTOR_STAT.get())
        }
        ContextPrompt::TrialWave
        | ContextPrompt::BlackMarketRift
        | ContextPrompt::VendingShredder { .. }
        | ContextPrompt::InternDesk { .. }
        | ContextPrompt::ShopBench
        | ContextPrompt::ShopBenchRobbed
        | ContextPrompt::WorkOrder { .. }
        | ContextPrompt::None => String::new(),
    };
    adapt_prompt_key(raw, mode, keybinds)
}

fn context_has_secondary(prompt: ContextPrompt) -> bool {
    match prompt {
        ContextPrompt::Pedestal { can_debt, .. } => can_debt,
        ContextPrompt::VaultGate { can_debt, .. } => can_debt,
        ContextPrompt::PerformanceRoulette {
            uses_left,
            can_debt,
            ..
        } => uses_left > 0 && can_debt,
        ContextPrompt::RefactorTerminal {
            uses_left,
            can_extract,
            ..
        } => uses_left > 0 && can_extract,
        ContextPrompt::Elevator { floor, .. } => floor >= 4,
        ContextPrompt::GlitchRift {
            can_nasdaq,
            can_void_404,
            can_prod_b2,
        } => (can_nasdaq && can_void_404) || (can_nasdaq && !can_void_404 && can_prod_b2),
        ContextPrompt::TrialWave
        | ContextPrompt::BlackMarketRift
        | ContextPrompt::VendingShredder { .. }
        | ContextPrompt::InternDesk { .. }
        | ContextPrompt::ShopBench
        | ContextPrompt::ShopBenchRobbed
        | ContextPrompt::WorkOrder { .. }
        | ContextPrompt::None => false,
    }
}

fn context_has_tertiary(prompt: ContextPrompt) -> bool {
    matches!(
        prompt,
        ContextPrompt::GlitchRift {
            can_void_404: true,
            can_prod_b2: true,
            ..
        }
    )
}

// Keep keyboard input responsive, but don't advertise the destination
// workbench while the camera is still flying past other rooms.
fn show_context(game: &crate::model::GameHandle) -> bool {
    let _ = game.revision();
    game.hud().phase == Phase::Arena
        && game.hud().context_prompt != ContextPrompt::None
        && !game.read(|g| g.fx.floor_panning())
}

/// Keep the approach clear in low keyboard/gamepad windows when facing a vault
/// door; Touch mode uses the elevated floating `touch_context_card` in the
/// focal zone instead of hiding prompts at the bottom bezel.
fn context_docked(game: &crate::model::GameHandle) -> bool {
    show_context(game)
        && is_compact(game.read(|g| g.input.viewport[0]))
        && game.input_mode() != InputMode::Touch
        && gate_prompt(game)
}

fn show_touch_context(game: &crate::model::GameHandle) -> bool {
    show_context(game) && game.input_mode() == InputMode::Touch
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TouchPromptBox {
    left: i32,
    width: i32,
    height: i32,
    tight: bool,
    show_subtitle: bool,
}

fn touch_prompt_box(game: &crate::model::GameHandle) -> TouchPromptBox {
    let _ = game.revision();
    let area = crate::ui::safe_area::current();
    let cw = area.content_width().max(240);
    let ch = area.content_height().max(200);
    let hud = game.hud();
    let save = game.read(|g| g.save.clone());
    let left_handed = save.touch_left_handed();
    let eff_scale = crate::touch::effective_touch_scale(area, save.touch_scale());
    let rect = Rect::new(
        Fixed::ZERO,
        Fixed::ZERO,
        Fixed::from_int(cw),
        Fixed::from_int(ch),
    );
    let arc = crate::touch::action_arc_metrics(
        rect,
        hud.active_artifact.is_some(),
        hud.macro_slot.is_some(),
        eff_scale,
    );

    if area.portrait() {
        // Float prominently in the lower-mid focal zone directly below the hero
        // and cleanly above the scaled Touch Action Arc & Joystick.
        let bottom_clear = (arc.bottom + arc.total_h + 10).min(ch - 140).max(140);
        let side = 12;
        return TouchPromptBox {
            left: side,
            width: (cw - side * 2).max(200),
            height: (ch - bottom_clear).max(120),
            tight: cw < 340,
            show_subtitle: ch >= 520,
        };
    }

    // Landscape: float right inside the open thumb corridor between the movement
    // Virtual Joystick and scaled Touch Action Arc (mirrored when left-handed;
    // on short landscape `aim_anchor` is hidden while this card is visible).
    let compact_arc = is_compact(Fixed::from_int(cw)) || ch < 420;
    let (_, _, move_r) = crate::touch::move_rest_anchor(rect, eff_scale, false);
    let stick_clear = if compact_arc {
        crate::touch::scale_px(96, eff_scale)
    } else {
        crate::touch::scale_px(148, eff_scale)
    }
    .max(move_r.to_int() * 2 + 24);
    let arc_clear = arc.edge_pad + arc.total_w + 8;
    let (left_clear, right_clear) = if left_handed {
        (arc_clear, stick_clear)
    } else {
        (stick_clear, arc_clear)
    };
    let corridor = cw - left_clear - right_clear;

    if corridor >= 220 {
        let bottom_clear = 52;
        TouchPromptBox {
            left: left_clear,
            width: corridor,
            height: (ch - bottom_clear).max(110),
            tight: corridor < 300 || ch < 380,
            show_subtitle: ch >= 390 && corridor >= 320,
        }
    } else {
        let side = 8;
        TouchPromptBox {
            left: side,
            width: (cw - side * 2).max(200),
            height: (ch - 8).max(110),
            tight: true,
            show_subtitle: false,
        }
    }
}

fn touch_gate_slot_width(prompt: ContextPrompt, index: u8, tight: bool) -> Dimension {
    let ContextPrompt::VaultGate { pay_cost, .. } = prompt else {
        return Dimension::Auto;
    };
    let extra_digits = i32::from(pay_cost >= 1000) + i32::from(pay_cost >= 10000);
    let width = if tight {
        if index == 0 {
            96 + 6 * extra_digits
        } else {
            96
        }
    } else if index == 0 {
        118 + 8 * extra_digits
    } else {
        112
    };
    Dimension::px(width)
}

fn touch_action_label(prompt: ContextPrompt, index: u8) -> String {
    let short_rift = matches!(prompt, ContextPrompt::GlitchRift { .. });
    context_action_label(prompt, InputMode::Touch, index, short_rift, &[0u8; 16])
}

fn touch_primary_min_width(prompt: ContextPrompt, tight: bool) -> Dimension {
    if matches!(prompt, ContextPrompt::VaultGate { .. }) {
        return Dimension::Auto;
    }
    if !context_has_secondary(prompt) {
        Dimension::px(if tight { 112 } else { 148 })
    } else {
        Dimension::px(if tight { 82 } else { 100 })
    }
}

fn narrow_dock(game: &crate::model::GameHandle) -> bool {
    crate::ui::safe_area::current().content_width() < 540 && context_docked(game)
}

fn dock_title(game: &crate::model::GameHandle) -> String {
    let prompt = game.hud().context_prompt;
    let mut title = context_title(prompt).get().to_owned();
    let tier = context_pedestal_tier(prompt);
    if tier > 0 {
        title.push_str(&format!(" T{tier}"));
    }
    if let Some(scope) = context_middleware_scope(prompt) {
        title.push_str(&format!(" · {}", scope.get()));
    }
    let (badge, _) = context_pedestal_synergy_badge(game);
    if !badge.is_empty() {
        title.push_str(&format!(" · {badge}"));
    }
    title
}

// Short labels sit in the middle of the 36px content box. Long text
// scrolls inside the inset, clear of both bevels and the action buttons.
const fn dock_paragraph() -> ParagraphStyle {
    let mut style = ParagraphStyle::new().with_align(TextAlign::Start);
    style.line_height = Some(Fixed::from_int(line_box(theme::TEXT_CAPTION)));
    style
}

#[compose]
fn vault_seal() -> Entity {
    ui! {
        View (width: 14, height: 16, shrink: 0) [
            IgnoreHitTest,
        ] {
            View (
                position: Position::Absolute,
                left: 4,
                top: 0,
                width: 6,
                height: 2,
                bg_color: theme::COIN
            )
            View (
                position: Position::Absolute,
                left: 2,
                top: 2,
                width: 2,
                height: 4,
                bg_color: theme::COIN
            )
            View (
                position: Position::Absolute,
                left: 10,
                top: 2,
                width: 2,
                height: 4,
                bg_color: theme::COIN
            )
            View (
                position: Position::Absolute,
                left: 0,
                top: 6,
                width: 14,
                height: 10,
                bg_color: theme::COIN
            )
            View (
                position: Position::Absolute,
                left: 2,
                top: 6,
                width: 8,
                height: 2,
                bg_color: ColorToken::OnSurface
            )
            View (
                position: Position::Absolute,
                left: 6,
                top: 9,
                width: 2,
                height: 5,
                bg_color: theme::TRACK
            )
        }
    }
}

fn gate_prompt(game: &crate::model::GameHandle) -> bool {
    matches!(game.hud().context_prompt, ContextPrompt::VaultGate { .. })
}

#[compose]
fn context_dock(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: ${ context_docked(&game) },
            grow: 1,
            min_width: 0,
            height: 46,
            justify: JustifyContent::Center
        ) [
            IgnoreHitTest,
        ] {
            Row (
                width: Dimension::FULL,
                height: Dimension::FULL,
                max_width: ${ if gate_prompt(&game) { Dimension::px(252) } else { Dimension::FULL } },
                padding: Padding::hv_px(9, 5),
                gap: 6,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: theme::COIN,
                },
            ] {
                View (visible: ${ gate_prompt(&game) && !narrow_dock(&game) }, shrink: 0) {
                    vault_seal ()
                }
                Scroll (grow: 1, min_width: 0, height: Dimension::FULL, clip_children: true) {
                    Column (
                        width: Dimension::FULL,
                        height: Dimension::Content,
                        min_height: 36,
                        shrink: 0,
                        align: AlignItems::Stretch,
                        justify: JustifyContent::Center
                    ) {
                        Text (
                            style: CAPTION_START,
                            paragraph: dock_paragraph(),
                            text_color: ${ context_accent(game.hud().context_prompt) },
                            text: ${ dock_title(&game) },
                            capacity: 256
                        )
                        Text (
                            style: CAPTION_START,
                            paragraph: dock_paragraph(),
                            visible: ${ !context_subtitle(game.hud().context_prompt, game.lang()).is_empty() },
                            text_color: ColorToken::OnSurface,
                            text: ${ context_subtitle(game.hud().context_prompt, game.lang()) },
                            capacity: 96
                        )
                    }
                }
                context_actions (game.clone(), true)
            }
        }
    }
}
/// Non-overlapping centered hover interaction card shown above the bottom bar
/// whenever the player approaches a 3D Pedestal, Vault Laser Gate, or Elevator.
#[compose]
fn context_hover_card(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: ${
                show_context(&game) && !context_docked(&game)
                    && game.input_mode() != InputMode::Touch
            },
            // Use the gap between the two docks for the single shop action.
            // Above both docks it hides the player on short chase screens.
            translate_y: ${
                if game.hud().context_prompt == ContextPrompt::ShopBench
                    && crate::ui::safe_area::current().short_landscape()
                {
                    Fixed::from_int(30)
                } else {
                    Fixed::ZERO
                }
            },
            width: Dimension::FULL,
            justify: JustifyContent::Center,
            shrink: 0
        ) [
            IgnoreHitTest,
        ] {
            Column (
                padding: @width { pad(width, 4, 12) },
                max_width: @width { Dimension::px(pick(width, 350, 580)) },
                row_gap: 6,
                column_gap: 6,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: theme::COIN,
                },
            ] {
                Row (
                    // On short screens the button already says "Open shop".
                    // A second label here would cover the hero in chase view.
                    visible: ${
                        game.hud().context_prompt != ContextPrompt::ShopBench
                            || !crate::ui::widgets::viewport_is_short()
                    },
                    gap: theme::GAP_XS,
                    align: AlignItems::Center
                ) {
                    View (visible: ${ gate_prompt(&game) }, shrink: 0) {
                        vault_seal ()
                    }
                    Surface (
                        visible: ${ matches!(game.hud().context_prompt, ContextPrompt::WorkOrder { .. }) },
                        skin: Skin::Badge,
                        accent: ColorToken::Error,
                        height: Dimension::px(18),
                        padding: Padding::hv_px(5, 0),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        shrink: 0
                    ) [
                        IgnoreHitTest,
                    ] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: "P0"
                        )
                    }
                    View (
                        visible: ${ context_has_tech_icon(game.hud().context_prompt) },
                        width: Dimension::px(20),
                        height: Dimension::px(20),
                        shrink: 0
                    ) [
                        TechIcon {
                            game: game.clone(),
                            slot: 0,
                            resolve: context_tech_icon,
                        },
                        IgnoreHitTest,
                    ]
                    Text (
                        style: LABEL,
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        height: @width { Dimension::px(line_box(pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY))) },
                        text_color: ${ context_accent(game.hud().context_prompt) },
                        text: ${ context_title(game.hud().context_prompt) }
                    )
                    View (visible: ${ context_pedestal_tier(game.hud().context_prompt) > 0 }) {
                        tier_pips (${ context_pedestal_tier(game.hud().context_prompt) })
                    }
                    Text (
                        visible: ${ context_middleware_scope(game.hud().context_prompt).is_some() },
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::TIER[2],
                        text: ${ context_middleware_scope(game.hud().context_prompt).unwrap_or(Phrase::new("", "")) }
                    )
                    // Deterministic Set Tag progress / Auto-Merge / 6-Ring Full indicator on 3D Pedestals!
                    Text (
                        visible: ${ !context_pedestal_synergy_badge(&game).0.is_empty() },
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ context_pedestal_synergy_badge(&game).1 },
                        text: ${ context_pedestal_synergy_badge(&game).0 },
                        capacity: 48
                    )
                }
                Text (
                    visible: ${ !context_subtitle(game.hud().context_prompt, game.lang()).is_empty() },
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurface,
                    text: ${ context_subtitle(game.hud().context_prompt, game.lang()) },
                    capacity: 96
                )
                context_actions (game.clone(), false)
            }
        }
    }
}

fn context_action_label(
    prompt: ContextPrompt,
    mode: InputMode,
    index: u8,
    docked: bool,
    keybinds: &[u8; 16],
) -> String {
    if docked
        && mode != InputMode::Touch
        && let ContextPrompt::VaultGate {
            pay_cost,
            debt_cost,
            can_afford,
            can_debt,
        } = prompt
    {
        // A short keyboard/gamepad dock can share a 360px row with the HUD.
        let compact =
            |phrase: Phrase| adapt_prompt_key(phrase.get().replace(" [", "["), mode, keybinds);
        match index {
            0 if can_afford => return format!("{} {pay_cost}", compact(i18n::CTX_VAULT_PAY)),
            1 if can_debt => return format!("{}+{debt_cost}%", compact(i18n::CTX_VAULT_DEBT)),
            _ => {}
        }
    }
    if docked
        && let ContextPrompt::GlitchRift {
            can_nasdaq,
            can_void_404,
            ..
        } = prompt
    {
        return match (index, can_nasdaq, can_void_404) {
            (0, true, _) => Phrase::new("5F Nasdaq", "5F 纳斯达克"),
            (0, false, true) | (1, _, true) => Phrase::new("404 Void", "404 虚空"),
            _ => Phrase::new("B2 Prod", "B2 生产库"),
        }
        .get()
        .to_owned();
    }
    match index {
        0 => context_primary_label(prompt, mode, keybinds),
        1 => context_secondary_label(prompt, mode, keybinds),
        _ => adapt_prompt_key(i18n::CTX_RIFT_B2.get().to_string(), mode, keybinds),
    }
}

// Keep both hit targets stationary when the player runs out of credit or
// materials. A tap where "Debt" used to be must never pay with materials.
fn gate_slot_width(prompt: ContextPrompt, index: u8, docked: bool) -> Dimension {
    let ContextPrompt::VaultGate { pay_cost, .. } = prompt else {
        return Dimension::Auto;
    };
    let extra_digits = i32::from(pay_cost >= 1000) + i32::from(pay_cost >= 10000);
    let width = if index == 0 {
        76 + 6 * extra_digits
    } else {
        78
    };
    Dimension::px(width + if docked { 0 } else { 30 })
}

fn gate_slot_locked(prompt: ContextPrompt, index: u8) -> bool {
    match prompt {
        ContextPrompt::VaultGate {
            can_afford,
            can_debt,
            ..
        } => {
            if index == 0 {
                !can_afford
            } else {
                !can_debt
            }
        }
        ContextPrompt::PerformanceRoulette {
            uses_left,
            can_vital,
            can_debt,
            ..
        } => {
            if index == 0 {
                uses_left > 0 && !can_vital
            } else {
                uses_left > 0 && !can_debt
            }
        }
        ContextPrompt::RefactorTerminal {
            uses_left,
            can_debt,
            can_extract,
            ..
        } => {
            if index == 0 {
                uses_left > 0 && !can_debt
            } else {
                uses_left > 0 && !can_extract
            }
        }
        ContextPrompt::InternDesk {
            uses_left, can_use, ..
        } => index == 0 && uses_left > 0 && !can_use,
        _ => false,
    }
}

fn context_actions_visible(prompt: ContextPrompt) -> bool {
    !matches!(
        prompt,
        ContextPrompt::ShopBenchRobbed
            | ContextPrompt::None
            | ContextPrompt::PerformanceRoulette { uses_left: 0, .. }
            | ContextPrompt::RefactorTerminal { uses_left: 0, .. }
            | ContextPrompt::InternDesk { uses_left: 0, .. }
    )
}

#[compose]
fn locked_gate_slot(game: model!(Game), docked: bool, index: u8) -> Entity {
    ui! {
        View (
            visible: ${ gate_slot_locked(game.hud().context_prompt, index) },
            width: ${ gate_slot_width(game.hud().context_prompt, index, docked) },
            height: ${
                Dimension::px(
                    if docked { 36 } else { pick(game.read(|g| g.input.viewport[0]), 22, 28) },
                )
            },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::CardMuted,
                accent: theme::EDGE_SOFT,
            },
            HitTarget,
        ] {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurfaceVariant,
                text: ${
                    context_action_label(
                        game.hud().context_prompt,
                        game.input_mode(),
                        index,
                        docked,
                        &game.read(|g| g.save.clone()).keybinds(),
                    )
                },
                capacity: 32
            )
        }
    }
}

#[compose]
fn context_actions(game: model!(Game), docked: bool) -> Entity {
    let button_padding = Padding::hv_px(if docked { 5 } else { 10 }, 0);
    ui! {
        Row (
            visible: ${ context_actions_visible(game.hud().context_prompt) },
            shrink: 0,
            gap: if docked { 4 } else { theme::GAP_SM },
            align: AlignItems::Center
        ) {
            locked_gate_slot (game.clone(), docked, 0)
            View (
                visible: ${ !gate_slot_locked(game.hud().context_prompt, 0) },
                width: ${ gate_slot_width(game.hud().context_prompt, 0, docked) },
                height: ${
                    Dimension::px(
                        if docked { 36 } else { pick(game.read(|g| g.input.viewport[0]), 22, 28) },
                    )
                },
                padding: button_padding,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Primary,
                    accent: ColorToken::Primary,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnPrimary,
                    text: ${
                        context_action_label(
                            game.hud().context_prompt,
                            game.input_mode(),
                            0,
                            docked,
                            &game.read(|g| g.save.clone()).keybinds(),
                        )
                    },
                    capacity: 32
                )
            } on Tap { game.interact_primary(); }
            locked_gate_slot (game.clone(), docked, 1)
            View (
                visible: ${ context_has_secondary(game.hud().context_prompt) },
                width: ${ gate_slot_width(game.hud().context_prompt, 1, docked) },
                height: ${
                    Dimension::px(
                        if docked { 36 } else { pick(game.read(|g| g.input.viewport[0]), 22, 28) },
                    )
                },
                padding: button_padding,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Secondary,
                    accent: ColorToken::Error,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${
                        context_action_label(
                            game.hud().context_prompt,
                            game.input_mode(),
                            1,
                            docked,
                            &game.read(|g| g.save.clone()).keybinds(),
                        )
                    },
                    capacity: 32
                )
            } on Tap { game.interact_secondary(); }
            View (
                visible: ${ context_has_tertiary(game.hud().context_prompt) },
                height: ${
                    Dimension::px(
                        if docked { 36 } else { pick(game.read(|g| g.input.viewport[0]), 22, 28) },
                    )
                },
                padding: button_padding,
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Secondary,
                    accent: ColorToken::Success,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::Success,
                    text: ${
                        context_action_label(
                            game.hud().context_prompt,
                            game.input_mode(),
                            2,
                            docked,
                            &game.read(|g| g.save.clone()).keybinds(),
                        )
                    },
                    capacity: 32
                )
            } on Tap { game.interact_tertiary(); }
        }
    }
}

#[compose]
fn touch_locked_gate_slot(game: model!(Game), index: u8) -> Entity {
    ui! {
        View (
            visible: ${ gate_slot_locked(game.hud().context_prompt, index) },
            width: ${
                touch_gate_slot_width(
                    game.hud().context_prompt,
                    index,
                    touch_prompt_box(&game).tight,
                )
            },
            height: ${ Dimension::px(if touch_prompt_box(&game).tight { 34 } else { 38 }) },
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) [
            Surface {
                skin: Skin::CardMuted,
                accent: theme::EDGE_SOFT,
            },
            HitTarget,
        ] {
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: ColorToken::OnSurfaceVariant,
                text: ${ touch_action_label(game.hud().context_prompt, index) },
                capacity: 32
            )
        }
    }
}

#[compose]
fn touch_context_actions(game: model!(Game)) -> Entity {
    ui! {
        Row (
            visible: ${ context_actions_visible(game.hud().context_prompt) },
            shrink: 0,
            gap: theme::GAP_SM,
            align: AlignItems::Center,
            justify: JustifyContent::Center
        ) {
            touch_locked_gate_slot (game.clone(), 0)
            View (
                visible: ${ !gate_slot_locked(game.hud().context_prompt, 0) },
                width: ${ touch_gate_slot_width(game.hud().context_prompt, 0, touch_prompt_box(&game).tight) },
                min_width: ${ touch_primary_min_width(game.hud().context_prompt, touch_prompt_box(&game).tight) },
                height: ${ Dimension::px(if touch_prompt_box(&game).tight { 34 } else { 38 }) },
                padding: Padding::hv_px(10, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Primary,
                    accent: ColorToken::Primary,
                },
                Glint {
                    game: game.clone(),
                    period_ms: 1700,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: LABEL,
                    font_size: ${ if touch_prompt_box(&game).tight { theme::TEXT_CAPTION } else { theme::TEXT_BODY } },
                    height: ${
                        Dimension::px(
                            line_box(
                                if touch_prompt_box(&game).tight {
                                    theme::TEXT_CAPTION
                                } else {
                                    theme::TEXT_BODY
                                },
                            ),
                        )
                    },
                    text_color: ColorToken::OnPrimary,
                    text: ${ touch_action_label(game.hud().context_prompt, 0) },
                    capacity: 32
                )
            } on Tap { game.interact_primary(); }
            touch_locked_gate_slot (game.clone(), 1)
            View (
                visible: ${ context_has_secondary(game.hud().context_prompt) },
                width: ${ touch_gate_slot_width(game.hud().context_prompt, 1, touch_prompt_box(&game).tight) },
                height: ${ Dimension::px(if touch_prompt_box(&game).tight { 34 } else { 38 }) },
                padding: Padding::hv_px(10, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Secondary,
                    accent: ColorToken::Error,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ touch_action_label(game.hud().context_prompt, 1) },
                    capacity: 32
                )
            } on Tap { game.interact_secondary(); }
            View (
                visible: ${ context_has_tertiary(game.hud().context_prompt) },
                height: ${ Dimension::px(if touch_prompt_box(&game).tight { 34 } else { 38 }) },
                padding: Padding::hv_px(10, 0),
                align: AlignItems::Center,
                justify: JustifyContent::Center
            ) [
                Surface {
                    skin: Skin::Secondary,
                    accent: ColorToken::Success,
                },
                InteractionFeedback,
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::Success,
                    text: ${ touch_action_label(game.hud().context_prompt, 2) },
                    capacity: 32
                )
            } on Tap { game.interact_tertiary(); }
        }
    }
}

/// Prominent, pulsing floating interaction card for mobile Touch mode.
/// Sits directly in the focal zone (above the thumb arc in portrait, centered
/// in the open thumb corridor in landscape) instead of hiding at the bottom bezel.
#[compose]
fn touch_context_card(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ show_touch_context(&game) && !game.cine().hides_hud() },
            position: Position::Absolute,
            top: 0,
            left: ${ touch_prompt_box(&game).left },
            width: ${ Dimension::px(touch_prompt_box(&game).width) },
            height: ${ Dimension::px(touch_prompt_box(&game).height) },
            justify: JustifyContent::FlexEnd,
            align: AlignItems::Center
        ) [
            IgnoreHitTest,
        ] {
            Column (
                max_width: ${ Dimension::px(touch_prompt_box(&game).width.min(344)) },
                padding: Padding::hv_px(10, 6),
                row_gap: 4,
                column_gap: 6,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: theme::COIN,
                },
            ] {
                View (
                    visible: ${ game.hud().context_prompt != ContextPrompt::ShopBenchRobbed },
                    position: Position::Absolute,
                    top: 0,
                    left: 0,
                    width: Dimension::FULL,
                    height: Dimension::FULL
                ) [
                    Pulse {
                        game: game.clone(),
                        accent: theme::COIN,
                        period_ms: 950,
                    },
                    IgnoreHitTest,
                ]
                Row (
                    gap: 6,
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    IgnoreHitTest,
                ] {
                    View (visible: ${ gate_prompt(&game) }, shrink: 0) {
                        vault_seal ()
                    }
                    Surface (
                        visible: ${ matches!(game.hud().context_prompt, ContextPrompt::WorkOrder { .. }) },
                        skin: Skin::Badge,
                        accent: ColorToken::Error,
                        height: Dimension::px(18),
                        padding: Padding::hv_px(5, 0),
                        align: AlignItems::Center,
                        justify: JustifyContent::Center,
                        shrink: 0
                    ) [
                        IgnoreHitTest,
                    ] {
                        Text (
                            style: LABEL,
                            font_size: theme::TEXT_CAPTION,
                            height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                            text_color: theme::COIN,
                            text: "P0"
                        )
                    }
                    View (
                        visible: ${ context_has_tech_icon(game.hud().context_prompt) },
                        width: Dimension::px(18),
                        height: Dimension::px(18),
                        shrink: 0
                    ) [
                        TechIcon {
                            game: game.clone(),
                            slot: 0,
                            resolve: context_tech_icon,
                        },
                        IgnoreHitTest,
                    ]
                    View (
                        visible: ${
                            !gate_prompt(&game) && !context_has_tech_icon(game.hud().context_prompt)
                                && !matches!(game.hud().context_prompt, ContextPrompt::WorkOrder { .. })
                        },
                        width: Dimension::px(6),
                        height: Dimension::px(6),
                        bg_color: ${ context_accent(game.hud().context_prompt) },
                        shrink: 0
                    ) [
                        IgnoreHitTest,
                    ]
                    Text (
                        style: LABEL,
                        font_size: ${ if touch_prompt_box(&game).tight { theme::TEXT_CAPTION } else { theme::TEXT_BODY } },
                        height: ${
                            Dimension::px(
                                line_box(
                                    if touch_prompt_box(&game).tight {
                                        theme::TEXT_CAPTION
                                    } else {
                                        theme::TEXT_BODY
                                    },
                                ),
                            )
                        },
                        text_color: ${ context_accent(game.hud().context_prompt) },
                        text: ${ context_title(game.hud().context_prompt) }
                    )
                    View (visible: ${ context_pedestal_tier(game.hud().context_prompt) > 0 }) {
                        tier_pips (${ context_pedestal_tier(game.hud().context_prompt) })
                    }
                    Text (
                        visible: ${ context_middleware_scope(game.hud().context_prompt).is_some() },
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::TIER[2],
                        text: ${ context_middleware_scope(game.hud().context_prompt).unwrap_or(Phrase::new("", "")) }
                    )
                    Text (
                        visible: ${ !context_pedestal_synergy_badge(&game).0.is_empty() },
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ context_pedestal_synergy_badge(&game).1 },
                        text: ${ context_pedestal_synergy_badge(&game).0 },
                        capacity: 48
                    )
                }
                Text (
                    visible: ${
                        touch_prompt_box(&game).show_subtitle
                            && !context_subtitle(game.hud().context_prompt, game.lang()).is_empty()
                    },
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ context_subtitle(game.hud().context_prompt, game.lang()) },
                    capacity: 96
                )
                touch_context_actions (game.clone())
            }
        }
    }
}

const TRANSFORM_BANNER_MS: u64 = 5_200;

fn transform_meta(tag: TransformTag) -> (Phrase, Phrase) {
    match tag {
        TransformTag::MemeCat => (i18n::XFORM_CAT_NAME, i18n::XFORM_CAT_DESC),
        TransformTag::AiCode => (i18n::XFORM_AGI_NAME, i18n::XFORM_AGI_DESC),
        TransformTag::SlackHeal => (i18n::XFORM_CAPY_NAME, i18n::XFORM_CAPY_DESC),
        TransformTag::HardwareOps => (i18n::XFORM_MECH_NAME, i18n::XFORM_MECH_DESC),
        TransformTag::CapitalDebt => (i18n::XFORM_REAPER_NAME, i18n::XFORM_REAPER_DESC),
        TransformTag::ElementalAlch => (i18n::XFORM_ALCH_NAME, i18n::XFORM_ALCH_DESC),
        TransformTag::VoidKernel => (i18n::XFORM_VOID_NAME, i18n::XFORM_VOID_DESC),
        TransformTag::CrunchOverdrive => (i18n::XFORM_OVERDRIVE_NAME, i18n::XFORM_OVERDRIVE_DESC),
    }
}

/// Non-blocking 5.2s golden celebration banner when any 3-Piece Voxel Transformation unlocks.
#[compose]
fn transform_banner(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: ${ arena_overlay_banner_top(&game) },
            left: 0,
            width: Dimension::FULL,
            padding: Padding::hv_px(12, 0),
            align: AlignItems::Center,
            justify: JustifyContent::FlexStart,
            visible: ${
                game.transform_banner_tag().is_some() && !game.cine().hides_hud()
                    && game.clock_ms().saturating_sub(game.transform_banner_ms())
                        < TRANSFORM_BANNER_MS
            }
        ) [
            IgnoreHitTest,
        ] {
            Column (
                padding: @width { pad(width, 6, 12) },
                row_gap: 2,
                column_gap: 2,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: theme::COIN,
                },
                Pulse {
                    game: game.clone(),
                    accent: theme::COIN,
                    period_ms: 900,
                },
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${ i18n::XFORM_BADGE }
                )
                Text (
                    style: TITLE,
                    font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                    height: @width { Dimension::px(line_box(pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE))) },
                    text_color: ColorToken::OnSurface,
                    text: ${
                        game.transform_banner_tag()
                            .map(|t| transform_meta(t).0)
                            .unwrap_or(i18n::XFORM_CAT_NAME)
                    }
                )
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        game.transform_banner_tag()
                            .map(|t| transform_meta(t).1)
                            .unwrap_or(i18n::XFORM_CAT_DESC)
                    }
                )
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: theme::COIN,
                    text: ${
                        match game.input_mode() {
                            InputMode::Touch => {
                                Phrase::new("Tap Stats to inspect", "点击 [属性] 查看变身详情")
                            }
                            InputMode::Gamepad => i18n::XFORM_INSPECT_HINT_PAD,
                            InputMode::Keyboard => i18n::XFORM_INSPECT_HINT,
                        }
                    }
                )
            }
        }
    }
}

const CLEAN_ARCH_BANNER_MS: u64 = 4_800;

/// Non-blocking 4.8s emerald-gold celebration banner when a Boss is cleared with
/// Clean Architecture (zero real red HP lost & Tech Debt < 30%).
#[compose]
fn clean_arch_banner(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: ${ arena_overlay_banner_top(&game) },
            left: 0,
            width: Dimension::FULL,
            padding: Padding::hv_px(12, 0),
            align: AlignItems::Center,
            justify: JustifyContent::FlexStart,
            visible: ${
                game.clean_arch_banner_ms() > 0 && !game.cine().hides_hud()
                    && game.clock_ms().saturating_sub(game.clean_arch_banner_ms())
                        < CLEAN_ARCH_BANNER_MS
                    && !(game.transform_banner_tag().is_some()
                        && game.clock_ms().saturating_sub(game.transform_banner_ms())
                            < TRANSFORM_BANNER_MS)
            }
        ) [
            IgnoreHitTest,
        ] {
            Column (
                padding: @width { pad(width, 6, 12) },
                row_gap: 2,
                column_gap: 2,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: ColorToken::Success,
                },
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Success,
                    period_ms: 900,
                },
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::Success,
                    text: ${ i18n::CLEAN_ARCH_BADGE }
                )
                Text (
                    style: TITLE,
                    font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                    height: @width { Dimension::px(line_box(pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE))) },
                    text_color: theme::COIN,
                    text: ${
                        if game.clean_arch_debt_cut() > 0 {
                            i18n::CLEAN_ARCH_REFACTOR_TITLE
                        } else if let Some(item) = game.clean_arch_reward_item() {
                            i18n::phrase(item.def().name)
                        } else if game.hud().tower_active {
                            i18n::CLEAN_ARCH_TOWER_TITLE
                        } else {
                            i18n::CLEAN_ARCH_CLASSIC_TITLE
                        }
                    }
                )
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        if game.clean_arch_debt_cut() > 0 {
                            i18n::CLEAN_ARCH_REFACTOR_DESC
                        } else if game.hud().tower_active {
                            i18n::CLEAN_ARCH_TOWER_DESC
                        } else if game.clean_arch_reward_item().is_none() {
                            i18n::CLEAN_ARCH_RECYCLED_DESC
                        } else {
                            i18n::CLEAN_ARCH_CLASSIC_DESC
                        }
                    }
                )
            }
        }
    }
}

const SHOP_ROB_BANNER_MS: u64 = 4_200;

/// Non-blocking 4.2s crimson alert banner when the player robs the Atrium Shopkeeper.
#[compose]
fn shop_robbed_banner(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: ${ arena_overlay_banner_top(&game) },
            left: 0,
            width: Dimension::FULL,
            padding: Padding::hv_px(12, 0),
            align: AlignItems::Center,
            justify: JustifyContent::FlexStart,
            visible: ${
                game.shop_robbed_banner_ms() > 0 && !game.cine().hides_hud()
                    && game.clock_ms().saturating_sub(game.shop_robbed_banner_ms())
                        < SHOP_ROB_BANNER_MS
            }
        ) [
            IgnoreHitTest,
        ] {
            Column (
                padding: @width { pad(width, 6, 12) },
                row_gap: 2,
                column_gap: 2,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Alert,
                    accent: ColorToken::Error,
                },
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Error,
                    period_ms: 600,
                },
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::Error,
                    text: ${ i18n::SHOP_ROB_BADGE }
                )
                Text (
                    style: TITLE,
                    font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                    height: @width { Dimension::px(line_box(pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE))) },
                    text_color: theme::COIN,
                    text: ${ i18n::SHOP_ROB_TITLE }
                )
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ i18n::SHOP_ROB_DESC }
                )
            }
        }
    }
}

const TAINTED_UNLOCK_BANNER_MS: u64 = 3_800;

/// Non-blocking 3.8s dark-violet flashback banner when the player awakens a
/// hero's Tainted (`里世界`) form inside a 3F/4F Secret Closet!
#[compose]
fn tainted_unlock_banner(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: ${ arena_overlay_banner_top(&game) },
            left: 0,
            width: Dimension::FULL,
            padding: Padding::hv_px(12, 0),
            align: AlignItems::Center,
            justify: JustifyContent::FlexStart,
            visible: ${
                game.tainted_unlock_ms() > 0 && !game.cine().hides_hud()
                    && game.clock_ms().saturating_sub(game.tainted_unlock_ms())
                        < TAINTED_UNLOCK_BANNER_MS
            }
        ) [
            IgnoreHitTest,
        ] {
            Column (
                padding: @width { pad(width, 6, 12) },
                row_gap: 2,
                column_gap: 2,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: ColorToken::Tertiary,
                },
                Pulse {
                    game: game.clone(),
                    accent: ColorToken::Tertiary,
                    period_ms: 700,
                },
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::Tertiary,
                    text: ${ i18n::TAINTED_UNLOCK_BADGE }
                )
                Text (
                    style: TITLE,
                    font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                    height: @width { Dimension::px(line_box(pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE))) },
                    text_color: theme::COIN,
                    text: ${
                        game.tainted_unlock_char()
                            .map(|c| crate::ui::char_select::tainted_phrase(c).0)
                            .unwrap_or(i18n::TAINTED_HUD_PILL)
                    }
                )
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        game.tainted_unlock_char()
                            .map(|c| crate::ui::char_select::tainted_phrase(c).1)
                            .unwrap_or(i18n::TAINTED_UNLOCK_DESC)
                    }
                )
            }
        }
    }
}

/// Live standing elemental surface buff pills beneath the top-left HP/Debt plate.
#[compose]
fn surface_buff_strip(game: model!(Game)) -> Entity {
    let lbl_americano = i18n::BUFF_AMERICANO;
    let lbl_coffee = i18n::BUFF_COFFEE;
    let lbl_cryo = i18n::BUFF_CRYO;
    let lbl_steam = i18n::BUFF_STEAM;
    let col_coin = theme::COIN;
    let col_shield = theme::METER_SHIELD;
    let col_steam = ColorToken::Tertiary;
    ui! {
        Row (
            visible: ${ game.hud().phase == Phase::Arena && game.hud().surface_buffs != 0 },
            gap: theme::GAP_XS,
            align: AlignItems::Center
        ) [
            IgnoreHitTest,
        ] {
            surface_buff_pill (game.clone(), SURFACE_BUFF_AMERICANO, lbl_americano, col_coin)
            surface_buff_pill (game.clone(), SURFACE_BUFF_COFFEE, lbl_coffee, col_coin)
            surface_buff_pill (game.clone(), SURFACE_BUFF_CRYO, lbl_cryo, col_shield)
            surface_buff_pill (game.clone(), SURFACE_BUFF_STEAM, lbl_steam, col_steam)
        }
    }
}

#[compose]
fn surface_buff_pill(game: model!(Game), bit: u8, label: Phrase, accent: ColorToken) -> Entity {
    ui! {
        Row (
            visible: ${ (game.hud().surface_buffs & bit) != 0 },
            height: Dimension::px(22),
            padding: Padding::hv_px(8, 0),
            gap: 5,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            shrink: 0
        ) [
            Surface {
                skin: Skin::Badge,
                accent,
            },
            IgnoreHitTest,
        ] {
            View (
                width: Dimension::px(4),
                height: Dimension::px(4),
                bg_color: accent,
                shrink: 0
            ) [
                IgnoreHitTest,
            ]
            Text (
                style: LABEL,
                font_size: theme::TEXT_CAPTION,
                height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                text_color: accent,
                text: ${ label },
                shrink: 0
            )
        }
    }
}

pub(super) fn recycling_label(receipt: crate::sim::Recycling) -> String {
    let mut result = format!("{} +{}", i18n::MATERIALS.get(), receipt.materials);
    if receipt.fragments > 0 {
        result.push_str(&format!(
            " · {} +{}",
            i18n::BLUEPRINT_FRAGS.get(),
            receipt.fragments
        ));
    }
    result
}

/// Enriched 3D Pedestal badge: Auto-Merge, 3-piece Set completion, or 6-Ring Full warning.
fn context_pedestal_synergy_badge(game: &crate::model::GameHandle) -> (String, ColorToken) {
    let _ = game.revision();
    let ContextPrompt::Pedestal { kind, .. } = game.hud().context_prompt else {
        return (String::new(), ColorToken::OnSurfaceVariant);
    };
    if let Some(receipt) = game.read(|g| g.sim.recycling_preview(kind, true)) {
        return (recycling_label(receipt), theme::COIN);
    }
    let (merge_tier, ring_full) = game.read(|g| {
        let m = g.sim.offer_auto_merge_tier(kind);
        let full = matches!(kind, OfferKind::Weapon(_, _) | OfferKind::Middleware(_, _))
            && m.is_none()
            && g.sim.ring_used() >= crate::sim::MAX_WEAPONS;
        (m, full)
    });
    if ring_full {
        return (
            i18n::PEDESTAL_RING_FULL.get().to_string(),
            ColorToken::Error,
        );
    }
    if let Some(nt) = merge_tier {
        return (
            format!("{} -> T{nt}", i18n::OFFER_AUTO_MERGE.get()),
            theme::COIN,
        );
    }
    let Some((tag, is_new)) = game.read(|g| g.sim.offer_set_progress(kind)) else {
        return (String::new(), ColorToken::OnSurfaceVariant);
    };
    let idx = tag as usize;
    let count = game.hud().tag_counts[idx];
    let done = (game.hud().transformations & tag.bit()) != 0;
    let short = i18n::phrase(tag.def().short).get();
    if done {
        (format!("{short} 3/3"), theme::COIN)
    } else if !is_new {
        (
            format!("{short} {count}/3 {}", i18n::OFFER_SET_DUP.get()),
            ColorToken::OnSurfaceVariant,
        )
    } else if count == 2 {
        (
            format!("{short} 2/3 {}", i18n::OFFER_SET_COMPLETE.get()),
            theme::COIN,
        )
    } else {
        (format!("{short} {count}/3"), theme::TIER[1])
    }
}

const TOAST_LIFE_MS: u64 = 3_800;
const REACTION_TOAST_LIFE_MS: u64 = 2_400;

fn toast_duration_ms(kind: ToastKind) -> u64 {
    match kind {
        ToastKind::SurfaceReaction(_) => REACTION_TOAST_LIFE_MS,
        _ => TOAST_LIFE_MS,
    }
}

pub(super) fn toast_live(entry: ToastEntry, clock_ms: u64) -> bool {
    entry.kind != ToastKind::None
        && entry.at_ms > 0
        && clock_ms.saturating_sub(entry.at_ms) < toast_duration_ms(entry.kind)
}

fn toast_life_ratio(entry: ToastEntry, clock_ms: u64) -> f32 {
    if !toast_live(entry, clock_ms) {
        return 0.0;
    }
    let elapsed = clock_ms.saturating_sub(entry.at_ms);
    let life = toast_duration_ms(entry.kind) as f32;
    (1.0 - (elapsed as f32 / life)).clamp(0.0, 1.0)
}

fn toast_tech_icon(game: &Game, slot: usize) -> Option<usize> {
    let entry = game.toasts.get(slot).copied()?;
    match entry.kind {
        ToastKind::MiddlewareInstalled { id, .. } => {
            Some(crate::materials::middleware_icon_index(id))
        }
        ToastKind::ActiveEquipped { id } | ToastKind::VoidAbsorbed(id) => {
            Some(crate::materials::active_icon_index(id))
        }
        ToastKind::MacroGained { id } => Some(crate::materials::macro_icon_index(id)),
        _ => None,
    }
}

fn toast_has_tech_icon(entry: ToastEntry) -> bool {
    matches!(
        entry.kind,
        ToastKind::MiddlewareInstalled { .. }
            | ToastKind::ActiveEquipped { .. }
            | ToastKind::VoidAbsorbed(_)
            | ToastKind::MacroGained { .. }
    )
}

/// Structured tactical toast readout: `(tag_badge, headline, detail_desc, accent_color)`.
pub(super) fn toast_parts(
    entry: ToastEntry,
    lang: Lang,
    mode: InputMode,
) -> (String, String, String, ColorToken) {
    match entry.kind {
        ToastKind::None => (
            String::new(),
            String::new(),
            String::new(),
            ColorToken::OnSurface,
        ),
        ToastKind::Recycled(receipt) => (
            i18n::RECYCLED.get().to_string(),
            recycling_label(receipt),
            offer_name(receipt.source).get().to_string(),
            theme::COIN,
        ),
        ToastKind::ItemGained { item, tier } => {
            let def = item.def();
            let name = i18n::phrase(def.name).get();
            let t = tier.max(1);
            let badge = match lang {
                Lang::Zh => format!("道具 T{t}"),
                Lang::En => format!("ITEM T{t}"),
            };
            let title = if let Some(tag) = crate::data::item_transform_tag(item) {
                let set_short = i18n::phrase(tag.def().short).get();
                format!("{name} ({set_short})")
            } else {
                name.to_string()
            };
            let desc = i18n::phrase(def.desc).get().to_string();
            (badge, title, desc, theme::tier(tier))
        }
        ToastKind::WeaponGained { weapon, tier } => {
            let def = weapon.def();
            let name = i18n::phrase(def.name).get();
            let t = tier.max(1);
            let badge = match lang {
                Lang::Zh => format!("武器 T{t}"),
                Lang::En => format!("WEP T{t}"),
            };
            let title = name.to_string();
            let desc = i18n::phrase(def.desc).get().to_string();
            (badge, title, desc, theme::tier(tier))
        }
        ToastKind::WeaponMerged { weapon, tier } => {
            let name = i18n::phrase(weapon.def().name).get();
            let t = tier.max(1);
            let (badge, title, desc) = match lang {
                Lang::Zh => (
                    format!("升星 T{t}"),
                    format!("{name} -> T{t}"),
                    String::from("同名武器自动合成升级!"),
                ),
                Lang::En => (
                    format!("MERGE T{t}"),
                    format!("{name} -> T{t}"),
                    String::from("Auto-merged to higher tier!"),
                ),
            };
            (badge, title, desc, theme::COIN)
        }
        ToastKind::MiddlewareInstalled { id, tier, slot } => {
            let def = id.def();
            let name = i18n::phrase(def.name).get();
            let short = i18n::phrase(def.short).get();
            let t = tier.max(1);
            let badge = match lang {
                Lang::Zh => format!("#{} T{t}", slot + 1),
                Lang::En => format!("#{} T{t}", slot + 1),
            };
            (badge, name.to_string(), short.to_string(), theme::TIER[2])
        }
        ToastKind::ActiveEquipped { id } => {
            let def = id.def();
            let name = i18n::phrase(def.name).get();
            let key = prompt_text(mode, PromptKind::Active);
            let cost = def.charge_cost;
            let (badge, desc) = match (lang, mode) {
                (Lang::Zh, InputMode::Touch) => ("主动", format!("充能 {cost} · 点技能图标")),
                (Lang::En, InputMode::Touch) => ("ACTIVE", format!("Charge {cost} · Tap icon")),
                (Lang::Zh, _) => ("主动", format!("充能 {cost} · 按 {key} 释放")),
                (Lang::En, _) => ("ACTIVE", format!("Charge {cost} · Press {key}")),
            };
            (badge.to_string(), name.to_string(), desc, theme::COIN)
        }
        ToastKind::MacroGained { id } => {
            let name = i18n::phrase(id.def().name).get();
            let key = prompt_text(mode, PromptKind::Macro);
            let (badge, desc) = match (lang, mode) {
                (Lang::Zh, InputMode::Touch) => ("热修", String::from("点宏按钮释放")),
                (Lang::En, InputMode::Touch) => ("MACRO", String::from("Tap Macro to cast")),
                (Lang::Zh, _) => ("热修", format!("按 {key} 释放")),
                (Lang::En, _) => ("MACRO", format!("Press {key} to cast")),
            };
            (
                badge.to_string(),
                name.to_string(),
                desc,
                ColorToken::Tertiary,
            )
        }
        ToastKind::RingFull => {
            let badge = match lang {
                Lang::Zh => String::from("警报"),
                Lang::En => String::from("FULL"),
            };
            (
                badge,
                i18n::TOAST_RING_FULL.get().to_string(),
                String::new(),
                ColorToken::Error,
            )
        }
        ToastKind::SurfaceReaction(rk) => {
            let badge = match lang {
                Lang::Zh => String::from("反应"),
                Lang::En => String::from("REACT"),
            };
            let (msg, col) = match rk {
                ElementReactionKind::CoffeeShock => (
                    i18n::REACT_COFFEE_SHOCK.get().to_string(),
                    theme::METER_SHIELD,
                ),
                ElementReactionKind::IcedAmericano => {
                    (i18n::REACT_ICED_AMERICANO.get().to_string(), theme::COIN)
                }
                ElementReactionKind::BurningOil => {
                    (i18n::REACT_BURNING_OIL.get().to_string(), ColorToken::Error)
                }
                ElementReactionKind::SteamMist => (
                    i18n::REACT_STEAM_MIST.get().to_string(),
                    ColorToken::Tertiary,
                ),
                ElementReactionKind::CryoShatter => (
                    i18n::REACT_CRYO_SHATTER.get().to_string(),
                    theme::METER_SHIELD,
                ),
            };
            (badge, msg, String::new(), col)
        }
        ToastKind::CheckpointFailed => (
            String::from("!"),
            i18n::SAVE_FAILED.get().to_string(),
            String::new(),
            ColorToken::Error,
        ),
        ToastKind::VoidAbsorbed(id) => {
            let name = i18n::phrase(id.def().name).get();
            let (badge, title, desc) = match lang {
                Lang::Zh => (
                    String::from("虚空吸收"),
                    name.to_string(),
                    String::from("永久写入投影仪 · 每次触发同步连发!"),
                ),
                Lang::En => (
                    String::from("ABSORB"),
                    name.to_string(),
                    String::from("Chain-fires every Void Projector cast!"),
                ),
            };
            (badge, title, desc, theme::COIN)
        }
        ToastKind::VoidBoosted(stacks) => {
            let (badge, title, desc) = match lang {
                Lang::Zh => (
                    String::from("虚空吞噬"),
                    format!("永久强化 x{stacks}"),
                    format!(
                        "+{}%攻速 / +{}%暴击 / +{}蓝盾",
                        i32::from(stacks) * 6,
                        i32::from(stacks) * 4,
                        i32::from(stacks) * 6
                    ),
                ),
                Lang::En => (
                    String::from("DEVOUR"),
                    format!("Permanent x{stacks}"),
                    format!(
                        "+{}% AS / +{}% Crit / +{} Shield",
                        i32::from(stacks) * 6,
                        i32::from(stacks) * 4,
                        i32::from(stacks) * 6
                    ),
                ),
            };
            (badge, title, desc, ColorToken::Secondary)
        }
        ToastKind::PropSurprise(kind) => {
            let (badge, title, desc, col) = match kind {
                PropSurpriseKind::Jackpot => (
                    match lang {
                        Lang::Zh => "私房钱",
                        Lang::En => "JACKPOT",
                    },
                    i18n::PROP_SURPRISE_JACKPOT.get().to_string(),
                    String::new(),
                    theme::COIN,
                ),
                PropSurpriseKind::GearPedestal => (
                    match lang {
                        Lang::Zh => "隐藏装备",
                        Lang::En => "LOOT",
                    },
                    i18n::PROP_SURPRISE_PEDESTAL.get().to_string(),
                    match lang {
                        Lang::Zh => String::from("免费3D展台已落地!"),
                        Lang::En => String::from("Free 3D pedestal ready!"),
                    },
                    theme::COIN,
                ),
                PropSurpriseKind::Ambush => (
                    match lang {
                        Lang::Zh => "突袭!",
                        Lang::En => "AMBUSH!",
                    },
                    i18n::PROP_SURPRISE_AMBUSH.get().to_string(),
                    String::new(),
                    ColorToken::Error,
                ),
                PropSurpriseKind::AmbushElite => (
                    match lang {
                        Lang::Zh => "精英突袭!",
                        Lang::En => "ELITE!",
                    },
                    i18n::PROP_SURPRISE_AMBUSH_ELITE.get().to_string(),
                    match lang {
                        Lang::Zh => String::from("击败必掉补给箱!"),
                        Lang::En => String::from("Guaranteed crate on kill!"),
                    },
                    ColorToken::Error,
                ),
                _ => (
                    match lang {
                        Lang::Zh => "惊喜",
                        Lang::En => "LOOT",
                    },
                    String::new(),
                    String::new(),
                    theme::COIN,
                ),
            };
            (badge.to_string(), title, desc, col)
        }
        ToastKind::InternBeat { kind, level } => {
            use crate::sim::InternEventKind;
            let (badge, title, desc, col) = match (kind, lang) {
                (InternEventKind::Recruited, Lang::Zh) => (
                    "实习生",
                    format!("实习生入队 Lv.{level}"),
                    String::from("带他过本层Boss拿转正T3/T4奖励!"),
                    ColorToken::Success,
                ),
                (InternEventKind::Recruited, Lang::En) => (
                    "INTERN",
                    format!("Intern Joined Lv.{level}"),
                    String::from("Clear floor Boss together for T3/T4 loot!"),
                    ColorToken::Success,
                ),
                (InternEventKind::Promoted, Lang::Zh) => (
                    "晋升",
                    format!("实习生升至 Lv.{level}"),
                    String::from("射速与血量已提升!"),
                    ColorToken::Success,
                ),
                (InternEventKind::Promoted, Lang::En) => (
                    "PROMOTED",
                    format!("Intern Lv.{level}"),
                    String::from("Fire rate & max HP increased!"),
                    ColorToken::Success,
                ),
                (InternEventKind::Graduated, Lang::Zh) => (
                    "转正!",
                    String::from("实习生顺利转正"),
                    String::from("永久 +5% 攻速 + 免费 T3/T4 底座!"),
                    theme::COIN,
                ),
                (InternEventKind::Graduated, Lang::En) => (
                    "GRADUATED",
                    String::from("Intern Graduated!"),
                    String::from("Permanent +5% AtkSpd + Free T3/T4 Pedestal!"),
                    theme::COIN,
                ),
                (InternEventKind::Resigned, Lang::Zh) => (
                    "提桶",
                    String::from("实习生提桶跑路了"),
                    String::from("已安全撤离，未扣除主角生命"),
                    ColorToken::Error,
                ),
                (InternEventKind::Resigned, Lang::En) => (
                    "RESIGNED",
                    String::from("Intern Rage-Quit!"),
                    String::from("Bailed safely; no hero HP lost"),
                    ColorToken::Error,
                ),
            };
            (badge.to_string(), title, desc, col)
        }
        ToastKind::RoulettePenalty => {
            let _ = lang;
            (
                i18n::ROULETTE_PENALTY_BADGE.get().to_string(),
                i18n::ROULETTE_PENALTY_TITLE.get().to_string(),
                i18n::ROULETTE_PENALTY_DESC.get().to_string(),
                ColorToken::Error,
            )
        }
    }
}

/// Anchor notifications in the free span of the top HUD, or below the HUD
/// on portrait phones. All coordinates are relative to the safe area.
#[derive(Debug, Clone, Copy)]
struct ToastLayout {
    left: i32,
    top: i32,
    width: i32,
    slots: usize,
}

fn toast_layout(game: &crate::model::GameHandle) -> ToastLayout {
    let _ = game.revision();
    let area = crate::ui::safe_area::current();
    let (w, h) = (area.content_width(), area.content_height());
    let compact = is_compact(Fixed::from_int(w));
    let hud = game.hud();
    let tower = hud.tower_active;
    let combo = hud.combo_tier > 0;
    let third_person = game.read(|g| g.fx.rig.third_person);
    let beside = tower && game.input_mode() == InputMode::Touch && area.map_beside_timer();
    let boss = plate_visible(game);
    if third_person && hud.phase == Phase::Arena {
        // In 3D third-person view the upper-center corridor is the Boss and
        // horizon sightline. Dock combat notifications onto the right
        // peripheral rail (below run-state, combo badge, and Tower minimap) so
        // skill/reaction descriptions never obscure the Boss.
        if w >= 1024 {
            let width = 304.min((w - HUD_EDGE * 2).max(1));
            let top = if tower {
                if combo { 258 } else { 224 }
            } else if combo {
                166
            } else {
                116
            };
            let slots = ((h - 92 - top) / 68).clamp(1, 2) as usize;
            return ToastLayout {
                left: (w - HUD_EDGE - width).max(0),
                top,
                width,
                slots,
            };
        } else if !compact {
            let width = (w / 3).clamp(230, 290).min((w - HUD_EDGE * 2).max(1));
            let top = if tower {
                if combo { 244 } else { 212 }
            } else if combo {
                154
            } else {
                108
            };
            let slots = ((h - 86 - top) / 68).clamp(1, 2) as usize;
            return ToastLayout {
                left: (w - HUD_EDGE - width).max(0),
                top,
                width,
                slots,
            };
        } else if w >= 480 && h < 480 {
            let width = (w / 3).clamp(180, 236).min((w - 16).max(1));
            let top = if tower && !beside {
                if combo { 148 } else { 118 }
            } else if combo {
                118
            } else {
                62
            };
            return ToastLayout {
                left: (w - 8 - width).max(0),
                top,
                width,
                slots: 1,
            };
        } else {
            // Narrow portrait phones: single slim top strip so notifications
            // never cascade down over the 3D Boss silhouette.
            let width = (w - 20).clamp(1, 340);
            let top = if tower || boss { 150 } else { 124 };
            return ToastLayout {
                left: (w - width) / 2,
                top,
                width,
                slots: 1,
            };
        }
    }
    let (x0, x1, y) = if hud.phase == Phase::Shop {
        (12, w - 12, 8)
    } else if compact {
        // Compact Concept-B vitals end at x = 137 (`6 + 34 + 3 + 94`). On short
        // touch screens the map occupies another 82 px beside speed/capsule.
        let right = w - if beside { 304 } else { 218 };
        if right - 144 >= 206 {
            (144, right, if boss { 54 } else { 8 })
        } else if h >= 420 {
            (10, w - 10, if tower || boss { 150 } else { 124 })
        } else if beside {
            // The map sits left of the timer. Use the space below the
            // clock rather than starting under the taller map.
            (w - 174, w - 8, 60)
        } else {
            // Below the clock and boss strip, between buffs and minimap.
            (144, w - if tower { 96 } else { 10 }, 60)
        }
    } else if w >= 1024 {
        // Concept-B top-left vitals + aligned briefs end at `HUD_EDGE (14) + 233 = 247px`.
        (256, w - 400, if boss { 90 } else { 14 })
    } else {
        (16, w - 16, if tower { 192 } else { 158 })
    };
    let width = (x1 - x0).clamp(1, if compact { 370 } else { 480 });
    // Keep the area around the player free even with three simultaneous drops.
    let slots = if hud.phase == Phase::Shop {
        1
    } else {
        ((h / 2 - 30 - y) / 68).clamp(1, 3) as usize
    };
    ToastLayout {
        left: x0 + (x1 - x0 - width) / 2,
        top: y,
        width,
        slots,
    }
}

/// A floor title must never peek out on either side of a notification.
/// The permanent wave/floor readout stays visible above the fight.
fn banner_has_room(game: &crate::model::GameHandle) -> bool {
    let now = game.clock_ms();
    let entries = game.toasts();
    if !toast_live(entries[0], now) {
        return true;
    }
    let layout = toast_layout(game);
    let rows = entries
        .iter()
        .take(layout.slots)
        .take_while(|&&e| toast_live(e, now))
        .count();
    let banner = banner_layout(game);
    let center_x = banner.left + banner.width / 2;
    let half_title = (banner.width / 4).min(220);
    let horizontally_clear =
        layout.left >= center_x + half_title || layout.left + layout.width <= center_x - half_title;
    horizontally_clear
        || banner.top + banner.text_height() + 8 <= layout.top
        || banner.top >= layout.top + rows as i32 * 68
}

/// The newest acquisitions go first. Rotate overflow through the last
/// visible row while it is still live instead of piling it over the hero.
fn show_toast(game: &crate::model::GameHandle, slot: usize) -> bool {
    let entries = game.toasts();
    let now = game.clock_ms();
    if !toast_live(entries[slot], now) {
        return false;
    }
    if game.hud().phase == Phase::Shop {
        return slot == 0;
    }
    let last = toast_layout(game).slots - 1;
    if slot < last {
        return true;
    }
    let n = entries[last..]
        .iter()
        .take_while(|&&entry| toast_live(entry, now))
        .count();
    let turn = now.saturating_sub(entries[0].at_ms) / 1150;
    n != 0 && slot == last + (turn % n as u64) as usize
}

#[compose]
fn loot_toast_feed(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${
                game.screen() == Screen::Arena && !game.aftermath().holding() && !game.paused()
                    && !game.full_map_open() && !game.cine().hides_hud()
                    && (game.hud().phase == Phase::Arena
                        || (game.hud().phase == Phase::Shop && game.route_picker().is_none()
                            && !crate::ui::shop::compact()))
            },
            position: Position::Absolute,
            top: ${ crate::ui::safe_area::current().top + toast_layout(&game).top },
            left: ${ crate::ui::safe_area::current().left + toast_layout(&game).left },
            width: ${ Dimension::px(toast_layout(&game).width) },
            gap: 4,
            align: AlignItems::Stretch
        ) [
            IgnoreHitTest,
        ] {
            walk ${ 0..3usize } with slot by slot {
                toast_pill (game.clone(), slot)
            }
        }
    }
}

/// Machined pixel-arcade tactical telemetry toast: chamfered brushed-steel plate,
/// obsidian keyline, drop shadow, dynamic rarity LED top rail + left 4px status pillar,
/// optional pixel-art icon, recessed category badge, two-tone title/desc, Glint sweep,
/// and live draining countdown bar.
#[compose]
fn toast_pill(game: model!(Game), slot: usize) -> Entity {
    ui! {
        Surface (
            visible: ${ show_toast(&game, slot) },
            skin: Skin::Toast,
            accent: ${ toast_parts(game.toasts()[slot], game.lang(), game.input_mode()).3 },
            direction: FlexDirection::Column,
            width: Dimension::FULL,
            padding: Padding {
                top: Dimension::px(5),
                right: Dimension::px(8),
                bottom: Dimension::px(4),
                left: Dimension::px(11),
            },
            row_gap: 2,
            column_gap: 3,
            align: AlignItems::Stretch,
            shrink: 0
        ) [
            SurfaceTrim {
                accent_edge: Some(true),
                accent_band: Some(true),
                left_pillar: Some(true),
                accent_color: None,
            },
            Glint {
                game: game.clone(),
                period_ms: 2100,
            },
            IgnoreHitTest,
        ] {
            Row (width: Dimension::FULL, gap: 5, align: AlignItems::Center, shrink: 0) [
                IgnoreHitTest,
            ] {
                View (
                    visible: ${ toast_has_tech_icon(game.toasts()[slot]) },
                    width: Dimension::px(18),
                    height: Dimension::px(18),
                    shrink: 0
                ) [
                    TechIcon {
                        game: game.clone(),
                        slot,
                        resolve: toast_tech_icon,
                    },
                    IgnoreHitTest,
                ]
                // Concept-B 1px cut-corner category chip (`道具 T4` / `武器 T2` / `反应` / `升星`).
                Surface (
                    skin: Skin::Badge,
                    accent: ${ toast_parts(game.toasts()[slot], game.lang(), game.input_mode()).3 },
                    height: Dimension::px(18),
                    padding: Padding::hv_px(6, 0),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center,
                    shrink: 0
                ) [
                    IgnoreHitTest,
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${ toast_parts(game.toasts()[slot], game.lang(), game.input_mode()).3 },
                        text: ${ toast_parts(game.toasts()[slot], game.lang(), game.input_mode()).0 },
                        capacity: 32,
                        shrink: 0
                    )
                }
                Text (
                    style: crate::ui::widgets::NOTE,
                    grow: 1,
                    min_width: 0,
                    text_color: ${ toast_parts(game.toasts()[slot], game.lang(), game.input_mode()).3 },
                    text: ${ toast_parts(game.toasts()[slot], game.lang(), game.input_mode()).1 },
                    capacity: 160
                )
            }
            Text (
                visible: ${ !toast_parts(game.toasts()[slot], game.lang(), game.input_mode()).2.is_empty() },
                width: Dimension::FULL,
                style: crate::ui::widgets::NOTE,
                text_color: ColorToken::OnSurface,
                text: ${ toast_parts(game.toasts()[slot], game.lang(), game.input_mode()).2 },
                capacity: 256
            )
            // Live draining 2px lifetime progress bar at the base of the telemetry plate.
            PixelBar (
                style: METER_BAR,
                height: Dimension::px(2),
                track_color: theme::TRACK,
                fill_color: ${ toast_parts(game.toasts()[slot], game.lang(), game.input_mode()).3 },
                value: ${ toast_life_ratio(game.toasts()[slot], game.clock_ms()) }
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::core::time::mock;
    use mirui::ui::ComputedRect;

    #[test]
    fn pickup_prompts_match_the_input_in_use() {
        let active = ToastEntry {
            kind: ToastKind::ActiveEquipped {
                id: crate::data::ActiveArtifactId::RollbackShield,
            },
            at_ms: 0,
        };
        let hotfix = ToastEntry {
            kind: ToastKind::MacroGained {
                id: crate::data::HotfixMacroId::HotfixShield,
            },
            at_ms: 0,
        };
        for lang in [Lang::En, Lang::Zh] {
            let tap = if lang == Lang::Zh { "点" } else { "Tap" };
            for (entry, key, pad) in [(active, "Space", "LB"), (hotfix, "R", "RB")] {
                let touch = toast_parts(entry, lang, InputMode::Touch).2;
                assert!(touch.contains(tap) && !touch.contains(pad) && !touch.contains(key));
                let keyboard = toast_parts(entry, lang, InputMode::Keyboard).2;
                assert!(keyboard.contains(key) && !keyboard.contains(pad));
                assert!(toast_parts(entry, lang, InputMode::Gamepad).2.contains(pad));
            }
        }
    }

    #[test]
    fn notifications_share_the_safe_width_with_the_clock_and_vitals() {
        let _clock = mock::install();
        for (w, h) in [(400, 240), (390, 758), (710, 369), (1280, 720)] {
            mock::set_ms(100);
            let mut app = App::headless(w, h);
            let game = crate::install(&mut app);
            game.update(|g| {
                g.set_mode(crate::sim::RunMode::Classic);
                g.start_run();
                g.skip_cine();
                g.set_lang(Lang::En);
                g.set_input_mode(InputMode::Touch);
                g.sim.player.invuln = Fixed::from_int(10);
            });
            mock::advance_ms(20);
            app.tick();
            game.update(|g| {
                g.push_toast(ToastKind::RingFull);
                g.push_toast(ToastKind::ItemGained {
                    item: crate::data::ItemId::Disclaimer,
                    tier: 4,
                });
            });
            for _ in 0..6 {
                mock::advance_ms(16);
                app.tick();
            }
            let layout = toast_layout(&game);
            let find = |label: &str| {
                app.world
                    .query::<Text>()
                    .iter()
                    .find_map(|(e, t)| {
                        let rect = app.world.get::<ComputedRect>(e)?.0;
                        (rect.w > Fixed::ZERO
                            && rect.h > Fixed::ZERO
                            && t.resolve(None).contains(label))
                        .then_some(rect)
                    })
                    .unwrap_or_else(|| panic!("{w}x{h} missing {label}"))
            };
            let title = find("Disclaimer");
            let effect = find("Collector reward");
            let hp = app
                .world
                .query::<VitalsPlate>()
                .iter()
                .find_map(|(e, _)| {
                    let rect = app.world.get::<ComputedRect>(e)?.0;
                    (rect.w > Fixed::ZERO && rect.h > Fixed::ZERO).then_some(rect)
                })
                .unwrap_or_else(|| panic!("{w}x{h} missing VitalsPlate"));
            let speed = find("1x");
            assert!(
                title.y + title.h <= effect.y,
                "{w}x{h}: {title:?} / {effect:?}"
            );
            for row in [title, effect] {
                assert!(row.x >= Fixed::from_int(layout.left));
                assert!(row.x + row.w <= Fixed::from_int(layout.left + layout.width));
                assert!(row.y + row.h < Fixed::from(h) / 2, "{w}x{h}: {row:?}");
                for hud in [hp, speed] {
                    assert!(
                        row.x >= hud.x + hud.w || row.x + row.w <= hud.x || row.y >= hud.y + hud.h,
                        "{w}x{h}: {row:?} vs {hud:?}"
                    );
                }
            }
            if layout.slots == 1 {
                assert!(show_toast(&game, 0) && !show_toast(&game, 1));
                for _ in 0..40 {
                    mock::advance_ms(32);
                    app.tick();
                }
                assert!(!show_toast(&game, 0) && show_toast(&game, 1));
            }
        }
    }

    #[test]
    fn third_person_notifications_dock_to_right_rail_clear_of_boss_sightline() {
        let _clock = mock::install();
        for (w, h, tower) in [
            (1280, 720, false),
            (1280, 720, true),
            (900, 600, false),
            (640, 360, false),
        ] {
            mock::set_ms(1_000);
            let mut app = App::headless(w, h);
            let game = crate::install(&mut app);
            game.update(|g| {
                g.set_mode(if tower {
                    crate::sim::RunMode::Tower
                } else {
                    crate::sim::RunMode::Classic
                });
                g.start_run();
                g.skip_cine();
                g.set_lang(Lang::Zh);
                g.sim.player.invuln = Fixed::from_int(10);
                g.sim.enemies.clear();
                let uid = g.sim.spawn_enemy(
                    EnemyId::Brood,
                    g.sim.player.x,
                    g.sim.player.y + Fixed::from_int(180),
                    false,
                );
                let _ = g.sim.drain_events();
                g.sim.boss_uid = Some(uid);
                g.fx.combo_count = 82;
                g.fx.combo_ms = 4_000;
                g.fx.rig.restore(true, Fixed::PI * Fixed::HALF);
            });
            mock::advance_ms(400);
            app.tick();
            game.update(|g| {
                g.skip_cine();
                g.fx.combo_count = 82;
                g.fx.combo_ms = 4_000;
                g.push_toast(ToastKind::SurfaceReaction(
                    ElementReactionKind::IcedAmericano,
                ));
                g.push_toast(ToastKind::SurfaceReaction(ElementReactionKind::BurningOil));
                g.push_toast(ToastKind::SurfaceReaction(ElementReactionKind::SteamMist));
                // Duplicate reaction within 18s must be throttled and never clone rows.
                g.push_toast(ToastKind::SurfaceReaction(ElementReactionKind::SteamMist));
            });
            for _ in 0..4 {
                game.update(|g| {
                    g.skip_cine();
                    g.fx.combo_count = 82;
                    g.fx.combo_ms = 4_000;
                });
                mock::advance_ms(16);
                app.tick();
            }
            let layout = toast_layout(&game);
            assert!(
                layout.left >= i32::from(w) * 60 / 100,
                "{w}x{h} tower={tower}: 3D toasts must dock on right rail clear of Boss center: {layout:?}"
            );
            assert!(
                layout.slots <= if w < 780 { 1 } else { 2 },
                "{w}x{h} tower={tower}: 3D toasts must cap rows cleanly: {layout:?}"
            );
            let toasts = game.toasts();
            assert_eq!(
                toasts
                    .iter()
                    .filter(|t| t.kind == ToastKind::SurfaceReaction(ElementReactionKind::SteamMist))
                    .count(),
                1,
                "duplicate reaction toast must never clone rows"
            );
            // Reaction toast expires quickly after 2.4s.
            assert!(toast_live(toasts[0], toasts[0].at_ms + 2_000));
            assert!(!toast_live(toasts[0], toasts[0].at_ms + 2_500));
            // Verify rendered toast text sits cleanly inside right rail & clear of Boss plate.
            let find = |needle: &str| {
                app.world.query::<Text>().iter().find_map(|(e, t)| {
                    let rect = app.world.get::<ComputedRect>(e)?.0;
                    (rect.w > Fixed::ZERO
                        && rect.h > Fixed::ZERO
                        && t.resolve(None).contains(needle))
                    .then_some(rect)
                })
            };
            let toast_rect = find("蒸汽云").unwrap_or_else(|| {
                let texts: Vec<_> = app
                    .world
                    .query::<Text>()
                    .iter()
                    .filter_map(|(e, t)| {
                        let rect = app.world.get::<ComputedRect>(e)?.0;
                        (rect.w > Fixed::ZERO && rect.h > Fixed::ZERO)
                            .then(|| (t.resolve(None).to_string(), rect))
                    })
                    .collect();
                panic!(
                    "{w}x{h} tower={tower}: missing 3D reaction toast; cine={:?} phase={:?} toasts={:?} texts={texts:?}",
                    game.cine(),
                    game.hud().phase,
                    game.toasts()
                );
            });
            assert!(
                toast_rect.x >= Fixed::from_int(layout.left),
                "{w}x{h} tower={tower}: toast {toast_rect:?} left of rail {}",
                layout.left
            );
            if let Some(boss_rect) = find("虫母") {
                assert!(
                    toast_rect.x >= boss_rect.x + boss_rect.w
                        || toast_rect.y >= boss_rect.y + boss_rect.h,
                    "{w}x{h} tower={tower}: toast {toast_rect:?} overlaps Boss header {boss_rect:?}"
                );
            }
            if let Some(combo_rect) = find("82x") {
                assert!(
                    toast_rect.y >= combo_rect.y + combo_rect.h,
                    "{w}x{h} tower={tower}: toast {toast_rect:?} overlaps combo {combo_rect:?}"
                );
            }
        }
    }

    #[test]
    fn stagger_prompt_fits_between_the_two_touch_hud_plates() {
        let _clock = mock::install();
        for w in [400, 548, 640] {
            mock::set_ms(0);
            let mut app = App::headless(w, 280);
            let game = crate::install(&mut app);
            game.update(|g| {
                g.set_mode(crate::sim::RunMode::Classic);
                g.start_run();
                g.skip_cine();
                g.set_input_mode(InputMode::Touch);
                g.sim.enemies.clear();
                let uid = g.sim.spawn_enemy(
                    EnemyId::Golem,
                    g.sim.player.x,
                    g.sim.player.y + Fixed::from_int(100),
                    false,
                );
                g.sim.boss_uid = Some(uid);
                drop(g.sim.drain_events());
                g.sim.add_boss_posture(0, Fixed::from_int(100));
            });
            for _ in 0..4 {
                mock::advance_ms(16);
                app.tick();
            }
            let find = |label: &str| {
                app.world.query::<Text>().iter().find_map(|(e, t)| {
                    let rect = app.world.get::<ComputedRect>(e)?.0;
                    (rect.w > Fixed::ZERO && t.resolve(None).contains(label)).then_some(rect)
                })
            };
            let prompt = find("1.6").expect("visible damage multiplier");
            let speed = find("1x").expect("speed control");
            assert!(prompt.x >= Fixed::from_int(130) && prompt.x + prompt.w < speed.x);
            assert!(prompt.y + prompt.h < Fixed::from_int(46));
        }
    }

    #[test]
    fn boss_hp_segments_use_true_asymmetric_phase_proportions() {
        use crate::sim::BossRole;
        let spans = |role, kind, branch| {
            [
                segment_span_for(role, Some(kind), 0, branch),
                segment_span_for(role, Some(kind), 1, branch),
                segment_span_for(role, Some(kind), 2, branch),
            ]
        };
        assert_eq!(
            spans(BossRole::Standard, EnemyId::PieChartOverlord, false),
            [28, 46, 26]
        );
        assert_eq!(
            spans(BossRole::Standard, EnemyId::Butcher, false),
            [28, 50, 22]
        );
        assert_eq!(
            spans(BossRole::Standard, EnemyId::TheDeadline, false),
            [30, 42, 28]
        );
        assert_eq!(
            spans(BossRole::Standard, EnemyId::KunIdol, false),
            [25, 45, 30]
        );
        assert_eq!(
            spans(BossRole::Standard, EnemyId::MergeHell, false),
            [20, 60, 20]
        );
        assert_eq!(
            segment_span_for(BossRole::Standard, Some(EnemyId::MergeHell), 0, true),
            50
        );
        assert_eq!(
            segment_span_for(BossRole::Standard, Some(EnemyId::MergeHell), 1, true),
            50
        );

        // Verify actual laid-out PixelBar widths in both desktop `boss_plate`
        // and compact mobile `boss_strip` for `PieChartOverlord` (`28 : 46 : 26`).
        let _clock = mock::install();
        for (w, h, mode) in [
            (1280, 720, InputMode::Keyboard),
            (548, 280, InputMode::Touch),
        ] {
            mock::set_ms(0);
            let mut app = App::headless(w, h);
            let game = crate::install(&mut app);
            game.update(|g| {
                g.set_mode(crate::sim::RunMode::Classic);
                g.start_run();
                g.skip_cine();
                g.set_input_mode(mode);
                g.sim.enemies.clear();
                let uid = g.sim.spawn_enemy(
                    EnemyId::PieChartOverlord,
                    g.sim.player.x + Fixed::from_int(140),
                    g.sim.player.y,
                    false,
                );
                g.sim.boss_uid = Some(uid);
                drop(g.sim.drain_events());
            });
            for _ in 0..4 {
                mock::advance_ms(16);
                app.tick();
            }
            let boss_h = Fixed::from_int(theme::METER_H);
            let mut bars: Vec<Rect> = app
                .world
                .query::<PixelBar>()
                .iter()
                .filter_map(|(e, _)| {
                    if mirui::ui::branch::is_hidden_in_tree(&app.world, e) {
                        return None;
                    }
                    let r = app.world.get::<ComputedRect>(e)?.0;
                    // Boss HP segments share the exact METER_H height and sit in the top header.
                    (r.w > Fixed::ZERO
                        && (r.h - boss_h).abs() <= Fixed::from_int(1)
                        && r.y < Fixed::from_int(80)
                        && r.x >= Fixed::from_int(130))
                    .then_some(r)
                })
                .collect();
            bars.sort_by_key(|r| r.x.to_bits());
            assert_eq!(
                bars.len(),
                3,
                "{w}x{h}: expected 3 boss HP segments, got {bars:?}"
            );
            let (w0, w1, w2) = (bars[0].w, bars[1].w, bars[2].w);
            assert!(
                w1 > w0 && w1 > w2,
                "{w}x{h}: middle 46% segment must be wider than 28% and 26% ({w0}, {w1}, {w2})"
            );
            assert!(
                w0 >= w2,
                "{w}x{h}: leftmost 28% segment should be >= rightmost 26% ({w0}, {w2})"
            );
        }
    }

    #[test]
    fn batch1_boss_vfx_and_hud_render_cleanly_in_2d_and_3d() {
        use crate::sim::{
            AstFlags, BossLaser, BossNode, BossNodeKind, Hazard, HazardKind, ProjStyle,
        };

        let _clock = mock::install();
        for (w, h, third_person, mode) in [
            (1280, 720, false, InputMode::Keyboard),
            (1280, 720, true, InputMode::Keyboard),
            (548, 280, false, InputMode::Touch),
        ] {
            mock::set_ms(0);
            let mut app = App::headless(w, h);
            let game = crate::install(&mut app);
            game.update(|g| {
                g.set_mode(crate::sim::RunMode::Classic);
                g.start_run();
                g.skip_cine();
                g.set_input_mode(mode);
                g.set_lang(Lang::Zh);
                g.fx.rig.third_person = third_person;
                g.sim.player.invuln = Fixed::from_int(10);
                g.sim.enemies.clear();

                let px = g.sim.player.x;
                let py = g.sim.player.y;
                // Spawn PieChartOverlord (active dynamic pie chart + Gold buff + PieSlice + rebound).
                let pie_uid = g.sim.spawn_enemy(
                    EnemyId::PieChartOverlord,
                    px + Fixed::from_int(120),
                    py,
                    false,
                );
                g.sim.boss_uid = Some(pie_uid);
                g.sim.boss_arena.pie.active = true;
                g.sim.boss_arena.pie.radius = Fixed::from_int(340);
                g.sim.boss_arena.pie.safe_span_deg = Fixed::from_int(70);
                g.sim.boss_arena.pie.gold_span_deg = Fixed::from_int(125);
                g.sim.boss_arena.pie.active_wedge = 1;
                g.sim.boss_arena.pie.charge_total = Fixed::from_ratio(11, 10);
                g.sim.boss_arena.pie.charge_timer = Fixed::from_ratio(4, 10);
                g.sim.boss_arena.pie.gold_buff_active = true;
                g.sim.boss_arena.pie.slice_rebound_flash = Fixed::from_ratio(3, 10);
                g.sim.boss_arena.pie.slice_rebound_origin =
                    (px + Fixed::from_int(190), py - Fixed::from_int(40));

                // Spawn KunIdol with twin spotlights + dunk rebound flash + staggered Butcher.
                let kun_uid = g.sim.spawn_enemy(
                    EnemyId::KunIdol,
                    px - Fixed::from_int(150),
                    py - Fixed::from_int(40),
                    false,
                );
                let _ = kun_uid;
                g.sim.boss_arena.spotlight.active = true;
                g.sim.boss_arena.spotlight.x = px - Fixed::from_int(80);
                g.sim.boss_arena.spotlight.y = py;
                g.sim.boss_arena.spotlight.twin_active = true;
                g.sim.boss_arena.spotlight.twin_x = px + Fixed::from_int(80);
                g.sim.boss_arena.spotlight.twin_y = py + Fixed::from_int(40);
                g.sim.boss_arena.kun_rebound_flash = Fixed::from_ratio(3, 10);
                g.sim.boss_arena.kun_rebound_origin =
                    (px - Fixed::from_int(40), py - Fixed::from_int(90));

                let butcher_uid =
                    g.sim
                        .spawn_enemy(EnemyId::Butcher, px, py + Fixed::from_int(130), false);
                if let Some(b) = g.sim.enemies.iter_mut().find(|e| e.uid == butcher_uid) {
                    b.stagger_timer = Fixed::from_int(2);
                }

                // ApprovalZone dome around hero + BossLaser hitting its rim + SupportPillar + PieSlice!
                g.sim.boss_arena.nodes[0] = BossNode {
                    active: true,
                    kind: BossNodeKind::ApprovalZone,
                    x: px,
                    y: py,
                    radius: Fixed::from_int(76),
                    hp: Fixed::from_int(1),
                    max_hp: Fixed::from_int(1),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
                g.sim.boss_arena.nodes[1] = BossNode {
                    active: true,
                    kind: BossNodeKind::PieSlice,
                    x: px + Fixed::from_int(180),
                    y: py + Fixed::from_int(50),
                    radius: Fixed::from_int(22),
                    hp: Fixed::from_int(40),
                    max_hp: Fixed::from_int(80),
                    timer: Fixed::from_int(2),
                    aux: Fixed::ZERO,
                };
                g.sim.boss_arena.nodes[2] = BossNode {
                    active: true,
                    kind: BossNodeKind::SupportPillar,
                    x: px - Fixed::from_int(120),
                    y: py + Fixed::from_int(80),
                    radius: Fixed::from_int(30),
                    hp: Fixed::from_int(999),
                    max_hp: Fixed::from_int(999),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
                g.sim.boss_arena.approval_block_flash = Fixed::from_ratio(3, 10);
                g.sim.boss_arena.laser = BossLaser {
                    active: true,
                    origin_x: px + Fixed::from_int(160),
                    origin_y: py,
                    angle: Fixed::PI,
                    angular_vel: Fixed::ZERO,
                    charge_timer: Fixed::ZERO,
                    active_timer: Fixed::from_int(2),
                    length: Fixed::from_int(420),
                    width: Fixed::from_int(20),
                    tick_cd: Fixed::ZERO,
                    oscillate: false,
                    half_time: Fixed::ZERO,
                };
                // Toxic purple Spore hazard + spinning Cleaver + Gilded player shot!
                g.sim.hazards.push(Hazard {
                    x: px + Fixed::from_int(60),
                    y: py - Fixed::from_int(90),
                    radius: Fixed::from_int(46),
                    delay: Fixed::from_ratio(4, 10),
                    total: Fixed::ONE,
                    damage: Fixed::from_int(10),
                    kind: HazardKind::Spore,
                    sky: None,
                    palm: false,
                    prop_ambush: false,
                });
                g.sim.projectiles.push(crate::sim::Projectile {
                    x: px + Fixed::from_int(50),
                    y: py + Fixed::from_int(50),
                    vx: Fixed::from_int(-180),
                    vy: Fixed::from_int(40),
                    radius: Fixed::from_int(13),
                    damage: Fixed::from_int(12),
                    crit: false,
                    pierce_left: 0,
                    life: Fixed::from_int(2),
                    from_player: false,
                    weapon: None,
                    style: ProjStyle::Cleaver,
                    explosion: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    chill: Fixed::ZERO,
                    chain: 0,
                    last_hit: 0,
                    hit_count: 0,
                    len: Fixed::ZERO,
                    path: [(Fixed::ZERO, Fixed::ZERO); 8],
                    path_n: 0,
                    accel: Fixed::ZERO,
                    sway: Fixed::ZERO,
                    delay: Fixed::ZERO,
                    ast: AstFlags::EMPTY,
                    slot: 0,
                    recurse_depth: 0,
                    bounce_left: 0,
                    orbit_timer: Fixed::ZERO,
                    orbit_angle: Fixed::ZERO,
                });
                g.sim.projectiles.push(crate::sim::Projectile {
                    x: px + Fixed::from_int(36),
                    y: py - Fixed::from_int(16),
                    vx: Fixed::from_int(260),
                    vy: Fixed::ZERO,
                    radius: Fixed::from_int(8),
                    damage: Fixed::from_int(18),
                    crit: true,
                    pierce_left: 0,
                    life: Fixed::ONE,
                    from_player: true,
                    weapon: None,
                    style: ProjStyle::Bolt,
                    explosion: Fixed::ZERO,
                    burn: Fixed::ZERO,
                    chill: Fixed::ZERO,
                    chain: 0,
                    last_hit: 0,
                    hit_count: 0,
                    len: Fixed::ZERO,
                    path: [(Fixed::ZERO, Fixed::ZERO); 8],
                    path_n: 0,
                    accel: Fixed::ZERO,
                    sway: Fixed::ZERO,
                    delay: Fixed::ZERO,
                    ast: AstFlags::GILDED_SHOT,
                    slot: 0,
                    recurse_depth: 0,
                    bounce_left: 0,
                    orbit_timer: Fixed::ZERO,
                    orbit_angle: Fixed::ZERO,
                });
                drop(g.sim.drain_events());
            });
            for step in 0..6 {
                // Exercise both Magenta charge and Gold Greed-Trap fracture cracks!
                if step == 3 {
                    game.update(|g| {
                        g.sim.boss_arena.pie.active_wedge = 2;
                        g.sim.boss_arena.pie.charge_timer = Fixed::from_ratio(3, 10);
                        g.sim.boss_arena.pie.detonate_flash = Fixed::from_ratio(1, 4);
                        g.sim.boss_arena.pie.detonate_wedge = 1;
                    });
                }
                mock::advance_ms(32);
                app.tick();
            }
            // Verify Boss header & speed control render cleanly without colliding.
            let find = |label: &str| {
                app.world.query::<Text>().iter().find_map(|(e, t)| {
                    if mirui::ui::branch::is_hidden_in_tree(&app.world, e) {
                        return None;
                    }
                    let rect = app.world.get::<ComputedRect>(e)?.0;
                    (rect.w > Fixed::ZERO && t.resolve(None).contains(label)).then_some(rect)
                })
            };
            let boss_name = find("画饼总监").expect("visible PieChartOverlord nameplate");
            let speed = find("1x").expect("visible speed button");
            assert!(
                boss_name.intersect(&speed).is_none(),
                "{w}x{h} 3d={third_person}: boss name {boss_name:?} overlaps speed {speed:?}"
            );
        }
    }

    #[test]
    fn batch2_boss_vfx_render_cleanly_in_2d_and_3d() {
        use crate::sim::{
            AiState, BossNode, BossNodeKind, FROG_INHALE_DURATION, Hazard, HazardKind,
        };

        let _clock = mock::install();
        for (w, h, third_person, mode) in [
            (1280, 720, false, InputMode::Keyboard),
            (1280, 720, true, InputMode::Keyboard),
            (548, 280, false, InputMode::Touch),
        ] {
            mock::set_ms(0);
            let mut app = App::headless(w, h);
            let game = crate::install(&mut app);
            game.update(|g| {
                g.set_mode(crate::sim::RunMode::Classic);
                g.start_run();
                g.skip_cine();
                g.set_input_mode(mode);
                g.set_lang(Lang::Zh);
                g.fx.rig.third_person = third_person;
                g.sim.player.invuln = Fixed::from_int(10);
                g.sim.enemies.clear();

                let px = g.sim.player.x;
                let py = g.sim.player.y;

                // 1. MilkFrogKing mid-inhale + live FrogTotems (gold armor pips + resonance arcs).
                let frog_uid = g.sim.spawn_enemy(
                    EnemyId::MilkFrogKing,
                    px + Fixed::from_int(140),
                    py - Fixed::from_int(20),
                    false,
                );
                g.sim.boss_uid = Some(frog_uid);
                g.sim.boss_arena.frog_inhale_total = FROG_INHALE_DURATION;
                g.sim.boss_arena.frog_inhale_timer = Fixed::from_ratio(1, 2);

                // 2. ScopeCreep + StickyNotes (hero standing inside patch!) + GoldStickyNote + peel flash.
                let _scope_uid = g.sim.spawn_enemy(
                    EnemyId::ScopeCreep,
                    px - Fixed::from_int(150),
                    py - Fixed::from_int(40),
                    false,
                );
                g.sim.boss_arena.scope_peel_flash = Fixed::from_ratio(7, 20);

                // 3. Brood + BugEggs + cascading burrow mounds + umbilical backlash flash.
                let brood_uid = g.sim.spawn_enemy(
                    EnemyId::Brood,
                    px - Fixed::from_int(90),
                    py + Fixed::from_int(120),
                    false,
                );
                if let Some(b) = g.sim.enemies.iter_mut().find(|e| e.uid == brood_uid) {
                    b.phase = 1;
                }
                g.sim.boss_arena.brood_backlash_flash = Fixed::from_ratio(7, 20);
                g.sim.boss_arena.brood_backlash_origin =
                    (px - Fixed::from_int(20), py + Fixed::from_int(80));

                // 4. TheBurnout + overheated hero (heat_pct = 82 outside CoolZone) + CoolZone + quench + cryo nova!
                let _burnout_uid = g.sim.spawn_enemy(
                    EnemyId::TheBurnout,
                    px + Fixed::from_int(110),
                    py + Fixed::from_int(110),
                    false,
                );
                g.sim.boss_arena.heat_pct = Fixed::from_int(82);
                g.sim.boss_arena.player_in_cool_zone = false;
                g.sim.boss_arena.cool_quench_flash = Fixed::from_ratio(3, 10);
                g.sim.boss_arena.cryo_shatter_flash = Fixed::from_ratio(9, 20);
                g.sim.boss_arena.cryo_shatter_origin =
                    (px + Fixed::from_int(60), py + Fixed::from_int(90));

                // Populate active BossNodes for all 4 Batch 2 bosses (and Mechanic-Shell armor stacks).
                g.sim.boss_arena.nodes[0] = BossNode {
                    active: true,
                    kind: BossNodeKind::FrogTotem,
                    x: px + Fixed::from_int(200),
                    y: py - Fixed::from_int(80),
                    radius: Fixed::from_int(20),
                    hp: Fixed::from_int(80),
                    max_hp: Fixed::from_int(120),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
                g.sim.boss_arena.nodes[1] = BossNode {
                    active: true,
                    kind: BossNodeKind::FrogTotem,
                    x: px + Fixed::from_int(200),
                    y: py + Fixed::from_int(50),
                    radius: Fixed::from_int(20),
                    hp: Fixed::from_int(120),
                    max_hp: Fixed::from_int(120),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
                // StickyNote placed right beside player so `player_in_sticky_patch()` is true!
                g.sim.boss_arena.nodes[2] = BossNode {
                    active: true,
                    kind: BossNodeKind::StickyNote,
                    x: px - Fixed::from_int(24),
                    y: py,
                    radius: Fixed::from_int(20),
                    hp: Fixed::from_int(60),
                    max_hp: Fixed::from_int(80),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
                g.sim.boss_arena.nodes[3] = BossNode {
                    active: true,
                    kind: BossNodeKind::GoldStickyNote,
                    x: px - Fixed::from_int(110),
                    y: py - Fixed::from_int(70),
                    radius: Fixed::from_int(22),
                    hp: Fixed::from_int(90),
                    max_hp: Fixed::from_int(90),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
                g.sim.boss_arena.nodes[4] = BossNode {
                    active: true,
                    kind: BossNodeKind::BugEgg,
                    x: px - Fixed::from_int(30),
                    y: py + Fixed::from_int(90),
                    radius: Fixed::from_int(18),
                    hp: Fixed::from_int(50),
                    max_hp: Fixed::from_int(70),
                    timer: Fixed::from_int(4),
                    aux: Fixed::ZERO,
                };
                // CoolZone far enough from hero that `player_overheating()` stays active on frame 1!
                g.sim.boss_arena.nodes[5] = BossNode {
                    active: true,
                    kind: BossNodeKind::CoolZone,
                    x: px + Fixed::from_int(130),
                    y: py + Fixed::from_int(40),
                    radius: Fixed::from_int(62),
                    hp: Fixed::ONE,
                    max_hp: Fixed::ONE,
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
                g.sim.boss_arena.nodes[6] = BossNode {
                    active: true,
                    kind: BossNodeKind::CryoCooler,
                    x: px + Fixed::from_int(160),
                    y: py - Fixed::from_int(95),
                    radius: Fixed::from_int(26),
                    hp: Fixed::from_int(70),
                    max_hp: Fixed::from_int(100),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };

                // Cascading subterranean Brood burrow mounds (`HazardKind::Spore` at staggered delays).
                for (step, delay_ms) in [(0, 45), (1, 70), (2, 95)] {
                    g.sim.hazards.push(Hazard {
                        x: px - Fixed::from_int(80 - step * 36),
                        y: py + Fixed::from_int(60 - step * 18),
                        radius: Fixed::from_int(44),
                        delay: Fixed::from_ratio(delay_ms, 100),
                        total: Fixed::ONE,
                        damage: Fixed::from_int(10),
                        kind: HazardKind::Spore,
                        sky: None,
                        palm: false,
                        prop_ambush: false,
                    });
                }

                // Verify live Batch 2 visual-state predicates before stepping!
                assert!(g.sim.frog_inhale_active());
                assert!(g.sim.player_in_sticky_patch());
                assert!(g.sim.player_overheating());
                assert!(g.sim.burnout_overheated());
                assert!(g.sim.boss_mechanic_shell_stacks(0) >= 2); // MilkFrogKing totems
                assert!(g.sim.boss_mechanic_shell_stacks(1) >= 1); // ScopeCreep sticky note
                assert!(g.sim.boss_mechanic_shell_stacks(2) >= 1); // Brood bug egg

                drop(g.sim.drain_events());
            });

            for step in 0..8 {
                // Also exercise MilkFrogKing airborne leap shadow shrink, crater shockwave, and Laugh echo!
                if step == 3 {
                    game.update(|g| {
                        g.sim.boss_arena.frog_inhale_timer = Fixed::ZERO;
                        if let Some(frog) = g
                            .sim
                            .enemies
                            .iter_mut()
                            .find(|e| e.alive && e.kind == EnemyId::MilkFrogKing)
                        {
                            frog.state = AiState::Dash;
                            frog.state_time = Fixed::from_ratio(3, 10);
                            frog.dash_x = Fixed::from_int(-1);
                            frog.dash_y = Fixed::ZERO;
                        }
                    });
                } else if step == 5 {
                    game.update(|g| {
                        if let Some(frog) = g
                            .sim
                            .enemies
                            .iter_mut()
                            .find(|e| e.alive && e.kind == EnemyId::MilkFrogKing)
                        {
                            frog.state = AiState::Recover;
                            frog.state_time = Fixed::from_ratio(1, 10);
                        }
                    });
                } else if step == 6 {
                    game.update(|g| {
                        if let Some(frog) = g
                            .sim
                            .enemies
                            .iter_mut()
                            .find(|e| e.alive && e.kind == EnemyId::MilkFrogKing)
                        {
                            frog.state = AiState::Laugh;
                            frog.state_time = Fixed::from_ratio(1, 5);
                        }
                    });
                }
                mock::advance_ms(32);
                app.tick();
            }

            let find = |label: &str| {
                app.world.query::<Text>().iter().find_map(|(e, t)| {
                    if mirui::ui::branch::is_hidden_in_tree(&app.world, e) {
                        return None;
                    }
                    let rect = app.world.get::<ComputedRect>(e)?.0;
                    (rect.w > Fixed::ZERO && t.resolve(None).contains(label)).then_some(rect)
                })
            };
            let boss_name = find("终极奶蛙王").expect("visible MilkFrogKing nameplate");
            let speed = find("1x").expect("visible speed button");
            assert!(
                boss_name.intersect(&speed).is_none(),
                "{w}x{h} 3d={third_person}: boss name {boss_name:?} overlaps speed {speed:?}"
            );
        }
    }

    #[test]
    fn batch3_boss_vfx_render_cleanly_in_2d_and_3d() {
        use crate::sim::{
            BossCheckerboard, BossLaser, BossNode, BossNodeKind, BossRole, Hazard, HazardKind,
            LIGHTS_ON_FLASH, PAY_RAISE_BLAST_FLASH, PILLAR_SHATTER_WARN, PLANTED_SWORD_DURATION,
            PLANTED_SWORD_WARN, PlantedSword, ProjStyle, RACK_REPAIRED_FLASH,
        };

        let _clock = mock::install();
        for (w, h, third_person, mode) in [
            (1280, 720, false, InputMode::Keyboard),
            (1280, 720, true, InputMode::Keyboard),
            (548, 280, false, InputMode::Touch),
        ] {
            mock::set_ms(0);
            let mut app = App::headless(w, h);
            let game = crate::install(&mut app);
            game.update(|g| {
                g.set_mode(crate::sim::RunMode::Classic);
                g.start_run();
                g.skip_cine();
                g.set_input_mode(mode);
                g.set_lang(Lang::Zh);
                g.fx.rig.third_person = third_person;
                g.sim.player.invuln = Fixed::from_int(10);
                g.sim.enemies.clear();
                g.sim.hazards.clear();
                g.sim.projectiles.clear();

                let px = g.sim.player.x;
                let py = g.sim.player.y;

                // 1. Golem: molten 360° laser hitting a cracking StonePillar + magma fissure slams!
                let golem_uid = g.sim.spawn_enemy(
                    EnemyId::Golem,
                    px - Fixed::from_int(170),
                    py - Fixed::from_int(30),
                    false,
                );
                g.sim.boss_uid = Some(golem_uid);
                g.sim.boss_arena.laser_uid = Some(golem_uid);
                g.sim.boss_arena.laser = BossLaser {
                    active: true,
                    origin_x: px - Fixed::from_int(170),
                    origin_y: py - Fixed::from_int(30),
                    angle: Fixed::ZERO,
                    angular_vel: Fixed::from_ratio(1, 2),
                    charge_timer: Fixed::ZERO,
                    active_timer: Fixed::from_int(3),
                    length: Fixed::from_int(420),
                    width: Fixed::from_int(16),
                    tick_cd: Fixed::from_ratio(1, 4),
                    oscillate: false,
                    half_time: Fixed::ZERO,
                };
                g.sim.boss_arena.pillar_shatter_warn =
                    PILLAR_SHATTER_WARN * Fixed::from_ratio(6, 10);
                // Place StonePillar directly in front of Golem's molten laser so pillar ember sparks & shadow cone render!
                g.sim.boss_arena.nodes[0] = BossNode {
                    active: true,
                    kind: BossNodeKind::StonePillar,
                    x: px - Fixed::from_int(80),
                    y: py - Fixed::from_int(30),
                    radius: Fixed::from_int(34),
                    hp: Fixed::from_int(999),
                    max_hp: Fixed::from_int(999),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
                for (step, delay_ms) in [(0, 45), (1, 70)] {
                    g.sim.hazards.push(Hazard {
                        x: px - Fixed::from_int(110 - step * 60),
                        y: py + Fixed::from_int(55),
                        radius: Fixed::from_int(44),
                        delay: Fixed::from_ratio(delay_ms, 100),
                        total: Fixed::ONE,
                        damage: Fixed::from_int(12),
                        kind: HazardKind::Slam,
                        sky: None,
                        palm: false,
                        prop_ambush: false,
                    });
                }

                // 2. MergeHell: P1 holographic mirror phantom + P2 downed-twin revival channel beam & 0..360° ring!
                let head_uid = g.sim.spawn_enemy(
                    EnemyId::MergeHell,
                    px + Fixed::from_int(130),
                    py - Fixed::from_int(75),
                    false,
                );
                let inc_uid = g.sim.spawn_enemy(
                    EnemyId::MergeHell,
                    px + Fixed::from_int(145),
                    py + Fixed::from_int(80),
                    false,
                );
                if let Some(h) = g.sim.enemies.iter_mut().find(|e| e.uid == head_uid) {
                    h.phase = 1;
                    h.boss_role = BossRole::Standard;
                }
                if let Some(inc) = g.sim.enemies.iter_mut().find(|e| e.uid == inc_uid) {
                    inc.phase = 1;
                    inc.boss_role = BossRole::MergeIncoming;
                    // Freeze incoming twin at its P2 sync-kill floor so `merge_revival_link()` is active!
                    inc.hp = Fixed::ONE;
                }
                g.sim.boss_arena.merge_split_done = true;
                g.sim.boss_arena.merge_rebase_timer = Fixed::from_ratio(18, 10); // 64% revival progress
                g.sim.boss_arena.merge_mirror_flash = Fixed::from_ratio(9, 20);
                g.sim.boss_arena.merge_mirror_pos =
                    (px - Fixed::from_int(130), py + Fixed::from_int(75));

                // 3. ProdOutage: blackout red stalker eyes + repairing ServerRack (LED + welding sparks) + power surge!
                let _outage_uid = g.sim.spawn_enemy(
                    EnemyId::ProdOutage,
                    px + Fixed::from_int(175),
                    py - Fixed::from_int(10),
                    false,
                );
                g.sim.boss_arena.blackout = true;
                g.sim.boss_arena.rack_repaired_flash = RACK_REPAIRED_FLASH;
                g.sim.boss_arena.rack_repaired_origin =
                    (px + Fixed::from_int(42), py - Fixed::from_int(48));
                // Burning ServerRack within 84u of player so welding sparks & Amber LED progression render!
                g.sim.boss_arena.nodes[1] = BossNode {
                    active: true,
                    kind: BossNodeKind::ServerRack,
                    x: px + Fixed::from_int(48),
                    y: py + Fixed::from_int(16),
                    radius: Fixed::from_int(26),
                    hp: Fixed::ONE,
                    max_hp: Fixed::ONE,
                    timer: Fixed::from_ratio(4, 5), // amber step (53%)
                    aux: Fixed::ZERO,
                };
                // Repaired emerald ServerRack!
                g.sim.boss_arena.nodes[2] = BossNode {
                    active: true,
                    kind: BossNodeKind::ServerRack,
                    x: px + Fixed::from_int(42),
                    y: py - Fixed::from_int(48),
                    radius: Fixed::from_int(26),
                    hp: Fixed::ONE,
                    max_hp: Fixed::ONE,
                    timer: Fixed::from_ratio(3, 2),
                    aux: Fixed::ONE,
                };

                // 4. Tyrant: 4x3 KPI checkerboard + normal & warning PlantedSwords + flying ProjStyle::Sword + PayRaisePack blast!
                let _tyrant_uid = g.sim.spawn_enemy(
                    EnemyId::Tyrant,
                    px - Fixed::from_int(40),
                    py - Fixed::from_int(130),
                    false,
                );
                g.sim.boss_arena.board = BossCheckerboard {
                    active: true,
                    parity: 0,
                    warn_timer: Fixed::from_ratio(7, 10),
                    fire_flash: Fixed::from_ratio(1, 4),
                };
                g.sim.boss_arena.planted_swords[0] = PlantedSword {
                    active: true,
                    x: px - Fixed::from_int(90),
                    y: py - Fixed::from_int(55),
                    timer: PLANTED_SWORD_DURATION,
                    total: PLANTED_SWORD_DURATION,
                };
                g.sim.boss_arena.planted_swords[1] = PlantedSword {
                    active: true,
                    x: px + Fixed::from_int(78),
                    y: py - Fixed::from_int(65),
                    timer: Fixed::from_ratio(3, 10), // <= PLANTED_SWORD_WARN -> vibrating + recall sightline!
                    total: PLANTED_SWORD_DURATION,
                };
                g.sim.spawn_enemy_shot(
                    px - Fixed::from_int(20),
                    py + Fixed::from_int(30),
                    Fixed::from_ratio(-3, 4),
                    Fixed::from_int(460),
                    Fixed::from_int(16),
                    ProjStyle::Sword,
                );
                g.sim.boss_arena.pay_raise_blast_flash = PAY_RAISE_BLAST_FLASH;
                g.sim.boss_arena.pay_raise_blast_origin =
                    (px + Fixed::from_int(18), py + Fixed::from_int(40));

                // Verify all Batch 3 visual state predicates are live before stepping!
                assert!(g.sim.boss_arena.pillar_shatter_warn > Fixed::ZERO);
                assert!(g.sim.boss_arena.merge_mirror_flash > Fixed::ZERO);
                assert!(g.sim.merge_revival_link().is_some());
                assert!(g.sim.boss_arena.blackout);
                assert!(g.sim.boss_arena.rack_repaired_flash > Fixed::ZERO);
                assert!(
                    g.sim
                        .boss_arena
                        .planted_swords
                        .iter()
                        .any(|s| s.active && s.timer > PLANTED_SWORD_WARN)
                );
                assert!(
                    g.sim
                        .boss_arena
                        .planted_swords
                        .iter()
                        .any(|s| s.active && s.timer <= PLANTED_SWORD_WARN)
                );
                assert!(
                    g.sim
                        .projectiles
                        .iter()
                        .any(|p| !p.from_player && p.style == ProjStyle::Sword)
                );
                assert!(g.sim.boss_arena.pay_raise_blast_flash > Fixed::ZERO);

                drop(g.sim.drain_events());
            });

            for step in 0..8 {
                if step == 4 {
                    // Transition ProdOutage from blackout into fluorescent lights-on flashbang!
                    game.update(|g| {
                        g.sim.boss_arena.blackout = false;
                        g.sim.boss_arena.lights_on_flash = LIGHTS_ON_FLASH;
                        // Also exercise Golem laser charging telegraph variant on one frame.
                        g.sim.boss_arena.laser.charge_timer = Fixed::from_ratio(1, 2);
                    });
                }
                mock::advance_ms(32);
                app.tick();
            }

            let find = |label: &str| {
                app.world.query::<Text>().iter().find_map(|(e, t)| {
                    if mirui::ui::branch::is_hidden_in_tree(&app.world, e) {
                        return None;
                    }
                    let rect = app.world.get::<ComputedRect>(e)?.0;
                    (rect.w > Fixed::ZERO && t.resolve(None).contains(label)).then_some(rect)
                })
            };
            let boss_name = find("魔像").expect("visible Golem nameplate");
            let speed = find("1x").expect("visible speed button");
            assert!(
                boss_name.intersect(&speed).is_none(),
                "{w}x{h} 3d={third_person}: boss name {boss_name:?} overlaps speed {speed:?}"
            );
        }
    }

    #[test]
    fn batch4_special_boss_vfx_render_cleanly_in_2d_and_3d() {
        use crate::sim::{
            BossNode, BossNodeKind, CHAIN_BREAK_FLASH, GLITCH_MORPH_FLASH, MARKET_FLIP_FLASH,
            ProjStyle, SHARD_BREAK_FLASH, SQL_GRID_FIRE_FLASH, SQL_GRID_HALF_WIDTH, SQL_GRID_WARN,
            SqlGridLock, VOID_RIFT_LIFE, VOID_RIFT_RADIUS, VOID_RIFT_WARN, VoidRift,
        };

        let _clock = mock::install();
        for (w, h, third_person, mode) in [
            (1280, 720, false, InputMode::Keyboard),
            (1280, 720, true, InputMode::Keyboard),
            (548, 280, false, InputMode::Touch),
        ] {
            mock::set_ms(0);
            let mut app = App::headless(w, h);
            let game = crate::install(&mut app);
            game.update(|g| {
                g.set_mode(crate::sim::RunMode::Classic);
                g.start_run();
                g.skip_cine();
                g.set_input_mode(mode);
                g.set_lang(Lang::Zh);
                g.fx.rig.third_person = third_person;
                g.sim.player.invuln = Fixed::from_int(10);
                g.sim.enemies.clear();
                g.sim.hazards.clear();
                g.sim.projectiles.clear();
                g.sim.boss_arena.clear_arena();

                let px = g.sim.player.x;
                let py = g.sim.player.y;
                let (rx0, ry0, rw, rh) = g.sim.boss_arena_rect();

                // 1. DebtCollector: live slot-lock chain to BillDrone + chain_break_flash + InterestChain shots!
                let _collector_uid = g.sim.spawn_debt_collector();
                g.sim.boss_arena.locked_ring_slot = Some(0);
                g.sim.boss_arena.locked_slot_timer = Fixed::from_int(3);
                g.sim.boss_arena.chain_break_flash = CHAIN_BREAK_FLASH;
                g.sim.boss_arena.chain_break_origin =
                    (px + Fixed::from_int(76), py - Fixed::from_int(52));
                g.sim.boss_arena.nodes[0] = BossNode {
                    active: true,
                    kind: BossNodeKind::BillDrone,
                    x: px + Fixed::from_int(96),
                    y: py - Fixed::from_int(44),
                    radius: Fixed::from_int(20),
                    hp: Fixed::from_int(40),
                    max_hp: Fixed::from_int(50),
                    timer: Fixed::ZERO,
                    aux: Fixed::ZERO,
                };
                for ang in [Fixed::ZERO, Fixed::from_ratio(1, 2)] {
                    g.sim.spawn_enemy_shot(
                        px + Fixed::from_int(110),
                        py + Fixed::from_int(18),
                        ang,
                        Fixed::from_int(280),
                        Fixed::from_int(14),
                        ProjStyle::InterestChain,
                    );
                }

                // 2. NasdaqBehemoth: Bull Green rising candlesticks + FOMO vacuum + market_flip_flash!
                let _nasdaq_uid = g
                    .sim
                    .spawn_nasdaq_behemoth(px - Fixed::from_int(165), py - Fixed::from_int(65));
                g.sim.boss_arena.nasdaq_bull = true;
                g.sim.boss_arena.market_flip_flash = MARKET_FLIP_FLASH;

                // 3. Undefined404: RGB glitch morph flash + warning & active VoidRifts + ApprovalZone dome!
                let _u404_uid = g
                    .sim
                    .spawn_undefined_404(px + Fixed::from_int(155), py + Fixed::from_int(62));
                g.sim.boss_arena.glitch_morph_flash = GLITCH_MORPH_FLASH;
                g.sim.boss_arena.void_rifts[0] = VoidRift {
                    active: true,
                    x: px - Fixed::from_int(86),
                    y: py + Fixed::from_int(74),
                    radius: VOID_RIFT_RADIUS,
                    warn_timer: VOID_RIFT_WARN * Fixed::HALF,
                    life: VOID_RIFT_LIFE,
                };
                g.sim.boss_arena.void_rifts[1] = VoidRift {
                    active: true,
                    x: px + Fixed::from_int(84),
                    y: py + Fixed::from_int(84),
                    radius: VOID_RIFT_RADIUS,
                    warn_timer: Fixed::ZERO,
                    life: VOID_RIFT_LIFE * Fixed::HALF,
                };
                g.sim.boss_arena.nodes[1] = BossNode {
                    active: true,
                    kind: BossNodeKind::ApprovalZone,
                    x: px - Fixed::from_int(36),
                    y: py - Fixed::from_int(12),
                    radius: Fixed::from_int(72),
                    hp: Fixed::ONE,
                    max_hp: Fixed::ONE,
                    timer: Fixed::from_int(5),
                    aux: Fixed::ZERO,
                };

                // 4. LegacyMonolith: horizontal warning SqlGridLock + 3 linked DbShard polygon + shard_break_flash!
                let monolith_uid = g
                    .sim
                    .spawn_legacy_monolith(px - Fixed::from_int(24), py - Fixed::from_int(145));
                g.sim.boss_uid = Some(monolith_uid);
                g.sim.boss_arena.sql_grid = SqlGridLock {
                    active: true,
                    horizontal: true,
                    lanes: [
                        ry0 + rh * Fixed::from_ratio(28, 100),
                        ry0 + rh * Fixed::from_ratio(68, 100),
                        Fixed::ZERO,
                    ],
                    lane_count: 2,
                    half_width: SQL_GRID_HALF_WIDTH,
                    warn_timer: SQL_GRID_WARN * Fixed::HALF,
                    warn_total: SQL_GRID_WARN,
                    fire_flash: Fixed::ZERO,
                };
                for (slot, (dx, dy)) in [
                    (2usize, (-96, -86)),
                    (3usize, (52, -86)),
                    (4usize, (-24, -210)),
                ] {
                    g.sim.boss_arena.nodes[slot] = BossNode {
                        active: true,
                        kind: BossNodeKind::DbShard,
                        x: px + Fixed::from_int(dx),
                        y: py + Fixed::from_int(dy),
                        radius: Fixed::from_int(22),
                        hp: Fixed::from_int(80),
                        max_hp: Fixed::from_int(90),
                        timer: Fixed::ZERO,
                        aux: Fixed::ZERO,
                    };
                }
                g.sim.boss_arena.shard_break_flash = SHARD_BREAK_FLASH;
                g.sim.boss_arena.shard_break_origin =
                    (px + Fixed::from_int(52), py - Fixed::from_int(86));

                // Verify all Batch 4 visual predicates are live before rendering!
                assert!(g.sim.boss_arena.locked_ring_slot.is_some());
                assert!(g.sim.boss_arena.chain_break_flash > Fixed::ZERO);
                assert!(
                    g.sim
                        .projectiles
                        .iter()
                        .any(|p| p.style == ProjStyle::InterestChain)
                );
                assert!(g.sim.boss_arena.nasdaq_bull);
                assert!(g.sim.boss_arena.market_flip_flash > Fixed::ZERO);
                assert!(g.sim.boss_arena.glitch_morph_flash > Fixed::ZERO);
                assert!(
                    g.sim
                        .boss_arena
                        .void_rifts
                        .iter()
                        .any(|r| r.active && r.warn_timer > Fixed::ZERO)
                );
                assert!(
                    g.sim
                        .boss_arena
                        .void_rifts
                        .iter()
                        .any(|r| r.active && r.warn_timer <= Fixed::ZERO && r.life > Fixed::ZERO)
                );
                assert!(g.sim.boss_arena.sql_grid.active && g.sim.boss_arena.sql_grid.horizontal);
                assert!(g.sim.sql_grid_progress() > Fixed::ZERO);
                assert!(g.sim.boss_arena.shard_break_flash > Fixed::ZERO);
                assert!(rx0 + rw > rx0 && ry0 + rh > ry0);

                drop(g.sim.drain_events());
            });

            for step in 0..10 {
                if step == 3 {
                    // Flip NasdaqBehemoth into Bear Red crash + switch LegacyMonolith to FIRING horizontal beams!
                    game.update(|g| {
                        g.sim.boss_arena.nasdaq_bull = false;
                        g.sim.boss_arena.market_flip_flash = MARKET_FLIP_FLASH;
                        g.sim.boss_arena.sql_grid.warn_timer = Fixed::ZERO;
                        g.sim.boss_arena.sql_grid.fire_flash = SQL_GRID_FIRE_FLASH;
                    });
                } else if step == 6 {
                    // Switch LegacyMonolith to VERTICAL warning SqlGridLock (3 lanes)!
                    game.update(|g| {
                        let (rx0, _, rw, _) = g.sim.boss_arena_rect();
                        g.sim.boss_arena.sql_grid = SqlGridLock {
                            active: true,
                            horizontal: false,
                            lanes: [
                                rx0 + rw * Fixed::from_ratio(20, 100),
                                rx0 + rw * Fixed::from_ratio(50, 100),
                                rx0 + rw * Fixed::from_ratio(80, 100),
                            ],
                            lane_count: 3,
                            half_width: SQL_GRID_HALF_WIDTH,
                            warn_timer: SQL_GRID_WARN * Fixed::from_ratio(2, 10), // urgent warning!
                            warn_total: SQL_GRID_WARN,
                            fire_flash: Fixed::ZERO,
                        };
                    });
                } else if step == 8 {
                    // Fire VERTICAL SqlGridLock beams!
                    game.update(|g| {
                        g.sim.boss_arena.sql_grid.warn_timer = Fixed::ZERO;
                        g.sim.boss_arena.sql_grid.fire_flash = SQL_GRID_FIRE_FLASH;
                    });
                }
                mock::advance_ms(32);
                app.tick();
            }

            let find = |label: &str| {
                app.world.query::<Text>().iter().find_map(|(e, t)| {
                    if mirui::ui::branch::is_hidden_in_tree(&app.world, e) {
                        return None;
                    }
                    let rect = app.world.get::<ComputedRect>(e)?.0;
                    (rect.w > Fixed::ZERO && t.resolve(None).contains(label)).then_some(rect)
                })
            };
            let boss_name = find("祖传单体巨石").expect("visible LegacyMonolith nameplate");
            let speed = find("1x").expect("visible speed button");
            assert!(
                boss_name.intersect(&speed).is_none(),
                "{w}x{h} 3d={third_person}: boss name {boss_name:?} overlaps speed {speed:?}"
            );
        }
    }

    // Zero-tutorial-text HUD verification + new v1.3.1 Boss VFX (AlarmNode shake/tether/recoil,
    // FrogTotem recoil, ProdOutage directional flashlight cone, KunIdol golden shoulder check).
    #[test]
    fn v131_boss_hud_zero_tutorial_text_and_vfx_render_cleanly() {
        use crate::data::EnemyId;
        use crate::sim::{AiState, BossNode, BossNodeKind};

        let _clock = mock::install();
        for third_person in [false, true] {
            mock::set_ms(0);
            let mut app = App::headless(1280, 720);
            let game = crate::install(&mut app);
            game.update(|g| {
                g.set_mode(crate::sim::RunMode::Classic);
                g.start_run();
                g.skip_cine();
                g.set_lang(Lang::Zh);
                g.fx.rig.third_person = third_person;
                g.sim.player.invuln = Fixed::from_int(10);
                g.sim.enemies.clear();
                g.sim.hazards.clear();
                g.sim.projectiles.clear();
                g.sim.boss_arena.clear_arena();
                g.sim.boss_arena.blackout = true;
                g.sim.boss_arena.heat_pct = Fixed::from_int(82);
                g.sim.boss_arena.locked_ring_slot = Some(0);
                g.sim.boss_arena.locked_slot_timer = Fixed::from_int(6);
                let px = g.sim.player.x;
                let py = g.sim.player.y;
                let uid = g.sim.spawn_debt_collector();
                g.sim.boss_uid = Some(uid);
                let push_boss = |sim: &mut crate::sim::Sim, kind: EnemyId, x: Fixed, y: Fixed| {
                    let def = kind.def();
                    let next = sim.next_uid;
                    sim.next_uid += 1;
                    sim.enemies.push(crate::sim::Enemy {
                        uid: next,
                        kind,
                        x,
                        y,
                        vx: Fixed::ZERO,
                        vy: Fixed::ZERO,
                        kb_vx: Fixed::ZERO,
                        kb_vy: Fixed::ZERO,
                        facing: Fixed::ZERO,
                        hp: def.hp,
                        max_hp: def.hp,
                        radius: def.radius,
                        elite: false,
                        state: AiState::Chase,
                        state_time: Fixed::ZERO,
                        attack_cd: Fixed::from_int(5),
                        burn: Fixed::ZERO,
                        burn_dps: Fixed::ZERO,
                        chill: Fixed::ZERO,
                        hit_flash: Fixed::ZERO,
                        anim: Fixed::ZERO,
                        phase: 1,
                        dash_x: Fixed::ONE,
                        dash_y: Fixed::ZERO,
                        alive: true,
                        boss_role: crate::sim::BossRole::Standard,
                        posture: Fixed::ZERO,
                        stagger_timer: Fixed::ZERO,
                        stagger_count: 0,
                        dps_window: Fixed::ZERO,
                        phase_invuln: Fixed::ZERO,
                        charge_combo: 0,
                        charge_total: 0,
                        prop_ambush: false,
                        burn_slot: crate::sim::NO_RING_SLOT,
                    });
                };
                push_boss(
                    &mut g.sim,
                    EnemyId::TheDeadline,
                    px + Fixed::from_int(120),
                    py - Fixed::from_int(60),
                );
                push_boss(
                    &mut g.sim,
                    EnemyId::KunIdol,
                    px - Fixed::from_int(120),
                    py + Fixed::from_int(40),
                );
                push_boss(
                    &mut g.sim,
                    EnemyId::MilkFrogKing,
                    px + Fixed::from_int(140),
                    py + Fixed::from_int(60),
                );
                if let Some(kun) = g
                    .sim
                    .enemies
                    .iter_mut()
                    .find(|e| e.kind == EnemyId::KunIdol)
                {
                    kun.state = AiState::Dash;
                    kun.dash_x = Fixed::ONE;
                    kun.dash_y = Fixed::ZERO;
                }
                g.sim.boss_arena.nodes[0] = BossNode {
                    active: true,
                    kind: BossNodeKind::AlarmNode,
                    x: px + Fixed::from_int(60),
                    y: py - Fixed::from_int(50),
                    radius: Fixed::from_int(22),
                    hp: Fixed::from_int(40),
                    max_hp: Fixed::from_int(40),
                    timer: Fixed::from_ratio(7, 10),
                    aux: Fixed::ZERO,
                };
                g.sim.alarm_rebound_flash = Fixed::from_ratio(3, 10);
                g.sim.alarm_rebound_origin = (px + Fixed::from_int(60), py - Fixed::from_int(50));
                g.sim.frog_rebound_flash = Fixed::from_ratio(3, 10);
                g.sim.frog_rebound_origin = (px + Fixed::from_int(80), py + Fixed::from_int(40));
                g.sim.active.decoy.active = true;
                g.sim.active.decoy.x = px - Fixed::from_int(80);
                g.sim.active.decoy.y = py;
                g.sim.active.decoy.timer = Fixed::from_int(3);
            });
            for _ in 0..4 {
                mock::advance_ms(32);
                app.tick();
            }
            // Confirm ZERO forbidden tutorial instructions appear anywhere in visible HUD text.
            for (e, t) in app.world.query::<Text>().iter() {
                if mirui::ui::branch::is_hidden_in_tree(&app.world, e) {
                    continue;
                }
                let s = t.resolve(None);
                for forbidden in ["打蓝色", "打红色", "五秒同步", "击破无人机", "过热", "HEAT"]
                {
                    assert!(
                        !s.contains(forbidden),
                        "forbidden tutorial text {forbidden:?} found in visible HUD text {s:?}"
                    );
                }
            }
        }
    }
}
