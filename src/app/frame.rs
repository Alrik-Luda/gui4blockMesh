//! One frame of the window: what runs in the background is looked after, the panels are drawn
//! from the outside in, and what was clicked or pressed is carried out at the end.

use super::{APP_TITLE, ViewportApp};
use crate::input::shortcuts::InputAction;
use crate::project::short_path;
use crate::ui::menu::show_menu_bar;
use crate::ui::overlay::OverlayLayout;
use crate::ui::status_bar::{StatusLine, show_status_bar};
use crate::viewport::panes::{PaneId, PaneLayout};
use crate::viewport::scene::Highlight;
use diagnostics::Severity;
use mesh_model::ElementKey;
use text_src::labels;

/// Starting height of the reports panel, in points.
pub(super) const REPORTS_PANEL_HEIGHT: f32 = 180.0;

impl ViewportApp {
    /// Names the open file in the window's title, with a star while it has unexported changes.
    pub(super) fn refresh_title(&mut self, ctx: &egui::Context) {
        if !std::mem::take(&mut self.files.is_title_stale) {
            return;
        }
        let title = match &self.document {
            Some(document) => format!(
                "{}{} — {APP_TITLE}",
                if self.history.edits.is_modified() {
                    "*"
                } else {
                    ""
                },
                short_path(&document.path)
            ),
            None => APP_TITLE.to_string(),
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
    }

    /// The menu bar; what is chosen in it joins `actions`. While undo works none of them is
    /// carried out, and during a drag only those that steer it.
    pub(super) fn show_menus(&mut self, ui: &mut egui::Ui, actions: &mut Vec<InputAction>) {
        egui::Panel::top("menu_bar").show(ui, |ui| {
            actions.extend(show_menu_bar(
                ui,
                &self.settings.keymap,
                |a| self.is_action_enabled(a),
                |a| self.is_action_selected(a),
            ));
        });
        if self.is_busy() {
            actions.clear();
        }
        if self.transform.drag.is_some() {
            actions.retain(|a| {
                matches!(
                    a,
                    InputAction::LockAxis(_) | InputAction::LockPlane(_) | InputAction::LeaveTool
                )
            });
        }
    }

    /// The status bar; true if its counts of errors were clicked, which opens the reports.
    pub(super) fn show_status(&mut self, ui: &mut egui::Ui) -> bool {
        let mut is_counts_clicked = false;
        egui::Panel::bottom("status_bar").show(ui, |ui| {
            let mut view_text = self.document.as_ref().and_then(|_| self.view_status_text());
            if self.is_reading_geometry() {
                let reading = text_src::label(labels::view::READING_GEOMETRY);
                view_text = Some(match view_text {
                    Some(text) => format!("{text}; {reading}"),
                    None => reading.to_string(),
                });
            }
            let is_shift_held = ui.input(|i| i.modifiers.shift);
            let selection_text = self
                .document
                .as_ref()
                .map(|_| self.selection_status_text(is_shift_held));
            let display_unit = self.display_unit();
            let shown_in = self.shown_unit();
            let status = StatusLine {
                file: self.document.as_ref().map(|d| d.path.as_path()),
                scaling: self.document.as_ref().map(|d| &d.model.settings().scaling),
                shown_in: &shown_in,
                counts: self.messages.reports.counts(),
                hovered: self.pick.hovered.as_ref(),
                view: view_text.as_deref(),
                selection: selection_text.as_deref(),
                up_axis: self.view.panes.main().up_axis,
                display_unit: &display_unit,
            };
            let choice = show_status_bar(ui, &status);
            is_counts_clicked = choice.opens_reports;
            if let Some(axis) = choice.up_axis {
                self.set_up_axis(axis);
            }
            if let Some(unit) = choice.display_unit {
                self.set_display_unit(unit);
            }
        });
        is_counts_clicked
    }

    /// The reports panel, opened if it `is_asked_for`; the report clicked in it.
    pub(super) fn show_reports(&mut self, ui: &mut egui::Ui, is_asked_for: bool) -> Option<usize> {
        let mut clicked_report = None;
        let mut is_reports_open = self.messages.panel.is_open;
        egui::Panel::bottom("reports_panel")
            .resizable(true)
            .default_size(REPORTS_PANEL_HEIGHT)
            .show_collapsible(ui, &mut is_reports_open, |ui| {
                crate::ui::help::panel_area(ui, text_src::help::reports::WINDOW);
                let outcome = self.messages.panel.show(ui, &self.messages.reports);
                clicked_report = outcome.clicked;
                if !outcome.dismissed.is_empty() {
                    self.messages.reports.dismiss(&outcome.dismissed);
                    self.messages.panel.clear_selection();
                }
                if outcome.restores_dismissed {
                    self.messages.reports.restore_dismissed();
                }
            });
        self.messages.panel.is_open = is_reports_open || is_asked_for;
        clicked_report
    }

    /// Takes over what the worker threads have finished and starts what is due.
    fn look_after_workers(&mut self, ctx: &egui::Context) {
        self.poll_history_job(ctx);
        self.autosave_if_due(ctx);
        self.poll_geometry_job(ctx);
        self.poll_geometry_import(ctx);
        self.poll_quality_job(ctx);
    }

    /// Draws one frame into the root `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.apply_theme(&ctx);
        self.apply_interface_scale(&ctx);
        self.tab_select.update(&ctx);
        self.save_dismissals_if_changed();
        let is_modal_open = self.files.dialog.is_some()
            || self.export.preview.is_some()
            || self.files.case_choice.is_some()
            || self.is_recovery_open();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.keep_unexported_work();
            self.remember_view();
        }
        self.look_after_workers(&ctx);
        self.maintain_pivot();
        self.relations.is_alt_held = ctx.input(|i| i.modifiers.alt);
        crate::ui::help::begin_frame(&ctx, &self.settings.keymap);
        self.adopt_write_back_unit();
        self.work_out_variables();
        crate::ui::number_field::provide(&ctx, self.field_variables());
        for problem in crate::ui::number_field::take_refusals(&ctx) {
            self.messages.notices.post(Severity::Error, problem);
        }
        let is_capturing_key = self.capture_key_for_binding(&ctx);
        let presses = if is_modal_open || is_capturing_key {
            Vec::new()
        } else {
            self.settings.keymap.take_pressed_keys(&ctx)
        };
        let mut actions: Vec<InputAction> = presses
            .iter()
            .filter_map(|candidates| self.resolve_key_press(candidates))
            .collect();
        self.handle_history_keys(&mut actions, &ctx);
        self.refresh_title(&ctx);
        self.show_menus(ui, &mut actions);
        let is_counts_clicked = self.show_status(ui);
        let clicked_report = self.show_reports(ui, is_counts_clicked);
        self.show_step_tree(ui);
        let is_panel_shown = self.show_side_panel(ui);
        let viewport_rect = egui::CentralPanel::default()
            .show(ui, |ui| {
                crate::ui::help::panel_area(
                    ui,
                    if self.document.is_some() {
                        text_src::help::viewport::WINDOW
                    } else {
                        text_src::help::welcome::WINDOW
                    },
                );
                if self.document.is_some() {
                    self.show_viewport(ui)
                } else {
                    self.show_welcome_screen(ui)
                }
            })
            .inner;
        let has_controls_on_right = self
            .settings
            .session
            .settings()
            .viewport
            .has_controls_on_right;
        let mut overlay = self
            .view
            .overlay
            .take()
            .unwrap_or_else(|| OverlayLayout::new(viewport_rect, has_controls_on_right));
        self.messages.notices.show(&ctx, &mut overlay);
        self.show_file_dialog(&ctx);
        self.show_export_dialog(&ctx);
        self.show_case_choice(&ctx);
        self.show_recovery_dialog(&ctx);
        if !is_panel_shown {
            self.show_dialogs(&ctx, None);
            self.show_subdivide_window(&ctx, None);
        }
        self.show_preferences_window(&ctx);
        self.show_history_window(&ctx);
        self.help_window.show(&ctx, &self.settings.keymap);
        self.show_busy_banner(&ctx);

        if self.is_busy() {
            return;
        }
        if let Some(index) = clicked_report {
            let is_shift_held = ctx.input(|i| i.modifiers.shift);
            self.focus_report(index, is_shift_held);
        }
        for action in actions {
            self.handle_action(action, &ctx);
        }
        if !self.is_busy() {
            self.history.edits.note_selection(&self.pick.selection);
        }
    }

    /// Highlights the element a report is about, selects it and moves the camera onto it;
    /// with `is_shift_held` it is added to the selection, or taken out if all of it was
    /// selected.
    pub(super) fn focus_report(&mut self, index: usize, is_shift_held: bool) {
        let Some(report) = self.messages.reports.get(index) else {
            return;
        };
        match report.subject.clone() {
            Some(subject) => self.focus_subject(&subject, is_shift_held),
            None => self.pick.highlight = Highlight::default(),
        }
    }

    /// Highlights `subject`, selects it and moves the camera onto it, as [`Self::focus_report`]
    /// does with what a report is about.
    pub(super) fn focus_subject(&mut self, subject: &ElementKey, is_shift_held: bool) {
        let Some(document) = &self.document else {
            return;
        };
        self.pick.highlight = self.scene.highlight_of(&document.model, subject);
        if let Some((kind, elements)) = self.scene.selection_of(subject) {
            if is_shift_held {
                self.pick.selection.toggle_all(kind, &elements);
            } else {
                self.select_explicitly(kind, &elements);
            }
        }
        if self.pick.highlight.is_empty() {
            return;
        }
        let shown: Vec<PaneId> = match self.view.panes.layout() {
            PaneLayout::Single(pane) => vec![pane],
            PaneLayout::Quad => PaneId::ALL.to_vec(),
        };
        for pane in shown {
            let mut to = self.view.panes.end_camera(pane);
            self.scene
                .focus_camera(&mut to, &self.pick.highlight, self.view.panes.size(pane));
            self.move_camera(pane, to);
        }
    }
}
