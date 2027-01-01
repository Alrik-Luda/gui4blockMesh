//! Tutorial 8, "A small turbine", in the parts of its text: the stator (the inlet pipe and the
//! hub cap), the rotor, and the outlet with the patches, the couples and the export.
//!
//! Lengths are in millimetres, the axis is z and the flow runs along +z.

mod outlet;
mod rotor;
mod stator;

use glam::DVec3;
use mesh_model::relations::RelationKind;
use mesh_model::{BlockId, VertexId};

use super::super::super::{Stage, Step};
use super::super::kit::{self, AxisThrough};
use super::super::{model, with};
use crate::input::shortcuts::{EdgeShapeChoice, InputAction};
use crate::selection::ElementKind;

/// The turbine's axis.
const AXIS: AxisThrough = AxisThrough {
    axis: 2,
    point: [0.0; 3],
};
/// The inlet face of the first stretch of pipe.
const Z_INLET: f64 = -100.0;
/// The rotor's interfaces.
const Z_ROTOR_IN: f64 = 60.0;
const Z_ROTOR_OUT: f64 = 110.0;
/// The end of the outlet ring before the extension.
const Z_OUTLET: f64 = 210.0;

/// The tutorial.
pub(super) fn steps() -> Vec<Step> {
    let parts = [stator::steps(), rotor::steps(), outlet::steps()];
    parts.into_iter().flatten().collect()
}

/// The distance of `p` from the axis.
fn radius(p: DVec3) -> f64 {
    p.truncate().length()
}

/// The angle of `p` about the axis, in degrees.
fn angle(p: DVec3) -> f64 {
    p.y.atan2(p.x).to_degrees()
}

/// True if `p` lies at height `z`.
fn is_at(p: DVec3, z: f64) -> bool {
    (p.z - z).abs() < 1e-3
}

/// The blocks between the heights `from` and `to`.
fn between(stage: &Stage<'_>, from: f64, to: f64) -> Vec<BlockId> {
    kit::blocks_where(stage, |p| p.z > from && p.z < to)
}

/// The points of `blocks` that pass `keep`, each once.
fn points_of(stage: &Stage<'_>, blocks: &[BlockId], keep: impl Fn(DVec3) -> bool) -> Vec<VertexId> {
    let m = model(stage);
    let corners = blocks
        .iter()
        .flat_map(|id| m.block(*id).expect("a block").vertices);
    let mut points: Vec<VertexId> = corners.filter(|id| keep(kit::place(stage, *id))).collect();
    points.sort();
    points.dedup();
    points
}

/// The outer faces of `blocks` at height `z`.
fn faces_at(stage: &Stage<'_>, blocks: &[BlockId], z: f64) -> Vec<Vec<VertexId>> {
    let points = points_of(stage, blocks, |p| is_at(p, z));
    let mut faces = kit::outer_faces(stage, |p| is_at(p, z));
    faces.retain(|face| face.iter().all(|id| points.contains(id)));
    faces
}

/// Turns the edge from `a` to `b` into an arc, as Mesh > Edge shape > Arc.
fn make_arc(stage: &mut Stage<'_>, a: VertexId, b: VertexId) {
    kit::pick(stage, ElementKind::Line, &[vec![a, b]]);
    stage.act(InputAction::SetEdgeShape(EdgeShapeChoice::Arc));
}

/// A Tangent relation: the edge `partner`, picked first, stays; `curve` follows.
fn tangent(stage: &mut Stage<'_>, partner: [VertexId; 2], curve: [VertexId; 2]) {
    kit::pick(
        stage,
        ElementKind::Line,
        &[Vec::from(partner), Vec::from(curve)],
    );
    stage.app.add_relation(RelationKind::Tangent);
    stage.app.pick.selection.clear();
    stage.quiet();
}

/// Closes what is open and lets go of the picks.
fn tidy() -> Step {
    with(kit::let_go)
}
