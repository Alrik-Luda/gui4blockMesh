//! Reference planes and axes in the view: drawn, found under the pointer, picked.
//!
//! Both extend without end, so the view draws a part sized to the model: a plane as a
//! translucent square with a frame, an axis as a dash-dot line, each centred where it comes
//! nearest the model's centre and named at one end. Only the frame and the line answer the
//! pointer, so the mesh seen through a plane stays pickable, and the mesh comes first: a
//! reference is hovered only where no mesh element is.

use glam::DVec3;
use mesh_model::Reference;

use super::ViewportApp;
use crate::viewport::camera::CameraState;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;

/// The colour of reference geometry that is not picked.
const REFERENCE_COLOUR: egui::Color32 = egui::Color32::from_rgb(110, 160, 215);
/// Half the side of a drawn plane, as a share of the model's size.
const PLANE_HALF_SHARE: f64 = 0.45;
/// Half the length of a drawn axis, as a share of the model's size.
const AXIS_HALF_SHARE: f64 = 0.65;
/// How near the pointer must come to a frame or an axis to hover it, in pixels.
const HOVER_PX: f32 = 6.0;
/// The length of a dash and of a gap of a drawn axis, in pixels.
const DASH_PX: f32 = 10.0;

/// The part of `reference` the view draws, for a model of `size` around `centre`: a plane's
/// four corners, or an axis's two ends.
pub(super) fn drawn_corners(reference: &Reference, centre: DVec3, size: f64) -> Vec<DVec3> {
    let middle = reference.nearest_to(centre);
    let direction = reference.direction();
    if reference.is_plane() {
        // A plane in a world plane is drawn square to the world axes.
        let (u, v) = mesh_model::plane_basis(direction);
        let half = size * PLANE_HALF_SHARE;
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|(a, b)| middle + (u * *a + v * *b) * half)
            .collect()
    } else {
        let half = size * AXIS_HALF_SHARE;
        vec![middle - direction * half, middle + direction * half]
    }
}

/// The segments of a drawn reference on screen: a plane's frame, an axis's line.
fn screen_segments(corners: &[egui::Pos2]) -> Vec<(egui::Pos2, egui::Pos2)> {
    match corners.len() {
        2 => vec![(corners[0], corners[1])],
        n => (0..n).map(|i| (corners[i], corners[(i + 1) % n])).collect(),
    }
}

impl ViewportApp {
    /// The model's centre and size, for drawing references (the origin and 1 m without a
    /// model).
    fn reference_frame(&self) -> (DVec3, f64) {
        self.scene
            .bounds()
            .map_or((DVec3::ZERO, 1.0), |(min, max)| {
                ((min + max) / 2.0, (max - min).length().max(1e-6))
            })
    }

    /// The corners of every reference on screen, by name; references behind the camera are
    /// left out.
    fn references_on_screen(
        &self,
        camera: &CameraState,
        rect: egui::Rect,
    ) -> Vec<(&Reference, Vec<egui::Pos2>)> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        let (centre, size) = self.reference_frame();
        document
            .model
            .settings()
            .references
            .iter()
            .filter_map(|reference| {
                let corners: Option<Vec<egui::Pos2>> = drawn_corners(reference, centre, size)
                    .into_iter()
                    .map(|at| screen_position(camera, rect, at))
                    .collect();
                Some((reference, corners?))
            })
            .collect()
    }

    /// The reference whose frame or line is nearest `pointer`, within a few pixels.
    pub(super) fn reference_at(
        &self,
        camera: &CameraState,
        rect: egui::Rect,
        pointer: egui::Pos2,
    ) -> Option<String> {
        self.references_on_screen(camera, rect)
            .into_iter()
            .filter_map(|(reference, corners)| {
                let distance = screen_segments(&corners)
                    .into_iter()
                    .map(|(a, b)| crate::viewport::distance_to_segment(pointer, a, b))
                    .fold(f32::INFINITY, f32::min);
                (distance <= HOVER_PX).then(|| (distance, reference.name.clone()))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, name)| name)
    }

    /// Draws every reference: picked ones in the selection colour, the hovered one bolder.
    pub(super) fn draw_references(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        hovered: Option<&str>,
    ) {
        let font = egui::FontId::proportional(12.0);
        for (reference, corners) in self.references_on_screen(camera, rect) {
            let is_picked = self.pick.selection.references().contains(&reference.name);
            let is_hovered = hovered == Some(reference.name.as_str());
            let colour = if is_picked {
                SELECTION_COLOUR
            } else {
                REFERENCE_COLOUR
            };
            let width = if is_hovered { 2.5 } else { 1.2 };
            let stroke = egui::Stroke::new(width, colour);
            if reference.is_plane() {
                painter.add(egui::Shape::convex_polygon(
                    corners.clone(),
                    colour.gamma_multiply(if is_picked { 0.14 } else { 0.07 }),
                    stroke,
                ));
            } else {
                let mut dashes = egui::Shape::dashed_line(
                    &[corners[0], corners[1]],
                    stroke,
                    DASH_PX,
                    DASH_PX / 2.0,
                );
                painter.extend(dashes.drain(..));
            }
            let label_at = corners[corners.len() - 1];
            painter.text(
                label_at + egui::vec2(4.0, -4.0),
                egui::Align2::LEFT_BOTTOM,
                &reference.name,
                font.clone(),
                colour,
            );
        }
    }

    /// A click on a reference (nothing of the mesh under the pointer): picks it alone, or
    /// with `Shift` adds it or takes it out. False if no reference is hovered.
    pub(super) fn click_reference(&mut self, is_shift_held: bool) -> bool {
        let Some(name) = self.pick.hovered_reference.clone() else {
            return false;
        };
        if is_shift_held {
            self.pick.selection.toggle_reference(&name);
        } else {
            self.pick.highlight = Default::default();
            self.pick.selection.replace_reference(&name);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plane_is_drawn_as_a_square_on_it_and_an_axis_as_a_line_through_the_centre() {
        let plane = Reference::plane("p", DVec3::Z * 2.0, DVec3::Z).unwrap();
        let corners = drawn_corners(&plane, DVec3::ZERO, 2.0);
        assert_eq!(corners.len(), 4);
        assert!(corners.iter().all(|c| (c.z - 2.0).abs() < 1e-12));
        assert!(((corners[0] - corners[1]).length() - 1.8).abs() < 1e-12);
        let axis = Reference::axis("a", DVec3::new(1.0, 1.0, 0.0), DVec3::Z).unwrap();
        let ends = drawn_corners(&axis, DVec3::ZERO, 1.0);
        assert!(
            (ends[0] + ends[1]).abs().max_element() > 1.9,
            "centred at (1, 1, 0)"
        );
    }
}
