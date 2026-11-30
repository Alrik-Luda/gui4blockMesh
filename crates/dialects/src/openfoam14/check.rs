//! Pre-export checks: everything worth telling the user before the file is written.

use std::collections::{BTreeMap, BTreeSet};

use diagnostics::count_text;
use mesh_model::{BlockMeshModel, ElementKey, ElementState, FaceId, FaceKind, LineShape, VertexId};

use super::{ExportPlan, format};
use crate::{Issue, IssueKind, Severity};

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
    super::block_checks::check_points(model, plan, &mut issues);
    super::block_checks::check_sweep_faces(model, &mut issues);
    super::block_checks::check_two_dimensional(model, plan, &mut issues);
    super::grading_checks::check_grading_values(model, plan, &mut issues);
    super::grading_checks::check_steep_grading(model, plan, &mut issues);
    super::grading_checks::check_cell_size_jumps(model, plan, &mut issues);
    issues
}

fn push(
    issues: &mut Vec<Issue>,
    severity: Severity,
    kind: IssueKind,
    subject: Option<ElementKey>,
    message: String,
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
            "There is no block that can be written; blockMesh needs at least one.".into(),
        );
    }
    for block in &plan.blocks {
        if has_diagonal_collapse(&block.face_corners) {
            push(
                issues,
                Severity::Error,
                IssueKind::DiagonalCollapse,
                Some(ElementKey::Block(block.id)),
                format!(
                    "Block {} collapses a corner onto the diagonally opposite corner of a face; only collapses onto a neighbouring corner are valid.",
                    block.id
                ),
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
                format!("Block {id} uses a deleted point and is left out of the file."),
            );
        } else if model.block_state(id) == Some(ElementState::Broken) {
            push(
                issues,
                Severity::Warning,
                IssueKind::BrokenBlock,
                key,
                format!(
                    "Block {id} lost a line, face or point that was not redrawn; it is written from its corner points."
                ),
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
                format!("Face {id} lost a line or point that was not redrawn."),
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
                format!("Face {id} is projected or swept but no block uses it; it is left out."),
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
            format!(
                "The name of point {id} is not a valid unique word; its index is used instead."
            ),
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
                    format!(
                        "The name `{name}` of block {} is not a valid unique word; it is left out.",
                        block.id
                    ),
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
                    format!(
                        "The zone `{zone}` of block {} is not a valid word; it is left out.",
                        block.id
                    ),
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
                format!(
                    "The patch name `{}` is not a valid dictionary word.",
                    patch.name
                ),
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
                format!("`project` refers to the undefined geometry `{name}`."),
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
                    format!(
                        "Geometry `{}` is kept in its original units and is not rescaled; exporting with a different scale shifts it relative to the mesh.",
                        entry.name
                    ),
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
/// more, and splines whose points coincide or turn back on themselves.
fn check_edge_shapes(model: &BlockMeshModel, plan: &ExportPlan, issues: &mut Vec<Issue>) {
    for (id, line) in model.iter_lines() {
        let (Some(start), Some(end)) = (model.vertex(line.start), model.vertex(line.end)) else {
            continue;
        };
        if !plan.is_loop_writable(&[line.start, line.end]) {
            continue;
        }
        let (p, q) = (start.world_position, end.world_position);
        let name = format!("{}–{}", plan.label(line.start), plan.label(line.end));
        let mut report = |severity, message: String| {
            push(
                issues,
                severity,
                IssueKind::EdgeShape,
                Some(ElementKey::Line(id)),
                message,
            );
        };
        match &line.shape {
            LineShape::ArcThroughPoint(_) => {
                if mesh_model::arc_geometry(p, q, &line.shape).is_none() {
                    report(
                        Severity::Error,
                        format!(
                            "The arc of edge {name} has its point on the line of the edge; blockMesh stops (\"lies on the line of edge\"). Move the point off the line."
                        ),
                    );
                }
            }
            LineShape::ArcAngleAxis { angle_deg, axis } => {
                if angle_deg.is_nan() || *angle_deg <= 0.0 {
                    report(
                        Severity::Error,
                        format!(
                            "The arc of edge {name} turns by {angle_deg}°; OpenFOAM 14 takes only angles above 0 (turn the other way with the opposite axis)."
                        ),
                    );
                } else if axis.length() == 0.0 {
                    report(
                        Severity::Error,
                        format!("The arc of edge {name} has a zero axis; it cannot be built."),
                    );
                } else if *angle_deg >= 360.0 {
                    report(
                        Severity::Warning,
                        format!(
                            "The arc of edge {name} turns by {angle_deg}°, a full turn or more."
                        ),
                    );
                } else if mesh_model::arc_geometry(p, q, &line.shape)
                    .is_none_or(|arc| arc.radius <= p.distance(q) * 1e-9)
                {
                    report(
                        Severity::Warning,
                        format!(
                            "The arc of edge {name} has its axis along the edge, so blockMesh makes it a straight line."
                        ),
                    );
                }
            }
            LineShape::Spline(points)
            | LineShape::PolyLine(points)
            | LineShape::BSpline(points) => {
                let mut knots = vec![p];
                knots.extend_from_slice(points);
                knots.push(q);
                let scale = knots
                    .windows(2)
                    .map(|w| w[0].distance(w[1]))
                    .fold(0.0, f64::max);
                if knots
                    .windows(2)
                    .any(|w| w[0].distance(w[1]) <= scale * 1e-9)
                {
                    report(
                        Severity::Warning,
                        format!("Two neighbouring points of the curved edge {name} coincide."),
                    );
                } else if knots.windows(3).any(|w| {
                    let (a, b) = ((w[1] - w[0]).normalize(), (w[2] - w[1]).normalize());
                    a.dot(b) < TURN_BACK_COSINE
                }) {
                    report(
                        Severity::Warning,
                        format!(
                            "The curved edge {name} turns back on itself at one of its points; check their order."
                        ),
                    );
                }
            }
            _ => {}
        }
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
                push(
                    issues,
                    Severity::Error,
                    IssueKind::PatchFaceNotWritable,
                    Some(key.clone()),
                    format!(
                        "Face {face_id} of patch `{}` is not part of any writable block and is left out.",
                        patch.name
                    ),
                );
                continue;
            }
            if let Some(other) = patch_of_face.insert(*face_id, &patch.name) {
                push(
                    issues,
                    Severity::Error,
                    IssueKind::FaceInTwoPatches,
                    Some(key.clone()),
                    format!(
                        "Face {face_id} is listed in the patches `{other}` and `{}`; blockMesh fails on a face that already belongs to another patch.",
                        patch.name
                    ),
                );
            }
            if plan.count_blocks_using_loop(&face.vertices) >= 2 {
                push(
                    issues,
                    Severity::Error,
                    IssueKind::InternalFaceInPatch,
                    Some(key.clone()),
                    format!(
                        "Face {face_id} of patch `{}` lies between two blocks; blockMesh fails on an internal face in a patch.",
                        patch.name
                    ),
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
                    format!("`mergePatchPairs` names the missing patch `{name}`."),
                );
            }
        }
    }
    let n_unassigned = count_unassigned_outer_faces(plan, &loops_in_patches);
    if n_unassigned > 0 {
        let (severity, target) = match &model.settings().default_patch {
            Some(default) => (
                Severity::Note,
                format!("the default patch `{}`", default.name),
            ),
            None => (
                Severity::Warning,
                "blockMesh's automatic `defaultFaces` patch (type empty)".to_string(),
            ),
        };
        push(
            issues,
            severity,
            IssueKind::UnassignedFaces,
            None,
            format!(
                "{} without a patch, going to {target}.",
                count_text(n_unassigned, "outer face", "outer faces")
            ),
        );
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
