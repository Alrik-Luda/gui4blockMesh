//! What a step does, and what it was given.

use super::{Part, StepOutcome};
use crate::editing::step_adjustments::{Adjustment, cell_count};
use crate::editing::step_builds::{Build, StepAxis};
use crate::editing::step_changes::{Change, StepPivot, Transform};
use crate::editing::step_marks::{Mark, StepName};
use crate::editing::step_relations::Relate;
use crate::editing::variables::variable_values;
use glam::DVec3;
use mesh_model::{FaceId, LineId, LineShape, Settings, VertexId};
use text_src::{Message, ReportId, StatusId, report, status};

/// Where a step puts a new point.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// The position in metres; an axis with an expression takes what that gives instead.
    pub position: DVec3,
    /// The expression of variables giving the coordinate on each axis (dictionary units).
    pub expressions: [Option<String>; 3],
    /// True if a coordinate was typed, so that relations leave the point where it is.
    pub is_anchored: bool,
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
                is_anchored: false,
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
    pub(in crate::editing) fn follow(
        &mut self,
        settings: &Settings,
        unit: f64,
    ) -> Result<f64, StepOutcome> {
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
    pub(in crate::editing) fn plus(&self, next: &Self, unit: f64) -> Self {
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
    pub(in crate::editing) fn times(&self, next: &Self) -> Self {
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
    pub(in crate::editing) fn negated(&self) -> Self {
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
    pub(super) fn with_stand_ins(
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
    pub(in crate::editing) fn values_mut(&mut self) -> Vec<&mut StepValue> {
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
    pub(super) fn moves_points(&self) -> bool {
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
                .filter(|_| *pair == crate::editing::patches::PairKind::NonConformal)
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
    pub(super) fn rename(&mut self, old: &StepName, new: &StepName) -> bool {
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

/// The count `link` gives by the variables of `settings`, or `count` without one.
pub(in crate::editing) fn count_by(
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
