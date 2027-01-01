//! Revolve, Pattern, Subdivide, Split, Join and Merge as steps of the step tree: what their
//! windows hand over, what the tree says about them, and the rows their dialog shows.
//!
//! The tools' own windows set them up, with their previews and Apply. Once done, a step's
//! dialog has its values, each as a field that carries the steps out again.

use crate::input::shortcuts::ReplicateKind;
use diagnostics::Severity;
use glam::DVec3;
use mesh_model::{BlockMeshModel, VertexId, same_position_tolerance};
use text_src::numbers::field_text;
use text_src::{HelpId, LabelId, Message, ReportId, help, labels, report};

use super::ViewportApp;
use super::replicate_window::{DirectionChoice, MergeWindow, ReplicateWindow};
use super::revolve_window::RevolveWindow;
use super::split_window::SplitWindow;
use super::step_tree::placed_fields;
use super::template_window::template_sizes;
use crate::editing::patches::PairKind;
use crate::editing::references::reference_named;
use crate::editing::regions::region_name_problem;
use crate::editing::replicate::{JoinChoice, axis_of_edge, extent_along, full_circle_angle};
use crate::editing::step_builds::{
    Build, MergeInto, PatternKind, StepAxis, TEMPLATE_SIZES, TemplateValue,
};
use crate::editing::steps::{Part, Placed, StepAction, StepValue, elements_text, points_of_part};
use crate::ui::help::HelpHover;
use crate::ui::number_field::{FieldInput, FieldUnit, refuse, typed_number, typed_text};
use crate::viewport::scene::point_label;

/// The width of a value's field, in points.
const FIELD_WIDTH: f32 = 72.0;
/// The width of a component of a direction, in points.
const DIRECTION_WIDTH: f32 = 48.0;

/// `position` without expressions.
pub(super) fn placed(position: DVec3) -> Placed {
    Placed {
        position,
        expressions: Default::default(),
        is_anchored: false,
    }
}

/// The axis or plane a window has set: along `edge`, or the reference `reference`, as long as
/// it still is theirs.
fn step_axis(
    model: &BlockMeshModel,
    point: DVec3,
    direction: DirectionChoice,
    edge: Option<(VertexId, VertexId)>,
    reference: Option<&String>,
) -> StepAxis {
    let direction = direction.vector();
    let edge = edge.filter(|(a, b)| {
        axis_of_edge(model, *a, *b).is_some_and(|(at, along)| {
            at.distance(point) <= same_position_tolerance(model)
                && along.normalize_or_zero().distance(direction) < 1e-9
        })
    });
    let is_theirs = |name: &&String| {
        reference_named(model, name)
            .is_some_and(|own| own.origin() == point && own.direction().distance(direction) < 1e-9)
    };
    StepAxis {
        reference: reference.filter(is_theirs).cloned(),
        edge: edge.and_then(|(a, b)| model.find_line_between(a, b)),
        at: placed(point),
        direction,
    }
}

impl RevolveWindow {
    /// What the dialog describes, as a step.
    pub(super) fn step(&self, model: &BlockMeshModel, fallback: u32) -> StepAction {
        let source = &self.source;
        let mut picked: Vec<Part> = source.points.iter().copied().map(Part::Point).collect();
        picked.extend(
            (source.edges.iter())
                .filter_map(|(a, b)| model.find_line_between(*a, *b))
                .map(Part::Line),
        );
        picked.extend(source.faces.iter().copied().map(Part::Face));
        picked.sort();
        StepAction::Build(Box::new(Build::Revolve {
            picked,
            axis: step_axis(
                model,
                self.point,
                self.direction,
                self.axis_edge,
                self.axis_reference.as_ref(),
            ),
            segments: StepValue::number(f64::from(self.segments)),
            angle: (!self.is_full_rotation).then(|| StepValue::number(self.angle_deg)),
            cells: StepValue::number(f64::from(self.cells_per_segment)),
            fallback,
        }))
    }
}

impl ReplicateWindow {
    /// What the window describes, as a step.
    pub(super) fn step(&self, model: &BlockMeshModel, join: Option<JoinChoice>) -> StepAction {
        let copies = StepValue::number(f64::from(self.copies));
        let axis = || {
            let reference = self.axis_reference.as_ref();
            step_axis(model, self.point, self.direction, self.axis_edge, reference)
        };
        let kind = match self.mode {
            ReplicateKind::Mirror => PatternKind::Mirror {
                plane: axis(),
                removes_original: self.removes_original,
            },
            ReplicateKind::Linear => PatternKind::Linear {
                direction: self.direction.vector(),
                copies,
                spacing: (!self.is_one_instance).then(|| StepValue::number(self.spacing)),
            },
            ReplicateKind::Polar => PatternKind::Polar {
                axis: axis(),
                copies,
                angle: (!self.is_full_rotation).then(|| StepValue::number(self.angle_deg)),
            },
        };
        StepAction::Build(Box::new(Build::Pattern {
            picked: self.picked.clone(),
            kind,
            join,
        }))
    }
}

impl SplitWindow {
    /// What the window describes, as a step.
    pub(super) fn step(&self) -> StepAction {
        StepAction::Build(Box::new(Build::Split {
            plane: StepAxis {
                edge: None,
                reference: None,
                at: placed(self.point),
                direction: self.direction.vector(),
            },
            name: self.name.clone(),
            pair: self.pair,
        }))
    }
}

impl MergeWindow {
    /// What the window describes, as a step.
    pub(super) fn step(&self) -> StepAction {
        StepAction::Build(Box::new(Build::Merge {
            picked: self.points.iter().copied().map(Part::Point).collect(),
            into: match self.how {
                1 => MergeInto::Middle,
                2 => MergeInto::At(placed(self.position)),
                3 => MergeInto::Closer(StepValue::number(self.tolerance)),
                _ => MergeInto::Point(self.points[self.kept.min(self.points.len() - 1)]),
            },
        }))
    }
}

/// What `build` does, in words.
pub(super) fn build_text(build: &Build) -> Message<ReportId> {
    let number = |value: &StepValue| match &value.expression {
        Some(expression) => expression.clone(),
        None => field_text(value.value),
    };
    let copies = |copies: &StepValue| {
        Message::new(report::count::COPIES).with("n", copies.value.round().max(1.0) as usize)
    };
    match build {
        Build::Revolve {
            picked, segments, ..
        } => Message::new(report::steps::REVOLVES)
            .with_text("elements", elements_text(picked))
            .with("segments", number(segments)),
        Build::Pattern { picked, kind, .. } => {
            let elements = elements_text(picked);
            match kind {
                PatternKind::Mirror { .. } => {
                    Message::new(report::steps::MIRRORS).with_text("elements", elements)
                }
                PatternKind::Linear { copies: n, .. } | PatternKind::Polar { copies: n, .. } => {
                    Message::new(report::steps::COPIES)
                        .with_text("elements", elements)
                        .with_text("copies", copies(n))
                }
            }
        }
        Build::Subdivide { cuts, .. } => Message::new(report::steps::CUTS).with_text(
            "cuts",
            Message::new(report::count::CUTS).with("n", cuts.value.round().max(1.0) as usize),
        ),
        Build::Split { name, .. } => Message::new(report::steps::SPLITS).with("name", name),
        Build::Join { .. } => Message::new(report::steps::JOINS),
        Build::Template { kind, .. } => {
            Message::new(report::steps::INSERTS_TEMPLATE).with("template", kind.label())
        }
        Build::Merge { picked, .. } => {
            Message::new(report::steps::MERGES).with_text("elements", elements_text(picked))
        }
    }
}

/// What the rows of a build are drawn with.
pub(super) struct BuildRows<'a> {
    /// Tells its fields from those of other dialogs.
    pub(super) key: String,
    /// The mesh as it is.
    pub(super) model: &'a BlockMeshModel,
    /// Metres per shown unit, and that unit.
    pub(super) factor: f64,
    pub(super) unit: &'a str,
}

impl BuildRows<'_> {
    /// `input` as a step keeps it, `unit` being what one unit of the field stands for.
    fn taken(input: &FieldInput, unit: f64) -> StepValue {
        StepValue {
            value: input.value() * unit,
            expression: input.expression().map(str::to_string),
        }
    }

    /// A row with the field of `value`; true once another one was typed.
    fn value(
        &self,
        ui: &mut egui::Ui,
        label: LabelId,
        tip: Option<HelpId>,
        value: &mut StepValue,
        kind: (FieldUnit, &str),
    ) -> bool {
        let name = ui.label(text_src::label(label));
        if let Some(tip) = tip {
            name.help(tip);
        }
        self.field(ui, &format!("{label:?}"), value, kind)
    }

    /// [`Self::value`] with a name and a key of its own.
    pub(super) fn value_named(
        &self,
        ui: &mut egui::Ui,
        (name, key): (&str, &str),
        value: &mut StepValue,
        kind: (FieldUnit, &str),
    ) -> bool {
        ui.label(name);
        self.field(ui, key, value, kind)
    }

    /// The field of `value`, the end of a row.
    pub(super) fn field(
        &self,
        ui: &mut egui::Ui,
        key: &str,
        value: &mut StepValue,
        (field_unit, unit): (FieldUnit, &str),
    ) -> bool {
        let scale = match field_unit {
            FieldUnit::Length => self.factor,
            FieldUnit::Plain => 1.0,
        };
        let input = ui
            .horizontal(|ui| {
                let key = format!("{}.{key}", self.key);
                let (shown, expression) = (value.value / scale, value.expression.as_deref());
                let input = typed_number(ui, &key, shown, expression, FIELD_WIDTH, field_unit);
                ui.weak(unit);
                input
            })
            .inner;
        ui.end_row();
        let Some(input) = input else {
            return false;
        };
        *value = Self::taken(&input, scale);
        true
    }

    /// A row with a tick; true once it was changed.
    fn tick(ui: &mut egui::Ui, label: LabelId, tip: Option<HelpId>, is_on: &mut bool) -> bool {
        ui.label("");
        let tick = ui.checkbox(is_on, text_src::label(label));
        let is_changed = tick.changed();
        if let Some(tip) = tip {
            tick.help(tip);
        }
        ui.end_row();
        is_changed
    }

    /// The rows of a place; true once a coordinate was typed.
    fn place(&self, ui: &mut egui::Ui, label: LabelId, at: &mut Placed) -> bool {
        ui.label(text_src::label(label));
        let key = format!("{}.{label:?}", self.key);
        let typed = ui
            .horizontal(|ui| {
                let place = at.position / self.factor;
                placed_fields(ui, &key, place, at, self.unit, typed_number)
            })
            .inner;
        ui.end_row();
        let Some((axis, input)) = typed else {
            return false;
        };
        at.position[axis] = input.value() * self.factor;
        at.expressions[axis] = input.expression().map(str::to_string);
        true
    }

    /// The row of a direction: X, Y, Z, or its components; true once it was changed.
    fn direction(&self, ui: &mut egui::Ui, label: LabelId, direction: &mut DVec3) -> bool {
        let before = *direction;
        ui.label(text_src::label(label));
        ui.horizontal(|ui| {
            for (i, name) in ["X", "Y", "Z"].iter().enumerate() {
                let is_it = *direction == DVec3::AXES[i];
                if ui.selectable_label(is_it, *name).clicked() {
                    *direction = DVec3::AXES[i];
                }
            }
            for i in 0..3 {
                let key = format!("{}.{label:?}.{i}", self.key);
                let kind = FieldUnit::Plain;
                if let Some(input) =
                    typed_number(ui, &key, direction[i], None, DIRECTION_WIDTH, kind)
                {
                    direction[i] = input.value();
                }
            }
        });
        ui.end_row();
        if direction.try_normalize().is_none() {
            refuse(ui.ctx(), Message::new(report::steps::NO_DIRECTION));
            *direction = before;
        }
        *direction != before
    }

    /// The rows of an axis, or a plane; true once one was changed.
    pub(super) fn axis(&self, ui: &mut egui::Ui, names: [LabelId; 2], axis: &mut StepAxis) -> bool {
        let source = match &axis.reference {
            Some(name) => {
                Some((Message::new(labels::step_tree::FROM_REFERENCE).with("name", name)).resolve())
            }
            None => (axis.edge.is_some())
                .then(|| text_src::label(labels::replicate::AXIS_FROM_PICKED_EDGE).to_string()),
        };
        if let Some(source) = source {
            ui.label("");
            ui.weak(source);
            ui.end_row();
            return false;
        }
        let is_turned = self.direction(ui, names[0], &mut axis.direction);
        self.place(ui, names[1], &mut axis.at) || is_turned
    }

    /// The rows of a turn: all the way round, or the angle from one to the next; true once
    /// one was changed.
    fn turn(
        &self,
        ui: &mut egui::Ui,
        between: LabelId,
        angle: &mut Option<StepValue>,
        full_angle_deg: f64,
    ) -> bool {
        let mut is_full = angle.is_none();
        let (label, tip) = (
            labels::replicate::FULL_ROTATION,
            help::replicate::FULL_ROTATION,
        );
        if Self::tick(ui, label, Some(tip), &mut is_full) {
            *angle = (!is_full).then(|| StepValue::number(full_angle_deg));
            return true;
        }
        angle.as_mut().is_some_and(|angle| {
            let tip = Some(help::replicate::ANGLE_BETWEEN);
            self.value(ui, between, tip, angle, (FieldUnit::Plain, "°"))
        })
    }

    /// The rows of `build`, in a grid of two columns; `build` with what was changed.
    pub(super) fn show(&self, ui: &mut egui::Ui, build: &Build) -> Option<Build> {
        let mut new = build.clone();
        let plain = (FieldUnit::Plain, "");
        let axis_names = [labels::replicate::AXIS, labels::replicate::AXIS_THROUGH];
        let plane_names = [
            labels::replicate::PLANE_NORMAL,
            labels::replicate::PLANE_THROUGH,
        ];
        let is_changed = match &mut new {
            Build::Revolve {
                axis,
                segments,
                angle,
                cells,
                ..
            } => {
                let mut is_changed = self.axis(ui, axis_names, axis);
                let tip = Some(help::revolve::SEGMENTS);
                is_changed |= self.value(ui, labels::revolve::SEGMENTS, tip, segments, plain);
                let each = 360.0 / segments.value.round().max(1.0);
                let between = labels::revolve::ANGLE_BETWEEN_SEGMENTS;
                is_changed |= self.turn(ui, between, angle, each);
                let tip = Some(help::revolve::CELLS_PER_SEGMENT);
                self.value(ui, labels::revolve::CELLS_PER_SEGMENT, tip, cells, plain) || is_changed
            }
            Build::Pattern { picked, kind, .. } => self.pattern(ui, picked, kind),
            Build::Subdivide {
                from,
                cuts,
                fraction,
                ..
            } => {
                let is_changed = self.value(ui, labels::subdivide::CUTS, None, cuts, plain);
                if cuts.value.round() > 1.0 {
                    ui.label("");
                    ui.weak(text_src::label(labels::subdivide::EVENLY_SPREAD));
                    ui.end_row();
                    is_changed
                } else {
                    let label = labels::step_tree::CUT_AT;
                    let of = Message::new(labels::step_tree::FROM_POINT)
                        .with("point", point_label(*from, None))
                        .resolve();
                    self.value(ui, label, None, fraction, (FieldUnit::Plain, &of)) || is_changed
                }
            }
            Build::Split { plane, name, pair } => {
                let is_changed = self.axis(ui, plane_names, plane);
                self.pair(ui, name, pair) || is_changed
            }
            Build::Template {
                kind, sizes, at, ..
            } => {
                let mut is_changed = false;
                for (value, label) in template_sizes(*kind) {
                    let place = TEMPLATE_SIZES.iter().position(|known| *known == value);
                    let size = &mut sizes[place.expect("each has a place")];
                    let kind = match value {
                        TemplateValue::Angle => (FieldUnit::Plain, "°"),
                        value if value.is_length() => (FieldUnit::Length, self.unit),
                        _ => plain,
                    };
                    is_changed |= self.value(ui, label, None, size, kind);
                }
                self.place(ui, labels::templates::INSERT_AT, at) || is_changed
            }
            Build::Join { .. } => {
                ui.label(build_text(build).resolve());
                ui.end_row();
                false
            }
            Build::Merge { picked, into } => self.merge(ui, picked, into),
        };
        is_changed.then_some(new)
    }

    fn pattern(&self, ui: &mut egui::Ui, picked: &[Part], kind: &mut PatternKind) -> bool {
        let plain = (FieldUnit::Plain, "");
        match kind {
            PatternKind::Mirror {
                plane,
                removes_original,
            } => {
                let names = [
                    labels::replicate::PLANE_NORMAL,
                    labels::replicate::PLANE_THROUGH,
                ];
                let is_changed = self.axis(ui, names, plane);
                let label = labels::replicate::REMOVE_ORIGINAL;
                Self::tick(ui, label, None, removes_original) || is_changed
            }
            PatternKind::Linear {
                direction,
                copies,
                spacing,
            } => {
                let mut is_changed = self.direction(ui, labels::replicate::DIRECTION, direction);
                is_changed |= self.value(ui, labels::replicate::COPIES, None, copies, plain);
                let mut is_one_apart = spacing.is_none();
                let tip = Some(help::replicate::ONE_INSTANCE);
                let label = labels::replicate::ONE_INSTANCE_APART;
                if Self::tick(ui, label, tip, &mut is_one_apart) {
                    *spacing = (!is_one_apart).then(|| {
                        let points = (picked.iter())
                            .flat_map(|part| points_of_part(self.model, *part))
                            .collect();
                        StepValue::number(extent_along(self.model, &points, *direction))
                    });
                    return true;
                }
                if let Some(spacing) = spacing {
                    let kind = (FieldUnit::Length, self.unit);
                    is_changed |= self.value(ui, labels::replicate::SPACING, None, spacing, kind);
                }
                is_changed
            }
            PatternKind::Polar {
                axis,
                copies,
                angle,
            } => {
                let names = [labels::replicate::AXIS, labels::replicate::AXIS_THROUGH];
                let mut is_changed = self.axis(ui, names, axis);
                is_changed |= self.value(ui, labels::replicate::COPIES, None, copies, plain);
                let each = full_circle_angle(copies.value.round().max(1.0) as u32).to_degrees();
                let between = labels::replicate::ANGLE_BETWEEN_COPIES;
                self.turn(ui, between, angle, each) || is_changed
            }
        }
    }

    /// The name and the kind of the patch pair of a split.
    fn pair(&self, ui: &mut egui::Ui, name: &mut String, pair: &mut PairKind) -> bool {
        ui.label(text_src::label(labels::split::PATCHES));
        let key = format!("{}.name", self.key);
        let (_, typed) = typed_text(ui, &key, name, FIELD_WIDTH * 2.0, false, "");
        ui.end_row();
        let mut is_changed = false;
        if let Some(typed) = typed {
            match region_name_problem(&typed) {
                Some(problem) => refuse(ui.ctx(), problem),
                None => {
                    *name = typed;
                    is_changed = true;
                }
            }
        }
        ui.label(text_src::label(labels::split::INTERFACE));
        let before = *pair;
        egui::ComboBox::from_id_salt((&self.key, "pair"))
            .selected_text(pair.label())
            .show_ui(ui, |ui| {
                for kind in PairKind::ALL {
                    ui.selectable_value(pair, kind, kind.label())
                        .help(kind.hint_id());
                }
            });
        ui.end_row();
        is_changed || *pair != before
    }

    /// What points are merged into.
    fn merge(&self, ui: &mut egui::Ui, picked: &[Part], into: &mut MergeInto) -> bool {
        let points: Vec<VertexId> = (picked.iter())
            .filter_map(|part| match part {
                Part::Point(id) => Some(*id),
                _ => None,
            })
            .collect();
        let names = [
            labels::replicate::INTO_ONE_OF_THEM_WHERE,
            labels::replicate::INTO_ONE_IN_THEIR_MIDDLE,
            labels::replicate::INTO_ONE_AT_POSITION,
            labels::replicate::ONLY_THOSE_CLOSER_THAN,
        ];
        let now = match into {
            MergeInto::Point(_) => 0,
            MergeInto::Middle => 1,
            MergeInto::At(_) => 2,
            MergeInto::Closer(_) => 3,
        };
        let mut how = now;
        ui.label(text_src::label(labels::step_tree::INTO));
        egui::ComboBox::from_id_salt((&self.key, "into"))
            .selected_text(text_src::label(names[now]))
            .show_ui(ui, |ui| {
                for (i, name) in names.into_iter().enumerate() {
                    ui.selectable_value(&mut how, i, text_src::label(name));
                }
            });
        ui.end_row();
        if how != now {
            let first = points.first().copied();
            let at = |id: VertexId| self.model.vertex(id).map(|v| v.world_position);
            *into = match how {
                0 => first.map_or(MergeInto::Middle, MergeInto::Point),
                1 => MergeInto::Middle,
                2 => MergeInto::At(placed(
                    points.iter().find_map(|id| at(*id)).unwrap_or_default(),
                )),
                _ => MergeInto::Closer(StepValue::number(self.factor)),
            };
            return true;
        }
        match into {
            MergeInto::Point(kept) => {
                let before = *kept;
                ui.label("");
                egui::ComboBox::from_id_salt((&self.key, "kept"))
                    .selected_text(point_label(*kept, None))
                    .show_ui(ui, |ui| {
                        for id in points {
                            ui.selectable_value(kept, id, point_label(id, None));
                        }
                    });
                ui.end_row();
                *kept != before
            }
            MergeInto::Middle => false,
            MergeInto::At(at) => self.place(ui, labels::element::POSITION, at),
            MergeInto::Closer(distance) => {
                let kind = (FieldUnit::Length, self.unit);
                self.value(ui, labels::step_tree::DISTANCE, None, distance, kind)
            }
        }
    }
}

impl ViewportApp {
    /// Cuts the edge from `a` to `b` as a step: `cuts` times evenly, or once at `fraction`.
    /// False if there is no such edge or it cannot be cut.
    pub(super) fn take_subdivision(
        &mut self,
        (a, b): (VertexId, VertexId),
        cuts: u32,
        fraction: f64,
    ) -> bool {
        let model = self.document.as_ref().map(|document| &document.model);
        let Some(edge) = model.and_then(|model| model.find_line_between(a, b)) else {
            self.messages
                .notices
                .post(Severity::Note, Message::new(report::replicate::EDGE_GONE));
            return false;
        };
        self.take_step(StepAction::Build(Box::new(Build::Subdivide {
            edge,
            from: a,
            cuts: StepValue::number(f64::from(cuts)),
            fraction: StepValue::number(fraction),
        })))
    }
}
