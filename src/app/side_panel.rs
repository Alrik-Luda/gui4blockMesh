//! The side panel: one scrolling column beside the view that holds the open editing dialog
//! and Relations and locks, so they no longer float over the model and each other.
//!
//! The panel sits on the information side of the view (the right, unless the controls are
//! there: Window > Controls on the right moves both), can be resized, and Window > Side
//! panel hides it. While it is hidden, or no dictionary is open, the dialogs float as
//! windows, as they did before. Every dialog draws through a [`Dialog`], which puts its
//! contents in the panel under a header with a close button, or in a window.
//!
//! Docked, one editing dialog shows at a time: opening another closes the one that was there
//! (its edits are dropped, as Cancel would). Three stay beside it until they are closed: Variables,
//! as one looks up its names and values while editing, Mesh quality, as one watches it while
//! editing, and Relations and locks below the rest.

use super::ViewportApp;
use crate::input::shortcuts::{InputAction, ReplicateKind};
use crate::selection::{BoxMode, ElementKind, MouseTool, SelectionFilter};
use crate::ui::help::HelpHover;
use text_src::{HelpId, LabelId, labels};

/// The panel's width when it first opens, in points.
const SIDE_PANEL_WIDTH: f32 = 420.0;
/// The narrowest and widest the panel can be dragged, in points.
const SIDE_PANEL_WIDTHS: std::ops::RangeInclusive<f32> = 260.0..=720.0;
/// A button of the Tool section: its text, the command it runs, and whether it is lit.
type ToolButton = (LabelId, InputAction, bool);

/// The width of the column of row names in the Tool section ("Transform:"), in points.
const TOOL_ROW_LABEL_WIDTH: f32 = 104.0;
/// How far a floating dialog sits from the edges of the window it is anchored to.
const FLOATING_MARGIN: f32 = 16.0;

/// The editing dialogs that take turns in the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DockedDialog {
    /// Replicate (mirror, linear, polar).
    Replicate,
    /// Merge points.
    Merge,
    /// Split (interface).
    Split,
    /// Non-conformal couples.
    Couples,
    /// Project edges onto geometry.
    Project,
    /// Edit patch.
    Patch,
    /// Revolve.
    Revolve,
    /// Reference geometry.
    References,
    /// Variables.
    Variables,
    /// Mesh quality.
    Quality,
    /// Geometry surfaces.
    Geometry,
    /// Templates.
    Templates,
    /// Reorder vertices.
    Reorder,
    /// New patch group.
    NewGroup,
    /// The open step of the step tree.
    Step,
}

impl DockedDialog {
    /// Every dialog, in no particular order.
    pub(super) const ALL: [DockedDialog; 15] = [
        DockedDialog::Revolve,
        DockedDialog::References,
        DockedDialog::Variables,
        DockedDialog::Quality,
        DockedDialog::Geometry,
        DockedDialog::Templates,
        DockedDialog::Reorder,
        DockedDialog::NewGroup,
        DockedDialog::Replicate,
        DockedDialog::Merge,
        DockedDialog::Split,
        DockedDialog::Couples,
        DockedDialog::Project,
        DockedDialog::Patch,
        DockedDialog::Step,
    ];

    /// True for a dialog that stays while others take turns in the panel.
    fn stays_beside(self) -> bool {
        matches!(self, DockedDialog::Variables | DockedDialog::Quality)
    }

    /// True for the dialogs of a tool, which Leave tool (`Esc`) closes and which close one
    /// another when one opens, also while floating. The others (Variables, Mesh quality, Project
    /// edges, Edit patch, Geometry, New patch group) stay until closed. Every dialog says so here,
    /// once: a new one cannot be forgotten.
    pub(super) fn is_tool(self) -> bool {
        match self {
            DockedDialog::Replicate
            | DockedDialog::Merge
            | DockedDialog::Split
            | DockedDialog::Couples
            | DockedDialog::Revolve
            | DockedDialog::References
            | DockedDialog::Templates
            | DockedDialog::Reorder
            | DockedDialog::Step => true,
            DockedDialog::Variables
            | DockedDialog::Quality
            | DockedDialog::Project
            | DockedDialog::Patch
            | DockedDialog::Geometry
            | DockedDialog::NewGroup => false,
        }
    }
}

/// A dialog of the side panel: docked, its contents under a header with its title and a close
/// button; floating, in a window.
pub(super) struct Dialog {
    id: egui::Id,
    title: String,
    /// What F1 over it opens.
    help: HelpId,
    /// Where the floating window sits.
    anchor: egui::Align2,
}

impl Dialog {
    /// A dialog whose window floats in the lower right corner.
    pub(super) fn new(name: &str, title: impl Into<String>, help: HelpId) -> Self {
        Self::with_id(egui::Id::new(name), title, help)
    }

    /// As [`Self::new`], with an id made elsewhere.
    pub(super) fn with_id(id: egui::Id, title: impl Into<String>, help: HelpId) -> Self {
        Self {
            id,
            title: title.into(),
            help,
            anchor: egui::Align2::RIGHT_BOTTOM,
        }
    }

    /// The same with its window in the middle of the screen.
    pub(super) fn centred(mut self) -> Self {
        self.anchor = egui::Align2::CENTER_CENTER;
        self
    }

    /// Draws the dialog in `dock`, or as a window without one. `is_open` turns false when it
    /// is closed either way. Returns what `add` returned, if it ran.
    pub(super) fn show<R>(
        self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
        is_open: &mut bool,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> Option<R> {
        if let Some(ui) = dock {
            return Some(self.show_docked(ui, is_open, add));
        }
        let offset = if self.anchor == egui::Align2::CENTER_CENTER {
            egui::Vec2::ZERO
        } else {
            egui::vec2(-FLOATING_MARGIN, -FLOATING_MARGIN)
        };
        egui::Window::new(self.title)
            .id(self.id)
            .open(is_open)
            .collapsible(false)
            .resizable(true)
            .anchor(self.anchor, offset)
            .show(ctx, |ui| {
                crate::ui::help::window_area(ui, self.help);
                add(ui)
            })
            .and_then(|response| response.inner)
    }

    /// Draws a tool's options: plainly in `dock` (the panel's Tool section), or as a popup at
    /// `place` over the view without one.
    pub(super) fn show_at<R>(
        self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
        place: Option<egui::Rect>,
        is_open: &mut bool,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> Option<R> {
        let add = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            add(ui)
        };
        if let Some(ui) = dock {
            return Some(self.show_docked(ui, is_open, add));
        }
        let area = egui::Area::new(self.id).fixed_pos(place?.min);
        let shown = area.show(ctx, |ui| {
            crate::ui::help::window_area(ui, self.help);
            let frame = egui::Frame::popup(ui.style()).multiply_with_opacity(0.95);
            frame.show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                title_row(ui, egui::RichText::new(&self.title).strong(), is_open);
                add(ui)
            })
        });
        Some(shown.inner.inner)
    }

    /// The frame every dialog has in the side panel: a group box with the title and a close
    /// button, a line under it, then the content.
    fn show_docked<R>(
        self,
        ui: &mut egui::Ui,
        is_open: &mut bool,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        ui.push_id(self.id, |ui| {
            let frame = egui::Frame::group(ui.style()).inner_margin(egui::Margin::same(8));
            let shown = frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                let title = egui::RichText::new(&self.title).strong().size(15.0);
                title_row(ui, title, is_open);
                ui.separator();
                crate::ui::help::window_area(ui, self.help);
                add(ui)
            });
            shown.inner
        })
        .inner
    }
}

/// A dialog's title, with a close button at the right end that sets `is_open` to false.
fn title_row(ui: &mut egui::Ui, title: egui::RichText, is_open: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let close = (ui.small_button("×")).help(text_src::help::side_panel::CLOSE);
            if close.clicked() {
                *is_open = false;
            }
        });
    });
}

impl ViewportApp {
    /// True if the dialogs go in the side panel this frame: it is switched on and a
    /// dictionary is open.
    pub(super) fn docks_dialogs(&self) -> bool {
        self.settings.session.settings().viewport.shows_side_panel && self.document.is_some()
    }

    /// True if `dialog` is open.
    pub(super) fn is_dialog_open(&self, dialog: DockedDialog) -> bool {
        match dialog {
            DockedDialog::Replicate => self.windows.replicate.is_some(),
            DockedDialog::Merge => self.windows.merge.is_some(),
            DockedDialog::Split => self.windows.split.is_some(),
            DockedDialog::Couples => self.windows.couples.is_some(),
            DockedDialog::Project => self.edge_tools.project_window.is_some(),
            DockedDialog::Patch => self.patching.editor.is_some(),
            DockedDialog::Revolve => self.windows.revolve.is_some(),
            DockedDialog::References => self.windows.reference.is_some(),
            DockedDialog::Variables => self.variables.is_window_open,
            DockedDialog::Quality => self.quality.is_window_open,
            DockedDialog::Geometry => self.geometry.is_window_open,
            DockedDialog::Templates => self.windows.template.is_some(),
            DockedDialog::Reorder => self.windows.reorder.is_some(),
            DockedDialog::NewGroup => self.patching.new_group.is_some(),
            DockedDialog::Step => self.step_tree.open.is_some(),
        }
    }

    /// Closes `dialog`, dropping its edits as Cancel does.
    pub(super) fn close_dialog(&mut self, dialog: DockedDialog) {
        match dialog {
            DockedDialog::Replicate => self.windows.replicate = None,
            DockedDialog::Merge => self.windows.merge = None,
            DockedDialog::Split => self.windows.split = None,
            DockedDialog::Couples => self.windows.couples = None,
            DockedDialog::Project => self.edge_tools.project_window = None,
            DockedDialog::Patch => self.patching.editor = None,
            DockedDialog::Revolve => self.windows.revolve = None,
            DockedDialog::References => self.windows.reference = None,
            DockedDialog::Variables => self.variables.is_window_open = false,
            DockedDialog::Quality => self.quality.is_window_open = false,
            DockedDialog::Geometry => self.geometry.is_window_open = false,
            DockedDialog::Templates => self.windows.template = None,
            DockedDialog::Reorder => self.windows.reorder = None,
            DockedDialog::NewGroup => self.patching.new_group = None,
            DockedDialog::Step => self.step_tree.open = None,
        }
    }

    /// Keeps one editing dialog open while they are docked: the one opened last. The
    /// dialogs open since the last frame are found by comparing with the ones open then.
    fn keep_one_dialog(&mut self) {
        let open: Vec<DockedDialog> = DockedDialog::ALL
            .into_iter()
            .filter(|dialog| self.is_dialog_open(*dialog))
            .collect();
        let newest = open
            .iter()
            .copied()
            .find(|dialog| !self.side_panel.open_dialogs.contains(dialog))
            .or_else(|| open.iter().copied().find(|dialog| !dialog.stays_beside()));
        let is_new = newest.is_some_and(|dialog| !self.side_panel.open_dialogs.contains(&dialog));
        if is_new {
            self.side_panel.is_dialog_new = true;
        }
        if self.docks_dialogs() && !newest.is_some_and(DockedDialog::stays_beside) {
            let others = open.into_iter().filter(|d| Some(*d) != newest);
            others
                .filter(|dialog| !dialog.stays_beside())
                .for_each(|dialog| self.close_dialog(dialog));
        }
        let still_open = |dialog: &DockedDialog| self.is_dialog_open(*dialog);
        self.side_panel.open_dialogs = DockedDialog::ALL.into_iter().filter(still_open).collect();
    }

    /// Draws every dialog that is open, in `dock` (the side panel) or floating.
    pub(super) fn show_dialogs(&mut self, ctx: &egui::Context, mut dock: Option<&mut egui::Ui>) {
        self.keep_one_dialog();
        self.sync_grading_preview(ctx);
        self.show_step_dialog(ctx, dock.as_deref_mut());
        self.show_revolve_window(ctx, dock.as_deref_mut());
        self.show_reference_window(ctx, dock.as_deref_mut());
        self.show_variables_window(ctx, dock.as_deref_mut());
        self.show_quality_window(ctx, dock.as_deref_mut());
        self.show_replicate_window(ctx, dock.as_deref_mut());
        self.show_merge_window(ctx, dock.as_deref_mut());
        self.show_split_window(ctx, dock.as_deref_mut());
        self.show_couples_window(ctx, dock.as_deref_mut());
        self.show_project_window(ctx, dock.as_deref_mut());
        self.show_patch_editor(ctx, dock.as_deref_mut());
        self.show_geometry_window(ctx, dock.as_deref_mut());
        self.show_template_window(ctx, dock.as_deref_mut());
        self.show_reorder_window(ctx, dock.as_deref_mut());
        self.show_new_group_window(ctx, dock.as_deref_mut());
        if let Some(ui) = dock.as_deref_mut()
            && self.relations.window.is_some()
        {
            ui.add_space(6.0);
        }
        self.show_relations_window(ctx, dock);
    }

    /// The Regions and patches section: the legend, its rows at the panel's text size, with
    /// the same clicks and right-click menus as over the view.
    fn show_legend_section(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let legend = self.scene.legend(&self.view.options);
        if legend.is_empty() {
            return;
        }
        let mut event = None;
        egui::CollapsingHeader::new(
            egui::RichText::new(text_src::label(labels::side_panel::REGIONS_AND_PATCHES)).strong(),
        )
        .id_salt("side_panel_legend")
        .default_open(true)
        .show(ui, |ui| {
            event = crate::viewport::scene::legend::show_legend(ctx, Some(ui), None, &legend);
        });
        if let Some(event) = event
            && !self.is_busy()
        {
            let is_shift_held = ctx.input(|i| i.modifiers.shift);
            self.handle_legend_event(event, is_shift_held);
        }
        ui.add_space(4.0);
    }

    /// The Tool section: the selection mode, then the tools in families, one row each
    /// ("Transform: Move Rotate Scale Subdivide"), their names all from `labels/tools.md`;
    /// then the options of the tool in use (the typed values of Move, Rotate and Scale, the
    /// cut of Subdivide, the Assign patch and Assign region dialogs).
    fn show_tool_section(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let rows = self.tool_rows();
        let mut chosen = None;
        egui::CollapsingHeader::new(
            egui::RichText::new(text_src::label(labels::tools::TOOL)).strong(),
        )
        .id_salt("side_panel_tool")
        .default_open(true)
        .show(ui, |ui| {
            for (name, buttons) in rows {
                ui.horizontal_wrapped(|ui| {
                    let height = ui.spacing().interact_size.y;
                    ui.allocate_ui_with_layout(
                        egui::vec2(TOOL_ROW_LABEL_WIDTH, height),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(TOOL_ROW_LABEL_WIDTH);
                            ui.label(format!("{}:", text_src::label(name)));
                        },
                    );
                    for (label, action, is_on) in buttons {
                        let button = egui::Button::new(text_src::label(label)).selected(is_on);
                        let response = ui.add_enabled(self.is_action_enabled(action), button);
                        // Geometry and Pivot share one switch: the lit one stays as it is.
                        let is_switch_on = is_on && action == InputAction::TogglePivotEditing;
                        let is_clicked = response.help(action.menu_entry().help_id()).clicked();
                        if is_clicked && !is_switch_on {
                            chosen = Some(action);
                        }
                    }
                });
            }
        });
        if let Some(action) = chosen {
            self.handle_action(action, ctx);
        }
        ui.add_space(4.0);
        self.show_tool_dialog(ctx, Some(ui), None);
        self.show_patch_dialog(ctx, Some(ui), None);
        self.show_region_dialog(ctx, Some(ui), None);
        self.show_subdivide_window(ctx, Some(ui));
        ui.add_space(6.0);
    }

    /// The rows of the Tool section: a family's name and its buttons.
    fn tool_rows(&self) -> [(LabelId, Vec<ToolButton>); 7] {
        let tool = self.pick.mouse_tool;
        let filter = |label: LabelId, wanted: SelectionFilter| {
            let is_on = self.pick.filter == wanted;
            (label, InputAction::SetSelectionFilter(wanted), is_on)
        };
        let pattern = |label: LabelId, mode: ReplicateKind| {
            let is_on = (self.windows.replicate.as_ref()).is_some_and(|w| w.mode == mode);
            (label, InputAction::Replicate(mode), is_on)
        };
        let mouse = |label: LabelId, action, own| (label, action, tool == own);
        let action = |label: LabelId, action| (label, action, self.is_action_selected(action));
        let is_selecting = tool == MouseTool::Select && self.windows.assign.is_none();
        let is_box = matches!(tool, MouseTool::Box(_));
        let is_pivot = self.transform.is_pivot_editing;
        [
            (
                labels::tools::SELECTION_MODE,
                vec![
                    filter(labels::tools::AUTO, SelectionFilter::Auto),
                    filter(
                        labels::tools::POINTS,
                        SelectionFilter::Only(ElementKind::Point),
                    ),
                    filter(
                        labels::tools::LINES,
                        SelectionFilter::Only(ElementKind::Line),
                    ),
                    filter(
                        labels::tools::FACES,
                        SelectionFilter::Only(ElementKind::Face),
                    ),
                    filter(
                        labels::tools::BLOCKS,
                        SelectionFilter::Only(ElementKind::Block),
                    ),
                ],
            ),
            (
                labels::tools::SELECT,
                vec![
                    (
                        labels::tools::BOX,
                        InputAction::ToggleBoxTool(BoxMode::Replace),
                        is_box,
                    ),
                    (labels::tools::CLICK, InputAction::LeaveTool, is_selecting),
                ],
            ),
            (
                labels::tools::TRANSFORM_MODE,
                vec![
                    (
                        labels::tools::GEOMETRY,
                        InputAction::TogglePivotEditing,
                        !is_pivot,
                    ),
                    (
                        labels::tools::PIVOT,
                        InputAction::TogglePivotEditing,
                        is_pivot,
                    ),
                ],
            ),
            (
                labels::tools::TRANSFORM,
                vec![
                    mouse(
                        labels::tools::MOVE,
                        InputAction::ToggleMoveTool,
                        MouseTool::Move,
                    ),
                    mouse(
                        labels::tools::ROTATE,
                        InputAction::ToggleRotateTool,
                        MouseTool::Rotate,
                    ),
                    mouse(
                        labels::tools::SCALE,
                        InputAction::ToggleScaleTool,
                        MouseTool::Scale,
                    ),
                ],
            ),
            // Actions that build or split blocks; no pivot, unlike the transform tools.
            (
                labels::tools::SHAPE,
                vec![
                    mouse(
                        labels::tools::SUBDIVIDE,
                        InputAction::ToggleSubdivideTool,
                        MouseTool::Subdivide,
                    ),
                    action(labels::tools::EXTRUDE, InputAction::ExtrudeFaces),
                    action(labels::tools::REVOLVE, InputAction::RevolveFaces),
                ],
            ),
            (
                labels::tools::PATTERN,
                vec![
                    pattern(labels::tools::MIRROR, ReplicateKind::Mirror),
                    pattern(labels::tools::LINEAR, ReplicateKind::Linear),
                    pattern(labels::tools::POLAR, ReplicateKind::Polar),
                ],
            ),
            (
                labels::tools::ASSIGN,
                vec![
                    action(labels::tools::PATCH, InputAction::ToggleAssignPatch),
                    action(labels::tools::REGION, InputAction::ToggleAssignRegion),
                ],
            ),
        ]
    }

    /// The side panel, when it is shown: call before the central panel, so that the view
    /// gets the rest of the window. Returns true if it was drawn (the dialogs are in it).
    pub(super) fn show_side_panel(&mut self, ui: &mut egui::Ui) -> bool {
        if !self.docks_dialogs() {
            // The editors live in the Element section only.
            self.close_element_editors();
            return false;
        }
        let ctx = ui.ctx().clone();
        let panel = if self
            .settings
            .session
            .settings()
            .viewport
            .has_controls_on_right
        {
            egui::Panel::left("side_panel")
        } else {
            egui::Panel::right("side_panel")
        };
        panel
            .resizable(true)
            .default_size(SIDE_PANEL_WIDTH)
            .size_range(SIDE_PANEL_WIDTHS)
            .show(ui, |ui| {
                crate::ui::help::panel_area(ui, text_src::help::side_panel::WINDOW);
                let shown = egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(4.0);
                        self.show_legend_section(&ctx, ui);
                        self.show_tool_section(&ctx, ui);
                        let top = ui.cursor().top();
                        self.show_dialogs(&ctx, Some(ui));
                        // A dialog just opened may sit below the sections above it: bring
                        // it into view once, then leave the scrolling to the user.
                        if std::mem::take(&mut self.side_panel.is_dialog_new) {
                            let bottom = ui.min_rect().bottom();
                            if bottom > top {
                                let dialog = egui::Rect::from_x_y_ranges(
                                    ui.max_rect().x_range(),
                                    top..=bottom,
                                );
                                ui.scroll_to_rect(dialog, None);
                            }
                        }
                        self.show_element_section(&ctx, ui);
                        self.show_inventory_section(&ctx, ui);
                    });
                self.side_panel.scroll_id = Some(shown.id);
            });
        true
    }
}

#[cfg(test)]
mod docked_dialog_tests {
    use super::DockedDialog;

    /// Every variant, by a match the compiler keeps complete: a new dialog must be added
    /// here, and then the test fails until it is in [`DockedDialog::ALL`] too.
    fn number(dialog: DockedDialog) -> usize {
        match dialog {
            DockedDialog::Replicate => 0,
            DockedDialog::Merge => 1,
            DockedDialog::Split => 2,
            DockedDialog::Couples => 3,
            DockedDialog::Project => 4,
            DockedDialog::Patch => 5,
            DockedDialog::Revolve => 6,
            DockedDialog::References => 7,
            DockedDialog::Variables => 8,
            DockedDialog::Geometry => 9,
            DockedDialog::Templates => 10,
            DockedDialog::Reorder => 11,
            DockedDialog::NewGroup => 12,
            DockedDialog::Step => 13,
            DockedDialog::Quality => 14,
        }
    }

    #[test]
    fn every_dialog_is_listed_once() {
        let mut numbers: Vec<usize> = DockedDialog::ALL.into_iter().map(number).collect();
        numbers.sort_unstable();
        assert_eq!(numbers, (0..15).collect::<Vec<_>>());
    }
}
