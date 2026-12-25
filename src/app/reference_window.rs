//! The Reference geometry dialog: a plane or an axis made from what is picked.
//!
//! The dialog reads the picks every frame, so things can be picked while it is open. It
//! lists the ways the picks allow ([`plane_methods`], [`axis_methods`]), the likeliest
//! first, shows the result in the view, and Create adds it as one undo step and picks it.

use glam::DVec3;
use mesh_model::{Reference, new_reference_name};

use super::ViewportApp;
use super::reference_view::drawn_corners;
use crate::editing::patches::faces_of_keys;
use crate::editing::references::{
    AxisMethod, Picks, PlaneMethod, axis_from, axis_methods, command_to_add_reference, picks_of,
    plane_from, plane_methods,
};
use crate::editing::step_marks::{Mark, ReferenceStep, ReferenceWay};
use crate::editing::steps::{Part, StepValue};
use crate::selection::ElementKind;
use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use crate::viewport::camera::CameraState;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;
use text_src::{LabelId, Message, help, labels, report, status};

/// The Reference geometry dialog's state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ReferenceWindow {
    /// A plane (else an axis).
    pub(super) is_plane: bool,
    /// The plane method chosen (its value comes from the fields below); `None`: the
    /// likeliest the picks allow.
    pub(super) plane_method: Option<PlaneMethod>,
    /// The axis method chosen; `None`: the likeliest.
    pub(super) axis_method: Option<AxisMethod>,
    /// The offset distance (metres).
    pub(super) offset: f64,
    /// The angle about the line (degrees).
    pub(super) angle_deg: f64,
    /// Turn the result round.
    pub(super) is_flipped: bool,
    /// The name to give it.
    pub(super) name: String,
    /// True once the name was typed: switching between plane and axis keeps it then.
    pub(super) is_name_typed: bool,
}

/// The label of a plane method.
pub(super) fn plane_label(method: PlaneMethod) -> LabelId {
    match method {
        PlaneMethod::Offset(_) => labels::references::OFFSET,
        PlaneMethod::ParallelThroughPoint => labels::references::PARALLEL_THROUGH_POINT,
        PlaneMethod::AtAngle(_) => labels::references::AT_ANGLE,
        PlaneMethod::ThreePoints => labels::references::THREE_POINTS,
        PlaneMethod::LineAndPoint => labels::references::LINE_AND_POINT,
        PlaneMethod::MidPlane => labels::references::MID_PLANE,
        PlaneMethod::NormalToLine => labels::references::NORMAL_TO_LINE,
        PlaneMethod::World(0) => labels::references::WORLD_YZ,
        PlaneMethod::World(1) => labels::references::WORLD_ZX,
        PlaneMethod::World(_) => labels::references::WORLD_XY,
    }
}

/// The label of an axis method.
pub(super) fn axis_label(method: AxisMethod) -> LabelId {
    match method {
        AxisMethod::AlongLine => labels::references::ALONG_LINE,
        AxisMethod::TwoPoints => labels::references::TWO_POINTS,
        AxisMethod::TwoPlanes => labels::references::TWO_PLANES,
        AxisMethod::NormalThroughPoint => labels::references::NORMAL_THROUGH_POINT,
        AxisMethod::ArcAxis => labels::references::ARC_AXIS,
        AxisMethod::World(0) => labels::references::WORLD_X,
        AxisMethod::World(1) => labels::references::WORLD_Y,
        AxisMethod::World(_) => labels::references::WORLD_Z,
    }
}

/// True if two plane methods are the same way (their values aside).
pub(super) fn same_plane_way(a: PlaneMethod, b: PlaneMethod) -> bool {
    match (a, b) {
        (PlaneMethod::World(i), PlaneMethod::World(j)) => i == j,
        _ => std::mem::discriminant(&a) == std::mem::discriminant(&b),
    }
}

impl ReferenceWindow {
    /// The chosen plane method with the dialog's values, among `methods` (else the first).
    fn plane_method_in(&self, methods: &[PlaneMethod]) -> Option<PlaneMethod> {
        let chosen = methods
            .iter()
            .copied()
            .find(|m| self.plane_method.is_some_and(|c| same_plane_way(*m, c)))
            .or_else(|| methods.first().copied())?;
        Some(match chosen {
            PlaneMethod::Offset(_) => PlaneMethod::Offset(self.offset),
            PlaneMethod::AtAngle(_) => PlaneMethod::AtAngle(self.angle_deg.to_radians()),
            other => other,
        })
    }

    /// The chosen axis method among `methods` (else the first).
    fn axis_method_in(&self, methods: &[AxisMethod]) -> Option<AxisMethod> {
        methods
            .iter()
            .copied()
            .find(|m| Some(*m) == self.axis_method)
            .or_else(|| methods.first().copied())
    }
}

impl ViewportApp {
    /// What is picked, as geometry for the constructions, and how many points, edges,
    /// faces and references that is.
    pub(super) fn reference_picks(&self) -> (Picks, [usize; 4]) {
        let Some(document) = &self.document else {
            return (Picks::default(), [0; 4]);
        };
        let (parts, references) = self.picks_for_reference();
        let count = |is_it: fn(&Part) -> bool| parts.iter().filter(|part| is_it(part)).count();
        let counts = [
            count(|part| matches!(part, Part::Point(_))),
            count(|part| matches!(part, Part::Line(_))),
            count(|part| matches!(part, Part::Face(_))),
            references.len(),
        ];
        (picks_of(&document.model, &parts, &references), counts)
    }

    /// The picked points, edges and faces in the order they were picked, and the picked
    /// references.
    fn picks_for_reference(&self) -> (Vec<Part>, Vec<String>) {
        let Some(document) = &self.document else {
            return (Vec::new(), Vec::new());
        };
        let model = &document.model;
        let in_order = self.selection.in_pick_order(&[
            ElementKind::Point,
            ElementKind::Line,
            ElementKind::Face,
        ]);
        let parts = (in_order.iter())
            .filter_map(|(kind, key)| match (kind, key.as_slice()) {
                (ElementKind::Point, [p]) => Some(Part::Point(*p)),
                (ElementKind::Line, [a, b]) => model.find_line_between(*a, *b).map(Part::Line),
                (ElementKind::Face, _) => faces_of_keys(model, std::slice::from_ref(key))
                    .first()
                    .map(|(id, _)| Part::Face(*id)),
                _ => None,
            })
            .collect();
        let references = (model.settings().references.iter())
            .filter(|reference| self.selection.references().contains(&reference.name))
            .map(|reference| reference.name.clone())
            .collect();
        (parts, references)
    }

    /// What the dialog describes, as a step.
    fn reference_step(&self, window: &ReferenceWindow) -> Option<ReferenceStep> {
        let model = &self.document.as_ref()?.model;
        let (parts, references) = self.picks_for_reference();
        let picks = picks_of(model, &parts, &references);
        let (way, value) = if window.is_plane {
            let method = window.plane_method_in(&plane_methods(&picks, 0.0, 0.0))?;
            let value = match method {
                PlaneMethod::Offset(_) => window.offset,
                PlaneMethod::AtAngle(_) => window.angle_deg,
                _ => 0.0,
            };
            (ReferenceWay::Plane(method), value)
        } else {
            let method = window.axis_method_in(&axis_methods(&picks))?;
            (ReferenceWay::Axis(method), 0.0)
        };
        let step = ReferenceStep {
            name: window.name.clone(),
            way,
            value: StepValue::number(value),
            is_flipped: window.is_flipped,
            parts,
            references,
        };
        Some(step.trimmed(model))
    }

    /// Mesh > Reference geometry: opens the dialog for a plane.
    pub(super) fn open_reference_window(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let name = new_reference_name(&document.model.settings().references, true);
        let size = self
            .scene
            .bounds()
            .map_or(1.0, |(min, max)| (max - min).length().max(1e-6));
        self.close_tool_windows();
        self.reference_window = Some(ReferenceWindow {
            is_plane: true,
            plane_method: None,
            axis_method: None,
            offset: crate::editing::create::tidy_length(size * 0.1),
            angle_deg: 45.0,
            is_flipped: false,
            name,
            is_name_typed: false,
        });
    }

    /// The reference the dialog would make now, if the picks make one.
    pub(super) fn reference_of(&self, window: &ReferenceWindow) -> Option<Reference> {
        let (picks, _) = self.reference_picks();
        if window.is_plane {
            let method = window.plane_method_in(&plane_methods(&picks, 0.0, 0.0))?;
            let (origin, normal) = plane_from(method, &picks, window.is_flipped)?;
            Reference::plane(window.name.clone(), origin, normal)
        } else {
            let method = window.axis_method_in(&axis_methods(&picks))?;
            let (origin, direction) = axis_from(method, &picks, window.is_flipped)?;
            Reference::axis(window.name.clone(), origin, direction)
        }
    }

    /// The Reference geometry dialog: plane or axis, the way, its value, flip, name,
    /// Create and Cancel.
    pub(super) fn show_reference_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let (Some(mut window), Some(document)) = (self.reference_window.clone(), &self.document)
        else {
            return;
        };
        let existing = document.model.settings().references.clone();
        let (picks, counts) = self.reference_picks();
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let result = self.reference_of(&window);
        let is_name_taken = existing.iter().any(|r| r.name == window.name);
        let is_name_valid = dialects::openfoam14::is_valid_word(&window.name);
        let (mut is_open, mut is_created, mut is_cancelled) = (true, false, false);
        super::side_panel::dialog_frame(
            ctx,
            dock,
            text_src::label(labels::tools::REFERENCE_GEOMETRY),
            egui::Id::new("reference_window"),
            &mut is_open,
            egui::Align2::RIGHT_BOTTOM,
            |ui| {
                crate::ui::help::window_area(ui, help::references::WINDOW);
                ui.horizontal(|ui| {
                    let before = window.is_plane;
                    ui.selectable_value(
                        &mut window.is_plane,
                        true,
                        text_src::label(labels::references::PLANE),
                    )
                    .help(help::references::KIND);
                    ui.selectable_value(
                        &mut window.is_plane,
                        false,
                        text_src::label(labels::references::AXIS),
                    )
                    .help(help::references::KIND);
                    if window.is_plane != before && !window.is_name_typed {
                        window.name = new_reference_name(&existing, window.is_plane);
                    }
                });
                let parts: Vec<_> = [
                    report::count::POINTS,
                    report::count::EDGES,
                    report::count::FACES,
                    report::count::REFERENCES,
                ]
                .into_iter()
                .zip(counts)
                .filter(|(_, n)| *n > 0)
                .map(|(id, n)| Message::new(id).with("n", n))
                .collect();
                let summary = match text_src::joined(parts, report::common::LIST_COMMA) {
                    Some(parts) => Message::new(labels::references::PICKED)
                        .with_text("parts", parts)
                        .resolve(),
                    None => text_src::label(labels::references::NOTHING_PICKED).to_string(),
                };
                ui.label(egui::RichText::new(summary).small().weak());
                ui.separator();
                ui.label(text_src::label(labels::references::MADE_BY))
                    .help(help::references::METHOD);
                if window.is_plane {
                    let methods = plane_methods(&picks, 0.0, 0.0);
                    let chosen = window.plane_method_in(&methods);
                    for method in &methods {
                        let is_chosen = chosen.is_some_and(|c| same_plane_way(c, *method));
                        if ui
                            .radio(is_chosen, text_src::label(plane_label(*method)))
                            .clicked()
                        {
                            window.plane_method = Some(*method);
                        }
                    }
                    match chosen {
                        Some(PlaneMethod::Offset(_)) => {
                            ui.horizontal(|ui| {
                                ui.label(text_src::label(labels::references::DISTANCE));
                                let mut shown = window.offset / factor;
                                if ui
                                    .add(
                                        NumberField::new(&mut shown)
                                            .speed(0.01)
                                            .max_decimals(6)
                                            .suffix(format!(" {unit}"))
                                            .length(),
                                    )
                                    .changed()
                                {
                                    window.offset = shown * factor;
                                }
                            });
                        }
                        Some(PlaneMethod::AtAngle(_)) => {
                            ui.horizontal(|ui| {
                                ui.label(text_src::label(labels::common::ANGLE));
                                ui.add(
                                    NumberField::new(&mut window.angle_deg)
                                        .range(-360.0..=360.0)
                                        .speed(0.5)
                                        .suffix("°"),
                                );
                            });
                        }
                        _ => {}
                    }
                } else {
                    let methods = axis_methods(&picks);
                    let chosen = window.axis_method_in(&methods);
                    for method in &methods {
                        if ui
                            .radio(
                                chosen == Some(*method),
                                text_src::label(axis_label(*method)),
                            )
                            .clicked()
                        {
                            window.axis_method = Some(*method);
                        }
                    }
                }
                ui.checkbox(
                    &mut window.is_flipped,
                    text_src::label(labels::references::FLIP),
                )
                .help(help::references::FLIP);
                ui.horizontal(|ui| {
                    ui.label(text_src::label(labels::references::NAME));
                    if ui
                        .text_edit_singleline(&mut window.name)
                        .help(help::references::NAME)
                        .changed()
                    {
                        window.is_name_typed = true;
                    }
                });
                if is_name_taken {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        text_src::label(labels::references::NAME_TAKEN),
                    );
                }
                if result.is_none() {
                    let kind = if window.is_plane {
                        labels::references::PLANE
                    } else {
                        labels::references::AXIS
                    };
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        Message::new(labels::references::NO_RESULT)
                            .with("kind", text_src::label(kind).to_lowercase())
                            .resolve(),
                    );
                }
                ui.horizontal(|ui| {
                    is_created = ui
                        .add_enabled(
                            result.is_some() && !is_name_taken && is_name_valid,
                            egui::Button::new(text_src::label(labels::references::CREATE)),
                        )
                        .clicked();
                    is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
                });
            },
        );
        if !is_open || is_cancelled {
            self.reference_window = None;
            return;
        }
        self.reference_window = Some(window.clone());
        if is_created && let Some(reference) = self.reference_of(&window) {
            if self.has_step_tree {
                return self.take_reference_window();
            }
            self.create_reference(reference);
        }
    }

    /// Create in the dialog with the step tree on: the reference as a step, picked.
    pub(super) fn take_reference_window(&mut self) {
        let Some(window) = self.reference_window.clone() else {
            return;
        };
        let label = Message::new(status::step::ADD_REFERENCE).with("name", &window.name);
        if let Some(step) = self.reference_step(&window)
            && self.take_mark(label, Mark::Reference(step))
        {
            self.reference_window = None;
            self.selection.replace_reference(&window.name);
        }
    }

    /// Adds `reference` as one undo step, picks it and closes the dialog.
    pub(super) fn create_reference(&mut self, reference: Reference) {
        let Some(document) = &self.document else {
            return;
        };
        let name = reference.name.clone();
        let command = command_to_add_reference(&document.model, reference);
        let mut selection = crate::selection::Selection::default();
        selection.replace_reference(&name);
        if self.apply_edit_selecting(
            Message::new(status::step::ADD_REFERENCE).with("name", &name),
            vec![command],
            selection,
        ) {
            self.reference_window = None;
        }
    }

    /// Draws the plane or axis the dialog would make, in the selection colour, dashed.
    pub(super) fn draw_reference_preview(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let Some(reference) = self
            .reference_window
            .as_ref()
            .and_then(|window| self.reference_of(window))
        else {
            return;
        };
        let (centre, size) = self
            .scene
            .bounds()
            .map_or((DVec3::ZERO, 1.0), |(min, max)| {
                ((min + max) / 2.0, (max - min).length().max(1e-6))
            });
        let corners: Option<Vec<egui::Pos2>> = drawn_corners(&reference, centre, size)
            .into_iter()
            .map(|at| screen_position(camera, rect, at))
            .collect();
        let Some(mut corners) = corners else {
            return;
        };
        let stroke = egui::Stroke::new(1.5, SELECTION_COLOUR);
        if reference.is_plane() {
            painter.add(egui::Shape::convex_polygon(
                corners.clone(),
                SELECTION_COLOUR.gamma_multiply(0.1),
                egui::Stroke::NONE,
            ));
            corners.push(corners[0]);
        }
        painter.extend(egui::Shape::dashed_line(&corners, stroke, 8.0, 5.0));
        // The normal or direction as an arrow from the middle.
        let middle = reference.nearest_to(centre);
        if let (Some(from), Some(to)) = (
            screen_position(camera, rect, middle),
            screen_position(camera, rect, middle + reference.direction() * size * 0.15),
        ) {
            painter.arrow(from, to - from, stroke);
        }
    }
}
