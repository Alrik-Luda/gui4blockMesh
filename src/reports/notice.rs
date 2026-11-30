//! Short notices in the corner of the viewport: "Opened …", "Could not export …".

use diagnostics::Severity;

use super::severity_colour;
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};

/// Seconds an error notice stays (it can be clicked away earlier).
const ERROR_NOTICE_SECONDS: f64 = 10.0;
/// Seconds any other notice stays.
const NOTICE_SECONDS: f64 = 5.0;
/// Widest a notice gets, in points.
const NOTICE_MAX_WIDTH: f32 = 420.0;

/// One notice.
#[derive(Clone, Debug, PartialEq)]
struct Notice {
    severity: Severity,
    text: String,
    /// When it was first shown (input time in seconds); set on the first frame it appears.
    shown_at: Option<f64>,
}

/// The notice currently shown, if any. A new notice replaces the old one.
#[derive(Clone, Debug, Default)]
pub struct Notices {
    current: Option<Notice>,
}

impl Notices {
    /// Shows `text` from the next frame on.
    pub fn post(&mut self, severity: Severity, text: impl Into<String>) {
        self.current = Some(Notice {
            severity,
            text: text.into(),
            shown_at: None,
        });
    }

    /// Removes the notice now (for example when what it is about was closed).
    pub fn clear(&mut self) {
        self.current = None;
    }

    /// The text shown now, if any (for tests and the window title).
    pub fn current_text(&self) -> Option<&str> {
        self.current.as_ref().map(|n| n.text.as_str())
    }

    /// Draws the notice at the top of the information side of the viewport, below what is
    /// already there, and removes it when its time is up or it is clicked.
    pub fn show(&mut self, ctx: &egui::Context, overlay: &mut OverlayLayout) {
        let Some(notice) = &mut self.current else {
            return;
        };
        let now = ctx.input(|i| i.time);
        let shown_at = *notice.shown_at.get_or_insert(now);
        let lifetime = if notice.severity == Severity::Error {
            ERROR_NOTICE_SECONDS
        } else {
            NOTICE_SECONDS
        };
        let remaining = shown_at + lifetime - now;
        if remaining <= 0.0 {
            self.current = None;
            return;
        }
        ctx.request_repaint_after_secs(remaining as f32);
        let id = egui::Id::new("notice");
        let place = overlay.place_area(ctx, id, OverlaySide::Information, OverlayEdge::Top);
        let mut is_dismissed = false;
        egui::Area::new(id)
            .order(egui::Order::Foreground)
            .fixed_pos(place.min)
            .show(ctx, |ui| {
                let frame = egui::Frame::popup(ui.style());
                let response = frame
                    .show(ui, |ui| {
                        ui.set_max_width(NOTICE_MAX_WIDTH);
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(
                                severity_colour(ui.visuals(), notice.severity),
                                notice.severity.label(),
                            );
                            ui.label(&notice.text);
                        });
                    })
                    .response
                    .interact(egui::Sense::click());
                if response.on_hover_text("Click to close").clicked() {
                    is_dismissed = true;
                }
            });
        if is_dismissed {
            self.current = None;
        }
    }
}
