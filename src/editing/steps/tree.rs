//! The steps in order: changing, suppressing and carrying out all of them again.

use super::{OtherIds, Part, Step, changes_along, points_of_part};
use crate::editing::blocks::block_changes;
use crate::editing::step_adjustments::{Adjustment, cell_count};
use crate::editing::step_changes::{Change, StepPivot, Transform};
use crate::editing::step_marks::StepName;
use crate::editing::step_pieces::Replaced;
use crate::editing::steps::action::StepAction;
use crate::editing::variables::cell_links;
use mesh_model::{Block, BlockId, BlockMeshModel, ModelCommand, VertexId};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use text_src::{Message, ReportId};

/// The steps and the model they start from. Cheap to clone, so every undo step keeps the
/// tree from before and after it.
#[derive(Clone, Debug, Default)]
pub struct StepTree {
    /// The model before the first step; `None` while there is no step.
    pub(in crate::editing) base: Option<Arc<BlockMeshModel>>,
    pub(in crate::editing) steps: Arc<Vec<Arc<Step>>>,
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
    pub(in crate::editing) fn with_steps(&self, steps: Vec<Arc<Step>>) -> Self {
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

    /// The tree with other ids for what its steps made; to be carried out again.
    pub fn with_ids(&self, ids: &OtherIds) -> Self {
        let OtherIds {
            blocks,
            lines,
            faces,
        } = ids;
        let rename = |part: Part| match part {
            Part::Block(id) => Part::Block(blocks.get(&id).copied().unwrap_or(id)),
            Part::Line(id) => Part::Line(lines.get(&id).copied().unwrap_or(id)),
            Part::Face(id) => Part::Face(faces.get(&id).copied().unwrap_or(id)),
            Part::Point(_) => part,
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
            for id in step.made.faces.values_mut() {
                *id = faces.get(id).copied().unwrap_or(*id);
            }
            let is_opened = step.from_file.is_some();
            let all = |parts: &[Part]| {
                let mut renamed: Vec<Part> = parts.iter().copied().map(rename).collect();
                // What a file lists stays in its order.
                if renamed != parts && !is_opened {
                    renamed.sort();
                }
                renamed
            };
            step.action = step.action.with_stand_ins(&rename, &all);
            let has_sides = !(lines.is_empty() && faces.is_empty());
            if let Some(from_file) = step.from_file.as_mut().filter(|_| has_sides) {
                Arc::make_mut(from_file).rename_sides(lines, faces);
            }
        }
        tree
    }

    /// The tree with what its steps picked in the order of the ids, as picking gives it.
    pub fn with_sorted_picks(&self) -> Self {
        let mut tree = self.clone();
        for step in Arc::make_mut(&mut tree.steps) {
            let step = Arc::make_mut(step);
            step.action = step.action.with_stand_ins(&|part| part, &|parts| {
                let mut sorted = parts.to_vec();
                sorted.sort();
                sorted
            });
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
    pub(in crate::editing) fn with_each_changed(&self, mut change: impl FnMut(&mut Step)) -> Self {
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
            let others = (Arc::make_mut(&mut self.steps).iter_mut().enumerate())
                .filter(|(i, step)| *i != index && step.sets_cells_of(*id));
            for (_, step) in others {
                Arc::make_mut(step).take_counts(block, &link);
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
        for slot in Arc::make_mut(&mut tree.steps) {
            let mut step = slot.as_ref().clone();
            step.carry_out(&mut model, &mut replaced);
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

/// Which row of the tree something came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    /// It was in the file that was opened.
    OpenedFile,
    /// This step made it, by its place in [`StepTree::steps`].
    Step(usize),
}

/// Takes out of `origins` what the `movers` among them build on themselves, `found` being the
/// origins of the steps so far: a line leads to the last step of a chain only.
pub(super) fn leave_out_ancestors(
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
