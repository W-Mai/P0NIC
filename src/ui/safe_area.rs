//! Safe bounds for controls in logical canvas coordinates. Neither the
//! camera nor the renderer uses this rectangle as its viewport.
use mirui::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafeArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    w: i32,
    h: i32,
}

thread_local! {
    static AREA: Signal<SafeArea> = Signal::new(SafeArea::new((1280, 720), [0; 4]));
    static LAST_HOST_INSETS: std::cell::Cell<SafeAreaInsets> = const { std::cell::Cell::new(SafeAreaInsets {
        top: Fixed::ZERO,
        right: Fixed::ZERO,
        bottom: Fixed::ZERO,
        left: Fixed::ZERO,
    }) };
}

pub(crate) fn current() -> SafeArea {
    AREA.with(Signal::get)
}

/// Reactive shorthand for [`SafeArea::inset_style`] on [`current()`].
pub(crate) fn inset_style() -> StylePreset {
    current().inset_style()
}

/// Sync host-reported `SafeAreaInsets` from `mirui` into the reactive `SafeArea`
/// signal, merging any native Android edge-to-edge `WindowInsets` on Android.
/// When host insets stay zero on desktop/headless, preserves synthetic test insets.
pub(crate) fn sync_from_host(logical: (u16, u16), insets: SafeAreaInsets) {
    if logical.0 == 0 || logical.1 == 0 {
        return;
    }
    #[cfg(all(feature = "mobile", any(target_os = "android", target_os = "ios")))]
    let android_edges = crate::mobile::android_logical_edges(logical);
    #[cfg(not(all(feature = "mobile", any(target_os = "android", target_os = "ios"))))]
    let android_edges = [0i32; 4];

    let max_v = i32::from(logical.1) / 4;
    let max_h = i32::from(logical.0) / 4;
    let mirui_edges = [
        insets.top.ceil().to_int(),
        insets.right.ceil().to_int(),
        insets.bottom.ceil().to_int(),
        insets.left.ceil().to_int(),
    ];
    let edges = [
        mirui_edges[0].max(android_edges[0]).clamp(0, max_v),
        mirui_edges[1].max(android_edges[1]).clamp(0, max_h),
        mirui_edges[2].max(android_edges[2]).clamp(0, max_v),
        mirui_edges[3].max(android_edges[3]).clamp(0, max_h),
    ];
    let prev = LAST_HOST_INSETS.with(|slot| slot.replace(insets));
    if edges != [0; 4] || insets != prev {
        publish(logical, edges);
    }
}

pub fn publish(size: (u16, u16), edges: [i32; 4]) {
    let next = SafeArea::new(size, edges);
    AREA.with(|area| {
        if area.get_untracked() != next {
            area.set(next);
        }
    });
}

/// Update the logical viewport size while preserving any safe-area insets
/// published for the current dimensions.
pub(crate) fn publish_viewport(size: (u16, u16)) {
    AREA.with(|area| {
        let cur = area.get_untracked();
        let cur_size = (
            (cur.w + cur.left + cur.right).clamp(1, i32::from(u16::MAX)) as u16,
            (cur.h + cur.top + cur.bottom).clamp(1, i32::from(u16::MAX)) as u16,
        );
        if cur_size != size {
            #[cfg(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))]
            let edges = {
                let max_v = i32::from(size.1) / 4;
                let max_h = i32::from(size.0) / 4;
                [
                    cur.top.clamp(0, max_v),
                    cur.right.clamp(0, max_h),
                    cur.bottom.clamp(0, max_v),
                    cur.left.clamp(0, max_h),
                ]
            };
            #[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
            let edges = [0; 4];
            area.set(SafeArea::new(size, edges));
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
        self.h < 420 && self.w > self.h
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

    pub(crate) fn viewport_width(self) -> i32 {
        self.w + self.left + self.right
    }

    pub(crate) fn viewport_height(self) -> i32 {
        self.h + self.top + self.bottom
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

    /// Absolute-positioned box matching this safe area (`top`, `left`, `width`, `height`).
    ///
    /// Apply via `style: ${ safe_area::inset_style() }` on a `View` or `Column`
    /// (with `container: true` when children use `@width`) to replace repeated
    /// `position`/`top`/`left`/`width`/`height` boilerplate with one reactive binding.
    pub fn inset_style(self) -> StylePreset {
        style! {
            position: Position::Absolute,
            top: Dimension::px(self.top),
            left: Dimension::px(self.left),
            width: self.width(),
            height: self.height(),
        }
    }

    /// Safe-area edge insets as a [`Padding`] for full-screen flex containers.
    pub const fn padding(self) -> Padding {
        self.padding_hv(0, 0)
    }

    /// Safe-area edge insets plus `extra` logical pixels on every side.
    pub const fn padding_with(self, extra: i32) -> Padding {
        self.padding_hv(extra, extra)
    }

    /// Safe-area edge insets plus `horizontal` (`left`/`right`) and `vertical` (`top`/`bottom`)
    /// logical pixels.
    pub const fn padding_hv(self, horizontal: i32, vertical: i32) -> Padding {
        Padding {
            top: Dimension::px(self.top + vertical),
            right: Dimension::px(self.right + horizontal),
            bottom: Dimension::px(self.bottom + vertical),
            left: Dimension::px(self.left + horizontal),
        }
    }
}

/// Round inward to keep even the outermost UI pixel clear of the cutout.
/// Use CSS-to-logical ratios, independent of DPR and dynamic render scale.
#[cfg(any(target_os = "android", target_os = "ios", test))]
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

    #[test]
    fn android_cutout_and_landscape_classification() {
        // 1080×2400 portrait phone -> 374×831 logical with punch-hole + gesture bar.
        let portrait_edges = logical_edges((1080, 2400), (374, 831), [108, 0, 84, 0]);
        assert_eq!(portrait_edges, [38, 0, 30, 0]);
        let portrait = SafeArea::new((374, 831), portrait_edges);
        assert!(portrait.portrait());
        assert!(!portrait.short_landscape());
        assert_eq!(portrait.content_width(), 374);
        assert_eq!(portrait.content_height(), 763);

        // 2400×1080 landscape phone -> 831×374 logical with left cutout + bottom pill.
        let land_edges = logical_edges((2400, 1080), (831, 374), [0, 40, 67, 108]);
        assert_eq!(land_edges, [0, 14, 24, 38]);
        let landscape = SafeArea::new((831, 374), land_edges);
        assert!(!landscape.portrait());
        assert!(landscape.short_landscape());
        assert!(landscape.map_beside_timer());
        assert_eq!(landscape.content_width(), 779);
        assert_eq!(landscape.content_height(), 350);

        // Desktop 1280×720 and 960×540 stay non-short.
        assert!(!SafeArea::new((1280, 720), [0; 4]).short_landscape());
        assert!(!SafeArea::new((960, 540), [0; 4]).short_landscape());
    }

    #[test]
    fn inset_style_and_padding_helpers_match_safe_edges() {
        let zero = SafeArea::new((1280, 720), [0; 4]);
        assert_eq!(zero.padding(), Padding::px(0));
        assert_eq!(zero.padding_with(12), Padding::px(12));
        assert_eq!(zero.padding_hv(16, 8), Padding::hv_px(16, 8));
        assert_eq!(
            zero.inset_style(),
            style! {
                position: Position::Absolute,
                top: Dimension::px(0),
                left: Dimension::px(0),
                width: Dimension::FULL,
                height: Dimension::FULL,
            }
        );

        let cutout = SafeArea::new((710, 369), [20, 12, 16, 60]);
        assert_eq!(
            cutout.padding(),
            Padding {
                top: Dimension::px(20),
                right: Dimension::px(12),
                bottom: Dimension::px(16),
                left: Dimension::px(60),
            }
        );
        assert_eq!(
            cutout.padding_with(8),
            Padding {
                top: Dimension::px(28),
                right: Dimension::px(20),
                bottom: Dimension::px(24),
                left: Dimension::px(68),
            }
        );
        assert_eq!(
            cutout.padding_hv(10, 4),
            Padding {
                top: Dimension::px(24),
                right: Dimension::px(22),
                bottom: Dimension::px(20),
                left: Dimension::px(70),
            }
        );
        assert_eq!(
            cutout.inset_style(),
            style! {
                position: Position::Absolute,
                top: Dimension::px(20),
                left: Dimension::px(60),
                width: Dimension::px(638),
                height: Dimension::px(333),
            }
        );
    }
}
