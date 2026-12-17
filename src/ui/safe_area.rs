//! Safe bounds for controls in logical canvas coordinates. Neither the
//! camera nor the renderer uses this rectangle as its viewport.
use mirui::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SafeArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    w: i32,
    h: i32,
}

thread_local! {
    static AREA: Signal<SafeArea> = Signal::new(SafeArea::new((1280, 720), [0; 4]));
}

pub(crate) fn current() -> SafeArea {
    AREA.with(Signal::get)
}

pub(crate) fn publish(size: (u16, u16), edges: [i32; 4]) {
    let next = SafeArea::new(size, edges);
    AREA.with(|area| {
        if area.get_untracked() != next {
            area.set(next);
        }
    });
}

impl SafeArea {
    fn new((w, h): (u16, u16), [top, right, bottom, left]: [i32; 4]) -> Self {
        let (w, h) = (i32::from(w), i32::from(h));
        Self {
            top,
            right,
            bottom,
            left,
            w: (w - left - right).max(1),
            h: (h - top - bottom).max(1),
        }
    }

    pub fn short_landscape(self) -> bool {
        self.h < 326 && self.w > self.h
    }

    /// Tall portrait mobile viewport (e.g. `390×844` / `400×866`), distinct from
    /// wide desktop and `400×225` / landscape compact layouts.
    pub fn portrait(self) -> bool {
        self.w < 560 && self.h >= 480 && self.h > self.w
    }

    /// Leave room for vitals, the floor or boss strip, and the timer.
    /// Narrower touch screens use a shallow map below the timer instead.
    pub fn map_beside_timer(self) -> bool {
        self.short_landscape() && self.w >= 540
    }

    pub fn width(self) -> Dimension {
        if self.left + self.right == 0 {
            Dimension::FULL
        } else {
            Dimension::px(self.w)
        }
    }

    pub(crate) fn content_height(self) -> i32 {
        self.h
    }

    pub(crate) fn content_width(self) -> i32 {
        self.w
    }

    pub fn height(self) -> Dimension {
        if self.top + self.bottom == 0 {
            Dimension::FULL
        } else {
            Dimension::px(self.h)
        }
    }
}

/// Round inward to keep even the outermost UI pixel clear of the cutout.
/// Use CSS-to-logical ratios, independent of DPR and dynamic render scale.
#[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios", test))]
pub(crate) fn logical_edges(css: (u16, u16), logical: (u16, u16), edges: [i32; 4]) -> [i32; 4] {
    let scale = |edge: i32, extent: u16, size: u16| {
        let n = edge.clamp(0, i32::from(extent)) as u32 * u32::from(size);
        n.div_ceil(u32::from(extent.max(1))) as i32
    };
    let [top, right, bottom, left] = edges;
    [
        scale(top, css.1, logical.1),
        scale(right, css.0, logical.0),
        scale(bottom, css.1, logical.1),
        scale(left, css.0, logical.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asymmetric_insets_move_controls_without_moving_the_viewport() {
        let size = (640, 294);
        let phone = |edges| SafeArea::new(size, logical_edges((874, 402), size, edges));
        let left = phone([0, 0, 21, 62]);
        let right = phone([0, 62, 21, 0]);
        assert_eq!((left.left, left.right, left.bottom), (46, 0, 16));
        assert_eq!(left.width(), Dimension::px(594));
        assert_eq!(left.height(), Dimension::px(278));
        assert_eq!(right.width(), left.width());
        assert_eq!((right.left, right.right), (0, 46));
        assert_eq!(phone([0; 4]).width(), Dimension::FULL);
        assert_eq!(
            logical_edges((402, 874), (360, 783), [62, 0, 34, 0]),
            [56, 0, 31, 0]
        );
    }
}
