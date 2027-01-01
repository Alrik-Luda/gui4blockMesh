//! What a file held when it was opened, as steps of the step tree: a step for every vertex and
//! block, for every curved edge, patch, relation and couple.
//!
//! These steps come first and are marked with what the file says beyond their action
//! ([`FromFile`]): names, projections, gradings, regions. They keep the ids the elements have,
//! so an opened file and the steps made on it look the same to every later step. What holds for
//! the whole file (units, variables, geometry, references, the default patch) stays in the
//! model before the first step.
//!
//! A file whose elements do not come out of such steps just as they were read keeps them in
//! the model before the first step ([`file_as_steps`]).
//!
//! In a dictionary they are not written one by one: it has the opened elements as a dictionary
//! of its own, and reading makes the same steps of it again ([`StepTree::as_written`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mesh_model::relations::measure::is_met;
use mesh_model::{
    Block, BlockMeshModel, Face, FaceId, HEX_EDGE_CORNERS, Line, LineId, LineShape, LockAxes,
    ModelCommand, NonConformalSetup, Settings, Vertex, VertexId, hex_face_loops, model_scale,
};

use super::patches::PatchTarget;
use super::relations::command_to_change_relations;
use super::step_adjustments::{Adjustment, curve};
use super::step_marks::Mark;
use super::step_pieces::Replaced;
use super::step_relations::{Relate, part_of};
use super::steps::{
    Part, Placed, Run, Step, StepAction, StepCells, StepCorner, StepOutcome, StepTree, count_by,
};
use super::variables::{cell_links, command_to_link_cells};
use crate::selection::element_key;

/// What a step of an opened file brings beyond its action, as it was read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FromFile {
    /// The point, for its name, projection and anchor.
    vertex: Option<Vertex>,
    /// The edges, straight; those another step brought already are left out.
    lines: Vec<(LineId, Line)>,
    /// The faces, likewise.
    faces: Vec<(FaceId, Face)>,
    /// The block, for its grading, region and name.
    block: Option<Block>,
    /// True for a relation that did not hold: it is taken over without being solved.
    is_unmet: bool,
}

/// The kinds of steps an opened file has, in the order they come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OpenedKind {
    /// Its vertices.
    Vertices,
    /// Its blocks.
    Blocks,
    /// Edges and faces no block has.
    Loose,
    /// Its curved edges.
    Shapes,
    /// Its patches.
    Patches,
    /// Its relations and locks.
    Relations,
    /// Its non-conformal couples.
    Couples,
}

impl FromFile {
    /// Gives the edges and faces the ids `lines` and `faces` have for them.
    pub(super) fn rename_sides(
        &mut self,
        lines: &BTreeMap<LineId, LineId>,
        faces: &BTreeMap<FaceId, FaceId>,
    ) {
        for (id, _) in &mut self.lines {
            *id = lines.get(id).copied().unwrap_or(*id);
        }
        for (id, _) in &mut self.faces {
            *id = faces.get(id).copied().unwrap_or(*id);
        }
    }

    /// The edges between `pairs` and the faces with the corners `loops`, as `file` has them.
    fn sides(
        file: &BlockMeshModel,
        pairs: impl IntoIterator<Item = [VertexId; 2]>,
        loops: impl IntoIterator<Item = Vec<VertexId>>,
    ) -> Option<Self> {
        let mut lines: BTreeMap<LineId, Line> = BTreeMap::new();
        for [a, b] in pairs.into_iter().filter(|[a, b]| a != b) {
            let id = file.find_line_between(a, b)?;
            let straight = Line {
                shape: LineShape::Straight,
                ..file.line(id)?.clone()
            };
            lines.insert(id, straight);
        }
        let mut faces: BTreeMap<FaceId, Face> = BTreeMap::new();
        for corners in loops.into_iter().filter(|corners| corners.len() >= 3) {
            let id = file.find_face_by_loop(&corners)?;
            faces.insert(id, file.face(id)?.clone());
        }
        Some(Self {
            lines: lines.into_iter().collect(),
            faces: faces.into_iter().collect(),
            ..Self::default()
        })
    }
}

/// The corners after each other, the last one with the first.
fn sides_of(corners: &[VertexId]) -> impl Iterator<Item = [VertexId; 2]> + '_ {
    (0..corners.len()).map(|i| [corners[i], corners[(i + 1) % corners.len()]])
}

impl Step {
    /// A step of an opened file; it knows the ids of what it brings.
    fn opened(action: StepAction, from_file: FromFile) -> Self {
        let mut step = Self::new(action);
        for (id, line) in &from_file.lines {
            let key = element_key(&[line.start, line.end]);
            step.made.lines.insert(key, *id);
        }
        for (id, face) in &from_file.faces {
            step.made.faces.insert(element_key(&face.vertices), *id);
        }
        step.from_file = Some(Arc::new(from_file));
        step
    }

    /// The kind of an opened file's step; `None` for a step of the user.
    pub fn opened_kind(&self) -> Option<OpenedKind> {
        self.from_file.as_ref()?;
        Some(match &self.action {
            StepAction::Vertex { .. } => OpenedKind::Vertices,
            StepAction::Block { .. } => OpenedKind::Blocks,
            StepAction::Adjust(_) => OpenedKind::Shapes,
            StepAction::Relate(_) => OpenedKind::Relations,
            StepAction::Mark(mark) if matches!(**mark, Mark::Couple { .. }) => OpenedKind::Couples,
            StepAction::Mark(_) => OpenedKind::Patches,
            _ => OpenedKind::Loose,
        })
    }

    /// The point at `placed`, otherwise as the file has it.
    pub(super) fn vertex_of_file(&self, placed: &Placed) -> Vertex {
        let own = (self.from_file.as_ref()).and_then(|from_file| from_file.vertex.clone());
        Vertex {
            world_position: placed.position,
            is_anchored: placed.is_anchored,
            ..own.unwrap_or_else(|| Vertex::at(placed.position))
        }
    }

    /// Brings the edges, the faces and the block of the file; false if the step has none, so
    /// that its action has to do it.
    pub(super) fn bring(&mut self, run: &mut Run) -> Result<bool, StepOutcome> {
        let Some(from_file) = self.from_file.clone() else {
            return Ok(false);
        };
        if let StepAction::Relate(relate) = &self.action {
            let (Relate::Add(relations), true) = (&**relate, from_file.is_unmet) else {
                return Ok(false);
            };
            let new = relations.clone();
            let add = command_to_change_relations(run.model, |all, _| all.extend(new));
            run.run(vec![add])?;
            return Ok(true);
        }
        if !matches!(
            self.action,
            StepAction::Edge { .. } | StepAction::Face { .. } | StepAction::Block { .. }
        ) {
            return Ok(false);
        }
        let model = &*run.model;
        let mut commands: Vec<ModelCommand> = (from_file.lines.iter())
            .filter(|(_, line)| model.find_line_between(line.start, line.end).is_none())
            .map(|(id, line)| ModelCommand::add_line(*id, line.clone()))
            .collect();
        commands.extend(
            (from_file.faces.iter())
                .filter(|(_, face)| model.find_face_by_loop(&face.vertices).is_none())
                .map(|(id, face)| ModelCommand::add_face(*id, face.clone())),
        );
        run.run(commands)?;
        if let (Some(block), StepAction::Block { cells, .. }) = (&from_file.block, &mut self.action)
        {
            let typed = cells.typed.get_or_insert(block.cells);
            for (count, link) in typed.iter_mut().zip(&cells.links) {
                *count = count_by(run.model.settings(), *count, link.as_deref())?;
            }
            let id = self.made.blocks[&element_key(&block.vertices)];
            let block = Block {
                cells: *typed,
                ..block.clone()
            };
            run.run(vec![ModelCommand::add_block(id, block)])?;
            let link = command_to_link_cells(run.model, id, &cells.links, *typed);
            run.run(link.into_iter().collect())?;
        }
        Ok(true)
    }
}

/// `file` without its elements and what names them by their ids: what holds for all of it.
fn without_elements(file: &BlockMeshModel) -> Option<BlockMeshModel> {
    let own = file.settings();
    let settings = Settings {
        patch_order: Vec::new(),
        relations: Vec::new(),
        locks: BTreeMap::new(),
        point_expressions: BTreeMap::new(),
        cell_expressions: BTreeMap::new(),
        non_conformal: NonConformalSetup {
            couples: Vec::new(),
            ..own.non_conformal.clone()
        },
        ..own.clone()
    };
    let mut base = BlockMeshModel::new();
    base.reserve_ids_of(file);
    ModelCommand::set_settings(settings).apply(&mut base).ok()?;
    Some(base)
}

/// The point `id` of the file where the file has it.
fn corner_of_file(settings: &Settings, id: VertexId, vertex: &Vertex) -> StepCorner {
    let bounds = settings.point_expressions.get(&id);
    StepCorner {
        point: id,
        placed: Some(Placed {
            position: vertex.world_position,
            expressions: std::array::from_fn(|axis| {
                Some(bounds?[axis].as_ref()?.expression.clone())
            }),
            is_anchored: vertex.is_anchored,
        }),
    }
}

/// The steps that make the elements of `file`, not carried out.
fn steps_of(file: &BlockMeshModel) -> Option<Vec<Step>> {
    let settings = file.settings();
    let mut steps = Vec::new();
    for (id, vertex) in file.iter_vertices() {
        let corner = corner_of_file(settings, id, vertex);
        let from_file = FromFile {
            vertex: Some(vertex.clone()),
            ..FromFile::default()
        };
        steps.push(Step::opened(StepAction::Vertex { corner }, from_file));
    }
    let mut in_blocks: BTreeSet<LineId> = BTreeSet::new();
    let mut faces_of_blocks: BTreeSet<FaceId> = BTreeSet::new();
    for (id, block) in file.iter_blocks() {
        let pairs = HEX_EDGE_CORNERS.map(|[i, j]| [block.vertices[i], block.vertices[j]]);
        let mut from_file = FromFile::sides(file, pairs, hex_face_loops(&block.vertices))?;
        in_blocks.extend(from_file.lines.iter().map(|(id, _)| *id));
        faces_of_blocks.extend(from_file.faces.iter().map(|(id, _)| *id));
        from_file.block = Some(block.clone());
        let action = StepAction::Block {
            corners: Box::new(block.vertices.map(StepCorner::picked)),
            faces: Vec::new(),
            cells: StepCells {
                fallback: super::blocks::NEW_BLOCK_CELLS,
                typed: Some(block.cells),
                links: cell_links(file, id),
            },
        };
        let mut step = Step::opened(action, from_file);
        step.made.blocks.insert(element_key(&block.vertices), id);
        steps.push(step);
    }
    for (id, face) in file.iter_faces() {
        if faces_of_blocks.contains(&id) {
            continue;
        }
        let loops = [face.vertices.clone()];
        let from_file = FromFile::sides(file, sides_of(&face.vertices), loops)?;
        in_blocks.extend(from_file.lines.iter().map(|(id, _)| *id));
        let corners = face.vertices.iter().copied().map(StepCorner::picked);
        let action = StepAction::Face {
            corners: corners.collect(),
            edges: Vec::new(),
        };
        steps.push(Step::opened(action, from_file));
    }
    for (id, line) in file.iter_lines() {
        if !in_blocks.contains(&id) {
            let ends = [line.start, line.end];
            let from_file = FromFile::sides(file, [ends], [])?;
            let corners = ends.map(StepCorner::picked);
            steps.push(Step::opened(StepAction::Edge { corners }, from_file));
        }
    }
    let plain = |action| Step::opened(action, FromFile::default());
    for (_, line) in file.iter_lines() {
        if line.shape != LineShape::Straight {
            let shape: Adjustment = curve(file, line.start, line.end, &line.shape)?;
            steps.push(plain(StepAction::Adjust(Box::new(shape))));
        }
    }
    let mark = |mark| plain(StepAction::Mark(Box::new(mark)));
    let mut patches: Vec<_> = file.iter_patches().collect();
    patches.sort_by_key(|patch| {
        let place = (settings.patch_order.iter()).position(|name| *name == patch.name);
        (place.unwrap_or(usize::MAX), patch.name.clone())
    });
    for patch in patches {
        steps.push(mark(Mark::Faces {
            faces: patch.faces.clone(),
            to: Some(PatchTarget::New {
                name: patch.name.clone(),
                patch_type: patch.patch_type.clone(),
                groups: patch.groups.clone(),
            }),
        }));
    }
    let relate = |relate| StepAction::Relate(Box::new(relate));
    let scale = model_scale(file);
    for relation in &settings.relations {
        let from_file = FromFile {
            is_unmet: !is_met(relation, file, scale),
            ..FromFile::default()
        };
        let action = relate(Relate::Add(vec![relation.clone()]));
        steps.push(Step::opened(action, from_file));
    }
    let mut locks: Vec<(LockAxes, Vec<Part>)> = Vec::new();
    for (element, axes) in &settings.locks {
        match locks.iter_mut().find(|(own, _)| own == axes) {
            Some((_, elements)) => elements.push(part_of(*element)),
            None => locks.push((*axes, vec![part_of(*element)])),
        }
    }
    for (axes, elements) in locks {
        steps.push(plain(relate(Relate::Lock { elements, axes })));
    }
    for couple in &settings.non_conformal.couples {
        steps.push(mark(Mark::Couple {
            couple: None,
            to: couple.clone(),
        }));
    }
    Some(steps)
}

/// True if both hold the same elements with the same ids, and the same settings; the order of
/// the patches may be written out in one and not in the other.
fn is_same(a: &BlockMeshModel, b: &BlockMeshModel) -> bool {
    let plain = |settings: &Settings| Settings {
        patch_order: Vec::new(),
        ..settings.clone()
    };
    a.iter_vertices().eq(b.iter_vertices())
        && a.iter_lines().eq(b.iter_lines())
        && a.iter_faces().eq(b.iter_faces())
        && a.iter_blocks().eq(b.iter_blocks())
        && a.iter_patches().eq(b.iter_patches())
        && plain(a.settings()) == plain(b.settings())
}

/// The tree of the steps that make the elements of `file`, carried out: they give `file` just
/// as it is. `None` if it has no elements, or if they do not.
pub fn file_as_steps(file: &BlockMeshModel) -> Option<StepTree> {
    let steps = steps_of(file).filter(|steps| !steps.is_empty())?;
    let (tree, made) = StepTree::from_parts(without_elements(file)?, steps).redone(file);
    let is_done = tree
        .steps()
        .iter()
        .all(|step| step.outcome == StepOutcome::Active);
    (is_done && is_same(&made, file)).then_some(tree)
}

impl StepTree {
    /// The tree, or, if it has nothing yet, that of the elements of `model`, a file just opened.
    pub fn or_file_as_steps(self, model: &BlockMeshModel) -> Self {
        match self.base() {
            Some(_) => self,
            None => file_as_steps(model).unwrap_or_default(),
        }
    }

    /// How many of its steps are those of the opened file; they come first.
    pub fn n_opened(&self) -> usize {
        (self.steps().iter())
            .take_while(|step| step.from_file.is_some())
            .count()
    }

    /// The tree with the elements of the model before its first step as steps too, those at
    /// `suppressed` switched off; to be carried out again. The tree as it is if that cannot be.
    pub fn with_file_as_steps(&self, suppressed: &[usize]) -> Self {
        let opened = self.base().and_then(file_as_steps);
        let (Some(opened), 0) = (opened, self.n_opened()) else {
            return self.clone();
        };
        let mut steps: Vec<Arc<Step>> = opened.steps().to_vec();
        for index in suppressed {
            if let Some(step) = steps.get_mut(*index) {
                Arc::make_mut(step).is_suppressed = true;
            }
        }
        steps.extend(self.steps().iter().cloned());
        opened.with_steps(steps)
    }

    /// The tree as a dictionary holds it: the elements of the opened file, with the values
    /// their steps have by now, in the model before the first step of the user; and which of
    /// the opened steps are switched off.
    pub fn as_written(&self) -> (Self, Vec<usize>) {
        let n = self.n_opened();
        let (Some(base), true) = (self.base(), n > 0) else {
            return (self.clone(), Vec::new());
        };
        let mut model = base.clone();
        let mut replaced = Replaced::default();
        let mut suppressed = Vec::new();
        for (index, step) in self.steps()[..n].iter().enumerate() {
            let mut step = step.as_ref().clone();
            if step.is_suppressed {
                suppressed.push(index);
                step.is_suppressed = false;
            }
            step.carry_out(&mut model, &mut replaced);
        }
        let tree = self.with_base(model).with_steps(self.steps()[n..].to_vec());
        (tree, suppressed)
    }
}
