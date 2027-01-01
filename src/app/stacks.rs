//! The stack disc: picking among points, lines or faces that lie exactly on
//! top of each other.
//!
//! Each stack carries a small ring in the viewport. Resting the cursor on the ring for
//! [`DISC_DELAY_S`] (no button held, no camera move, no drag) fans the stack out on a pale,
//! translucent disc of fixed screen size: its members on a ring with their names and spokes
//! to the true position. A click picks a member with the usual rules: a plain click makes it
//! the selection and closes the disc, `Shift` + click adds or takes it out and keeps the
//! disc open for more. Moving off the disc, `Esc` or a camera move closes it. A click on the
//! stack without waiting picks its first member, the one with the lowest id.

use std::f32::consts::TAU;

use super::ViewportApp;
use crate::selection::{ElementKind, PickKinds, SelectionFilter};
use crate::viewport::camera::CameraState;
use crate::viewport::panes::PaneId;
use crate::viewport::scene::{SELECTION_COLOUR, SceneStack, face_label, line_label, point_label};

/// Seconds the cursor must rest on a stack before its disc opens.
pub(super) const DISC_DELAY_S: f64 = 0.8;
/// Radius of the ring the members sit on, for up to eight members, in pixels.
const MEMBER_RING_RADIUS_PX: f32 = 28.0;
/// Space between the members' ring and the disc's edge, in pixels.
const DISC_MARGIN_PX: f32 = 20.0;
/// Radius of a member's dot, in pixels.
const MEMBER_DOT_RADIUS_PX: f32 = 5.0;
/// How close to a member's dot a click must be to pick it, in pixels.
const MEMBER_PICK_RADIUS_PX: f32 = 10.0;

/// The cursor resting on a stack, waiting for the disc.
#[derive(Clone, Debug, PartialEq)]
struct StackHover {
    pane: PaneId,
    stack: usize,
    since: f64,
    camera: CameraState,
}

/// An open disc.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct OpenDisc {
    pane: PaneId,
    /// The stack as it was when the disc opened (a rebuilt scene may renumber stacks).
    stack: SceneStack,
    /// The disc's centre: where the stack's ring is on screen.
    centre: egui::Pos2,
    /// The pane's camera when it opened; a camera move closes the disc.
    camera: CameraState,
}

impl OpenDisc {
    /// The radius of the members' ring: wider for more than eight members.
    fn ring_radius(&self) -> f32 {
        MEMBER_RING_RADIUS_PX.max(self.stack.members.len() as f32 * 5.5)
    }

    /// The disc's radius.
    fn radius(&self) -> f32 {
        self.ring_radius() + DISC_MARGIN_PX
    }

    /// Where member `index` sits on screen, the first at the top, going clockwise.
    pub(super) fn member_position(&self, index: usize) -> egui::Pos2 {
        let angle = -TAU / 4.0 + TAU * index as f32 / self.stack.members.len() as f32;
        self.centre + egui::vec2(angle.cos(), angle.sin()) * self.ring_radius()
    }

    /// The member under `pointer`, if any.
    fn member_at(&self, pointer: egui::Pos2) -> Option<usize> {
        (0..self.stack.members.len())
            .map(|i| (self.member_position(i).distance(pointer), i))
            .filter(|(distance, _)| *distance <= MEMBER_PICK_RADIUS_PX)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i)| i)
    }
}

/// The stack disc's state: the hover before it opens, and the open disc.
#[derive(Clone, Debug, Default)]
pub(super) struct StackDisc {
    hover: Option<StackHover>,
    pub(super) open: Option<OpenDisc>,
}

/// The name of a stack member on the disc.
fn member_label(kind: ElementKind, member: &[mesh_model::VertexId]) -> String {
    match (kind, member) {
        (ElementKind::Point, [id]) => point_label(*id, None),
        (ElementKind::Line, [a, b]) => line_label((*a, *b)),
        _ => face_label(member),
    }
}

impl ViewportApp {
    /// True if `pointer` is over the open disc in `pane`: the disc takes the clicks there.
    pub(super) fn is_over_stack_disc(&self, pane: PaneId, pointer: Option<egui::Pos2>) -> bool {
        match (&self.pick.stack_disc.open, pointer) {
            (Some(open), Some(pointer)) => {
                open.pane == pane && pointer.distance(open.centre) <= open.radius()
            }
            _ => false,
        }
    }

    /// Closes the open disc; true if one was open (`Esc`).
    pub(super) fn close_stack_disc(&mut self) -> bool {
        self.pick.stack_disc.hover = None;
        self.pick.stack_disc.open.take().is_some()
    }

    /// Runs the stack disc in `pane` after the scene was drawn there: waits for the cursor to
    /// rest on a stack, opens the disc, draws it, picks the clicked member, and closes it
    /// when the cursor leaves, the camera moves or a drag starts.
    pub(super) fn update_stack_disc(
        &mut self,
        ui: &egui::Ui,
        pane: PaneId,
        response: &egui::Response,
        is_input_blocked: bool,
    ) {
        let now = ui.input(|i| i.time);
        let pointer = response.hover_pos();
        let camera = *self.view.panes.camera(pane);
        if let Some(open) = &self.pick.stack_disc.open {
            if open.pane != pane {
                return;
            }
            let has_left = pointer.is_none_or(|p| p.distance(open.centre) > open.radius());
            if has_left || open.camera != camera || self.transform.drag.is_some() {
                self.pick.stack_disc.open = None;
                return;
            }
            let open = open.clone();
            self.draw_stack_disc(ui, &open, pointer);
            if !is_input_blocked
                && response.clicked_by(egui::PointerButton::Primary)
                && let Some(index) = pointer.and_then(|p| open.member_at(p))
            {
                let kind = open.stack.kind;
                let member = &open.stack.members[index];
                if ui.input(|i| i.modifiers.shift) {
                    self.pick.selection.toggle(kind, member);
                } else {
                    self.pick.selection.replace(kind, member);
                    if self.pick.filter == SelectionFilter::Auto {
                        self.pick.active_kind = kind;
                    }
                    self.pick.stack_disc.open = None;
                }
            }
            return;
        }
        let is_waiting_allowed = !is_input_blocked
            && self.transform.drag.is_none()
            && !ui.input(|i| i.pointer.any_down());
        let pick = PickKinds::for_filter(self.pick.filter, self.pick.active_kind, false);
        let can_pick = |kind: ElementKind| match kind {
            ElementKind::Point => pick.points,
            ElementKind::Line => pick.lines,
            ElementKind::Face => pick.faces,
            ElementKind::Block => pick.blocks,
        };
        let candidate = pointer
            .filter(|_| is_waiting_allowed)
            .and_then(|p| self.scene.stack_at(pane.index(), p))
            .filter(|index| {
                self.scene
                    .stacks()
                    .get(*index)
                    .is_some_and(|stack| can_pick(stack.kind))
            });
        match (candidate, &self.pick.stack_disc.hover) {
            (Some(stack), Some(hover))
                if hover.pane == pane && hover.stack == stack && hover.camera == camera =>
            {
                let waited = now - hover.since;
                if waited >= DISC_DELAY_S {
                    let centre = self.scene.stack_mark(pane.index(), stack);
                    if let (Some(centre), Some(found)) = (centre, self.scene.stacks().get(stack)) {
                        self.pick.stack_disc.open = Some(OpenDisc {
                            pane,
                            stack: found.clone(),
                            centre,
                            camera,
                        });
                    }
                    self.pick.stack_disc.hover = None;
                    ui.ctx().request_repaint();
                } else {
                    ui.ctx()
                        .request_repaint_after_secs((DISC_DELAY_S - waited) as f32);
                }
            }
            (Some(stack), _) => {
                self.pick.stack_disc.hover = Some(StackHover {
                    pane,
                    stack,
                    since: now,
                    camera,
                });
                ui.ctx().request_repaint_after_secs(DISC_DELAY_S as f32);
            }
            (None, Some(hover)) if hover.pane == pane => self.pick.stack_disc.hover = None,
            (None, _) => {}
        }
    }

    /// Draws an open disc above everything in the viewport: the pale disc, spokes from the
    /// true position, and each member with its name, selected ones orange, the one under
    /// the cursor ringed.
    fn draw_stack_disc(&self, ui: &egui::Ui, open: &OpenDisc, pointer: Option<egui::Pos2>) {
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("stack_disc"),
        ));
        let visuals = ui.visuals();
        let ink = visuals.strong_text_color();
        let accent = visuals.selection.stroke.color;
        painter.circle(
            open.centre,
            open.radius(),
            visuals.window_fill.gamma_multiply(0.82),
            egui::Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color),
        );
        let hovered = pointer.and_then(|p| open.member_at(p));
        for (index, member) in open.stack.members.iter().enumerate() {
            let at = open.member_position(index);
            painter.line_segment(
                [open.centre, at],
                egui::Stroke::new(1.0, ink.gamma_multiply(0.35)),
            );
            let is_selected = match open.stack.kind {
                ElementKind::Point => self.pick.selection.contains_all(member),
                kind => self.pick.selection.is_covered(kind, member),
            };
            let fill = if is_selected {
                SELECTION_COLOUR
            } else {
                ink.gamma_multiply(0.8)
            };
            painter.circle_filled(at, MEMBER_DOT_RADIUS_PX, fill);
            if hovered == Some(index) {
                painter.circle_stroke(
                    at,
                    MEMBER_DOT_RADIUS_PX + 3.0,
                    egui::Stroke::new(1.5, accent),
                );
            }
            let outward = (at - open.centre).normalized();
            let anchor = if outward.x >= 0.0 {
                egui::Align2::LEFT_CENTER
            } else {
                egui::Align2::RIGHT_CENTER
            };
            painter.text(
                at + outward * (MEMBER_DOT_RADIUS_PX + 5.0),
                anchor,
                member_label(open.stack.kind, member),
                egui::FontId::proportional(11.5),
                ink,
            );
        }
        painter.circle_filled(open.centre, 2.5, ink);
    }
}
