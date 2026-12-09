//! Real-time Tower of Crunch blueprint minimap (corner card) and full-floor
//! schematic overlay (`M` or tap minimap). Zero per-frame heap allocation.

use mirui::prelude::*;
use mirui::ui::widgets::Text;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::i18n;
use crate::model::{Game, Screen};
use crate::sim::{Phase, RoomKind, TOWER_COLS, TOWER_ROWS};
use crate::theme;
use crate::ui::surface::{Skin, Surface, fill_linear};
use crate::ui::widgets::{CAPTION, DIM, LABEL, TITLE, is_compact, line_box, pad, pick};

/// Vector blueprint canvas painting discovered rooms, doors, elevator beacon,
/// and pulsing player dot inside the `48x32` Tower coordinate frame.
#[component]
pub struct MinimapCanvas {
    pub game: model!(Game),
    pub full: bool,
}

#[view(component = MinimapCanvas, name = "MinimapCanvas", priority = 64)]
pub fn paint_minimap(
    canvas: component!(),
    game: model!(component.game, watch(revision)),
    paint: paint!(),
) {
    if !game.sim.tower.active {
        return;
    }
    let rect = paint.rect();
    let transform = paint.transform();
    let tower = &game.sim.tower;

    // Subtle dark blueprint grid backdrop.
    fill_linear(
        &mut *paint,
        transform,
        rect,
        Color::rgba(10, 14, 26, if canvas.full { 235 } else { 205 }),
        Fixed::from_int(4),
    );

    let sx = rect.w / Fixed::from_int(TOWER_COLS as i32);
    let sy = rect.h / Fixed::from_int(TOWER_ROWS as i32);
    // Top-down camera maps larger sim `y` toward the top of the screen, so mirror
    // Y on the blueprint to match on-screen movement directions 1:1.
    let map_y = |row_top: i32| rect.y + Fixed::from_int(TOWER_ROWS as i32 - row_top) * sy;

    // Draw every room: full color when discovered, faint blueprint silhouette when undiscovered.
    for ri in 0..usize::from(tower.room_count) {
        let rm = tower.rooms[ri];
        if !rm.active {
            continue;
        }
        let rx = rect.x + Fixed::from_int(i32::from(rm.x0)) * sx;
        let ry = map_y(i32::from(rm.y0) + i32::from(rm.h));
        let rw = (Fixed::from_int(i32::from(rm.w)) * sx).max(Fixed::from_int(4));
        let rh = (Fixed::from_int(i32::from(rm.h)) * sy).max(Fixed::from_int(4));

        let fill = if !rm.discovered {
            // Secret rooms stay completely hidden until breached!
            if rm.kind == RoomKind::Secret {
                continue;
            }
            Color::rgba(44, 54, 82, 115)
        } else {
            match rm.kind {
                RoomKind::Atrium => Color::rgba(76, 152, 236, 225),
                RoomKind::Vault => {
                    if tower.vault_unlocked {
                        Color::rgba(255, 214, 86, 235)
                    } else {
                        Color::rgba(214, 164, 54, 195)
                    }
                }
                RoomKind::Secret => Color::rgba(182, 108, 255, 235),
                RoomKind::BossHall => {
                    if tower.boss_defeated_this_floor {
                        Color::rgba(98, 214, 154, 225)
                    } else {
                        Color::rgba(232, 64, 86, 225)
                    }
                }
                RoomKind::CombatPantry | RoomKind::CombatMeeting | RoomKind::CombatCubicles => {
                    if rm.cleared {
                        Color::rgba(72, 178, 138, 210)
                    } else if tower.active_combat_room == Some(rm.id) {
                        Color::rgba(242, 118, 72, 235)
                    } else {
                        Color::rgba(92, 98, 134, 200)
                    }
                }
            }
        };
        let inset = if canvas.full {
            Fixed::from_int(3)
        } else {
            Fixed::ONE
        };
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(
                rx + inset,
                ry + inset,
                (rw - inset * 2).max(Fixed::from_int(2)),
                (rh - inset * 2).max(Fixed::from_int(2)),
            ),
            fill,
            Fixed::from_int(2),
        );
    }

    // Elevator golden beacon once Boss is cleared.
    if tower.elevator_ready {
        let (ec, er) = crate::sim::TowerState::world_to_tile(tower.elevator_x, tower.elevator_y);
        let ex = rect.x + (Fixed::from_int(ec as i32) + Fixed::HALF) * sx;
        let ey = rect.y + (Fixed::from_int(TOWER_ROWS as i32 - er as i32) - Fixed::HALF) * sy;
        let sz = if canvas.full {
            Fixed::from_int(12)
        } else {
            Fixed::from_int(6)
        };
        fill_linear(
            &mut *paint,
            transform,
            Rect::new(ex - sz / 2, ey - sz / 2, sz, sz),
            Color::rgba(255, 228, 96, 250),
            sz / 2,
        );
    }

    // Pulsing cyan player dot.
    let (pc, pr) = crate::sim::TowerState::world_to_tile(game.sim.player.x, game.sim.player.y);
    let px = rect.x + (Fixed::from_int(pc as i32) + Fixed::HALF) * sx;
    let py = rect.y + (Fixed::from_int(TOWER_ROWS as i32 - pr as i32) - Fixed::HALF) * sy;
    let dot = if canvas.full {
        Fixed::from_int(12)
    } else {
        Fixed::from_int(6)
    };
    fill_linear(
        &mut *paint,
        transform,
        Rect::new(px - dot / 2, py - dot / 2, dot, dot),
        Color::rgba(96, 248, 255, 255),
        dot / 2,
    );
}

fn floor_badge(floor: u8, lap: u8) -> String {
    let tag = match floor {
        7 => "B2".to_string(),
        6 => "404".to_string(),
        _ => format!("{floor}F"),
    };
    if lap > 0 {
        format!("L{lap} · {tag}")
    } else {
        tag
    }
}

/// Compact top-right minimap card (visible only in Tower of Crunch combat).
/// Tap or press `M` to expand the full-floor blueprint schematic.
#[compose]
pub fn tower_minimap(game: model!(Game)) -> Entity {
    ui! {
        Column (
            visible: ${ game.hud().tower_active && game.hud().phase == Phase::Arena },
            width: @width { Dimension::px(pick(width, 82, 124)) },
            padding: Padding::px(4),
            row_gap: 2,
            column_gap: 2,
            align: AlignItems::Stretch
        ) [
            Surface { skin: Skin::Plate, accent: ColorToken::Secondary },
            InteractionFeedback,
        ] on Tap { game.toggle_full_map(); } {
            Row (
                width: Dimension::FULL,
                justify: JustifyContent::SpaceBetween,
                align: AlignItems::Center
            ) {
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::Secondary,
                    text: ${ floor_badge(game.hud().tower_floor, game.hud().tower_lap) },
                    capacity: 16
                )
                Text (
                    visible: @width { !is_compact(width) },
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${
                        let key = crate::ui::widgets::prompt_text(
                            game.input_mode(),
                            crate::ui::widgets::PromptKind::Map,
                        );
                        if key.is_empty() {
                            String::new()
                        } else {
                            format!("[{key}]")
                        }
                    },
                    capacity: 8
                )
            }
            View (
                width: Dimension::FULL,
                height: @width { Dimension::px(pick(width, 48, 76)) }
            ) [
                MinimapCanvas { game: game.clone(), full: false },
                IgnoreHitTest,
            ]
        }
    }
}

/// Centered full-floor blueprint modal toggled via `M` or tapping the minimap.
#[compose]
pub fn full_floor_map(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${ game.screen() == Screen::Arena
                && game.hud().tower_active
                && game.full_map_open()
                && game.hud().phase == Phase::Arena },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            padding: @width { pad(width, theme::GAP_SM, theme::GAP_LG) },
            bg_color: DIM,
            container: true
        ) on Tap { game.toggle_full_map(); } {
            Column (
                width: @width { pick(width, Dimension::FULL, Dimension::px(540)) },
                padding: @width { pad(width, theme::GAP_SM, theme::GAP_MD) },
                row_gap: theme::GAP_SM,
                column_gap: theme::GAP_SM,
                align: AlignItems::Center
            ) [
                Surface { skin: Skin::Panel, accent: ColorToken::Secondary },
            ] {
                Row (
                    width: Dimension::FULL,
                    justify: JustifyContent::SpaceBetween,
                    align: AlignItems::Center
                ) {
                    Text (
                        style: TITLE,
                        font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_TITLE) },
                        height: @width { Dimension::px(line_box(pick(width, theme::TEXT_BODY, theme::TEXT_TITLE))) },
                        text: ${ i18n::MAP_TITLE }
                    )
                    Text (
                        style: LABEL,
                        font_size: theme::TEXT_BODY,
                        height: Dimension::px(line_box(theme::TEXT_BODY)),
                        text_color: ColorToken::Secondary,
                        text: ${ floor_badge(game.hud().tower_floor, game.hud().tower_lap) },
                        capacity: 16
                    )
                }
                View (
                    width: Dimension::FULL,
                    height: @width { Dimension::px(pick(width, 190, 320)) }
                ) [
                    MinimapCanvas { game: game.clone(), full: true },
                    IgnoreHitTest,
                ]
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text: ${ i18n::MAP_LEGEND }
                )
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        if game.input_mode() == crate::input::InputMode::Gamepad {
                            i18n::MAP_HINT_PAD
                        } else {
                            i18n::MAP_HINT
                        }
                    }
                )
            }
        }
    }
}
