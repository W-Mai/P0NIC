//! A short-lived preference for auto aim. Like stick direction it never
//! survives a reload. Array slots are recycled, so never track a slot alone.
use super::{AimMode, BossNodeKind, Phase, PropKind, Sim, dist};
use mirui::types::Fixed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Enemy(u32),
    Node(usize, BossNodeKind, Fixed, Fixed),
    Prop(usize, PropKind, Fixed, Fixed),
    Gate(usize, usize),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark {
    pub target: Target,
    until: Fixed,
}

#[derive(Clone, Copy)]
pub(crate) struct Spot {
    pub x: Fixed,
    pub y: Fixed,
    pub radius: Fixed,
}

const MARK_TIME: Fixed = Fixed::from_ratio(5, 2);

impl Sim {
    pub(crate) fn candidates(&self) -> impl Iterator<Item = Target> + '_ {
        let nodes = self
            .boss_arena
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.shootable())
            .map(|(i, n)| Target::Node(i, n.kind, n.x, n.y));
        let foes = self
            .enemies
            .iter()
            .filter(|e| e.targetable())
            .map(|e| Target::Enemy(e.uid));
        let props = self
            .world_props
            .props
            .iter()
            .enumerate()
            .filter(|(_, p)| p.destructible() && p.kind != PropKind::Shopkeeper)
            .map(|(i, p)| Target::Prop(i, p.kind, p.x, p.y));
        // Only explicit click / touch / target cycling enumerates the two
        // front panels. Normal auto aim must never choose a price for you.
        let gate = self.tower.vault_panels().map(|(c, r)| Target::Gate(c, r));
        nodes.chain(foes).chain(gate).chain(props)
    }

    pub(crate) fn locate(&self, target: Target) -> Option<Spot> {
        let (x, y, radius) = match target {
            Target::Enemy(uid) => {
                let e = self
                    .enemies
                    .iter()
                    .find(|e| e.uid == uid && e.targetable())?;
                (e.x, e.y, e.radius)
            }
            Target::Node(i, k, x, y) => {
                let n = self.boss_arena.nodes.get(i)?;
                if !n.shootable() || (n.kind, n.x, n.y) != (k, x, y) {
                    return None;
                }
                (x, y, n.radius)
            }
            Target::Gate(c, r) => {
                let x = super::terrain::tile_center(c);
                let y = super::terrain::tile_center(r);
                // A direct ray must hit the chosen panel first. An ordinary
                // shot_path_clear check would reject the target itself.
                return (self.tower.tile(c, r) == super::TileKind::DoorVault
                    && self.can_breach_vault(c, r)
                    && self.tower.live_at(x, y)
                    && self
                        .tower
                        .first_cover(self.player.x, self.player.y, x, y)
                        .is_some_and(|h| (h.col, h.row) == (c, r)))
                .then_some(Spot {
                    x,
                    y,
                    radius: Fixed::from_int(38),
                });
            }
            Target::Prop(i, k, x, y) => {
                let p = self.world_props.props.get(i)?;
                if !p.destructible() || k == PropKind::Shopkeeper || (p.kind, p.x, p.y) != (k, x, y)
                {
                    return None;
                }
                (x, y, p.radius)
            }
        };
        (self.tower.live_at(x, y)
            && self
                .tower
                .shot_path_clear(self.player.x, self.player.y, x, y))
        .then_some(Spot { x, y, radius })
    }

    pub(crate) fn focus_on(&mut self, target: Target) -> bool {
        if self.phase != Phase::Arena
            || self.active.aim_mode != AimMode::Auto
            || self.dash.timer > Fixed::ZERO
            || self.locate(target).is_none()
        {
            return false;
        }
        self.focus = Some(Mark {
            target,
            until: self.time + MARK_TIME,
        });
        true
    }

    /// A selected shutter is a sustained interaction. Keep the mark only
    /// while this exact panel is taking hits. Never retarget a released
    /// mark from a projectile still in flight or prolong a mark on a foe.
    pub(super) fn sustain_gate_focus(&mut self, c: usize, r: usize) {
        if let Some(mark) = &mut self.focus
            && mark.target == Target::Gate(c, r)
            && mark.until > self.time
        {
            mark.until = self.time + MARK_TIME;
        }
    }

    pub(crate) fn focus_spot(&self) -> Option<Spot> {
        let mark = self.focus?;
        if self.time >= mark.until || self.active.aim_mode != AimMode::Auto {
            return None;
        }
        self.locate(mark.target)
    }

    pub(super) fn aiming_at_gate(&self) -> bool {
        self.active.aim_mode == AimMode::Manual
            || self.focus.is_some_and(|m| {
                matches!(m.target, Target::Gate(..)) && self.focus_spot().is_some()
            })
    }

    pub(super) fn focus_in_range(&self, base: Fixed, extended: Fixed) -> Option<(Fixed, Fixed)> {
        let spot = self.focus_spot()?;
        let r = if self.in_3d_focus_cone(spot.x, spot.y, 35) {
            extended
        } else {
            base
        };
        (dist(self.player.x, self.player.y, spot.x, spot.y) <= r + spot.radius)
            .then_some((spot.x, spot.y))
    }
}
