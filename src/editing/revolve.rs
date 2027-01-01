//! Revolve: picked points, edges and faces swept about an axis, in equal segments.
//!
//! A face sweeps into a ring of blocks, an edge into a band of faces, a point into a chain
//! of arcs; blocks are not revolved. Each corner of what is picked gets a copy per segment
//! boundary, turned about the axis; a full turn closes on the picked elements themselves. A
//! corner on the axis is not copied: what it would sweep collapses to that point, so a face
//! edge on the axis makes wedge blocks (blockMesh's collapsed hex) and an edge end on the
//! axis makes triangles. The edges the corners sweep are arcs through their turned
//! midpoint, and a curved picked edge (or face side) is copied, turned, onto every boundary.
//!
//! The new blocks take the cells of the blocks they share edges with across the face
//! (`default_cells` where none decides) and `cells_per_segment` along the turn. The picked
//! face's patch goes to the end face of a partial turn; a face that two blocks now share
//! leaves its patch. What makes nothing proper about the axis (a face across it or at right
//! angles to the turn, an edge or a point on the axis, an edge that sweeps along itself) is
//! left out and counted. An edge that is a side of a picked face, or a point that is a
//! corner of a picked edge or face, sweeps with it and adds nothing of its own.

use std::collections::{BTreeMap, BTreeSet};

use glam::DVec3;
use mesh_model::compose::commands_to_add_closed_face;
use mesh_model::{
    BlockMeshModel, FaceId, FaceKind, Line, LineShape, ModelCommand, Vertex, VertexId,
};
use text_src::{Message, ReportId, report};

use super::blocks::{commands_to_add_block_with, right_handed};
use super::patches::{PatchTarget, commands_to_assign};
use super::transform::{PointMap, mapped_shape};
use super::{NewPoint, apply_to_scratch};

/// How close to the axis a corner must be, relative to the picked elements' size, to count
/// as on it.
const ON_AXIS: f64 = 1e-6;

/// The largest turn one block may make, in degrees: a block turned through half a circle or
/// more has its start and end faces in one plane.
pub const MAX_SEGMENT_DEG: f64 = 179.0;

/// What a revolve is: the axis, the turn and how it is split.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Revolution {
    /// A point of the axis (metres).
    pub point: DVec3,
    /// The axis direction (any length).
    pub direction: DVec3,
    /// The whole turn in radians, right-handed about `direction`; ±2π is a full turn.
    pub angle: f64,
    /// Segments along the turn.
    pub segments: u32,
    /// Cells of each block along the turn.
    pub cells_per_segment: u32,
}

impl Revolution {
    /// True for a full turn, which closes on the picked elements.
    pub fn is_full_turn(&self) -> bool {
        (self.angle.abs() - std::f64::consts::TAU).abs() < 1e-9
    }

    /// The fewest segments this turn needs so that no segment turns through
    /// [`MAX_SEGMENT_DEG`] or more.
    pub fn fewest_segments(angle: f64) -> u32 {
        (angle.abs().to_degrees() / MAX_SEGMENT_DEG).ceil().max(1.0) as u32
    }

    /// The turn from the start to boundary `k` (0 to `segments`).
    fn turn_to(&self, k: f64) -> PointMap {
        PointMap::Rotate {
            pivot: self.point,
            axis: self.direction.normalize(),
            angle: self.angle * k / self.segments as f64,
        }
    }
}

/// What is revolved: the picked points, edges (by their ends) and faces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RevolveSource {
    /// Points to sweep into arcs.
    pub points: Vec<VertexId>,
    /// Edges to sweep into faces.
    pub edges: Vec<(VertexId, VertexId)>,
    /// Faces to sweep into blocks.
    pub faces: Vec<FaceId>,
}

impl RevolveSource {
    /// True if nothing is picked.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty() && self.edges.is_empty() && self.faces.is_empty()
    }
}

/// What a revolve makes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Revolved {
    /// The commands, as one undoable step.
    pub commands: Vec<ModelCommand>,
    /// The turned corners: each from its corner, by the number of its boundary.
    pub origins: Vec<NewPoint>,
    /// The new blocks, as corners in blockMesh's order.
    pub blocks: Vec<[VertexId; 8]>,
    /// The new faces swept from edges, as loops.
    pub faces: Vec<Vec<VertexId>>,
    /// The new arcs swept from points, by their ends.
    pub arcs: Vec<(VertexId, VertexId)>,
    /// The end faces of a partial turn, as loops (none for a full turn).
    pub end_faces: Vec<Vec<VertexId>>,
    /// The end edges of a partial turn (none for a full turn).
    pub end_edges: Vec<(VertexId, VertexId)>,
    /// The end points of a partial turn (none for a full turn).
    pub end_points: Vec<VertexId>,
    /// How many of the new blocks are wedges (an edge on the axis).
    pub n_wedges: usize,
    /// Picked elements left out: a face two blocks share, or anything that makes nothing
    /// proper about this axis.
    pub n_skipped: usize,
    /// How many picked elements were swept.
    pub n_swept: usize,
}

/// The commands that revolve `source` of `model` as `revolution` says (see the module
/// text). A note when the turn is too large for its segments or nothing makes anything.
pub fn commands_to_revolve(
    model: &BlockMeshModel,
    source: &RevolveSource,
    revolution: &Revolution,
    default_cells: u32,
) -> Result<Revolved, Message<ReportId>> {
    let Some(axis) = revolution.direction.try_normalize() else {
        return Err(Message::new(report::revolve::NO_DIRECTION));
    };
    if revolution.angle == 0.0 {
        return Err(Message::new(report::revolve::NO_TURN));
    }
    let fewest = Revolution::fewest_segments(revolution.angle);
    if revolution.segments < fewest {
        return Err(Message::new(report::revolve::TOO_FEW_SEGMENTS).with("n", fewest));
    }
    let picked = Picked::of(model, source);
    if picked.faces.is_empty() && picked.edges.is_empty() && picked.points.is_empty() {
        return Err(Message::new(report::revolve::NOTHING_TO_REVOLVE));
    }
    let mut sweep = Sweep::new(model, &picked, *revolution, axis);
    sweep.copy_corners(&picked)?;
    for (face, loop_ids) in &picked.faces {
        sweep.sweep_face(*face, loop_ids, default_cells)?;
    }
    let mut curved: Vec<(VertexId, VertexId)> = picked.face_sides();
    for edge in &picked.edges {
        if sweep.sweep_edge(*edge)? {
            curved.push(*edge);
        }
    }
    for point in &picked.points {
        sweep.sweep_point(*point)?;
    }
    if sweep.revolved.n_swept == 0 {
        return Err(Message::new(report::revolve::NOTHING_PROPER));
    }
    sweep.shape_edges(&picked, curved)?;
    Ok(sweep.revolved)
}

/// What of a source sweeps on its own: the faces, the edges that are no side of them, and
/// the points on neither.
struct Picked {
    faces: Vec<(FaceId, Vec<VertexId>)>,
    edges: Vec<(VertexId, VertexId)>,
    points: Vec<VertexId>,
    /// How many faces two blocks share, or have another number of corners than 3 or 4.
    n_skipped: usize,
}

impl Picked {
    /// Those of `source` on `model`.
    fn of(model: &BlockMeshModel, source: &RevolveSource) -> Self {
        let mut picked = Self {
            faces: Vec::new(),
            edges: Vec::new(),
            points: Vec::new(),
            n_skipped: 0,
        };
        for face in &source.faces {
            let Some(loop_ids) = model.face(*face).map(|f| f.vertices.clone()) else {
                continue;
            };
            let is_shared = model.find_blocks_using_face(*face).len() >= 2;
            if is_shared || !(3..=4).contains(&loop_ids.len()) {
                picked.n_skipped += 1;
            } else {
                picked.faces.push((*face, loop_ids));
            }
        }
        let sides = picked.face_sides();
        let is_side = |(a, b)| sides.contains(&(a, b)) || sides.contains(&(b, a));
        picked.edges = (source.edges.iter().copied())
            .filter(|&(a, b)| a != b && !is_side((a, b)) && model.find_line_between(a, b).is_some())
            .collect();
        picked.edges.sort();
        picked.edges.dedup();
        let used: BTreeSet<VertexId> = picked.corners().into_iter().collect();
        picked.points = (source.points.iter().copied())
            .filter(|p| !used.contains(p) && model.vertex(*p).is_some())
            .collect();
        picked.points.sort();
        picked.points.dedup();
        picked
    }

    /// The sides of the faces.
    fn face_sides(&self) -> Vec<(VertexId, VertexId)> {
        (self.faces.iter())
            .flat_map(|(_, l)| (0..l.len()).map(move |i| (l[i], l[(i + 1) % l.len()])))
            .collect()
    }

    /// Every point of it, once.
    fn corners(&self) -> Vec<VertexId> {
        let mut corners: Vec<VertexId> = (self.faces.iter())
            .flat_map(|(_, l)| l.iter().copied())
            .chain(self.edges.iter().flat_map(|&(a, b)| [a, b]))
            .chain(self.points.iter().copied())
            .collect();
        corners.sort();
        corners.dedup();
        corners
    }
}

/// A revolve being worked out on a copy of the model.
struct Sweep<'a> {
    model: &'a BlockMeshModel,
    scratch: BlockMeshModel,
    revolution: Revolution,
    /// The axis as a unit vector.
    axis: DVec3,
    /// How large what is picked is, with its distance from the axis point.
    size: f64,
    /// Each corner at each boundary: the corner itself at 0 (and at the end of a full turn),
    /// its turned copy elsewhere, and the corner itself throughout if it is on the axis.
    ring: BTreeMap<(VertexId, usize), VertexId>,
    on_axis: BTreeSet<VertexId>,
    revolved: Revolved,
}

impl<'a> Sweep<'a> {
    /// The start: nothing swept yet.
    fn new(
        model: &'a BlockMeshModel,
        picked: &Picked,
        revolution: Revolution,
        axis: DVec3,
    ) -> Self {
        let at: Vec<DVec3> = (picked.corners().iter())
            .filter_map(|corner| Some(model.vertex(*corner)?.world_position))
            .collect();
        let min = at.iter().copied().fold(DVec3::INFINITY, DVec3::min);
        let max = at.iter().copied().fold(DVec3::NEG_INFINITY, DVec3::max);
        let extent = (max - min).length();
        Self {
            model,
            scratch: model.clone(),
            revolution,
            axis,
            size: extent.max(revolution.point.distance(min)).max(1e-12),
            ring: BTreeMap::new(),
            on_axis: BTreeSet::new(),
            revolved: Revolved {
                n_skipped: picked.n_skipped,
                ..Revolved::default()
            },
        }
    }

    /// The number of segments, which is that of the last boundary.
    fn n(&self) -> usize {
        self.revolution.segments as usize
    }

    /// True where a boundary is made of the picked elements themselves.
    fn is_start(&self, k: usize) -> bool {
        k == 0 || (k == self.n() && self.revolution.is_full_turn())
    }

    /// Where a point of the copy is.
    fn position(&self, id: VertexId) -> Option<DVec3> {
        Some(self.scratch.vertex(id)?.world_position)
    }

    /// Runs `commands` on the copy and keeps them; a failure becomes the note.
    fn run(&mut self, commands: Vec<ModelCommand>) -> Result<(), Message<ReportId>> {
        apply_to_scratch(&mut self.scratch, &commands)
            .map_err(|error| Message::new(report::revolve::FAILED).with_text("error", error))?;
        self.revolved.commands.extend(commands);
        Ok(())
    }

    /// Makes the turned copies of every corner that is not on the axis.
    fn copy_corners(&mut self, picked: &Picked) -> Result<(), Message<ReportId>> {
        for corner in picked.corners() {
            let Some(at) = self.position(corner) else {
                continue;
            };
            let from = at - self.revolution.point;
            let distance = (from - self.axis * from.dot(self.axis)).length();
            let stays = distance <= ON_AXIS * self.size;
            if stays {
                self.on_axis.insert(corner);
            }
            for k in 0..=self.n() {
                if stays || self.is_start(k) {
                    self.ring.insert((corner, k), corner);
                    continue;
                }
                let turned = self.revolution.turn_to(k as f64).apply(at);
                let id = self.scratch.allocate_vertex_id();
                self.run(vec![ModelCommand::add_vertex(id, Vertex::at(turned))])?;
                self.revolved.origins.push(NewPoint {
                    id,
                    from: vec![corner],
                    index: k as u32,
                });
                self.ring.insert((corner, k), id);
            }
        }
        Ok(())
    }

    /// Sweeps a face into a block for each segment; its patch goes to the end of a partial
    /// turn.
    fn sweep_face(
        &mut self,
        face: FaceId,
        loop_ids: &[VertexId],
        default_cells: u32,
    ) -> Result<(), Message<ReportId>> {
        let patch = (self.model.iter_patches())
            .find(|p| p.faces.contains(&face))
            .map(|p| p.name.clone());
        let at_boundary =
            |k: usize| -> Vec<VertexId> { loop_ids.iter().map(|c| self.ring[&(*c, k)]).collect() };
        let blocks: Option<Vec<[VertexId; 8]>> = (0..self.n())
            .map(|k| {
                let hex = match (&at_boundary(k)[..], &at_boundary(k + 1)[..]) {
                    ([a, b, c, d], [e, f, g, h]) => [*a, *b, *c, *d, *e, *f, *g, *h],
                    ([a, b, c], [e, f, g]) => [*a, *b, *c, *a, *e, *f, *g, *e],
                    _ => return None,
                };
                right_handed(hex, |id| self.position(id)).ok()
            })
            .collect();
        let end = at_boundary(self.n());
        let Some(blocks) = blocks else {
            self.revolved.n_skipped += 1;
            return Ok(());
        };
        self.revolved.n_swept += 1;
        for hex in blocks {
            let cells = Some(self.revolution.cells_per_segment);
            let commands = commands_to_add_block_with(&mut self.scratch, hex, default_cells, cells);
            self.run(commands)?;
            if (0..4).any(|i| hex[i] == hex[i + 4]) {
                self.revolved.n_wedges += 1;
            }
            self.revolved.blocks.push(hex);
        }
        if !self.revolution.is_full_turn() {
            if let (Some(patch), Some(end_face)) = (patch, self.scratch.find_face_by_loop(&end)) {
                let target = PatchTarget::Existing(patch);
                let assign = commands_to_assign(&self.scratch, &[(end_face, false)], &target)?;
                self.run(assign.commands)?;
            }
            self.revolved.end_faces.push(end);
        }
        Ok(())
    }

    /// Sweeps an edge into a face for each segment: a quad, or a triangle where an end is on
    /// the axis. False if it makes no proper face: it lies on the axis, or sweeps along
    /// itself (an arc about this axis).
    fn sweep_edge(&mut self, (a, b): (VertexId, VertexId)) -> Result<bool, Message<ReportId>> {
        let mut loops = Vec::new();
        for k in 0..self.n() {
            let corners = [(a, k), (b, k), (b, k + 1), (a, k + 1)];
            let mut loop_ids: Vec<VertexId> = corners.iter().map(|at| self.ring[at]).collect();
            loop_ids.dedup();
            if loop_ids.first() == loop_ids.last() {
                loop_ids.pop();
            }
            let at: Vec<DVec3> = (loop_ids.iter())
                .filter_map(|id| self.position(*id))
                .collect();
            let is_near = |p: &DVec3, q: &DVec3| p.distance(*q) <= ON_AXIS * self.size;
            let is_flat =
                (at.iter().enumerate()).any(|(i, p)| at[i + 1..].iter().any(|q| is_near(p, q)));
            if loop_ids.len() < 3 || is_flat {
                self.revolved.n_skipped += 1;
                return Ok(false);
            }
            loops.push(loop_ids);
        }
        self.revolved.n_swept += 1;
        for loop_ids in loops {
            let kind = FaceKind::Plain;
            let commands = commands_to_add_closed_face(&mut self.scratch, &loop_ids, kind);
            self.run(commands)?;
            self.revolved.faces.push(loop_ids);
        }
        if !self.revolution.is_full_turn() {
            let end = [a, b].map(|corner| self.ring[&(corner, self.n())]);
            self.revolved.end_edges.push(end.into());
        }
        Ok(true)
    }

    /// Sweeps a point into a chain of arcs; one on the axis is left out.
    fn sweep_point(&mut self, point: VertexId) -> Result<(), Message<ReportId>> {
        if self.on_axis.contains(&point) {
            self.revolved.n_skipped += 1;
            return Ok(());
        }
        self.revolved.n_swept += 1;
        for k in 0..self.n() {
            let (start, end) = (self.ring[&(point, k)], self.ring[&(point, k + 1)]);
            if self.scratch.find_line_between(start, end).is_none() {
                let id = self.scratch.allocate_line_id();
                let shape = LineShape::Straight;
                self.run(vec![ModelCommand::add_line(id, Line { start, end, shape })])?;
            }
            self.revolved.arcs.push((start, end));
        }
        if !self.revolution.is_full_turn() {
            let end = self.ring[&(point, self.n())];
            self.revolved.end_points.push(end);
        }
        Ok(())
    }

    /// Makes the edges the corners swept arcs through the corner turned halfway, and gives
    /// every boundary the shapes of the picked edges and face sides, `curved`, turned onto it.
    fn shape_edges(
        &mut self,
        picked: &Picked,
        mut curved: Vec<(VertexId, VertexId)>,
    ) -> Result<(), Message<ReportId>> {
        let mut lines: Vec<Line> = Vec::new();
        for corner in picked.corners() {
            let Some(at) = self
                .position(corner)
                .filter(|_| !self.on_axis.contains(&corner))
            else {
                continue;
            };
            for k in 0..self.n() {
                let middle = self.revolution.turn_to(k as f64 + 0.5).apply(at);
                lines.push(Line {
                    start: self.ring[&(corner, k)],
                    end: self.ring[&(corner, k + 1)],
                    shape: LineShape::ArcThroughPoint(middle),
                });
            }
        }
        curved.sort();
        curved.dedup();
        for (a, b) in curved {
            let id = self.model.find_line_between(a, b);
            let Some(line) = id.and_then(|id| self.model.line(id)) else {
                continue;
            };
            for k in (1..=self.n()).filter(|k| !self.is_start(*k)) {
                let turn = self.revolution.turn_to(k as f64);
                lines.extend(mapped_shape(&line.shape, &turn).map(|shape| Line {
                    start: self.ring[&(line.start, k)],
                    end: self.ring[&(line.end, k)],
                    shape,
                }));
            }
        }
        for line in lines {
            if let Some(id) = self.scratch.find_line_between(line.start, line.end) {
                self.run(vec![ModelCommand::set_line(id, line)])?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, TAU};

    /// A model with one loose square in the x-z plane, x from `x0` to `x0 + 1`, z 0 to 1.
    fn loose_square(x0: f64) -> BlockMeshModel {
        let mut model = BlockMeshModel::new();
        let ids: Vec<VertexId> = [(x0, 0.0), (x0 + 1.0, 0.0), (x0 + 1.0, 1.0), (x0, 1.0)]
            .iter()
            .map(|(x, z)| {
                let id = model.allocate_vertex_id();
                ModelCommand::add_vertex(id, Vertex::at(DVec3::new(*x, 0.0, *z)))
                    .apply(&mut model)
                    .unwrap();
                id
            })
            .collect();
        let commands = mesh_model::compose::commands_to_add_closed_face(
            &mut model,
            &ids,
            mesh_model::FaceKind::Plain,
        );
        apply_to_scratch(&mut model, &commands).unwrap();
        model
    }

    /// The square at x 1..2, off the z axis.
    fn square_off_axis() -> BlockMeshModel {
        loose_square(1.0)
    }

    /// The square at x 0..1: its edge at x 0 lies on the z axis.
    fn square_on_axis() -> BlockMeshModel {
        loose_square(0.0)
    }

    fn about_z(angle: f64, segments: u32) -> Revolution {
        Revolution {
            point: DVec3::ZERO,
            direction: DVec3::Z,
            angle,
            segments,
            cells_per_segment: 7,
        }
    }

    fn faces(face: FaceId) -> RevolveSource {
        RevolveSource {
            faces: vec![face],
            ..RevolveSource::default()
        }
    }

    fn run(model: &mut BlockMeshModel, revolved: &Revolved) {
        apply_to_scratch(model, &revolved.commands).unwrap();
    }

    #[test]
    fn a_quarter_turn_in_three_segments_makes_three_blocks_with_arcs_and_the_cells_along() {
        let mut model = square_off_axis();
        let face = model.iter_faces().next().unwrap().0;
        let revolved =
            commands_to_revolve(&model, &faces(face), &about_z(FRAC_PI_2, 3), 4).unwrap();
        assert_eq!(revolved.blocks.len(), 3);
        assert_eq!(revolved.n_wedges, 0);
        assert_eq!(revolved.end_faces.len(), 1);
        run(&mut model, &revolved);
        assert_eq!(model.iter_vertices().count(), 4 * 4);
        let arcs = model
            .iter_lines()
            .filter(|(_, l)| matches!(l.shape, LineShape::ArcThroughPoint(_)))
            .count();
        assert_eq!(arcs, 4 * 3, "every corner sweeps one arc per segment");
        for (_, block) in model.iter_blocks() {
            assert_eq!(block.cells[2], 7, "cells along the turn");
        }
        // The last ring sits a quarter turn on: (1, 0) went to (0, 1).
        let end = &revolved.end_faces[0];
        let first = model.vertex(end[0]).unwrap().world_position;
        assert!(
            (first - DVec3::new(0.0, 1.0, 0.0)).length() < 1e-12,
            "{first}"
        );
    }

    #[test]
    fn a_full_turn_closes_on_the_picked_face() {
        let mut model = square_off_axis();
        let face = model.iter_faces().next().unwrap().0;
        let revolved = commands_to_revolve(&model, &faces(face), &about_z(TAU, 4), 4).unwrap();
        assert_eq!(revolved.blocks.len(), 4);
        assert!(revolved.end_faces.is_empty());
        run(&mut model, &revolved);
        assert_eq!(model.iter_vertices().count(), 4 * 4, "no copies at the end");
        assert_eq!(
            model.find_blocks_using_face(face).len(),
            2,
            "the ring closes"
        );
    }

    #[test]
    fn an_edge_on_the_axis_makes_wedges() {
        let mut model = square_on_axis();
        let face = model.iter_faces().next().unwrap().0;
        let revolved = commands_to_revolve(&model, &faces(face), &about_z(TAU, 6), 4).unwrap();
        assert_eq!(revolved.blocks.len(), 6);
        assert_eq!(revolved.n_wedges, 6);
        run(&mut model, &revolved);
        // The two corners on the axis are not copied: 2 + 2 × 5 (the full turn closes).
        assert_eq!(model.iter_vertices().count(), 2 + 2 + 2 * 5);
        let check = crate::project::check_reports(&model);
        assert!(
            check
                .iter()
                .all(|r| r.severity != diagnostics::Severity::Error),
            "{check:?}"
        );
    }

    #[test]
    fn too_few_segments_for_the_turn_and_a_face_across_the_axis_are_refused() {
        let model = square_off_axis();
        let face = model.iter_faces().next().unwrap().0;
        let refusal = |revolution: &Revolution| {
            let refused = commands_to_revolve(&model, &faces(face), revolution, 4);
            refused.unwrap_err().resolve()
        };
        let too_few = refusal(&about_z(TAU, 2));
        assert!(too_few.contains("at least 3"), "{too_few}");
        assert!(refusal(&about_z(0.0, 2)).contains("angle is 0"));
        let nowhere = Revolution {
            direction: DVec3::ZERO,
            ..about_z(FRAC_PI_2, 1)
        };
        assert!(refusal(&nowhere).contains("no direction"));
        let across = Revolution {
            direction: DVec3::Y,
            ..about_z(FRAC_PI_2, 1)
        };
        // Turned about y, the square in the x-z plane sweeps within its own plane.
        assert!(refusal(&across).contains("anything proper"));
    }

    /// A model with the loose points `at` and straight edges between the given indices.
    fn loose(at: &[DVec3], edges: &[(usize, usize)]) -> (BlockMeshModel, Vec<VertexId>) {
        let mut model = BlockMeshModel::new();
        let ids: Vec<VertexId> = at
            .iter()
            .map(|p| {
                let id = model.allocate_vertex_id();
                ModelCommand::add_vertex(id, Vertex::at(*p))
                    .apply(&mut model)
                    .unwrap();
                id
            })
            .collect();
        for (a, b) in edges {
            let id = model.allocate_line_id();
            ModelCommand::add_line(
                id,
                Line {
                    start: ids[*a],
                    end: ids[*b],
                    shape: LineShape::Straight,
                },
            )
            .apply(&mut model)
            .unwrap();
        }
        (model, ids)
    }

    #[test]
    fn a_point_sweeps_into_a_chain_of_arcs_on_its_circle() {
        let (mut model, ids) = loose(&[DVec3::new(2.0, 0.0, 1.0)], &[]);
        let source = RevolveSource {
            points: ids.clone(),
            ..RevolveSource::default()
        };
        let revolved = commands_to_revolve(&model, &source, &about_z(FRAC_PI_2, 2), 4).unwrap();
        assert_eq!(revolved.arcs.len(), 2);
        assert_eq!(revolved.end_points.len(), 1);
        run(&mut model, &revolved);
        assert_eq!(model.iter_vertices().count(), 3);
        for (_, line) in model.iter_lines() {
            let LineShape::ArcThroughPoint(middle) = line.shape else {
                panic!("{:?}", line.shape);
            };
            assert!(
                (middle.truncate().length() - 2.0).abs() < 1e-12,
                "on the circle"
            );
            assert!((middle.z - 1.0).abs() < 1e-12);
        }
        let end = model.vertex(revolved.end_points[0]).unwrap().world_position;
        assert!((end - DVec3::new(0.0, 2.0, 1.0)).length() < 1e-12);
        // A full turn closes the chain on the point.
        let (model, ids) = loose(&[DVec3::new(2.0, 0.0, 1.0)], &[]);
        let source = RevolveSource {
            points: ids,
            ..RevolveSource::default()
        };
        let revolved = commands_to_revolve(&model, &source, &about_z(TAU, 3), 4).unwrap();
        assert_eq!(revolved.arcs.len(), 3);
        assert_eq!(revolved.arcs[2].1, revolved.arcs[0].0, "back at the start");
    }

    #[test]
    fn an_edge_sweeps_into_faces_and_an_end_on_the_axis_into_triangles() {
        let (mut model, ids) = loose(
            &[
                DVec3::new(1.0, 0.0, 0.0),
                DVec3::new(2.0, 0.0, 0.0),
                DVec3::new(0.0, 0.0, 1.0),
            ],
            &[(0, 1), (2, 1)],
        );
        let source = RevolveSource {
            edges: vec![(ids[0], ids[1]), (ids[2], ids[1])],
            ..RevolveSource::default()
        };
        let revolved = commands_to_revolve(&model, &source, &about_z(TAU, 4), 4).unwrap();
        assert_eq!(revolved.n_swept, 2);
        assert_eq!(revolved.faces.len(), 8);
        let triangles = revolved.faces.iter().filter(|f| f.len() == 3).count();
        assert_eq!(
            triangles, 4,
            "the edge from the axis makes a cone of triangles"
        );
        run(&mut model, &revolved);
        assert_eq!(model.iter_faces().count(), 8);
        assert!(
            model.iter_blocks().next().is_none(),
            "faces only, no blocks"
        );
        // Corners 0 and 1 each sweep four arcs; 2 is on the axis and stays alone.
        assert_eq!(model.iter_vertices().count(), 1 + 2 * 4);
    }

    #[test]
    fn what_lies_on_the_axis_or_is_part_of_a_picked_face_adds_nothing() {
        let mut model = square_off_axis();
        let (face, corners) = model
            .iter_faces()
            .next()
            .map(|(id, f)| (id, f.vertices.clone()))
            .unwrap();
        // A side and a corner of the face are swept with it.
        let source = RevolveSource {
            points: vec![corners[0]],
            edges: vec![(corners[0], corners[1])],
            faces: vec![face],
        };
        let revolved = commands_to_revolve(&model, &source, &about_z(FRAC_PI_2, 1), 4).unwrap();
        assert_eq!(revolved.n_swept, 1);
        assert!(revolved.faces.is_empty() && revolved.arcs.is_empty());
        run(&mut model, &revolved);
        assert_eq!(model.iter_blocks().count(), 1);
        // A point on the axis alone makes nothing.
        let (model, ids) = loose(&[DVec3::new(0.0, 0.0, 3.0)], &[]);
        let source = RevolveSource {
            points: ids,
            ..RevolveSource::default()
        };
        assert!(commands_to_revolve(&model, &source, &about_z(TAU, 4), 4).is_err());
    }
}
