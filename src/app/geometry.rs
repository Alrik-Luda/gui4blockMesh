//! The surfaces of the open dictionary's geometry: read from the case on a worker thread
//! whenever a dictionary opens or its geometry entries change, so a large surface file never
//! holds up the window (see [`crate::project::geometry`] for what is read and from where),
//! then drawn see-through in the viewport ([`crate::viewport::geometry`]). View > Geometry
//! surfaces (`Alt+G`) switches them all on or off; the Geometry window lists them with what
//! they were read from and switches each one.

use crate::project::geometry::GeometryItem;
use crate::ui::help::HelpHover;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;

use diagnostics::{Report, ReportSource, Severity};
use geometry::GeometryEntry;
use glam::DVec3;

use super::ViewportApp;
use crate::input::shortcuts::InputAction;
use crate::project::geometry::{CaseGeometry, GeometryState};
use crate::project::short_path;
use crate::viewport::geometry::{PreparedSurface, prepare_surfaces};
use crate::viewport::scene::{ModelScene, ProjectionPreview};
use text_src::{Message, help, labels, report, status};

/// Seconds between two looks at a running geometry job.
const JOB_POLL_S: f32 = 0.05;

/// What a geometry job hands back: the surfaces, what there is to report, and the surfaces
/// in drawing form.
type GeometryResult = (CaseGeometry, Vec<Report>, Vec<PreparedSurface>);

/// Reads the geometry of `entries` from the case and prepares it for drawing, with planes
/// sized for a model inside `model_bounds`.
fn read_geometry(
    case_folder: &std::path::Path,
    entries: &[GeometryEntry],
    model_bounds: Option<(DVec3, DVec3)>,
) -> GeometryResult {
    let (geometry, reports) = CaseGeometry::load(case_folder, entries);
    let prepared = prepare_surfaces(&geometry, model_bounds);
    (geometry, reports, prepared)
}

/// The geometry of a case being read on a worker thread.
pub(super) struct GeometryJob {
    worker: JoinHandle<GeometryResult>,
    /// The case it reads from.
    case_folder: PathBuf,
    /// The entries it reads.
    entries: Vec<GeometryEntry>,
}

/// What a geometry entry was read from, with the triangles drawn if they are `n_drawn` stand-ins,
/// or why it is not shown.
fn show_geometry_detail(ui: &mut egui::Ui, state: &GeometryState, n_drawn: Option<usize>) {
    let detail = match state {
        GeometryState::Ready {
            source: Some(source),
            ..
        } => {
            let triangles = Message::new(report::count::TRIANGLES).with("n", source.n_triangles);
            let message = match n_drawn {
                Some(n) => Message::new(status::window::geometry::FILE_STAND_IN).with("n_drawn", n),
                None => Message::new(status::window::geometry::FILE),
            };
            message
                .with("file", short_path(&source.path))
                .with("format", source.format.label())
                .with_text("triangles", triangles)
        }
        GeometryState::Ready { source: None, .. } => return,
        GeometryState::NotShown => Message::new(status::window::geometry::NOT_SHOWN_TYPE),
        GeometryState::Failed(problem) => {
            Message::new(status::window::geometry::NOT_SHOWN).with_text("problem", problem.clone())
        }
    };
    ui.horizontal(|ui| {
        ui.add_space(20.0);
        let text = egui::RichText::new(detail.resolve()).small();
        ui.label(match state {
            GeometryState::Failed(_) => text.color(ui.visuals().warn_fg_color),
            _ => text.weak(),
        });
    });
}

impl ViewportApp {
    /// The surfaces of the open dictionary's geometry, as far as they are read.
    pub fn geometry(&self) -> &CaseGeometry {
        &self.geometry.case
    }

    /// True while the geometry of the open dictionary is being read.
    pub fn is_reading_geometry(&self) -> bool {
        self.geometry.job.is_some()
    }

    /// Makes sure the geometry read is that of the open dictionary: starts reading on a
    /// worker thread when the dictionary, its case or its geometry entries are new, and
    /// drops what was read when there is no dictionary. Cheap when nothing changed.
    pub(super) fn request_geometry(&mut self) {
        let Some(document) = &self.document else {
            self.geometry.job = None;
            if !self.geometry.case.is_empty() {
                self.take_geometry((CaseGeometry::default(), Vec::new(), Vec::new()));
            }
            return;
        };
        let model_bounds = self.scene.bounds();
        let case_folder = &document.case_folder;
        let entries = &document.model.settings().geometry;
        if self.geometry.case.is_for(case_folder, entries) {
            self.geometry.job = None;
            self.geometry
                .layer
                .follow_model(&self.geometry.case, model_bounds);
            return;
        }
        if self
            .geometry
            .job
            .as_ref()
            .is_some_and(|job| job.case_folder == *case_folder && job.entries == *entries)
        {
            return;
        }
        if entries.is_empty() {
            self.geometry.job = None;
            let result = read_geometry(case_folder, entries, model_bounds);
            self.take_geometry(result);
            return;
        }
        let (folder, list) = (case_folder.clone(), entries.clone());
        self.geometry.job = Some(GeometryJob {
            worker: std::thread::spawn(move || read_geometry(&folder, &list, model_bounds)),
            case_folder: case_folder.clone(),
            entries: entries.clone(),
        });
    }

    /// Takes over the geometry of a finished job; keeps the window polling while one runs.
    pub(super) fn poll_geometry_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.geometry.job else {
            return;
        };
        if job.worker.is_finished() {
            self.finish_geometry_job();
        } else {
            ctx.request_repaint_after_secs(JOB_POLL_S);
        }
    }

    /// Waits for the geometry being read, if any, and takes it over.
    pub fn finish_geometry_job(&mut self) {
        let Some(job) = self.geometry.job.take() else {
            return;
        };
        match job.worker.join() {
            Ok(result) => {
                self.take_geometry(result);
                self.note_geometry_read();
            }
            Err(_) => {
                let message = Message::new(report::geometry::GEOMETRY_UNREADABLE);
                self.messages.notices.post(Severity::Error, message.clone());
                self.messages.reports.replace_source(
                    ReportSource::Geometry,
                    [Report::new(Severity::Error, ReportSource::Program, message)],
                );
            }
        }
    }

    /// The scene of `model`, with what it projects onto geometry put where blockMesh will
    /// put it, as far as the surfaces are read.
    pub(super) fn scene_of(&self, model: &mesh_model::BlockMeshModel) -> ModelScene {
        let preview = ProjectionPreview::new(&self.geometry.case, &self.geometry.projections);
        let mut scene = ModelScene::from_model_previewing(model, Some(&preview));
        scene.hide(self.hidden_elements());
        scene
    }

    /// Makes the geometry of `result` the geometry shown, with its reports as all there is
    /// to say about it, and draws the model's projections onto it.
    fn take_geometry(&mut self, result: GeometryResult) {
        let (geometry, reports, prepared) = result;
        // Without surfaces, before and now, the scene stays as it is.
        let is_scene_changed = !(self.geometry.case.is_empty() && geometry.is_empty());
        self.geometry.case = Arc::new(geometry);
        self.geometry.projections = Arc::default();
        if is_scene_changed && let Some(document) = &self.document {
            self.scene = self.scene_of(&document.model);
            self.preview.commands = None;
        }
        self.geometry
            .layer
            .set_surfaces(prepared, &self.geometry.case, self.scene.bounds());
        self.messages
            .reports
            .replace_source(ReportSource::Geometry, reports);
    }

    /// View > Geometry surfaces: shows or hides all of them, and says so.
    pub(super) fn toggle_geometry(&mut self, ctx: &egui::Context) {
        self.view.options.show_geometry = !self.view.options.show_geometry;
        let hint = self.key_hint(ctx, InputAction::ToggleGeometry);
        let n_surfaces = self.geometry.layer.surfaces().len();
        let message_id = match (self.view.options.show_geometry, n_surfaces) {
            (true, 0) if self.is_reading_geometry() => report::view::SURFACES_SHOWN_READING,
            (true, 0) => report::view::SURFACES_SHOWN_NONE,
            (true, _) => report::view::SURFACES_SHOWN,
            (false, _) => report::view::SURFACES_HIDDEN,
        };
        self.messages
            .notices
            .post(Severity::Note, Message::new(message_id).with("hint", hint));
    }

    /// An entry of the Geometry window: its colour, a switch if it is drawn, and its type. The
    /// switch's new state, if it was used.
    fn show_geometry_row(
        &self,
        ui: &mut egui::Ui,
        item: &GeometryItem,
        position: Option<usize>,
        is_enabled: bool,
    ) -> Option<bool> {
        let row = ui.horizontal(|ui| {
            let mut switched = None;
            if let Some(index) = position {
                let mut is_shown = self.geometry.layer.is_shown(index);
                let colour = self.geometry.layer.colour_of(index);
                let (swatch, _) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().rect_filled(swatch, 2.0, colour);
                let switch = egui::Checkbox::new(&mut is_shown, &item.name);
                if ui.add_enabled(is_enabled, switch).changed() {
                    switched = Some(is_shown);
                }
            } else {
                ui.add_space(20.0);
                ui.weak(&item.name);
            }
            ui.weak(&item.type_word);
            switched
        });
        row.inner
    }

    /// The Geometry window: every geometry entry with its colour, what it was read from or
    /// why it is not shown, and a switch for each surface.
    pub(super) fn show_geometry_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        if !self.geometry.is_window_open || self.document.is_none() {
            self.geometry.import = None;
            return;
        }
        if self.geometry.import.is_some() {
            let mut is_open = true;
            super::side_panel::Dialog::new(
                "geometry_window",
                text_src::label(labels::geometry::IMPORT_GEOMETRY),
                text_src::help::geometry::IMPORT_WINDOW,
            )
            .show(ctx, dock, &mut is_open, |ui| {
                self.show_geometry_import(ui);
            });
            if !is_open {
                self.geometry.import = None;
            }
            return;
        }
        let geometry = Arc::clone(&self.geometry.case);
        let mut is_open = true;
        let mut shows_all = self.view.options.show_geometry;
        let mut switched: Vec<(usize, bool)> = Vec::new();
        let mut wants_file = false;
        super::side_panel::Dialog::new(
            "geometry_window",
            text_src::label(labels::geometry::GEOMETRY),
            text_src::help::geometry::WINDOW,
        )
        .show(ctx, dock, &mut is_open, |ui| {
            ui.label(
                egui::RichText::new(text_src::label(
                    labels::geometry::DICTIONARY_S_GEOMETRY_ENTRIES_READ,
                ))
                .small()
                .weak(),
            );
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut shows_all,
                    text_src::label(labels::geometry::SHOW_SURFACES),
                );
                if ui
                    .button(text_src::label(labels::geometry::ADD_SURFACE_FILE))
                    .help(help::geometry::ADD_SURFACE_FILE)
                    .clicked()
                {
                    wants_file = true;
                }
            });
            ui.separator();
            if self.is_reading_geometry() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(text_src::label(labels::geometry::READING_GEOMETRY));
                });
            } else if geometry.is_empty() {
                ui.label(
                    egui::RichText::new(text_src::label(
                        labels::geometry::THIS_DICTIONARY_HAS_NO_GEOMETRY,
                    ))
                    .weak(),
                );
            }
            for item in geometry.items() {
                let position = self.geometry.layer.position_of(&item.name);
                let switch = self.show_geometry_row(ui, item, position, shows_all);
                switched.extend(position.zip(switch));
                let n_drawn =
                    position.and_then(|i| self.geometry.layer.surfaces()[i].n_stand_in_triangles());
                show_geometry_detail(ui, &item.state, n_drawn);
            }
        });
        if shows_all != self.view.options.show_geometry {
            self.view.options.show_geometry = shows_all;
        }
        for (index, is_shown) in switched {
            self.geometry.layer.set_shown(index, is_shown);
        }
        self.geometry.is_window_open = is_open;
        if wants_file {
            self.choose_geometry_to_import();
        }
    }

    /// Says in a notice what was read from files and how many problems the reports list;
    /// nothing when the entries are shapes that needed no file and gave no problem.
    fn note_geometry_read(&mut self) {
        let geometry = Arc::clone(&self.geometry.case);
        let n_shown = geometry
            .items()
            .iter()
            .filter(|item| item.surface().is_some())
            .count();
        let (mut n_errors, mut n_warnings) = (0, 0);
        for report in self.messages.reports.iter() {
            if report.source == ReportSource::Geometry {
                match report.severity {
                    Severity::Error => n_errors += 1,
                    Severity::Warning => n_warnings += 1,
                    Severity::Note => {}
                }
            }
        }
        let n_triangles = geometry.n_file_triangles();
        if n_triangles == 0 && n_errors + n_warnings == 0 {
            return;
        }
        let severity = if n_errors > 0 {
            Severity::Error
        } else if n_warnings > 0 {
            Severity::Warning
        } else {
            Severity::Note
        };
        let n_problems = n_errors + n_warnings;
        if n_problems > 0 {
            self.messages.panel.is_open = true;
        }
        let message_id = match (n_triangles > 0, n_problems > 0) {
            (false, false) => report::geometry::READ,
            (true, false) => report::geometry::READ_TRIANGLES,
            (false, true) => report::geometry::READ_PROBLEMS,
            (true, true) => report::geometry::READ_TRIANGLES_PROBLEMS,
        };
        let mut message = Message::new(message_id).with("n_shown", n_shown).with_text(
            "entries",
            Message::new(report::count::ENTRIES).with("n", geometry.items().len()),
        );
        if n_triangles > 0 {
            message = message.with_text(
                "triangles",
                Message::new(report::count::TRIANGLES).with("n", n_triangles),
            );
        }
        if n_problems > 0 {
            message = message.with_text(
                "problems",
                Message::new(report::count::PROBLEMS).with("n", n_problems),
            );
        }
        self.messages.notices.post(severity, message);
    }
}
