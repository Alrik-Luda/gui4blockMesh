//! What a report or a list highlights, and taking the camera to it, to the picks or to everything.

use super::{FOCUS_WIDTH_SHARE, Highlight, ModelScene};
use crate::viewport::bounds_of;
use crate::viewport::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX};
use glam::{DVec2, DVec3};
use mesh_model::{BlockMeshModel, ElementKey, FaceId, LineId, VertexId};
use std::collections::BTreeSet;

/// Fits the camera to the eight corners of a box.
pub fn fit_box(camera: &mut CameraState, min: DVec3, max: DVec3, size: DVec2) {
    camera.fit_points(&box_corners(min, max), size, DEFAULT_FOCAL_LENGTH_PX);
}

/// The eight corners of the box from `min` to `max`.
pub(super) fn box_corners(min: DVec3, max: DVec3) -> Vec<DVec3> {
    (0..8)
        .map(|i| {
            DVec3::new(
                if i & 1 == 0 { min.x } else { max.x },
                if i & 2 == 0 { min.y } else { max.y },
                if i & 4 == 0 { min.z } else { max.z },
            )
        })
        .collect()
}

/// Points the camera at the middle of the box from `min` to `max`, from where it looks now,
/// at the distance where the box's longest dimension across the view (its width or height
/// on screen, at the middle's depth) takes [`FOCUS_WIDTH_SHARE`] of the viewport width, so
/// a focused point, edge, face or block looks the same size whatever its size in metres. A
/// box with no extent across the view (a point, an edge seen end-on) counts as
/// `point_size` across.
pub(super) fn focus_box(
    camera: &mut CameraState,
    min: DVec3,
    max: DVec3,
    point_size: f64,
    size: DVec2,
) {
    let centre = (min + max) / 2.0;
    let basis = camera.compute_basis();
    let (mut lo, mut hi) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
    for corner in box_corners(min, max) {
        let offset = corner - centre;
        let across = DVec2::new(offset.dot(basis.right), offset.dot(basis.up));
        lo = lo.min(across);
        hi = hi.max(across);
    }
    let extent = (hi - lo).max_element();
    let extent = if extent > point_size * 1e-3 {
        extent
    } else {
        point_size.max(f64::MIN_POSITIVE)
    };
    let width_px = size.x.max(1.0) * FOCUS_WIDTH_SHARE;
    // Pixels per metre at the target are focal / distance in either projection.
    camera.world_target = centre;
    camera.distance = (DEFAULT_FOCAL_LENGTH_PX * extent / width_px)
        .max(crate::viewport::camera::MIN_CAMERA_DISTANCE);
}

/// The size a focused point (no extent of its own) counts as, as a share of the model's
/// diagonal.
pub(super) const POINT_FOCUS_SIZE_FRACTION: f64 = 0.02;

impl ModelScene {
    /// The lines, points and faces that make up `key` in `model`: a face with its sides, a
    /// block's six faces and twelve edges, every face of a patch.
    pub fn highlight_of(&self, model: &BlockMeshModel, key: &ElementKey) -> Highlight {
        let mut highlight = Highlight::default();
        let add_loop = |highlight: &mut Highlight, loop_ids: &[VertexId]| {
            for (i, a) in loop_ids.iter().enumerate() {
                let b = loop_ids[(i + 1) % loop_ids.len()];
                self.add_point(highlight, *a);
                if let Some(line) = model.find_line_between(*a, b) {
                    self.add_line(highlight, line);
                }
            }
            if let Some(face) = model.find_face_by_loop(loop_ids) {
                self.add_face(highlight, face);
            }
        };
        match key {
            ElementKey::Vertex(id) => self.add_point(&mut highlight, *id),
            ElementKey::Line(id) => {
                self.add_line(&mut highlight, *id);
                if let Some(line) = model.line(*id) {
                    self.add_point(&mut highlight, line.start);
                    self.add_point(&mut highlight, line.end);
                }
            }
            ElementKey::Face(id) => {
                if let Some(face) = model.face(*id) {
                    add_loop(&mut highlight, &face.vertices);
                }
            }
            ElementKey::Block(id) => {
                if let Some(block) = model.block(*id) {
                    for loop_ids in mesh_model::hex_face_loops(&block.vertices) {
                        add_loop(&mut highlight, &loop_ids);
                    }
                }
            }
            ElementKey::Patch(name) => {
                if let Some(patch) = model.patch(name) {
                    for face in patch.faces.iter().filter_map(|f| model.face(*f)) {
                        add_loop(&mut highlight, &face.vertices);
                    }
                }
            }
            ElementKey::Settings => {}
        }
        highlight
    }

    /// The highlight of the blocks in `region` (`None`: the blocks in no region), as the
    /// region legend shows them while hovered.
    pub fn highlight_of_region(&self, model: &BlockMeshModel, region: Option<&str>) -> Highlight {
        let mut highlight = Highlight::default();
        for (id, _) in model
            .iter_blocks()
            .filter(|(_, b)| b.zone.as_deref() == region)
        {
            let one = self.highlight_of(model, &ElementKey::Block(id));
            highlight.lines.extend(one.lines);
            highlight.points.extend(one.points);
            highlight.faces.extend(one.faces);
        }
        highlight
    }

    pub(super) fn add_point(&self, highlight: &mut Highlight, id: VertexId) {
        if let Some(index) = self
            .point_index
            .get(&id)
            .filter(|i| !self.is_point_hidden(**i))
        {
            highlight.points.insert(*index);
        }
    }

    pub(super) fn add_line(&self, highlight: &mut Highlight, id: LineId) {
        if let Some(index) = self
            .line_index
            .get(&id)
            .filter(|i| !self.is_line_hidden(**i))
        {
            highlight.lines.insert(*index);
        }
    }

    pub(super) fn add_face(&self, highlight: &mut Highlight, id: FaceId) {
        if let Some(index) = self
            .face_index
            .get(&id)
            .filter(|i| !self.is_face_hidden(**i))
        {
            highlight.faces.insert(*index);
        }
    }

    /// The smallest box around a highlight.
    pub fn bounds_of_highlight(&self, highlight: &Highlight) -> Option<(DVec3, DVec3)> {
        bounds_of(
            highlight
                .points
                .iter()
                .map(|i| self.points[*i].position)
                .chain(
                    highlight
                        .lines
                        .iter()
                        .flat_map(|i| self.lines[*i].points.iter().copied()),
                ),
        )
    }

    /// Moves the camera so the whole model fills the viewport.
    pub fn fit_camera(&self, camera: &mut CameraState, viewport_size_px: DVec2) {
        if let Some((min, max)) = self.bounds {
            fit_box(camera, min, max, viewport_size_px);
        }
    }

    /// Moves the camera onto a highlighted element so its longest visible dimension takes
    /// [`FOCUS_WIDTH_SHARE`] of the viewport width (seen from where the camera looks now).
    pub fn focus_camera(
        &self,
        camera: &mut CameraState,
        highlight: &Highlight,
        viewport_size_px: DVec2,
    ) {
        let (Some((min, max)), Some((model_min, model_max))) =
            (self.bounds_of_highlight(highlight), self.bounds)
        else {
            return;
        };
        let point_size = (model_max - model_min).length() * POINT_FOCUS_SIZE_FRACTION;
        focus_box(camera, min, max, point_size, viewport_size_px);
    }

    /// Moves the camera onto the selected points so their longest visible dimension takes
    /// [`FOCUS_WIDTH_SHARE`] of the viewport width (seen from where the camera looks now).
    pub fn focus_on_points(
        &self,
        camera: &mut CameraState,
        points: &BTreeSet<VertexId>,
        viewport_size_px: DVec2,
    ) {
        let positions = points
            .iter()
            .filter_map(|id| self.point_index.get(id))
            .map(|i| self.points[*i].position);
        let (Some((min, max)), Some((model_min, model_max))) = (bounds_of(positions), self.bounds)
        else {
            return;
        };
        let point_size = (model_max - model_min).length() * POINT_FOCUS_SIZE_FRACTION;
        focus_box(camera, min, max, point_size, viewport_size_px);
    }
}
