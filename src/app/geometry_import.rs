//! Importing geometry (File > Import geometry…): STL and OBJ files as they are, STEP files
//! converted to triangles. The chosen file is read on a worker thread; the Geometry window
//! then says how large it is and asks for its unit, its name and, for a STEP file, how finely
//! to convert it, while the view shows its sharp edges where it would be. Import puts the
//! file into the case's geometry folder and adds the entry as one undoable step.

use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use diagnostics::Severity;
use dialects::openfoam14::{KNOWN_UNITS, metres_per_unit, unit_display_name};
use geometry::GeometryEntry;
use glam::DVec3;
use text_src::{Message, ReportId, help, labels, report, status};

use super::ViewportApp;
use crate::editing::regions::region_name_problem;
use crate::editing::step_marks::Mark;
use crate::input::shortcuts::InputAction;
use crate::project::geometry::{free_name, plan_added_surface, surface_file_entry};
use crate::project::geometry_import::{Converted, ReadFile, convert, read_for_import};
use crate::project::short_path;
use crate::reports::severity_colour;
use crate::ui::file_dialog::FileDialog;
use crate::ui::help::HelpHover;
use crate::ui::number_field::NumberField;
use crate::viewport::camera::CameraState;
use crate::viewport::scene::SELECTION_COLOUR;
use crate::viewport::screen_position;

/// Seconds between two looks at a file being read.
const JOB_POLL_S: f32 = 0.05;

/// What reading or converting a file gives.
type ReadResult = Result<ReadFile, Message<ReportId>>;

/// A file on its way into the case.
pub(super) struct GeometryImport {
    /// The file.
    path: PathBuf,
    /// The name of the new entry.
    pub(super) name: String,
    /// Metres per unit of the file.
    pub(super) metres_per_file_unit: f64,
    /// The largest deviation asked for of a STEP file, in its unit.
    pub(super) deviation: f64,
    /// What was read; none while it is read for the first time.
    pub(super) read: Option<ReadFile>,
    /// The thread that reads or converts.
    job: Option<JoinHandle<ReadResult>>,
}

impl ViewportApp {
    /// File > Import geometry…: asks for the file.
    pub(super) fn choose_geometry_to_import(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let folder = foam_io::geometry_folder_of(&document.case_folder);
        let start = if folder.is_dir() {
            folder
        } else {
            self.files.browse_folder.clone()
        };
        self.files.dialog = Some(FileDialog::for_adding_geometry(&start));
    }

    /// Starts reading the file at `path` to import it, and opens the Geometry window.
    pub(super) fn begin_geometry_import(&mut self, path: &Path) {
        let Some(document) = &self.document else {
            return;
        };
        let settings = document.model.settings();
        let taken: Vec<String> = settings.geometry.iter().map(|e| e.name.clone()).collect();
        let file_name = path.file_name().unwrap_or_default().to_string_lossy();
        let own = path.to_path_buf();
        self.geometry.import = Some(GeometryImport {
            path: path.to_path_buf(),
            name: free_name(&file_name, &taken),
            metres_per_file_unit: dialects::openfoam14::metres_per_dictionary_unit(
                &settings.scaling,
            ),
            deviation: 0.0,
            read: None,
            job: Some(std::thread::spawn(move || read_for_import(&own))),
        });
        self.geometry.is_window_open = true;
    }

    /// Takes over a file that is read or converted; keeps the window polling until then.
    pub(super) fn poll_geometry_import(&mut self, ctx: &egui::Context) {
        let Some(import) = &self.geometry.import else {
            return;
        };
        match &import.job {
            Some(job) if job.is_finished() => {
                let is_first = import.read.is_none();
                self.finish_reading_import();
                if is_first && self.geometry.import.is_some() {
                    // It may be far larger or smaller than what is in view.
                    self.handle_action(InputAction::FitAll, ctx);
                }
            }
            Some(_) => ctx.request_repaint_after_secs(JOB_POLL_S),
            None => {}
        }
    }

    /// Waits for the file being read or converted, if any, and takes it over.
    pub(super) fn finish_reading_import(&mut self) {
        let Some(import) = &mut self.geometry.import else {
            return;
        };
        let Some(job) = import.job.take() else {
            return;
        };
        let result = job.join().unwrap_or_else(|_| {
            Err(Message::new(report::geometry::NOTHING_READ).with("file", short_path(&import.path)))
        });
        match result {
            Ok(read) => {
                if let Some(Converted {
                    file, deviation, ..
                }) = &read.converted
                {
                    import.metres_per_file_unit = file.metres_per_unit();
                    import.deviation = *deviation;
                }
                import.read = Some(read);
            }
            Err(problem) => {
                self.messages.notices.post(
                    Severity::Warning,
                    Message::new(report::geometry::NOT_ADDED).with_text("problem", problem),
                );
                self.geometry.import = None;
            }
        }
    }

    /// The import in the Geometry window: what is read, and what is asked.
    pub(super) fn show_geometry_import(&mut self, ui: &mut egui::Ui) {
        let (factor, unit) = (self.metres_per_unit(), self.unit_label());
        let taken: Vec<String> = (self.document.iter())
            .flat_map(|d| &d.model.settings().geometry)
            .map(|entry| entry.name.clone())
            .collect();
        let Some(import) = &mut self.geometry.import else {
            return;
        };
        ui.label(egui::RichText::new(short_path(&import.path)).strong());
        let (mut is_applied, mut is_cancelled) = (false, false);
        let mut deviation = None;
        if let Some(read) = &import.read {
            let size = (read.bounds[1] - read.bounds[0]) * import.metres_per_file_unit / factor;
            let [x, y, z] = size.to_array().map(short_number);
            let triangles = Message::new(report::count::TRIANGLES).with("n", read.n_triangles);
            egui::Grid::new("geometry_import")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label(text_src::label(labels::geometry::FORMAT));
                    ui.label(read.format);
                    ui.end_row();
                    ui.label(text_src::label(labels::geometry::FILE_UNIT));
                    match &read.converted {
                        // A STEP file says what its numbers mean.
                        Some(_) => {
                            ui.label(unit_text(import.metres_per_file_unit))
                                .help(help::geometry::STEP_UNIT);
                        }
                        None => unit_choice(ui, &mut import.metres_per_file_unit),
                    }
                    ui.end_row();
                    ui.label(text_src::label(labels::geometry::SIZE))
                        .help(help::geometry::SIZE);
                    ui.label(format!("{x} × {y} × {z} {unit}"));
                    ui.end_row();
                    if read.converted.is_some() {
                        ui.label(text_src::label(labels::geometry::DEVIATION));
                        let shown = import.deviation * import.metres_per_file_unit / factor;
                        let mut typed = shown;
                        let changed = ui
                            .add_enabled(
                                import.job.is_none(),
                                NumberField::new(&mut typed)
                                    .range(1e-12..=f64::MAX)
                                    .speed(shown * 0.02)
                                    .max_decimals(9)
                                    .suffix(format!(" {unit}"))
                                    .length(),
                            )
                            .help(help::geometry::DEVIATION);
                        if changed.changed() {
                            import.deviation = typed * factor / import.metres_per_file_unit;
                        }
                        // Converting takes a moment: not at every step of a drag.
                        let is_settled = !changed.dragged() && !changed.has_focus();
                        let is_new = (read.converted.iter())
                            .any(|c| (c.deviation / import.deviation - 1.0).abs() > 1e-9);
                        if is_settled && is_new && import.job.is_none() {
                            deviation = Some(import.deviation);
                        }
                        ui.end_row();
                    }
                    ui.label("");
                    if import.job.is_some() {
                        ui.spinner();
                    } else {
                        ui.label(egui::RichText::new(triangles.resolve()).weak());
                    }
                    ui.end_row();
                    ui.label(text_src::label(labels::common::NAME));
                    ui.add(egui::TextEdit::singleline(&mut import.name).desired_width(160.0));
                    ui.end_row();
                });
            let name_problem = if taken.contains(&import.name) {
                Some(Message::new(report::geometry::NAME_TAKEN).with("name", &import.name))
            } else {
                region_name_problem(&import.name)
            };
            let n_missing = read.converted.as_ref().map_or(0, |c| c.n_missing);
            let missing = (n_missing > 0).then(|| {
                Message::new(report::geometry::FACES_MISSING).with_text(
                    "faces",
                    Message::new(report::count::FACES).with("n", n_missing),
                )
            });
            let warnings = (name_problem.iter()).chain(&missing).chain(&read.notes);
            for warning in warnings {
                let text = egui::RichText::new(warning.resolve()).small();
                ui.label(text.color(severity_colour(ui.visuals(), Severity::Warning)));
            }
            ui.horizontal(|ui| {
                is_applied = ui
                    .add_enabled(
                        import.job.is_none() && deviation.is_none() && name_problem.is_none(),
                        egui::Button::new(text_src::label(labels::geometry::IMPORT)),
                    )
                    .help(help::geometry::IMPORT)
                    .clicked();
                is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
            });
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(text_src::label(labels::geometry::READING_GEOMETRY));
            });
            is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
        }
        if let Some(deviation) = deviation {
            self.convert_import(deviation);
        }
        if is_applied {
            self.apply_geometry_import();
        } else if is_cancelled {
            self.geometry.import = None;
        }
    }

    /// Converts the STEP file being imported again, no farther than `deviation` (in its unit)
    /// from its faces.
    pub(super) fn convert_import(&mut self, deviation: f64) {
        let Some(import) = &mut self.geometry.import else {
            return;
        };
        let Some(converted) = import.read.as_ref().and_then(|r| r.converted.as_ref()) else {
            return;
        };
        let (file, path) = (converted.file.clone(), import.path.clone());
        import.deviation = deviation;
        import.job = Some(std::thread::spawn(move || convert(&file, deviation, &path)));
    }

    /// Puts the file being imported into the case and adds its entry (one undo step "Add
    /// geometry"). The file stays when the entry is undone.
    pub(super) fn apply_geometry_import(&mut self) {
        let (Some(import), Some(document)) = (&self.geometry.import, &self.document) else {
            return;
        };
        let Some(read) = &import.read else {
            return;
        };
        let settings = document.model.settings();
        let scale = dialects::openfoam14::metres_per_dictionary_unit(&settings.scaling);
        let refused = |problem: Message<ReportId>| {
            Message::new(report::geometry::NOT_ADDED).with_text("problem", problem)
        };
        let failed = |file: &Path, error: std::io::Error| {
            Message::new(report::geometry::NOT_ADDED_COPY_FAILED)
                .with("file", short_path(file))
                .with("error", error)
        };
        let entry = |file_name: &str| {
            surface_file_entry(
                import.name.clone(),
                file_name,
                import.metres_per_file_unit,
                scale,
            )
        };
        let placed: Result<(GeometryEntry, Option<Message<ReportId>>), _> = match &read.converted {
            Some(converted) => {
                let folder = foam_io::geometry_folder_of(&document.case_folder);
                write_new(&folder, &import.name, &converted.obj)
                    .map(|written| {
                        let file_name = written.file_name().unwrap_or_default().to_string_lossy();
                        let said = Message::new(report::geometry::FILE_CONVERTED)
                            .with("file", short_path(&import.path))
                            .with("copy", short_path(&written));
                        (entry(&file_name), Some(said))
                    })
                    .map_err(|error| failed(&folder, error))
            }
            None => plan_added_surface(&document.case_folder, &import.path, &[], scale)
                .map_err(refused)
                .and_then(|plan| {
                    let said = match &plan.copy {
                        Some((from, to)) => {
                            (to.parent().map_or(Ok(()), std::fs::create_dir_all))
                                .and_then(|()| std::fs::copy(from, to))
                                .map_err(|error| failed(from, error))?;
                            Some(
                                Message::new(report::geometry::FILE_COPIED)
                                    .with("file", short_path(from))
                                    .with("copy", short_path(to)),
                            )
                        }
                        None => None,
                    };
                    let file_name = import.path.file_name().unwrap_or_default();
                    Ok((entry(&file_name.to_string_lossy()), said))
                }),
        };
        let (entry, said) = match placed {
            Ok(placed) => placed,
            Err(problem) => {
                self.messages.notices.post(Severity::Warning, problem);
                return;
            }
        };
        let label = Message::new(status::step::ADD_GEOMETRY);
        let name = entry.name.clone();
        let is_done = self.take_mark(label, Mark::Geometry(entry));
        if is_done {
            self.geometry.import = None;
            self.view.options.show_geometry = true;
            let added = Message::new(report::geometry::GEOMETRY_ADDED).with("name", name);
            let message = diagnostics::joined_sentences([added].into_iter().chain(said));
            self.messages
                .notices
                .post(Severity::Note, message.expect("one sentence at least"));
        }
    }

    /// Draws the sharp edges of the file being imported where it would be.
    pub(super) fn draw_import_preview(
        &self,
        painter: &egui::Painter,
        camera: &CameraState,
        rect: egui::Rect,
    ) {
        let Some(import) = &self.geometry.import else {
            return;
        };
        let stroke = egui::Stroke::new(1.0, SELECTION_COLOUR);
        for ends in import.read.iter().flat_map(|read| &read.edges) {
            let [from, to] =
                ends.map(|p: DVec3| screen_position(camera, rect, p * import.metres_per_file_unit));
            if let (Some(from), Some(to)) = (from, to) {
                painter.line_segment([from, to], stroke);
            }
        }
    }

    /// The box Fit all shows, in metres: round the model and the file being imported, or
    /// round the geometry while there is no model.
    pub(super) fn bounds_to_fit(&self) -> Option<(DVec3, DVec3)> {
        let import = (self.geometry.import.as_ref()).and_then(|import| {
            let read = import.read.as_ref()?;
            let [low, high] = read.bounds.map(|p| p * import.metres_per_file_unit);
            Some((low, high))
        });
        let model = self.scene.bounds();
        if model.is_none() && import.is_none() {
            return self.geometry.layer.bounds();
        }
        (model.into_iter().chain(import)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }
}

/// Writes `text` as `<name>.obj` into `folder`, or as `<name>_2.obj` and so on if another file
/// has that name; one with the same content is used as it is.
fn write_new(folder: &Path, name: &str, text: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let mut n = 1;
    loop {
        let path = folder.join(match n {
            1 => format!("{name}.obj"),
            n => format!("{name}_{n}.obj"),
        });
        if !path.exists() {
            std::fs::write(&path, text)?;
            return Ok(path);
        }
        if std::fs::read(&path).is_ok_and(|there| there == text.as_bytes()) {
            return Ok(path);
        }
        n += 1;
    }
}

/// `number` with four digits that count.
fn short_number(number: f64) -> String {
    let rounded: f64 = format!("{number:.3e}").parse().unwrap_or(number);
    rounded.to_string()
}

/// The unit of `metres`, by name if it has one.
fn unit_text(metres: f64) -> String {
    (KNOWN_UNITS.iter())
        .find(|unit| is_unit(unit, metres))
        .map_or_else(
            || format!("{} m", short_number(metres)),
            |unit| unit_display_name(unit).to_string(),
        )
}

/// True if `unit` has `metres` metres.
fn is_unit(unit: &str, metres: f64) -> bool {
    metres_per_unit(unit).is_some_and(|m| (m / metres - 1.0).abs() < 1e-9)
}

/// A choice of the unit a file is written in.
fn unit_choice(ui: &mut egui::Ui, metres: &mut f64) {
    egui::ComboBox::from_id_salt("geometry_import_unit")
        .selected_text(unit_text(*metres))
        .show_ui(ui, |ui| {
            for unit in KNOWN_UNITS {
                let size = metres_per_unit(unit).unwrap_or(1.0);
                ui.selectable_value(metres, size, unit_display_name(unit));
            }
        })
        .response
        .help(help::geometry::FILE_UNIT);
}
