//! Real-time Tower of Crunch blueprint minimap (corner card) and full-floor
//! schematic overlay (`M` or tap minimap). Zero per-frame heap allocation.

use mirui::prelude::*;
use mirui::ui::{IgnoreHitTest, InteractionFeedback};

use crate::i18n;
use crate::model::{Game, Screen};
use crate::sim::{Phase, RoomKind, TOWER_COLS, TOWER_ROWS, TileKind};
use crate::theme;
use crate::ui::surface::{Skin, Surface, SurfaceTrim, fill};
use crate::ui::widgets::{
    CAPTION, DIM, LABEL, PROMPT_MAP, TITLE, is_compact, line_box, pad, pick, prompt_cap,
};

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

    // Concept-B 1px cut-corner octagonal dark-steel recessed blueprint well (zero rounded corners!).
    let rx0 = rect.x.round();
    let ry0 = rect.y.round();
    let rw0 = rect.w.round().max(Fixed::from_int(4));
    let rh0 = rect.h.round().max(Fixed::from_int(4));
    let well_bg = Color::rgba(11, 15, 28, if canvas.full { 242 } else { 222 });
    let shell = Color::rgba(7, 8, 16, 245);
    // 1px cut-corner dark shell
    fill(
        &mut *paint,
        transform,
        Rect::new(rx0 + Fixed::ONE, ry0, rw0 - Fixed::from_int(2), rh0),
        shell,
        Fixed::ZERO,
    );
    fill(
        &mut *paint,
        transform,
        Rect::new(rx0, ry0 + Fixed::ONE, rw0, rh0 - Fixed::from_int(2)),
        shell,
        Fixed::ZERO,
    );
    // Recessed blueprint cavity fill
    let cav = Rect::new(
        rx0 + Fixed::ONE,
        ry0 + Fixed::ONE,
        (rw0 - Fixed::from_int(2)).max(Fixed::ONE),
        (rh0 - Fixed::from_int(2)).max(Fixed::ONE),
    );
    fill(&mut *paint, transform, cav, well_bg, Fixed::ZERO);
    // Carved top inner shadow + bottom metallic lip
    fill(
        &mut *paint,
        transform,
        Rect::new(cav.x, cav.y, cav.w, Fixed::from_int(2)),
        Color::rgba(0, 0, 0, 130),
        Fixed::ZERO,
    );
    fill(
        &mut *paint,
        transform,
        Rect::new(cav.x, cav.y + cav.h - Fixed::ONE, cav.w, Fixed::ONE),
        Color::rgba(162, 186, 240, 42),
        Fixed::ZERO,
    );
    // Subtle pixel blueprint grid lines inside recessed cavity
    let grid_step = if canvas.full { 18 } else { 12 };
    let grid_col = Color::rgba(110, 156, 224, if canvas.full { 18 } else { 14 });
    let mut gx = cav.x.to_int() + grid_step;
    while gx < (cav.x + cav.w).to_int() - 2 {
        fill(
            &mut *paint,
            transform,
            Rect::new(
                Fixed::from_int(gx),
                cav.y + Fixed::ONE,
                Fixed::ONE,
                cav.h - Fixed::from_int(2),
            ),
            grid_col,
            Fixed::ZERO,
        );
        gx += grid_step;
    }
    let mut gy = cav.y.to_int() + grid_step;
    while gy < (cav.y + cav.h).to_int() - 2 {
        fill(
            &mut *paint,
            transform,
            Rect::new(
                cav.x + Fixed::ONE,
                Fixed::from_int(gy),
                cav.w - Fixed::from_int(2),
                Fixed::ONE,
            ),
            grid_col,
            Fixed::ZERO,
        );
        gy += grid_step;
    }

    // Fit only explored rooms. Even the zoom and centre must not disclose
    // the size or direction of an unseen wing.
    let mut min_c = TOWER_COLS as i32;
    let mut max_c = 0i32;
    let mut min_r = TOWER_ROWS as i32;
    let mut max_r = 0i32;
    for &rm in tower.rooms.iter().take(usize::from(tower.room_count)) {
        if !rm.active || !rm.discovered {
            continue;
        }
        min_c = min_c.min(i32::from(rm.x0));
        max_c = max_c.max(i32::from(rm.x0 + rm.w));
        min_r = min_r.min(i32::from(rm.y0));
        max_r = max_r.max(i32::from(rm.y0 + rm.h));
    }
    if min_c >= max_c || min_r >= max_r {
        min_c = 0;
        max_c = TOWER_COLS as i32;
        min_r = 0;
        max_r = TOWER_ROWS as i32;
    }
    let span_c = (max_c - min_c + 2).max(16);
    let span_r = (max_r - min_r + 2).max(12);
    let pad_px = if canvas.full {
        Fixed::from_int(10)
    } else {
        Fixed::from_int(4)
    };
    let avail_w = (rect.w - pad_px * 2).max(Fixed::from_int(16));
    let avail_h = (rect.h - pad_px * 2).max(Fixed::from_int(12));
    // Preserve 1:1 square tile aspect ratio centered inside the minimap frame.
    let cell = (avail_w / Fixed::from_int(span_c)).min(avail_h / Fixed::from_int(span_r));
    // The minimum span limits zoom only. Centre the actual footprint.
    let used_w = cell * Fixed::from_int(max_c - min_c + 2);
    let used_h = cell * Fixed::from_int(max_r - min_r + 2);
    let origin_x = rect.x + (rect.w - used_w) / 2;
    let origin_y = rect.y + (rect.h - used_h) / 2;
    let c_off = min_c - 1;
    let r_top_bound = max_r + 1;
    let map_x = |col: i32| origin_x + Fixed::from_int(col - c_off) * cell;
    // Top-down camera maps larger sim `y` toward the top of the screen, so mirror
    // Y on the blueprint to match on-screen movement directions 1:1.
    let map_y = |row_top: i32| origin_y + Fixed::from_int(r_top_bound - row_top) * cell;

    // Both maps use the same learned floor plan.
    for ri in 0..usize::from(tower.room_count) {
        let rm = tower.rooms[ri];
        if !rm.active || !rm.discovered {
            continue;
        }
        let rx = map_x(i32::from(rm.x0));
        let ry = map_y(i32::from(rm.y0) + i32::from(rm.h));
        let rw = (Fixed::from_int(i32::from(rm.w)) * cell).max(Fixed::from_int(4));
        let rh = (Fixed::from_int(i32::from(rm.h)) * cell).max(Fixed::from_int(4));

        let mut room_fill = match rm.kind {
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
            RoomKind::EliteTrial => {
                if rm.cleared {
                    Color::rgba(72, 178, 138, 210)
                } else if tower.active_combat_room == Some(rm.id) {
                    Color::rgba(255, 166, 62, 245)
                } else {
                    Color::rgba(238, 126, 48, 225)
                }
            }
            RoomKind::ServerRack => {
                if rm.cleared {
                    Color::rgba(72, 178, 138, 210)
                } else if tower.active_combat_room == Some(rm.id) {
                    Color::rgba(242, 118, 72, 235)
                } else {
                    Color::rgba(58, 198, 232, 215)
                }
            }
            RoomKind::BreakLounge => Color::rgba(92, 224, 152, 225),
            RoomKind::CombatPantry | RoomKind::CombatMeeting | RoomKind::CombatCubicles => {
                if rm.cleared {
                    Color::rgba(72, 178, 138, 210)
                } else if tower.active_combat_room == Some(rm.id) {
                    Color::rgba(242, 118, 72, 235)
                } else {
                    Color::rgba(92, 98, 134, 200)
                }
            }
        };
        if rm.id != tower.current_room {
            room_fill.a = 132;
        }
        let inset = if canvas.full {
            Fixed::from_int(2)
        } else {
            Fixed::ONE
        };
        let box_rect = Rect::new(
            (rx + inset).round(),
            (ry + inset).round(),
            (rw - inset * 2).round().max(Fixed::from_int(2)),
            (rh - inset * 2).round().max(Fixed::from_int(2)),
        );
        fill(&mut *paint, transform, box_rect, room_fill, Fixed::ZERO);
        // Crisp bright pixel-square border around the player's current room!
        if rm.id == tower.current_room {
            let rim = Color::rgba(232, 248, 255, 245);
            let t = if canvas.full {
                Fixed::from_int(2)
            } else {
                Fixed::ONE
            };
            fill(
                &mut *paint,
                transform,
                Rect::new(box_rect.x, box_rect.y, box_rect.w, t),
                rim,
                Fixed::ZERO,
            );
            fill(
                &mut *paint,
                transform,
                Rect::new(box_rect.x, box_rect.y + box_rect.h - t, box_rect.w, t),
                rim,
                Fixed::ZERO,
            );
            fill(
                &mut *paint,
                transform,
                Rect::new(box_rect.x, box_rect.y, t, box_rect.h),
                rim,
                Fixed::ZERO,
            );
            fill(
                &mut *paint,
                transform,
                Rect::new(box_rect.x + box_rect.w - t, box_rect.y, t, box_rect.h),
                rim,
                Fixed::ZERO,
            );
        } else {
            // Subtle dark pixel outline separating adjacent discovered rooms.
            let dim_rim = Color::rgba(8, 10, 20, 165);
            fill(
                &mut *paint,
                transform,
                Rect::new(box_rect.x, box_rect.y, box_rect.w, Fixed::ONE),
                dim_rim,
                Fixed::ZERO,
            );
            fill(
                &mut *paint,
                transform,
                Rect::new(
                    box_rect.x,
                    box_rect.y + box_rect.h - Fixed::ONE,
                    box_rect.w,
                    Fixed::ONE,
                ),
                dim_rim,
                Fixed::ZERO,
            );
        }
    }

    let signals = game.sim.door_signals();
    // Crisp doorway connectors on the full schematic (and key vault/laser gates on corner map)
    // so multi-branch loops and shortcuts read immediately!
    let pip = if canvas.full {
        (cell * Fixed::from_ratio(95, 100)).max(Fixed::from_int(3))
    } else {
        (cell * Fixed::from_ratio(80, 100)).max(Fixed::from_int(2))
    };
    for r in (min_r.max(0) as usize)..(max_r.min(TOWER_ROWS as i32) as usize) {
        for c in (min_c.max(0) as usize)..(max_c.min(TOWER_COLS as i32) as usize) {
            let tk = tower.tile(c, r);
            if matches!(tk, TileKind::Void | TileKind::WallSolid) {
                continue;
            }
            let Some(owner) = tower
                .rooms
                .iter()
                .find(|rm| rm.discovered && rm.contains_tile(c, r))
            else {
                continue;
            };
            let color = match tk {
                tk if tk.is_structure() && canvas.full => match tk {
                    TileKind::Pillar | TileKind::Bulkhead => Color::rgb(231, 145, 62),
                    TileKind::Gap => Color::rgb(6, 10, 21),
                    TileKind::Plinth => Color::rgb(153, 163, 195),
                    _ => Color::rgb(119, 234, 252),
                },
                TileKind::DoorOpen if canvas.full || owner.id == tower.current_room => {
                    Color::rgba(202, 236, 255, 215)
                }
                TileKind::WallCracked if tower.survey.secret_hint => Color::rgb(218, 152, 255),
                TileKind::Floor if owner.rim(c, r) && tower.secret_breached => {
                    Color::rgb(187, 133, 242)
                }
                TileKind::DoorVault => Color::rgba(255, 210, 74, 240),
                TileKind::DoorLaser => Color::rgba(248, 84, 92, 245),
                _ => continue,
            };
            let dx = map_x(c as i32) + (cell - pip) / 2;
            let dy = map_y(r as i32 + 1) + (cell - pip) / 2;
            fill(
                &mut *paint,
                transform,
                Rect::new(dx, dy, pip, pip),
                color,
                Fixed::ZERO,
            );
            if owner.id == tower.current_room
                && let Some(next) = tower.door_neighbor(*owner, c, r)
            {
                // Separate stripes allow a dangerous hop to indicate both
                // destinations without revealing anything beyond the door.
                let stripe = (pip / 3).max(Fixed::from_int(2));
                for (i, (on, col)) in [
                    (signals.vault == Some(next), Color::rgb(255, 198, 52)),
                    (signals.lift == Some(next), Color::rgb(71, 235, 255)),
                    (signals.danger & (1 << next) != 0, Color::rgb(255, 62, 84)),
                ]
                .into_iter()
                .enumerate()
                {
                    if on {
                        fill(
                            &mut *paint,
                            transform,
                            Rect::new(
                                dx - stripe / 2,
                                dy + stripe * i as i32,
                                pip + stripe,
                                stripe,
                            ),
                            col,
                            Fixed::ZERO,
                        );
                    }
                }
            }
        }
    }

    // Elevator golden pixel-square beacon once Boss is cleared (zero rounded dots!).
    if tower.elevator_ready && tower.rooms[6].discovered {
        let (ec, er) = crate::sim::TowerState::world_to_tile(tower.elevator_x, tower.elevator_y);
        let ex = (map_x(ec as i32) + cell / 2).round();
        let ey = (map_y(er as i32 + 1) + cell / 2).round();
        let sz = if canvas.full {
            Fixed::from_int(10)
        } else {
            Fixed::from_int(6)
        };
        fill(
            &mut *paint,
            transform,
            Rect::new(
                ex - sz / 2 - Fixed::ONE,
                ey - sz / 2 - Fixed::ONE,
                sz + Fixed::from_int(2),
                sz + Fixed::from_int(2),
            ),
            Color::rgba(8, 9, 18, 240),
            Fixed::ZERO,
        );
        fill(
            &mut *paint,
            transform,
            Rect::new(ex - sz / 2, ey - sz / 2, sz, sz),
            Color::rgba(255, 214, 72, 255),
            Fixed::ZERO,
        );
        fill(
            &mut *paint,
            transform,
            Rect::new(
                ex - Fixed::ONE,
                ey - Fixed::ONE,
                Fixed::from_int(2),
                Fixed::from_int(2),
            ),
            Color::rgb(255, 252, 224),
            Fixed::ZERO,
        );
    }

    // Crisp pixel-square cyan player marker with obsidian outline & bright center pip.
    let (pc, pr) = crate::sim::TowerState::world_to_tile(game.sim.player.x, game.sim.player.y);
    let px = (map_x(pc as i32) + cell / 2).round();
    let py = (map_y(pr as i32 + 1) + cell / 2).round();
    let dot = if canvas.full {
        Fixed::from_int(10)
    } else {
        Fixed::from_int(6)
    };
    fill(
        &mut *paint,
        transform,
        Rect::new(
            px - dot / 2 - Fixed::ONE,
            py - dot / 2 - Fixed::ONE,
            dot + Fixed::from_int(2),
            dot + Fixed::from_int(2),
        ),
        Color::rgba(8, 9, 18, 245),
        Fixed::ZERO,
    );
    fill(
        &mut *paint,
        transform,
        Rect::new(px - dot / 2, py - dot / 2, dot, dot),
        Color::rgba(78, 236, 255, 255),
        Fixed::ZERO,
    );
    fill(
        &mut *paint,
        transform,
        Rect::new(
            px - Fixed::ONE,
            py - Fixed::ONE,
            Fixed::from_int(2),
            Fixed::from_int(2),
        ),
        Color::rgb(240, 254, 255),
        Fixed::ZERO,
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

fn shallow_map(game: &crate::model::GameHandle) -> bool {
    let area = crate::ui::safe_area::current();
    game.input_mode() == crate::input::InputMode::Touch
        && area.short_landscape()
        && !area.map_beside_timer()
}

/// Compact top-right minimap card (visible only in Tower of Crunch combat).
/// Tap or press `M` to expand the full-floor blueprint schematic.
#[compose]
pub fn tower_minimap(game: model!(Game), beside_status: bool) -> Entity {
    ui! {
        View (
            visible: ${
                game.hud().tower_active && game.hud().phase == Phase::Arena
                    && beside_status
                        == (game.input_mode() == crate::input::InputMode::Touch
                            && crate::ui::safe_area::current().map_beside_timer())
            },
            direction: ${
                if shallow_map(&game) {
                    mirui::ui::layout::FlexDirection::Row
                } else {
                    mirui::ui::layout::FlexDirection::Column
                }
            },
            width: @width { Dimension::px(pick(width, 82, 124)) },
            padding: Padding::px(4),
            row_gap: 2,
            column_gap: 2,
            align: AlignItems::Stretch
        ) [
            Surface {
                skin: Skin::Plate,
                accent: ColorToken::Secondary,
            },
            SurfaceTrim {
                accent_edge: Some(true),
                ..Default::default()
            },
            InteractionFeedback,
        ] {
            Row (
                width: ${ if shallow_map(&game) { Dimension::Auto } else { Dimension::FULL } },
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
                View (visible: @width { !is_compact(width) }) {
                    prompt_cap (game.clone(), PROMPT_MAP)
                }
            }
            View (
                width: ${ if shallow_map(&game) { Dimension::Auto } else { Dimension::FULL } },
                grow: 1,
                height: ${
                    Dimension::px(
                        if shallow_map(&game) {
                            36
                        } else {
                            pick(
                                Fixed::from_int(crate::ui::safe_area::current().content_width()),
                                48,
                                76,
                            )
                        },
                    )
                }
            ) [
                MinimapCanvas {
                    game: game.clone(),
                    full: false,
                },
                IgnoreHitTest,
            ]
        } on Tap { game.toggle_full_map(); }
    }
}

/// Centered full-floor blueprint modal toggled via `M` or tapping the minimap.
#[compose]
pub fn full_floor_map(game: model!(Game)) -> Entity {
    ui! {
        View (
            visible: ${
                game.screen() == Screen::Arena && game.hud().tower_active && game.full_map_open()
                    && game.hud().phase == Phase::Arena
            },
            position: Position::Absolute,
            top: 0,
            left: 0,
            width: Dimension::FULL,
            height: Dimension::FULL,
            bg_color: DIM,
            container: true
        ) {
            minimap_content (game.clone())
        } on Tap { game.toggle_full_map(); }
    }
}

#[compose]
fn minimap_content(game: model!(Game)) -> Entity {
    ui! {
        Column (
            position: Position::Absolute,
            top: ${ crate::ui::safe_area::current().top },
            left: ${ crate::ui::safe_area::current().left },
            width: ${ crate::ui::safe_area::current().width() },
            height: ${ crate::ui::safe_area::current().height() },
            align: AlignItems::Center,
            justify: JustifyContent::Center,
            padding: @width { pad(width, theme::GAP_SM, theme::GAP_LG) },
            container: true
        ) {
            Column (
                width: @width { pick(width, Dimension::FULL, Dimension::px(540)) },
                padding: @width { pad(width, theme::GAP_SM, theme::GAP_MD) },
                row_gap: theme::GAP_SM,
                column_gap: theme::GAP_SM,
                align: AlignItems::Center
            ) [
                Surface {
                    skin: Skin::Panel,
                    accent: ColorToken::Secondary,
                },
            ] {
                Row (
                    width: Dimension::FULL,
                    justify: JustifyContent::SpaceBetween,
                    align: AlignItems::Center
                ) {
                    Text (
                        style: TITLE,
                        font_size: @width { pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE) },
                        height: @width { Dimension::px(line_box(pick(width, theme::TEXT_BODY, theme::TEXT_HEADLINE))) },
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
                    // Reserve the complete legend inside the safe area even
                    // on short landscape layouts with a home indicator.
                    height: ${
                        Dimension::px(
                            (crate::ui::safe_area::current().content_height()
                                - pick(
                                    Fixed::from_int(crate::ui::safe_area::current().content_width()),
                                    142,
                                    180,
                                ))
                                .clamp(64, 320),
                        )
                    }
                ) [
                    MinimapCanvas {
                        game: game.clone(),
                        full: true,
                    },
                    IgnoreHitTest,
                ]
                Text (
                    width: Dimension::FULL,
                    paragraph: mirui::ui::widgets::ParagraphStyle::new()
                        .with_align(mirui::ui::widgets::TextAlign::Center),
                    font_size: theme::TEXT_CAPTION,
                    text: ${ i18n::MAP_LEGEND }
                )
                Text (
                    width: Dimension::FULL,
                    paragraph: mirui::ui::widgets::ParagraphStyle::new()
                        .with_align(mirui::ui::widgets::TextAlign::Center),
                    font_size: theme::TEXT_CAPTION,
                    text_color: ColorToken::Tertiary,
                    text: ${
                        if crate::ui::safe_area::current().content_width() < 500 {
                            i18n::MAP_TERRAIN_SMALL
                        } else {
                            i18n::MAP_TERRAIN
                        }
                    }
                )
                Text (
                    style: CAPTION,
                    font_size: theme::TEXT_CAPTION,
                    height: Dimension::px(line_box(theme::TEXT_CAPTION)),
                    text_color: ColorToken::OnSurfaceVariant,
                    text: ${
                        match game.input_mode() {
                            crate::input::InputMode::Touch => {
                                mirui::core::i18n::Phrase::new(
                                    "Tap anywhere to close",
                                    "轻触任意处关闭地图",
                                )
                            }
                            crate::input::InputMode::Gamepad => i18n::MAP_HINT_PAD,
                            crate::input::InputMode::Keyboard => i18n::MAP_HINT,
                        }
                    }
                )
            }
        }
    }
}
