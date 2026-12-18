//! Reuse only the unlit material pass when the camera is stationary. In
//! particular, a player can move inside the follow zone without moving the
//! floor. Light sources, mirages, shock waves and glitches still run on a
//! fresh copy every frame.
use std::{cell::RefCell, ops::Range};

use mirui::prelude::*;
use mirui::render::texture::{ColorFormat, Texture};
use mirui_sprite_stack::Camera;

use crate::sim::TOWER_CELLS;
use crate::view::arena::{optics::OpticsField, paint::ArenaPainter};

type Map = [u8; TOWER_CELLS];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Material {
    Classic {
        bounds: [i32; 2],
        slabs: [(i32, i32, i32); 2],
        void: Color,
        edge: Color,
        act: u8,
        zones_hash: u64,
    },
    Tower {
        floor: u8,
        glitch: usize,
    },
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct View {
    pub cam: Camera,
    pub pixels: [u16; 2],
    pub material: Material,
}

#[derive(Default)]
struct Layers {
    key: Option<View>,
    tiles: Vec<u8>,
    room_shading: Vec<u8>,
    base: Vec<u8>,
    lit: Vec<u8>,
    rows: Range<usize>,
}

thread_local! {
    static FLOOR: RefCell<Layers> = RefCell::new(Layers::default());
}

impl Layers {
    fn update(
        &mut self,
        key: View,
        (tiles, shading): (&[u8], &[u8]),
        cast: impl FnOnce(&mut [u8]) -> Range<usize>,
    ) {
        if self.key == Some(key) && self.tiles == tiles && self.room_shading == shading {
            return;
        }
        let [w, h] = key.pixels.map(usize::from);
        self.base.resize(w * h * 4, 0);
        self.rows = cast(&mut self.base);
        self.key = Some(key);
        self.tiles.clear();
        self.tiles.extend_from_slice(tiles);
        self.room_shading.clear();
        self.room_shading.extend_from_slice(shading);
    }

    fn light(&mut self, optics: Option<&OpticsField>, w: usize, h: usize) -> &[u8] {
        let rows = self.rows.start * w * 4..self.rows.end * w * 4;
        if let Some(field) = optics.filter(|f| !f.is_noop()) {
            self.lit.resize(self.base.len(), 0);
            self.lit[rows.clone()].copy_from_slice(&self.base[rows.clone()]);
            field.apply_to_buffer(&mut self.lit, w, h, self.rows.start, self.rows.end);
            &self.lit[rows]
        } else {
            &self.base[rows]
        }
    }
}

impl View {
    pub fn paint(
        self,
        p: &mut ArenaPainter<'_, '_>,
        placement: (Point, Fixed, Fixed),
        map: Option<(&Map, &[u8])>,
        optics: Option<&OpticsField>,
        cast: impl FnOnce(&mut [u8]) -> Range<usize>,
    ) {
        FLOOR.with_borrow_mut(|layers| {
            let cells: (&[u8], &[u8]) = match map {
                Some((tiles, shading)) => (tiles, shading),
                None => (&[], &[]),
            };
            layers.update(self, cells, cast);
            if layers.rows.is_empty() {
                return;
            }
            let (origin, sx, sy) = placement;
            let [w, h] = self.pixels;
            let height = layers.rows.len() as u16;
            let dest = Rect::new(
                origin.x,
                origin.y + Fixed::from_int(layers.rows.start as i32) * sy,
                Fixed::from(w) * sx,
                Fixed::from(height) * sy,
            );
            let data = layers.light(optics, usize::from(w), usize::from(h));
            if let Ok(tex) = Texture::from_ref(data, w, height, ColorFormat::RGBA8888) {
                p.blit(dest, &tex);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_matching_unlit_terrain_is_reused() {
        let mut layers = Layers::default();
        let mut view = View {
            cam: crate::view::arena::camera::camera([Fixed::ZERO; 3]),
            pixels: [16, 8],
            material: Material::Tower {
                floor: 6,
                glitch: 0,
            },
        };
        let mut tiles = [1, 2, 3];
        let mut shading = [1, 4, 5];
        let mut calls = 0;
        let mut cast = |buf: &mut [u8]| {
            calls += 1;
            buf.fill(255);
            0..8
        };
        layers.update(view, (&tiles, &shading), &mut cast);
        let mut field = OpticsField::empty();
        field.vignette = true;
        assert!(layers.light(Some(&field), 16, 8).iter().any(|&v| v != 255));
        layers.update(view, (&tiles, &shading), &mut cast);
        assert!(layers.light(None, 16, 8).iter().all(|&v| v == 255));
        tiles[0] = 3;
        layers.update(view, (&tiles, &shading), &mut cast);
        shading[0] = 6;
        layers.update(view, (&tiles, &shading), &mut cast);
        view.cam.center[0] += Fixed::from_bits(1);
        layers.update(view, (&tiles, &shading), &mut cast);
        view.material = Material::Tower {
            floor: 6,
            glitch: 1,
        };
        layers.update(view, (&tiles, &shading), &mut cast);
        view.pixels = [20, 8];
        layers.update(view, (&tiles, &shading), &mut cast);
        assert_eq!(calls, 6);
    }
}
