//! Automated player: survival-first kiting and combat-focused menu decisions.

use mirui::types::{Fixed, Fixed64};

use super::enemies::AiState;
use super::upgrades::UpgradeKind;
use super::{ARENA_H, ARENA_W, MoveInput, OfferKind, Phase, Sim, dist};
use crate::data::{ItemId, Stat};

/// Flee the local threat field, loot only when safe, and stay off the walls.
/// Output direction has length <= 1.
///
/// The steering forces are accumulated in Q48.16: the far-field terms are far
/// below one Q24.8 step, and rounding them away would freeze the bot.
pub fn bot_move(sim: &Sim) -> MoveInput {
    let (px, py) = (sim.player.x, sim.player.y);
    let (px64, py64) = (Fixed64::from_fixed(px), Fixed64::from_fixed(py));
    let reach = Fixed::from_int(350);
    let reach64 = Fixed64::from_fixed(reach);
    let mut ax = Fixed64::ZERO;
    let mut ay = Fixed64::ZERO;
    let mut nearest = Fixed::MAX;
    for e in &sim.enemies {
        if !e.alive || e.state == AiState::Burrowed {
            continue;
        }
        let dx = px - e.x;
        let dy = py - e.y;
        let d = (dx * dx + dy * dy).sqrt().max(Fixed::ONE);
        if d < nearest {
            nearest = d;
        }
        if d < reach {
            let d64 = Fixed64::from_fixed(d);
            let w = (reach64 - d64) / reach64;
            let threat = Fixed64::from_fixed(
                e.radius
                    + if e.kind.def().boss {
                        Fixed::from_int(60)
                    } else {
                        Fixed::ZERO
                    },
            ) * 2;
            ax += Fixed64::from_fixed(dx) / d64 * w * threat;
            ay += Fixed64::from_fixed(dy) / d64 * w * threat;
        }
    }
    let mut best_d = Fixed::MAX;
    let mut bx = Fixed::ZERO;
    let mut by = Fixed::ZERO;
    let mut have = false;
    for p in &sim.pickups {
        let d = dist(px, py, p.x, p.y);
        if d < best_d {
            best_d = d;
            bx = p.x;
            by = p.y;
            have = true;
        }
    }
    if have && best_d > Fixed::from_int(15) {
        let d64 = Fixed64::from_fixed(best_d.max(Fixed::ONE));
        ax += (Fixed64::from_fixed(bx) - px64) / d64 * Fixed64::from_int(12);
        ay += (Fixed64::from_fixed(by) - py64) / d64 * Fixed64::from_int(12);
    }
    let m = Fixed64::from_int(100);
    if px < Fixed::from_int(100) {
        ax += (m - px64) / m * Fixed64::from_int(40);
    }
    if px > ARENA_W - Fixed::from_int(100) {
        ax -= (px64 - (Fixed64::from_fixed(ARENA_W) - m)) / m * Fixed64::from_int(40);
    }
    if py < Fixed::from_int(100) {
        ay += (m - py64) / m * Fixed64::from_int(40);
    }
    if py > ARENA_H - Fixed::from_int(100) {
        ay -= (py64 - (Fixed64::from_fixed(ARENA_H) - m)) / m * Fixed64::from_int(40);
    }
    if nearest > reach {
        ax += (Fixed64::from_fixed(ARENA_W * Fixed::HALF) - px64) / Fixed64::from_int(500);
        ay += (Fixed64::from_fixed(ARENA_H * Fixed::HALF) - py64) / Fixed64::from_int(500);
    }
    let len = (ax.mul_wide(ax) + ay.mul_wide(ay)).sqrt();
    if len.is_zero() {
        return MoveInput {
            x: Fixed::ZERO,
            y: Fixed::ZERO,
        };
    }
    let len = len.max(Fixed64::from_fixed(Fixed::from_ratio(1, 256)));
    MoveInput {
        x: (ax / len).to_fixed(),
        y: (ay / len).to_fixed(),
    }
}

fn upgrade_score(kind: UpgradeKind, tier: u8) -> i32 {
    match kind {
        UpgradeKind::Weapon(_, _) => 100 + tier as i32 * 10,
        UpgradeKind::Stat(s) => match s {
            Stat::Damage | Stat::MeleeDamage | Stat::RangedDamage => 80,
            Stat::AttackSpeed | Stat::CritChance => 70,
            Stat::MaxHp | Stat::Armor | Stat::Dodge | Stat::Speed => 60,
            Stat::HpRegen | Stat::LifeSteal => 50,
            Stat::Explosion => 40,
            _ => 10,
        },
    }
}

fn combat_item(id: ItemId) -> bool {
    let d = id.def();
    use crate::data::EffectSpec as E;
    // Skip meme trade-offs that carry a penalty; the bot only wants upside.
    if d.effects
        .iter()
        .any(|s| matches!(s, E::StatAdd(_, m) if m.iter().any(|&v| v < 0)))
    {
        return false;
    }
    d.effects.iter().any(|s| match s {
        E::StatAdd(st, _) => !matches!(st, Stat::Luck | Stat::Harvest | Stat::Range),
        E::None => false,
        _ => true,
    })
}

/// Spend pending level-ups on the best combat choice, buy weapons then combat
/// items, then advance the wave.
pub fn bot_menu(sim: &mut Sim) {
    match sim.phase {
        Phase::LevelUp => {
            let mut pick = 0;
            let mut best = i32::MIN;
            for (i, c) in sim.choices.iter().enumerate() {
                let s = upgrade_score(c.kind, c.tier);
                if s > best {
                    best = s;
                    pick = i;
                }
            }
            sim.choose_upgrade(pick);
        }
        Phase::Shop => {
            for i in 0..sim.offers.len() {
                if !sim.offers[i].sold
                    && sim.offers[i].price <= sim.player.materials
                    && matches!(sim.offers[i].kind, OfferKind::Weapon(_, _))
                {
                    sim.buy(i);
                }
            }
            for i in 0..sim.offers.len() {
                if !sim.offers[i].sold
                    && sim.offers[i].price <= sim.player.materials
                    && let OfferKind::Item(id, _) = sim.offers[i].kind
                    && combat_item(id)
                {
                    sim.buy(i);
                }
            }
            sim.next_wave();
        }
        _ => {}
    }
}
