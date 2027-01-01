//! Keeping relations and locks through every edit.
//!
//! Every change to the model passes [`settle`] on its way to the history, whichever tool made
//! it: a drag, a dialog, a menu, the Merge window. `settle` looks at what the edit did and
//! answers with the commands that should really happen:
//!
//! 1. Locked coordinates the edit moved go back, and the curves at those points follow them
//!    back as they followed them away.
//! 2. Relations and locks whose elements are gone, or that no longer fit (an arc of "equal
//!    radius" made straight), are removed and named in a note.
//!    A tangent loses its footing when one of its edges falls back to straight (its last
//!    spline point deleted, or its type set to straight): it is removed and said so, never
//!    swapped for something that looks similar.
//! 3. The relations touched by the edit are solved, followers only (below).
//! 4. If the followers cannot meet them, the edit is refused ([`Refusal`]), or, when the
//!    user asked for it ([`ConflictPolicy::Break`]), the relations in the way are broken one
//!    at a time, worst first, until it fits. Locks never break; they are undone by
//!    unlocking.
//!
//! The answer is one list of commands, so the edit with everything it set off is one undo
//! step. Nothing here touches the GUI; the app turns notes into notices.
//!
//! # Who moves
//!
//! Every relation has a reference, which stays, and followers, which move
//! ([`Relation::references`], [`Relation::followers`]); the world, locks and anchored
//! points are the ground.
//! What the edit moved is *driven*: it stays where the user put it. A solve then runs in
//! stages, downstream: first the relations whose followers nothing else depends on being
//! still, then the relations that take those followers as their reference, and so on
//! (relations that hold each other in a ring share a stage). Nothing a stage has settled,
//! and nothing upstream of it, moves again.
//!
//! Inside a stage the smallest part gives way first, and a bigger part only when the
//! smaller ones cannot do it:
//!
//! 1. the handles of the follower edges the relation reads: arc points, a tangent spline's
//!    pin;
//! 2. and the loose follower points (points no block uses);
//! 3. and one end of each follower edge, the *swinging* end: not the end it shares with
//!    the reference, not a driven, locked or projected one, and of two free ends the one
//!    with the higher number (the lower one is the hinge); and the follower points of
//!    their own (a midpoint's point);
//! 4. and every follower point;
//! 5. and, as the last resort, the reference's points that are not anchored, locked,
//!    driven or projected, and that no relation outside the stage and no lock names
//!    (a reference stays put only when it is anchored, so dragging a
//!    follower can still turn an unanchored reference).
//!
//! Points outside the stage's set do not move at all, and the solver gives back the points
//! inside it bit for bit where it did not need them ([`mesh_model::relations::solve`]: no
//! drift). A block corner that does move is reported with how far ([`SettledEdit::moved_corners`]).
//!
//! A tangent spline's pin: a spline, poly-line or B-spline leaves its end towards its nearest
//! interior point, so that point alone decides the way it leaves, and a tangent whose
//! follower is the spline moves it onto the line through the shared end along the partner,
//! how far along being its own business. The pin is found afresh at every edit
//! ([`mesh_model::end_handle`]): insert a point before it and the new one is the pin; delete it and its
//! neighbour is, both put on the line in the same step. A dragged pin of a follower slides
//! along its line instead of leaving it (handles are always the first to give way, from
//! where the edit put them).

mod keepers;
mod making;
mod solving;

use std::collections::BTreeSet;

use diagnostics::Severity;
use glam::DVec3;

use mesh_model::relations::locked_coordinates;
use mesh_model::relations::measure::fit_problem;
use mesh_model::{
    Axis, BlockMeshModel, LineId, LineShape, LockedElement, ModelCommand, Relation, RelationKind,
    Settings, VertexId,
};

pub use self::keepers::locked_element_text;
pub use self::making::{
    applicable_face_kinds, applicable_kinds, command_to_change_relations, commands_to_flip,
    commands_to_set_anchored, mark_anchored, oriented_for_adding, relation_for,
};
use self::solving::solve_within_limits;
use super::apply_to_scratch;
use super::transform::commands_to_move;
use text_src::{Message, ReportId, report};

/// What to do with an edit the relations do not allow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConflictPolicy {
    /// Refuse it (the default).
    #[default]
    Refuse,
    /// Break the relations in the way: remove them, and say which.
    Break,
}

/// An edit after the relations and locks had their say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettledEdit {
    /// The edit's own commands, then whatever keeps the relations: locked coordinates put
    /// back, the solved points and arcs, and the relations and locks that went.
    pub commands: Vec<ModelCommand>,
    /// What the user should be told, and how loudly: points that kept their place (a
    /// note), relations removed or broken (warnings: something is gone).
    pub notes: Vec<(Severity, Message<ReportId>)>,
    /// The block corners the relations moved (not the ones the edit moved itself), with
    /// how far in metres, for the notice: a corner moves only when it follows and nothing
    /// smaller could give way.
    pub moved_corners: Vec<(VertexId, f64)>,
}

/// Why an edit was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The relations and locks in the way, in words.
    pub in_the_way: Vec<String>,
    /// True if breaking relations could let the edit through (false when a lock against
    /// turning is in the way, or a relation being added contradicts the others).
    pub can_break: bool,
    /// Why, when the relations could hold but only by reshaping a face past the
    /// [`AreaLimits`](mesh_model::relations::AreaLimits) (empty otherwise).
    pub reasons: Vec<Message<ReportId>>,
}

impl Refusal {
    /// The refusal as one sentence: "Along X (v0 v1) stops this edit.", with the reasons
    /// and where to change the limits when a face would be reshaped too far.
    pub fn text(&self) -> Message<ReportId> {
        if !self.reasons.is_empty() {
            return Message::new(report::relations::STOPS_EDIT_BECAUSE)
                .with("n", self.in_the_way.len())
                .with_text(
                    "names",
                    text_src::joined_names(&self.in_the_way, report::common::LIST_AND)
                        .expect("not empty"),
                )
                .with_text(
                    "reasons",
                    text_src::joined(self.reasons.clone(), report::common::LIST_SEMICOLON)
                        .expect("not empty"),
                );
        }
        Message::new(report::relations::STOPS_EDIT)
            .with("n", self.in_the_way.len())
            .with_text(
                "names",
                text_src::joined_names(&self.in_the_way, report::common::LIST_AND)
                    .expect("not empty"),
            )
    }
}

/// A relation in words: its kind and elements with their roles, such as
/// `Parallel (v0 v1) -> (v3 v2)` (the reference stays, the arrow points at who follows).
pub fn describe(relation: &Relation, model: &BlockMeshModel) -> String {
    format!("{} {}", relation.kind.label(), relation.roles_text(model))
}

/// Settles `commands` against the relations and locks of `model` (see the module
/// documentation): the commands to run instead, with notes, or why not.
///
/// # Errors
/// A [`Refusal`] when the relations or locks do not allow the edit and `policy` does not
/// break them (or they cannot be broken).
pub fn settle(
    model: &BlockMeshModel,
    commands: Vec<ModelCommand>,
    policy: ConflictPolicy,
) -> Result<SettledEdit, Refusal> {
    settle_with(model, commands, policy, &[])
}

/// The commands that make the relations at `indices` hold again (Relations window >
/// Solve): what [`settle`] does after an edit, with those relations taking part whether
/// or not anything near them moved.
///
/// # Errors
/// A [`Refusal`] when they cannot hold as things are.
pub fn commands_to_solve(
    model: &BlockMeshModel,
    indices: &[usize],
) -> Result<SettledEdit, Refusal> {
    settle_with(model, Vec::new(), ConflictPolicy::Refuse, indices)
}

/// [`settle`], with the relations at `forced` (indices into the settings after the edit)
/// solved even if the edit did not touch them; then the bindings to variables the edit
/// broke end ([`command_to_drop_broken_bindings`]).
fn settle_with(
    model: &BlockMeshModel,
    commands: Vec<ModelCommand>,
    policy: ConflictPolicy,
    forced: &[usize],
) -> Result<SettledEdit, Refusal> {
    let mut settled = settle_relations(model, commands, policy, forced)?;
    let settings = model.settings();
    let sets_values = |command: &ModelCommand| !matches!(command, ModelCommand::SetLine { .. });
    if settings.point_expressions.is_empty() && settings.cell_expressions.is_empty()
        || !settled.commands.iter().any(sets_values)
    {
        return Ok(settled);
    }
    let mut after = model.clone();
    if apply_to_scratch(&mut after, &settled.commands).is_ok()
        && let Some(drop) = crate::editing::variables::command_to_drop_broken_bindings(&after)
    {
        settled.commands.push(drop);
    }
    Ok(settled)
}

/// The relations' part of [`settle_with`].
fn settle_relations(
    model: &BlockMeshModel,
    commands: Vec<ModelCommand>,
    policy: ConflictPolicy,
    forced: &[usize],
) -> Result<SettledEdit, Refusal> {
    let has_relations =
        |settings: &Settings| !settings.relations.is_empty() || !settings.locks.is_empty();
    let sets_settings =
        |command: &ModelCommand| matches!(command, ModelCommand::SetSettings { .. });
    let is_free = !has_relations(model.settings()) && !commands.iter().any(sets_settings);
    let mut settled = SettledEdit {
        commands,
        ..SettledEdit::default()
    };
    if is_free {
        return Ok(settled);
    }
    let mut after = model.clone();
    if apply_to_scratch(&mut after, &settled.commands).is_err() {
        // The history runs them again and says what failed; nothing to keep here.
        return Ok(settled);
    }
    if !has_relations(model.settings()) && !has_relations(after.settings()) {
        return Ok(settled);
    }
    put_locked_coordinates_back(model, &mut after, &mut settled);
    let mut relations = after.settings().relations.clone();
    let mut locks = after.settings().locks.clone();
    settled
        .notes
        .extend(remove_unfit(&mut relations, model, &after));
    locks.retain(|element, _| element.exists(&after));
    let forced = with_moved_planes(forced, &relations, model, &after);
    let broken = solve_within_limits(
        model,
        &mut after,
        &mut relations,
        policy,
        &forced,
        &mut settled,
    )?;
    if let Some(names) = text_src::joined_names(&broken, report::common::LIST_SEMICOLON) {
        let count = Message::new(report::count::RELATIONS).with("n", broken.len());
        let note = Message::new(report::relations::BROKE_TO_EDIT)
            .with_text("relations", count)
            .with_text("names", names);
        settled.notes.push((Severity::Warning, note));
    }
    if relations != after.settings().relations || locks != after.settings().locks {
        let mut settings = after.settings().clone();
        settings.relations = relations;
        settings.locks = locks;
        settled.commands.push(ModelCommand::set_settings(settings));
    }
    Ok(settled)
}

/// Takes out the relations that no longer fit the model `after` the edit; the note says which
/// and why.
fn remove_unfit(
    relations: &mut Vec<Relation>,
    before: &BlockMeshModel,
    after: &BlockMeshModel,
) -> Option<(Severity, Message<ReportId>)> {
    let mut removed: Vec<Message<ReportId>> = Vec::new();
    relations.retain(|relation| {
        let problem =
            straightened(relation, before, after).or_else(|| fit_problem(relation, after));
        let Some(reason) = problem else {
            return true;
        };
        let was_fit = fit_problem(relation, before).is_none();
        let seen_in = if was_fit { before } else { after };
        removed.push(
            Message::new(report::relations::REMOVED_ITEM)
                .with("relation", describe(relation, seen_in))
                .with_text("reason", reason),
        );
        false
    });
    let n = removed.len();
    let names = text_src::joined(removed, report::common::LIST_SEMICOLON)?;
    let note = Message::new(report::relations::REMOVED_NO_LONGER_FIT)
        .with("n", n)
        .with_text("relations", names);
    Some((Severity::Warning, note))
}

/// The relations at `forced`, and those that keep points on a reference plane the edit moved,
/// turned or made: it takes them along. By value, since breaking one shifts the indices.
fn with_moved_planes(
    forced: &[usize],
    relations: &[Relation],
    before: &BlockMeshModel,
    after: &BlockMeshModel,
) -> Vec<Relation> {
    let old = &before.settings().references;
    let moved: Vec<&String> = (after.settings().references.iter())
        .filter(|plane| plane.is_plane() && !old.contains(plane))
        .map(|plane| &plane.name)
        .collect();
    let is_moved = |relation: &Relation| {
        relation.kind == RelationKind::OnPlane
            && (relation.plane.as_ref()).is_some_and(|plane| moved.contains(&plane))
    };
    let also = (relations.iter().enumerate())
        .filter(|(i, relation)| is_moved(relation) && !forced.contains(i))
        .map(|(i, _)| i);
    (forced.iter().copied().chain(also))
        .filter_map(|i| relations.get(i).cloned())
        .collect()
}

/// Why a tangent lost its footing: "edge (v0 v1) is straight now" if one of its edges was
/// curved before the edit and is straight after it. `None` for anything else.
fn straightened(
    relation: &Relation,
    before: &BlockMeshModel,
    after: &BlockMeshModel,
) -> Option<Message<ReportId>> {
    if relation.kind != RelationKind::Tangent {
        return None;
    }
    let is_straight = |model: &BlockMeshModel, id: &LineId| {
        model
            .line(*id)
            .map(|line| line.shape == LineShape::Straight)
    };
    relation
        .edges
        .iter()
        .find(|id| is_straight(before, id) == Some(false) && is_straight(after, id) == Some(true))
        .map(|id| {
            Message::new(report::relations::NOW_STRAIGHT)
                .with("edge", locked_element_text(LockedElement::Edge(*id), after))
        })
}

/// Puts back every locked coordinate the edit moved (curves at the point follow it back),
/// with a note.
fn put_locked_coordinates_back(
    before: &BlockMeshModel,
    after: &mut BlockMeshModel,
    settled: &mut SettledEdit,
) {
    let locked = locked_coordinates(after, &after.settings().locks);
    let mut n_kept = 0;
    for (id, flags) in locked {
        let (Some(old), Some(now)) = (before.vertex(id), after.vertex(id)) else {
            continue;
        };
        let mut back = now.world_position;
        for axis in Axis::ALL {
            if flags[axis.index()] {
                back[axis.index()] = old.world_position[axis.index()];
            }
        }
        let delta = back - now.world_position;
        if delta == DVec3::ZERO {
            continue;
        }
        let commands = commands_to_move(after, &BTreeSet::from([id]), delta);
        let _ = apply_to_scratch(after, &commands);
        settled.commands.extend(commands);
        n_kept += 1;
    }
    if n_kept > 0 {
        settled.notes.push((
            Severity::Note,
            Message::new(report::relations::POINTS_KEPT_PLACE).with("n", n_kept),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;
    use mesh_model::end_handle;
    use mesh_model::relations::LockAxes;
    use mesh_model::{arc_geometry, model_scale, with_handle_moved};

    /// A 2 × 1 × 1 box, points 0 to 7 as in the blockMesh hex.
    fn box_model() -> BlockMeshModel {
        dialects::openfoam14::OpenFoam14
            .read(
                "vertices ((0 0 0) (2 0 0) (2 1 0) (0 1 0) (0 0 1) (2 0 1) (2 1 1) (0 1 1)); \
                 blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));",
                &foam_dict::NoIncludes,
            )
            .unwrap()
            .model
    }

    fn point(model: &BlockMeshModel, index: usize) -> VertexId {
        model.iter_vertices().nth(index).unwrap().0
    }

    fn line(model: &BlockMeshModel, a: usize, b: usize) -> LineId {
        model
            .find_line_between(point(model, a), point(model, b))
            .unwrap()
    }

    fn position(model: &BlockMeshModel, index: usize) -> DVec3 {
        model.vertex(point(model, index)).unwrap().world_position
    }

    /// Runs `commands` as one step.
    fn run(model: &mut BlockMeshModel, commands: Vec<ModelCommand>) {
        mesh_model::History::new()
            .execute(model, "test", commands)
            .unwrap();
    }

    /// The box with `relation` added (and settled).
    fn with_relation(mut model: BlockMeshModel, relation: Relation) -> BlockMeshModel {
        let add = command_to_change_relations(&model, |relations, _| relations.push(relation));
        let settled = settle(&model, vec![add], ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        model
    }

    /// The commands that move point `index` by `delta`.
    fn move_point(model: &BlockMeshModel, index: usize, delta: DVec3) -> Vec<ModelCommand> {
        commands_to_move(model, &BTreeSet::from([point(model, index)]), delta)
    }

    /// Interior points listed from point `from`'s end of `id`, as the line stores them.
    fn spline_from(model: &BlockMeshModel, id: LineId, from: usize, points: &[DVec3]) -> LineShape {
        let mut points = points.to_vec();
        if model.line(id).unwrap().start != point(model, from) {
            points.reverse();
        }
        LineShape::Spline(points)
    }

    /// The commands that give `id` the shape `shape`.
    fn reshape(model: &BlockMeshModel, id: LineId, shape: LineShape) -> Vec<ModelCommand> {
        let line = model.line(id).unwrap().clone();
        vec![ModelCommand::set_line(
            id,
            mesh_model::Line { shape, ..line },
        )]
    }

    /// The box with edge (1 2) a spline bulging out past x = 2, tangent at point 1 to the
    /// bottom edge (0 1), which runs along X: the spline's pin must come down to y = 0.
    fn tangent_box() -> (BlockMeshModel, LineId) {
        let mut model = box_model();
        let side = line(&model, 1, 2);
        let shape = spline_from(
            &model,
            side,
            1,
            &[DVec3::new(2.4, 0.3, 0.0), DVec3::new(2.4, 0.7, 0.0)],
        );
        let commands = reshape(&model, side, shape);
        run(&mut model, commands);
        let tangent = Relation::new(
            RelationKind::Tangent,
            vec![line(&model, 0, 1), side],
            vec![],
        );
        (with_relation(model, tangent), side)
    }

    /// The pin of `side` (the spline point next to point 1) and how many points it has.
    fn pin_of(model: &BlockMeshModel, side: LineId) -> (DVec3, usize) {
        let line = model.line(side).unwrap();
        let is_start = line.start == point(model, 1);
        let points = mesh_model::interior_points(&line.shape).unwrap();
        (
            points[end_handle(&line.shape, is_start).unwrap()],
            points.len(),
        )
    }

    /// The box's corners that are not where `box_model` has them, bit for bit (not "close").
    fn moved_corners(model: &BlockMeshModel) -> Vec<usize> {
        let fresh = box_model();
        (0..8)
            .filter(|i| position(model, *i) != position(&fresh, *i))
            .collect()
    }

    /// True if every relation of `model` holds.
    fn all_met(model: &BlockMeshModel) -> bool {
        let scale = model_scale(model);
        model
            .settings()
            .relations
            .iter()
            .all(|r| mesh_model::relations::measure::is_met(r, model, scale))
    }

    #[test]
    fn a_tangent_brings_the_spline_pin_onto_the_line() {
        let (model, side) = tangent_box();
        assert_eq!(model.settings().relations.len(), 1);
        assert!(all_met(&model));
        let (pin, _) = pin_of(&model, side);
        assert!(pin.y.abs() < 1e-12 && pin.z == 0.0, "on the X line: {pin}");
        assert_eq!(pin.x, 2.4, "straight down, not along: {pin}");
        assert!(
            moved_corners(&model).is_empty(),
            "the spline follows, the corners stay: {:?}",
            moved_corners(&model)
        );
    }

    #[test]
    fn the_pin_moves_with_inserted_and_deleted_points() {
        let (mut model, side) = tangent_box();
        let (old_pin, n) = pin_of(&model, side);
        // A point inserted between point 1 and the pin becomes the pin, and comes down.
        let line = model.line(side).unwrap().clone();
        let is_start = line.start == point(&model, 1);
        let at = if is_start { 0 } else { n };
        let (start, end) = (
            model.vertex(line.start).unwrap().world_position,
            model.vertex(line.end).unwrap().world_position,
        );
        let inserted =
            crate::editing::edge_shapes::with_point_inserted(start, end, &line.shape, at);
        let settled = settle(
            &model,
            reshape(&model, side, inserted),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut model, settled.commands);
        let (pin, n_now) = pin_of(&model, side);
        assert_eq!(n_now, n + 1);
        assert!(pin.distance(old_pin) > 0.1, "a new pin: {pin}");
        assert!(pin.y.abs() < 1e-12 && pin.z == 0.0, "on the line: {pin}");
        assert!(moved_corners(&model).is_empty());
        assert!(all_met(&model));
        // Deleting the pin hands the pin to its neighbour, put on the line in the same step.
        let line = model.line(side).unwrap().clone();
        let index = end_handle(&line.shape, line.start == point(&model, 1)).unwrap();
        let (before, _) = pin_of(&model, side);
        let fewer = crate::editing::edge_shapes::with_point_removed(&line.shape, index);
        let settled = settle(&model, reshape(&model, side, fewer), ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        let (pin, n_now) = pin_of(&model, side);
        assert_eq!(n_now, n);
        assert!(pin.distance(before) > 0.1, "the neighbour took over: {pin}");
        assert!(pin.y.abs() < 1e-12 && pin.z == 0.0, "on the line: {pin}");
        assert!(moved_corners(&model).is_empty());
        assert!(all_met(&model));
    }

    #[test]
    fn a_dragged_pin_slides_along_its_line() {
        let (mut model, side) = tangent_box();
        let line = model.line(side).unwrap().clone();
        let index = end_handle(&line.shape, line.start == point(&model, 1)).unwrap();
        let dragged = with_handle_moved(&line.shape, index, DVec3::new(2.7, 0.2, 0.0));
        let settled = settle(
            &model,
            reshape(&model, side, dragged),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut model, settled.commands);
        let (pin, _) = pin_of(&model, side);
        assert!(pin.y.abs() < 1e-12, "kept on the line: {pin}");
        assert_eq!(pin.x, 2.7, "and exactly as far along as dragged: {pin}");
        assert!(moved_corners(&model).is_empty());
        assert!(all_met(&model));
    }

    #[test]
    fn curved_kinds_keep_a_tangent_and_straight_ends_it() {
        use crate::editing::edge_shapes::{Conversion, ShapeKind, converted};
        let (mut model, side) = tangent_box();
        let line = model.line(side).unwrap().clone();
        let (start, end) = (
            model.vertex(line.start).unwrap().world_position,
            model.vertex(line.end).unwrap().world_position,
        );
        let arc = converted(
            start,
            end,
            &line.shape,
            DVec3::X,
            Conversion {
                kind: ShapeKind::Arc,
                n_points: 1,
                geometry: &[],
            },
        );
        let settled = settle(&model, reshape(&model, side, arc), ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert_eq!(model.settings().relations.len(), 1, "kept on the arc");
        assert!(all_met(&model), "and solved again: the arc bent to fit");
        let settled = settle(
            &model,
            reshape(&model, side, LineShape::Straight),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        assert!(
            settled
                .notes
                .iter()
                .any(|(severity, n)| *severity == Severity::Warning
                    && n.to_string().contains("is straight now")),
            "{:?}",
            settled.notes
        );
        run(&mut model, settled.commands);
        assert!(
            model.settings().relations.is_empty(),
            "removed, not replaced"
        );
    }

    /// The box with point 3 lifted by 0.2 (edge (3 2) no longer along X) and `relation`
    /// added between the edges `edges` (by their ends, reference first).
    fn skewed_box_with(
        kind: RelationKind,
        edges: &[(usize, usize)],
    ) -> (BlockMeshModel, SettledEdit) {
        let mut model = box_model();
        let lift = move_point(&model, 3, DVec3::Y * 0.2);
        run(&mut model, lift);
        let ids: Vec<LineId> = edges.iter().map(|(a, b)| line(&model, *a, *b)).collect();
        let relation = Relation::new(kind, ids, Vec::new());
        let add = command_to_change_relations(&model, |relations, _| relations.push(relation));
        let settled = settle(&model, vec![add], ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands.clone());
        (model, settled)
    }

    #[test]
    fn the_follower_moves_its_swinging_end_and_nothing_else() {
        let (model, settled) = skewed_box_with(RelationKind::Parallel, &[(0, 1), (3, 2)]);
        assert!(all_met(&model));
        assert_eq!(
            moved_corners(&model),
            vec![3],
            "v3 only; v2, the hinge, stays"
        );
        let back = position(&model, 3);
        assert!((back.y - 1.0).abs() < 1e-12, "straight back down: {back}");
        assert_eq!((back.x, back.z), (0.0, 0.0), "not a hair sideways: {back}");
        assert_eq!(settled.moved_corners.len(), 1, "and it is told");
        assert!((settled.moved_corners[0].1 - 0.2).abs() < 1e-12);
    }

    #[test]
    fn the_hinge_is_the_lower_numbered_free_end() {
        // Turned round: (3 2) is the reference now, so (0 1) follows, and of its two free
        // ends v1 swings about v0.
        let (model, _) = skewed_box_with(RelationKind::Parallel, &[(3, 2), (0, 1)]);
        assert!(all_met(&model));
        assert_eq!(
            moved_corners(&model),
            vec![1, 3],
            "3 was lifted by hand, 1 swung"
        );
        assert_eq!(
            position(&model, 0),
            DVec3::ZERO,
            "the hinge stays, bit for bit"
        );
    }

    #[test]
    fn dragging_a_reference_moves_followers_and_dragging_a_follower_never_moves_the_reference() {
        let model = box_model();
        let relation = Relation::new(
            RelationKind::Parallel,
            vec![line(&model, 0, 1), line(&model, 3, 2)],
            vec![],
        );
        let model = with_relation(model, relation);
        // Drag the follower's v3 up: its other end v2 comes along, the reference stays.
        let mut dragged = model.clone();
        let settled = settle(
            &model,
            move_point(&model, 3, DVec3::Y * 0.5),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut dragged, settled.commands);
        assert_eq!(moved_corners(&dragged), vec![2, 3]);
        assert!(all_met(&dragged));
        // Drag the reference's v0 up: the follower swings v3 about v2.
        let mut dragged = model.clone();
        let settled = settle(
            &model,
            move_point(&model, 0, DVec3::Y * 0.5),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut dragged, settled.commands);
        assert_eq!(moved_corners(&dragged), vec![0, 3]);
        assert!(all_met(&dragged));
    }

    #[test]
    fn a_chain_settles_downstream_one_stage_after_another() {
        let model = box_model();
        let first = Relation::new(
            RelationKind::Parallel,
            vec![line(&model, 0, 1), line(&model, 3, 2)],
            vec![],
        );
        let model = with_relation(model, first);
        let second = Relation::new(
            RelationKind::Parallel,
            vec![line(&model, 3, 2), line(&model, 7, 6)],
            vec![],
        );
        let model = with_relation(model, second);
        let mut dragged = model.clone();
        let settled = settle(
            &model,
            move_point(&model, 0, DVec3::Y * 0.3),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut dragged, settled.commands);
        assert!(all_met(&dragged));
        assert_eq!(
            moved_corners(&dragged),
            vec![0, 3, 7],
            "v0 by hand, v3 for the first, v7 for the second; every hinge stays"
        );
    }

    #[test]
    fn a_held_follower_swaps_the_roles_once_with_a_note() {
        let mut model = box_model();
        let lift = move_point(&model, 3, DVec3::Y * 0.2);
        run(&mut model, lift);
        let lock = command_to_change_relations(&model, |_, locks| {
            for i in [2, 3] {
                let element = LockedElement::Point(point(&model, i));
                locks.insert(element, LockAxes::IN_PLACE.fitted_to(element));
            }
        });
        run(&mut model, vec![lock]);
        let relation = Relation::new(
            RelationKind::Parallel,
            vec![line(&model, 0, 1), line(&model, 3, 2)],
            vec![],
        );
        let (oriented, note) = oriented_for_adding(&model, relation.clone());
        assert_eq!(Some(oriented.clone()), relation.swapped());
        assert!(note.unwrap().to_string().contains("cannot move"));
        let model = with_relation(model, oriented);
        assert!(all_met(&model));
        assert_eq!(position(&model, 0), DVec3::ZERO, "v0 is the hinge");
    }

    #[test]
    fn without_relations_an_edit_passes_untouched() {
        let model = box_model();
        let commands = move_point(&model, 0, DVec3::X * 0.1);
        let settled = settle(&model, commands.clone(), ConflictPolicy::Refuse).unwrap();
        assert_eq!(settled.commands, commands);
        assert!(settled.notes.is_empty());
    }

    #[test]
    fn a_dragged_point_takes_its_partner_along() {
        let model = box_model();
        let top = line(&model, 3, 2);
        let mut model = with_relation(
            model,
            Relation::new(RelationKind::AlongAxis(Axis::X), vec![top], vec![]),
        );
        let commands = move_point(&model, 3, DVec3::Y * 0.5);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert!(
            (position(&model, 3).y - 1.5).abs() < 1e-12,
            "where it was put"
        );
        assert!(
            (position(&model, 2).y - 1.5).abs() < 1e-9,
            "the other end follows: {}",
            position(&model, 2)
        );
        assert!(
            (position(&model, 2).x - 2.0).abs() < 1e-9,
            "and only as far as needed"
        );
    }

    #[test]
    fn a_locked_partner_refuses_or_breaks() {
        let model = box_model();
        let top = line(&model, 3, 2);
        let mut model = with_relation(
            model,
            Relation::new(RelationKind::AlongAxis(Axis::X), vec![top], vec![]),
        );
        let lock = command_to_change_relations(&model, |_, locks| {
            locks.insert(
                LockedElement::Point(point(&model, 2)),
                LockAxes::IN_PLACE.fitted_to(LockedElement::Point(point(&model, 2))),
            );
        });
        run(&mut model, vec![lock]);
        let commands = move_point(&model, 3, DVec3::Y * 0.5);
        let refusal = settle(&model, commands.clone(), ConflictPolicy::Refuse).unwrap_err();
        assert!(refusal.can_break);
        assert!(
            refusal.text().to_string().starts_with("Along X"),
            "{}",
            refusal.text()
        );
        let settled = settle(&model, commands, ConflictPolicy::Break).unwrap();
        assert!(
            settled
                .notes
                .iter()
                .any(|(_, n)| n.to_string().starts_with("Broke 1 relation"))
        );
        run(&mut model, settled.commands);
        assert!(model.settings().relations.is_empty(), "removed, hard");
        assert!((position(&model, 3).y - 1.5).abs() < 1e-12);
    }

    #[test]
    fn locked_coordinates_go_back_and_say_so() {
        let mut model = box_model();
        let lock = command_to_change_relations(&model, |_, locks| {
            locks.insert(
                LockedElement::Point(point(&model, 0)),
                LockAxes {
                    translation: [false, false, true],
                    rotation: [false; 3],
                },
            );
        });
        run(&mut model, vec![lock]);
        let commands = move_point(&model, 0, DVec3::new(0.1, 0.0, 0.3));
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        assert!(
            settled.notes[0].1.to_string().contains("kept its place"),
            "{:?}",
            settled.notes
        );
        run(&mut model, settled.commands);
        assert_eq!(position(&model, 0), DVec3::new(0.1, 0.0, 0.0));
    }

    #[test]
    fn a_contradicting_relation_is_refused_even_when_breaking() {
        let model = box_model();
        let (bottom, side) = (line(&model, 0, 1), line(&model, 1, 2));
        let model = with_relation(
            model,
            Relation::new(RelationKind::Perpendicular, vec![bottom, side], vec![]),
        );
        let add = command_to_change_relations(&model, |relations, _| {
            relations.push(Relation::new(
                RelationKind::Parallel,
                vec![bottom, side],
                vec![],
            ));
        });
        let refusal = settle(&model, vec![add], ConflictPolicy::Break).unwrap_err();
        assert!(!refusal.can_break, "over-defined, not broken: {refusal:?}");
    }

    #[test]
    fn a_relation_that_no_longer_fits_goes_with_a_note() {
        let model = box_model();
        let bottom = line(&model, 0, 1);
        let mut model = with_relation(
            model,
            Relation::new(RelationKind::FixedLength, vec![bottom], vec![]).with_value(2.0),
        );
        let mut curved = model.line(bottom).unwrap().clone();
        curved.shape = LineShape::ArcThroughPoint(DVec3::new(1.0, -0.4, 0.0));
        let settled = settle(
            &model,
            vec![ModelCommand::set_line(bottom, curved)],
            ConflictPolicy::Refuse,
        )
        .unwrap();
        assert!(
            settled.notes[0].1.to_string().contains("Fixed length"),
            "{:?}",
            settled.notes
        );
        run(&mut model, settled.commands);
        assert!(model.settings().relations.is_empty());
    }

    #[test]
    fn a_fixed_radius_bends_the_arc_and_keeps_its_form() {
        let mut model = box_model();
        let bottom = line(&model, 0, 1);
        let mut arc = model.line(bottom).unwrap().clone();
        arc.shape = LineShape::ArcAngleAxis {
            angle_deg: 90.0,
            axis: DVec3::Z,
        };
        run(&mut model, vec![ModelCommand::set_line(bottom, arc)]);
        let radius = 2.0_f64.sqrt();
        let fixed = relation_for(&model, RelationKind::FixedRadius, &[], &[bottom], false).unwrap();
        let mut model = with_relation(model, fixed);
        assert!((model.settings().relations[0].value - radius).abs() < 1e-12);
        // Pull the far end out: the arc must bend to keep its radius.
        let commands = move_point(&model, 1, DVec3::X * 0.5);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        let line = model.line(bottom).unwrap();
        assert!(
            matches!(line.shape, LineShape::ArcAngleAxis { .. }),
            "{:?}",
            line.shape
        );
        let geometry = arc_geometry(position(&model, 0), position(&model, 1), &line.shape).unwrap();
        assert!(
            (geometry.radius - radius).abs() < 1e-8,
            "{}",
            geometry.radius
        );
        assert_eq!(position(&model, 1), DVec3::new(2.5, 0.0, 0.0));
    }

    #[test]
    fn applicable_kinds_follow_the_picked_shapes() {
        let model = box_model();
        let (bottom, top) = (line(&model, 0, 1), line(&model, 3, 2));
        let one = applicable_kinds(&model, &[], &[bottom]);
        assert!(one.contains(&RelationKind::AlongAxis(Axis::Y)));
        assert!(one.contains(&RelationKind::FixedLength));
        assert!(!one.contains(&RelationKind::FixedRadius));
        let two = applicable_kinds(&model, &[], &[bottom, top]);
        assert!(two.contains(&RelationKind::Parallel) && two.contains(&RelationKind::EqualLength));
        assert!(!two.contains(&RelationKind::AlongAxis(Axis::X)));
    }

    #[test]
    fn an_arc_in_a_plane_is_laid_into_it_whole() {
        // The bottom edge (along X at z = 0) bent through a point above and before it.
        let mut model = box_model();
        let bottom = make_arc(&mut model, 0, 1, DVec3::new(1.0, -0.4, 0.3));
        let flat = relation_for(
            &model,
            RelationKind::InPlane(Axis::Z),
            &[],
            &[bottom],
            false,
        )
        .unwrap();
        let model = with_relation(model, flat);
        let LineShape::ArcThroughPoint(through) = model.line(bottom).unwrap().shape else {
            panic!("{:?}", model.line(bottom).unwrap().shape);
        };
        assert!(through.z.abs() < 1e-8, "{through}");
        assert!(
            through.y < -0.1,
            "the arc keeps its bend in the plane: {through}"
        );
        assert_eq!(position(&model, 0).z, 0.0);
        assert!(position(&model, 1).z.abs() < 1e-8);
    }

    #[test]
    fn an_arc_parallel_to_a_plane_keeps_its_ends_level_and_its_point_free() {
        let mut model = box_model();
        let bottom = make_arc(&mut model, 0, 1, DVec3::new(1.0, -0.4, 0.3));
        let level = relation_for(
            &model,
            RelationKind::ParallelToPlane(Axis::Z),
            &[],
            &[bottom],
            false,
        )
        .unwrap();
        let model = with_relation(model, level);
        assert_eq!(
            model.line(bottom).unwrap().shape,
            LineShape::ArcThroughPoint(DVec3::new(1.0, -0.4, 0.3))
        );
        assert!(applicable_kinds(&model, &[], &[bottom]).contains(&RelationKind::InPlane(Axis::Z)));
        let straight = line(&model, 3, 2);
        assert!(
            !applicable_kinds(&model, &[], &[straight]).contains(&RelationKind::InPlane(Axis::Z))
        );
    }

    #[test]
    fn a_spline_in_a_plane_has_every_point_laid_into_it() {
        let mut model = box_model();
        let bottom = line(&model, 0, 1);
        let mut spline = model.line(bottom).unwrap().clone();
        spline.shape = LineShape::Spline(vec![
            DVec3::new(0.5, -0.2, 0.1),
            DVec3::new(1.0, -0.3, -0.2),
            DVec3::new(1.5, -0.2, 0.4),
        ]);
        run(&mut model, vec![ModelCommand::set_line(bottom, spline)]);
        let flat = relation_for(
            &model,
            RelationKind::InPlane(Axis::Z),
            &[],
            &[bottom],
            false,
        )
        .unwrap();
        let model = with_relation(model, flat);
        let LineShape::Spline(points) = &model.line(bottom).unwrap().shape else {
            panic!("{:?}", model.line(bottom).unwrap().shape);
        };
        let level = position(&model, 0).z;
        assert_eq!(points.len(), 3);
        assert!(
            points.iter().all(|p| (p.z - level).abs() < 1e-8),
            "{points:?}"
        );
    }

    /// Gives the edge between points `a` and `b` (file indices) the arc through `through`.
    fn make_arc(model: &mut BlockMeshModel, a: usize, b: usize, through: DVec3) -> LineId {
        let id = line(model, a, b);
        let mut arc = model.line(id).unwrap().clone();
        arc.shape = LineShape::ArcThroughPoint(through);
        run(model, vec![ModelCommand::set_line(id, arc)]);
        id
    }

    #[test]
    fn a_midpoint_relation_pulls_the_point_and_follows_the_edge() {
        // A free point added above the bottom edge.
        let mut model = box_model();
        let free = model.allocate_vertex_id();
        run(
            &mut model,
            vec![ModelCommand::add_vertex(
                free,
                mesh_model::Vertex::at(DVec3::new(0.7, 0.3, 0.0)),
            )],
        );
        let bottom = line(&model, 0, 1);
        let relation =
            relation_for(&model, RelationKind::Midpoint, &[free], &[bottom], false).unwrap();
        let mut model = with_relation(model, relation);
        let at = |m: &BlockMeshModel| m.vertex(free).unwrap().world_position;
        // The edge was picked first: it stays, the loose point follows.
        assert!(
            at(&model).distance(DVec3::new(1.0, 0.0, 0.0)) < 1e-12,
            "{}",
            at(&model)
        );
        assert!(moved_corners(&model).is_empty());
        let commands = move_point(&model, 1, DVec3::X);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert!(
            at(&model).distance(DVec3::new(1.5, 0.0, 0.0)) < 1e-12,
            "{}",
            at(&model)
        );
        assert_eq!(moved_corners(&model), vec![1], "only the dragged corner");
        // It does not take an end of its own edge.
        let end = point(&model, 0);
        assert!(relation_for(&model, RelationKind::Midpoint, &[end], &[bottom], false).is_none());
    }

    #[test]
    fn symmetric_points_mirror_each_other_about_the_plane_through_their_middle() {
        let model = box_model();
        let (p0, p1) = (point(&model, 0), point(&model, 1));
        let relation = relation_for(
            &model,
            RelationKind::SymmetricAboutPlane(Axis::X),
            &[p0, p1],
            &[],
            false,
        )
        .unwrap();
        assert!((relation.value - 1.0).abs() < 1e-12, "the plane x = 1");
        let mut model = with_relation(model, relation);
        let commands = move_point(&model, 0, DVec3::new(-0.5, 0.2, 0.0));
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert!(
            position(&model, 1).distance(DVec3::new(2.5, 0.2, 0.0)) < 1e-9,
            "{}",
            position(&model, 1)
        );
    }

    #[test]
    fn three_picked_edges_find_their_mirror_and_two_arcs_their_centre() {
        let mut model = box_model();
        // No one of these three mirrors the other two exactly; the one that comes closest
        // becomes the mirror, and the solve does the rest.
        let picks = [line(&model, 0, 1), line(&model, 3, 2), line(&model, 0, 3)];
        let relation = relation_for(&model, RelationKind::SymmetricAboutEdge, &[], &picks, false)
            .expect("one of the three is a mirror");
        assert_eq!(relation.edges.len(), 3);
        // Concentric arcs: two arcs on the box's front and back bottom edges.
        let front = make_arc(&mut model, 0, 1, DVec3::new(1.0, -0.4, 0.0));
        let back = make_arc(&mut model, 4, 5, DVec3::new(1.0, -0.2, 1.0));
        let concentric =
            relation_for(&model, RelationKind::Concentric, &[], &[front, back], false).unwrap();
        let model = with_relation(model, concentric);
        let scale = model_scale(&model);
        assert!(mesh_model::relations::measure::is_met(
            &model.settings().relations[0],
            &model,
            scale
        ));
        let centre = |id: LineId| {
            let line = model.line(id).unwrap();
            let p = |v: VertexId| model.vertex(v).unwrap().world_position;
            arc_geometry(p(line.start), p(line.end), &line.shape)
                .unwrap()
                .centre
        };
        assert!(centre(front).distance(centre(back)) < 1e-8);
        assert!(
            relation_for(&model, RelationKind::Coradial, &[], &[front, back], false).is_some(),
            "arcs, so coradial is offered too"
        );
    }

    /// The box with the points at `indices` anchored.
    fn with_anchors(mut model: BlockMeshModel, indices: &[usize]) -> BlockMeshModel {
        let points: BTreeSet<VertexId> = indices.iter().map(|i| point(&model, *i)).collect();
        let commands = commands_to_set_anchored(&model, &points, true);
        run(&mut model, commands);
        model
    }

    #[test]
    fn an_anchored_partner_stays_and_the_edit_is_refused_or_breaks() {
        let model = box_model();
        let top = line(&model, 3, 2);
        let model = with_relation(
            model,
            Relation::new(RelationKind::AlongAxis(Axis::X), vec![top], vec![]),
        );
        let mut model = with_anchors(model, &[2]);
        let commands = move_point(&model, 3, DVec3::Y * 0.5);
        let refusal = settle(&model, commands.clone(), ConflictPolicy::Refuse).unwrap_err();
        assert!(refusal.can_break);
        let settled = settle(&model, commands, ConflictPolicy::Break).unwrap();
        run(&mut model, settled.commands);
        assert!(model.settings().relations.is_empty());
        assert_eq!(
            position(&model, 2),
            DVec3::new(2.0, 1.0, 0.0),
            "never moved"
        );
    }

    #[test]
    fn an_unanchored_corner_follows_with_a_note_and_an_anchored_one_does_not() {
        let model = box_model();
        let top = line(&model, 3, 2);
        let model = with_relation(
            model,
            Relation::new(RelationKind::AlongAxis(Axis::X), vec![top], vec![]),
        );
        let commands = move_point(&model, 3, DVec3::Y * 0.5);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        assert!(
            settled
                .moved_corners
                .iter()
                .any(|(id, _)| *id == point(&model, 2)),
            "the corner that had to move is reported: {:?}",
            settled.moved_corners
        );
        let anchored = with_anchors(model, &[2]);
        let commands = move_point(&anchored, 3, DVec3::Y * 0.5);
        assert!(
            settle(&anchored, commands, ConflictPolicy::Refuse).is_err(),
            "with the corner anchored the same edit cannot be met"
        );
    }

    #[test]
    fn anchored_edges_cannot_be_related_unless_they_already_agree() {
        let model = with_anchors(box_model(), &[0, 1, 2, 3]);
        let lifted = {
            let mut model = model.clone();
            let lift = move_point(&model, 3, DVec3::Y * 0.2);
            run(&mut model, lift);
            model
        };
        let cannot = Relation::new(
            RelationKind::Parallel,
            vec![line(&lifted, 0, 1), line(&lifted, 3, 2)],
            vec![],
        );
        let add = command_to_change_relations(&lifted, |relations, _| relations.push(cannot));
        assert!(
            settle(&lifted, vec![add], ConflictPolicy::Refuse).is_err(),
            "all four ends are anchored and the edges are not parallel"
        );
        let agrees = Relation::new(
            RelationKind::AlongAxis(Axis::X),
            vec![line(&model, 3, 2)],
            vec![],
        );
        let add = command_to_change_relations(&model, |relations, _| relations.push(agrees));
        assert!(
            settle(&model, vec![add], ConflictPolicy::Refuse).is_ok(),
            "it already holds, so nothing has to move"
        );
    }

    #[test]
    fn anchored_points_count_as_ground_for_the_degrees_of_freedom() {
        let model = box_model();
        let relation = Relation::new(
            RelationKind::AlongAxis(Axis::X),
            vec![line(&model, 3, 2)],
            vec![],
        );
        let free =
            mesh_model::relations::freedom::count(&with_relation(model.clone(), relation.clone()));
        let pinned = mesh_model::relations::freedom::count(&with_anchors(
            with_relation(model, relation),
            &[2, 3],
        ));
        assert!(
            pinned.total_free < free.total_free,
            "{} free with anchors, {} without",
            pinned.total_free,
            free.total_free
        );
    }

    /// Four loose points on the x axis joined by three edges, all collinear (first edge
    /// the reference); the points and the edges.
    fn collinear_chain() -> (BlockMeshModel, Vec<VertexId>, Vec<LineId>) {
        let mut model = BlockMeshModel::default();
        let points: Vec<VertexId> = (0..4)
            .map(|i| {
                let id = model.allocate_vertex_id();
                let at = mesh_model::Vertex::at(DVec3::X * i as f64);
                run(&mut model, vec![ModelCommand::add_vertex(id, at)]);
                id
            })
            .collect();
        let lines: Vec<LineId> = points
            .windows(2)
            .map(|pair| {
                let id = model.allocate_line_id();
                let line = mesh_model::Line {
                    start: pair[0],
                    end: pair[1],
                    shape: LineShape::Straight,
                };
                run(&mut model, vec![ModelCommand::add_line(id, line)]);
                id
            })
            .collect();
        let relation = Relation::new(RelationKind::Collinear, lines.clone(), vec![]);
        (with_relation(model, relation), points, lines)
    }

    #[test]
    fn a_dragged_follower_turns_an_unanchored_reference_but_never_an_anchored_one() {
        let (mut model, points, _) = collinear_chain();
        let last = points[3];
        let sideways = DVec3::Y * 0.3;
        let commands = commands_to_move(&model, &BTreeSet::from([last]), sideways);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert_eq!(
            model.vertex(last).unwrap().world_position,
            DVec3::new(3.0, 0.3, 0.0),
            "exactly where it was put"
        );
        assert!(all_met(&model), "the whole line turned to meet it");
        let (chain, points, _) = collinear_chain();
        let anchored = {
            let reference = BTreeSet::from([points[0], points[1]]);
            let mut model = chain.clone();
            run(
                &mut model,
                commands_to_set_anchored(&chain, &reference, true),
            );
            model
        };
        let commands = commands_to_move(&anchored, &BTreeSet::from([points[3]]), sideways);
        assert!(
            settle(&anchored, commands, ConflictPolicy::Refuse).is_err(),
            "an anchored reference stays put, so the drag is refused"
        );
        let commands = commands_to_move(&anchored, &BTreeSet::from([points[3]]), DVec3::X * 0.5);
        assert!(
            settle(&anchored, commands, ConflictPolicy::Refuse).is_ok(),
            "along the line it still slides"
        );
    }

    #[test]
    fn a_reference_with_its_own_relation_moves_only_as_that_relation_allows() {
        let (chain, points, lines) = collinear_chain();
        let mut model = with_relation(
            chain,
            Relation::new(RelationKind::AlongAxis(Axis::X), vec![lines[0]], vec![]),
        );
        let commands = commands_to_move(&model, &BTreeSet::from([points[3]]), DVec3::Y * 0.3);
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert!(all_met(&model), "still along X and still collinear");
        for id in &points {
            assert!(
                (model.vertex(*id).unwrap().world_position.y - 0.3).abs() < 1e-9,
                "the line shifted up without turning"
            );
        }
    }

    #[test]
    fn flipping_a_tangent_puts_the_pin_on_the_other_side_and_back() {
        let (mut model, side) = tangent_box();
        let flip = |model: &BlockMeshModel| commands_to_flip(model, 0).unwrap();
        let settled = settle(&model, flip(&model), ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        assert!(all_met(&model));
        let (pin, _) = pin_of(&model, side);
        assert!(
            pin.x < 2.0 && pin.y.abs() < 1e-9,
            "back along the bottom edge, a cusp: {pin}"
        );
        assert!(moved_corners(&model).is_empty(), "only the spline gave way");
        let settled = settle(&model, flip(&model), ConflictPolicy::Refuse).unwrap();
        run(&mut model, settled.commands);
        let (pin, _) = pin_of(&model, side);
        assert!(pin.x > 2.0 && pin.y.abs() < 1e-9, "smooth again: {pin}");
    }

    #[test]
    fn symmetric_edges_pair_their_ends_the_way_they_were_added_until_flipped() {
        let model = box_model();
        let (front, back) = (line(&model, 0, 1), line(&model, 4, 5));
        let relation = relation_for(
            &model,
            RelationKind::SymmetricAboutPlane(Axis::Z),
            &[],
            &[front, back],
            false,
        )
        .unwrap();
        assert!(all_met(&with_relation(model.clone(), relation.clone())));
        let other_way = relation.flipped().unwrap();
        let scale = model_scale(&model);
        assert!(
            !mesh_model::relations::measure::is_met(&other_way, &model, scale),
            "start with end would cross the back edge over"
        );
        assert!(
            Relation::new(RelationKind::Parallel, vec![front, back], vec![])
                .flipped()
                .is_none(),
            "parallel has only one way"
        );
    }

    #[test]
    fn flipping_a_tangent_arc_takes_the_rest_of_its_circle() {
        let mut model = box_model();
        let side = make_arc(&mut model, 1, 2, DVec3::new(2.5, 0.5, 0.0));
        let tangent = Relation::new(
            RelationKind::Tangent,
            vec![line(&model, 0, 1), side],
            vec![],
        );
        let mut model = with_relation(model, tangent);
        assert!(all_met(&model), "a half circle leaving along +X: smooth");
        let settled = settle(
            &model,
            commands_to_flip(&model, 0).unwrap(),
            ConflictPolicy::Refuse,
        )
        .unwrap();
        run(&mut model, settled.commands);
        assert!(all_met(&model));
        assert!(model.settings().relations[0].is_flipped);
        let LineShape::ArcThroughPoint(through) = model.line(side).unwrap().shape else {
            panic!("still an arc through a point");
        };
        assert!(
            through.distance(DVec3::new(1.5, 0.5, 0.0)) < 1e-9,
            "the other half of the same circle: {through}"
        );
        assert!(moved_corners(&model).is_empty());
    }

    /// The corners of face (a b c d) of the box, as an area relation names it.
    fn corners(model: &BlockMeshModel, indices: [usize; 4]) -> Vec<VertexId> {
        indices.iter().map(|i| point(model, *i)).collect()
    }

    /// The area of face `indices` of `model`.
    fn area_of(model: &BlockMeshModel, indices: [usize; 4]) -> f64 {
        mesh_model::relations::measure::face_area(model, &corners(model, indices)).unwrap()
    }

    /// The box with a fixed area on its bottom face (0 1 2 3), 2 square units.
    fn fixed_area_box() -> BlockMeshModel {
        let model = box_model();
        let relation = relation_for(
            &model,
            RelationKind::FixedArea,
            &corners(&model, [0, 1, 2, 3]),
            &[],
            false,
        )
        .expect("a face fits a fixed area");
        assert!(
            (relation.value - 2.0).abs() < 1e-9,
            "starts at what it measures"
        );
        with_relation(model, relation)
    }

    #[test]
    fn a_fixed_area_holds_while_a_side_is_dragged_longer() {
        let model = fixed_area_box();
        let commands = move_point(&model, 1, DVec3::new(1.0, 0.0, 0.0));
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        let mut after = model.clone();
        run(&mut after, settled.commands);
        assert!(
            (position(&after, 1).x - 3.0).abs() < 1e-12,
            "the dragged point stays"
        );
        assert!((area_of(&after, [0, 1, 2, 3]) - 2.0).abs() < 1e-6);
    }

    /// `model`, its first relation with these limits for its faces.
    fn with_limits(
        model: &BlockMeshModel,
        max_aspect_ratio: f64,
        min_corner_angle_deg: f64,
    ) -> BlockMeshModel {
        let mut model = model.clone();
        let limits = mesh_model::AreaLimits {
            max_aspect_ratio,
            min_corner_angle_deg,
        };
        let command = command_to_change_relations(&model, |relations, _| {
            relations[0].limits = Some(limits);
        });
        run(&mut model, vec![command]);
        model
    }

    #[test]
    fn an_area_that_would_squash_its_face_refuses_the_edit_and_says_why() {
        let model = fixed_area_box();
        let commands = move_point(&model, 1, DVec3::new(300.0, 0.0, 0.0));
        let refusal = settle(&model, commands.clone(), ConflictPolicy::Refuse).unwrap_err();
        assert!(refusal.can_break);
        assert_eq!(refusal.reasons.len(), 1);
        let text = refusal.text().to_string();
        assert!(text.starts_with("Fixed area (v0 v1 v2 v3) stops"), "{text}");
        assert!(text.contains("face (v0 v1 v2 v3) would"), "{text}");
        assert!(text.contains("limits for how far"), "{text}");
        // Looser limits let it through.
        let loose = with_limits(&model, 1e9, 0.0);
        assert!(settle(&loose, commands.clone(), ConflictPolicy::Refuse).is_ok());
        // Breaking removes the area and makes the edit as asked.
        let settled = settle(&model, commands, ConflictPolicy::Break).unwrap();
        let mut after = model.clone();
        run(&mut after, settled.commands);
        assert!(after.settings().relations.is_empty());
        assert!(
            (position(&after, 2).y - 1.0).abs() < 1e-12,
            "nothing squashed"
        );
    }

    #[test]
    fn a_face_already_past_the_limits_may_stay_so() {
        let model = fixed_area_box();
        let shape = |model: &BlockMeshModel| {
            mesh_model::relations::measure::face_shape(model, &corners(model, [0, 1, 2, 3]))
                .unwrap()
        };
        let model = with_limits(&model, 1.5, 10.0);
        assert!(shape(&model).0 > 1.5, "the box's bottom is 2:1 already");
        // A move along the face's own line changes nothing about its shape.
        let commands = move_point(&model, 4, DVec3::new(0.0, 0.0, 1.0));
        assert!(settle(&model, commands, ConflictPolicy::Refuse).is_ok());
    }

    #[test]
    fn an_equal_area_follows_the_first_face() {
        let model = box_model();
        let faces: Vec<VertexId> = [[0, 1, 2, 3], [4, 5, 6, 7]]
            .into_iter()
            .flat_map(|face| corners(&model, face))
            .collect();
        let relation = relation_for(&model, RelationKind::EqualArea, &faces, &[], false).unwrap();
        let model = with_relation(model, relation);
        let commands = move_point(&model, 1, DVec3::new(1.0, 0.0, 0.0));
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        let mut after = model.clone();
        run(&mut after, settled.commands);
        assert!(
            (area_of(&after, [0, 1, 2, 3]) - 2.5).abs() < 1e-9,
            "the first face is as dragged"
        );
        assert!(
            (area_of(&after, [4, 5, 6, 7]) - 2.5).abs() < 1e-6,
            "the second follows"
        );
    }

    #[test]
    fn an_area_ratio_starts_at_the_ratio_the_faces_have() {
        let model = box_model();
        let faces: Vec<VertexId> = [[0, 1, 2, 3], [0, 1, 5, 4]]
            .into_iter()
            .flat_map(|face| corners(&model, face))
            .collect();
        let relation = relation_for(&model, RelationKind::AreaRatio, &faces, &[], false).unwrap();
        assert!((relation.value - 1.0).abs() < 1e-9);
        let faces: Vec<VertexId> = [[0, 1, 2, 3], [0, 3, 7, 4]]
            .into_iter()
            .flat_map(|face| corners(&model, face))
            .collect();
        let relation = relation_for(&model, RelationKind::AreaRatio, &faces, &[], false).unwrap();
        assert!((relation.value - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_length_ratio_keeps_the_second_edge_in_proportion() {
        let model = box_model();
        let edges = [line(&model, 0, 1), line(&model, 0, 3)];
        let relation = relation_for(&model, RelationKind::LengthRatio, &[], &edges, false).unwrap();
        assert!((relation.value - 0.5).abs() < 1e-12);
        let model = with_relation(model, relation);
        let commands = move_point(&model, 1, DVec3::new(2.0, 0.0, 0.0));
        let settled = settle(&model, commands, ConflictPolicy::Refuse).unwrap();
        let mut after = model.clone();
        run(&mut after, settled.commands);
        let length = |a, b| position(&after, a).distance(position(&after, b));
        assert!((length(0, 1) - 4.0).abs() < 1e-12);
        assert!((length(0, 3) - 2.0).abs() < 1e-6, "{}", length(0, 3));
    }

    #[test]
    fn swapping_a_ratio_turns_the_faces_or_edges_round_and_inverts_it() {
        let model = box_model();
        let faces: Vec<VertexId> = [[0, 1, 2, 3], [0, 3, 7, 4]]
            .into_iter()
            .flat_map(|face| corners(&model, face))
            .collect();
        let relation = relation_for(&model, RelationKind::AreaRatio, &faces, &[], false).unwrap();
        let swapped = relation.swapped().unwrap();
        assert_eq!(swapped.points[..4], faces[4..]);
        assert_eq!(swapped.points[4..], faces[..4]);
        assert!((swapped.value - 2.0).abs() < 1e-9);
        assert!(mesh_model::relations::measure::is_met(
            &swapped,
            &model,
            model_scale(&model)
        ));
        let edges = [line(&model, 0, 1), line(&model, 0, 3), line(&model, 4, 5)];
        let ratio =
            relation_for(&model, RelationKind::LengthRatio, &[], &edges[..2], false).unwrap();
        assert!((ratio.swapped().unwrap().value - 2.0).abs() < 1e-12);
        let three = relation_for(&model, RelationKind::LengthRatio, &[], &edges, false).unwrap();
        assert!(three.swapped().is_none(), "no one ratio for both followers");
    }
}
