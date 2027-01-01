//! The Relations window: adding for the picks, locking them, and the lists of the relations
//! and locks there are.

use super::{
    Glyph, RelationButton, UNMET_COLOUR, flip_hint_id, followers_state, freedom_summary, icon_size,
    paint_icon, relation_kind_buttons, value_name, value_unit_text,
};
use crate::app::ViewportApp;
use crate::app::step_relations::lock_ticks;
use crate::app::tool_dialog::field_text;
use crate::editing::relations::{describe, locked_element_text};
use crate::ui::help::HelpHover;
use crate::ui::widgets::{button_if, remark};
use mesh_model::relations::freedom::Freedom;
use mesh_model::{BlockMeshModel, LockAxes, LockedElement, Relation};
use text_src::{LabelId, Message, help, labels, report, status};

/// The Relations window's own state.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct RelationsWindow {
    /// The relation picked in the list, lit in the view.
    pub(in crate::app) lit: Option<usize>,
    /// The value being typed for a fixed length or radius: the relation and the text.
    pub(super) value_edit: Option<(usize, String)>,
    /// The axes the window's Lock button applies to the picked elements.
    lock_draft: LockAxes,
}

/// What was clicked in the Relations window.
#[derive(Clone, Debug, PartialEq)]
enum WindowChoice {
    Add(RelationButton),
    Light(usize),
    Select(usize),
    Remove(usize),
    Swap(usize),
    Flip(usize),
    Solve(usize),
    /// Give the relation at an index the value typed: a number or an expression.
    SetTyped(usize, String),
    LockInPlace,
    LockDraft,
    Unlock,
    UnlockOne(LockedElement),
    Anchor,
    Release,
}

/// What the lists of the window read.
struct Listed<'a> {
    model: &'a BlockMeshModel,
    /// Whether each relation holds.
    met: &'a [bool],
    freedom: &'a Freedom,
    /// Metres per unit shown, and its name.
    factor: f64,
    unit: String,
}

impl ViewportApp {
    /// Mesh > Relations > Relations and locks…: opens the window, or closes it.
    pub(in crate::app) fn toggle_relations_window(&mut self) {
        self.relations.window = match self.relations.window.take() {
            Some(_) => None,
            None => {
                let draft = self
                    .picked_lockables()
                    .first()
                    .and_then(|element| {
                        let model = &self.document.as_ref()?.model;
                        model.settings().locks.get(element).copied()
                    })
                    .unwrap_or(LockAxes::IN_PLACE);
                Some(RelationsWindow {
                    lock_draft: draft,
                    ..RelationsWindow::default()
                })
            }
        };
    }

    /// The Relations window: adding for the picks, locking, and the list of what there is.
    pub(in crate::app) fn show_relations_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let (factor, unit) = (self.metres_per_unit(), self.unit_label());
        let kinds = self.applicable_relation_buttons();
        let n_lockable = self.picked_lockables().len();
        let has_points = !self.picked_relation_elements().0.is_empty();
        let (Some(window), Some(document)) = (&mut self.relations.window, &self.document) else {
            return;
        };
        let listed = Listed {
            model: &document.model,
            met: &self.relations.met,
            freedom: &self.relations.freedom,
            factor,
            unit,
        };
        let mut choice = None;
        let mut is_open = true;
        crate::app::side_panel::Dialog::new(
            "relations_window",
            text_src::label(labels::relations::RELATIONS_AND_LOCKS),
            text_src::help::relations::WINDOW,
        )
        .show(ctx, dock, &mut is_open, |ui| {
            ui.heading(text_src::label(labels::relations::ADD_FOR_PICKS));
            let greyed_out = labels::relations::GREYED_OUT_UNTIL_PICKS_FIT;
            remark(ui, text_src::label(greyed_out));
            if let Some(kind) = relation_kind_buttons(ui, "relations_window", &kinds) {
                choice = Some(WindowChoice::Add(kind));
            }
            ui.separator();
            show_locking(ui, window, n_lockable, &mut choice);
            show_anchoring(ui, listed.model, has_points, &mut choice);
            ui.separator();
            show_relation_list(ui, window, &listed, &mut choice);
            ui.separator();
            show_lock_list(ui, listed.model, &mut choice);
        });
        if !is_open {
            self.relations.window = None;
        }
        if let Some(choice) = choice {
            self.carry_out_choice(choice);
        }
    }

    /// Does what was clicked in the window.
    fn carry_out_choice(&mut self, choice: WindowChoice) {
        match choice {
            WindowChoice::Add(button) => self.add_relation_button(button),
            WindowChoice::Light(index) => {
                if let Some(window) = &mut self.relations.window {
                    window.lit = (window.lit != Some(index)).then_some(index);
                }
            }
            WindowChoice::Select(index) => self.select_relation_elements(index),
            WindowChoice::Remove(index) => self.remove_relation(index),
            WindowChoice::Swap(index) => self.swap_relation(index),
            WindowChoice::Flip(index) => self.flip_relation(index),
            WindowChoice::Solve(index) => self.solve_relation(index),
            WindowChoice::SetTyped(index, text) => {
                if let Some(window) = &mut self.relations.window {
                    window.value_edit = None;
                }
                self.set_typed_relation(index, &text);
            }
            WindowChoice::LockInPlace => self.lock_picked_in_place(),
            WindowChoice::LockDraft => {
                let draft = self.relations.window.as_ref().map(|w| w.lock_draft);
                self.lock_picked(draft);
            }
            WindowChoice::Unlock => self.unlock_picked(),
            WindowChoice::Anchor => self.anchor_picked(true),
            WindowChoice::Release => self.anchor_picked(false),
            WindowChoice::UnlockOne(element) => {
                let label = Message::new(status::step::UNLOCK);
                self.take_lock(label, &[element], LockAxes::default());
            }
        }
    }
}

/// The rows that lock the `n_lockable` picked elements: with the ticked axes, or in place.
fn show_locking(
    ui: &mut egui::Ui,
    window: &mut RelationsWindow,
    n_lockable: usize,
    choice: &mut Option<WindowChoice>,
) {
    ui.heading(text_src::label(labels::relations::LOCK_PICKS));
    let elements = Message::new(report::count::ELEMENTS).with("n", n_lockable);
    let picked = Message::new(status::window::relations::LOCK_PICKED);
    remark(ui, picked.with_text("elements", elements).resolve());
    let has_picks = n_lockable > 0;
    ui.horizontal_wrapped(|ui| {
        lock_ticks(ui, &mut window.lock_draft);
        ui.separator();
        if button_if(ui, has_picks, labels::relations::LOCK_AS_TICKED).clicked() {
            *choice = Some(WindowChoice::LockDraft);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if button_if(ui, has_picks, labels::common::LOCK_IN_PLACE).clicked() {
            *choice = Some(WindowChoice::LockInPlace);
        }
        if button_if(ui, has_picks, labels::common::UNLOCK).clicked() {
            *choice = Some(WindowChoice::Unlock);
        }
    });
}

/// The row that anchors the picked points or releases them, with how many are anchored.
fn show_anchoring(
    ui: &mut egui::Ui,
    model: &BlockMeshModel,
    has_points: bool,
    choice: &mut Option<WindowChoice>,
) {
    ui.horizontal_wrapped(|ui| {
        if button_if(ui, has_points, labels::relations::ANCHOR_POINTS)
            .help(help::relations::ANCHOR_POINTS)
            .clicked()
        {
            *choice = Some(WindowChoice::Anchor);
        }
        if button_if(ui, has_points, labels::relations::RELEASE_ANCHORS).clicked() {
            *choice = Some(WindowChoice::Release);
        }
        let points = Message::new(report::count::POINTS).with("n", model.iter_anchored().count());
        let anchored = Message::new(status::window::relations::ANCHORED);
        ui.label(anchored.with_text("points", points).resolve());
    });
}

/// The list of the relations, with how far they pin the geometry down.
fn show_relation_list(
    ui: &mut egui::Ui,
    window: &mut RelationsWindow,
    listed: &Listed,
    choice: &mut Option<WindowChoice>,
) {
    let relations = &listed.model.settings().relations;
    ui.heading(
        Message::new(status::window::relations::RELATIONS_HEADING)
            .with("n", relations.len())
            .resolve(),
    );
    if relations.is_empty() {
        ui.label(egui::RichText::new(text_src::label(labels::relations::NONE_YET)).weak());
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(freedom_summary(listed.freedom));
        let n_redundant = listed.freedom.n_redundant();
        if n_redundant > 0 {
            let relations = Message::new(report::count::RELATIONS).with("n", n_redundant);
            let over_defined = Message::new(status::window::relations::OVER_DEFINED)
                .with_text("relations", relations);
            ui.colored_label(UNMET_COLOUR, over_defined.resolve());
        }
    })
    .response
    .help(help::relations::FREEDOM);
    egui::ScrollArea::vertical()
        .id_salt("relation_list")
        .max_height(260.0)
        .show(ui, |ui| {
            for (index, relation) in relations.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    show_relation(ui, (index, relation), window.lit, listed, choice);
                });
                if relation.kind.has_value() {
                    ui.horizontal_wrapped(|ui| {
                        show_relation_value(ui, (index, relation), window, listed, choice);
                    });
                }
            }
        });
}

/// A relation's row: its badge, what it says, how it stands and what can be done with it.
fn show_relation(
    ui: &mut egui::Ui,
    (index, relation): (usize, &Relation),
    lit: Option<usize>,
    listed: &Listed,
    choice: &mut Option<WindowChoice>,
) {
    // The badge it shows in the view, so the two can be matched.
    let glyph = Glyph::Relation(relation.kind);
    let (place, _) = ui.allocate_exact_size(icon_size(ui, Some(glyph)), egui::Sense::hover());
    paint_icon(ui.painter(), place, glyph, true);
    let text = describe(relation, listed.model);
    if ui.selectable_label(lit == Some(index), text).clicked() {
        *choice = Some(WindowChoice::Light(index));
    }
    let is_redundant = listed.freedom.redundant.get(index).copied();
    if is_redundant.unwrap_or(false) {
        let over_defined = text_src::label(labels::relations::OVER_DEFINED);
        ui.colored_label(UNMET_COLOUR, over_defined)
            .help(help::relations::OVER_DEFINED);
    } else if let Some(state) = followers_state(relation, listed.freedom) {
        remark(ui, state).help(help::relations::FOLLOWERS_FREE);
    }
    let button = |ui: &mut egui::Ui, name: LabelId| ui.small_button(text_src::label(name));
    if listed.met.get(index).copied().unwrap_or(true) {
        remark(ui, text_src::label(labels::relations::MET));
    } else {
        ui.colored_label(UNMET_COLOUR, text_src::label(labels::relations::NOT_MET));
        if button(ui, labels::relations::SOLVE).clicked() {
            *choice = Some(WindowChoice::Solve(index));
        }
    }
    if button(ui, labels::relations::SELECT).clicked() {
        *choice = Some(WindowChoice::Select(index));
    }
    if relation.swapped().is_some()
        && button(ui, labels::relations::SWAP)
            .help(help::relations::SWAP)
            .clicked()
    {
        *choice = Some(WindowChoice::Swap(index));
    }
    if relation.can_flip()
        && button(ui, labels::common::FLIP)
            .help(flip_hint_id(relation))
            .clicked()
    {
        *choice = Some(WindowChoice::Flip(index));
    }
    if button(ui, labels::common::REMOVE).clicked() {
        *choice = Some(WindowChoice::Remove(index));
    }
}

/// The row below a relation that holds a value: the value, to be typed anew. Angles are in
/// degrees, lengths and areas in the unit shown, ratios as they are.
fn show_relation_value(
    ui: &mut egui::Ui,
    (index, relation): (usize, &Relation),
    window: &mut RelationsWindow,
    listed: &Listed,
    choice: &mut Option<WindowChoice>,
) {
    ui.add_space(16.0);
    ui.label(value_name(relation.kind));
    let value_unit = relation.kind.value_unit();
    let mut text = match &window.value_edit {
        Some((i, text)) if *i == index => text.clone(),
        _ => (relation.expression.clone())
            .unwrap_or_else(|| field_text(value_unit.shown(relation.value, listed.factor))),
    };
    let mut field = egui::TextEdit::singleline(&mut text).desired_width(90.0);
    if relation.expression.is_some() {
        field = field.text_color(ui.visuals().hyperlink_color);
    }
    let response = ui.add(field);
    ui.label(value_unit_text(value_unit, &listed.unit));
    if response.changed() {
        window.value_edit = Some((index, text.clone()));
    }
    let is_entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let set = ui.small_button(text_src::label(labels::common::SET));
    if set.clicked() || is_entered {
        *choice = Some(WindowChoice::SetTyped(index, text));
    }
}

/// The list of the locks, each with a button that takes it away.
fn show_lock_list(ui: &mut egui::Ui, model: &BlockMeshModel, choice: &mut Option<WindowChoice>) {
    let locks = &model.settings().locks;
    ui.heading(
        Message::new(status::window::relations::LOCKS_HEADING)
            .with("n", locks.len())
            .resolve(),
    );
    for (element, axes) in locks {
        ui.horizontal_wrapped(|ui| {
            let row = if axes.is_in_place() {
                Message::new(status::window::relations::LOCK_ROW_IN_PLACE)
            } else {
                Message::new(status::window::relations::LOCK_ROW).with("axes", axes.text())
            };
            let element_text = locked_element_text(*element, model);
            ui.label(row.with("element", element_text).resolve());
            let unlock = text_src::label(labels::common::UNLOCK);
            if ui.small_button(unlock).clicked() {
                *choice = Some(WindowChoice::UnlockOne(*element));
            }
        });
    }
}
