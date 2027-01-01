//! Edge shapes, cells, grading and block lengths as steps of the step tree: what is set on
//! elements that stay the same elements.
//!
//! A step keeps only what was changed: Edit block keeps the one count that was typed, not all
//! three. A curve given by its points remembers where its edge was, so that the points go
//! along if an earlier step gives the edge another place ([`CurvePlace`]). Most of these
//! steps need their element whole: an arc on an edge that an earlier step cut says nothing
//! about the pieces. Straight and projected edges are the exception, there the pieces get the
//! same ([`Adjustment::targets`]).

use std::collections::BTreeMap;

use glam::{DMat3, DQuat, DVec3};
use mesh_model::{
    BlockId, BlockMeshModel, GradingEntry, HEX_EDGE_CORNERS, LineId, LineShape, ModelCommand,
    VertexId, same_position_tolerance,
};
use text_src::{Message, ReportId, StatusId, labels, report, status};

use super::blocks::block_changes;
use super::edge_shapes::{
    Conversion, ShapeKind, command_to_set_shape, commands_to_copy_to_matching,
    commands_to_shape_edges, converted, edge_shape, flipped_arc, interior_points,
    with_point_inserted, with_point_removed,
};
use super::edges::{blocks_on_edge, edge_changes};
use super::element_info::commands_to_set_block_length;
use super::plane_snap::commands_to_snap_to_plane;
use super::reorder::{reoriented, right_side_out};
use super::step_builds::StepAxis;
use super::steps::{Part, Run, StepOutcome, StepValue, points_of_part};
use super::variables::{cell_links, command_to_link_cells};

/// The interior points a new spline, poly-line or B-spline gets along the edge.
pub const NEW_SPLINE_POINTS: usize = 3;

/// How far what lies beside an edge may be from where a turn takes it, as a share of its
/// distance, to count as turned with the edge.
const SAME_SHAPE: f64 = 1e-6;

/// An edge seen from one of its ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeFrom {
    /// The edge.
    pub line: LineId,
    /// The end it is seen from.
    pub from: VertexId,
}

/// Where an edge is: its ends, and what lies beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurvePlace {
    /// The end it is seen from (metres).
    pub start: DVec3,
    /// The other end.
    pub end: DVec3,
    /// The way from its start to the next corner of the first block that uses it: it tells how
    /// the edge was turned about itself.
    pub beside: Option<DVec3>,
}

/// What is done to one point of a curve, or to an arc.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointEdit {
    /// A new point before this one.
    Insert(usize),
    /// This one is taken out.
    Remove(usize),
    /// The arc goes to the other side.
    Flip,
}

/// What Edit block sets; only what was changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellSettings {
    /// The counts, per direction.
    pub counts: [Option<StepValue>; 3],
    /// The grading of all four edges of a direction.
    pub gradings: [Option<GradingEntry>; 3],
    /// The grading of single edges, by their place in the block.
    pub edges: BTreeMap<usize, GradingEntry>,
}

/// A step that sets something on elements.
#[derive(Clone, Debug, PartialEq)]
pub enum Adjustment {
    /// Edge shape, or Project edges.
    Shape {
        /// The edges.
        edges: Vec<LineId>,
        /// The kind of shape.
        kind: ShapeKind,
        /// What a projection goes onto.
        geometry: Vec<String>,
        /// The way an arc on an edge in no block bulges (from the view).
        side: DVec3,
    },
    /// The very shape of one edge, dragged or typed.
    Curve {
        /// The edge.
        edge: EdgeFrom,
        /// The shape, seen from the edge's start.
        shape: LineShape,
        /// Where the edge was with it.
        place: CurvePlace,
    },
    /// Insert or delete an edge point, or flip an arc.
    EditPoint {
        /// The edge.
        edge: EdgeFrom,
        /// What is done.
        edit: PointEdit,
    },
    /// Delete control points: for each edge, which ones.
    RemovePoints(Vec<(EdgeFrom, Vec<usize>)>),
    /// Copy edge shape to the matching edges.
    CopyShape(EdgeFrom),
    /// The grading of one edge, in all blocks that use it.
    Grade {
        /// The edge.
        edge: EdgeFrom,
        /// The grading, seen from the edge's start.
        entry: GradingEntry,
    },
    /// The cells of a block.
    Cells {
        /// The block.
        block: BlockId,
        /// What is set.
        settings: CellSettings,
    },
    /// The length of a block.
    Length {
        /// The block.
        block: BlockId,
        /// The direction: 0, 1 or 2.
        direction: usize,
        /// The length (metres).
        length: StepValue,
    },
    /// Reorder vertices.
    Reorder {
        /// The blocks.
        blocks: Vec<BlockId>,
        /// Where x1 and x2 are to run; `None` only turns inside-out blocks right side out.
        toward: Option<[DVec3; 2]>,
    },
    /// Snap to plane.
    Snap {
        /// What was picked: its points go onto the plane.
        picked: Vec<Part>,
        /// The plane, by a point and its normal, or a reference plane.
        plane: StepAxis,
    },
}

/// A count of cells out of `value`.
pub fn cell_count(value: f64) -> u32 {
    value
        .round()
        .clamp(1.0, f64::from(mesh_model::MOST_CELLS_ALONG)) as u32
}

fn refused(id: ReportId) -> StepOutcome {
    StepOutcome::Refused(Message::new(id))
}

impl EdgeFrom {
    /// The edge from `from` to `to`, if there is one.
    pub fn between(model: &BlockMeshModel, from: VertexId, to: VertexId) -> Option<Self> {
        let line = model.find_line_between(from, to)?;
        Some(Self { line, from })
    }

    /// Its ends, the one it is seen from first.
    pub fn ends(&self, model: &BlockMeshModel) -> Option<(VertexId, VertexId)> {
        let line = model.line(self.line)?;
        Some(if line.end == self.from {
            (line.end, line.start)
        } else {
            (line.start, line.end)
        })
    }

    fn mapped(self, one: &dyn Fn(Part) -> Part) -> Self {
        Self {
            line: mapped_line(self.line, one),
            from: match one(Part::Point(self.from)) {
                Part::Point(id) => id,
                _ => self.from,
            },
        }
    }

    fn parts(&self) -> [Part; 2] {
        [Part::Line(self.line), Part::Point(self.from)]
    }
}

fn mapped_line(line: LineId, one: &dyn Fn(Part) -> Part) -> LineId {
    match one(Part::Line(line)) {
        Part::Line(id) => id,
        _ => line,
    }
}

impl CurvePlace {
    /// Where the edge from `a` to `b` is.
    pub fn of(model: &BlockMeshModel, a: VertexId, b: VertexId) -> Option<Self> {
        let at = |id: VertexId| model.vertex(id).map(|v| v.world_position);
        let start = at(a)?;
        let next = blocks_on_edge(model, a, b).first().and_then(|edge_use| {
            let block = model.block(edge_use.block)?;
            (HEX_EDGE_CORNERS.iter())
                .map(|corners| corners.map(|corner| block.vertices[corner]))
                .find_map(|[p, q]| match (p == a, q == a) {
                    (true, false) if q != b => Some(q),
                    (false, true) if p != b => Some(p),
                    _ => None,
                })
        });
        Some(Self {
            start,
            end: at(b)?,
            beside: next.and_then(at).map(|next| next - start),
        })
    }

    /// True if both are the same place for the ends, up to `tolerance`.
    fn has_ends_of(&self, other: &Self, tolerance: f64) -> bool {
        self.start.distance(other.start) <= tolerance && self.end.distance(other.end) <= tolerance
    }

    /// The directions along it, to what lies beside it, and across both.
    fn axes(&self) -> Option<DMat3> {
        let along = (self.end - self.start).try_normalize()?;
        let beside = self.beside?;
        let side = (beside - along * beside.dot(along)).try_normalize()?;
        Some(DMat3::from_cols(along, side, along.cross(side)))
    }

    /// The turn that takes its surroundings to those of `to`, if they were turned and
    /// stretched as a whole.
    fn turn_of_all(&self, to: &Self) -> Option<DMat3> {
        let turn = to.axes()? * self.axes()?.transpose();
        let stretch = to.start.distance(to.end) / self.start.distance(self.end);
        let expected = turn * self.beside? * stretch;
        let beside = to.beside?;
        (expected.distance(beside) <= SAME_SHAPE * beside.length()).then_some(turn)
    }

    /// `shape`, made for an edge here, on the edge `to`: moved, turned and stretched as the
    /// edge was. `None` if one of them has no length.
    fn carried(&self, shape: &LineShape, to: &Self) -> Option<LineShape> {
        let (before, after) = (self.end - self.start, to.end - to.start);
        let shortest = DQuat::from_rotation_arc(before.try_normalize()?, after.try_normalize()?);
        let turn = (self.turn_of_all(to)).unwrap_or_else(|| DMat3::from_quat(shortest));
        let stretch = after.length() / before.length();
        // A move alone moves the points by just that, without rounding.
        let is_moved_only = turn.abs_diff_eq(DMat3::IDENTITY, 1e-9) && (stretch - 1.0).abs() < 1e-9;
        let map = |point: &DVec3| {
            if is_moved_only {
                *point + (to.start - self.start)
            } else {
                to.start + turn * (*point - self.start) * stretch
            }
        };
        let all = |points: &[DVec3]| points.iter().map(map).collect();
        Some(match shape {
            LineShape::ArcThroughPoint(point) => LineShape::ArcThroughPoint(map(point)),
            LineShape::ArcAngleAxis { angle_deg, axis } => LineShape::ArcAngleAxis {
                angle_deg: *angle_deg,
                axis: if is_moved_only { *axis } else { turn * *axis },
            },
            LineShape::Spline(points) => LineShape::Spline(all(points)),
            LineShape::PolyLine(points) => LineShape::PolyLine(all(points)),
            LineShape::BSpline(points) => LineShape::BSpline(all(points)),
            LineShape::Straight | LineShape::Project(_) | LineShape::ProjectCurve(_) => {
                shape.clone()
            }
        })
    }
}

impl CellSettings {
    /// These, and then `next` over them.
    fn with(&self, next: &Self) -> Self {
        let mut both = self.clone();
        for direction in 0..3 {
            if let Some(count) = &next.counts[direction] {
                both.counts[direction] = Some(count.clone());
            }
            if let Some(entry) = &next.gradings[direction] {
                both.gradings[direction] = Some(entry.clone());
                (both.edges).retain(|edge, _| edge / 4 != direction);
            }
        }
        both.edges.extend(next.edges.clone());
        both
    }

    /// True if nothing is set.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl Adjustment {
    /// Its name, as the undo history has it.
    pub fn title(&self) -> Message<StatusId> {
        Message::new(match self {
            Adjustment::Shape {
                kind: ShapeKind::Project | ShapeKind::ProjectCurve,
                ..
            } => status::step::PROJECT_EDGES,
            Adjustment::Shape { kind, .. } => {
                return Message::new(status::step::EDGE_SHAPE).with("shape", kind.label());
            }
            Adjustment::Curve { .. } => status::step::SHAPE_EDGE,
            Adjustment::EditPoint { edit, .. } => match edit {
                PointEdit::Insert(_) => status::step::INSERT_EDGE_POINT,
                PointEdit::Remove(_) => status::step::DELETE_EDGE_POINT,
                PointEdit::Flip => status::step::FLIP_ARC,
            },
            Adjustment::RemovePoints(_) => status::step::DELETE_CONTROL_POINTS,
            Adjustment::CopyShape(_) => status::step::COPY_EDGE_SHAPE,
            Adjustment::Grade { .. } => status::step::GRADE_EDGE,
            Adjustment::Cells { .. } => status::step::EDIT_BLOCK,
            Adjustment::Length { .. } => status::step::SET_BLOCK_LENGTH,
            Adjustment::Reorder { .. } => status::step::REORDER_VERTICES,
            Adjustment::Snap { plane, .. } => {
                let work_plane = || text_src::label(labels::planes::WORK_PLANE).to_string();
                let name = plane.reference.clone().unwrap_or_else(work_plane);
                return Message::new(status::step::SNAP_TO_PLANE).with("plane", name);
            }
        })
    }

    /// True if it sets cells or gradings, which blocks share along their edges.
    pub(super) fn sets_cells(&self) -> bool {
        matches!(self, Adjustment::Cells { .. } | Adjustment::Grade { .. })
    }

    /// What it does the same to, each on its own.
    pub fn targets(&self) -> Vec<Part> {
        match self {
            Adjustment::Shape { edges, .. } => edges.iter().copied().map(Part::Line).collect(),
            Adjustment::RemovePoints(points) => (points.iter())
                .map(|(edge, _)| Part::Line(edge.line))
                .collect(),
            Adjustment::Reorder { blocks, .. } => blocks.iter().copied().map(Part::Block).collect(),
            Adjustment::Snap { picked, .. } => picked.clone(),
            _ => Vec::new(),
        }
    }

    /// What it cannot do without.
    pub fn parts(&self) -> Vec<Part> {
        match self {
            Adjustment::Shape { .. }
            | Adjustment::RemovePoints(_)
            | Adjustment::Reorder { .. }
            | Adjustment::Snap { .. } => Vec::new(),
            Adjustment::Curve { edge, .. }
            | Adjustment::EditPoint { edge, .. }
            | Adjustment::CopyShape(edge)
            | Adjustment::Grade { edge, .. } => edge.parts().to_vec(),
            Adjustment::Cells { block, .. } | Adjustment::Length { block, .. } => {
                vec![Part::Block(*block)]
            }
        }
    }

    /// The edges or the block it is about.
    pub fn elements(&self) -> Vec<Part> {
        if let Adjustment::Snap { picked, .. } = self {
            return picked.clone();
        }
        let mut elements = self.targets();
        elements.extend(self.parts());
        elements.retain(|part| !matches!(part, Part::Point(_)));
        elements
    }

    /// It with `one` in place of each part; what is made straight or projected takes `all`
    /// that stands in for its edges.
    pub(super) fn with_stand_ins(
        &self,
        one: &dyn Fn(Part) -> Part,
        all: &dyn Fn(&[Part]) -> Vec<Part>,
    ) -> Self {
        let mut adjustment = self.clone();
        match &mut adjustment {
            Adjustment::Shape {
                edges,
                kind: ShapeKind::Straight | ShapeKind::Project | ShapeKind::ProjectCurve,
                ..
            } => {
                let parts: Vec<Part> = edges.iter().copied().map(Part::Line).collect();
                *edges = (all(&parts).into_iter())
                    .filter_map(|part| match part {
                        Part::Line(id) => Some(id),
                        _ => None,
                    })
                    .collect();
            }
            Adjustment::Shape { edges, .. } => {
                for edge in edges {
                    *edge = mapped_line(*edge, one);
                }
            }
            Adjustment::Reorder { blocks, .. } => {
                let parts: Vec<Part> = blocks.iter().copied().map(Part::Block).collect();
                *blocks = (all(&parts).into_iter())
                    .filter_map(|part| match part {
                        Part::Block(id) => Some(id),
                        _ => None,
                    })
                    .collect();
            }
            Adjustment::Snap { picked, .. } => *picked = all(picked),
            Adjustment::Curve { edge, .. }
            | Adjustment::EditPoint { edge, .. }
            | Adjustment::CopyShape(edge)
            | Adjustment::Grade { edge, .. } => *edge = edge.mapped(one),
            Adjustment::RemovePoints(points) => {
                for (edge, _) in points {
                    *edge = edge.mapped(one);
                }
            }
            Adjustment::Cells { block, .. } | Adjustment::Length { block, .. } => {
                if let Part::Block(id) = one(Part::Block(*block)) {
                    *block = id;
                }
            }
        }
        adjustment
    }

    /// Its values, in a fixed order.
    pub(super) fn values_mut(&mut self) -> Vec<&mut StepValue> {
        match self {
            Adjustment::Cells { settings, .. } => settings.counts.iter_mut().flatten().collect(),
            Adjustment::Length { length, .. } => vec![length],
            _ => Vec::new(),
        }
    }

    /// This and then `next` as one step: the same thing set again on the same element.
    /// `None` if they are not.
    pub fn extended_by(&self, next: &Self) -> Option<Self> {
        let is_one = match (self, next) {
            (Adjustment::Curve { edge, .. }, Adjustment::Curve { edge: then, .. })
            | (Adjustment::Grade { edge, .. }, Adjustment::Grade { edge: then, .. }) => {
                edge.line == then.line
            }
            (
                Adjustment::Length {
                    block, direction, ..
                },
                Adjustment::Length {
                    block: then,
                    direction: along,
                    ..
                },
            ) => (block, direction) == (then, along),
            (
                Adjustment::Shape {
                    edges,
                    kind: ShapeKind::Project | ShapeKind::ProjectCurve,
                    ..
                },
                Adjustment::Shape {
                    edges: then,
                    kind: ShapeKind::Project | ShapeKind::ProjectCurve,
                    ..
                },
            ) => edges == then,
            (
                Adjustment::Cells { block, settings },
                Adjustment::Cells {
                    block: other,
                    settings: then,
                },
            ) if block == other => {
                return Some(Adjustment::Cells {
                    block: *block,
                    settings: settings.with(then),
                });
            }
            _ => false,
        };
        is_one.then(|| next.clone())
    }

    /// Carries it out in `run`, `unit` metres being one dictionary unit. Its values follow
    /// their expressions, and a curve its edge.
    pub(super) fn carry_out(&mut self, run: &mut Run, unit: f64) -> Result<(), StepOutcome> {
        let model = &*run.model;
        let gone = || refused(report::steps::EDGE_POINT_GONE);
        let ends_of = |edge: &EdgeFrom| edge.ends(model).expect("its parts are there");
        let commands: Vec<ModelCommand> = match self {
            Adjustment::Shape {
                edges,
                kind,
                geometry,
                side,
            } => {
                let edges: Vec<(VertexId, VertexId)> = (edges.iter())
                    .filter_map(|id| model.line(*id).map(|line| (line.start, line.end)))
                    .collect();
                commands_to_shape_edges(
                    model,
                    &edges,
                    |start, end, current, side| {
                        converted(
                            start,
                            end,
                            current,
                            side,
                            Conversion {
                                kind: *kind,
                                n_points: NEW_SPLINE_POINTS,
                                geometry,
                            },
                        )
                    },
                    *side,
                )
            }
            Adjustment::Curve { edge, shape, place } => {
                let (a, b) = ends_of(edge);
                let now = CurvePlace::of(model, a, b).expect("an edge has ends");
                if !place.has_ends_of(&now, same_position_tolerance(model))
                    && let Some(carried) = place.carried(shape, &now)
                {
                    *shape = carried;
                    *place = now;
                }
                command_to_set_shape(model, a, b, shape)
                    .into_iter()
                    .collect()
            }
            Adjustment::EditPoint { edge, edit } => {
                let (a, b) = ends_of(edge);
                let (start, end, shape) = edge_shape(model, a, b).expect("the edge is there");
                let n = interior_points(&shape).map_or(0, <[DVec3]>::len);
                let changed = match *edit {
                    PointEdit::Insert(at) if n > 0 && at <= n => {
                        with_point_inserted(start, end, &shape, at)
                    }
                    PointEdit::Remove(index) if index < n => with_point_removed(&shape, index),
                    PointEdit::Flip if ShapeKind::of(&shape) == ShapeKind::Arc => {
                        flipped_arc(start, end, &shape)
                    }
                    PointEdit::Flip => return Err(refused(report::steps::EDGE_IS_NO_ARC)),
                    PointEdit::Insert(_) | PointEdit::Remove(_) => return Err(gone()),
                };
                command_to_set_shape(model, a, b, &changed)
                    .into_iter()
                    .collect()
            }
            Adjustment::RemovePoints(points) => {
                let mut commands = Vec::new();
                for (edge, indices) in points {
                    let Some((a, b)) = edge.ends(model) else {
                        continue;
                    };
                    let Some((_, _, shape)) = edge_shape(model, a, b) else {
                        continue;
                    };
                    let changed = without_points(&shape, indices);
                    commands.extend(command_to_set_shape(model, a, b, &changed));
                }
                if commands.is_empty() {
                    return Err(gone());
                }
                commands
            }
            Adjustment::CopyShape(edge) => {
                let (a, b) = ends_of(edge);
                if blocks_on_edge(model, a, b).is_empty() {
                    return Err(refused(report::steps::EDGE_IN_NO_BLOCK));
                }
                commands_to_copy_to_matching(model, a, b).0
            }
            Adjustment::Grade { edge, entry } => {
                let (a, b) = ends_of(edge);
                if blocks_on_edge(model, a, b).is_empty() {
                    return Err(refused(report::steps::EDGE_IN_NO_BLOCK));
                }
                set_blocks(edge_changes(model, a, b, entry))
            }
            Adjustment::Cells { block, settings } => return settings.carry_out(run, *block),
            Adjustment::Reorder { blocks, toward } => (blocks.iter())
                .filter_map(|id| {
                    let block = model.block(*id)?;
                    let changed = match toward {
                        Some([x1, x2]) => reoriented(model, block, *x1, *x2),
                        None => right_side_out(model, block),
                    };
                    Some(ModelCommand::set_block(*id, changed?))
                })
                .collect(),
            Adjustment::Snap { picked, plane } => {
                let (origin, normal) = plane.follow(model, unit)?;
                let points = (picked.iter())
                    .flat_map(|part| points_of_part(model, *part))
                    .collect();
                commands_to_snap_to_plane(model, &points, origin, normal, None)
                    .map_err(StepOutcome::Refused)?
                    .0
            }
            Adjustment::Length {
                block,
                direction,
                length,
            } => {
                let length = length.follow(model.settings(), unit)?;
                if !(length > 0.0 && length.is_finite()) {
                    return Err(refused(report::steps::LENGTH_NOT_POSITIVE));
                }
                commands_to_set_block_length(model, *block, *direction, length)
            }
        };
        run.settle(commands)
    }
}

impl CellSettings {
    /// Sets them on `block`, and on the blocks that hang together with it.
    fn carry_out(&mut self, run: &mut Run, block: BlockId) -> Result<(), StepOutcome> {
        let own = run.model.block(block).expect("the block is there").clone();
        let mut cells = own.cells;
        let mut links = cell_links(run.model, block);
        for (direction, count) in self.counts.iter_mut().enumerate() {
            if let Some(count) = count {
                cells[direction] = cell_count(count.follow(run.model.settings(), 1.0)?);
                links[direction].clone_from(&count.expression);
            }
        }
        let changes =
            block_changes(run.model, block, cells, &self.gradings).map_err(StepOutcome::Refused)?;
        run.run(set_blocks(changes))?;
        let link = command_to_link_cells(run.model, block, &links, cells);
        run.run(link.into_iter().collect())?;
        for (edge, entry) in &self.edges {
            let [a, b] = HEX_EDGE_CORNERS[*edge].map(|corner| own.vertices[corner]);
            if a != b {
                run.run(set_blocks(edge_changes(run.model, a, b, entry)))?;
            }
        }
        Ok(())
    }
}

fn set_blocks(changes: Vec<(BlockId, mesh_model::Block)>) -> Vec<ModelCommand> {
    (changes.into_iter())
        .map(|(id, block)| ModelCommand::set_block(id, block))
        .collect()
}

/// `shape` without the control points `indices`; without its only one an arc is straight.
pub fn without_points(shape: &LineShape, indices: &[usize]) -> LineShape {
    let mut indices = indices.to_vec();
    indices.sort_unstable_by(|a, b| b.cmp(a));
    indices.dedup();
    let mut shape = shape.clone();
    for index in indices {
        shape = if interior_points(&shape).is_some() {
            with_point_removed(&shape, index)
        } else {
            LineShape::Straight
        };
    }
    shape
}

/// The curves `commands` give edges of `model`, as steps.
pub fn curves_of_commands(model: &BlockMeshModel, commands: &[ModelCommand]) -> Vec<Adjustment> {
    (commands.iter())
        .filter_map(|command| {
            let ModelCommand::SetLine { id, line, .. } = command else {
                return None;
            };
            curve(model, line.start, line.end, &line.shape).filter(|_| model.line(*id).is_some())
        })
        .collect()
}

/// The step that gives the edge from `a` to `b` of `model` the shape `shape`, seen from `a`.
pub fn curve(
    model: &BlockMeshModel,
    a: VertexId,
    b: VertexId,
    shape: &LineShape,
) -> Option<Adjustment> {
    Some(Adjustment::Curve {
        edge: EdgeFrom::between(model, a, b)?,
        shape: shape.clone(),
        place: CurvePlace::of(model, a, b)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(start: DVec3, end: DVec3, beside: Option<DVec3>) -> CurvePlace {
        CurvePlace { start, end, beside }
    }

    #[test]
    fn a_curve_goes_along_as_its_edge_is_moved_turned_and_stretched() {
        let own = place(DVec3::ZERO, DVec3::X, Some(DVec3::Y));
        let arc = LineShape::ArcThroughPoint(DVec3::new(0.5, 0.2, 0.0));
        let point = |to: &CurvePlace| match own.carried(&arc, to) {
            Some(LineShape::ArcThroughPoint(point)) => point,
            other => panic!("{other:?}"),
        };
        let up = DVec3::new(0.0, 0.0, 3.0);
        assert_eq!(
            point(&place(up, up + DVec3::X, Some(DVec3::Y))),
            DVec3::new(0.5, 0.2, 3.0)
        );
        // Turned a quarter about z, and twice as long.
        let turned = place(DVec3::ZERO, DVec3::Y * 2.0, Some(-DVec3::X * 2.0));
        assert!(point(&turned).distance(DVec3::new(-0.4, 1.0, 0.0)) < 1e-12);
        // An edge along the axis its block turned about: only the next corner tells.
        let rolled = place(DVec3::ZERO, DVec3::X, Some(DVec3::Z));
        assert!(point(&rolled).distance(DVec3::new(0.5, 0.0, 0.2)) < 1e-12);
        // The next corner went somewhere else on its own: that is no turn.
        let sheared = place(DVec3::ZERO, DVec3::X * 1.5, Some(DVec3::Z));
        assert!(point(&sheared).distance(DVec3::new(0.75, 0.3, 0.0)) < 1e-12);
        // In no block: the shortest turn.
        let loose = place(DVec3::ZERO, DVec3::X, None);
        let LineShape::ArcThroughPoint(at) = loose.carried(&arc, &turned).unwrap() else {
            panic!("an arc");
        };
        assert!(at.distance(DVec3::new(-0.4, 1.0, 0.0)) < 1e-12);
    }

    #[test]
    fn settings_of_a_block_add_up_and_a_direction_wins_over_its_edges() {
        let ratio = |r: f64| GradingEntry::Single(r);
        let first = CellSettings {
            counts: [Some(StepValue::number(20.0)), None, None],
            gradings: [None, Some(ratio(2.0)), None],
            edges: BTreeMap::from([(0, ratio(3.0)), (9, ratio(4.0))]),
        };
        let next = CellSettings {
            counts: [None, Some(StepValue::number(5.0)), None],
            gradings: [Some(ratio(1.5)), None, None],
            edges: BTreeMap::from([(4, ratio(6.0))]),
        };
        let both = first.with(&next);
        assert_eq!(both.counts[0], Some(StepValue::number(20.0)));
        assert_eq!(both.counts[1], Some(StepValue::number(5.0)));
        assert_eq!(both.gradings, [Some(ratio(1.5)), Some(ratio(2.0)), None]);
        assert_eq!(both.edges.keys().copied().collect::<Vec<_>>(), [4, 9]);
    }
}
