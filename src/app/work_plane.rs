//! The work plane: where new geometry goes, with a grid drawn on it.
//!
//! Off, new points, edges and faces go on the plane facing the camera through the focus,
//! lined up with the world axes nearest the screen. With a work plane (a world plane through
//! the origin, or a reference plane), they go under the cursor on that plane, snapped to its
//! grid, and new squares and boxes line up with the plane's own axes ([`plane_basis`]).
//! Something picked still decides the place (its pivot), as before. The grid's step follows
//! the zoom as the move tool's grid does; every fifth line is stronger. A reference plane
//! that is deleted takes the work plane with it.

use super::step_builds::placed;
use crate::editing::step_adjustments::Adjustment;
use crate::editing::step_builds::StepAxis;
use glam::DVec3;
use mesh_model::{Relation, plane_basis};

use super::ViewportApp;
use crate::editing::plane_snap::commands_to_snap_to_plane;
use crate::editing::snap::coarser_step;
use crate::input::shortcuts::WorkPlaneChoice;
use crate::viewport::camera::CameraState;
use crate::viewport::camera::StandardView;
use crate::viewport::panes::{PaneId, SideView};
use crate::viewport::screen_position;
use diagnostics::Severity;
use text_src::{Message, labels, report, status};

/// Half the side of the drawn grid, as a share of the model's size.
const GRID_HALF_SHARE: f64 = 0.75;
/// Most grid lines drawn each way from the middle; a finer grid is drawn coarser.
const MAX_LINES_EACH_WAY: i64 = 60;
/// Every this many lines is a major line.
const MAJOR_EVERY: i64 = 5;

/// The work plane that is set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WorkPlane {
    /// The world plane normal to this axis, through the origin.
    World(usize),
    /// The reference plane of this name.
    Reference(String),
}

/// A work plane in space: its point, its right and up directions and its unit normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PlacedPlane {
    /// A point of the plane, where its grid is counted from.
    pub(super) origin: DVec3,
    /// Its right direction.
    pub(super) u: DVec3,
    /// Its up direction.
    pub(super) v: DVec3,
    /// Its normal, `u × v`.
    pub(super) normal: DVec3,
}

impl PlacedPlane {
    /// The plane through `origin` with normal `normal`.
    fn new(origin: DVec3, normal: DVec3) -> Self {
        let (u, v) = plane_basis(normal);
        Self {
            origin,
            u,
            v,
            normal,
        }
    }

    /// `at` (on the plane) moved to the nearest grid point of spacing `step`.
    pub(super) fn snapped(&self, at: DVec3, step: f64) -> DVec3 {
        let local = at - self.origin;
        let round = |x: f64| (x / step).round() * step;
        self.origin + self.u * round(local.dot(self.u)) + self.v * round(local.dot(self.v))
    }

    /// The axes new geometry lines up with, seen from `toward_viewer`: right, up and the
    /// normal, turned round (with right and up swapped) when the plane faces away.
    pub(super) fn axes_facing(&self, toward_viewer: DVec3) -> [DVec3; 3] {
        if self.normal.dot(toward_viewer) >= 0.0 {
            [self.u, self.v, self.normal]
        } else {
            [self.v, self.u, -self.normal]
        }
    }
}

impl ViewportApp {
    /// View > Work plane: sets it, or switches it off. The picked plane needs exactly one
    /// reference plane picked.
    pub(super) fn set_work_plane(&mut self, choice: WorkPlaneChoice) {
        self.work_plane = match choice {
            WorkPlaneChoice::Off => None,
            WorkPlaneChoice::World(axis) => Some(WorkPlane::World(axis)),
            WorkPlaneChoice::PickedPlane => self.picked_reference_plane().map(WorkPlane::Reference),
        };
    }

    /// The one picked reference plane, if exactly one is picked.
    pub(super) fn picked_reference_plane(&self) -> Option<String> {
        let document = self.document.as_ref()?;
        let planes: Vec<&String> = self
            .selection
            .references()
            .iter()
            .filter(|name| {
                document
                    .model
                    .settings()
                    .references
                    .iter()
                    .any(|r| &r.name == *name && r.is_plane())
            })
            .collect();
        match planes.as_slice() {
            [name] => Some((*name).clone()),
            _ => None,
        }
    }

    /// True if `choice` is the work plane now.
    pub(super) fn is_work_plane(&self, choice: WorkPlaneChoice) -> bool {
        match (choice, &self.work_plane) {
            (WorkPlaneChoice::Off, None) => true,
            (WorkPlaneChoice::World(a), Some(WorkPlane::World(b))) => a == *b,
            (WorkPlaneChoice::PickedPlane, Some(WorkPlane::Reference(name))) => {
                self.picked_reference_plane().as_ref() == Some(name)
            }
            _ => false,
        }
    }

    /// The work plane in space, if one is set and (for a reference plane) still there.
    pub(super) fn placed_work_plane(&self) -> Option<PlacedPlane> {
        match self.work_plane.as_ref()? {
            WorkPlane::World(axis) => Some(PlacedPlane::new(DVec3::ZERO, DVec3::AXES[*axis])),
            WorkPlane::Reference(name) => {
                let reference = self
                    .document
                    .as_ref()?
                    .model
                    .settings()
                    .references
                    .iter()
                    .find(|r| &r.name == name && r.is_plane())?;
                Some(PlacedPlane::new(reference.origin(), reference.direction()))
            }
        }
    }

    /// The grid spacing on the work plane seen through `camera`, coarser until no more
    /// than [`MAX_LINES_EACH_WAY`] lines fill `half` metres each way.
    fn work_grid_step(&self, camera: &CameraState, at: DVec3, half: f64) -> f64 {
        let mut step = self.grid_step_at(camera, at);
        while half / step > MAX_LINES_EACH_WAY as f64 {
            step = coarser_step(step);
        }
        step
    }

    /// Draws the work plane's grid: a square of lines around where the plane comes
    /// nearest the model's centre, every fifth stronger, the plane's two axes strongest.
    pub(super) fn draw_work_grid(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
        visuals: &egui::Visuals,
    ) {
        let Some(plane) = self.placed_work_plane() else {
            return;
        };
        let (centre, size) = self
            .scene
            .bounds()
            .map_or((DVec3::ZERO, 1.0), |(min, max)| {
                ((min + max) / 2.0, (max - min).length().max(1e-6))
            });
        let half = size * GRID_HALF_SHARE;
        let nearest = centre - plane.normal * (centre - plane.origin).dot(plane.normal);
        let step = self.work_grid_step(camera, nearest, half);
        let middle = plane.snapped(nearest, step);
        let n = (half / step).ceil() as i64;
        let reach = step * n as f64;
        let base = visuals.weak_text_color();
        let stroke_of = |index: i64, along_axis: bool| {
            if along_axis {
                egui::Stroke::new(1.2, base.gamma_multiply(0.7))
            } else if index % MAJOR_EVERY == 0 {
                egui::Stroke::new(1.0, base.gamma_multiply(0.35))
            } else {
                egui::Stroke::new(0.6, base.gamma_multiply(0.15))
            }
        };
        let line = |from: DVec3, to: DVec3, stroke: egui::Stroke| {
            if let (Some(a), Some(b)) = (
                screen_position(camera, rect, from),
                screen_position(camera, rect, to),
            ) {
                painter.line_segment([a, b], stroke);
            }
        };
        // Grid indices counted from the plane's origin, so the major lines stay put.
        let index_of =
            |at: DVec3, axis: DVec3| ((at - plane.origin).dot(axis) / step).round() as i64;
        let (iu, iv) = (index_of(middle, plane.u), index_of(middle, plane.v));
        for i in -n..=n {
            let offset = step * i as f64;
            let index = iu + i;
            line(
                middle + plane.u * offset - plane.v * reach,
                middle + plane.u * offset + plane.v * reach,
                stroke_of(index, index == 0),
            );
            let index = iv + i;
            line(
                middle + plane.v * offset - plane.u * reach,
                middle + plane.v * offset + plane.u * reach,
                stroke_of(index, index == 0),
            );
        }
    }
}

impl ViewportApp {
    /// The plane Snap to plane and Lock to plane use: the one picked reference plane, else
    /// the work plane. Its point, unit normal and, for a reference plane, its name.
    pub(super) fn snap_target_plane(&self) -> Option<(DVec3, DVec3, Option<String>)> {
        if let Some(name) = self.picked_reference_plane() {
            let reference = self
                .document
                .as_ref()?
                .model
                .settings()
                .references
                .iter()
                .find(|r| r.name == name)?;
            return Some((reference.origin(), reference.direction(), Some(name)));
        }
        let plane = self.placed_work_plane()?;
        let name = match &self.work_plane {
            Some(WorkPlane::Reference(name)) => Some(name.clone()),
            _ => None,
        };
        Some((plane.origin, plane.normal, name))
    }

    /// The plane a side pane's plane view looks onto now: the work plane (`name` `None`) or
    /// the reference plane `name`; `None` if it is gone.
    fn plane_for_view(&self, name: Option<&str>) -> Option<PlacedPlane> {
        match name {
            None => self.placed_work_plane(),
            Some(name) => {
                let reference = self
                    .document
                    .as_ref()?
                    .model
                    .settings()
                    .references
                    .iter()
                    .find(|r| r.name == name && r.is_plane())?;
                Some(PlacedPlane::new(reference.origin(), reference.direction()))
            }
        }
    }

    /// The side view straight onto `name`'s plane (the work plane for `None`), seen from
    /// the side `toward_eye` points to.
    pub(super) fn plane_side_view(
        &self,
        name: Option<&str>,
        toward_eye: DVec3,
    ) -> Option<SideView> {
        let plane = self.plane_for_view(name)?;
        let [right, up, back] = plane.axes_facing(toward_eye);
        Some(SideView::Plane {
            name: name.map(str::to_string),
            right,
            up,
            back,
        })
    }

    /// Keeps the side panes' plane views on their planes: turns a pane whose plane moved
    /// or turned, and gives a pane whose plane is gone its default view back.
    pub(super) fn refresh_plane_views(&mut self) {
        for pane in [PaneId::Top, PaneId::Front, PaneId::Right] {
            let Some(SideView::Plane { name, back, .. }) = self.panes.side_view_of(pane).cloned()
            else {
                continue;
            };
            let now = self
                .plane_side_view(name.as_deref(), back)
                .unwrap_or_else(|| SideView::Standard(pane.side_view().expect("a side pane")));
            if self.panes.side_view_of(pane) != Some(&now) {
                self.panes.set_side_view(pane, now);
            }
        }
    }

    /// Makes side pane `pane` show `view` and fits the model in it.
    pub(super) fn show_side_view(&mut self, pane: PaneId, view: SideView) {
        self.panes.set_side_view(pane, view);
        let mut camera = *self.panes.camera(pane);
        self.scene.fit_camera(&mut camera, self.panes.size(pane));
        self.move_camera(pane, camera);
    }

    /// The menu of a side pane's label: the standard views, the work plane, the reference
    /// planes and the pane's default view; the choice is shown at once.
    pub(super) fn pane_view_menu(&mut self, ui: &mut egui::Ui, pane: PaneId) {
        let Some(current) = self.panes.side_view_of(pane).cloned() else {
            return;
        };
        let toward_eye = self.panes.camera(pane).compute_eye_direction();
        let mut chosen = None;
        ui.label(egui::RichText::new(text_src::label(labels::view::SHOW_IN_PANE)).weak());
        for view in StandardView::ALL {
            let is_current = current == SideView::Standard(view);
            if ui.radio(is_current, view.label()).clicked() {
                chosen = Some(SideView::Standard(view));
            }
        }
        ui.separator();
        let is_on = |name: Option<&str>| matches!(&current, SideView::Plane { name: n, .. } if n.as_deref() == name);
        let work_plane = self.plane_side_view(None, toward_eye);
        if ui
            .add_enabled(
                work_plane.is_some(),
                egui::RadioButton::new(is_on(None), text_src::label(labels::view::WORK_PLANE)),
            )
            .clicked()
        {
            chosen = work_plane;
        }
        let planes: Vec<String> = self.document.as_ref().map_or_else(Vec::new, |d| {
            d.model
                .settings()
                .references
                .iter()
                .filter(|r| r.is_plane())
                .map(|r| r.name.clone())
                .collect()
        });
        for name in planes {
            if ui.radio(is_on(Some(&name)), &name).clicked() {
                chosen = self.plane_side_view(Some(&name), toward_eye);
            }
        }
        ui.separator();
        let default = pane.side_view().expect("a side pane");
        let text = Message::new(labels::view::DEFAULT_VIEW)
            .with("view", default.label())
            .resolve();
        if ui.button(text).clicked() {
            chosen = Some(SideView::Standard(default));
        }
        if let Some(view) = chosen {
            self.show_side_view(pane, view);
            ui.close();
        }
    }

    /// View > Default camera angles > Work plane: looks straight at the work plane from the
    /// side the camera is on, orthographic, the plane's axes right and up, the model fitted.
    pub(super) fn look_at_work_plane(&mut self) {
        let Some(plane) = self.placed_work_plane() else {
            return;
        };
        let (pane, mut to) = self.active_end_camera();
        let [right, up, back] = plane.axes_facing(to.compute_eye_direction());
        to.set_view_axes(right, up, back);
        to.projection = crate::viewport::camera::Projection::Orthographic;
        self.scene.fit_camera(&mut to, self.panes.size(pane));
        self.move_camera(pane, to);
    }

    /// Mesh > Snap to plane, and with `lock` Mesh > Lock to plane: moves the picked points
    /// onto the picked reference plane (else the work plane), as one undo step; locking
    /// also keeps them on it (a reference plane only). The picks stay picked.
    pub(super) fn snap_to_plane(&mut self, lock: bool) {
        let points = self.selection.points().clone();
        let Some((origin, normal, name)) = self.snap_target_plane() else {
            self.notices.post(
                Severity::Note,
                Message::new(report::planes::PICK_POINTS_AND_PLANE),
            );
            return;
        };
        if points.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::planes::PICK_POINTS_AND_PLANE),
            );
            return;
        }
        if lock && name.is_none() {
            self.notices.post(
                Severity::Note,
                Message::new(report::planes::LOCK_NEEDS_REFERENCE),
            );
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        let lock_to = if lock { name.as_deref() } else { None };
        let (commands, n_moved) =
            match commands_to_snap_to_plane(&document.model, &points, origin, normal, lock_to) {
                Ok(done) => done,
                Err(note) => {
                    self.notices.post(Severity::Warning, note);
                    return;
                }
            };
        let reference_name = name.clone();
        let plane_name =
            name.unwrap_or_else(|| text_src::label(labels::planes::WORK_PLANE).to_string());
        if commands.is_empty() {
            self.notices.post(
                Severity::Note,
                Message::new(report::planes::ALREADY_ON).with("plane", &plane_name),
            );
            return;
        }
        let (step, done) = if lock {
            (status::step::LOCK_TO_PLANE, report::planes::LOCKED)
        } else {
            (status::step::SNAP_TO_PLANE, report::planes::SNAPPED)
        };
        let label = Message::new(step).with("plane", &plane_name);
        let is_done = if self.has_step_tree && lock {
            let relation = Relation::on_plane(&plane_name, points.iter().copied().collect());
            self.take_relations(label, vec![relation])
        } else if self.has_step_tree {
            let Some(picked) = self.picked_parts() else {
                return;
            };
            let plane = StepAxis {
                edge: None,
                reference: reference_name,
                at: placed(origin),
                direction: normal,
            };
            self.take_adjustments(label, vec![Adjustment::Snap { picked, plane }])
        } else {
            let selection = self.selection.clone();
            self.apply_edit_selecting(label, commands, selection)
        };
        if is_done {
            self.notices.post(
                Severity::Note,
                Message::new(done)
                    .with("plane", &plane_name)
                    .with_text(
                        "points",
                        Message::new(report::count::POINTS).with("n", points.len()),
                    )
                    .with("n_moved", n_moved),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_snaps_in_the_plane_and_the_axes_face_the_viewer() {
        let plane = PlacedPlane::new(DVec3::new(0.0, 0.0, 2.0), DVec3::Z);
        let snapped = plane.snapped(DVec3::new(0.26, -0.74, 2.0), 0.5);
        assert!((snapped - DVec3::new(0.5, -0.5, 2.0)).length() < 1e-12);
        assert_eq!(plane.axes_facing(DVec3::Z), [DVec3::X, DVec3::Y, DVec3::Z]);
        let [right, up, toward] = plane.axes_facing(-DVec3::Z);
        assert_eq!(toward, -DVec3::Z);
        assert!(
            (right.cross(up) - toward).length() < 1e-12,
            "still right-handed"
        );
    }
}
