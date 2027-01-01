//! Faces: their area, how even they are, and the limits on that.

use super::Positions;
use crate::curve::sample_line_shape_evenly;
use crate::element::LineShape;
use crate::ids::VertexId;
use crate::model::BlockMeshModel;
use crate::relations::{AreaLimits, Relation};
use crate::surface::{CoonsPatch, Polyline};
use glam::DVec3;
use text_src::{Message, ReportId, report};

/// The side of a face from corner `a` to corner `b`: its edge sampled the way blockMesh
/// evaluates it, the straight line if no edge joins them, or the corner alone for a
/// collapsed side.
pub(super) fn face_side(
    at: &impl Positions,
    a: VertexId,
    b: VertexId,
    samples: usize,
) -> Option<Polyline> {
    let (pa, pb) = (at.point(a)?, at.point(b)?);
    if a == b {
        return Some(Polyline::new(vec![pa]));
    }
    let Some(id) = at.model().find_line_between(a, b) else {
        return Some(Polyline::new(vec![pa, pb]));
    };
    let (start, end, shape) = at.edge(id)?;
    let mut points = sample_line_shape_evenly(start, end, &shape, samples);
    if at.model().line(id)?.start != a {
        points.reverse();
    }
    Some(Polyline::new(points))
}

/// The surface blockMesh spans between the four sides of the face with `corners` (in loop
/// order; a collapsed face repeats a corner).
pub(super) fn face_patch(
    at: &impl Positions,
    corners: &[VertexId],
    samples: usize,
) -> Option<CoonsPatch> {
    let [c0, c1, c2, c3] = corners[..] else {
        return None;
    };
    CoonsPatch::new(
        face_side(at, c0, c1, samples)?,
        face_side(at, c1, c2, samples)?,
        face_side(at, c3, c2, samples)?,
        face_side(at, c0, c3, samples)?,
    )
}

/// The vector area of the closed loop through `points` (half the sum of the cross products
/// of neighbours): its length is the area of a flat loop, and of the loop's shadow on its
/// best plane otherwise.
pub(super) fn loop_vector_area(points: &[DVec3]) -> DVec3 {
    let n = points.len();
    0.5 * (0..n)
        .map(|i| points[i].cross(points[(i + 1) % n]))
        .sum::<DVec3>()
}

/// The outline of the face with `corners`: its sides one after the other, each corner once.
pub(super) fn face_outline(
    at: &impl Positions,
    corners: &[VertexId],
    samples: usize,
) -> Option<Vec<DVec3>> {
    let mut outline = Vec::new();
    for i in 0..corners.len() {
        let side = face_side(at, corners[i], corners[(i + 1) % corners.len()], samples)?;
        let points = side.points();
        outline.extend_from_slice(&points[..points.len().saturating_sub(1).max(1)]);
    }
    outline.dedup();
    Some(outline)
}

/// How much more the surface of `patch` is than its outline's shadow, on an `n` × `n` grid
/// (each cell as two triangles): zero for a flat face, the bulge of a twisted one.
pub(super) fn patch_bulge(patch: &CoonsPatch, n: usize) -> f64 {
    let grid = patch.grid(n, n);
    let at = |i: usize, j: usize| grid[i + j * (n + 1)];
    let mut surface = 0.0;
    for j in 0..n {
        for i in 0..n {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            surface += 0.5 * ((b - a).cross(c - a).length() + (c - a).cross(d - a).length());
        }
    }
    let mut border: Vec<DVec3> = (0..=n).map(|i| at(i, 0)).collect();
    border.extend((1..=n).map(|j| at(n, j)));
    border.extend((0..n).rev().map(|i| at(i, n)));
    border.extend((1..n).rev().map(|j| at(0, j)));
    surface - loop_vector_area(&border).length()
}

/// The geometric area of the face with `corners` (in loop order; a collapsed face repeats a
/// corner): the surface blockMesh spans between its edges, not the cells the mesh will have.
/// It is the area inside the face's outline (its edges evaluated as blockMesh does), plus
/// the bulge of a face that is not flat (on the Coons patch between the edges). Each part is
/// worked out twice, the second time with every piece halved, and the two combined
/// (Richardson extrapolation): exact for a flat face with straight edges, within about 1e-8
/// for an arc side.
pub fn face_area(at: &impl Positions, corners: &[VertexId]) -> Option<f64> {
    let extrapolated = |coarse: f64, fine: f64| fine + (fine - coarse) / 3.0;
    let outline = |samples| -> Option<f64> {
        Some(loop_vector_area(&face_outline(at, corners, samples)?).length())
    };
    let bulge =
        |samples| -> Option<f64> { Some(patch_bulge(&face_patch(at, corners, samples)?, samples)) };
    let flat = extrapolated(outline(OUTLINE_SAMPLES)?, outline(2 * OUTLINE_SAMPLES)?);
    if has_no_bulge(at, corners) {
        return Some(flat);
    }
    let extra = extrapolated(bulge(BULGE_GRID)?, bulge(2 * BULGE_GRID)?);
    Some(flat + extra)
}

/// True if the face with `corners` has straight sides, no dent and lies in a plane: then its
/// area is that inside its outline, and the grid that measures a bulge can be left out.
pub(super) fn has_no_bulge(at: &impl Positions, corners: &[VertexId]) -> bool {
    let is_side_straight = |i: usize| {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        let shape = at
            .model()
            .find_line_between(a, b)
            .and_then(|id| at.edge(id));
        a == b || shape.is_none_or(|(_, _, shape)| *shape == LineShape::Straight)
    };
    let points: Option<Vec<DVec3>> = corners.iter().map(|id| at.point(*id)).collect();
    let Some(&[p0, p1, p2, p3]) = points
        .as_deref()
        .and_then(|p| <&[DVec3; 4]>::try_from(p).ok())
    else {
        return false;
    };
    let normal = (p2 - p0).cross(p3 - p1);
    let size = p0.distance(p2).max(p1.distance(p3));
    if normal.length() <= FLAT_SHARE * size * size {
        return false;
    }
    let up = normal.normalize();
    let height = (p1 - p0).dot(up).abs();
    let turns_on = |a: DVec3, b: DVec3, c: DVec3| (b - a).cross(c - b).dot(up) >= 0.0;
    height <= FLAT_SHARE * size
        && turns_on(p0, p1, p2)
        && turns_on(p1, p2, p3)
        && turns_on(p2, p3, p0)
        && turns_on(p3, p0, p1)
        && (0..4).all(is_side_straight)
}

/// How far the face with `corners` is from a square, as the area relations limit it: its
/// aspect ratio (the mean length of one pair of opposite sides over the other's, the larger
/// on top) and its smallest corner angle in degrees (a collapsed corner left out). Sides are
/// measured as chords.
pub fn face_shape(at: &impl Positions, corners: &[VertexId]) -> Option<(f64, f64)> {
    let [c0, c1, c2, c3] = corners[..] else {
        return None;
    };
    let p = [at.point(c0)?, at.point(c1)?, at.point(c2)?, at.point(c3)?];
    let across_u = 0.5 * (p[0].distance(p[1]) + p[3].distance(p[2]));
    let across_v = 0.5 * (p[0].distance(p[3]) + p[1].distance(p[2]));
    let (long, short) = (across_u.max(across_v), across_u.min(across_v));
    let aspect = if short > 0.0 {
        long / short
    } else {
        f64::INFINITY
    };
    let mut smallest = 180.0_f64;
    for i in 0..4 {
        let corner = p[i];
        let (before, after) = (p[(i + 3) % 4], p[(i + 1) % 4]);
        let (to_before, to_after) = (before - corner, after - corner);
        if to_before.length() == 0.0 || to_after.length() == 0.0 {
            continue;
        }
        smallest = smallest.min(to_before.angle_between(to_after).to_degrees());
    }
    Some((aspect, smallest))
}

/// Why an area relation may not hold its faces as `after` has them: a face stretched past
/// `limits.max_aspect_ratio` or pinched under `limits.min_corner_angle_deg` that is
/// worse off than in `before` (a face drawn past a limit may stay so, or get better).
/// `None` for the other kinds, and when every face is within bounds.
pub fn face_limit_problem(
    relation: &Relation,
    before: &impl Positions,
    after: &impl Positions,
    limits: AreaLimits,
) -> Option<Message<ReportId>> {
    if !relation.kind.takes_faces() {
        return None;
    }
    // A shape must get worse by more than rounding to count.
    const WORSE_BY: f64 = 1e-9;
    relation.points.chunks_exact(4).find_map(|corners| {
        let (aspect, angle) = face_shape(after, corners)?;
        let (aspect_was, angle_was) = face_shape(before, corners).unwrap_or((1.0, 90.0));
        if aspect > limits.max_aspect_ratio && aspect > aspect_was * (1.0 + WORSE_BY) {
            return Some(
                Message::new(report::relations::FACE_TOO_STRETCHED)
                    .with("face", face_text(corners))
                    .with("ratio", text_src::numbers::significant(aspect, 3))
                    .with(
                        "limit",
                        text_src::numbers::significant(limits.max_aspect_ratio, 3),
                    ),
            );
        }
        if angle < limits.min_corner_angle_deg && angle < angle_was - WORSE_BY {
            return Some(
                Message::new(report::relations::FACE_TOO_PINCHED)
                    .with("face", face_text(corners))
                    .with("angle", text_src::numbers::significant(angle, 3))
                    .with(
                        "limit",
                        text_src::numbers::significant(limits.min_corner_angle_deg, 3),
                    ),
            );
        }
        None
    })
}

/// A face's corners as the messages name it: `(1 2 3 4)`.
pub(super) fn face_text(corners: &[VertexId]) -> String {
    crate::ids::point_list(corners)
}

/// Why the faces of an area relation cannot have it, if they cannot: a face with fewer
/// than three corners, a face named twice, or a side projected onto geometry.
pub(super) fn face_problem(
    relation: &Relation,
    model: &BlockMeshModel,
) -> Option<Message<ReportId>> {
    if relation.points.len() % 4 != 0 {
        return Some(
            Message::new(report::relations::KIND_TAKES)
                .with("relation", relation.kind.label())
                .with_text("picks", relation.kind.takes()),
        );
    }
    let mut seen: Vec<Vec<VertexId>> = Vec::new();
    for corners in relation.points.chunks(4) {
        let mut distinct = corners.to_vec();
        distinct.sort();
        distinct.dedup();
        if distinct.len() < 3 {
            return Some(
                Message::new(report::relations::FACE_NOT_CLOSED).with("face", face_text(corners)),
            );
        }
        if seen.contains(&distinct) {
            return Some(Message::new(report::relations::FACE_NAMED_TWICE));
        }
        seen.push(distinct);
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            let is_projected = model
                .find_line_between(a, b)
                .and_then(|id| model.line(id))
                .is_some_and(|line| {
                    matches!(
                        line.shape,
                        LineShape::Project(_) | LineShape::ProjectCurve(_)
                    )
                });
            if is_projected {
                return Some(
                    Message::new(report::relations::FACE_PROJECTED)
                        .with("face", face_text(corners)),
                );
            }
        }
    }
    None
}

/// How far out of its plane a corner of a face may be, as a share of the face's size, for
/// [`has_no_bulge`]: the bulge grows with the square of it, so it stays below rounding.
pub(super) const FLAT_SHARE: f64 = 2e-7;

/// The cells per side of the surface grid that measures a face's bulge in the coarser
/// evaluation; the finer takes twice as many. Flat faces have none, so it can be coarse.
pub(super) const BULGE_GRID: usize = 16;

/// The pieces per quarter circle or spline segment of a face's outline in the coarser of the
/// two area evaluations ([`face_area`]); the finer takes twice as many.
pub(super) const OUTLINE_SAMPLES: usize = 32;
