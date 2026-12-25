//! Reports component: the reports panel, short notices over the viewport
//! and the crash report written when the program stops unexpectedly.
//!
//! The report type itself lives in the GUI-free `diagnostics` crate.

pub mod crash;
pub mod error_dialog;
pub mod notice;

use crate::ui::help::HelpHover;
use diagnostics::{ReportList, Severity};
use text_src::{Message, help, labels};

/// Colour of a severity's label.
pub fn severity_colour(visuals: &egui::Visuals, severity: Severity) -> egui::Color32 {
    match severity {
        Severity::Error => visuals.error_fg_color,
        Severity::Warning => visuals.warn_fg_color,
        Severity::Note => visuals.weak_text_color(),
    }
}

/// What was done in the reports panel this frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PanelOutcome {
    /// The report clicked, so the caller can focus the element it is about.
    pub clicked: Option<usize>,
    /// Reports to dismiss: a line's report, or all of a group's.
    pub dismissed: Vec<usize>,
    /// True if the dismissed reports are to come back.
    pub restores_dismissed: bool,
}

/// A line's dismiss button; true if clicked.
fn dismiss_button(ui: &mut egui::Ui) -> bool {
    ui.small_button("×").help(help::reports::DISMISS).clicked()
}

/// State of the reports panel.
#[derive(Clone, Debug)]
pub struct ReportsPanel {
    /// Whether the panel is shown.
    pub is_open: bool,
    /// Which severities are listed: errors, warnings, notes.
    is_shown: [bool; 3],
    /// Whether similar reports are folded into one line.
    is_grouped: bool,
    /// The report last clicked.
    selected: Option<usize>,
}

impl Default for ReportsPanel {
    fn default() -> Self {
        Self {
            is_open: false,
            is_shown: [true, true, true],
            is_grouped: true,
            selected: None,
        }
    }
}

impl ReportsPanel {
    /// Position of a severity in the filter toggles.
    fn filter_slot(severity: Severity) -> usize {
        match severity {
            Severity::Error => 0,
            Severity::Warning => 1,
            Severity::Note => 2,
        }
    }

    /// Forgets the selection (for a newly opened dictionary).
    pub fn clear_selection(&mut self) {
        self.selected = None;
    }

    /// Draws the panel's contents (the reports not dismissed). Returns what was clicked:
    /// a report to focus, reports to dismiss, or the dismissed ones to bring back.
    pub fn show(&mut self, ui: &mut egui::Ui, reports: &ReportList) -> PanelOutcome {
        let counts = reports.counts();
        let mut outcome = PanelOutcome::default();
        let mut clicked = None;
        ui.horizontal(|ui| {
            ui.strong(text_src::label(labels::reports::REPORTS));
            ui.separator();
            for severity in Severity::MOST_SERIOUS_FIRST {
                let slot = Self::filter_slot(severity);
                let text = format!("{}s ({})", severity.label(), counts.of(severity));
                ui.toggle_value(&mut self.is_shown[slot], text)
                    .help(help::reports::FILTER_SEVERITY);
            }
            ui.separator();
            ui.checkbox(
                &mut self.is_grouped,
                text_src::label(labels::reports::GROUP_SIMILAR),
            );
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let n_dismissed = reports.n_dismissed();
                if reports.len() == n_dismissed {
                    ui.weak(text_src::label(labels::reports::NOTHING_TO_REPORT));
                }
                if self.is_grouped {
                    for group in reports.groups() {
                        let Some(first) = reports.get(group.report_indices[0]) else {
                            continue;
                        };
                        if !self.is_shown[Self::filter_slot(first.severity)] {
                            continue;
                        }
                        if group.report_indices.len() == 1 {
                            ui.horizontal(|ui| {
                                if dismiss_button(ui) {
                                    outcome.dismissed = group.report_indices.clone();
                                }
                                if self.report_row(ui, reports, group.report_indices[0]) {
                                    clicked = Some(group.report_indices[0]);
                                }
                            });
                            continue;
                        }
                        let header = Message::new(labels::reports::GROUP_HEADER)
                            .with("severity", first.severity.label())
                            .with("source", first.source.label())
                            .with_text("message", first.message.clone())
                            .with("n_similar", group.report_indices.len() - 1)
                            .resolve();
                        ui.horizontal(|ui| {
                            if dismiss_button(ui) {
                                outcome.dismissed = group.report_indices.clone();
                            }
                            ui.vertical(|ui| {
                                egui::CollapsingHeader::new(
                                    egui::RichText::new(header)
                                        .color(severity_colour(ui.visuals(), first.severity)),
                                )
                                .id_salt(("report_group", group.report_indices[0]))
                                .show(ui, |ui| {
                                    for index in &group.report_indices {
                                        if self.report_row(ui, reports, *index) {
                                            clicked = Some(*index);
                                        }
                                    }
                                });
                            });
                        });
                    }
                } else {
                    for index in 0..reports.len() {
                        let Some(report) = reports.get(index) else {
                            continue;
                        };
                        if reports.is_dismissed(report)
                            || !self.is_shown[Self::filter_slot(report.severity)]
                        {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            if dismiss_button(ui) {
                                outcome.dismissed = vec![index];
                            }
                            if self.report_row(ui, reports, index) {
                                clicked = Some(index);
                            }
                        });
                    }
                }
                if n_dismissed > 0 {
                    ui.add_space(4.0);
                    let text = Message::new(labels::reports::SHOW_DISMISSED)
                        .with("n", n_dismissed)
                        .resolve();
                    outcome.restores_dismissed = ui
                        .small_button(text)
                        .help(help::reports::SHOW_DISMISSED)
                        .clicked();
                }
            });
        if clicked.is_some() {
            self.selected = clicked;
        }
        outcome.clicked = clicked;
        outcome
    }

    /// One report as a clickable line. Returns true if it was clicked.
    fn report_row(&self, ui: &mut egui::Ui, reports: &ReportList, index: usize) -> bool {
        let Some(report) = reports.get(index) else {
            return false;
        };
        let mut text = egui::text::LayoutJob::default();
        text.append(
            report.severity.label(),
            0.0,
            egui::TextFormat {
                color: severity_colour(ui.visuals(), report.severity),
                ..Default::default()
            },
        );
        text.append(
            &format!(" [{}] ", report.source.label()),
            0.0,
            egui::TextFormat {
                color: ui.visuals().weak_text_color(),
                ..Default::default()
            },
        );
        text.append(
            &report.message.resolve(),
            0.0,
            egui::TextFormat {
                color: ui.visuals().text_color(),
                ..Default::default()
            },
        );
        let row = ui.selectable_label(self.selected == Some(index), text);
        let explanation = text_src::HelpId::explaining(report.message.id().key());
        let row = match (report.subject.is_some(), explanation) {
            (true, Some(explanation)) => {
                row.help_with_more(help::reports::SHOW_SUBJECT, explanation)
            }
            (true, None) => row.help(help::reports::SHOW_SUBJECT),
            (false, Some(explanation)) => row.help(explanation),
            (false, None) => row,
        };
        row.clicked()
    }
}
