//! Keeping the reports current: reports that settle by themselves leave the list, and the
//! reports the user dismissed are kept with the project.
//!
//! - A report about an element that no longer exists goes (the checks' own reports are
//!   replaced by every check anyway).
//! - A failed save of the settings or of the autosave goes once the same kind of save
//!   works.
//! - Dismissals are saved with the project when they change (by a dismissal, by bringing
//!   them back, or by a check that no longer makes a dismissed report).

use diagnostics::{Report, ReportSource};
use mesh_model::{BlockMeshModel, ElementKey};
use text_src::ReportId;

use super::ViewportApp;

impl ViewportApp {
    /// Records the outcome of a save of kind `kind` (its failure's report id): a failure is
    /// reported, a success takes earlier failures of that kind away.
    pub(super) fn settle_save(&mut self, kind: ReportId, problem: Option<Report>) {
        match problem {
            Some(problem) => self.messages.reports.push(problem),
            None => self.messages.reports.retain(|r| r.message.id() != kind),
        }
    }

    /// Takes away the reports (other than the checks') about an element that is gone from
    /// the model.
    pub(super) fn drop_reports_about_gone_elements(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let model = &document.model;
        self.messages.reports.retain(|report| {
            report.source == ReportSource::Check
                || report.subject.as_ref().is_none_or(|key| exists(model, key))
        });
    }

    /// Saves the dismissed reports with the project when they changed since last saved.
    pub(super) fn save_dismissals_if_changed(&mut self) {
        let keys = self.messages.reports.dismissed_keys();
        if keys == self.messages.saved_dismissals {
            return;
        }
        let Some(path) = self.document.as_ref().map(|d| d.path.clone()) else {
            return;
        };
        let problem = self.settings.session.save_dismissed_reports(&path, &keys);
        self.messages.saved_dismissals = keys;
        self.messages.reports.extend(problem);
    }
}

/// True if the element `key` names is in `model` (a patch, by its name; the settings always).
fn exists(model: &BlockMeshModel, key: &ElementKey) -> bool {
    match key {
        ElementKey::Vertex(id) => model.vertex(*id).is_some(),
        ElementKey::Line(id) => model.line(*id).is_some(),
        ElementKey::Face(id) => model.face(*id).is_some(),
        ElementKey::Block(id) => model.block(*id).is_some(),
        ElementKey::Patch(name) => model.patch(name).is_some(),
        _ => true,
    }
}
