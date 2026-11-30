//! The viewport overlay layout: everything drawn over the viewport sits on one of two sides.
//!
//! The controls side holds what the user operates (the gizmos, later tool icons); the
//! information side holds what the user reads (the patch legend, notices, later diagnostic
//! readouts). Controls are on the left and information on the right unless
//! the user swaps the two sides, which moves them as a whole: single elements have no position
//! setting. An element only says which side it belongs to and whether it sits at the top or
//! the bottom; the layout stacks the elements of each corner in the order they are placed, so
//! they never overlap, and new elements join a side without layout changes.

/// Distance of the overlay elements from the viewport edge, in points.
pub const OVERLAY_MARGIN: f32 = 10.0;
/// Space between two elements stacked in the same corner, in points.
pub const OVERLAY_GAP: f32 = 8.0;

/// Which side of the viewport an element belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlaySide {
    /// What the user operates: gizmos, tool icons.
    Controls,
    /// What the user reads: legend, notices, readouts.
    Information,
}

/// Whether an element sits at the top or the bottom of its side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayEdge {
    /// Stacked downward from the top.
    Top,
    /// Stacked upward from the bottom.
    Bottom,
}

/// The overlay layout of one viewport for one frame.
#[derive(Clone, Debug)]
pub struct OverlayLayout {
    viewport_rect: egui::Rect,
    has_controls_on_right: bool,
    /// Height used so far in each corner: controls top, controls bottom, information top,
    /// information bottom.
    used_heights: [f32; 4],
    /// The magnifier of the gizmos placed in it; 1 for their own size.
    gizmo_scale: f32,
}

impl OverlayLayout {
    /// An empty layout over `viewport_rect`; `has_controls_on_right` swaps the two sides.
    pub fn new(viewport_rect: egui::Rect, has_controls_on_right: bool) -> Self {
        Self {
            viewport_rect,
            has_controls_on_right,
            used_heights: [0.0; 4],
            gizmo_scale: 1.0,
        }
    }

    /// The layout with the gizmos placed in it magnified by `scale`.
    pub fn with_gizmo_scale(mut self, scale: f32) -> Self {
        self.gizmo_scale = scale;
        self
    }

    /// The magnifier of the gizmos placed in it.
    pub fn gizmo_scale(&self) -> f32 {
        self.gizmo_scale
    }

    /// True if `side` is on the left of the viewport.
    pub fn is_on_left(&self, side: OverlaySide) -> bool {
        (side == OverlaySide::Controls) != self.has_controls_on_right
    }

    /// Reserves a box of `size` in the corner of `side` and `edge`, after the boxes placed
    /// there before, and returns it.
    pub fn place(&mut self, side: OverlaySide, edge: OverlayEdge, size: egui::Vec2) -> egui::Rect {
        let corner = match (side, edge) {
            (OverlaySide::Controls, OverlayEdge::Top) => 0,
            (OverlaySide::Controls, OverlayEdge::Bottom) => 1,
            (OverlaySide::Information, OverlayEdge::Top) => 2,
            (OverlaySide::Information, OverlayEdge::Bottom) => 3,
        };
        let used = self.used_heights[corner];
        let rect = self.viewport_rect;
        let x = if self.is_on_left(side) {
            rect.min.x + OVERLAY_MARGIN
        } else {
            rect.max.x - OVERLAY_MARGIN - size.x
        };
        let y = match edge {
            OverlayEdge::Top => rect.min.y + OVERLAY_MARGIN + used,
            OverlayEdge::Bottom => rect.max.y - OVERLAY_MARGIN - used - size.y,
        };
        self.used_heights[corner] += size.y + OVERLAY_GAP;
        egui::Rect::from_min_size(egui::pos2(x, y), size)
    }

    /// Reserves the box of an egui area whose size is known only once it has been drawn:
    /// its size in the previous frame (nothing on its first frame, when it is not drawn yet).
    pub fn place_area(
        &mut self,
        ctx: &egui::Context,
        id: egui::Id,
        side: OverlaySide,
        edge: OverlayEdge,
    ) -> egui::Rect {
        let size = ctx
            .memory(|memory| memory.area_rect(id))
            .map_or(egui::Vec2::ZERO, |rect| rect.size());
        self.place(side, edge, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(has_controls_on_right: bool) -> OverlayLayout {
        OverlayLayout::new(
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0)),
            has_controls_on_right,
        )
    }

    #[test]
    fn elements_in_one_corner_stack_without_overlapping() {
        let mut overlay = layout(false);
        let size = egui::vec2(100.0, 40.0);
        let first = overlay.place(OverlaySide::Information, OverlayEdge::Top, size);
        let second = overlay.place(OverlaySide::Information, OverlayEdge::Top, size);
        assert!(!first.intersects(second));
        assert_eq!(
            first.right(),
            800.0 - OVERLAY_MARGIN,
            "information on the right"
        );
        let low = overlay.place(OverlaySide::Controls, OverlayEdge::Bottom, size);
        let higher = overlay.place(OverlaySide::Controls, OverlayEdge::Bottom, size);
        assert_eq!(low.left(), OVERLAY_MARGIN, "controls on the left");
        assert_eq!(low.bottom(), 600.0 - OVERLAY_MARGIN);
        assert!(higher.bottom() < low.top());
    }

    #[test]
    fn swapping_moves_each_side_as_a_whole() {
        let mut overlay = layout(true);
        let size = egui::vec2(50.0, 50.0);
        let gizmo = overlay.place(OverlaySide::Controls, OverlayEdge::Bottom, size);
        let legend = overlay.place(OverlaySide::Information, OverlayEdge::Top, size);
        assert_eq!(gizmo.right(), 800.0 - OVERLAY_MARGIN);
        assert_eq!(legend.left(), OVERLAY_MARGIN);
    }
}
