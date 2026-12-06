//! Cinematic overlay (运镜 A): letterbox bars, the WARNING stripe, the boss
//! name card with a typed tagline, and the phase-card flash. Only visible while
//! a beat plays; every box wears a Surface and every text sits in a line box.
//! All beat-derived values are read inside the watched closures so the overlay
//! repaints as the beat advances.

use mirui::core::i18n::Locale;
use mirui::prelude::*;
use mirui::ui::IgnoreHitTest;
use mirui::ui::widgets::Text;

use crate::data::EnemyId;
use crate::i18n::{self, Lang};
use crate::model::{Cine, Game};
use crate::theme;
use crate::ui::surface::{Skin, Surface};
use crate::ui::widgets::{LABEL, line_box};

/// Bar height as a share of the viewport, in percent.
const BAR_PCT: i32 = 12;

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

fn bars(cine: Cine, ms: u32, len: u32) -> Fixed {
    match cine {
        Cine::BossIntro { .. } => ease(progress(ms, len)),
        _ => Fixed::ZERO,
    }
}

fn boss_of(cine: Cine) -> Option<EnemyId> {
    match cine {
        Cine::BossIntro { boss, .. }
        | Cine::PhaseBeat { boss, .. }
        | Cine::BossDeath { boss }
        | Cine::BossWarn { boss } => Some(boss),
        Cine::None => None,
    }
}

fn locale_of(lang: Lang) -> Locale {
    if lang == Lang::Zh {
        Locale::ZhCn
    } else {
        Locale::EnUs
    }
}

fn tagline(boss: EnemyId) -> mirui::core::i18n::Phrase {
    match boss {
        EnemyId::Butcher => i18n::CINE_TAG_BUTCHER,
        EnemyId::Brood => i18n::CINE_TAG_BROOD,
        EnemyId::Golem => i18n::CINE_TAG_GOLEM,
        EnemyId::Tyrant => i18n::CINE_TAG_TYRANT,
        EnemyId::TheDeadline => i18n::CINE_TAG_DEADLINE,
        EnemyId::ScopeCreep => i18n::CINE_TAG_SCOPE,
        EnemyId::TheBurnout => i18n::CINE_TAG_BURNOUT,
        EnemyId::MergeHell => i18n::CINE_TAG_MERGE,
        _ => i18n::CINE_TAG_OUTAGE,
    }
}

fn name_of(cine: Cine, lang: Lang) -> &'static str {
    match boss_of(cine) {
        Some(b) => {
            let (en, zh) = b.def().name;
            if locale_of(lang) == Locale::ZhCn {
                zh
            } else {
                en
            }
        }
        None => "",
    }
}

fn typed_of(cine: Cine, ms: u32, len: u32, lang: Lang) -> String {
    match boss_of(cine) {
        Some(b) => {
            let t = tagline(b).pick(locale_of(lang));
            let n = (Fixed::from_int(t.chars().count() as i32) * progress(ms, len))
                .to_f32()
                .max(0.0) as usize;
            t.chars().take(n).collect()
        }
        None => String::new(),
    }
}

fn card_name_of(cine: Cine, lang: Lang) -> &'static str {
    let phase = match cine {
        Cine::PhaseBeat { phase, .. } => phase,
        _ => 0,
    };
    match boss_of(cine) {
        Some(b) => match crate::data::boss_card(b, phase) {
            Some(c) => {
                let (en, zh) = c.name;
                if locale_of(lang) == Locale::ZhCn {
                    zh
                } else {
                    en
                }
            }
            None => "",
        },
        None => "",
    }
}

#[compose]
pub fn cine(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.cine() != Cine::None },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            container: true
        ) [IgnoreHitTest] {
            View (
                position: Position::Absolute,
                top: 0,
                left: 0,
                width: Dimension::FULL,
                height: ${ Dimension::Percent(Fixed::from_int(BAR_PCT) * bars(game.cine(), game.cine_ms(), game.cine_len_ms())) },
                bg_color: ColorToken::Surface
            )
            View (
                position: Position::Absolute,
                top: ${ Dimension::Percent(Fixed::from_int(100) - Fixed::from_int(BAR_PCT) * bars(game.cine(), game.cine_ms(), game.cine_len_ms())) },
                left: 0,
                width: Dimension::FULL,
                height: ${ Dimension::Percent(Fixed::from_int(BAR_PCT) * bars(game.cine(), game.cine_ms(), game.cine_len_ms())) },
                bg_color: ColorToken::Surface
            )
            Column (
                visible: ${ matches!(game.cine(), Cine::BossWarn { .. }) },
                position: Position::Absolute,
                top: ${ Dimension::Percent(Fixed::from_int(42)) },
                left: 0,
                width: Dimension::FULL,
                align: AlignItems::Center,
                justify: JustifyContent::Center,
                padding: 8,
                height: Dimension::px(line_box(theme::TEXT_HEADLINE) + 16),
                bg_color: ColorToken::Surface,
                container: true
            ) [
                Surface { skin: Skin::Panel, accent: ColorToken::Primary },
            ] {
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_HEADLINE,
                    height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                    text_color: ColorToken::Primary,
                    text: ${ i18n::CINE_WARNING }
                )
            }
            Column (
                visible: ${ boss_of(game.cine()).is_some()
                    && !matches!(game.cine(), Cine::PhaseBeat { .. } | Cine::BossWarn { .. }) },
                position: Position::Absolute,
                top: ${ Dimension::Percent(Fixed::from_int(52)) },
                left: 0,
                width: Dimension::FULL,
                align: AlignItems::Center,
                column_gap: 4,
                row_gap: 4
            ) {
                Text (
                    font_size: theme::TEXT_DISPLAY,
                    height: Dimension::px(line_box(theme::TEXT_DISPLAY)),
                    text_color: ColorToken::OnSurface,
                    text: ${ name_of(game.cine(), game.lang()) }
                )
                Text (
                    style: LABEL,
                    font_size: theme::TEXT_TITLE,
                    height: Dimension::px(line_box(theme::TEXT_TITLE)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ typed_of(game.cine(), game.cine_ms(), game.cine_len_ms(), game.lang()) }
                )
                Text (
                    visible: ${ matches!(game.cine(), Cine::BossIntro { major: true, .. }) },
                    style: LABEL,
                    font_size: theme::TEXT_BODY,
                    height: Dimension::px(line_box(theme::TEXT_BODY)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${ i18n::CINE_SKIP }
                )
            }
            Column (
                visible: ${ matches!(game.cine(), Cine::PhaseBeat { .. }) },
                position: Position::Absolute,
                top: ${ Dimension::Percent(Fixed::from_int(20)) },
                left: 0,
                width: Dimension::FULL,
                align: AlignItems::Center
            ) {
                Text (
                    font_size: theme::TEXT_HEADLINE,
                    height: Dimension::px(line_box(theme::TEXT_HEADLINE)),
                    text_color: ColorToken::Primary,
                    text: ${ card_name_of(game.cine(), game.lang()) }
                )
            }
        }
    }
}
