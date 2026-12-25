//! Local coordinates for the transform tools.
//!
//! Off (the default), the transform tools work along the world's X, Y and Z. On, they work
//! in a frame the picks give: a face's frame (the system's up axis along its normal, x
//! along its first side, centred at the face's centre), a reference plane's (up along its
//! normal), an edge's or a reference axis's (up along it). Points alone give no frame, so
//! the tools stay in world coordinates for them. The gizmo, the axis and plane locks, the
//! snapping along a lock and the tool dialog's Δ, angle and factor fields all follow the
//! frame; absolute positions stay world positions. Switching to local puts the pivot at
//! the face's centre.

use glam::{DMat3, DVec3};
use mesh_model::loop_normal;

use super::ViewportApp;
use crate::editing::patches::faces_of_keys;
use crate::editing::transform::local_frame;
use crate::selection::ElementKind;

impl ViewportApp {
    /// The index of the system's up axis (1 for Y, 2 for Z).
    fn up_axis_index(&self) -> usize {
        let up = self.panes.main().up_axis.vector();
        (0..3)
            .max_by(|a, b| up[*a].abs().total_cmp(&up[*b].abs()))
            .expect("three")
    }

    /// The local frame the picks give, and where it sits (a face's centre, a plane's or
    /// axis's point, an edge's middle); `None` for points alone or nothing picked. A picked
    /// face comes first, then a reference plane, an edge, a reference axis.
    pub(super) fn picks_local_frame(&self) -> Option<(DMat3, DVec3)> {
        let model = &self.document.as_ref()?.model;
        let up = self.up_axis_index();
        let position = |id| model.vertex(id).map(|v| v.world_position);
        let picks = self
            .selection
            .in_pick_order(&[ElementKind::Face, ElementKind::Line]);
        let face = picks.iter().find(|(kind, _)| *kind == ElementKind::Face);
        if let Some((_, key)) = face
            && let Some((id, _)) = faces_of_keys(model, std::slice::from_ref(key)).first()
            && let Some(face) = model.face(*id)
        {
            let corners: Vec<DVec3> = face.vertices.iter().filter_map(|v| position(*v)).collect();
            let normal = loop_normal(&corners)?;
            let toward = corners.get(1).zip(corners.first()).map(|(b, a)| *b - *a);
            let centre = corners.iter().sum::<DVec3>() / corners.len() as f64;
            return Some((local_frame(normal, toward, up)?, centre));
        }
        let references = &model.settings().references;
        let picked = |want_plane: bool| {
            references.iter().find(|r| {
                r.is_plane() == want_plane && self.selection.references().contains(&r.name)
            })
        };
        if let Some(plane) = picked(true) {
            return Some((local_frame(plane.direction(), None, up)?, plane.origin()));
        }
        let edge = picks.iter().find(|(kind, _)| *kind == ElementKind::Line);
        if let Some((_, key)) = edge
            && let [a, b] = key.as_slice()
            && let (Some(a), Some(b)) = (position(*a), position(*b))
        {
            return Some((local_frame(b - a, None, up)?, (a + b) / 2.0));
        }
        let axis = picked(false)?;
        Some((local_frame(axis.direction(), None, up)?, axis.origin()))
    }

    /// The frame the transform tools work in: the picks' local frame while local
    /// coordinates are on and the picks give one, else the world's.
    pub(super) fn transform_axes(&self) -> DMat3 {
        if !self.transform.is_local {
            return DMat3::IDENTITY;
        }
        self.picks_local_frame()
            .map_or(DMat3::IDENTITY, |(axes, _)| axes)
    }

    /// True while the transform tools work in a local frame (on, and the picks give one).
    pub(super) fn is_transform_local(&self) -> bool {
        self.transform.is_local && self.picks_local_frame().is_some()
    }

    /// Switches local coordinates on or off. On, with a face picked, the pivot goes to the
    /// face's centre, so the frame sits on the face.
    pub(super) fn toggle_local_frame(&mut self) {
        self.transform.is_local = !self.transform.is_local;
        if self.has_step_tree {
            // A step keeps the axes it was made with.
            self.close_transform_step();
        }
        if self.transform.is_local
            && let Some((_, at)) = self.picks_local_frame()
        {
            let selection = self.selection.clone();
            self.transform.set_pivot(at, &selection);
        }
    }
}
