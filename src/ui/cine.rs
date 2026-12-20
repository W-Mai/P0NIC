//! Cinematic overlay (运镜 A + 五幕剧情调度条): letterbox bars, upper-third
//! WARNING stripe with incoming boss name, Boss Intro title plate with Act
//! badge + typewriter tagline + tap-to-skip, PhaseBeat spell-card flash,
//! BossDeath "Incident Cleared" banner, and Act I non-blocking dispatch strip.

use mirui::core::i18n::{Locale, Phrase};
use mirui::core::model::ModelHandle;
use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::widgets::{ParagraphStyle, TextAlign};

use crate::data::{EnemyId, TransformTag};
use crate::i18n::{self, Lang};
use crate::input::InputMode;
use crate::model::{
    AuditReward, Cine, Game, Screen, TRANSFORM_BACK_LOCK_MS, TRANSFORM_HEAD_LOCK_MS,
    TRANSFORM_ORBIT_LOCK_MS,
};
use crate::sim::{BossRole, Phase};
use crate::theme;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{CAPTION, LABEL, line_box, pick};

/// Bar height as a share of the viewport, in percent.
const BAR_PCT: i32 = 10;

fn progress(ms: u32, len: u32) -> Fixed {
    if len == 0 {
        Fixed::ZERO
    } else {
        Fixed::from_ratio(ms.min(len) as i32, len as i32)
    }
}

fn ease(p: Fixed) -> Fixed {
    let a = Fixed::from_ratio(15, 100);
    let b = Fixed::from_ratio(78, 100);
    if p < a {
        p / a
    } else if p <= b {
        Fixed::ONE
    } else {
        ((Fixed::ONE - p) / (Fixed::ONE - b)).clamp(Fixed::ZERO, Fixed::ONE)
    }
}

fn fade_alpha(ms: u32, len: u32) -> u8 {
    (ease(progress(ms, len)) * Fixed::from_int(255))
        .to_int()
        .clamp(0, 255) as u8
}

fn bars(cine: Cine, ms: u32, len: u32) -> Fixed {
    match cine {
        Cine::BossIntro { .. } | Cine::Transform { .. } => ease(progress(ms, len)),
        Cine::BossDeath { .. } => ease(progress(ms, len)) * Fixed::from_ratio(6, 10),
        _ => Fixed::ZERO,
    }
}

fn transform_name_desc(tag: TransformTag) -> (Phrase, Phrase) {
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

fn transform_stage_phrase(ms: u32) -> Phrase {
    if ms < TRANSFORM_HEAD_LOCK_MS {
        i18n::CINE_XFORM_STAGE_0
    } else if ms < TRANSFORM_BACK_LOCK_MS {
        i18n::CINE_XFORM_STAGE_1
    } else if ms < TRANSFORM_ORBIT_LOCK_MS {
        i18n::CINE_XFORM_STAGE_2
    } else {
        i18n::CINE_XFORM_STAGE_3
    }
}

fn transform_plate_alpha(ms: u32, len: u32) -> u8 {
    let start = TRANSFORM_ORBIT_LOCK_MS.saturating_sub(140);
    if ms < start || len == 0 {
        return 0;
    }
    let fade_in = Fixed::from_ratio((ms - start).min(220) as i32, 220);
    let fade_out = ease(progress(ms, len));
    (fade_in.min(fade_out) * Fixed::from_int(255))
        .to_int()
        .clamp(0, 255) as u8
}

fn transform_typed_desc(cine: Cine, ms: u32, lang: Lang) -> String {
    let Cine::Transform { tag } = cine else {
        return String::new();
    };
    let text = transform_name_desc(tag).1.pick(locale_of(lang));
    let start = TRANSFORM_ORBIT_LOCK_MS.saturating_sub(100);
    if ms <= start {
        return String::new();
    }
    let frac = Fixed::from_ratio((ms - start).min(420) as i32, 420);
    let n = (Fixed::from_int(text.chars().count() as i32) * frac)
        .ceil()
        .to_int()
        .max(0) as usize;
    text.chars().take(n).collect()
}

fn boss_of(cine: Cine) -> Option<EnemyId> {
    match cine {
        Cine::BossIntro { boss, .. }
        | Cine::PhaseBeat { boss, .. }
        | Cine::BossDeath { boss }
        | Cine::BossWarn { boss } => Some(boss),
        Cine::StoryBeat { .. } | Cine::Transform { .. } | Cine::None => None,
    }
}

fn role_of(game: &crate::model::GameHandle) -> BossRole {
    game.cine_role().unwrap_or_else(|| game.hud().boss_role)
}

fn locale_of(lang: Lang) -> Locale {
    if lang == Lang::Zh {
        Locale::ZhCn
    } else {
        Locale::EnUs
    }
}

fn tagline(boss: EnemyId, role: BossRole) -> Phrase {
    match role {
        BossRole::DebtCollector => return i18n::CINE_TAG_COLLECTOR,
        BossRole::NasdaqBehemoth => return i18n::CINE_TAG_NASDAQ,
        BossRole::Undefined404 => return i18n::CINE_TAG_404,
        BossRole::LegacyMonolith => return i18n::CINE_TAG_B2,
        BossRole::Standard | BossRole::MergeIncoming | BossRole::Phantom => {}
    }
    match boss {
        EnemyId::Butcher => i18n::CINE_TAG_BUTCHER,
        EnemyId::Brood => i18n::CINE_TAG_BROOD,
        EnemyId::Golem => i18n::CINE_TAG_GOLEM,
        EnemyId::Tyrant => i18n::CINE_TAG_TYRANT,
        EnemyId::TheDeadline => i18n::CINE_TAG_DEADLINE,
        EnemyId::ScopeCreep => i18n::CINE_TAG_SCOPE,
        EnemyId::TheBurnout => i18n::CINE_TAG_BURNOUT,
        EnemyId::MergeHell => i18n::CINE_TAG_MERGE,
        EnemyId::KunIdol => i18n::CINE_TAG_KUN,
        EnemyId::MilkFrogKing => i18n::CINE_TAG_FROGK,
        EnemyId::PieChartOverlord => i18n::CINE_TAG_PIE,
        _ => i18n::CINE_TAG_OUTAGE,
    }
}

fn act_badge_for_boss(boss: EnemyId, role: BossRole, major: bool) -> Phrase {
    match role {
        BossRole::DebtCollector => return i18n::CINE_BADGE_COLLECTOR,
        BossRole::NasdaqBehemoth => return i18n::CINE_BADGE_NASDAQ,
        BossRole::Undefined404 => return i18n::CINE_BADGE_404,
        BossRole::LegacyMonolith => return i18n::CINE_BADGE_B2,
        BossRole::Standard | BossRole::MergeIncoming | BossRole::Phantom => {}
    }
    if !major {
        return i18n::ACT_MID_BADGE;
    }
    match boss {
        EnemyId::Butcher | EnemyId::TheDeadline | EnemyId::KunIdol => i18n::ACT_2_BADGE,
        EnemyId::Brood | EnemyId::ScopeCreep | EnemyId::MilkFrogKing => i18n::ACT_3_BADGE,
        EnemyId::Golem | EnemyId::TheBurnout | EnemyId::MergeHell | EnemyId::PieChartOverlord => {
            i18n::ACT_4_BADGE
        }
        _ => i18n::ACT_5_BADGE,
    }
}

fn name_of(cine: Cine, role: BossRole, lang: Lang) -> &'static str {
    let loc = locale_of(lang);
    match role {
        BossRole::DebtCollector => return i18n::DEBT_COLLECTOR.pick(loc),
        BossRole::NasdaqBehemoth => return i18n::NASDAQ_BEHEMOTH.pick(loc),
        BossRole::Undefined404 => return i18n::UNDEFINED_404.pick(loc),
        BossRole::LegacyMonolith => return i18n::LEGACY_MONOLITH.pick(loc),
        BossRole::Standard | BossRole::MergeIncoming | BossRole::Phantom => {}
    }
    match boss_of(cine) {
        Some(b) => {
            let (en, zh) = b.def().name;
            if loc == Locale::ZhCn { zh } else { en }
        }
        None => "",
    }
}

fn warn_text(cine: Cine, role: BossRole, lang: Lang) -> String {
    let head = i18n::CINE_WARNING.pick(locale_of(lang));
    let boss = name_of(cine, role, lang);
    if boss.is_empty() {
        head.to_string()
    } else {
        format!("{head} · {boss}")
    }
}

/// Finish typing by 52% of the intro so the player can read the full quote
/// cleanly during the hold window before the bars retract.
fn typed_of(cine: Cine, role: BossRole, ms: u32, len: u32, lang: Lang) -> String {
    let text = match cine {
        Cine::BossIntro { boss, .. } => tagline(boss, role).pick(locale_of(lang)),
        Cine::StoryBeat { .. } => i18n::ACT_1_LINE.pick(locale_of(lang)),
        _ => return String::new(),
    };
    let p = progress(ms, len);
    let start = Fixed::from_ratio(10, 100);
    let span = Fixed::from_ratio(44, 100);
    let frac = ((p - start) / span).clamp(Fixed::ZERO, Fixed::ONE);
    let n = (Fixed::from_int(text.chars().count() as i32) * frac)
        .ceil()
        .to_int()
        .max(0) as usize;
    text.chars().take(n).collect()
}

fn skip_hint(mode: InputMode) -> Phrase {
    match mode {
        InputMode::Gamepad => i18n::CINE_SKIP_GAMEPAD,
        InputMode::Touch => i18n::CINE_SKIP_TOUCH,
        InputMode::Keyboard => i18n::CINE_SKIP,
    }
}

fn card_name_of(cine: Cine, role: BossRole, lang: Lang) -> &'static str {
    let phase_idx = match cine {
        // `Cine::PhaseBeat` stores 1-based phase (`2` or `3`); `encounter_card` is 0-based.
        Cine::PhaseBeat { phase, .. } => phase.saturating_sub(1),
        _ => 0,
    };
    let kind = boss_of(cine).unwrap_or(EnemyId::Tyrant);
    match crate::sim::encounter_card(role, kind, phase_idx) {
        Some(c) => {
            let (en, zh) = c.name;
            if locale_of(lang) == Locale::ZhCn {
                zh
            } else {
                en
            }
        }
        None => "",
    }
}

/// Estimated glyph advance units (`1` per ASCII char, `2` per CJK/wide char)
/// used to pick a single-line title token from `theme::TEXT_*` without wrapping
/// or clipping long boss / transformation names.
fn display_units(text: &str) -> i32 {
    text.chars()
        .map(|c| if c.is_ascii() { 1 } else { 2 })
        .sum::<i32>()
}

/// Pick the largest `theme::TEXT_*` scale that keeps `title` on a single crisp
/// line inside `inner_px` (with graceful wrap fallback because `height` is auto).
fn cine_title_font_size(viewport_w: Fixed, inner_px: i32, title: &str) -> u16 {
    let units = display_units(title).max(1);
    let compact = crate::ui::widgets::is_compact(viewport_w);
    // Conservative half-em advance (~0.62 * font_size per ASCII unit).
    let fits = |sz: u16| units * i32::from(sz) * 62 / 100 <= inner_px;
    if !compact && fits(theme::TEXT_DISPLAY) {
        theme::TEXT_DISPLAY
    } else if fits(theme::TEXT_HEADLINE) {
        theme::TEXT_HEADLINE
    } else if fits(theme::TEXT_TITLE) {
        theme::TEXT_TITLE
    } else {
        theme::TEXT_BODY
    }
}

fn boss_intro_plate_width(viewport_w: Fixed) -> i32 {
    (viewport_w.to_int() - 24).clamp(240, 660)
}

fn transform_plate_width(viewport_w: Fixed) -> i32 {
    (viewport_w.to_int() - 24).clamp(240, 580)
}

fn clear_reward(reward: Option<AuditReward>) -> String {
    match reward {
        Some(AuditReward::Item(id)) => format!("T4  ·  {}", i18n::phrase(id.def().name).get()),
        Some(AuditReward::Materials(n)) => format!("{} +{n}", i18n::MATERIALS.get()),
        None => i18n::CINE_BOSS_CLEARED_SUB.get().to_string(),
    }
}

#[compose]
pub fn cine(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${
                game.screen() == Screen::Arena && game.hud().phase == Phase::Arena && !game.paused()
                    && game.cine() != Cine::None
            },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            container: true
        ) [
            IgnoreHitTest,
        ] {
            // Top & bottom cinema letterbox bars (BossIntro, Transform & subtle BossDeath).
            View (
                visible: ${ matches!(game.cine(), Cine::Transform { .. }) },
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: Dimension::FULL
            ) on Tap {
                game.update(|g| {
                    g.skip_cine();
                });
            }
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: ${
                    Dimension::Percent(
                        Fixed::from_int(BAR_PCT) * bars(game.cine(), game.cine_ms(), game.cine_len_ms()),
                    )
                },
                bg_color: ColorToken::Surface
            ) [
                IgnoreHitTest,
            ]
            View (
                position: Position::Absolute,
                top: ${
                    Dimension::Percent(
                        Fixed::from_int(100)
                            - Fixed::from_int(BAR_PCT)
                                * bars(game.cine(), game.cine_ms(), game.cine_len_ms()),
                    )
                },
                left: 0,
                width: Dimension::FULL,
                height: ${
                    Dimension::Percent(
                        Fixed::from_int(BAR_PCT) * bars(game.cine(), game.cine_ms(), game.cine_len_ms()),
                    )
                },
                bg_color: ColorToken::Surface
            ) [
                IgnoreHitTest,
            ]
            cine_labels (game.clone())
        }
    }
}

#[compose]
fn cine_labels(game: model!(Game)) -> Entity {
    ui! {
        View (
            position: Position::Absolute,
            top: ${ crate::ui::safe_area::current().top },
            left: ${ crate::ui::safe_area::current().left },
            width: ${ crate::ui::safe_area::current().width() },
            height: ${ crate::ui::safe_area::current().height() },
            container: true
        ) [
            IgnoreHitTest,
        ] {
            // 3-Piece Transformation assembly progress strip (upper-third, clear of centered 3D hero).
            Column (
                visible: ${
                    matches!(game.cine(), Cine::Transform { .. })
                        && game.cine_ms() < TRANSFORM_ORBIT_LOCK_MS + 200
                },
                position: Position::Absolute,
                top: ${ Dimension::Percent(Fixed::from_int(12)) },
                left: 0,
                width: Dimension::FULL,
                padding: (Dimension::px(12), Dimension::px(0)),
                align: AlignItems::Center,
                opacity: ${ fade_alpha(game.cine_ms(), game.cine_len_ms()) }
            ) [
                IgnoreHitTest,
            ] {
                Column (
                    padding: (Dimension::px(16), Dimension::px(6)),
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: theme::COIN,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: LABEL,
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        height: @width { Dimension::px(pick(width, line_box(theme::TEXT_CAPTION), line_box(theme::TEXT_BODY))) },
                        text_color: theme::COIN,
                        text: ${ transform_stage_phrase(game.cine_ms()) }
                    )
                }
            }

            // Bottom letterbox skip hint while assembling (before the final title plate appears).
            Column (
                visible: ${
                    matches!(game.cine(), Cine::Transform { .. })
                        && game.cine_ms() < TRANSFORM_ORBIT_LOCK_MS.saturating_sub(140)
                },
                position: Position::Absolute,
                top: ${ Dimension::Percent(Fixed::from_int(92)) },
                left: 0,
                width: Dimension::FULL,
                align: AlignItems::Center,
                opacity: ${ fade_alpha(game.cine_ms(), game.cine_len_ms()) }
            ) [
                IgnoreHitTest,
            ] {
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ skip_hint(game.input_mode()) }
                )
            }

            // 3-Piece Transformation final showcase title plate (lower-third, cleanly below hero).
            Column (
                visible: ${
                    matches!(game.cine(), Cine::Transform { .. })
                        && game.cine_ms() >= TRANSFORM_ORBIT_LOCK_MS.saturating_sub(140)
                },
                position: Position::Absolute,
                top: ${
                    let h = crate::ui::safe_area::current().content_height();
                    if h < 340 {
                        Dimension::Percent(Fixed::from_int(48))
                    } else if crate::ui::widgets::is_compact(
                        Fixed::from_int(crate::ui::safe_area::current().content_width()),
                    ) {
                        Dimension::Percent(Fixed::from_int(58))
                    } else {
                        Dimension::Percent(Fixed::from_int(66))
                    }
                },
                left: 0,
                width: Dimension::FULL,
                padding: (Dimension::px(12), Dimension::px(0)),
                align: AlignItems::Center,
                opacity: ${ transform_plate_alpha(game.cine_ms(), game.cine_len_ms()) }
            ) [
                IgnoreHitTest,
            ] {
                Column (
                    width: @width { Dimension::px(transform_plate_width(width)) },
                    padding: @width { Padding::hv_px(pick(width, 12, 24), 10) },
                    align: AlignItems::Center,
                    row_gap: 4,
                    column_gap: 4
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: theme::COIN,
                    },
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: theme::COIN,
                        text: ${ i18n::XFORM_BADGE }
                    )
                    Text (
                        width: Dimension::FULL,
                        paragraph: ParagraphStyle::new().with_align(TextAlign::Center),
                        font_size: ${
                            let w = Fixed::from_int(crate::ui::safe_area::current().content_width());
                            let pad = pick(w, 24, 48);
                            let inner = (transform_plate_width(w) - pad).max(160);
                            let title = match game.cine() {
                                Cine::Transform { tag } => {
                                    transform_name_desc(tag).0.pick(locale_of(game.lang()))
                                }
                                _ => i18n::XFORM_CAT_NAME.pick(locale_of(game.lang())),
                            };
                            cine_title_font_size(w, inner, title)
                        },
                        text_color: ColorToken::OnSurface,
                        text: ${
                            match game.cine() {
                                Cine::Transform { tag } => transform_name_desc(tag).0,
                                _ => i18n::XFORM_CAT_NAME,
                            }
                        }
                    )
                    Text (
                        width: Dimension::FULL,
                        paragraph: ParagraphStyle::new().with_align(TextAlign::Center),
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${ transform_typed_desc(game.cine(), game.cine_ms(), game.lang()) },
                        capacity: 160
                    )
                    Text (
                        style: CAPTION,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${ skip_hint(game.input_mode()) }
                    )
                } on Tap {
                    game.update(|g| {
                        g.skip_cine();
                    });
                }
            }

            // Act I non-blocking P0 Dispatch story banner (strictly clear of Top HUD & Tower Minimap).
            Column (
                visible: ${ matches!(game.cine(), Cine::StoryBeat { .. }) },
                position: Position::Absolute,
                top: ${ crate::ui::arena::arena_overlay_banner_top(&game) },
                left: 0,
                width: Dimension::FULL,
                padding: (Dimension::px(12), Dimension::px(0)),
                align: AlignItems::Center,
                opacity: ${ fade_alpha(game.cine_ms(), game.cine_len_ms()) }
            ) [
                IgnoreHitTest,
            ] {
                Column (
                    width: @width { pick(width, Dimension::FULL, Dimension::px(540)) },
                    max_width: 520,
                    padding: (Dimension::px(12), Dimension::px(8)),
                    align: AlignItems::Center,
                    row_gap: 3,
                    column_gap: 3
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: ColorToken::Primary,
                    },
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::Primary,
                        text: ${ i18n::ACT_1_TITLE }
                    )
                    Text (
                        width: Dimension::FULL,
                        paragraph: ParagraphStyle::new().with_align(TextAlign::Center),
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        text_color: ColorToken::OnSurface,
                        text: ${
                            typed_of(
                                game.cine(),
                                role_of(&game),
                                game.cine_ms(),
                                game.cine_len_ms(),
                                game.lang(),
                            )
                        },
                        capacity: 160
                    )
                } on Tap {
                    game.update(|g| {
                        g.skip_cine();
                    });
                }
            }

            // BossWarn telegraph pill cleanly below the boss bar.
            Column (
                visible: ${ matches!(game.cine(), Cine::BossWarn { .. }) },
                position: Position::Absolute,
                top: ${ Dimension::Percent(Fixed::from_int(24)) },
                left: 0,
                width: Dimension::FULL,
                padding: (Dimension::px(12), Dimension::px(0)),
                align: AlignItems::Center,
                opacity: ${ fade_alpha(game.cine_ms(), game.cine_len_ms()) }
            ) [
                IgnoreHitTest,
            ] {
                Column (
                    max_width: @width { Dimension::px((width.to_int() - 24).clamp(240, 640)) },
                    padding: @width { Padding::hv_px(pick(width, 14, 22), 6) },
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: ColorToken::Error,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: LABEL,
                        font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                        text_color: ColorToken::Error,
                        text: ${ warn_text(game.cine(), role_of(&game), game.lang()) },
                        capacity: 64
                    )
                }
            }

            // BossIntro name plate (strictly BossIntro only — never on BossDeath!)
            // with prominent centered Boss nameplate, subtle Act badge, quote, and tap-to-skip.
            Column (
                visible: ${ matches!(game.cine(), Cine::BossIntro { .. }) },
                position: Position::Absolute,
                top: @width { Dimension::Percent(Fixed::from_int(pick(width, 44, 54))) },
                left: 0,
                width: Dimension::FULL,
                padding: (Dimension::px(12), Dimension::px(0)),
                align: AlignItems::Center,
                opacity: ${ fade_alpha(game.cine_ms(), game.cine_len_ms()) }
            ) [
                IgnoreHitTest,
            ] {
                Column (
                    width: @width { Dimension::px(boss_intro_plate_width(width)) },
                    padding: @width { Padding::hv_px(pick(width, 16, 28), pick(width, 10, 14)) },
                    align: AlignItems::Center,
                    row_gap: 6,
                    column_gap: 4
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: theme::COIN,
                    },
                ] {
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${
                            match game.cine() {
                                Cine::BossIntro { boss, major } => {
                                    act_badge_for_boss(boss, role_of(&game), major)
                                }
                                _ => i18n::ACT_MID_BADGE,
                            }
                        }
                    )
                    Text (
                        width: Dimension::FULL,
                        paragraph: ParagraphStyle::new().with_align(TextAlign::Center),
                        font_size: ${
                            let w = Fixed::from_int(crate::ui::safe_area::current().content_width());
                            let pad = pick(w, 32, 56);
                            let inner = (boss_intro_plate_width(w) - pad).max(160);
                            let title = name_of(game.cine(), role_of(&game), game.lang());
                            cine_title_font_size(w, inner, title)
                        },
                        text_color: theme::COIN,
                        text: ${ name_of(game.cine(), role_of(&game), game.lang()) },
                        capacity: 64
                    )
                    View (
                        width: @width { Dimension::px(pick(width, 72, 140)) },
                        height: Dimension::px(2),
                        bg_color: theme::COIN
                    ) [
                        IgnoreHitTest,
                    ]
                    Text (
                        width: Dimension::FULL,
                        paragraph: ParagraphStyle::new().with_align(TextAlign::Center),
                        font_size: @width { pick(width, theme::TEXT_CAPTION, theme::TEXT_BODY) },
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${
                            typed_of(
                                game.cine(),
                                role_of(&game),
                                game.cine_ms(),
                                game.cine_len_ms(),
                                game.lang(),
                            )
                        },
                        capacity: 160
                    )
                    Text (
                        style: CAPTION,
                        font_size: theme::TEXT_CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ColorToken::OnSurfaceVariant,
                        text: ${ skip_hint(game.input_mode()) }
                    )
                } on Tap {
                    game.update(|g| {
                        g.skip_cine();
                    });
                }
            }

            // PhaseBeat spell-card callout pill cleanly below boss_plate.
            Column (
                visible: ${ matches!(game.cine(), Cine::PhaseBeat { .. }) },
                position: Position::Absolute,
                top: ${ Dimension::Percent(Fixed::from_int(25)) },
                left: 0,
                width: Dimension::FULL,
                padding: (Dimension::px(12), Dimension::px(0)),
                align: AlignItems::Center,
                opacity: ${ fade_alpha(game.cine_ms(), game.cine_len_ms()) }
            ) [
                IgnoreHitTest,
            ] {
                Column (
                    max_width: @width { Dimension::px((width.to_int() - 24).clamp(220, 560)) },
                    padding: @width { Padding::hv_px(pick(width, 14, 22), 6) },
                    align: AlignItems::Center,
                    justify: JustifyContent::Center
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: ColorToken::Primary,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: LABEL,
                        font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                        text_color: ColorToken::Primary,
                        text: ${ card_name_of(game.cine(), role_of(&game), game.lang()) },
                        capacity: 64
                    )
                }
            }

            // BossDeath celebratory Incident Cleared micro-banner.
            Column (
                visible: ${ matches!(game.cine(), Cine::BossDeath { .. }) },
                position: Position::Absolute,
                top: ${ Dimension::Percent(Fixed::from_int(22)) },
                left: 0,
                width: Dimension::FULL,
                align: AlignItems::Center,
                opacity: ${ fade_alpha(game.cine_ms(), game.cine_len_ms()) }
            ) [
                IgnoreHitTest,
            ] {
                Column (
                    padding: (Dimension::px(22), Dimension::px(8)),
                    align: AlignItems::Center,
                    row_gap: 2,
                    column_gap: 2
                ) [
                    Surface {
                        skin: Skin::Panel,
                        accent: ColorToken::Success,
                    },
                    IgnoreHitTest,
                ] {
                    Text (
                        style: LABEL,
                        font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                        height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                        text_color: ${ if game.audit_reward().is_some() { theme::COIN } else { ColorToken::Success } },
                        text: ${
                            if game.audit_reward().is_some() {
                                Phrase::new("DEBT CLEARED  0%", "技术债已核销  0%")
                            } else {
                                i18n::CINE_BOSS_CLEARED
                            }
                        }
                    )
                    Text (
                        style: CAPTION,
                        height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                        text_color: ${
                            if game.audit_reward().is_some() {
                                ColorToken::OnSurface
                            } else {
                                ColorToken::OnSurfaceVariant
                            }
                        },
                        text: ${ clear_reward(game.audit_reward()) },
                        capacity: 128
                    )
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mirui::app::RenderViewport;
    use mirui::core::time::mock;
    use mirui::ui::ComputedRect;
    use mirui::ui::widgets::Text;

    // Emulate the browser publishing the logical insets before layout.
    #[system(order = Animation)]
    fn cutout(viewport: res!(RenderViewport)) {
        let size = viewport.0.logical_size();
        crate::ui::safe_area::publish(size, [20, 12, 16, 60]);
    }

    #[test]
    fn boss_receipt_is_centered_once_inside_asymmetric_safe_bounds() {
        let _clock = mock::install();
        mock::set_ms(0);
        let mut app = App::headless(710, 369);
        let game = crate::install(&mut app);
        app.add_system(cutout::system());
        game.update(|g| {
            g.set_mode(crate::sim::RunMode::Classic);
            g.start_run();
            g.set_lang(Lang::En);
            g.cine = Cine::BossDeath {
                boss: EnemyId::Butcher,
            };
            g.cine_ms = 400;
            g.cine_len_ms = 2600;
            g.audit_reward = Some(AuditReward::Item(crate::data::ItemId::Disclaimer));
        });
        for _ in 0..6 {
            mock::advance_ms(16);
            app.tick();
        }
        let banner = app
            .world
            .query::<Text>()
            .iter()
            .find_map(|(e, t)| {
                let rect = app.world.get::<ComputedRect>(e)?.0;
                (rect.w > Fixed::ZERO && t.resolve(None).contains("DEBT CLEARED")).then_some(rect)
            })
            .expect("visible receipt title");
        let center = (banner.x + banner.w * Fixed::HALF).to_int();
        assert!(center.abs_diff((60 + 710 - 12) / 2) <= 2, "{banner:?}");
        // 22% of the usable height plus the card's vertical padding.
        let top = 20 + (369 - 20 - 16) * 22 / 100 + 8;
        assert!(banner.y.to_int().abs_diff(top) <= 2, "{banner:?}");
    }

    #[test]
    fn boss_intro_name_plate_keeps_full_width_without_wrapping_clip() {
        let _clock = mock::install();
        mock::set_ms(0);
        for (w, h, lang, boss, role, expected) in [
            (
                1280u16,
                720u16,
                Lang::Zh,
                EnemyId::KunIdol,
                BossRole::Standard,
                "两年半练习生",
            ),
            (
                1280,
                720,
                Lang::Zh,
                EnemyId::TheDeadline,
                BossRole::Undefined404,
                "404 未定义行为",
            ),
            (
                1280,
                720,
                Lang::En,
                EnemyId::TheDeadline,
                BossRole::Undefined404,
                "404 Undefined Behavior",
            ),
            (
                400,
                225,
                Lang::Zh,
                EnemyId::MilkFrogKing,
                BossRole::Standard,
                "终极奶蛙王",
            ),
        ] {
            let mut app = App::headless(w, h);
            let game = crate::install(&mut app);
            game.update(|g| {
                g.set_mode(crate::sim::RunMode::Classic);
                g.start_run();
                g.set_lang(lang);
                g.cine = Cine::BossIntro { boss, major: true };
                g.cine_role = Some(role);
                g.cine_ms = 1200;
                g.cine_len_ms = 2600;
            });
            for _ in 0..6 {
                mock::advance_ms(16);
                app.tick();
            }
            let rect = app
                .world
                .query::<Text>()
                .iter()
                .find_map(|(e, t)| {
                    let r = app.world.get::<ComputedRect>(e)?.0;
                    (r.w > Fixed::ZERO && t.resolve(None) == expected).then_some(r)
                })
                .unwrap_or_else(|| panic!("missing BossIntro title {expected:?} at {w}x{h}"));
            let min_w = if w >= 960 { 520 } else { 300 };
            assert!(
                rect.w.to_int() >= min_w,
                "BossIntro title {expected:?} collapsed to {rect:?} (expected width >= {min_w})"
            );
            // Single-line full display must stay well within 1 line height (never forced wrap!).
            assert!(
                rect.h.to_int() <= 72,
                "BossIntro title {expected:?} unexpectedly wrapped tall: {rect:?}"
            );
            // Must fit cleanly above bottom letterbox bar (90% height).
            assert!(
                (rect.y + rect.h).to_int() < i32::from(h) * 90 / 100,
                "BossIntro title {expected:?} collided with bottom bar: {rect:?}"
            );
        }
    }
}
