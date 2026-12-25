//! The steps the model was made with: what the step tree shows, suppresses and carries out
//! again.
//!
//! A [`Step`] keeps what was *meant* ("an edge between these two points"), not the commands
//! it came to. [`StepTree::redone`] carries all of them out again, from the model as it was
//! opened. What a step needs is its *parts*: the points, edges and faces it was given. If one
//! is not there, the step is not carried out ([`StepOutcome::Missing`]); the same if its own
//! rules refuse it ([`StepOutcome::Refused`]). Steps that do not use what is missing go on.
//! Some steps do the same to each thing they were given (Extrude to its faces): these are
//! *targets*, and one that is left is enough ([`StepAction::targets`]).
//!
//! **Which element is meant.** Every step keeps the ids of what it made, by the points each
//! element runs through, and a copied point by the one it was copied from ([`Made`]). Carried out again, an element gets its old id back, so
//! later steps find it; what is new gets a new id. Elements are never matched by position.
//!
//! Each tool family joins with a [`StepAction`] of its own. So far: the Create tools,
//! Extrude, Move, Rotate and Scale ([`super::step_changes`]), Delete, those that make
//! elements out of others or join them ([`super::step_builds`]), and those that set shapes,
//! cells and lengths ([`super::step_adjustments`]), those that write patches, regions
//! and references ([`super::step_marks`]), and relations, locks and anchors
//! ([`super::step_relations`]).
//!
//! **Elements that were divided or joined.** What an earlier step cut up lives on in its
//! pieces, and a later step that was given it works on all of them ([`super::step_pieces`]).
//! What a step cannot do without has to be there whole: only a single stand-in will do.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use glam::DVec3;
use mesh_model::compose::commands_to_add_closed_face;
use mesh_model::{
    Block, BlockId, BlockMeshModel, FaceId, FaceKind, HEX_EDGE_CORNERS, Line, LineId, LineShape,
    ModelCommand, Settings, Vertex, VertexId, loop_normal,
};
use text_src::{Message, ReportId, StatusId, report, status};

use super::NewPoint;
use super::blocks::{
    block_changes, block_from_shell, commands_to_add_block, right_handed, shell_around,
};
use super::delete::commands_to_delete;
use super::extrude::commands_to_extrude_onto;
use super::joins::loops_closed_by_edge;
use super::references::{command_to_remove_references, reference_named};
use super::relations::ConflictPolicy;
use super::step_adjustments::{Adjustment, cell_count};
use super::step_builds::{Build, StepAxis};
use super::step_changes::{Change, StepPivot, Transform};
use super::step_marks::{Mark, StepName};
use super::step_opened::FromFile;
use super::step_pieces::{Replaced, pieces, taken_away};
use super::step_relations::{Relate, relations_lost};
use super::variables::{
    cell_links, command_to_drop_bindings_of, command_to_link_cells, commands_to_bind_coordinates,
    variable_values,
};
use crate::selection::{ElementKind, element_key};

/// Where a step puts a new point.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// The position in metres; an axis with an expression takes what that gives instead.
    pub position: DVec3,
    /// The expression of variables giving the coordinate on each axis (dictionary units).
    pub expressions: [Option<String>; 3],
}

/// A corner of what a step makes.
#[derive(Clone, Debug, PartialEq)]
pub struct StepCorner {
    /// The point.
    pub point: VertexId,
    /// Where the step puts it, if the step makes it; `None` for a point that was picked.
    pub placed: Option<Placed>,
}

impl StepCorner {
    /// A picked point.
    pub fn picked(point: VertexId) -> Self {
        Self {
            point,
            placed: None,
        }
    }

    /// A new point at `position` (metres).
    pub fn new(point: VertexId, position: DVec3) -> Self {
        Self {
            point,
            placed: Some(Placed {
                position,
                expressions: Default::default(),
            }),
        }
    }
}

/// The cells of a block a step makes.
#[derive(Clone, Debug, PartialEq)]
pub struct StepCells {
    /// Cells in a direction no neighbouring block decides.
    pub fallback: u32,
    /// The counts typed for the block, if any were.
    pub typed: Option<[u32; 3]>,
    /// The expressions of variables giving the counts.
    pub links: [Option<String>; 3],
}

/// A length, an angle or a factor a step was given.
#[derive(Clone, Debug, PartialEq)]
pub struct StepValue {
    /// The value, a length in metres, an angle in degrees; with an expression, what that gave
    /// last.
    pub value: f64,
    /// The expression of variables giving it (a length in dictionary units).
    pub expression: Option<String>,
}

impl StepValue {
    /// A plain number.
    pub fn number(value: f64) -> Self {
        Self {
            value,
            expression: None,
        }
    }

    /// True if it is the plain number `value`.
    pub fn is(&self, value: f64) -> bool {
        self.expression.is_none() && self.value == value
    }

    /// Takes the value its expression gives by the variables of `settings`, `unit` being
    /// what one unit of the expression stands for; the value.
    pub(super) fn follow(&mut self, settings: &Settings, unit: f64) -> Result<f64, StepOutcome> {
        if let Some(expression) = &self.expression {
            let values = variable_values(&settings.variables)
                .map_err(|(_, problem)| StepOutcome::Refused(problem))?;
            let value = foam_dict::expressions::evaluate(expression, &values)
                .map_err(StepOutcome::Refused)?;
            self.value = value.value() * unit;
        }
        Ok(self.value)
    }

    /// The sum of this and `next`, `unit` as in [`Self::follow`].
    pub(super) fn plus(&self, next: &Self, unit: f64) -> Self {
        let number = |value: f64| (value / unit).to_string();
        let expression = match (&self.expression, &next.expression) {
            (None, None) => None,
            (own, None) if next.value == 0.0 => own.clone(),
            (None, next) if self.value == 0.0 => next.clone(),
            (Some(own), None) if next.value < 0.0 => {
                Some(format!("{own} - {}", number(-next.value)))
            }
            (Some(own), None) => Some(format!("{own} + {}", number(next.value))),
            (None, Some(next)) => Some(format!("{} + ({next})", number(self.value))),
            (Some(own), Some(next)) => Some(format!("{own} + ({next})")),
        };
        Self {
            value: self.value + next.value,
            expression,
        }
    }

    /// The product of this and `next`, two factors.
    pub(super) fn times(&self, next: &Self) -> Self {
        let text = |v: &Self| match &v.expression {
            Some(expression) => format!("({expression})"),
            None => v.value.to_string(),
        };
        let expression = match (&self.expression, &next.expression) {
            (None, None) => None,
            (own, None) if next.value == 1.0 => own.clone(),
            (None, next) if self.value == 1.0 => next.clone(),
            _ => Some(format!("{} * {}", text(self), text(next))),
        };
        Self {
            value: self.value * next.value,
            expression,
        }
    }

    /// The value the other way round.
    pub(super) fn negated(&self) -> Self {
        Self {
            value: -self.value,
            expression: self.expression.as_ref().map(|e| format!("-({e})")),
        }
    }
}

/// The cells along what a step makes, such as an extrusion.
#[derive(Clone, Debug, PartialEq)]
pub struct StepCount {
    /// Cells where no neighbouring block decides.
    pub fallback: u32,
    /// The count typed, if one was.
    pub typed: Option<u32>,
    /// The expression of variables giving the count.
    pub link: Option<String>,
}

/// What a step does, with its values.
#[derive(Clone, Debug, PartialEq)]
pub enum StepAction {
    /// Create vertex.
    Vertex {
        /// The new point.
        corner: StepCorner,
    },
    /// Create edge.
    Edge {
        /// Its ends.
        corners: [StepCorner; 2],
    },
    /// Create face.
    Face {
        /// Its corners in loop order.
        corners: Vec<StepCorner>,
        /// The picked edges it was made from; none if it was made from points.
        edges: Vec<LineId>,
    },
    /// Create block.
    Block {
        /// Its corners in blockMesh's order.
        corners: Box<[StepCorner; 8]>,
        /// The picked faces it was made from; none if it was made from points.
        faces: Vec<FaceId>,
        /// Its cells.
        cells: StepCells,
    },
    /// Extrude faces.
    Extrude {
        /// The picked faces; those two blocks share by now are left out.
        faces: Vec<FaceId>,
        /// How far the new blocks reach.
        depth: StepValue,
        /// The way loose faces grow (toward the viewer when they were extruded).
        toward: DVec3,
        /// The cells along the extrusion.
        along: StepCount,
    },
    /// Move, Rotate or Scale.
    Transform(Box<Transform>),
    /// Delete.
    Delete {
        /// The picked elements, sorted; those that are gone are left out.
        picked: Vec<Part>,
        /// The picked reference planes and axes, by name.
        references: Vec<String>,
    },
    /// Revolve, Pattern, Subdivide, Split, Join, Merge or Insert template.
    Build(Box<Build>),
    /// Edge shape, Edit edge, Edit block, and the other steps that set something.
    Adjust(Box<Adjustment>),
    /// Patches, regions, references, geometry and non-conformal couples.
    Mark(Box<Mark>),
    /// Relations, locks and anchors.
    Relate(Box<Relate>),
    /// Points that were moved in the file, outside the program, since the steps were written.
    Outside {
        /// The points, each with where the file has it.
        points: Vec<StepCorner>,
    },
}

impl StepAction {
    /// The corners, in order.
    pub fn corners(&self) -> &[StepCorner] {
        match self {
            StepAction::Vertex { corner } => std::slice::from_ref(corner),
            StepAction::Edge { corners } => corners,
            StepAction::Face { corners, .. } => corners,
            StepAction::Block { corners, .. } => corners.as_slice(),
            StepAction::Extrude { .. }
            | StepAction::Transform(_)
            | StepAction::Build(_)
            | StepAction::Adjust(_)
            | StepAction::Mark(_)
            | StepAction::Relate(_)
            | StepAction::Delete { .. } => &[],
            StepAction::Outside { points } => points,
        }
    }

    /// The corners, to change.
    pub fn corners_mut(&mut self) -> &mut [StepCorner] {
        match self {
            StepAction::Vertex { corner } => std::slice::from_mut(corner),
            StepAction::Edge { corners } => corners,
            StepAction::Face { corners, .. } => corners,
            StepAction::Block { corners, .. } => corners.as_mut_slice(),
            StepAction::Extrude { .. }
            | StepAction::Transform(_)
            | StepAction::Build(_)
            | StepAction::Adjust(_)
            | StepAction::Mark(_)
            | StepAction::Relate(_)
            | StepAction::Delete { .. } => &mut [],
            StepAction::Outside { points } => points,
        }
    }

    /// The step's name, as the undo history has it ("Create edge", "Move 1 block").
    pub fn title(&self) -> Message<StatusId> {
        let with_elements = |id, picked: &[Part], references: &[String]| {
            Message::new(id).with_text("elements", picks_text(picked, references.len()))
        };
        Message::new(match self {
            StepAction::Vertex { .. } => status::step::CREATE_VERTEX,
            StepAction::Edge { .. } => status::step::CREATE_EDGE,
            StepAction::Face { .. } => status::step::CREATE_FACE,
            StepAction::Block { .. } => status::step::CREATE_BLOCK,
            StepAction::Extrude { .. } => status::step::EXTRUDE_FACES,
            StepAction::Outside { .. } => status::step::CHANGED_OUTSIDE,
            StepAction::Transform(transform) => {
                let id = match transform.change {
                    Change::Move { .. } => status::step::MOVE_ELEMENTS,
                    Change::Rotate { .. } => status::step::ROTATE_ELEMENTS,
                    Change::Scale { .. } => status::step::SCALE_ELEMENTS,
                };
                return with_elements(id, &transform.picked, &transform.references);
            }
            StepAction::Build(build) => return build.title(),
            StepAction::Adjust(adjustment) => return adjustment.title(),
            StepAction::Mark(mark) => return mark.title(),
            StepAction::Relate(relate) => return relate.title(),
            StepAction::Delete { picked, references } => {
                return with_elements(status::step::DELETE_ELEMENTS, picked, references);
            }
        })
    }

    /// What the step does the same to, each on its own: one that is left is enough.
    pub fn targets(&self) -> Vec<Part> {
        match self {
            StepAction::Extrude { faces, .. } => faces.iter().copied().map(Part::Face).collect(),
            StepAction::Outside { points } => points.iter().map(|p| Part::Point(p.point)).collect(),
            StepAction::Transform(transform) => transform.picked.clone(),
            StepAction::Build(build) => build.targets(),
            StepAction::Adjust(adjustment) => adjustment.targets(),
            StepAction::Mark(mark) => mark.targets(),
            StepAction::Relate(relate) => relate.targets(),
            StepAction::Delete { picked, .. } => picked.clone(),
            _ => Vec::new(),
        }
    }

    /// What the step cannot do without: the picked edges or faces, else the picked points,
    /// or the pivot.
    pub fn parts(&self) -> Vec<Part> {
        match self {
            StepAction::Face { edges, .. } if !edges.is_empty() => {
                edges.iter().copied().map(Part::Line).collect()
            }
            StepAction::Block { faces, .. } if !faces.is_empty() => {
                faces.iter().copied().map(Part::Face).collect()
            }
            StepAction::Outside { .. } => Vec::new(),
            StepAction::Build(build) => build.parts(),
            StepAction::Adjust(adjustment) => adjustment.parts(),
            StepAction::Mark(mark) => mark.parts(),
            StepAction::Relate(relate) => relate.parts(),
            StepAction::Transform(transform) => match transform.pivot {
                StepPivot::Point(point) => vec![Part::Point(point)],
                _ => Vec::new(),
            },
            _ => self
                .corners()
                .iter()
                .filter(|c| c.placed.is_none())
                .map(|c| Part::Point(c.point))
                .collect(),
        }
    }

    /// Everything the step works with: targets, parts, the points it moves onto, and the
    /// elements of a relation it takes away.
    pub fn uses(&self) -> Vec<Part> {
        if let StepAction::Relate(relate) = self {
            return relate.elements();
        }
        let mut uses = self.targets();
        uses.extend(self.parts());
        if let StepAction::Transform(transform) = self {
            uses.extend(transform.points_moved_onto().map(Part::Point));
        }
        uses
    }

    /// The action with `one` in place of each part and `all` in place of its targets.
    fn with_stand_ins(
        &self,
        one: &dyn Fn(Part) -> Part,
        all: &dyn Fn(&[Part]) -> Vec<Part>,
    ) -> Self {
        let point = |id: VertexId| match one(Part::Point(id)) {
            Part::Point(id) => id,
            _ => id,
        };
        let mut action = self.clone();
        match &mut action {
            StepAction::Face { edges, .. } => {
                for edge in edges.iter_mut() {
                    if let Part::Line(id) = one(Part::Line(*edge)) {
                        *edge = id;
                    }
                }
            }
            StepAction::Block { faces, .. } => {
                for face in faces.iter_mut() {
                    if let Part::Face(id) = one(Part::Face(*face)) {
                        *face = id;
                    }
                }
            }
            StepAction::Extrude { faces, .. } => {
                let parts: Vec<Part> = faces.iter().copied().map(Part::Face).collect();
                *faces = (all(&parts).into_iter())
                    .filter_map(|part| match part {
                        Part::Face(id) => Some(id),
                        _ => None,
                    })
                    .collect();
            }
            StepAction::Transform(transform) => {
                transform.picked = all(&transform.picked);
                if let StepPivot::Point(id) = &mut transform.pivot {
                    *id = point(*id);
                }
            }
            StepAction::Build(build) => **build = build.with_stand_ins(one, all),
            StepAction::Adjust(own) => **own = own.with_stand_ins(one, all),
            StepAction::Mark(mark) => **mark = mark.with_stand_ins(one, all),
            StepAction::Relate(relate) => **relate = relate.with_stand_ins(one, all),
            StepAction::Delete { picked, .. } => *picked = all(picked),
            StepAction::Vertex { .. } | StepAction::Edge { .. } | StepAction::Outside { .. } => {}
        }
        for corner in action
            .corners_mut()
            .iter_mut()
            .filter(|c| c.placed.is_none())
        {
            corner.point = point(corner.point);
        }
        action
    }

    /// The values of the step, in a fixed order.
    pub(super) fn values_mut(&mut self) -> Vec<&mut StepValue> {
        match self {
            StepAction::Extrude { depth, .. } => vec![depth],
            StepAction::Transform(transform) => transform.change.values_mut(),
            StepAction::Build(build) => build.values_mut(),
            StepAction::Adjust(adjustment) => adjustment.values_mut(),
            StepAction::Mark(mark) => mark.values_mut(),
            _ => Vec::new(),
        }
    }

    /// True if the step can give points it was given another place, or say how they move.
    fn moves_points(&self) -> bool {
        match self {
            StepAction::Transform(_) | StepAction::Outside { .. } | StepAction::Relate(_) => true,
            StepAction::Build(build) => matches!(**build, Build::Merge { .. }),
            StepAction::Adjust(adjustment) => matches!(
                **adjustment,
                Adjustment::Length { .. } | Adjustment::Snap { .. }
            ),
            _ => false,
        }
    }

    /// What it needs by name.
    pub fn names_used(&self) -> Vec<StepName> {
        let references = |names: &[String]| -> Vec<StepName> {
            names.iter().cloned().map(StepName::Reference).collect()
        };
        let axis = |axis: Option<&StepAxis>| {
            let name = axis.and_then(|axis| axis.reference.clone());
            name.map(StepName::Reference).into_iter().collect()
        };
        let geometry = |names: &[String]| names.iter().cloned().map(StepName::Geometry).collect();
        match self {
            StepAction::Transform(transform) => references(&transform.references),
            StepAction::Delete {
                references: own, ..
            } => references(own),
            StepAction::Build(build) => axis(build.axis()),
            StepAction::Mark(mark) => mark.names_used(),
            StepAction::Relate(relate) => relate.names_used(),
            StepAction::Adjust(adjustment) => match &**adjustment {
                Adjustment::Snap { plane, .. } => axis(Some(plane)),
                Adjustment::Shape {
                    geometry: names, ..
                }
                | Adjustment::Curve {
                    shape: LineShape::Project(names) | LineShape::ProjectCurve(names),
                    ..
                } => geometry(names),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// The names it gives, in a fixed order.
    pub fn names_made(&self) -> Vec<StepName> {
        match self {
            StepAction::Build(build) => match &**build {
                Build::Split { name, pair, .. } => (Some(StepName::Couple(name.clone()))
                    .into_iter())
                .filter(|_| *pair == super::patches::PairKind::NonConformal)
                .chain(["a", "b"].map(|side| StepName::Patch(format!("{name}_{side}"))))
                .collect(),
                _ => Vec::new(),
            },
            StepAction::Mark(mark) => mark.names_made(),
            StepAction::Relate(relate) => relate.names_made(),
            _ => Vec::new(),
        }
    }

    /// Calls what it uses by a new name. True if the old name means nothing any more after
    /// this step.
    fn rename(&mut self, old: &StepName, new: &StepName) -> bool {
        if let StepAction::Mark(mark) = self {
            return mark.rename(old, new);
        }
        let (StepName::Reference(old), StepName::Reference(new)) = (old, new) else {
            return false;
        };
        let rename = |names: &mut dyn Iterator<Item = &mut String>| {
            for name in names.filter(|name| *name == old) {
                name.clone_from(new);
            }
        };
        match self {
            StepAction::Relate(relate) => relate.rename_plane(old, new),
            StepAction::Transform(transform) => rename(&mut transform.references.iter_mut()),
            StepAction::Delete { references, .. } => {
                let is_deleted = references.contains(old);
                rename(&mut references.iter_mut());
                return is_deleted;
            }
            StepAction::Build(build) => {
                let axis = build.axis_mut().into_iter();
                rename(&mut axis.filter_map(|axis| axis.reference.as_mut()));
            }
            StepAction::Adjust(adjustment) => {
                if let Adjustment::Snap { plane, .. } = &mut **adjustment {
                    rename(&mut plane.reference.iter_mut());
                }
            }
            _ => {}
        }
        false
    }

    /// True if the step makes elements, false if it only changes or takes away what is there.
    pub fn makes_elements(&self) -> bool {
        match self {
            StepAction::Outside { .. }
            | StepAction::Transform(_)
            | StepAction::Adjust(_)
            | StepAction::Mark(_)
            | StepAction::Relate(_)
            | StepAction::Delete { .. } => false,
            StepAction::Build(build) => !matches!(**build, Build::Merge { .. }),
            _ => true,
        }
    }
}

/// How many elements of each kind `parts` are: "2 faces, 1 edge".
pub fn elements_text(parts: &[Part]) -> Message<ReportId> {
    let count = |is_kind: fn(&Part) -> bool| parts.iter().filter(|part| is_kind(part)).count();
    let counts = [
        (
            report::count::BLOCKS,
            count(|p| matches!(p, Part::Block(_))),
        ),
        (report::count::FACES, count(|p| matches!(p, Part::Face(_)))),
        (report::count::EDGES, count(|p| matches!(p, Part::Line(_)))),
        (
            report::count::POINTS,
            count(|p| matches!(p, Part::Point(_))),
        ),
    ];
    let counts: Vec<_> = (counts.into_iter())
        .filter(|(_, n)| *n > 0)
        .map(|(id, n)| Message::new(id).with("n", n))
        .collect();
    text_src::joined(counts, report::common::LIST_COMMA)
        .unwrap_or_else(|| Message::new(report::count::POINTS).with("n", 0))
}

/// [`elements_text`] with the picked references: "1 reference".
pub fn picks_text(parts: &[Part], n_references: usize) -> Message<ReportId> {
    let references = Message::new(report::count::REFERENCES).with("n", n_references);
    match (parts, n_references) {
        (_, 0) => elements_text(parts),
        ([], _) => references,
        _ => text_src::joined(
            [elements_text(parts), references],
            report::common::LIST_COMMA,
        )
        .expect("two texts"),
    }
}

/// Something a step was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// A point.
    Point(VertexId),
    /// An edge.
    Line(LineId),
    /// A face.
    Face(FaceId),
    /// A block.
    Block(BlockId),
}

/// The points `part` runs through in `model`; none if it is not there.
pub fn points_of_part(model: &BlockMeshModel, part: Part) -> Vec<VertexId> {
    match part {
        Part::Point(id) => (model.vertex(id)).map_or_else(Vec::new, |_| vec![id]),
        Part::Line(id) => (model.line(id)).map_or_else(Vec::new, |l| vec![l.start, l.end]),
        Part::Face(id) => (model.face(id)).map_or_else(Vec::new, |f| f.vertices.clone()),
        Part::Block(id) => (model.block(id)).map_or_else(Vec::new, |b| b.vertices.to_vec()),
    }
}

/// `parts` as the selection names them, by kind; those that are not in `model` left out.
pub fn keys_of_parts(
    model: &BlockMeshModel,
    parts: &[Part],
) -> Vec<(ElementKind, Vec<Vec<VertexId>>)> {
    let mut found: Vec<(ElementKind, Vec<Vec<VertexId>>)> = Vec::new();
    for part in parts {
        let kind = match part {
            Part::Point(_) => ElementKind::Point,
            Part::Line(_) => ElementKind::Line,
            Part::Face(_) => ElementKind::Face,
            Part::Block(_) => ElementKind::Block,
        };
        let points = points_of_part(model, *part);
        if points.is_empty() {
            continue;
        }
        let key = element_key(&points);
        match found.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, keys)) => keys.push(key),
            None => found.push((kind, vec![key])),
        }
    }
    found
}

/// The ids of what a step made besides its new points, by the points each element runs
/// through (sorted), so the same element gets the same id each time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Made {
    /// The edges.
    pub lines: BTreeMap<Vec<VertexId>, LineId>,
    /// The faces.
    pub faces: BTreeMap<Vec<VertexId>, FaceId>,
    /// The blocks.
    pub blocks: BTreeMap<Vec<VertexId>, BlockId>,
    /// The copies of points, by the point each was copied from.
    pub copies: BTreeMap<VertexId, VertexId>,
    /// The outer faces of an extrusion as last carried out, as loops.
    pub outer: Vec<Vec<VertexId>>,
    /// Where the pivot of a transform was and went, as last carried out (metres).
    pub pivot: Option<(DVec3, DVec3)>,
    /// What the step took away, as last carried out, with the points it ran through.
    pub removed: BTreeMap<Part, Vec<VertexId>>,
    /// What stands in for what the step took away, as last carried out.
    pub pieces: BTreeMap<Part, Vec<Part>>,
    /// The points of a build, by where each comes from, in the order they were first made.
    pub points: Vec<NewPoint>,
    /// The patches it added, as last carried out.
    pub patches: Vec<String>,
    /// What is picked after a build, by kind, as last carried out.
    pub picks: Vec<(ElementKind, Vec<Vec<VertexId>>)>,
}

/// What came of a step when the steps were carried out last.
#[derive(Clone, Debug, PartialEq)]
pub enum StepOutcome {
    /// It was carried out.
    Active,
    /// Switched off by hand.
    Suppressed,
    /// Not carried out: these parts are not there.
    Missing(Vec<Part>),
    /// Not carried out: its own rules refuse it, for this reason.
    Refused(Message<ReportId>),
}

/// One step of the tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// What it does.
    pub action: StepAction,
    /// True if it was switched off by hand.
    pub is_suppressed: bool,
    /// True if a preference made it ("Close faces and blocks automatically").
    pub is_automatic: bool,
    /// The ids of what it made.
    pub made: Made,
    /// What came of it last.
    pub outcome: StepOutcome,
    /// How many of its targets were left out last: gone, or not fit for it.
    pub n_left_out: usize,
    /// What the relations and locks did with it last.
    pub told: Told,
    /// What the opened file says of what it makes, for a step that stands for an element of
    /// it ([`super::step_opened`]).
    pub from_file: Option<Arc<FromFile>>,
}

/// What the relations and locks did with an edit, for the user.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    /// Points that kept their place, relations that went.
    pub notes: Vec<(diagnostics::Severity, Message<ReportId>)>,
    /// The block corners that moved along, with how far (metres).
    pub moved_corners: Vec<(VertexId, f64)>,
}

/// Commands run on a model one after the other, taken back together if one fails.
pub(super) struct Run<'a> {
    pub(super) model: &'a mut BlockMeshModel,
    /// What happens to relations that are in the way.
    pub(super) policy: ConflictPolicy,
    pub(super) told: Told,
    commands: Vec<ModelCommand>,
    inverses: Vec<ModelCommand>,
}

impl Run<'_> {
    pub(super) fn run(&mut self, commands: Vec<ModelCommand>) -> Result<(), StepOutcome> {
        for command in commands {
            let inverse = command
                .apply(self.model)
                .map_err(|error| StepOutcome::Refused(error.message()))?;
            self.inverses.push(inverse);
            self.commands.push(command);
        }
        Ok(())
    }

    fn take_back(&mut self) {
        for inverse in self.inverses.drain(..).rev() {
            inverse
                .apply(self.model)
                .expect("an inverse of an applied command always applies");
        }
    }
}

impl Step {
    /// A step that does `action`, not carried out yet.
    pub fn new(action: StepAction) -> Self {
        Self {
            action,
            is_suppressed: false,
            is_automatic: false,
            made: Made::default(),
            outcome: StepOutcome::Active,
            n_left_out: 0,
            told: Told::default(),
            from_file: None,
        }
    }

    /// [`Self::new`], made by a preference.
    pub(super) fn automatic(action: StepAction) -> Self {
        Self {
            is_automatic: true,
            ..Self::new(action)
        }
    }

    /// Carries the step out on `model` and notes what came of it, `replaced` saying what
    /// stands in for elements earlier steps took away; what this one replaces is added.
    /// Returns the commands that did it; none, with `model` as it was, if the step could not
    /// be carried out.
    pub fn carry_out(
        &mut self,
        model: &mut BlockMeshModel,
        replaced: &mut Replaced,
    ) -> Vec<ModelCommand> {
        self.carry_out_with(model, replaced, ConflictPolicy::Refuse)
    }

    /// [`Self::carry_out`] with relations that are in the way treated by `policy`.
    fn carry_out_with(
        &mut self,
        model: &mut BlockMeshModel,
        replaced: &mut Replaced,
        policy: ConflictPolicy,
    ) -> Vec<ModelCommand> {
        self.told = Told::default();
        self.n_left_out = 0;
        self.made.pivot = None;
        self.made.removed.clear();
        self.made.pieces.clear();
        self.made.patches.clear();
        if self.is_suppressed {
            self.outcome = StepOutcome::Suppressed;
            return Vec::new();
        }
        let is_missing = |part: &Part| points_of_part(model, *part).is_empty();
        let needs = self.action.uses();
        // What was cut up or joined is worked on as what it is by now; the step itself keeps
        // what it was given.
        let mut given = None;
        if needs.iter().any(is_missing) {
            let one = |part: Part| match replaced.of(model, part).as_slice() {
                [only] => *only,
                _ => part,
            };
            let all = |parts: &[Part]| -> Vec<Part> {
                let by_now = parts.iter().flat_map(|part| {
                    let by_now = replaced.of(model, *part);
                    if by_now.is_empty() {
                        vec![*part]
                    } else {
                        by_now
                    }
                });
                by_now.collect::<BTreeSet<Part>>().into_iter().collect()
            };
            let action = self.action.with_stand_ins(&one, &all);
            given = Some(std::mem::replace(&mut self.action, action));
        }
        let targets = self.action.targets();
        let n_targets = targets.len();
        let gone: Vec<Part> = targets.into_iter().filter(is_missing).collect();
        self.n_left_out = gone.len();
        let mut lacking: Vec<Part> = (self.action.parts().into_iter())
            .filter(is_missing)
            .collect();
        if n_targets > 0 && gone.len() == n_targets {
            lacking.extend(gone);
        }
        let commands = if lacking.is_empty() {
            let mut run = Run {
                model,
                policy,
                told: Told::default(),
                commands: Vec::new(),
                inverses: Vec::new(),
            };
            match self.make(&mut run) {
                Ok(()) => {
                    self.told = std::mem::take(&mut run.told);
                    self.outcome = StepOutcome::Active;
                    self.made.patches = (run.commands.iter())
                        .filter_map(|command| match command {
                            ModelCommand::AddPatch { patch, .. } => Some(patch.name.clone()),
                            _ => None,
                        })
                        .collect();
                    run.commands
                }
                Err(problem) => {
                    run.take_back();
                    self.outcome = problem;
                    Vec::new()
                }
            }
        } else {
            self.outcome = StepOutcome::Missing(lacking);
            Vec::new()
        };
        if let Some(given) = given {
            let mut done = std::mem::replace(&mut self.action, given);
            for (own, done) in self.action.values_mut().into_iter().zip(done.values_mut()) {
                *own = done.clone();
            }
            if let (StepAction::Relate(own), StepAction::Relate(done)) = (&mut self.action, &done) {
                own.take_values(done);
            }
        }
        replaced.extend(&self.made.pieces);
        commands
    }

    /// Makes the new points, then the element.
    fn make(&mut self, run: &mut Run) -> Result<(), StepOutcome> {
        let factor =
            dialects::openfoam14::metres_per_dictionary_unit(&run.model.settings().scaling);
        for corner in self.action.corners() {
            let Some(placed) = &corner.placed else {
                continue;
            };
            if let StepAction::Outside { .. } = self.action {
                let Some(vertex) = run.model.vertex(corner.point).cloned() else {
                    continue;
                };
                let mut settings = run.model.settings().clone();
                if settings.point_expressions.remove(&corner.point).is_some() {
                    run.run(vec![ModelCommand::set_settings(settings)])?;
                }
                let vertex = Vertex {
                    world_position: placed.position,
                    ..vertex
                };
                run.run(vec![ModelCommand::set_vertex(corner.point, vertex)])?;
            } else {
                let vertex = self.vertex_of_file(placed);
                run.run(vec![ModelCommand::add_vertex(corner.point, vertex)])?;
            }
            let expressions: Vec<(usize, String)> = placed
                .expressions
                .iter()
                .enumerate()
                .filter_map(|(axis, e)| Some((axis, e.clone()?)))
                .collect();
            if !expressions.is_empty() {
                let bind =
                    commands_to_bind_coordinates(run.model, corner.point, &expressions, factor)
                        .map_err(StepOutcome::Refused)?;
                run.run(bind)?;
            }
        }
        if self.bring(run)? {
            return Ok(());
        }
        let refused = |id: ReportId| StepOutcome::Refused(Message::new(id));
        let points: Vec<VertexId> = self.action.corners().iter().map(|c| c.point).collect();
        let position =
            |model: &BlockMeshModel, id: VertexId| model.vertex(id).map(|v| v.world_position);
        match &mut self.action {
            StepAction::Extrude {
                faces,
                depth,
                toward,
                along,
            } => {
                depth.follow(run.model.settings(), factor)?;
                if depth.value.is_nan() || depth.value <= 0.0 {
                    return Err(refused(report::extrude::DEPTH_NOT_POSITIVE));
                }
                let known = &self.made.copies;
                let (depth, fallback) = (depth.value, along.fallback);
                let extruded =
                    commands_to_extrude_onto(run.model, faces, depth, *toward, fallback, known)
                        .map_err(StepOutcome::Refused)?;
                self.n_left_out = faces.len() - extruded.blocks.len();
                for copy in &extruded.copies {
                    self.made.copies.insert(copy.corner, copy.copy);
                }
                self.made.outer = extruded.outer_faces;
                run.run(self.made.with_known_ids(extruded.commands))?;
                if let Some(count) = &mut along.typed {
                    *count = count_by(run.model.settings(), *count, along.link.as_deref())?;
                }
                for corners in extruded.blocks {
                    let Some(count) = along.typed else {
                        break;
                    };
                    let id = self.made.blocks[&element_key(&corners)];
                    let changes = changes_along(run.model, id, &self.made.copies, count)
                        .map_err(StepOutcome::Refused)?;
                    let changes = (changes.into_iter())
                        .map(|(id, block)| ModelCommand::set_block(id, block))
                        .collect();
                    run.run(changes)?;
                    let Some(block) = run.model.block(id).cloned() else {
                        continue;
                    };
                    let mut links = cell_links(run.model, id);
                    if let Some(direction) = direction_along(&block.vertices, &self.made.copies) {
                        links[direction].clone_from(&along.link);
                    }
                    let link = command_to_link_cells(run.model, id, &links, block.cells);
                    run.run(link.into_iter().collect())?;
                }
            }
            StepAction::Vertex { .. } | StepAction::Outside { .. } => {}
            StepAction::Transform(transform) => {
                self.made.pivot = Some(transform.carry_out(run, factor)?);
            }
            StepAction::Adjust(adjustment) => adjustment.carry_out(run, factor)?,
            StepAction::Mark(mark) => self.n_left_out += mark.carry_out(run, factor)?,
            StepAction::Relate(relate) => relate.carry_out(run, factor)?,
            StepAction::Delete { picked, references } => {
                let is_there = |name: &String| reference_named(run.model, name).is_some();
                if let (true, Some(name)) = (picked.is_empty(), references.first())
                    && !references.iter().any(is_there)
                {
                    return Err(StepOutcome::Refused(
                        Message::new(report::steps::NO_REFERENCE_NAMED).with("name", name),
                    ));
                }
                let keys = |kind: ElementKind| -> Vec<Vec<VertexId>> {
                    let all = keys_of_parts(run.model, picked).into_iter();
                    all.filter(|(k, _)| *k == kind)
                        .flat_map(|(_, keys)| keys)
                        .collect()
                };
                let deletion = commands_to_delete(
                    run.model,
                    &keys(ElementKind::Point),
                    &keys(ElementKind::Line),
                    &keys(ElementKind::Face),
                    &keys(ElementKind::Block),
                );
                // The relations on what goes, and the variables that gave its values, go too.
                run.settle(deletion.commands)?;
                let references = references.iter().cloned().collect();
                let removal = command_to_remove_references(run.model, &references);
                run.run(removal.into_iter().collect())?;
                self.made.removed = taken_away(run.model, &run.commands, &run.inverses);
            }
            StepAction::Build(build) => {
                let built = build.work_out(run.model, factor)?;
                let (origins, ids) = self.made.with_known_points(built.origins);
                let mut commands = built.commands;
                for command in &mut commands {
                    command.rename_points(&ids);
                }
                let commands = self.made.with_known_ids(commands);
                run.settle(commands)?;
                let known = |id: &VertexId| ids.get(id).copied().unwrap_or(*id);
                let known_key = |key: &Vec<VertexId>| {
                    element_key(&key.iter().map(known).collect::<Vec<VertexId>>())
                };
                self.made.picks = (built.picks.iter())
                    .map(|(kind, keys)| (*kind, keys.iter().map(known_key).collect()))
                    .collect();
                self.n_left_out += built.n_left_out;
                let gone = taken_away(run.model, &run.commands, &run.inverses);
                self.made.pieces =
                    pieces(run.model, &run.commands, &gone, &origins, &built.stand_ins);
                self.made.removed = gone;
            }
            StepAction::Edge { .. } => {
                if run.model.find_line_between(points[0], points[1]).is_some() {
                    return Err(refused(report::create::POINTS_JOINED_ALREADY));
                }
                let id = run.model.allocate_line_id();
                let line = Line {
                    start: points[0],
                    end: points[1],
                    shape: LineShape::Straight,
                };
                let commands = self
                    .made
                    .with_known_ids(vec![ModelCommand::add_line(id, line)]);
                run.run(commands)?;
            }
            StepAction::Face { .. } => {
                if run.model.find_face_by_loop(&points).is_some() {
                    return Err(refused(report::create::FACE_EXISTS));
                }
                let at: Option<Vec<DVec3>> =
                    points.iter().map(|id| position(run.model, *id)).collect();
                if at.as_deref().and_then(loop_normal).is_none() {
                    return Err(refused(report::create::ON_A_LINE));
                }
                let commands = commands_to_add_closed_face(run.model, &points, FaceKind::Plain);
                run.run(self.made.with_known_ids(commands))?;
            }
            StepAction::Block { cells, .. } => {
                let vertices: [VertexId; 8] = points.try_into().expect("eight corners");
                let key = element_key(&vertices);
                if run.model.find_block_by_corners(&vertices).is_some() {
                    return Err(refused(report::create::BLOCK_EXISTS));
                }
                right_handed(vertices, |id| position(run.model, id))
                    .map_err(StepOutcome::Refused)?;
                let commands = commands_to_add_block(run.model, vertices, cells.fallback);
                run.run(self.made.with_known_ids(commands))?;
                let id = self.made.blocks[&key];
                if let Some(typed) = &mut cells.typed {
                    for (count, link) in typed.iter_mut().zip(&cells.links) {
                        *count = count_by(run.model.settings(), *count, link.as_deref())?;
                    }
                    let typed = *typed;
                    let changes = block_changes(run.model, id, typed, &[None, None, None])
                        .map_err(StepOutcome::Refused)?;
                    let changes = changes
                        .into_iter()
                        .map(|(id, block)| ModelCommand::set_block(id, block))
                        .collect();
                    run.run(changes)?;
                    let link = command_to_link_cells(run.model, id, &cells.links, typed);
                    run.run(link.into_iter().collect())?;
                }
            }
        }
        // A value set by hand ends the expression that gave it.
        let ended = command_to_drop_bindings_of(run.model, &run.commands);
        run.run(ended.into_iter().collect())
    }

    /// True if a later edit of the same kind may go into it: it was done for all it was given,
    /// and by the user, not by an opened file.
    fn can_go_on(&self) -> bool {
        self.outcome == StepOutcome::Active && self.n_left_out == 0 && self.from_file.is_none()
    }

    /// True if the step can set the cells of block `id`: it made it, or edits it.
    pub(super) fn sets_cells_of(&self, id: BlockId) -> bool {
        let is_edited = matches!(&self.action, StepAction::Adjust(adjustment)
            if matches!(**adjustment, Adjustment::Cells { block, .. } if block == id));
        is_edited || self.made.blocks.values().any(|made| *made == id)
    }

    /// The points the step makes, or made before.
    pub fn new_points(&self) -> impl Iterator<Item = VertexId> {
        let makes_points = self.action.makes_elements();
        self.action
            .corners()
            .iter()
            .filter(move |c| makes_points && c.placed.is_some())
            .map(|c| c.point)
            .chain(self.made.copies.values().copied())
            .chain(self.made.points.iter().map(|point| point.id))
    }

    /// The elements the step is about, as the selection names them, by kind: what is
    /// selected after the tool ran. `model` holds what the step was given.
    pub fn elements(&self, model: &BlockMeshModel) -> Vec<(ElementKind, Vec<Vec<VertexId>>)> {
        let kind = match &self.action {
            StepAction::Outside { points } => {
                let points = points.iter().map(|p| vec![p.point]).collect();
                return vec![(ElementKind::Point, points)];
            }
            StepAction::Extrude { .. } => {
                return vec![(ElementKind::Face, self.made.outer.clone())];
            }
            StepAction::Transform(transform) => return keys_of_parts(model, &transform.picked),
            StepAction::Delete { .. } => return Vec::new(),
            StepAction::Build(_) => return self.made.picks.clone(),
            StepAction::Adjust(own) => return keys_of_parts(model, &own.elements()),
            StepAction::Relate(own) => return keys_of_parts(model, &own.elements_shown(model)),
            StepAction::Mark(mark) => {
                let patch = match &**mark {
                    Mark::EditPatch {
                        patch: Some(_),
                        name,
                        ..
                    } => model.patch(name),
                    _ => None,
                };
                let faces = patch.map_or_else(
                    || mark.targets(),
                    |patch| patch.faces.iter().copied().map(Part::Face).collect(),
                );
                return keys_of_parts(model, &faces);
            }
            StepAction::Vertex { .. } => ElementKind::Point,
            StepAction::Edge { .. } => ElementKind::Line,
            StepAction::Face { .. } => ElementKind::Face,
            StepAction::Block { .. } => ElementKind::Block,
        };
        let corners = self.action.corners().iter().map(|c| c.point).collect();
        vec![(kind, vec![corners])]
    }
}

impl Made {
    /// `origins` with the ids the points had before, by where they come from, in place of new
    /// ones, and what became of each new id; points that were not there before are noted.
    fn with_known_points(
        &mut self,
        origins: Vec<NewPoint>,
    ) -> (Vec<NewPoint>, BTreeMap<VertexId, VertexId>) {
        let mut known: BTreeMap<(Vec<VertexId>, u32), VertexId> = (self.points.iter())
            .map(|point| ((point.from.clone(), point.index), point.id))
            .collect();
        let mut ids: BTreeMap<VertexId, VertexId> = BTreeMap::new();
        let mut done = Vec::with_capacity(origins.len());
        for new in origins {
            // A point made of new points is known by what those are known as.
            let mut from: Vec<VertexId> = (new.from.iter())
                .map(|id| ids.get(id).copied().unwrap_or(*id))
                .collect();
            from.sort();
            let id = *(known.entry((from.clone(), new.index))).or_insert_with(|| {
                self.points.push(NewPoint {
                    id: new.id,
                    from: from.clone(),
                    index: new.index,
                });
                new.id
            });
            ids.insert(new.id, id);
            done.push(NewPoint {
                id,
                from,
                index: new.index,
            });
        }
        (done, ids)
    }

    /// `commands` with the ids elements had before in place of the new ones, wherever they
    /// are used; the ids of what was not there before are noted.
    fn with_known_ids(&mut self, mut commands: Vec<ModelCommand>) -> Vec<ModelCommand> {
        let mut lines: BTreeMap<LineId, LineId> = BTreeMap::new();
        let mut faces: BTreeMap<FaceId, FaceId> = BTreeMap::new();
        let mut blocks: BTreeMap<BlockId, BlockId> = BTreeMap::new();
        for command in &mut commands {
            match command {
                ModelCommand::AddLine { id, line, .. } => {
                    let key = element_key(&[line.start, line.end]);
                    let known = *self.lines.entry(key).or_insert(*id);
                    lines.insert(std::mem::replace(id, known), known);
                }
                ModelCommand::SetLine { id, .. } | ModelCommand::RemoveLine { id } => {
                    *id = lines.get(id).copied().unwrap_or(*id);
                }
                ModelCommand::AddFace { id, face, .. } => {
                    let key = element_key(&face.vertices);
                    let known = *self.faces.entry(key).or_insert(*id);
                    faces.insert(std::mem::replace(id, known), known);
                }
                ModelCommand::SetFace { id, .. } | ModelCommand::RemoveFace { id } => {
                    *id = faces.get(id).copied().unwrap_or(*id);
                }
                ModelCommand::SetPatch { patch, .. } | ModelCommand::AddPatch { patch, .. } => {
                    for id in &mut patch.faces {
                        *id = faces.get(id).copied().unwrap_or(*id);
                    }
                }
                ModelCommand::AddBlock { id, block, .. } => {
                    let key = element_key(&block.vertices);
                    let known = *self.blocks.entry(key).or_insert(*id);
                    blocks.insert(std::mem::replace(id, known), known);
                }
                ModelCommand::SetBlock { id, .. } | ModelCommand::RemoveBlock { id } => {
                    *id = blocks.get(id).copied().unwrap_or(*id);
                }
                _ => {}
            }
        }
        commands
    }
}

/// The count `link` gives by the variables of `settings`, or `count` without one.
pub(super) fn count_by(
    settings: &Settings,
    count: u32,
    link: Option<&str>,
) -> Result<u32, StepOutcome> {
    let mut value = StepValue {
        value: f64::from(count),
        expression: link.map(str::to_string),
    };
    Ok(cell_count(value.follow(settings, 1.0)?))
}

/// The direction of a block with `corners` that runs from points to their `copies`: the one
/// it was extruded along.
pub fn direction_along(
    corners: &[VertexId; 8],
    copies: &BTreeMap<VertexId, VertexId>,
) -> Option<usize> {
    let is_copy = |a: VertexId, b: VertexId| copies.get(&a) == Some(&b);
    (HEX_EDGE_CORNERS.iter())
        .position(|[i, j]| {
            let (a, b) = (corners[*i], corners[*j]);
            is_copy(a, b) || is_copy(b, a)
        })
        .map(|edge| edge / 4)
}

/// The blocks that change when block `id` gets `count` cells along its extrusion.
fn changes_along(
    model: &BlockMeshModel,
    id: BlockId,
    copies: &BTreeMap<VertexId, VertexId>,
    count: u32,
) -> Result<Vec<(BlockId, Block)>, Message<ReportId>> {
    let Some(block) = model.block(id) else {
        return Ok(Vec::new());
    };
    let Some(direction) = direction_along(&block.vertices, copies) else {
        return Ok(Vec::new());
    };
    let mut cells = block.cells;
    cells[direction] = count;
    block_changes(model, id, cells, &[None, None, None])
}

/// New steps carried out one after the other: the steps and the commands that did them.
#[derive(Clone, Debug, Default)]
pub struct NewSteps {
    /// The steps.
    pub steps: Vec<Step>,
    /// The place of the step asked for; one that removes relations can stand before it.
    pub main: usize,
    /// What the relations did.
    pub told: Told,
    /// Their commands together, for one undo step.
    pub commands: Vec<ModelCommand>,
}

/// Works `action` out on `model` and, with `closes_automatically`, the faces and blocks that
/// close with it (new blocks taking `default_cells` where no neighbour decides), each as a
/// step of its own. A relation the action ends, because it does not fit any more or because
/// `policy` breaks those in the way, is removed by a step before it.
///
/// # Errors
/// Why the action itself cannot be done. A closing that cannot be done is left out.
pub fn plan_steps(
    model: &BlockMeshModel,
    action: StepAction,
    closes_automatically: bool,
    default_cells: u32,
    policy: ConflictPolicy,
) -> Result<NewSteps, StepOutcome> {
    let mut scratch = model.clone();
    let mut new = NewSteps::default();
    let mut first = Step::new(action.clone());
    let mut commands = first.carry_out_with(&mut scratch, &mut Replaced::default(), policy);
    if first.outcome != StepOutcome::Active {
        return Err(first.outcome);
    }
    new.told = first.told.clone();
    let is_removal =
        matches!(&action, StepAction::Relate(relate) if matches!(**relate, Relate::Remove(_)));
    let lost = if is_removal {
        Vec::new()
    } else {
        relations_lost(model, &scratch)
    };
    if !lost.is_empty() {
        scratch = model.clone();
        let removal = StepAction::Relate(Box::new(Relate::Remove(lost)));
        new.add_automatic(removal, &mut scratch);
        new.main = new.steps.len();
        first = Step::new(action);
        commands = first.carry_out(&mut scratch, &mut Replaced::default());
        if first.outcome != StepOutcome::Active {
            return Err(first.outcome);
        }
    }
    new.commands.extend(commands);
    let action = first.action.clone();
    new.steps.push(first);
    if !closes_automatically {
        return Ok(new);
    }
    let points: Vec<VertexId> = action.corners().iter().map(|c| c.point).collect();
    let mut faces = Vec::new();
    match &action {
        StepAction::Edge { .. } => {
            for loop_ids in loops_closed_by_edge(&scratch, points[0], points[1]) {
                let n = loop_ids.len();
                let edges = (0..n)
                    .filter_map(|i| scratch.find_line_between(loop_ids[i], loop_ids[(i + 1) % n]))
                    .collect();
                let action = StepAction::Face {
                    corners: loop_ids.iter().copied().map(StepCorner::picked).collect(),
                    edges,
                };
                if new.add_automatic(action, &mut scratch) {
                    faces.push(loop_ids);
                }
            }
        }
        StepAction::Face { .. } => faces.push(points),
        StepAction::Vertex { .. }
        | StepAction::Block { .. }
        | StepAction::Extrude { .. }
        | StepAction::Transform(_)
        | StepAction::Build(_)
        | StepAction::Adjust(_)
        | StepAction::Mark(_)
        | StepAction::Relate(_)
        | StepAction::Delete { .. }
        | StepAction::Outside { .. } => {}
    }
    for loop_ids in faces {
        let shell = scratch
            .find_face_by_loop(&loop_ids)
            .and_then(|face| shell_around(&scratch, face));
        let hex = shell.as_ref().and_then(|shell| {
            let position = |id: VertexId| scratch.vertex(id).map(|v| v.world_position);
            block_from_shell(shell)
                .and_then(|hex| right_handed(hex, position))
                .ok()
        });
        let (Some(shell), Some(hex)) = (shell, hex) else {
            continue;
        };
        let action = StepAction::Block {
            corners: Box::new(hex.map(StepCorner::picked)),
            faces: shell
                .iter()
                .filter_map(|loop_ids| scratch.find_face_by_loop(loop_ids))
                .collect(),
            cells: StepCells {
                fallback: default_cells,
                typed: None,
                links: Default::default(),
            },
        };
        new.add_automatic(action, &mut scratch);
    }
    Ok(new)
}

impl NewSteps {
    /// Adds the step of a preference if it can be done on `scratch`; true if so.
    fn add_automatic(&mut self, action: StepAction, scratch: &mut BlockMeshModel) -> bool {
        let mut step = Step::automatic(action);
        let commands = step.carry_out(scratch, &mut Replaced::default());
        if step.outcome != StepOutcome::Active {
            return false;
        }
        self.commands.extend(commands);
        self.steps.push(step);
        true
    }
}

/// Which row of the tree something came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// It was in the file that was opened.
    OpenedFile,
    /// This step made it, by its place in [`StepTree::steps`].
    Step(usize),
}

/// The steps and the model they start from. Cheap to clone, so every undo step keeps the
/// tree from before and after it.
#[derive(Clone, Debug, Default)]
pub struct StepTree {
    /// The model before the first step; `None` while there is no step.
    base: Option<Arc<BlockMeshModel>>,
    steps: Arc<Vec<Arc<Step>>>,
}

impl StepTree {
    /// The tree of `steps` on `base`, the model before them; to be carried out.
    pub fn from_parts(base: BlockMeshModel, steps: Vec<Step>) -> Self {
        Self {
            base: Some(Arc::new(base)),
            steps: Arc::new(steps.into_iter().map(Arc::new).collect()),
        }
    }

    /// The tree with `steps` instead of its own; to be carried out.
    pub(super) fn with_steps(&self, steps: Vec<Arc<Step>>) -> Self {
        Self {
            base: self.base.clone(),
            steps: Arc::new(steps),
        }
    }

    /// The model before the first step, if there is a step.
    pub fn base(&self) -> Option<&BlockMeshModel> {
        self.base.as_deref()
    }

    /// The tree on `base` instead of the model its steps started from.
    pub fn with_base(&self, base: BlockMeshModel) -> Self {
        Self {
            base: Some(Arc::new(base)),
            steps: self.steps.clone(),
        }
    }

    /// The tree with other ids for blocks and edges its steps made; to be carried out again.
    pub fn with_ids(
        &self,
        blocks: &BTreeMap<BlockId, BlockId>,
        lines: &BTreeMap<LineId, LineId>,
    ) -> Self {
        let rename = |part: Part| match part {
            Part::Block(id) => Part::Block(blocks.get(&id).copied().unwrap_or(id)),
            Part::Line(id) => Part::Line(lines.get(&id).copied().unwrap_or(id)),
            part => part,
        };
        let mut tree = self.clone();
        for step in Arc::make_mut(&mut tree.steps) {
            let step = Arc::make_mut(step);
            for id in step.made.blocks.values_mut() {
                *id = blocks.get(id).copied().unwrap_or(*id);
            }
            for id in step.made.lines.values_mut() {
                *id = lines.get(id).copied().unwrap_or(*id);
            }
            let all = |parts: &[Part]| {
                let mut renamed: Vec<Part> = parts.iter().copied().map(rename).collect();
                if renamed != parts {
                    renamed.sort();
                }
                renamed
            };
            step.action = step.action.with_stand_ins(&rename, &all);
            if let Some(from_file) = step.from_file.as_mut().filter(|_| !lines.is_empty()) {
                Arc::make_mut(from_file).with_lines_renamed(lines);
            }
        }
        tree
    }

    /// The steps, oldest first.
    pub fn steps(&self) -> &[Arc<Step>] {
        &self.steps
    }

    /// True if there were elements before the first step.
    pub fn has_opened_elements(&self) -> bool {
        self.base
            .as_ref()
            .is_some_and(|base| base.iter_vertices().next().is_some())
    }

    /// The tree with `new` steps at its end, `before` being the model they were made on.
    pub fn with_new(&self, before: &BlockMeshModel, new: Vec<Step>) -> Self {
        let mut tree = self.clone();
        if tree.base.is_none() {
            tree.base = Some(Arc::new(before.clone()));
        }
        Arc::make_mut(&mut tree.steps).extend(new.into_iter().map(Arc::new));
        tree
    }

    /// The tree with `action` in step `index`; names it gives otherwise than before are
    /// changed in the later steps ([`Self::with_names_followed`]).
    pub fn with_action(&self, index: usize, action: StepAction) -> Self {
        let before = self.steps[index].action.names_made();
        let after = action.names_made();
        self.with_changed(index, |step| step.action = action)
            .with_names_followed(index, &before, &after)
    }

    /// The tree with the names `before` called `after` in the steps that come after step
    /// `index`, which gives them, until one of them renames or deletes what has the name.
    pub fn with_names_followed(
        mut self,
        index: usize,
        before: &[StepName],
        after: &[StepName],
    ) -> Self {
        for (old, new) in before.iter().zip(after).filter(|(old, new)| old != new) {
            for step in Arc::make_mut(&mut self.steps).iter_mut().skip(index + 1) {
                if !step.action.names_used().contains(old) {
                    continue;
                }
                if Arc::make_mut(step).action.rename(old, new) {
                    break;
                }
            }
        }
        self
    }

    /// The tree with step `index` switched off or on; to be carried out again.
    pub fn with_suppressed(&self, index: usize, is_suppressed: bool) -> Self {
        self.with_changed(index, |step| step.is_suppressed = is_suppressed)
    }

    /// The tree with step `index` changed by `change`; to be carried out again.
    pub fn with_changed(&self, index: usize, change: impl FnOnce(&mut Step)) -> Self {
        let mut tree = self.clone();
        if let Some(step) = Arc::make_mut(&mut tree.steps).get_mut(index) {
            change(Arc::make_mut(step));
        }
        tree
    }

    /// The tree with every step changed by `change`; to be carried out again.
    pub(super) fn with_each_changed(&self, mut change: impl FnMut(&mut Step)) -> Self {
        let mut tree = self.clone();
        for slot in Arc::make_mut(&mut tree.steps) {
            let mut step = slot.as_ref().clone();
            change(&mut step);
            if step != **slot {
                *slot = Arc::new(step);
            }
        }
        tree
    }

    /// The tree with the block of step `index` given the counts `cells` by `links`, `model`
    /// being the model as it is. The counts go on through the blocks that share a direction,
    /// as anywhere: blocks whose counts were typed too get the new ones.
    ///
    /// # Errors
    /// Counts the block cannot have (two of its directions hang together).
    pub fn with_cells(
        &self,
        index: usize,
        cells: [u32; 3],
        links: [Option<String>; 3],
        model: &BlockMeshModel,
    ) -> Result<Self, Message<ReportId>> {
        let own = self
            .steps
            .get(index)
            .and_then(|step| step.made.blocks.values().next().copied());
        let changes = match own.filter(|id| model.block(*id).is_some()) {
            Some(id) => block_changes(model, id, cells, &[None, None, None])?,
            None => Vec::new(),
        };
        let tree = self.with_changed(index, |step| {
            if let StepAction::Block { cells: kept, .. } = &mut step.action {
                kept.typed = Some(cells);
                kept.links = links;
            }
        });
        Ok(tree.with_counts_passed_on(&changes, index, model))
    }

    /// The tree with `count` cells by `link` along the extrusion of step `index`, `model`
    /// being the model as it is; the count goes on through other blocks as in
    /// [`Self::with_cells`].
    ///
    /// # Errors
    /// A count a block cannot have.
    pub fn with_count_along(
        &self,
        index: usize,
        count: u32,
        link: Option<String>,
        model: &BlockMeshModel,
    ) -> Result<Self, Message<ReportId>> {
        let mut scratch = model.clone();
        let mut changes = Vec::new();
        if let Some(step) = self.steps.get(index) {
            for id in step.made.blocks.values() {
                for (id, block) in changes_along(&scratch, *id, &step.made.copies, count)? {
                    let command = ModelCommand::set_block(id, block.clone());
                    command.apply(&mut scratch).map_err(|e| e.message())?;
                    changes.push((id, block));
                }
            }
        }
        let tree = self.with_changed(index, |step| {
            if let StepAction::Extrude { along, .. } = &mut step.action {
                along.typed = Some(count);
                along.link = link;
            }
        });
        Ok(tree.with_counts_passed_on(&changes, index, model))
    }

    /// The tree with `adjustment` in step `index`, `model` being the model as it is. Counts
    /// that change go on through other blocks as in [`Self::with_cells`].
    ///
    /// # Errors
    /// Counts the block cannot have.
    pub fn with_adjustment(
        &self,
        index: usize,
        adjustment: Adjustment,
        model: &BlockMeshModel,
    ) -> Result<Self, Message<ReportId>> {
        let mut changes = Vec::new();
        if let Adjustment::Cells { block, settings } = &adjustment
            && let Some(standing) = model.block(*block)
        {
            let count = |d: usize| settings.counts[d].as_ref().map(|c| cell_count(c.value));
            let cells = std::array::from_fn(|d| count(d).unwrap_or(standing.cells[d]));
            changes = block_changes(model, *block, cells, &[None, None, None])?;
        }
        let tree = self.with_changed(index, |step| {
            step.action = StepAction::Adjust(Box::new(adjustment));
        });
        Ok(tree.with_counts_passed_on(&changes, index, model))
    }

    /// The tree with the counts of `changes` in every step but `index` that gave one of
    /// these blocks a typed count, or the later step would win over the count just typed.
    fn with_counts_passed_on(
        mut self,
        changes: &[(BlockId, Block)],
        index: usize,
        model: &BlockMeshModel,
    ) -> Self {
        for (id, block) in changes {
            let Some(before) = model.block(*id).map(|b| b.cells) else {
                continue;
            };
            let standing = cell_links(model, *id);
            // An expression stays where it gave the count that stays.
            let link = |d: usize| standing[d].clone().filter(|_| before[d] == block.cells[d]);
            for (_, step) in (Arc::make_mut(&mut self.steps).iter_mut().enumerate())
                .filter(|(i, step)| *i != index && step.sets_cells_of(*id))
            {
                let step = Arc::make_mut(step);
                match &mut step.action {
                    StepAction::Adjust(adjustment) => {
                        if let Adjustment::Cells { settings, .. } = &mut **adjustment {
                            for (d, count) in settings.counts.iter_mut().enumerate() {
                                if let Some(count) = count {
                                    count.value = f64::from(block.cells[d]);
                                    count.expression = link(d);
                                }
                            }
                        }
                    }
                    StepAction::Block { cells, .. } if cells.typed.is_some() => {
                        cells.typed = Some(block.cells);
                        cells.links = std::array::from_fn(link);
                    }
                    StepAction::Extrude { along, .. } if along.typed.is_some() => {
                        if let Some(d) = direction_along(&block.vertices, &step.made.copies) {
                            along.typed = Some(block.cells[d]);
                            along.link = link(d);
                        }
                    }
                    _ => {}
                }
            }
        }
        self
    }

    /// Carries out all steps again from the opened model. Returns the tree with what came of
    /// each step, and the model. `current` is the model as it is: ids used since then are
    /// not given out again.
    pub fn redone(&self, current: &BlockMeshModel) -> (Self, BlockMeshModel) {
        let Some(base) = &self.base else {
            return (self.clone(), current.clone());
        };
        let mut model = base.as_ref().clone();
        model.reserve_ids_of(current);
        let mut tree = self.clone();
        let mut replaced = Replaced::default();
        let n_opened = self.n_opened();
        for (index, slot) in Arc::make_mut(&mut tree.steps).iter_mut().enumerate() {
            let mut step = slot.as_ref().clone();
            step.carry_out(&mut model, &mut replaced);
            if index + 1 == n_opened {
                // What the file held is what changes are told from.
                model.mark_exported();
            }
            if step != **slot {
                *slot = Arc::new(step);
            }
        }
        (tree, model)
    }

    /// Where each element came from: the step that made it.
    pub fn makers(&self) -> BTreeMap<Part, usize> {
        let mut makers = BTreeMap::new();
        for (index, step) in self.steps.iter().enumerate() {
            let parts = (step.new_points().map(Part::Point))
                .chain(step.made.lines.values().copied().map(Part::Line))
                .chain(step.made.faces.values().copied().map(Part::Face))
                .chain(step.made.blocks.values().copied().map(Part::Block));
            for part in parts {
                makers.entry(part).or_insert(index);
            }
        }
        makers
    }

    /// True if `other` holds the very same steps.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.steps, &other.steps)
    }

    /// The step that `next`, a transform just worked out on `model`, goes on with, and that
    /// step with `next` in it: the last one of its kind on the same elements, if no step
    /// since then uses them ("moving a point four times to where it belongs is one move").
    /// `unit` is the metres per dictionary unit.
    pub fn step_to_extend(
        &self,
        model: &BlockMeshModel,
        next: &Transform,
        unit: f64,
    ) -> Option<(usize, Transform)> {
        let points = next.points(model);
        let is_held =
            |id: &VertexId| (model.vertex(*id)).is_some_and(|v| !v.projection_geometry.is_empty());
        // A midpoint that takes in points held on geometry shifts with every turn.
        if next.pivot == StepPivot::Middle
            && !matches!(next.change, Change::Move { .. })
            && points.iter().any(is_held)
        {
            return None;
        }
        let names = StepAction::Transform(Box::new(next.clone())).names_used();
        self.last_step_on(model, &points, &names, |action| match action {
            StepAction::Transform(own) => own.extended_by(next, unit),
            _ => None,
        })
    }

    /// The step that `next`, about to be done on `model`, goes on with, and that step with
    /// `next` in it: the same thing set last on the same element, if no step since then uses
    /// its points.
    pub fn adjustment_to_extend(
        &self,
        model: &BlockMeshModel,
        next: &Adjustment,
    ) -> Option<(usize, Adjustment)> {
        let points = (next.elements().iter())
            .flat_map(|part| points_of_part(model, *part))
            .collect();
        let found = self.last_step_on(model, &points, &[], |action| match action {
            StepAction::Adjust(own) => own.extended_by(next),
            _ => None,
        })?;
        // Cells and gradings reach blocks that share no point with this one: a step since
        // then that sets them could win over the one that goes on.
        let sets_cells = |step: &Arc<Step>| {
            !step.made.blocks.is_empty()
                || matches!(&step.action, StepAction::Adjust(own) if own.sets_cells())
        };
        let is_last = !self.steps[found.0 + 1..].iter().any(sets_cells);
        (is_last || !next.sets_cells()).then_some(found)
    }

    /// The step that `next`, about to be done on `model`, goes on with, and that step with
    /// `next` in it ([`Self::adjustment_to_extend`]; a mark goes on only right after its like).
    pub fn action_to_extend(
        &self,
        model: &BlockMeshModel,
        next: &StepAction,
    ) -> Option<(usize, StepAction)> {
        match next {
            StepAction::Adjust(next) => {
                let (index, both) = self.adjustment_to_extend(model, next)?;
                Some((index, StepAction::Adjust(Box::new(both))))
            }
            StepAction::Mark(next) => {
                let last = self.steps.last()?;
                let StepAction::Mark(own) = &last.action else {
                    return None;
                };
                let is_whole = last.can_go_on();
                let both = own.extended_by(next).filter(|_| is_whole)?;
                Some((self.steps.len() - 1, StepAction::Mark(Box::new(both))))
            }
            StepAction::Relate(next) => {
                let names = next.names_used();
                for (index, step) in self.steps.iter().enumerate().rev() {
                    if let (StepAction::Relate(own), true) = (&step.action, step.can_go_on())
                        && let Some(both) = own.extended_by(next)
                    {
                        return Some((index, StepAction::Relate(Box::new(both))));
                    }
                    // Locks and anchors go on only right after their like.
                    let used = step.action.names_used();
                    if names.is_empty() || names.iter().any(|name| used.contains(name)) {
                        break;
                    }
                }
                None
            }
            _ => None,
        }
    }

    /// The last step `both` can do something with, and what that gives, if no step since then
    /// uses `points` or `names`.
    fn last_step_on<T>(
        &self,
        model: &BlockMeshModel,
        points: &BTreeSet<VertexId>,
        names: &[StepName],
        both: impl Fn(&StepAction) -> Option<T>,
    ) -> Option<(usize, T)> {
        for (index, step) in self.steps.iter().enumerate().rev() {
            if step.can_go_on()
                && let Some(both) = both(&step.action)
            {
                return Some((index, both));
            }
            let has_name = |name: &StepName| {
                step.action.names_used().contains(name) || step.action.names_made().contains(name)
            };
            let is_free_of_them = !names.iter().any(has_name)
                && step.new_points().all(|id| !points.contains(&id))
                && (step.made.removed.values().flatten()).all(|id| !points.contains(id))
                && step.action.uses().iter().all(|part| {
                    let own = self.points_by_now(model, *part);
                    !own.is_empty() && own.iter().all(|id| !points.contains(id))
                });
            if !is_free_of_them {
                return None;
            }
        }
        None
    }

    /// The points `part` runs through in `model`, or ran through when a step took it away;
    /// none if that is not known.
    fn points_by_now(&self, model: &BlockMeshModel, part: Part) -> Vec<VertexId> {
        let points = points_of_part(model, part);
        if !points.is_empty() {
            return points;
        }
        (self.steps.iter())
            .find_map(|step| step.made.removed.get(&part).cloned())
            .unwrap_or_default()
    }

    /// For each step, where the parts it was given came from: the steps that made them, or
    /// that moved them last; nothing for a step that was given none.
    pub fn origins(&self) -> Vec<BTreeSet<Origin>> {
        let makers = self.makers();
        // The points of what the steps made, to see which moves it went through.
        let mut points: BTreeMap<Part, &[VertexId]> = BTreeMap::new();
        for step in self.steps.iter() {
            let made = &step.made;
            points.extend(
                made.lines
                    .iter()
                    .map(|(key, id)| (Part::Line(*id), &key[..])),
            );
            points.extend(
                made.faces
                    .iter()
                    .map(|(key, id)| (Part::Face(*id), &key[..])),
            );
            points.extend(
                made.blocks
                    .iter()
                    .map(|(key, id)| (Part::Block(*id), &key[..])),
            );
        }
        let points_of = |part: Part| -> Vec<VertexId> {
            match (part, points.get(&part)) {
                (Part::Point(id), _) => vec![id],
                (_, Some(points)) => points.to_vec(),
                (part, None) => {
                    (self.base.as_ref()).map_or_else(Vec::new, |base| points_of_part(base, part))
                }
            }
        };
        let mut last_moved: BTreeMap<VertexId, usize> = BTreeMap::new();
        let mut last_replaced: BTreeMap<Part, usize> = BTreeMap::new();
        let mut last_named: BTreeMap<StepName, usize> = BTreeMap::new();
        let mut found: Vec<BTreeSet<Origin>> = Vec::with_capacity(self.steps.len());
        for (index, step) in self.steps.iter().enumerate() {
            let mut uses = step.action.uses();
            if uses.is_empty() {
                // A split is given nothing: it builds on what it cuts.
                uses.extend(step.made.removed.keys());
            }
            let mut origins = Self::origins_of(&makers, &uses);
            let mut movers = BTreeSet::new();
            for part in &uses {
                let maker = makers.get(part);
                movers.extend(
                    (points_of(*part).iter())
                        .filter_map(|id| last_moved.get(id))
                        .filter(|mover| maker.is_none_or(|maker| mover > &maker)),
                );
                movers.extend(last_replaced.get(part));
            }
            for name in step.action.names_used() {
                movers.extend(last_named.get(&name));
                if matches!(step.action, StepAction::Transform(_)) {
                    last_named.insert(name, index);
                }
            }
            let patches = step.made.patches.iter().cloned().map(StepName::Patch);
            last_named.extend(
                (step.action.names_made().into_iter().chain(patches)).map(|name| (name, index)),
            );
            if !movers.is_empty() {
                origins.extend(movers.iter().map(|mover| Origin::Step(*mover)));
                leave_out_ancestors(&mut origins, &movers, &found);
            }
            last_replaced.extend(step.made.pieces.keys().map(|part| (*part, index)));
            if let StepAction::Adjust(adjustment) = &step.action {
                // What comes next on the same edge or block builds on it.
                last_replaced.extend(adjustment.elements().into_iter().map(|part| (part, index)));
            }
            if step.action.moves_points() {
                let mut moved = step.action.targets();
                if moved.is_empty() {
                    moved = step.action.parts();
                }
                if moved.is_empty() {
                    moved = step.action.uses();
                }
                for part in moved {
                    last_moved.extend(points_of(part).into_iter().map(|id| (id, index)));
                }
            }
            found.push(origins);
        }
        found
    }

    /// The steps before step `index` that took away `parts`, if any did.
    pub fn removers(&self, index: usize, parts: &[Part]) -> Vec<usize> {
        (self.steps[..index].iter().enumerate())
            .filter(|(_, step)| {
                parts
                    .iter()
                    .any(|part| step.made.removed.contains_key(part))
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Where `parts` came from.
    pub fn origins_of_parts(&self, parts: &[Part]) -> BTreeSet<Origin> {
        Self::origins_of(&self.makers(), parts)
    }

    fn origins_of(makers: &BTreeMap<Part, usize>, parts: &[Part]) -> BTreeSet<Origin> {
        parts
            .iter()
            .map(|part| {
                makers
                    .get(part)
                    .map_or(Origin::OpenedFile, |i| Origin::Step(*i))
            })
            .collect()
    }
}

/// Takes out of `origins` what the `movers` among them build on themselves, `found` being the
/// origins of the steps so far: a line leads to the last step of a chain only.
fn leave_out_ancestors(
    origins: &mut BTreeSet<Origin>,
    movers: &BTreeSet<usize>,
    found: &[BTreeSet<Origin>],
) {
    let Some(first) = origins.first().copied().filter(|_| origins.len() > 1) else {
        return;
    };
    let mut seen: BTreeSet<Origin> = BTreeSet::new();
    let mut open: Vec<usize> = movers.iter().copied().collect();
    while let Some(index) = open.pop() {
        for origin in found[index].iter().filter(|origin| **origin >= first) {
            if seen.insert(*origin)
                && let Origin::Step(index) = origin
            {
                open.push(*index);
            }
        }
    }
    origins.retain(|origin| !seen.contains(origin));
}
