//! What was drawn for one camera, kept while only the pointer moves, and the projection it was
//! drawn with.

use super::{HOVER_DISTANCE_PX, Highlight, ViewOptions};
use crate::viewport::camera::{CameraBasis, CameraState, DEFAULT_FOCAL_LENGTH_PX, Projection};
use crate::viewport::scene::depth::DepthBuffer;
use glam::{DVec2, DVec3};
use std::collections::BTreeSet;
use std::sync::Arc;

/// What a drawn view depends on; while it stays the same, the view is reused.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ViewKey {
    pub(super) camera: CameraState,
    pub(super) rect: egui::Rect,
    pub(super) options: ViewOptions,
    pub(super) highlight: Highlight,
    pub(super) accent: egui::Color32,
    /// Faces whose corners are all selected.
    pub(super) selected_faces: BTreeSet<usize>,
}

/// A visible point and where it is on screen.
#[derive(Clone, Copy, Debug)]
pub(super) struct PointMark {
    pub(super) index: usize,
    pub(super) screen: egui::Pos2,
}

/// A visible stretch of a line on screen.
#[derive(Clone, Debug)]
pub(super) struct LineRun {
    pub(super) points: Vec<egui::Pos2>,
    pub(super) is_stand_in: bool,
    /// The line it belongs to, by its position in the scene.
    pub(super) line: usize,
}

/// Everything drawn for one camera and set of options.
#[derive(Clone, Debug)]
pub(super) struct DrawnView {
    pub(super) key: ViewKey,
    /// Drawn with a coarser depth buffer, while the view moved.
    pub(super) is_coarse: bool,
    /// When (egui seconds) the key last changed.
    pub(super) changed_at: f64,
    pub(super) face_mesh: Option<Arc<egui::Mesh>>,
    pub(super) depth: Option<DepthBuffer>,
    pub(super) division_runs: Vec<Vec<egui::Pos2>>,
    pub(super) line_runs: Vec<LineRun>,
    /// Visible points that are not highlighted.
    pub(super) point_marks: Vec<PointMark>,
    /// Highlighted points, drawn with a ring and never hidden.
    pub(super) highlighted_marks: Vec<PointMark>,
    /// Visible stack rings: the stack and where its ring is on screen.
    pub(super) stack_marks: Vec<(usize, egui::Pos2)>,
    /// For each visible point that blockMesh will move onto its geometry: from where it is
    /// drawn (on the geometry) to where the dictionary has it.
    pub(super) projection_leaders: Vec<[egui::Pos2; 2]>,
}

impl DrawnView {
    /// The drawn line nearest to `pointer` within hover distance (by its scene position).
    pub(super) fn nearest_line(&self, pointer: egui::Pos2) -> Option<usize> {
        self.line_runs
            .iter()
            .flat_map(|run| {
                run.points.windows(2).map(move |pair| {
                    (
                        crate::viewport::distance_to_segment(pointer, pair[0], pair[1]),
                        run.line,
                    )
                })
            })
            .filter(|(distance, _)| *distance <= HOVER_DISTANCE_PX)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, line)| line)
    }

    /// The drawn point nearest to `pointer` within hover distance, highlighted ones included:
    /// what hovering shows and what an orbit started there turns around.
    pub(super) fn nearest_mark(&self, pointer: egui::Pos2) -> Option<&PointMark> {
        self.point_marks
            .iter()
            .chain(&self.highlighted_marks)
            .map(|mark| (mark.screen.distance(pointer), mark))
            .filter(|(distance, _)| *distance <= HOVER_DISTANCE_PX)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, mark)| mark)
    }
}

/// One small quad of a face, projected and coloured, waiting to be sorted back to front.
pub(super) struct ProjectedCell {
    /// Mean view depth, the sort key.
    pub(super) depth: f64,
    /// Corners on screen (three to five after clipping at the near plane).
    pub(super) screen: Vec<egui::Pos2>,
    /// Depth key at each corner, for the depth buffer.
    pub(super) depth_keys: Vec<f32>,
    /// Fill colour, lit and with its X-ray opacity.
    pub(super) colour: egui::Color32,
    /// The face it belongs to, by its position in the scene.
    pub(super) face_index: u32,
}

/// Camera projection with the basis computed once.
pub(super) struct Projector<'a> {
    pub(super) camera: &'a CameraState,
    pub(super) basis: CameraBasis,
    pub(super) centre: DVec2,
    pub(super) near: f64,
}

impl Projector<'_> {
    pub(super) fn view(&self, world: DVec3) -> DVec3 {
        self.camera.world_to_view_in(&self.basis, world)
    }

    pub(super) fn screen(&self, view: DVec3) -> Option<egui::Pos2> {
        self.camera
            .project_view_to_screen(view, self.centre, DEFAULT_FOCAL_LENGTH_PX)
            .map(|s| egui::pos2(s.x as f32, s.y as f32))
    }

    /// The depth key of a view-space point, for the depth buffer.
    pub(super) fn depth_key(&self, view: DVec3) -> f32 {
        self.camera.depth_key(view) as f32
    }

    /// How far a depth key may lie behind a surface and still count as on it.
    pub(super) fn tolerance(&self, depth_key: f32) -> f32 {
        self.camera.depth_key_tolerance(depth_key as f64) as f32
    }

    /// Unit vector from a world point toward the viewer: toward the eye in perspective, against
    /// the viewing direction everywhere in orthographic.
    pub(super) fn toward_viewer(&self, world: DVec3) -> DVec3 {
        match self.camera.projection {
            Projection::Perspective => {
                (self.camera.compute_eye_position() - world).normalize_or_zero()
            }
            Projection::Orthographic => -self.basis.forward,
        }
    }
}
