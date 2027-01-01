//! Undo and redo as the user drives them: one step at a time from the keys and
//! the Edit menu, any number of steps from the History window, always off the UI thread.
//!
//! An undo or redo runs as a job on a worker thread with a copy of the model: the steps,
//! then the rebuilt scene and the new check results. Until it is done the app takes no input
//! from any source, the next undo included, so fast repeated requests on a large mesh queue
//! up nowhere and the window never hangs. A job that runs longer than
//! [`BUSY_BANNER_DELAY_S`] shows a banner with a spinner and the step being processed, with
//! `(k/n)` when it is one of several.
//!
//! A short press of the undo or redo key acts when the key is let go; holding it for
//! [`LONG_PRESS_S`] opens the History window instead, which lists every kept step and jumps
//! to the one clicked. Key repeats never undo further.

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use diagnostics::{Report, ReportSource, Severity};
use mesh_model::BlockMeshModel;

use super::ViewportApp;
use crate::editing::{EditHistory, UndoOutcome};
use crate::input::shortcuts::InputAction;
use crate::project::check_reports;
use crate::project::geometry::CaseGeometry;
use crate::selection::Selection;
use crate::viewport::scene::{Highlight, ModelScene, ProjectionCache, ProjectionPreview};
use text_src::{Message, StatusId, labels, report, status};

/// Seconds an undo or redo may run before a banner says that it is still working.
pub(super) const BUSY_BANNER_DELAY_S: f64 = 3.0;
/// Seconds the undo or redo key must be held to open the History window instead.
pub(super) const LONG_PRESS_S: f64 = 0.6;
/// How often the UI looks at a running job, in seconds.
const JOB_POLL_S: f32 = 0.05;

/// What a running job is doing, shared with its worker thread.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct JobProgress {
    /// The name of the step being processed.
    pub current_label: Option<Message<StatusId>>,
    /// Steps finished so far.
    pub n_done: usize,
    /// Steps in the job.
    pub n_total: usize,
    /// True for undo, false for redo.
    pub is_undo: bool,
}

impl JobProgress {
    /// The banner text: `Undoing: Move points`, or `Undoing: Move points (3/12)` when the
    /// step is one of several; after the last step, the refresh of the view and check.
    pub(super) fn banner_text(&self) -> String {
        let step = self
            .current_label
            .clone()
            .unwrap_or_else(|| Message::new(status::step::SELECTION));
        let message = match (self.n_done >= self.n_total, self.n_total == 1, self.is_undo) {
            (true, _, true) => Message::new(status::progress::UNDOING_REFRESH),
            (true, _, false) => Message::new(status::progress::REDOING_REFRESH),
            (false, true, true) => Message::new(status::progress::UNDOING).with_text("step", step),
            (false, true, false) => Message::new(status::progress::REDOING).with_text("step", step),
            (false, false, is_undo) => Message::new(if is_undo {
                status::progress::UNDOING_OF
            } else {
                status::progress::REDOING_OF
            })
            .with_text("step", step)
            .with("n", self.n_done + 1)
            .with("n_total", self.n_total),
        };
        message.resolve()
    }
}

/// What a job hands back.
struct JobResult {
    /// The history after the steps.
    history: EditHistory,
    /// The model after the steps.
    model: BlockMeshModel,
    /// The selection after the steps.
    selection: Selection,
    /// What each step did.
    outcomes: Vec<UndoOutcome>,
    /// The scene and check results of the new model, if a step changed it.
    refreshed: Option<(ModelScene, Vec<Report>)>,
}

/// An undo or redo running on a worker thread.
pub(super) struct HistoryJob {
    /// The worker; it hands back everything it took.
    worker: JoinHandle<JobResult>,
    /// What it is doing now.
    progress: Arc<Mutex<JobProgress>>,
    /// When it started, in egui's time (seconds).
    started_at: f64,
}

/// The undo or redo key while it is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum HistoryKeyHold {
    /// Pressed at `since`; acts when let go before [`LONG_PRESS_S`].
    Waiting {
        /// Undo or redo.
        action: InputAction,
        /// When it was pressed (egui time, seconds).
        since: f64,
    },
    /// Held long enough to open the History window; nothing more happens until it is let go.
    Consumed {
        /// Undo or redo.
        action: InputAction,
    },
}

impl HistoryKeyHold {
    /// The action of the held key.
    fn action(self) -> InputAction {
        match self {
            HistoryKeyHold::Waiting { action, .. } | HistoryKeyHold::Consumed { action } => action,
        }
    }
}

/// Runs `n_steps` undos (or redos) and refreshes what depends on the model; on the worker.
/// `surfaces` is the geometry read and the projections onto it worked out so far.
fn run_job(
    (mut history, mut model, mut selection): (EditHistory, BlockMeshModel, Selection),
    (is_undo, n_steps): (bool, usize),
    progress: &Mutex<JobProgress>,
    surfaces: (&CaseGeometry, &ProjectionCache),
) -> JobResult {
    let mut outcomes = Vec::with_capacity(n_steps);
    for k in 0..n_steps {
        let next_label = if is_undo {
            history.next_undo_label()
        } else {
            history.next_redo_label()
        };
        if let Ok(mut shared) = progress.lock() {
            shared.current_label = next_label;
            shared.n_done = k;
        }
        let outcome = if is_undo {
            history.undo(&mut model, &mut selection)
        } else {
            history.redo(&mut model, &mut selection)
        };
        match outcome {
            Some(outcome) => outcomes.push(outcome),
            None => break,
        }
    }
    if let Ok(mut shared) = progress.lock() {
        shared.n_done = n_steps;
    }
    let refreshed = outcomes.iter().any(|o| o.is_model_changed).then(|| {
        let preview = ProjectionPreview::new(surfaces.0, surfaces.1);
        (
            ModelScene::from_model_previewing(&model, Some(&preview)),
            check_reports(&model),
        )
    });
    JobResult {
        history,
        model,
        selection,
        outcomes,
        refreshed,
    }
}

impl ViewportApp {
    /// True while an undo or redo runs; the app takes no input then.
    pub fn is_busy(&self) -> bool {
        self.history.job.is_some()
    }

    /// Starts `n_steps` undos (`is_undo`) or redos on a worker thread. Ignored while a job
    /// runs; says so in a notice when there is nothing to undo or redo.
    pub(super) fn request_history_steps(&mut self, is_undo: bool, n_steps: usize, now: f64) {
        if self.history.job.is_some() || self.transform.drag.is_some() {
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        self.history.edits.note_selection(&self.pick.selection);
        let available = if is_undo {
            self.history.edits.position()
        } else {
            self.history.edits.labels().len() - self.history.edits.position()
        };
        let n_steps = n_steps.min(available);
        if n_steps == 0 {
            let message = Message::new(if is_undo {
                report::history::NOTHING_TO_UNDO
            } else {
                report::history::NOTHING_TO_REDO
            });
            self.messages.notices.post(Severity::Note, message);
            return;
        }
        let history = std::mem::take(&mut self.history.edits);
        let model = document.model.clone();
        let selection = self.pick.selection.clone();
        let progress = Arc::new(Mutex::new(JobProgress {
            n_total: n_steps,
            is_undo,
            ..JobProgress::default()
        }));
        let shared = Arc::clone(&progress);
        let (geometry, projections) = (
            Arc::clone(&self.geometry.case),
            Arc::clone(&self.geometry.projections),
        );
        let worker = std::thread::spawn(move || {
            run_job(
                (history, model, selection),
                (is_undo, n_steps),
                &shared,
                (&geometry, &projections),
            )
        });
        self.history.job = Some(HistoryJob {
            worker,
            progress,
            started_at: now,
        });
    }

    /// Takes over the result of a finished job: the model, history, selection, scene and
    /// check results, and says what was done. Keeps the UI polling while one runs.
    pub(super) fn poll_history_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.history.job else {
            return;
        };
        if !job.worker.is_finished() {
            ctx.request_repaint_after_secs(JOB_POLL_S);
            return;
        }
        let job = self.history.job.take().expect("checked above");
        let is_undo = job.progress.lock().map(|p| p.is_undo).unwrap_or(true);
        let result = match job.worker.join() {
            Ok(result) => result,
            Err(_) => {
                self.history.edits = EditHistory::new(&self.pick.selection);
                let message = Message::new(report::history::UNDO_FAILED);
                self.messages.notices.post(Severity::Error, message.clone());
                self.messages.reports.push(Report::new(
                    Severity::Error,
                    ReportSource::Program,
                    message,
                ));
                return;
            }
        };
        self.history.edits = result.history;
        self.pick.selection = result.selection;
        if let Some(document) = &mut self.document {
            document.model = result.model;
        }
        self.request_geometry();
        if let Some((scene, checks)) = result.refreshed {
            self.scene = scene;
            self.forget_undone_steps();
            self.scene.hide(self.hidden_elements());
            self.preview.commands = None;
            self.messages
                .reports
                .replace_source(ReportSource::Check, checks);
            self.drop_reports_about_gone_elements();
            self.messages.panel.clear_selection();
            self.pick.highlight = Highlight::default();
            self.pick.hovered = None;
            self.files.is_title_stale = true;
        }
        let (nothing_id, single_id, several_id, action) = if is_undo {
            (
                report::history::NOTHING_TO_UNDO,
                report::history::UNDONE,
                report::history::UNDONE_STEPS,
                InputAction::Undo,
            )
        } else {
            (
                report::history::NOTHING_TO_REDO,
                report::history::REDONE,
                report::history::REDONE_STEPS,
                InputAction::Redo,
            )
        };
        let message = match result.outcomes.as_slice() {
            [] => Message::new(nothing_id),
            [single] => Message::new(single_id)
                .with_text("step", single.label.clone())
                .with("hint", self.key_hint(ctx, action)),
            several => Message::new(several_id).with("n_steps", several.len()),
        };
        self.messages.notices.post(Severity::Note, message);
    }

    /// Intercepts the undo and redo keys among this frame's `key_actions`: a press starts a
    /// hold (repeats are ignored), which acts when the key is let go or opens the History
    /// window when held for [`LONG_PRESS_S`]. Presses while a job runs are dropped.
    pub(super) fn handle_history_keys(
        &mut self,
        key_actions: &mut Vec<InputAction>,
        ctx: &egui::Context,
    ) {
        let now = ctx.input(|i| i.time);
        for action in key_actions
            .iter()
            .filter(|a| matches!(a, InputAction::Undo | InputAction::Redo))
        {
            let is_same_key_held = self.history.key_hold.is_some_and(|h| h.action() == *action);
            if !is_same_key_held && self.history.job.is_none() {
                self.history.key_hold = Some(HistoryKeyHold::Waiting {
                    action: *action,
                    since: now,
                });
            }
        }
        key_actions.retain(|a| !matches!(a, InputAction::Undo | InputAction::Redo));
        let Some(hold) = self.history.key_hold else {
            return;
        };
        let is_key_down = self
            .settings
            .keymap
            .keys_of(hold.action())
            .any(|chord| ctx.input(|i| i.key_down(chord.key)));
        match hold {
            HistoryKeyHold::Waiting { action, .. } if !is_key_down => {
                self.history.key_hold = None;
                self.request_history_steps(action == InputAction::Undo, 1, now);
            }
            HistoryKeyHold::Waiting { action, since } if now - since >= LONG_PRESS_S => {
                self.history.key_hold = Some(HistoryKeyHold::Consumed { action });
                self.history.is_window_open = true;
            }
            HistoryKeyHold::Waiting { since, .. } => {
                ctx.request_repaint_after_secs((since + LONG_PRESS_S - now).max(0.0) as f32);
            }
            HistoryKeyHold::Consumed { .. } if !is_key_down => self.history.key_hold = None,
            HistoryKeyHold::Consumed { .. } => {}
        }
    }

    /// The banner of a job running longer than [`BUSY_BANNER_DELAY_S`]: a spinner and the
    /// step being processed, at the top of the viewport.
    pub(super) fn show_busy_banner(&self, ctx: &egui::Context) {
        let Some(job) = &self.history.job else {
            return;
        };
        let now = ctx.input(|i| i.time);
        if now - job.started_at < BUSY_BANNER_DELAY_S {
            return;
        }
        let text = job
            .progress
            .lock()
            .map(|p| p.banner_text())
            .unwrap_or_default();
        egui::Area::new(egui::Id::new("history_busy_banner"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 48.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new());
                        ui.label(text);
                    });
                });
            });
    }

    /// The History window: every kept step, the done ones first; a click jumps to the state
    /// after that step (the first row: before the oldest kept step). Hidden while a job runs.
    pub(super) fn show_history_window(&mut self, ctx: &egui::Context) {
        if !self.history.is_window_open || self.history.job.is_some() || self.document.is_none() {
            self.history.scrolled_to = None;
            return;
        }
        self.history.edits.note_selection(&self.pick.selection);
        let labels = self.history.edits.labels();
        let position = self.history.edits.position();
        let should_scroll = self.history.scrolled_to != Some(position);
        self.history.scrolled_to = Some(position);
        let mut target = None;
        let mut is_open = true;
        egui::Window::new(text_src::label(labels::history::HISTORY))
            .id(egui::Id::new("history_window"))
            .open(&mut is_open)
            .collapsible(false)
            .default_width(280.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                crate::ui::help::window_area(ui, text_src::help::history::WINDOW);
                ui.label(
                    egui::RichText::new(
                        Message::new(status::window::history::INTRO)
                            .with("n_kept", self.history.edits.limit())
                            .resolve(),
                    )
                    .weak(),
                );
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        if ui
                            .selectable_label(
                                position == 0,
                                text_src::label(labels::history::START_OLDEST_KEPT_STATE),
                            )
                            .clicked()
                        {
                            target = Some(0);
                        }
                        for (index, label) in labels.iter().enumerate() {
                            let is_done = index < position;
                            let row_text = Message::new(status::window::history::ROW)
                                .with("n", index + 1)
                                .with_text("step", label.clone())
                                .resolve();
                            let mut text = egui::RichText::new(row_text);
                            if !is_done {
                                text = text.weak();
                            }
                            let row = ui.selectable_label(position == index + 1, text);
                            if should_scroll && position == index + 1 {
                                row.scroll_to_me(Some(egui::Align::Center));
                            }
                            if row.clicked() {
                                target = Some(index + 1);
                            }
                        }
                    });
            });
        self.history.is_window_open = is_open;
        if let Some(target) = target
            && target != position
        {
            self.history.is_window_open = false;
            let now = ctx.input(|i| i.time);
            if target < position {
                self.request_history_steps(true, position - target, now);
            } else {
                self.request_history_steps(false, target - position, now);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_banner_names_the_step_and_counts_only_for_several() {
        let mut progress = JobProgress {
            current_label: Some(Message::new(status::step::MOVE_POINTS)),
            n_done: 0,
            n_total: 1,
            is_undo: true,
        };
        assert_eq!(progress.banner_text(), "Undoing: Move points");
        progress.n_total = 12;
        progress.n_done = 2;
        progress.is_undo = false;
        assert_eq!(progress.banner_text(), "Redoing: Move points (3/12)");
        progress.n_done = 12;
        assert_eq!(
            progress.banner_text(),
            "Redoing: updating the view and the check"
        );
    }
}
