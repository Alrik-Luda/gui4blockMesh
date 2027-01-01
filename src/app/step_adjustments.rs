//! Edge shapes, cells, grading and block lengths as steps of the step tree: what the edge
//! tools and the Element section hand over, what the tree says about them, and the rows
//! their dialog shows.
//!
//! A value of its own (a count, a length, a kind of shape) applies as it is typed or chosen.
//! A curve and a grading have the fields of Edit edge and Edit block, with Apply and Cancel
//! once something is changed ([`StepEditor`]).

use std::collections::BTreeSet;

use diagnostics::Severity;
use glam::DVec3;
use mesh_model::{BlockMeshModel, HEX_EDGE_CORNERS};
use text_src::numbers::field_text;
use text_src::{Message, ReportId, StatusId, labels, report, status};

use super::ViewportApp;
use super::block_window::{BlockWindow, CountField, DirectionGrading, GradingFields};
use super::edge_shape_fields::{EdgePlace, ShapeFields};
use super::element_section::pending_bar;
use super::face_window::FaceWindow;
use super::step_builds::BuildRows;
use super::template_window::{WORLD_DIRECTIONS, nearest_index};
use crate::editing::PointMap;
use crate::editing::edge_shapes::{ShapeKind, across, commands_to_transform_selection};
use crate::editing::edges::edge_grading;
use crate::editing::patches::PatchTarget;
use crate::editing::step_adjustments::{
    Adjustment, CellSettings, EdgeFrom, PointEdit, curves_of_commands,
};
use crate::editing::step_marks::Mark;
use crate::editing::steps::{
    NewSteps, StepAction, StepOutcome, StepValue, Told, elements_text, plan_steps,
};
use crate::ui::number_field::FieldUnit;

/// The width of the choice of a shape or a geometry, in points.
const CHOICE_WIDTH: f32 = 110.0;

/// What a grading of a step is of.
#[derive(Clone, Copy, Debug, PartialEq)]
enum GradingOf {
    /// All four edges of a direction of the block.
    Direction(usize),
    /// One edge of the block.
    BlockEdge(usize),
    /// The edge the step is about.
    OwnEdge,
}

/// A grading in the dialog of a step, as edited.
#[derive(Clone, Debug)]
struct GradingRow {
    of: GradingOf,
    grading: DirectionGrading,
    opening: DirectionGrading,
    wall_cell: f64,
}

/// The fields of the open step that wait for Apply.
#[derive(Clone, Debug)]
pub(super) struct StepEditor {
    index: usize,
    /// The step as the fields were filled from it.
    own: Adjustment,
    /// The fields of a curve, as edited and as filled.
    shape: Option<[ShapeFields; 2]>,
    gradings: Vec<GradingRow>,
}

/// Where the edge of a curve step is, for the shape fields.
fn edge_place(place: &crate::editing::step_adjustments::CurvePlace) -> EdgePlace {
    let (start, end) = (place.start, place.end);
    // Away from the block.
    let side = across(start, end, place.beside.map_or(DVec3::Z, |beside| -beside));
    EdgePlace { start, end, side }
}

impl BlockWindow {
    /// What the editor changes.
    fn settings(&self) -> CellSettings {
        let mut settings = CellSettings {
            counts: std::array::from_fn(|d| self.changed_count(d)),
            ..CellSettings::default()
        };
        if self.is_edge_grading {
            settings.edges = self.changed_edges();
        } else {
            settings.gradings = self.changed_gradings();
        }
        settings
    }
}

impl StepEditor {
    /// The editor of `own`, step `index`, lengths in units of `factor` metres.
    pub(super) fn of(index: usize, own: &Adjustment, factor: f64) -> Self {
        let row = |of, entry: &mesh_model::GradingEntry| {
            let grading = DirectionGrading::of(std::slice::from_ref(entry));
            GradingRow {
                of,
                opening: grading.clone(),
                grading,
                wall_cell: 0.0,
            }
        };
        let shape = match own {
            Adjustment::Curve { shape, place, .. } => {
                let fields = ShapeFields::of(&edge_place(place), shape, factor);
                Some([fields.clone(), fields])
            }
            _ => None,
        };
        let gradings = match own {
            Adjustment::Grade { entry, .. } => vec![row(GradingOf::OwnEdge, entry)],
            Adjustment::Cells { settings, .. } => {
                let directions = (settings.gradings.iter().enumerate())
                    .filter_map(|(d, entry)| Some(row(GradingOf::Direction(d), entry.as_ref()?)));
                let edges = (settings.edges.iter())
                    .map(|(edge, entry)| row(GradingOf::BlockEdge(*edge), entry));
                directions.chain(edges).collect()
            }
            _ => Vec::new(),
        };
        Self {
            index,
            own: own.clone(),
            shape,
            gradings,
        }
    }

    /// True while it is the editor of `own`, step `index`, as that is now.
    pub(super) fn is_of(&self, index: usize, own: &Adjustment) -> bool {
        self.index == index && self.own == *own
    }

    fn is_changed(&self) -> bool {
        (self.shape.as_ref()).is_some_and(|[edited, filled]| edited != filled)
            || self.gradings.iter().any(|row| row.grading != row.opening)
    }

    /// The step with what is in the fields.
    fn value(&self) -> Result<Adjustment, Message<ReportId>> {
        let mut new = self.own.clone();
        match &mut new {
            Adjustment::Curve { shape, .. } => {
                if let Some([edited, _]) = &self.shape {
                    *shape = edited.value()?;
                }
            }
            Adjustment::Grade { entry, .. } => {
                if let Some(edited) = self.gradings.first().and_then(|row| row.grading.entry()) {
                    *entry = edited;
                }
            }
            Adjustment::Cells { settings, .. } => {
                for row in &self.gradings {
                    let Some(entry) = row.grading.entry() else {
                        continue;
                    };
                    match row.of {
                        GradingOf::Direction(d) => settings.gradings[d] = Some(entry),
                        GradingOf::BlockEdge(edge) => {
                            settings.edges.insert(edge, entry);
                        }
                        GradingOf::OwnEdge => {}
                    }
                }
            }
            _ => {}
        }
        Ok(new)
    }

    /// The rows of the step; the step with what was changed, and problems to tell.
    /// `block_lengths` gives the lengths of the twelve edges of the step's block, in the shown
    /// unit.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        rows: &BuildRows,
        block_lengths: &[f64; 12],
    ) -> (Option<Adjustment>, Vec<Message<ReportId>>) {
        let mut new = self.own.clone();
        let mut problems = Vec::new();
        let geometry: Vec<String> = (rows.model.settings().geometry.iter())
            .map(|geometry| geometry.name.clone())
            .collect();
        egui::Grid::new((&rows.key, "values"))
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| match &mut new {
                Adjustment::Shape {
                    kind,
                    geometry: onto,
                    ..
                } => shape_rows(ui, &rows.key, kind, onto, &geometry),
                Adjustment::Cells { settings, .. } => {
                    for (d, count) in settings.counts.iter_mut().enumerate() {
                        if let Some(count) = count {
                            let name = Message::new(labels::step_tree::CELLS)
                                .with("direction", format!("x{}", d + 1))
                                .resolve();
                            let key = format!("cells.{d}");
                            rows.value_named(ui, (&name, &key), count, (FieldUnit::Plain, ""));
                        }
                    }
                }
                Adjustment::Reorder {
                    toward: Some(axes), ..
                } => {
                    let names = [labels::templates::X1_ALONG, labels::templates::X2_ALONG];
                    let before = *axes;
                    for (i, name) in names.into_iter().enumerate() {
                        let now = nearest_index(axes[i]);
                        ui.label(text_src::label(name));
                        egui::ComboBox::from_id_salt((&rows.key, "along", i))
                            .selected_text(WORLD_DIRECTIONS[now].0)
                            .show_ui(ui, |ui| {
                                for (name, direction) in WORLD_DIRECTIONS {
                                    ui.selectable_value(&mut axes[i], direction, name);
                                }
                            });
                        ui.end_row();
                    }
                    if axes[0].cross(axes[1]).length() < 0.5 {
                        problems.push(Message::new(report::templates::AXES_MUST_DIFFER));
                        *axes = before;
                    }
                }
                Adjustment::Snap { plane, .. } => {
                    let names = [
                        labels::replicate::PLANE_NORMAL,
                        labels::replicate::PLANE_THROUGH,
                    ];
                    rows.axis(ui, names, plane);
                }
                Adjustment::Length {
                    direction, length, ..
                } => {
                    let name = Message::new(labels::element::LENGTH_ALONG)
                        .with("direction", format!("x{}", *direction + 1))
                        .resolve();
                    let kind = (FieldUnit::Length, rows.unit);
                    rows.value_named(ui, (&name, "length"), length, kind);
                }
                _ => {}
            });
        if new != self.own {
            return (Some(new), problems);
        }
        ui.push_id(&rows.key, |ui| {
            if let (Some([edited, _]), Adjustment::Curve { place, .. }) =
                (&mut self.shape, &self.own)
            {
                problems.extend(edited.show(ui, &edge_place(place), &geometry, rows.unit));
            }
            for (i, row) in self.gradings.iter_mut().enumerate() {
                let (title, length, n) = row_facts(row.of, &self.own, rows, block_lengths);
                let row = GradingFields {
                    salt: ("step_grading", i),
                    title: &title,
                    count: CountField::Hidden(n),
                    grading: &mut row.grading,
                    wall_cell: &mut row.wall_cell,
                    length,
                    unit: rows.unit,
                };
                problems.extend(row.show(ui));
                ui.add_space(4.0);
            }
        });
        if !self.is_changed() {
            return (None, problems);
        }
        let (is_applied, is_cancelled) = pending_bar(ui);
        if is_cancelled {
            *self = Self::of(self.index, &self.own, rows.factor);
        }
        if !is_applied {
            return (None, problems);
        }
        match self.value() {
            Ok(new) => (Some(new), problems),
            Err(problem) => {
                problems.push(problem);
                (None, problems)
            }
        }
    }
}

/// The name of a grading, how long what it is of is (in the shown unit), and its cells.
fn row_facts(
    of: GradingOf,
    own: &Adjustment,
    rows: &BuildRows,
    block_lengths: &[f64; 12],
) -> (String, f64, u32) {
    let model = rows.model;
    let cells = match own {
        Adjustment::Cells { block, .. } => model.block(*block).map_or([1; 3], |b| b.cells),
        _ => [1; 3],
    };
    match of {
        GradingOf::Direction(d) => {
            let lengths = (block_lengths[d * 4..d * 4 + 4].iter()).filter(|l| **l > 0.0);
            let n = lengths.clone().count().max(1) as f64;
            (format!("x{}", d + 1), lengths.sum::<f64>() / n, cells[d])
        }
        GradingOf::BlockEdge(edge) => {
            let [a, b] = HEX_EDGE_CORNERS[edge];
            let title = Message::new(labels::edit_block::EDGE_FROM_TO)
                .with("first", a)
                .with("last", b)
                .resolve();
            (title, block_lengths[edge], cells[edge / 4])
        }
        GradingOf::OwnEdge => {
            let ends = match own {
                Adjustment::Grade { edge, .. } => edge.ends(model),
                _ => None,
            };
            let at = |id| model.vertex(id).map(|v| v.world_position);
            let length = ends.and_then(|(a, b)| Some(at(a)?.distance(at(b)?)));
            let n = ends.and_then(|(a, b)| edge_grading(model, a, b));
            let title = text_src::label(labels::step_tree::GRADING).to_string();
            (
                title,
                length.unwrap_or(0.0) / rows.factor,
                n.map_or(1, |(_, n)| n),
            )
        }
    }
}

/// The kind of shape of edges, or what they are projected onto.
fn shape_rows(
    ui: &mut egui::Ui,
    key: &str,
    kind: &mut ShapeKind,
    onto: &mut Vec<String>,
    geometry: &[String],
) {
    if !matches!(kind, ShapeKind::Project | ShapeKind::ProjectCurve) {
        ui.label(text_src::label(labels::edit_edge::SHAPE));
        egui::ComboBox::from_id_salt((key, "kind"))
            .selected_text(kind.label())
            .width(CHOICE_WIDTH)
            .show_ui(ui, |ui| {
                for choice in &ShapeKind::ALL[..5] {
                    ui.selectable_value(kind, *choice, choice.label());
                }
            });
        ui.end_row();
        return;
    }
    let mut first = onto.first().cloned().unwrap_or_default();
    let mut second = onto.get(1).cloned();
    ui.label(text_src::label(labels::edit_edge::ONTO));
    egui::ComboBox::from_id_salt((key, "onto"))
        .selected_text(&first)
        .width(CHOICE_WIDTH)
        .show_ui(ui, |ui| {
            for name in geometry {
                ui.selectable_value(&mut first, name.clone(), name);
            }
        });
    ui.end_row();
    if *kind == ShapeKind::Project {
        let none = text_src::label(labels::common::NONE);
        ui.label(text_src::label(labels::edge_tools::AND_INTERSECTION));
        egui::ComboBox::from_id_salt((key, "and"))
            .selected_text(second.as_deref().unwrap_or(none))
            .width(CHOICE_WIDTH)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut second, None, none);
                for name in geometry {
                    ui.selectable_value(&mut second, Some(name.clone()), name);
                }
            });
        ui.end_row();
    }
    let second = second.filter(|second| *second != first);
    *onto = std::iter::once(first).chain(second).collect();
}

/// `value` as the texts show it: its expression, or the number in units of `unit`.
fn value_text(value: &StepValue, unit: f64) -> String {
    (value.expression.clone()).unwrap_or_else(|| field_text(value.value / unit))
}

/// What `adjustment` does, in words, lengths in units of `factor` metres called `unit`.
pub(super) fn adjustment_text(
    adjustment: &Adjustment,
    factor: f64,
    unit: &str,
) -> Message<ReportId> {
    let edges = || elements_text(&adjustment.targets());
    let shape = |kind: ShapeKind| kind.label().to_lowercase();
    match adjustment {
        Adjustment::Shape { kind, geometry, .. } => {
            match text_src::joined_names(geometry, report::common::LIST_AND) {
                Some(names) => Message::new(report::steps::PROJECTS).with_text("geometry", names),
                None => Message::new(report::steps::SHAPES).with("shape", shape(*kind)),
            }
            .with_text("edges", edges())
        }
        Adjustment::Curve { shape: own, .. } => {
            Message::new(report::steps::SHAPES_EDGE).with("shape", shape(ShapeKind::of(own)))
        }
        Adjustment::EditPoint { edit, .. } => Message::new(match edit {
            PointEdit::Insert(_) => report::steps::INSERTS_POINT,
            PointEdit::Remove(_) => report::steps::REMOVES_POINT,
            PointEdit::Flip => report::steps::FLIPS_ARC,
        }),
        Adjustment::RemovePoints(_) => {
            Message::new(report::steps::REMOVES_POINTS).with_text("edges", edges())
        }
        Adjustment::CopyShape(_) => Message::new(report::steps::COPIES_SHAPE),
        Adjustment::Grade { entry, .. } => {
            let summary = DirectionGrading::of(std::slice::from_ref(entry)).summary();
            let uniform = || Message::new(status::window::edit_block::RATIO).with("ratio", 1);
            let grading = if summary.is_empty() {
                uniform().resolve()
            } else {
                summary
            };
            Message::new(report::steps::GRADES_EDGE).with("grading", grading)
        }
        Adjustment::Cells { settings, .. } => {
            let direction = |d: usize| format!("x{}", d + 1);
            let counts = (settings.counts.iter().enumerate()).filter_map(|(d, count)| {
                let count = value_text(count.as_ref()?, 1.0);
                Some(
                    Message::new(report::steps::SETS_COUNT)
                        .with("count", count)
                        .with("direction", direction(d)),
                )
            });
            let gradings = (settings.gradings.iter().enumerate())
                .filter(|(_, entry)| entry.is_some())
                .map(|(d, _)| {
                    Message::new(report::steps::SETS_GRADING).with("direction", direction(d))
                });
            let n = settings.edges.len();
            let edges =
                (n > 0).then(|| Message::new(report::steps::SETS_EDGE_GRADINGS).with("n", n));
            let all: Vec<_> = counts.chain(gradings).chain(edges).collect();
            let all = text_src::joined(all, report::common::LIST_COMMA)
                .unwrap_or_else(|| Message::new(report::count::CELLS).with("n", 0));
            Message::new(report::steps::SETS_CELLS).with_text("settings", all)
        }
        Adjustment::Reorder { toward, .. } => {
            let id = match toward {
                Some(_) => report::steps::REORDERS,
                None => report::steps::TURNS_RIGHT_SIDE_OUT,
            };
            Message::new(id).with_text("elements", edges())
        }
        Adjustment::Snap { picked, plane } => {
            let work_plane = || text_src::label(labels::planes::WORK_PLANE).to_string();
            let name = plane.reference.clone().unwrap_or_else(work_plane);
            (Message::new(report::steps::SNAPS))
                .with_text("elements", elements_text(picked))
                .with("plane", name)
        }
        Adjustment::Length {
            direction, length, ..
        } => {
            let length = match &length.expression {
                Some(expression) => expression.clone(),
                None => format!("{} {unit}", field_text(length.value / factor)),
            };
            Message::new(report::steps::SETS_LENGTH)
                .with("length", length)
                .with("direction", format!("x{}", direction + 1))
        }
    }
}

/// True if the dialog of `adjustment` has no values, only what it does.
pub(super) fn is_plain_deed(adjustment: &Adjustment) -> bool {
    matches!(
        adjustment,
        Adjustment::EditPoint { .. }
            | Adjustment::RemovePoints(_)
            | Adjustment::CopyShape(_)
            | Adjustment::Reorder { toward: None, .. }
    )
}

impl ViewportApp {
    /// True while the open step shows the fields the Element section has for the same: a
    /// curve, cells or gradings.
    pub(super) fn has_fields_of_editor(&self) -> bool {
        let steps = self.history.edits.steps().steps();
        let open = self.step_tree.open.and_then(|index| steps.get(index));
        open.is_some_and(|step| match &step.action {
            StepAction::Adjust(own) => matches!(
                **own,
                Adjustment::Curve { .. } | Adjustment::Grade { .. } | Adjustment::Cells { .. }
            ),
            _ => false,
        })
    }

    /// [`Self::take_adjustments`] for what was applied in the Element section, which goes on
    /// showing it: no dialog opens.
    pub(super) fn take_edited(
        &mut self,
        label: Message<StatusId>,
        adjustments: Vec<Adjustment>,
    ) -> bool {
        let is_done = self.take_adjustments(label, adjustments);
        if is_done {
            self.step_tree.open = None;
        }
        is_done
    }

    /// Takes `adjustments` as steps, one undoable step called `label`: each goes into the
    /// last step that set the same on the same element, or becomes a new one. The picks stay,
    /// and the last step's dialog opens. False, with a notice, if one cannot be done.
    pub(super) fn take_adjustments(
        &mut self,
        label: Message<StatusId>,
        adjustments: Vec<Adjustment>,
    ) -> bool {
        let actions = (adjustments.into_iter())
            .map(|adjustment| StepAction::Adjust(Box::new(adjustment)))
            .collect();
        self.take_actions(label, actions)
    }

    /// [`Self::take_adjustments`] for marks as well.
    pub(super) fn take_actions(
        &mut self,
        label: Message<StatusId>,
        actions: Vec<StepAction>,
    ) -> bool {
        if self.is_busy() || actions.is_empty() {
            return false;
        }
        let Some(document) = &self.document else {
            return false;
        };
        let mut model = document.model.clone();
        let mut tree = self.history.edits.steps().clone();
        let mut open = None;
        let mut told = Told::default();
        // Only new steps so far: their commands do.
        let mut new_steps = Some(NewSteps::default());
        for action in actions {
            let gone_on = tree
                .action_to_extend(&model, &action)
                .and_then(|(index, both)| {
                    let redone = self.gone_on_with(&tree, &model, &action, (index, both))?;
                    Some((index, redone))
                });
            let result = match gone_on {
                Some((index, redone)) => {
                    (tree, model) = redone;
                    told = tree.steps()[index].told.clone();
                    open = Some(index);
                    new_steps = None;
                    match &tree.steps()[index].outcome {
                        StepOutcome::Active => Ok(()),
                        problem => Err(problem.clone()),
                    }
                }
                None => {
                    let cells = self.default_block_cells();
                    let policy = self.relation_policy();
                    plan_steps(&model, action.clone(), false, cells, policy).map(|new| {
                        open = Some(tree.steps().len() + new.main);
                        told.notes.extend(new.told.notes);
                        told.moved_corners.extend(new.told.moved_corners);
                        if let Some(all) = &mut new_steps {
                            all.steps.extend(new.steps.clone());
                            all.commands.extend(new.commands.clone());
                        }
                        tree = tree.with_new(&model, new.steps);
                        for command in new.commands {
                            command
                                .apply(&mut model)
                                .expect("the step was carried out on this model");
                        }
                    })
                }
            };
            if let Err(problem) = result {
                self.note_refused(Severity::Warning, action, problem);
                return false;
            }
        }
        let is_done = match new_steps {
            Some(new) => {
                let selection = self.pick.selection.clone();
                self.apply_steps(label, new, selection)
            }
            None => self.take_redone_steps(label, (tree, model)),
        };
        if !is_done {
            return false;
        }
        self.post_told(&told);
        self.close_tool_windows();
        self.step_tree.open = open;
        true
    }

    /// Moves, turns or scales the picked control points by `map` as steps that shape their
    /// edges. False if none are picked; with points picked too, a notice says why not.
    pub(super) fn take_moved_control_points(&mut self, map: &PointMap) -> bool {
        if self.pick.selection.control_points().is_empty() {
            return false;
        }
        if !self.pick.selection.points().is_empty() || !self.pick.selection.references().is_empty()
        {
            self.messages
                .notices
                .post(Severity::Note, Message::new(report::steps::NOT_MIXED));
            return true;
        }
        let Some(document) = &self.document else {
            return true;
        };
        let model = &document.model;
        let handles = self.pick.selection.control_points();
        let commands = commands_to_transform_selection(model, &BTreeSet::new(), handles, map);
        let curves = curves_of_commands(model, &commands);
        let label = Message::new(status::step::SHAPE_EDGE);
        if self.take_adjustments(label, curves)
            && let PointMap::Translate(delta) = map
        {
            self.carry_pivot(*delta);
        }
        true
    }

    /// What Edit block changes, as a step; without settings of its own it gives the counts to
    /// the blocks beside that differ.
    pub(super) fn take_block_window(&mut self, window: &BlockWindow) -> bool {
        let (block, settings) = (window.block, window.settings());
        let label = Message::new(status::step::EDIT_BLOCK);
        self.take_edited(label, vec![Adjustment::Cells { block, settings }])
    }

    /// What Edit face changes, the patch and the cells of its block, as steps.
    pub(super) fn take_face_window(&mut self, window: &FaceWindow) -> bool {
        let mut actions = Vec::new();
        if let Some(patch) = window.changed_patch() {
            actions.push(StepAction::Mark(Box::new(Mark::Faces {
                faces: vec![window.face],
                to: patch.map(PatchTarget::Existing),
            })));
        }
        if let Some(side) = &window.side {
            let mut settings = CellSettings::default();
            for (k, d) in side.directions.into_iter().enumerate() {
                settings.counts[d] = window.changed_count(k);
                settings.gradings[d] = window.changed_grading(k);
            }
            if !settings.is_empty() {
                let block = side.block;
                let cells = Adjustment::Cells { block, settings };
                actions.push(StepAction::Adjust(Box::new(cells)));
            }
        }
        let is_done = self.take_actions(Message::new(status::step::EDIT_FACE), actions);
        if is_done {
            self.step_tree.open = None;
        }
        is_done
    }

    /// The picked edges as a step has them.
    pub(super) fn lines_of(
        model: &BlockMeshModel,
        edges: &[(mesh_model::VertexId, mesh_model::VertexId)],
    ) -> Vec<mesh_model::LineId> {
        let lines: BTreeSet<mesh_model::LineId> = (edges.iter())
            .filter_map(|(a, b)| model.find_line_between(*a, *b))
            .collect();
        lines.into_iter().collect()
    }

    /// `edit` of a point of the edge from `a` to `b`, or of its arc, as a step.
    pub(super) fn take_point_edit(
        &mut self,
        (a, b): (mesh_model::VertexId, mesh_model::VertexId),
        edit: PointEdit,
    ) -> bool {
        let edge = (self.document.as_ref()).and_then(|d| EdgeFrom::between(&d.model, a, b));
        let Some(edge) = edge else {
            return false;
        };
        let adjustment = Adjustment::EditPoint { edge, edit };
        self.take_adjustments(adjustment.title(), vec![adjustment])
    }
}
