//! How the steps follow a file that was changed outside the program.

use super::{Curve, Written, expressions, is_same, loops_and_sides, mapped, match_points};
use crate::editing::patches::PatchTarget;
use crate::editing::step_adjustments::{Adjustment, CellSettings, curve};
use crate::editing::step_marks::{Mark, StepName};
use crate::editing::steps::{
    Placed, Step, StepAction, StepCells, StepCorner, StepOutcome, StepTree, StepValue,
    direction_along,
};
use crate::editing::variables::cell_links;
use crate::project::step_comments::marks;
use crate::project::step_comments::relations;
use crate::selection::element_key;
use mesh_model::{
    BlockId, BlockMeshModel, FaceId, ModelCommand, NonConformalSetup, Settings, VertexId,
};
use std::collections::{BTreeMap, BTreeSet};
use text_src::{Message, ReportId, report};

/// The steps that give `model`, its points being those of `file` by `points`, the cells,
/// gradings, edge shapes and what is marked and related in `file` where they differ.
pub(super) fn set_in_file(
    model: &BlockMeshModel,
    file: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
    tolerance: f64,
    has_loose: bool,
) -> Vec<StepAction> {
    let own: BTreeMap<VertexId, VertexId> =
        points.iter().map(|(id, other)| (*other, *id)).collect();
    let mut set = Vec::new();
    for (id, line) in file.iter_lines() {
        let (Some(a), Some(b)) = (own.get(&line.start), own.get(&line.end)) else {
            continue;
        };
        let standing = (model.find_line_between(*a, *b)).and_then(|id| model.line(id));
        let ends = |model: &BlockMeshModel, line: &mesh_model::Line| {
            let at = |id: VertexId| model.vertex(id).map(|v| v.world_position);
            Some((at(line.start)?, at(line.end)?))
        };
        let (Some(standing), Some((start, end))) = (standing, ends(file, line)) else {
            continue;
        };
        let Some((own_start, own_end)) = ends(model, standing) else {
            continue;
        };
        let in_file = Curve::of(start, end, &line.shape, false);
        let in_model = Curve::of(own_start, own_end, &standing.shape, standing.start != *a);
        if !in_file.is_close_to(&in_model, tolerance) && file.line(id).is_some() {
            set.extend(curve(model, *a, *b, &line.shape));
        }
    }
    for (id, block) in file.iter_blocks() {
        let corners: Option<Vec<VertexId>> = (block.vertices.iter())
            .map(|v| own.get(v).copied())
            .collect();
        let Some(own_id) = corners.and_then(|corners| model.find_block_by_corners(&corners)) else {
            continue;
        };
        let Some(standing) = model.block(own_id) else {
            continue;
        };
        let (links, own_links) = (cell_links(file, id), cell_links(model, own_id));
        let entries = block.grading.edge_entries();
        let own_entries = standing.grading.edge_entries();
        let settings = CellSettings {
            counts: std::array::from_fn(|d| {
                let is_same = block.cells[d] == standing.cells[d] && links[d] == own_links[d];
                (!is_same).then(|| StepValue {
                    value: f64::from(block.cells[d]),
                    expression: links[d].clone(),
                })
            }),
            gradings: Default::default(),
            edges: (entries.into_iter().zip(own_entries).enumerate())
                .filter(|(_, (entry, own))| !entry.is_close_to(own))
                .map(|(edge, (entry, _))| (edge, entry))
                .collect(),
        };
        if !settings.is_empty() {
            let block = own_id;
            set.push(Adjustment::Cells { block, settings });
        }
    }
    (set.into_iter())
        .map(|adjustment| StepAction::Adjust(Box::new(adjustment)))
        .chain(marks_in_file(model, file, points))
        .chain(marks::couples_in_file(model, file, tolerance))
        .chain(relations::differences(
            model, file, points, tolerance, has_loose,
        ))
        .collect()
}

/// The steps that give `model`, its points being those of `file` by `points`, the patches and
/// regions of `file` where they differ.
pub(super) fn marks_in_file(
    model: &BlockMeshModel,
    file: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
) -> Vec<StepAction> {
    let own: BTreeMap<VertexId, VertexId> =
        points.iter().map(|(id, other)| (*other, *id)).collect();
    let mut marks = Vec::new();
    let mut in_patches: BTreeSet<FaceId> = BTreeSet::new();
    for patch in file.iter_patches() {
        let faces: BTreeSet<FaceId> = (patch.faces.iter())
            .filter_map(|id| {
                let corners = &file.face(*id)?.vertices;
                let corners: Option<Vec<VertexId>> =
                    corners.iter().map(|v| own.get(v).copied()).collect();
                model.find_face_by_loop(&corners?)
            })
            .collect();
        in_patches.extend(&faces);
        let (name, patch_type) = (patch.name.clone(), patch.patch_type.clone());
        let groups = patch.groups.clone();
        let Some(standing) = model.patch(&name) else {
            marks.push(Mark::Faces {
                faces: faces.into_iter().collect(),
                to: Some(PatchTarget::New {
                    name,
                    patch_type,
                    groups,
                }),
            });
            continue;
        };
        let new: Vec<FaceId> = (faces.into_iter())
            .filter(|id| !standing.faces.contains(id))
            .collect();
        let is_edited = (&standing.patch_type, &standing.groups) != (&patch_type, &groups);
        if !new.is_empty() {
            marks.push(Mark::Faces {
                faces: new,
                to: Some(PatchTarget::Existing(name.clone())),
            });
        }
        if is_edited {
            marks.push(Mark::EditPatch {
                patch: Some(name.clone()),
                name,
                patch_type,
                groups,
                couples_partner: false,
            });
        }
    }
    let is_kept = |name: &str| file.patch(name).is_some();
    // A face of no block is in no patch of a file, which says nothing about it.
    let (block_loops, _) = loops_and_sides(model);
    let is_of_block = |id: &FaceId| {
        (model.face(*id)).is_some_and(|f| block_loops.contains(&element_key(&f.vertices)))
    };
    let freed: Vec<FaceId> = (model.iter_patches().filter(|patch| is_kept(&patch.name)))
        .flat_map(|patch| patch.faces.iter().copied())
        .filter(|id| !in_patches.contains(id) && is_of_block(id))
        .collect();
    if !freed.is_empty() {
        marks.push(Mark::Faces {
            faces: freed,
            to: None,
        });
    }
    let gone = model.iter_patches().filter(|patch| !is_kept(&patch.name));
    marks.extend(gone.map(|patch| Mark::DeletePatch(patch.name.clone())));
    if let Some(default) = &file.settings().default_patch
        && model.settings().default_patch.as_ref() != Some(default)
    {
        marks.push(Mark::EditPatch {
            patch: None,
            name: default.name.clone(),
            patch_type: default.patch_type.clone(),
            groups: Vec::new(),
            couples_partner: false,
        });
    }
    let mut regions: BTreeMap<Option<String>, Vec<BlockId>> = BTreeMap::new();
    for (_, block) in file.iter_blocks() {
        let corners: Option<Vec<VertexId>> = (block.vertices.iter())
            .map(|v| own.get(v).copied())
            .collect();
        let id = corners.and_then(|corners| model.find_block_by_corners(&corners));
        if let Some(id) = id.filter(|id| model.block(*id).is_some_and(|b| b.zone != block.zone)) {
            regions.entry(block.zone.clone()).or_default().push(id);
        }
    }
    marks.extend(
        regions
            .into_iter()
            .map(|(region, blocks)| Mark::Region { blocks, region }),
    );
    (marks.into_iter())
        .map(|mark| StepAction::Mark(Box::new(mark)))
        .collect()
}

/// True if what `step` made is not in `model` any more: a later step deleted it.
pub(super) fn is_deleted(step: &Step, model: &BlockMeshModel) -> bool {
    let made = &step.made;
    match &step.action {
        StepAction::Vertex { corner } => model.vertex(corner.point).is_none(),
        StepAction::Edge { .. } => made.lines.values().all(|id| model.line(*id).is_none()),
        StepAction::Face { .. } => made.faces.values().all(|id| model.face(*id).is_none()),
        StepAction::Block { .. } => made.blocks.values().all(|id| model.block(*id).is_none()),
        _ => false,
    }
}

/// Makes the steps of `tree` (carried out) follow `file`, which was changed outside the
/// program: the tree, its model and what changed. `None` if they cannot.
pub(super) fn follow(
    tree: &StepTree,
    file: &BlockMeshModel,
    written: &Written,
    tolerance: f64,
) -> Option<(StepTree, BlockMeshModel, Message<ReportId>)> {
    let own_variables = tree.base()?.settings().variables.clone();
    let mut ids = written.ids.clone();
    ids.reserve_ids_of(file);
    let mut follower = Follower {
        tree: tree.with_base(base_following(tree, file)?),
        model: BlockMeshModel::new(),
        points: BTreeMap::new(),
        ids,
        file,
        written,
        tolerance,
    };
    let n_gone = follower.switch_off_what_is_gone();
    let mut has_new_values = follower.tree.base()?.settings().variables != own_variables;
    has_new_values |= follower.take_over_cells()?;
    let moved = follower.moved_points()?;
    let n_moved = moved.len();
    let (new, points) = follower.steps_for_the_new()?;
    let n_new = new.len();
    let mut steps = Vec::new();
    if !moved.is_empty() {
        steps.push(StepAction::Outside { points: moved });
    }
    steps.extend(new);
    let mut tree = follower.tree;
    if !steps.is_empty() {
        let base = tree.base()?.clone();
        tree = tree.with_new(&base, steps.into_iter().map(Step::new).collect());
    }
    let (mut tree, mut model) = tree.redone(&follower.ids);
    // Cells, gradings and shapes that differ still: steps that set them.
    let set = set_in_file(&model, file, &points, tolerance, written.has_loose);
    if !set.is_empty() {
        has_new_values = true;
        let base = tree.base()?.clone();
        (tree, model) = tree
            .with_new(&base, set.into_iter().map(Step::new).collect())
            .redone(&model);
    }
    // The patches of new steps come after the others.
    if !is_same(&model, file, &points, tolerance, written.has_loose, false) {
        return None;
    }
    let count = |id: ReportId, n: usize| (n > 0).then(|| Message::new(id).with("n", n));
    let mut changes: Vec<Message<ReportId>> = [
        count(report::steps::CHANGED_MOVED, n_moved),
        count(report::steps::CHANGED_GONE, n_gone),
        count(report::steps::CHANGED_NEW, n_new),
    ]
    .into_iter()
    .flatten()
    .collect();
    if has_new_values || changes.is_empty() {
        changes.push(Message::new(report::steps::CHANGED_VALUES));
    }
    let changes = text_src::joined(changes, report::common::LIST_AND)?;
    Some((tree, model, changes))
}

/// The model the steps of `tree` start from, with what holds for the whole file as `file`
/// says it: units, names, geometry, variables and the types of the patches.
pub(super) fn base_following(tree: &StepTree, file: &BlockMeshModel) -> Option<BlockMeshModel> {
    let mut base = tree.base()?.clone();
    let own = base.settings().clone();
    let of_steps: BTreeSet<StepName> = (tree.steps().iter())
        .flat_map(|step| step.action.names_made())
        .collect();
    let in_file = file.settings();
    let settings = Settings {
        // What the steps make is not there before them.
        references: (in_file.references.iter())
            .filter(|own| !of_steps.contains(&StepName::Reference(own.name.clone())))
            .cloned()
            .collect(),
        geometry: (in_file.geometry.iter())
            .filter(|own| !of_steps.contains(&StepName::Geometry(own.name.clone())))
            .cloned()
            .collect(),
        patch_order: own.patch_order,
        relations: own.relations,
        locks: own.locks,
        point_expressions: own.point_expressions,
        cell_expressions: own.cell_expressions,
        patch_degenerate_faces: own.patch_degenerate_faces,
        non_conformal: NonConformalSetup {
            couples: own.non_conformal.couples,
            ..in_file.non_conformal.clone()
        },
        ..in_file.clone()
    };
    ModelCommand::set_settings(settings).apply(&mut base).ok()?;
    for patch in file.iter_patches() {
        if let Some(own) = base.patch(&patch.name) {
            let changed = mesh_model::Patch {
                faces: own.faces.clone(),
                ..patch.clone()
            };
            ModelCommand::set_patch(changed).apply(&mut base).ok()?;
        }
    }
    Some(base)
}

/// The keys of the lines, faces and blocks of a file.
pub(super) struct FileKeys {
    pub(super) lines: BTreeSet<Vec<VertexId>>,
    pub(super) faces: BTreeSet<Vec<VertexId>>,
    pub(super) blocks: BTreeSet<Vec<VertexId>>,
}

impl FileKeys {
    /// Those of `model`.
    fn of(model: &BlockMeshModel) -> Self {
        Self {
            lines: (model.iter_lines())
                .map(|(_, l)| element_key(&[l.start, l.end]))
                .collect(),
            faces: (model.iter_faces())
                .map(|(_, f)| element_key(&f.vertices))
                .collect(),
            blocks: (model.iter_blocks())
                .map(|(_, b)| element_key(&b.vertices))
                .collect(),
        }
    }
}

/// Steps on their way to follow a changed file.
pub(super) struct Follower<'a> {
    pub(super) tree: StepTree,
    /// What the steps make now.
    pub(super) model: BlockMeshModel,
    /// Each point the steps make and the file has: its id here and there.
    pub(super) points: BTreeMap<VertexId, VertexId>,
    /// The model whose ids new elements must not take.
    pub(super) ids: BlockMeshModel,
    pub(super) file: &'a BlockMeshModel,
    pub(super) written: &'a Written,
    pub(super) tolerance: f64,
}

impl Follower<'_> {
    /// Switches off every step whose elements the file does not have, until nothing the steps
    /// make is left over; how many.
    fn switch_off_what_is_gone(&mut self) -> usize {
        let in_file = FileKeys::of(self.file);
        let mut n_gone = 0;
        loop {
            (self.tree, self.model) = self.tree.redone(&self.ids);
            self.points =
                match_points(&self.model, self.file, &self.written.labels, self.tolerance);
            let gone: Vec<usize> = (self.tree.steps().iter().enumerate())
                .filter(|(_, step)| step.outcome == StepOutcome::Active)
                .filter(|(_, step)| !is_deleted(step, &self.model) && self.is_gone(step, &in_file))
                .map(|(index, _)| index)
                .collect();
            if gone.is_empty() {
                return n_gone;
            }
            n_gone += gone.len();
            for index in gone {
                self.tree = self.tree.with_suppressed(index, true);
            }
        }
    }

    /// True if what `step` makes is not `in_file`. Edges and faces of their own can only be
    /// told from their corners if the file has no loose ones.
    fn is_gone(&self, step: &Step, in_file: &FileKeys) -> bool {
        let corners: Vec<VertexId> = step.action.corners().iter().map(|c| c.point).collect();
        let key = mapped(&corners, &self.points);
        let is_there = |elements: &BTreeSet<Vec<VertexId>>| {
            key.as_ref().is_some_and(|key| elements.contains(key))
        };
        match &step.action {
            StepAction::Outside { .. }
            | StepAction::Transform(_)
            | StepAction::Adjust(_)
            | StepAction::Mark(_)
            | StepAction::Relate(_)
            | StepAction::Delete { .. } => false,
            StepAction::Vertex { .. } => key.is_none(),
            StepAction::Edge { .. } if self.written.has_loose => !is_there(&in_file.lines),
            StepAction::Face { .. } if self.written.has_loose => !is_there(&in_file.faces),
            StepAction::Edge { .. } | StepAction::Face { .. } => key.is_none(),
            StepAction::Block { .. } => !is_there(&in_file.blocks),
            StepAction::Extrude { .. } | StepAction::Build(_) => (step.made.blocks.iter())
                .filter(|(_, id)| self.model.block(**id).is_some())
                .any(|(key, _)| {
                    !mapped(key, &self.points).is_some_and(|key| in_file.blocks.contains(&key))
                }),
        }
    }

    /// Gives the steps that make a block the cells the file has for it; true if some differed.
    fn take_over_cells(&mut self) -> Option<bool> {
        let mut has_changed = false;
        for (index, step) in self.tree.clone().steps().iter().enumerate() {
            if step.outcome != StepOutcome::Active {
                continue;
            }
            for (own_key, own_id) in &step.made.blocks {
                let Some(standing) = self.model.block(*own_id) else {
                    continue;
                };
                let key = mapped(own_key, &self.points)?;
                let (id, block) =
                    (self.file.iter_blocks()).find(|(_, b)| element_key(&b.vertices) == key)?;
                let links = cell_links(self.file, id);
                if block.cells == standing.cells && links == cell_links(&self.model, *own_id) {
                    continue;
                }
                has_changed = true;
                let along_direction = direction_along(&standing.vertices, &step.made.copies);
                self.tree = self
                    .tree
                    .with_changed(index, |step| match &mut step.action {
                        StepAction::Block { cells, .. } => {
                            cells.typed = Some(block.cells);
                            cells.links = links;
                        }
                        StepAction::Extrude { along, .. } => {
                            if let Some(d) = along_direction {
                                along.typed = Some(block.cells[d]);
                                along.link.clone_from(&links[d]);
                            }
                        }
                        _ => {}
                    });
            }
        }
        Some(has_changed)
    }

    /// Where the file has point `id` of it, and by which expressions.
    fn placed_in_file(&self, id: VertexId) -> Option<Placed> {
        let bounds = self.file.settings().point_expressions.get(&id);
        Some(Placed {
            position: self.file.vertex(id)?.world_position,
            expressions: std::array::from_fn(|axis| {
                Some(bounds?[axis].as_ref()?.expression.clone())
            }),
            is_anchored: false,
        })
    }

    /// The points that the file has elsewhere, or gives by other expressions.
    fn moved_points(&self) -> Option<Vec<StepCorner>> {
        let mut moved = Vec::new();
        for (id, other) in &self.points {
            let own_position = self.model.vertex(*id)?.world_position;
            let position = self.file.vertex(*other)?.world_position;
            let bounds = |model: &BlockMeshModel, id: &VertexId| {
                expressions(model.settings().point_expressions.get(id))
            };
            if own_position.distance(position) > self.tolerance
                || bounds(&self.model, id) != bounds(self.file, other)
            {
                moved.push(StepCorner {
                    point: *id,
                    placed: Some(self.placed_in_file(*other)?),
                });
            }
        }
        Some(moved)
    }

    /// Steps that create what the file has and the steps do not make, and the points as they
    /// match with these steps: the id here and in the file.
    fn steps_for_the_new(&mut self) -> Option<(Vec<StepAction>, BTreeMap<VertexId, VertexId>)> {
        let file = self.file;
        let own = FileKeys::of(&self.model);
        let made = |keys: &BTreeSet<Vec<VertexId>>| -> BTreeSet<Vec<VertexId>> {
            (keys.iter())
                .filter_map(|key| mapped(key, &self.points))
                .collect()
        };
        let (made_lines, made_faces, made_blocks) =
            (made(&own.lines), made(&own.faces), made(&own.blocks));
        let mut to_made: BTreeMap<VertexId, VertexId> = (self.points.iter())
            .map(|(id, other)| (*other, *id))
            .collect();
        let mut new = Vec::new();
        let new_blocks: Vec<(BlockId, &mesh_model::Block)> = (file.iter_blocks())
            .filter(|(_, b)| !made_blocks.contains(&element_key(&b.vertices)))
            .collect();
        let in_new_blocks: BTreeSet<VertexId> =
            new_blocks.iter().flat_map(|(_, b)| b.vertices).collect();
        for (id, _) in file.iter_vertices() {
            if !to_made.contains_key(&id) && !in_new_blocks.contains(&id) {
                let point = self.ids.allocate_vertex_id();
                to_made.insert(id, point);
                let placed = self.placed_in_file(id);
                let corner = StepCorner { point, placed };
                new.push(StepAction::Vertex { corner });
            }
        }
        for (id, block) in new_blocks {
            let corners = block.vertices.map(|v| match to_made.get(&v) {
                Some(point) => StepCorner::picked(*point),
                None => {
                    let point = self.ids.allocate_vertex_id();
                    to_made.insert(v, point);
                    let placed = self.placed_in_file(v);
                    StepCorner { point, placed }
                }
            });
            new.push(StepAction::Block {
                corners: Box::new(corners),
                faces: Vec::new(),
                cells: StepCells {
                    fallback: crate::editing::blocks::NEW_BLOCK_CELLS,
                    typed: Some(block.cells),
                    links: cell_links(file, id),
                },
            });
        }
        let pick = |points: &[VertexId]| -> Option<Vec<StepCorner>> {
            (points.iter())
                .map(|v| Some(StepCorner::picked(*to_made.get(v)?)))
                .collect()
        };
        let (block_loops, mut sides) = loops_and_sides(file);
        for (_, face) in file.iter_faces() {
            let key = element_key(&face.vertices);
            let next = face.vertices.iter().cycle().skip(1);
            sides.extend((face.vertices.iter().zip(next)).map(|(a, b)| element_key(&[*a, *b])));
            if !block_loops.contains(&key) && !made_faces.contains(&key) {
                new.push(StepAction::Face {
                    corners: pick(&face.vertices)?,
                    edges: Vec::new(),
                });
            }
        }
        for key in &FileKeys::of(file).lines {
            if !sides.contains(key) && !made_lines.contains(key) {
                new.push(StepAction::Edge {
                    corners: pick(key)?.try_into().ok()?,
                });
            }
        }
        let points = (to_made.into_iter())
            .map(|(other, id)| (id, other))
            .collect();
        Some((new, points))
    }
}
