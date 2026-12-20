//! Pure deck geometry for split-screen slots.
//!
//! Coordinates are integer pixels with origin at the top-left of the primary display.
//! Slot order is the active player order (presentation/runtime ordering), never saved identity.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutChoice {
    /// Two players top/bottom (or the 2x2 grid when Automatic is chosen for four).
    TopBottom,
    /// Two players left/right.
    LeftRight,
    /// Resolve to the verified layout for the active player count.
    Automatic,
}

impl LayoutChoice {
    pub fn label(self) -> &'static str {
        match self {
            LayoutChoice::TopBottom => "Top / bottom",
            LayoutChoice::LeftRight => "Left / right",
            LayoutChoice::Automatic => "Automatic",
        }
    }

    /// Whether this explicit choice is offered for `slots` active players in this milestone.
    /// Three-player explicit layouts are not verified on hardware yet (M7).
    pub fn support(self, slots: usize) -> Result<(), &'static str> {
        match (slots, self) {
            (0 | 1, _) => Ok(()),
            (2, _) => Ok(()),
            (3, LayoutChoice::Automatic) => Ok(()),
            (3, _) => Err("3-player specific layouts are not verified yet; use Automatic"),
            (4, LayoutChoice::Automatic) => Ok(()),
            (4, _) => Err("4-player layout uses Automatic (2x2 grid)"),
            (_, _) => Err("More than 4 local players is not supported in this milestone"),
        }
    }

    /// Resolve Automatic to a concrete geometry and return the concrete choice name.
    pub fn resolve(self, slots: usize) -> LayoutChoice {
        match (slots, self) {
            (3, LayoutChoice::Automatic) => LayoutChoice::Automatic,
            (4, LayoutChoice::Automatic) => LayoutChoice::Automatic,
            (3, _) | (4, _) => LayoutChoice::Automatic,
            _ => match (slots, self) {
                (2, LayoutChoice::Automatic) => LayoutChoice::TopBottom,
                (_, LayoutChoice::TopBottom) => LayoutChoice::TopBottom,
                (_, LayoutChoice::LeftRight) => LayoutChoice::LeftRight,
                (_, LayoutChoice::Automatic) => LayoutChoice::TopBottom,
            },
        }
    }
}

/// Fit a fixed source canvas into an available preview area while preserving aspect ratio.
/// Coordinates are in logical points; the transform is display-only and never changes domain
/// geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewFit {
    pub scale: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub width: f32,
    pub height: f32,
}

impl PreviewFit {
    pub fn fit(source_w: u32, source_h: u32, available_w: f32, available_h: f32) -> Self {
        if source_w == 0
            || source_h == 0
            || !available_w.is_finite()
            || !available_h.is_finite()
            || available_w <= 0.0
            || available_h <= 0.0
        {
            return Self {
                scale: 0.0,
                origin_x: 0.0,
                origin_y: 0.0,
                width: 0.0,
                height: 0.0,
            };
        }
        let sw = source_w as f32;
        let sh = source_h as f32;
        let scale = (available_w / sw).min(available_h / sh);
        let width = sw * scale;
        let height = sh * scale;
        Self {
            scale,
            origin_x: (available_w - width) / 2.0,
            origin_y: (available_h - height) / 2.0,
            width,
            height,
        }
    }

    /// Map one domain slot rectangle into preview space, preserving shared edges.
    pub fn map_rect(&self, rect: SlotRect) -> PreviewRect {
        let x = self.origin_x + rect.x as f32 * self.scale;
        let y = self.origin_y + rect.y as f32 * self.scale;
        let right = self.origin_x + (rect.x + rect.w) as f32 * self.scale;
        let bottom = self.origin_y + (rect.y + rect.h) as f32 * self.scale;
        PreviewRect {
            x,
            y,
            w: (right - x).max(0.0),
            h: (bottom - y).max(0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl PreviewRect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl SlotRect {
    pub fn right(self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(self) -> i32 {
        self.y + self.h
    }

    pub fn area(self) -> i64 {
        i64::from(self.w) * i64::from(self.h)
    }
}

/// Divide `total` into `parts` deterministic non-negative pieces. Earlier slots get the extra
/// pixels, so odd widths/heights always sum exactly to the screen and cover it without overlap.
pub fn split_pixels(total: i32, parts: usize) -> Vec<i32> {
    if parts == 0 {
        return Vec::new();
    }
    let total = total.max(0);
    let base = total / parts as i32;
    let extra = total % parts as i32;
    (0..parts)
        .map(|i| base + i32::from((i as i32) < extra))
        .collect()
}

/// Compute non-overlapping, exact-coverage slot rectangles for `screen` and `slots` active
/// players. An empty player list returns no rectangles.
pub fn compute_layout(
    screen_w: u32,
    screen_h: u32,
    slots: usize,
    choice: LayoutChoice,
) -> Vec<SlotRect> {
    let w = screen_w as i32;
    let h = screen_h as i32;
    if slots == 0 {
        return Vec::new();
    }
    if slots == 1 {
        return vec![SlotRect { x: 0, y: 0, w, h }];
    }
    let resolved = choice.resolve(slots);
    match (slots, resolved) {
        (2, LayoutChoice::LeftRight) => {
            let widths = split_pixels(w, 2);
            let mut x = 0;
            widths
                .into_iter()
                .map(|cw| {
                    let rect = SlotRect { x, y: 0, w: cw, h };
                    x += cw;
                    rect
                })
                .collect()
        }
        (2, LayoutChoice::TopBottom) => {
            let heights = split_pixels(h, 2);
            let mut y = 0;
            heights
                .into_iter()
                .map(|ch| {
                    let rect = SlotRect { x: 0, y, w, h: ch };
                    y += ch;
                    rect
                })
                .collect()
        }
        (3, _) => {
            // Automatic 3-player layout: one large panel on the left, two stacked on the right.
            // Pending hardware validation in M7.
            let halves = split_pixels(w, 2);
            let left_w = halves[0];
            let right_w = halves[1];
            let heights = split_pixels(h, 2);
            vec![
                SlotRect {
                    x: 0,
                    y: 0,
                    w: left_w,
                    h,
                },
                SlotRect {
                    x: left_w,
                    y: 0,
                    w: right_w,
                    h: heights[0],
                },
                SlotRect {
                    x: left_w,
                    y: heights[0],
                    w: right_w,
                    h: heights[1],
                },
            ]
        }
        (4, _) => {
            // 2x2 grid, column-major? Player order is left-to-right then top-to-bottom:
            // 0 top-left, 1 top-right, 2 bottom-left, 3 bottom-right.
            let cols = split_pixels(w, 2);
            let rows = split_pixels(h, 2);
            let xs = [0, cols[0]];
            let ys = [0, rows[0]];
            let mut out = Vec::with_capacity(4);
            for row in 0..2 {
                for col in 0..2 {
                    out.push(SlotRect {
                        x: xs[col],
                        y: ys[row],
                        w: cols[col],
                        h: rows[row],
                    });
                }
            }
            out
        }
        _ => vec![SlotRect { x: 0, y: 0, w, h }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(screen_w: u32, screen_h: u32, rects: &[SlotRect]) -> (i32, i32) {
        let right = rects.iter().map(|r| r.right()).max().unwrap_or(0);
        let bottom = rects.iter().map(|r| r.bottom()).max().unwrap_or(0);
        assert!(rects.iter().all(|r| r.x >= 0 && r.y >= 0));
        assert!(right <= screen_w as i32, "right {right} > {screen_w}");
        assert!(bottom <= screen_h as i32, "bottom {bottom} > {screen_h}");
        (right, bottom)
    }

    fn assert_no_overlap(rects: &[SlotRect]) {
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                let overlap_x = a.x < b.right() && b.x < a.right();
                let overlap_y = a.y < b.bottom() && b.y < a.bottom();
                assert!(!(overlap_x && overlap_y), "overlap: {a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn deck_resolutions_match_runtime_document() {
        let top = compute_layout(1280, 800, 2, LayoutChoice::TopBottom);
        assert_eq!(
            top,
            [
                SlotRect {
                    x: 0,
                    y: 0,
                    w: 1280,
                    h: 400
                },
                SlotRect {
                    x: 0,
                    y: 400,
                    w: 1280,
                    h: 400
                },
            ]
        );
        let side = compute_layout(1280, 800, 2, LayoutChoice::LeftRight);
        assert_eq!(
            side,
            [
                SlotRect {
                    x: 0,
                    y: 0,
                    w: 640,
                    h: 800
                },
                SlotRect {
                    x: 640,
                    y: 0,
                    w: 640,
                    h: 800
                },
            ]
        );
        let grid = compute_layout(1280, 800, 4, LayoutChoice::Automatic);
        assert_eq!(
            grid,
            [
                SlotRect {
                    x: 0,
                    y: 0,
                    w: 640,
                    h: 400
                },
                SlotRect {
                    x: 640,
                    y: 0,
                    w: 640,
                    h: 400
                },
                SlotRect {
                    x: 0,
                    y: 400,
                    w: 640,
                    h: 400
                },
                SlotRect {
                    x: 640,
                    y: 400,
                    w: 640,
                    h: 400
                },
            ]
        );
        assert_eq!(
            compute_layout(1280, 800, 1, LayoutChoice::Automatic).len(),
            1
        );
        assert_eq!(
            compute_layout(1280, 800, 1, LayoutChoice::Automatic)[0].area(),
            1280 * 800
        );
        assert_eq!(
            compute_layout(1280, 800, 2, LayoutChoice::Automatic),
            compute_layout(1280, 800, 2, LayoutChoice::TopBottom)
        );
    }

    #[test]
    fn odd_dimensions_cover_exactly_without_overlap() {
        for (w, h) in [(1281, 801), (1279, 719), (801, 601), (1919, 1079)] {
            for (slots, choice) in [
                (2, LayoutChoice::TopBottom),
                (2, LayoutChoice::LeftRight),
                (3, LayoutChoice::Automatic),
                (4, LayoutChoice::Automatic),
            ] {
                let rects = compute_layout(w, h, slots, choice);
                assert_eq!(rects.len(), slots);
                assert_no_overlap(&rects);
                let (right, bottom) = bounds(w, h, &rects);
                assert_eq!((right, bottom), (w as i32, h as i32));
                let area: i64 = rects.iter().map(|r| r.area()).sum();
                assert_eq!(area, i64::from(w) * i64::from(h));
            }
        }
    }

    #[test]
    fn explicit_three_and_four_layouts_fail_with_reason() {
        assert!(LayoutChoice::TopBottom.support(2).is_ok());
        assert!(LayoutChoice::Automatic.support(3).is_ok());
        assert!(LayoutChoice::TopBottom.support(3).is_err());
        assert!(LayoutChoice::Automatic.support(4).is_ok());
        assert!(LayoutChoice::LeftRight.support(4).is_err());
        assert!(LayoutChoice::Automatic.support(5).is_err());
    }

    #[test]
    fn screen_sizes_requested_for_m1_are_supported() {
        for (w, h) in [(1280, 800), (1280, 720), (800, 600)] {
            let two = compute_layout(w, h, 2, LayoutChoice::TopBottom);
            assert_eq!(two.len(), 2);
            let four = compute_layout(w, h, 4, LayoutChoice::Automatic);
            assert_eq!(four.len(), 4);
            assert_no_overlap(&four);
        }
    }

    #[test]
    fn preview_fit_preserves_aspect_and_letterboxes() {
        let fit = PreviewFit::fit(1280, 800, 472.0, 295.0);
        assert!((fit.width - 472.0).abs() < 0.01);
        assert!((fit.height - 295.0).abs() < 0.01);
        assert_eq!((fit.origin_x, fit.origin_y), (0.0, 0.0));

        // Tall available area: width limits, neutral vertical letterbox.
        let tall = PreviewFit::fit(1280, 800, 400.0, 400.0);
        assert!((tall.width - 400.0).abs() < 0.01);
        assert!((tall.height - 250.0).abs() < 0.01);
        assert!((tall.origin_y - 75.0).abs() < 0.01);
        assert_eq!(tall.origin_x, 0.0);
    }

    #[test]
    fn preview_maps_odd_and_split_geometry_bounded() {
        for (w, h, slots, choice) in [
            (1281, 801, 2, LayoutChoice::LeftRight),
            (1279, 719, 2, LayoutChoice::TopBottom),
            (801, 601, 3, LayoutChoice::Automatic),
            (1919, 1079, 4, LayoutChoice::Automatic),
        ] {
            let fit = PreviewFit::fit(w, h, 360.0, 260.0);
            assert!(fit.origin_x >= -0.001 && fit.origin_y >= -0.001);
            assert!(fit.origin_x + fit.width <= 360.001);
            assert!(fit.origin_y + fit.height <= 260.001);
            let rects = compute_layout(w, h, slots, choice);
            let mapped: Vec<_> = rects.iter().map(|r| fit.map_rect(*r)).collect();
            for r in &mapped {
                assert!(r.x >= -0.01 && r.y >= -0.01);
                assert!(r.right() <= 360.01 && r.bottom() <= 260.01);
                assert!(r.w >= 0.0 && r.h >= 0.0);
            }
            // Shared edges have the same mapped coordinate and overlap along the boundary.
            for a in &mapped {
                for b in &mapped {
                    if a != b && (a.right() - b.x).abs() < 0.001 {
                        assert!(a.bottom().min(b.bottom()) - a.y.max(b.y) >= -0.001);
                    }
                    if a != b && (a.bottom() - b.y).abs() < 0.001 {
                        assert!(a.right().min(b.right()) - a.x.max(b.x) >= -0.001);
                    }
                }
            }
        }
        let zero = PreviewFit::fit(1280, 800, 0.0, 200.0);
        assert_eq!(zero.scale, 0.0);
    }
}
