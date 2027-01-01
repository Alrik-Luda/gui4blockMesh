//! Pre-export checks: everything worth telling the user before the file is written.

use std::collections::{BTreeMap, BTreeSet};

use glam::DVec3;
use mesh_model::{BlockMeshModel, ElementKey, ElementState, FaceId, FaceKind, LineShape, VertexId};

use super::{ExportPlan, format};
use crate::{Issue, IssueKind, Severity};
use text_src::{Message, ReportId, report};

/// Collects all findings for the model under the given plan.
pub(crate) fn collect_issues(model: &BlockMeshModel, plan: &ExportPlan) -> Vec<Issue> {
    let mut issues = Vec::new();
    check_blocks(model, plan, &mut issues);
    check_faces(model, plan, &mut issues);
    check_names(model, plan, &mut issues);
    check_geometry(model, plan, &mut issues);
    check_patches(model, plan, &mut issues);
    check_edge_shapes(model, plan, &mut issues);
    super::coupled_checks::check_couplings(
        model,
        plan,
        &super::write::patches_in_write_order(model),
        &mut issues,
    );
    super::non_conformal::check_couples(model, &mut issues);
    super::shared_edges::check_shared_edges(model, plan, &mut issues);
    super::block_checks::check_block_shapes(model, plan, &mut issues);
    super::block_checks::check_shared_faces(plan, &mut issues);
    super::block_checks::check_points(model, plan, &mut issues);
    super::block_checks::check_sweep_faces(model, &mut issues);
    super::block_checks::check_two_dimensional(model, plan, &mut issues);
    super::block_checks::check_cell_total(model, plan, &mut issues);
    super::grading_checks::check_grading_values(model, plan, &mut issues);
    super::grading_checks::check_steep_grading(model, plan, &mut issues);
    super::grading_checks::check_cell_size_jumps(model, plan, &mut issues);
    super::quality_checks::check_symmetry_planes(model, &mut issues);
    super::quality_checks::check_wedges(model, &mut issues);
    super::quality_checks::check_merge_pairs(model, &mut issues);
    super::quality_checks::check_aspect_ratio(model, plan, &mut issues);
    issues
}

fn push(
    issues: &mut Vec<Issue>,
    severity: Severity,
    kind: IssueKind,
    subject: Option<ElementKey>,
    message: Message<ReportId>,
) {
    issues.push(Issue {
        severity,
        kind,
        subject,
        message,
    });
}

/// Blocks that are missing, broken or leave nothing to write.
fn check_blocks(model: &BlockMeshModel, plan: &ExportPlan, issues: &mut Vec<Issue>) {
    if plan.blocks.is_empty() {
        push(
            issues,
            Severity::Error,
            IssueKind::NoBlocks,
            None,
            Message::new(report::check::NO_BLOCKS),
        );
    }
    for block in &plan.blocks {
        if has_diagonal_collapse(&block.face_corners) {
            push(
                issues,
                Severity::Error,
                IssueKind::DiagonalCollapse,
                Some(ElementKey::Block(block.id)),
                Message::new(report::check::DIAGONAL_COLLAPSE).with("block", block.id),
            );
        }
    }
    let written: BTreeSet<_> = plan.blocks.iter().map(|b| b.id).collect();
    for (id, _) in model.iter_blocks() {
        let key = Some(ElementKey::Block(id));
        if !written.contains(&id) {
            push(
                issues,
                Severity::Error,
                IssueKind::BlockNotWritable,
                key,
                Message::new(report::check::BLOCK_NOT_WRITABLE).with("id", id),
            );
        } else if model.block_state(id) == Some(ElementState::Broken) {
            push(
                issues,
                Severity::Warning,
                IssueKind::BrokenBlock,
                key,
                Message::new(report::check::BROKEN_BLOCK).with("id", id),
            );
        }
    }
}

/// Broken faces and projected or swept faces no block uses.
fn check_faces(model: &BlockMeshModel, plan: &ExportPlan, issues: &mut Vec<Issue>) {
    for (id, face) in model.iter_faces() {
        let key = Some(ElementKey::Face(id));
        if model.face_state(id) == Some(ElementState::Broken) {
            push(
                issues,
                Severity::Warning,
                IssueKind::BrokenFace,
                key.clone(),
                Message::new(report::check::BROKEN_FACE).with("id", id),
            );
        }
        let is_special = !matches!(face.kind, FaceKind::Plain);
        if is_special
            && plan.is_loop_writable(&face.vertices)
            && plan.count_blocks_using_loop(&face.vertices) == 0
        {
            push(
                issues,
                Severity::Note,
                IssueKind::FaceNotUsedByBlock,
                key,
                Message::new(report::check::FACE_NOT_USED_BY_BLOCK).with("id", id),
            );
        }
    }
}

/// Names that are unusable as dictionary words, or used twice.
fn check_names(model: &BlockMeshModel, plan: &ExportPlan, issues: &mut Vec<Issue>) {
    for id in &plan.vertices_with_unusable_name {
        push(
            issues,
            Severity::Warning,
            IssueKind::InvalidName,
            Some(ElementKey::Vertex(*id)),
            Message::new(report::check::POINT_NAME_INVALID).with("id", id),
        );
    }
    let mut block_names = BTreeSet::new();
    for block in &plan.blocks {
        let Some(data) = model.block(block.id) else {
            continue;
        };
        if let Some(name) = &data.name {
            if !format::is_valid_word(name) || !block_names.insert(name.clone()) {
                push(
                    issues,
                    Severity::Warning,
                    IssueKind::InvalidName,
                    Some(ElementKey::Block(block.id)),
                    Message::new(report::check::BLOCK_NAME_INVALID)
                        .with("name", name)
                        .with("block", block.id),
                );
            }
        }
        if let Some(zone) = &data.zone {
            if !format::is_valid_word(zone) {
                push(
                    issues,
                    Severity::Warning,
                    IssueKind::InvalidName,
                    Some(ElementKey::Block(block.id)),
                    Message::new(report::check::BLOCK_ZONE_INVALID)
                        .with("zone", zone)
                        .with("block", block.id),
                );
            }
        }
    }
    for patch in model.iter_patches() {
        if !format::is_valid_word(&patch.name) {
            push(
                issues,
                Severity::Error,
                IssueKind::InvalidName,
                Some(ElementKey::Patch(patch.name.clone())),
                Message::new(report::check::PATCH_NAME_INVALID).with("patch_name", &patch.name),
            );
        }
    }
}

/// Geometry references and units.
fn check_geometry(model: &BlockMeshModel, plan: &ExportPlan, issues: &mut Vec<Issue>) {
    let known: BTreeSet<&str> = model
        .settings()
        .geometry
        .iter()
        .map(|g| g.name.as_str())
        .collect();
    let report_unknown = |issues: &mut Vec<Issue>, key: ElementKey, names: &[String]| {
        for name in names.iter().filter(|n| !known.contains(n.as_str())) {
            push(
                issues,
                Severity::Error,
                IssueKind::UnknownGeometry,
                Some(key.clone()),
                Message::new(report::check::UNKNOWN_GEOMETRY).with("name", name),
            );
        }
    };
    for (id, vertex) in model.iter_vertices() {
        report_unknown(issues, ElementKey::Vertex(id), &vertex.projection_geometry);
    }
    for (id, line) in model.iter_lines() {
        if let LineShape::Project(names) | LineShape::ProjectCurve(names) = &line.shape {
            report_unknown(issues, ElementKey::Line(id), names);
        }
    }
    for (id, face) in model.iter_faces() {
        if let FaceKind::Project(name) = &face.kind {
            report_unknown(issues, ElementKey::Face(id), std::slice::from_ref(name));
        }
    }
    for entry in &model.settings().geometry {
        if let geometry::GeometryShape::External { authored_scale, .. } = &entry.shape {
            if ((authored_scale / plan.factor) - 1.0).abs() > 1e-9 {
                push(
                    issues,
                    Severity::Warning,
                    IssueKind::ExternalGeometryUnits,
                    Some(ElementKey::Settings),
                    Message::new(report::check::EXTERNAL_GEOMETRY_UNITS)
                        .with("geometry", &entry.name),
                );
            }
        }
    }
}

/// Cosine of the turn between neighbouring pieces of a spline's control polygon beyond
/// which it counts as turning back on itself (about 150°).
const TURN_BACK_COSINE: f64 = -0.866;

/// The shapes of edges: what OpenFOAM 14's `arcEdge` stops on (a point on the
/// edge's line, "lies on the line of edge"; an angle not above zero), arcs of a full turn or
/// more, and splines whose points coincide or turn back on themselves; and a note on curves
/// of no block, which blockMesh does not get (it would stop: "does not correspond to a block
/// edge").
fn check_edge_shapes(model: &BlockMeshModel, plan: &ExportPlan, issues: &mut Vec<Issue>) {
    let block_edges = plan.block_edges(model);
    for (id, line) in model.iter_lines() {
        let (Some(start), Some(end)) = (model.vertex(line.start), model.vertex(line.end)) else {
            continue;
        };
        if !plan.is_loop_writable(&[line.start, line.end]) {
            continue;
        }
        let ends = (start.world_position, end.world_position);
        let key = (line.start.min(line.end), line.start.max(line.end));
        let is_written = match &line.shape {
            LineShape::Straight => false,
            LineShape::Spline(p) | LineShape::PolyLine(p) | LineShape::BSpline(p) => !p.is_empty(),
            _ => true,
        };
        let is_on_no_block = is_written && !block_edges.is_empty() && !block_edges.contains(&key);
        let finding = if is_on_no_block {
            Some((Severity::Note, report::check::CURVE_OF_NO_BLOCK))
        } else {
            shape_finding(ends, &line.shape)
        };
        let Some((severity, id_of_text)) = finding else {
            continue;
        };
        let name = format!("{}–{}", plan.label(line.start), plan.label(line.end));
        let mut message = Message::new(id_of_text).with("name", name);
        if let LineShape::ArcAngleAxis { angle_deg, .. } = &line.shape {
            message = message.with("angle_deg", angle_deg);
        }
        let subject = Some(ElementKey::Line(id));
        push(issues, severity, IssueKind::EdgeShape, subject, message);
    }
}

/// What is wrong with the shape of an edge between two points, if anything is.
fn shape_finding((p, q): (DVec3, DVec3), shape: &LineShape) -> Option<(Severity, ReportId)> {
    match shape {
        LineShape::ArcThroughPoint(_) => (mesh_model::arc_geometry(p, q, shape).is_none())
            .then_some((Severity::Error, report::check::ARC_POINT_ON_LINE)),
        LineShape::ArcAngleAxis { angle_deg, axis } => {
            let is_flat = || {
                mesh_model::arc_geometry(p, q, shape)
                    .is_none_or(|arc| arc.radius <= p.distance(q) * 1e-9)
            };
            if angle_deg.is_nan() || *angle_deg <= 0.0 {
                Some((Severity::Error, report::check::ARC_ANGLE_NOT_POSITIVE))
            } else if axis.length() == 0.0 {
                Some((Severity::Error, report::check::ARC_ZERO_AXIS))
            } else if *angle_deg >= 360.0 {
                Some((Severity::Warning, report::check::ARC_FULL_TURN))
            } else if is_flat() {
                Some((Severity::Warning, report::check::ARC_AXIS_ALONG_EDGE))
            } else {
                None
            }
        }
        LineShape::Spline(points) | LineShape::PolyLine(points) | LineShape::BSpline(points) => {
            let mut knots = vec![p];
            knots.extend_from_slice(points);
            knots.push(q);
            let lengths = || knots.windows(2).map(|w| w[0].distance(w[1]));
            let scale = lengths().fold(0.0, f64::max);
            let turns_back = |w: &[DVec3]| {
                let (a, b) = ((w[1] - w[0]).normalize(), (w[2] - w[1]).normalize());
                a.dot(b) < TURN_BACK_COSINE
            };
            if scale == 0.0 {
                // blockMesh divides by the length of the curve.
                Some((Severity::Error, report::check::CURVE_IS_A_POINT))
            } else if lengths().any(|length| length <= scale * 1e-9) {
                Some((Severity::Warning, report::check::CURVE_POINTS_COINCIDE))
            } else if knots.windows(3).any(turns_back) {
                Some((Severity::Warning, report::check::CURVE_TURNS_BACK))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Patch membership, neighbours, merge pairs and unassigned outer faces.
fn check_patches(model: &BlockMeshModel, plan: &ExportPlan, issues: &mut Vec<Issue>) {
    let mut patch_of_face: BTreeMap<FaceId, &str> = BTreeMap::new();
    let mut loops_in_patches: Vec<&[VertexId]> = Vec::new();
    for patch in model.iter_patches() {
        let key = ElementKey::Patch(patch.name.clone());
        for face_id in &patch.faces {
            let Some(face) = model.face(*face_id) else {
                continue;
            };
            let writable = plan.is_loop_writable(&face.vertices)
                && plan.count_blocks_using_loop(&face.vertices) > 0
                && face.vertices.len() >= 3;
            if !writable {
                // It is left out, and the rest stands.
                push(
                    issues,
                    Severity::Warning,
                    IssueKind::PatchFaceNotWritable,
                    Some(key.clone()),
                    Message::new(report::check::PATCH_FACE_NOT_WRITABLE)
                        .with("face_id", face_id)
                        .with("patch_name", &patch.name),
                );
                continue;
            }
            if let Some(other) = patch_of_face.insert(*face_id, &patch.name) {
                push(
                    issues,
                    Severity::Error,
                    IssueKind::FaceInTwoPatches,
                    Some(key.clone()),
                    Message::new(report::check::FACE_IN_TWO_PATCHES)
                        .with("face_id", face_id)
                        .with("other", other)
                        .with("patch_name", &patch.name),
                );
            }
            if plan.count_blocks_using_loop(&face.vertices) >= 2 {
                push(
                    issues,
                    Severity::Error,
                    IssueKind::InternalFaceInPatch,
                    Some(key.clone()),
                    Message::new(report::check::INTERNAL_FACE_IN_PATCH)
                        .with("face_id", face_id)
                        .with("patch_name", &patch.name),
                );
            }
            loops_in_patches.push(&face.vertices);
        }
    }
    for (master, slave) in &model.settings().merge_patch_pairs {
        for name in [master, slave] {
            if model.patch(name).is_none() {
                push(
                    issues,
                    Severity::Error,
                    IssueKind::MergePairUnknownPatch,
                    Some(ElementKey::Settings),
                    Message::new(report::check::MERGE_PAIR_UNKNOWN_PATCH).with("name", name),
                );
            }
        }
    }
    let n_unassigned = count_unassigned_outer_faces(plan, &loops_in_patches);
    if n_unassigned > 0 {
        let faces = Message::new(report::count::OUTER_FACES).with("n", n_unassigned);
        let (severity, message) = match &model.settings().default_patch {
            Some(default) => (
                Severity::Note,
                Message::new(report::check::UNASSIGNED_FACES_TO_DEFAULT_PATCH)
                    .with_text("outer_faces", faces)
                    .with("patch", &default.name),
            ),
            None => (
                Severity::Warning,
                Message::new(report::check::UNASSIGNED_FACES_TO_DEFAULT_FACES)
                    .with_text("outer_faces", faces),
            ),
        };
        push(issues, severity, IssueKind::UnassignedFaces, None, message);
    }
}

/// Outer block faces (used by exactly one written block) that no patch contains.
fn count_unassigned_outer_faces(plan: &ExportPlan, loops_in_patches: &[&[VertexId]]) -> usize {
    let key_of = |loop_ids: &[VertexId]| {
        let mut key = loop_ids.to_vec();
        key.sort();
        key
    };
    let mut use_count: BTreeMap<Vec<VertexId>, usize> = BTreeMap::new();
    for block in &plan.blocks {
        for loop_ids in block.face_loops.iter().filter(|l| l.len() >= 3) {
            *use_count.entry(key_of(loop_ids)).or_default() += 1;
        }
    }
    let assigned: BTreeSet<Vec<VertexId>> = loops_in_patches.iter().map(|l| key_of(l)).collect();
    use_count
        .iter()
        .filter(|(key, count)| **count == 1 && !assigned.contains(*key))
        .count()
}

/// True if any face repeats a corner onto the one diagonally opposite (`0 1 0 3`).
///
/// The model refuses to build such a block, so this guards against files that were imported or
/// edited by hand.
fn has_diagonal_collapse(face_corners: &[[VertexId; 4]; 6]) -> bool {
    face_corners.iter().any(|c| c[0] == c[2] || c[1] == c[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces_of(corner: [u64; 4]) -> [[VertexId; 4]; 6] {
        [corner.map(VertexId); 6]
    }

    #[test]
    fn collapse_onto_a_neighbour_is_legal() {
        assert!(!has_diagonal_collapse(&faces_of([0, 1, 2, 0])));
        assert!(!has_diagonal_collapse(&faces_of([1, 1, 2, 3])));
        assert!(!has_diagonal_collapse(&faces_of([0, 2, 2, 3])));
    }

    #[test]
    fn collapse_onto_the_diagonal_is_illegal() {
        assert!(has_diagonal_collapse(&faces_of([0, 1, 0, 3])));
        assert!(has_diagonal_collapse(&faces_of([0, 1, 2, 1])));
    }
}
