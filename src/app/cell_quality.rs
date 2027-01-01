//! Working out the quality of the cells: while the Mesh quality dialog is open, a worker
//! thread makes the cells of the model as blockMesh would and works out checkMesh's values for
//! them ([`mesh_quality`]).
//!
//! Whenever the model or its geometry changes, what runs is told to stop, and once nothing
//! has changed for a moment the work starts anew. Until it is done the values from before
//! stay, marked as outdated. With the dialog closed nothing is worked out.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use mesh_model::BlockMeshModel;
use mesh_quality::{Limits, MeshQuality, QualityError, Surfaces, mesh_quality};

use super::ViewportApp;
use crate::project::geometry::CaseGeometry;

/// Seconds between two looks at the worker.
const JOB_POLL_S: f32 = 0.05;
/// Seconds without a change before the values of a changed model are worked out.
const PAUSE_S: f64 = 0.3;
/// The most cells that are worked out when asked for: beyond, the memory would run out.
pub(super) const MOST_CELLS: u64 = 50_000_000;

/// What the worker found.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum QualityOutcome {
    /// The values.
    Values(Box<MeshQuality>),
    /// The mesh has more cells, this many, than are worked out unasked.
    TooManyCells(u64),
    /// The blocks make no mesh: their cells do not meet, or something is missing.
    NoMesh,
    /// The worker gave up.
    Failed,
}

/// What the values are worked out of.
struct Source {
    model: Arc<BlockMeshModel>,
    geometry: Arc<CaseGeometry>,
}

impl Source {
    /// True if `model` and `geometry` are still these.
    fn is(&self, model: &BlockMeshModel, geometry: &Arc<CaseGeometry>) -> bool {
        Arc::ptr_eq(&self.geometry, geometry) && is_same_model(&self.model, model)
    }
}

/// True if the two models are the same. One with a coordinate that is no number is not equal
/// to itself; then what they print decides, so that it is not worked out over and over.
fn is_same_model(a: &BlockMeshModel, b: &BlockMeshModel) -> bool {
    let is_equal = |a: &BlockMeshModel, b: &BlockMeshModel| a == b;
    is_equal(a, b) || (!is_equal(a, a) && format!("{a:?}") == format!("{b:?}"))
}

/// The values being worked out on a worker thread.
struct QualityJob {
    worker: JoinHandle<QualityOutcome>,
    /// Tells the worker to stop.
    is_cancelled: Arc<AtomicBool>,
}

/// The quality of the cells, and the Mesh quality dialog.
pub(super) struct QualityState {
    /// True while the dialog is open.
    pub(super) is_window_open: bool,
    /// True if the worst cells are drawn in the view while it is.
    pub(super) shows_marks: bool,
    /// What was found last.
    pub(super) outcome: Option<QualityOutcome>,
    /// The most cells the user asked for in this dictionary, if more than usual.
    allowed_cells: u64,
    /// What was seen last.
    source: Option<Source>,
    /// When the work starts (egui's time), if it has to.
    starts_at: Option<f64>,
    job: Option<QualityJob>,
}

impl Default for QualityState {
    fn default() -> Self {
        Self {
            is_window_open: false,
            shows_marks: true,
            outcome: None,
            allowed_cells: 0,
            source: None,
            starts_at: None,
            job: None,
        }
    }
}

impl QualityState {
    /// True while the outcome is not that of the model as it is now.
    pub(super) fn is_outdated(&self) -> bool {
        self.starts_at.is_some() || self.job.is_some()
    }

    /// Tells the worker to stop, if one runs, and lets go of it.
    fn cancel(&mut self) {
        if let Some(job) = self.job.take() {
            job.is_cancelled.store(true, Ordering::Relaxed);
        }
    }

    /// Stops the work and drops what was found; the next look starts from nothing.
    fn drop_values(&mut self) {
        self.cancel();
        self.outcome = None;
        self.source = None;
        self.starts_at = None;
    }

    /// The same, and what was allowed: for another dictionary. The dialog stays as it is.
    pub(super) fn forget(&mut self) {
        self.drop_values();
        self.allowed_cells = 0;
    }

    /// Works out a mesh of `n_cells` too, at the next look.
    pub(super) fn allow(&mut self, n_cells: u64) {
        self.allowed_cells = n_cells.min(MOST_CELLS);
        self.starts_at = Some(f64::NEG_INFINITY);
    }

    /// Starts the worker on what was seen last.
    fn start(&mut self) {
        self.cancel();
        self.starts_at = None;
        let Some(source) = &self.source else {
            return;
        };
        let (model, geometry) = (source.model.clone(), source.geometry.clone());
        let mut limits = Limits::default();
        limits.max_cells = limits.max_cells.max(self.allowed_cells);
        let is_cancelled = Arc::new(AtomicBool::new(false));
        let flag = is_cancelled.clone();
        self.job = Some(QualityJob {
            worker: std::thread::spawn(move || work_out(&model, &geometry, &limits, &flag)),
            is_cancelled,
        });
    }

    /// Takes over what the worker found, waiting for it if it is not done.
    fn finish(&mut self) {
        if let Some(job) = self.job.take() {
            self.outcome = Some(job.worker.join().unwrap_or(QualityOutcome::Failed));
        }
    }
}

/// The worker's work: the quality of `model` with the surfaces of `geometry`.
fn work_out(
    model: &BlockMeshModel,
    geometry: &CaseGeometry,
    limits: &Limits,
    is_cancelled: &AtomicBool,
) -> QualityOutcome {
    let surfaces: Surfaces = (geometry.items().iter())
        .filter_map(|item| Some((item.name.clone(), item.surface()?.clone())))
        .collect();
    match mesh_quality(model, &surfaces, limits, is_cancelled) {
        Ok(quality) => QualityOutcome::Values(Box::new(quality)),
        Err(QualityError::TooManyCells(n)) => QualityOutcome::TooManyCells(n),
        Err(QualityError::CellsDisagree(_) | QualityError::Incomplete(_)) => QualityOutcome::NoMesh,
        Err(QualityError::Cancelled) => QualityOutcome::Failed,
    }
}

impl ViewportApp {
    /// Keeps the values those of the open model while the dialog is open: once a frame, before
    /// anything is drawn. During a drag the model changes with every frame, so it waits.
    pub(super) fn poll_quality_job(&mut self, ctx: &egui::Context) {
        let Some(document) = self
            .document
            .as_ref()
            .filter(|_| self.quality.is_window_open)
        else {
            self.quality.drop_values();
            return;
        };
        if self.is_busy() || self.transform.drag.is_some() {
            return;
        }
        let now = ctx.input(|i| i.time);
        let geometry = &self.geometry.case;
        let source = self.quality.source.as_ref();
        if !source.is_some_and(|source| source.is(&document.model, geometry)) {
            // What is seen for the first time is worked out at once.
            let pause = if source.is_some() { PAUSE_S } else { 0.0 };
            self.quality.cancel();
            self.quality.source = Some(Source {
                model: Arc::new(document.model.clone()),
                geometry: geometry.clone(),
            });
            self.quality.starts_at = Some(now + pause);
        }
        match self.quality.starts_at {
            // The surfaces come first; reading them keeps the window awake.
            Some(_) if self.is_reading_geometry() => {}
            Some(at) if now < at => ctx.request_repaint_after_secs((at - now) as f32),
            Some(_) => self.quality.start(),
            None => {}
        }
        match &self.quality.job {
            Some(job) if job.worker.is_finished() => self.quality.finish(),
            Some(_) => ctx.request_repaint_after_secs(JOB_POLL_S),
            None => {}
        }
    }

    /// Works out the values of the open model now, as an open dialog does in time (for tests
    /// and pictures).
    #[cfg(any(test, feature = "screenshots"))]
    pub(super) fn finish_quality_job(&mut self) {
        if self.quality.starts_at.is_some() {
            self.quality.start();
        }
        self.quality.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_start_and_closing_tell_the_worker_to_stop() {
        let mut state = QualityState::default();
        let source = || Source {
            model: Arc::default(),
            geometry: Arc::default(),
        };
        state.source = Some(source());
        state.start();
        let first = state.job.as_ref().unwrap().is_cancelled.clone();
        state.start();
        assert!(first.load(Ordering::Relaxed), "the one before");
        let second = state.job.as_ref().unwrap().is_cancelled.clone();
        assert!(!second.load(Ordering::Relaxed));
        state.forget();
        assert!(second.load(Ordering::Relaxed) && !state.is_outdated());
    }

    #[test]
    fn a_model_is_the_same_as_its_copy() {
        let model = BlockMeshModel::default();
        assert!(is_same_model(&model, &model.clone()));
    }
}
