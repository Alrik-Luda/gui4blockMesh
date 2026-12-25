//! The side panel: one scrolling column beside the view that holds the open editing dialog
//! and Relations and locks, so they no longer float over the model and each other.
//!
//! The panel sits on the information side of the view (the right, unless the controls are
//! there: Window > Controls on the right moves both), can be resized, and Window > Side
//! panel hides it. While it is hidden, or no dictionary is open, the dialogs float as
//! windows, as they did before. Every dialog draws through [`dialog_frame`], which puts its
//! contents in the panel under a header with a close button, or in a window.
//!
//! Docked, one editing dialog shows at a time: opening another closes the one that was there
//! (its edits are dropped, as Cancel would). Relations and locks keeps its own place below
//! them.

use super::ViewportApp;
use crate::input::shortcuts::InputAction;
use crate::selection::{BoxMode, ElementKind, MouseTool, SelectionFilter};
use crate::ui::help::HelpHover;
use text_src::{LabelId, labels};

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
    /// Extrude (right after an extrusion).
    Extrude,
    /// Revolve.
    Revolve,
    /// Reference geometry.
    References,
    /// Variables.
    Variables,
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
        DockedDialog::Extrude,
        DockedDialog::Revolve,
        DockedDialog::References,
        DockedDialog::Variables,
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

    /// True for the dialogs of a tool, which Leave tool (`Esc`) closes and which close one
    /// another when one opens, also while floating. The others (Extrude, Project edges,
    /// Edit patch, Geometry, New patch group) stay until closed. Every dialog says so here,
    /// once: a new one cannot be forgotten.
    pub(super) fn is_tool(self) -> bool {
        match self {
            DockedDialog::Replicate
            | DockedDialog::Merge
            | DockedDialog::Split
            | DockedDialog::Couples
            | DockedDialog::Revolve
            | DockedDialog::References
            | DockedDialog::Variables
            | DockedDialog::Templates
            | DockedDialog::Reorder
            | DockedDialog::Step => true,
            DockedDialog::Extrude
            | DockedDialog::Project
            | DockedDialog::Patch
            | DockedDialog::Geometry
            | DockedDialog::NewGroup => false,
        }
    }
}

/// Draws a dialog: docked, its contents under a header with its `title` and a close button
/// in `dock`; floating, a window anchored at `anchor` of the screen. `is_open` turns false
/// when it is closed either way. Returns what `add` returned, if it ran.
pub(super) fn dialog_frame<R>(
    ctx: &egui::Context,
    dock: Option<&mut egui::Ui>,
    title: impl Into<String>,
    id: egui::Id,
    is_open: &mut bool,
    anchor: egui::Align2,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    frame_with_close(ctx, dock, title, id, Some(is_open), anchor, add)
}

/// The frame of [`dialog_frame`]: a close button only with `is_open`.
fn frame_with_close<R>(
    ctx: &egui::Context,
    dock: Option<&mut egui::Ui>,
    title: impl Into<String>,
    id: egui::Id,
    is_open: Option<&mut bool>,
    anchor: egui::Align2,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let title = title.into();
    match dock {
        Some(ui) => Some(docked_frame(ui, id, &title, is_open, add)),
        None => {
            let offset = if anchor == egui::Align2::CENTER_CENTER {
                egui::Vec2::ZERO
            } else {
                egui::vec2(-FLOATING_MARGIN, -FLOATING_MARGIN)
            };
            let window = egui::Window::new(title).id(id);
            let window = match is_open {
                Some(is_open) => window.open(is_open),
                None => window,
            };
            window
                .collapsible(false)
                .resizable(true)
                .anchor(anchor, offset)
                .show(ctx, add)
                .and_then(|response| response.inner)
        }
    }
}

/// Draws a tool's options: docked, plainly in `dock` (the panel's Tool section); floating,
/// as a popup at `place` over the view, as before the side panel. `help` is what F1 over it
/// opens.
#[allow(clippy::too_many_arguments)]
pub(super) fn tool_frame<R>(
    ctx: &egui::Context,
    dock: Option<&mut egui::Ui>,
    id: egui::Id,
    place: Option<egui::Rect>,
    title: &str,
    is_open: &mut bool,
    help: text_src::HelpId,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    match dock {
        Some(ui) => Some(docked_frame(ui, id, title, Some(is_open), |ui| {
            crate::ui::help::window_area(ui, help);
            ui.spacing_mut().item_spacing.y = 3.0;
            add(ui)
        })),
        None => {
            let place = place?;
            egui::Area::new(id)
                .fixed_pos(place.min)
                .show(ctx, |ui| {
                    crate::ui::help::window_area(ui, help);
                    egui::Frame::popup(ui.style())
                        .multiply_with_opacity(0.95)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            title_row(ui, egui::RichText::new(title).strong(), Some(is_open));
                            add(ui)
                        })
                        .inner
                })
                .inner
                .into()
        }
    }
}

/// The frame every dialog has in the side panel: a group box with the title (and a close
/// button with `is_open`), a line under it, then the content.
fn docked_frame<R>(
    ui: &mut egui::Ui,
    id: egui::Id,
    title: &str,
    is_open: Option<&mut bool>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.push_id(id, |ui| {
        egui::Frame::group(ui.style())
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                title_row(ui, egui::RichText::new(title).strong().size(15.0), is_open);
                ui.separator();
                add(ui)
            })
            .inner
    })
    .inner
}

/// A dialog's title, with a close button at the right end when `is_open` is given; the
/// button sets it to false.
fn title_row(ui: &mut egui::Ui, title: egui::RichText, is_open: Option<&mut bool>) {
    ui.horizontal(|ui| {
        ui.label(title);
        if let Some(is_open) = is_open {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button("×")
                    .help(text_src::help::side_panel::CLOSE)
                    .clicked()
                {
                    *is_open = false;
                }
            });
        }
    });
}

impl ViewportApp {
    /// True if the dialogs go in the side panel this frame: it is switched on and a
    /// dictionary is open.
    pub(super) fn docks_dialogs(&self) -> bool {
        self.session.settings().viewport.shows_side_panel && self.document.is_some()
    }

    /// True if `dialog` is open.
    pub(super) fn is_dialog_open(&self, dialog: DockedDialog) -> bool {
        match dialog {
            DockedDialog::Replicate => self.replicate_window.is_some(),
            DockedDialog::Merge => self.merge_window.is_some(),
            DockedDialog::Split => self.split_window.is_some(),
            DockedDialog::Couples => self.couples_window.is_some(),
            DockedDialog::Project => self.edge_tools.project_window.is_some(),
            DockedDialog::Patch => self.patching.editor.is_some(),
            DockedDialog::Extrude => self.extrude_window.is_some(),
            DockedDialog::Revolve => self.revolve_window.is_some(),
            DockedDialog::References => self.reference_window.is_some(),
            DockedDialog::Variables => self.is_variables_window_open,
            DockedDialog::Geometry => self.is_geometry_window_open,
            DockedDialog::Templates => self.template_window.is_some(),
            DockedDialog::Reorder => self.reorder_window.is_some(),
            DockedDialog::NewGroup => self.patching.new_group.is_some(),
            DockedDialog::Step => self.step_tree.open.is_some(),
        }
    }

    /// Closes `dialog`, dropping its edits as Cancel does.
    pub(super) fn close_dialog(&mut self, dialog: DockedDialog) {
        match dialog {
            DockedDialog::Replicate => self.replicate_window = None,
            DockedDialog::Merge => self.merge_window = None,
            DockedDialog::Split => self.split_window = None,
            DockedDialog::Couples => self.couples_window = None,
            DockedDialog::Project => self.edge_tools.project_window = None,
            DockedDialog::Patch => self.patching.editor = None,
            DockedDialog::Extrude => self.extrude_window = None,
            DockedDialog::Revolve => self.revolve_window = None,
            DockedDialog::References => self.reference_window = None,
            DockedDialog::Variables => self.is_variables_window_open = false,
            DockedDialog::Geometry => self.is_geometry_window_open = false,
            DockedDialog::Templates => self.template_window = None,
            DockedDialog::Reorder => self.reorder_window = None,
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
            .find(|dialog| !self.open_dialogs.contains(dialog))
            .or_else(|| open.first().copied());
        let is_new = newest.is_some_and(|dialog| !self.open_dialogs.contains(&dialog));
        if is_new {
            self.is_dialog_new = true;
        }
        if self.docks_dialogs() && open.len() > 1 {
            for dialog in open.iter().copied().filter(|d| Some(*d) != newest) {
                self.close_dialog(dialog);
            }
            self.open_dialogs = newest.into_iter().collect();
        } else {
            self.open_dialogs = open;
        }
    }

    /// Draws every dialog that is open, in `dock` (the side panel) or floating.
    pub(super) fn show_dialogs(&mut self, ctx: &egui::Context, mut dock: Option<&mut egui::Ui>) {
        self.keep_one_dialog();
        self.sync_grading_preview(ctx);
        self.show_step_dialog(ctx, dock.as_deref_mut());
        self.show_extrude_window(ctx, dock.as_deref_mut());
        self.show_revolve_window(ctx, dock.as_deref_mut());
        self.show_reference_window(ctx, dock.as_deref_mut());
        self.show_variables_window(ctx, dock.as_deref_mut());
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
        let region_rows = self.scene.region_rows(&self.view_options);
        let rows = self.scene.legend_rows(&self.view_options);
        if region_rows.is_empty() && rows.is_empty() {
            return;
        }
        let groups = self.scene.group_names();
        let mut event = None;
        egui::CollapsingHeader::new(
            egui::RichText::new(text_src::label(labels::side_panel::REGIONS_AND_PATCHES)).strong(),
        )
        .id_salt("side_panel_legend")
        .default_open(true)
        .show(ui, |ui| {
            event = crate::viewport::scene::legend::show_legend(
                ctx,
                Some(ui),
                None,
                &region_rows,
                &rows,
                &groups,
                self.view_options.colours_by_region,
            );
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
    /// ("Transform: Move Rotate Scale Subdivide"), their names all from `labels/tools.md`; then the options of the tool in use (the typed values
    /// of Move, Rotate and Scale, the cut of Subdivide, the Assign patch and Assign region
    /// dialogs).
    fn show_tool_section(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        use super::replicate_window::ReplicateMode;
        use crate::input::shortcuts::ReplicateKind;
        let tool = self.mouse_tool;
        let is_tool = |wanted: MouseTool| tool == wanted && self.assign_window.is_none();
        let replicates = |mode: ReplicateMode| {
            self.replicate_window
                .as_ref()
                .is_some_and(|window| window.mode == mode)
        };
        let filter = |kind: Option<ElementKind>| {
            let wanted = kind.map_or(SelectionFilter::Auto, SelectionFilter::Only);
            (
                InputAction::SetSelectionFilter(wanted),
                self.selection_filter == wanted,
            )
        };
        let (auto, auto_on) = filter(None);
        let (points, points_on) = filter(Some(ElementKind::Point));
        let (lines, lines_on) = filter(Some(ElementKind::Line));
        let (faces, faces_on) = filter(Some(ElementKind::Face));
        let (blocks, blocks_on) = filter(Some(ElementKind::Block));
        let is_pivot = self.transform.is_pivot_editing;
        let rows: [(LabelId, Vec<ToolButton>); 7] = [
            (
                labels::tools::SELECTION_MODE,
                vec![
                    (labels::tools::AUTO, auto, auto_on),
                    (labels::tools::POINTS, points, points_on),
                    (labels::tools::LINES, lines, lines_on),
                    (labels::tools::FACES, faces, faces_on),
                    (labels::tools::BLOCKS, blocks, blocks_on),
                ],
            ),
            (
                labels::tools::SELECT,
                vec![
                    (
                        labels::tools::BOX,
                        InputAction::ToggleBoxTool(BoxMode::Replace),
                        matches!(tool, MouseTool::Box(_)),
                    ),
                    (
                        labels::tools::CLICK,
                        InputAction::LeaveTool,
                        is_tool(MouseTool::Select),
                    ),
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
                    (
                        labels::tools::MOVE,
                        InputAction::ToggleMoveTool,
                        tool == MouseTool::Move,
                    ),
                    (
                        labels::tools::ROTATE,
                        InputAction::ToggleRotateTool,
                        tool == MouseTool::Rotate,
                    ),
                    (
                        labels::tools::SCALE,
                        InputAction::ToggleScaleTool,
                        tool == MouseTool::Scale,
                    ),
                ],
            ),
            // Actions that build or split blocks; no pivot, unlike the transform tools.
            (
                labels::tools::SHAPE,
                vec![
                    (
                        labels::tools::SUBDIVIDE,
                        InputAction::ToggleSubdivideTool,
                        tool == MouseTool::Subdivide,
                    ),
                    (
                        labels::tools::EXTRUDE,
                        InputAction::ExtrudeFaces,
                        self.is_action_selected(InputAction::ExtrudeFaces),
                    ),
                    (
                        labels::tools::REVOLVE,
                        InputAction::RevolveFaces,
                        self.is_action_selected(InputAction::RevolveFaces),
                    ),
                ],
            ),
            (
                labels::tools::PATTERN,
                vec![
                    (
                        labels::tools::MIRROR,
                        InputAction::Replicate(ReplicateKind::Mirror),
                        replicates(ReplicateMode::Mirror),
                    ),
                    (
                        labels::tools::LINEAR,
                        InputAction::Replicate(ReplicateKind::Linear),
                        replicates(ReplicateMode::Linear),
                    ),
                    (
                        labels::tools::POLAR,
                        InputAction::Replicate(ReplicateKind::Polar),
                        replicates(ReplicateMode::Polar),
                    ),
                ],
            ),
            (
                labels::tools::ASSIGN,
                vec![
                    (
                        labels::tools::PATCH,
                        InputAction::ToggleAssignPatch,
                        self.is_action_selected(InputAction::ToggleAssignPatch),
                    ),
                    (
                        labels::tools::REGION,
                        InputAction::ToggleAssignRegion,
                        self.is_action_selected(InputAction::ToggleAssignRegion),
                    ),
                ],
            ),
        ];
        let mut chosen = None;
        let button = |ui: &mut egui::Ui, label: LabelId, action: InputAction, is_on: bool| {
            ui.add_enabled(
                self.is_action_enabled(action),
                egui::Button::new(text_src::label(label)).selected(is_on),
            )
            .help(action.menu_entry().help_id())
            .clicked()
        };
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
                        // Geometry and Pivot share one switch: the lit one stays as it is.
                        let is_switch_on = is_on && action == InputAction::TogglePivotEditing;
                        if button(ui, label, action, is_on) && !is_switch_on {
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

    /// The side panel, when it is shown: call before the central panel, so that the view
    /// gets the rest of the window. Returns true if it was drawn (the dialogs are in it).
    pub(super) fn show_side_panel(&mut self, ui: &mut egui::Ui) -> bool {
        if !self.docks_dialogs() {
            // The editors live in the Element section only.
            self.close_element_editors();
            return false;
        }
        let ctx = ui.ctx().clone();
        let panel = if self.session.settings().viewport.has_controls_on_right {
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
                        if std::mem::take(&mut self.is_dialog_new) {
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
                self.side_panel_scroll_id = Some(shown.id);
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
            DockedDialog::Extrude => 6,
            DockedDialog::Revolve => 7,
            DockedDialog::References => 8,
            DockedDialog::Variables => 9,
            DockedDialog::Geometry => 10,
            DockedDialog::Templates => 11,
            DockedDialog::Reorder => 12,
            DockedDialog::NewGroup => 13,
            DockedDialog::Step => 14,
        }
    }

    #[test]
    fn every_dialog_is_listed_once() {
        let mut numbers: Vec<usize> = DockedDialog::ALL.into_iter().map(number).collect();
        numbers.sort_unstable();
        assert_eq!(numbers, (0..15).collect::<Vec<_>>());
    }
}
