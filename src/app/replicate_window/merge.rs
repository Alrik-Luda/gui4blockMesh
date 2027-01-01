//! The Merge points window.

use crate::app::ViewportApp;
use crate::app::replicate_window::fields::vector_fields;
use crate::editing::replicate::{MergeTarget, commands_to_merge_points, commands_to_merge_within};
use crate::selection::{ElementKind, Selection};
use crate::ui::number_field::NumberField;
use diagnostics::Severity;
use glam::DVec3;
use mesh_model::VertexId;
use std::collections::BTreeSet;
use text_src::{Message, labels, report, status};

/// The Merge points window's state.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) struct MergeWindow {
    /// The selected points.
    pub(in crate::app) points: Vec<VertexId>,
    /// 0: keep one point where it is (`kept`), 1: the centroid, 2: a typed position,
    /// 3: every pair within the tolerance.
    pub(in crate::app) how: usize,
    /// The point kept where it is.
    pub(in crate::app) kept: usize,
    /// The typed position (metres).
    pub(in crate::app) position: DVec3,
    /// The tolerance (metres).
    pub(in crate::app) tolerance: f64,
}

/// The merge distance the Merge points window starts with, as a share of the model's size:
/// generous, as the user picked the points to merge.
pub(super) const MERGE_DISTANCE_SHARE: f64 = 1e-3;

impl ViewportApp {
    /// Mesh > Merge points…: opens the window on the selected points (two or more).
    pub(in crate::app) fn open_merge_window(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let points: Vec<VertexId> = self.pick.selection.points().iter().copied().collect();
        if points.len() < 2 {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::replicate::SELECT_POINTS_TO_MERGE),
            );
            return;
        }
        let position = points
            .iter()
            .filter_map(|p| document.model.vertex(*p))
            .map(|v| v.world_position)
            .sum::<DVec3>()
            / points.len() as f64;
        let tolerance = self
            .document
            .as_ref()
            .map_or(1.0, |document| mesh_model::model_scale(&document.model))
            * MERGE_DISTANCE_SHARE;
        self.close_tool_windows();
        self.windows.merge = Some(MergeWindow {
            points,
            how: 0,
            kept: 0,
            position,
            tolerance,
        });
    }

    /// The Merge points window.
    pub(in crate::app) fn show_merge_window(
        &mut self,
        ctx: &egui::Context,
        dock: Option<&mut egui::Ui>,
    ) {
        let (Some(mut window), Some(document)) = (self.windows.merge.clone(), &self.document)
        else {
            return;
        };
        let unit = self.unit_label();
        let factor = self.metres_per_unit();
        let label_of = |id: VertexId| {
            crate::viewport::scene::point_label(
                id,
                document.model.vertex(id).and_then(|v| v.name.as_deref()),
            )
        };
        let (mut is_open, mut is_applied, mut is_cancelled) = (true, false, false);
        crate::app::side_panel::Dialog::new(
            "merge_window",
            text_src::label(labels::replicate::MERGE_POINTS),
            text_src::help::merge_points::WINDOW,
        )
        .show(ctx, dock, &mut is_open, |ui| {
            ui.label(
                egui::RichText::new(
                    Message::new(status::window::merge::SELECTED)
                        .with_text(
                            "points",
                            Message::new(report::count::POINTS).with("n", window.points.len()),
                        )
                        .resolve(),
                )
                .small()
                .weak(),
            );
            ui.radio_value(
                &mut window.how,
                0,
                text_src::label(labels::replicate::INTO_ONE_OF_THEM_WHERE),
            );
            if window.how == 0 {
                egui::ComboBox::from_id_salt("merge_kept")
                    .selected_text(label_of(window.points[window.kept]))
                    .show_ui(ui, |ui| {
                        for (i, id) in window.points.iter().enumerate() {
                            ui.selectable_value(&mut window.kept, i, label_of(*id));
                        }
                    });
            }
            ui.radio_value(
                &mut window.how,
                1,
                text_src::label(labels::replicate::INTO_ONE_IN_THEIR_MIDDLE),
            );
            ui.radio_value(
                &mut window.how,
                2,
                text_src::label(labels::replicate::INTO_ONE_AT_POSITION),
            );
            if window.how == 2 {
                vector_fields(ui, &mut window.position, factor, &unit);
            }
            ui.radio_value(
                &mut window.how,
                3,
                text_src::label(labels::replicate::ONLY_THOSE_CLOSER_THAN),
            );
            if window.how == 3 {
                let mut shown = window.tolerance / factor;
                if ui
                    .add(
                        NumberField::new(&mut shown)
                            .range(0.0..=f64::MAX)
                            .speed(0.001)
                            .max_decimals(9)
                            .suffix(format!(" {unit}"))
                            .length(),
                    )
                    .changed()
                {
                    window.tolerance = shown * factor;
                }
            }
            ui.horizontal(|ui| {
                is_applied = ui.button(text_src::label(labels::common::APPLY)).clicked();
                is_cancelled = ui.button(text_src::label(labels::common::CANCEL)).clicked();
            });
        });
        if !is_open || is_cancelled {
            self.windows.merge = None;
            return;
        }
        self.windows.merge = Some(window);
        if is_applied {
            self.apply_merge_window();
        }
    }

    /// Applies the Merge points window as one undo step; the kept points stay selected.
    pub(in crate::app) fn apply_merge_window(&mut self) {
        let (Some(window), Some(document)) = (self.windows.merge.clone(), &self.document) else {
            return;
        };
        let model = &document.model;
        if window.points.iter().any(|p| model.vertex(*p).is_none()) {
            self.windows.merge = None;
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::replicate::MERGE_POINTS_GONE),
            );
            return;
        }
        let result = if window.how == 3 {
            let scope: BTreeSet<VertexId> = window.points.iter().copied().collect();
            commands_to_merge_within(model, &scope, window.tolerance)
        } else {
            let mut order = window.points.clone();
            let kept = order.remove(window.kept.min(order.len() - 1));
            order.insert(0, kept);
            let target = match window.how {
                1 => MergeTarget::Centroid,
                2 => MergeTarget::At(window.position),
                _ => MergeTarget::First,
            };
            commands_to_merge_points(model, &order, target)
        };
        let merge = match result {
            Ok(merge) => merge,
            Err(problem) => {
                self.messages.notices.post(
                    Severity::Warning,
                    Message::new(report::replicate::NOT_MERGED).with_text("problem", problem),
                );
                return;
            }
        };
        self.windows.merge = None;
        if merge.n_merged == 0 {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::replicate::NOTHING_TO_MERGE),
            );
            return;
        }
        let mut selection = Selection::default();
        let kept: Vec<Vec<VertexId>> = merge.kept.iter().map(|p| vec![*p]).collect();
        selection.replace_all(ElementKind::Point, &kept);
        let is_done = self.take_step(window.step());
        if is_done {
            self.messages.notices.post(
                Severity::Note,
                Message::new(report::replicate::POINTS_MERGED).with_text(
                    "points",
                    Message::new(report::count::POINTS).with("n", merge.n_merged),
                ),
            );
        }
    }
}
