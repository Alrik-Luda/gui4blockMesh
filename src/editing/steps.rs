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

mod action;
mod carry_out;
mod plan;
mod tree;

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::DVec3;
use mesh_model::{Block, BlockId, BlockMeshModel, FaceId, LineId, ModelCommand, VertexId};
use text_src::{Message, ReportId};

pub(super) use self::action::count_by;
pub use self::action::{
    Placed, StepAction, StepCells, StepCorner, StepCount, StepValue, elements_text, picks_text,
};
pub(super) use self::carry_out::Run;
use self::carry_out::changes_along;
pub use self::carry_out::direction_along;
pub use self::plan::{NewSteps, plan_steps};
pub use self::tree::{Origin, StepTree};
use super::NewPoint;
use super::step_adjustments::Adjustment;
use super::step_marks::Mark;
use super::step_opened::FromFile;
use crate::selection::{ElementKind, element_key};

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

/// Other ids for blocks, edges and faces, by those they have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OtherIds {
    /// For blocks.
    pub blocks: BTreeMap<BlockId, BlockId>,
    /// For edges.
    pub lines: BTreeMap<LineId, LineId>,
    /// For faces.
    pub faces: BTreeMap<FaceId, FaceId>,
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

    /// Takes over the counts of `block` where the step types its own, each with the expression
    /// `link` gives for its direction.
    fn take_counts(&mut self, block: &Block, link: &dyn Fn(usize) -> Option<String>) {
        match &mut self.action {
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
                if let Some(d) = direction_along(&block.vertices, &self.made.copies) {
                    along.typed = Some(block.cells[d]);
                    along.link = link(d);
                }
            }
            _ => {}
        }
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
