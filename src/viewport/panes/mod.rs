//! The viewport's panes: one view, or a quad view of four (the space bar).
//!
//! The quad view puts the Top view above the Front view and the Right view beside it, as in a
//! technical drawing, with the 3D view in the remaining corner, as in Maya:
//!
//! ```text
//! Top   | 3D
//! ------+------
//! Front | Right
//! ```
//!
//! The three side panes start orthographic, looking along the up axis's standard directions.
//! Every pane has its own camera; the 3D pane's camera is the main one, shown in the single
//! layout and saved with a dictionary. Pressing the space bar in the quad view shows the pane
//! under the cursor alone; pressing it again goes back to the four, with the side panes
//! aligned to their axes and orthographic again. Keys act on the active pane: the one under
//! the cursor in the quad view, the one shown otherwise. In the quad view the side panes only
//! pan and zoom. Rotating a side pane shown alone hands over to the 3D pane
//! ([`ViewPanes::hand_over_to_main`]), unless the user keeps side views fixed.
//!
//! Each side pane shows a [`SideView`]: a standard view (Top, Front, Right to start with) or
//! a view straight onto a plane (the work plane or a reference plane), chosen from the menu
//! of its label. Aligning the side panes turns each back to its own view.
//!
//! The panes also run the animated camera moves ([`CameraTransition`]), one per pane.

use glam::{DVec2, DVec3};

use super::camera::transition::CameraTransition;
use super::camera::{CameraState, OrbitMode, Projection, StandardView, UpAxis};
use text_src::labels;

/// Space between the panes of the quad view, in points.
pub const PANE_GAP_PX: f32 = 2.0;

/// One pane of the viewport.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PaneId {
    /// The 3D view: the only one in the single layout, unless another is shown alone.
    Main,
    /// Looking down the up axis.
    Top,
    /// The front view.
    Front,
    /// The right-hand view.
    Right,
}

impl PaneId {
    /// Every pane, in the order of their cameras.
    pub const ALL: [PaneId; 4] = [PaneId::Main, PaneId::Top, PaneId::Front, PaneId::Right];

    /// Position in [`Self::ALL`]; also the scene's cache slot for the pane.
    pub fn index(self) -> usize {
        match self {
            PaneId::Main => 0,
            PaneId::Top => 1,
            PaneId::Front => 2,
            PaneId::Right => 3,
        }
    }

    /// The standard view a side pane starts with; `None` for the 3D pane.
    pub fn side_view(self) -> Option<StandardView> {
        match self {
            PaneId::Main => None,
            PaneId::Top => Some(StandardView::Top),
            PaneId::Front => Some(StandardView::Front),
            PaneId::Right => Some(StandardView::Right),
        }
    }
}

/// What a side pane looks along.
#[derive(Clone, Debug, PartialEq)]
pub enum SideView {
    /// A standard view.
    Standard(StandardView),
    /// Straight onto a plane: the work plane (`name` `None`) or the reference plane `name`,
    /// with the screen's right and up and the way toward the eye as the plane placed them
    /// last ([`ViewPanes::set_side_view`] places them again when the plane moves).
    Plane {
        /// The reference plane's name; `None` for the work plane.
        name: Option<String>,
        /// Screen right.
        right: DVec3,
        /// Screen up.
        up: DVec3,
        /// From the plane toward the eye.
        back: DVec3,
    },
}

impl SideView {
    /// Turns `camera` to this view, orthographic.
    fn apply(&self, camera: &mut CameraState) {
        camera.projection = Projection::Orthographic;
        match self {
            SideView::Standard(view) => camera.set_standard_view(*view),
            SideView::Plane {
                right, up, back, ..
            } => camera.set_view_axes(*right, *up, *back),
        }
    }
}

/// How the viewport is divided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneLayout {
    /// One pane fills the viewport.
    Single(PaneId),
    /// Four panes.
    Quad,
}

/// The panes, their cameras, the layout and the camera moves under way.
#[derive(Clone, Debug)]
pub struct ViewPanes {
    /// Every pane's camera, by [`PaneId::index`].
    cameras: [CameraState; 4],
    /// The camera move under way in each pane, if any.
    transitions: [Option<CameraTransition>; 4],
    /// The size each pane had when it was last drawn, in pixels.
    sizes: [DVec2; 4],
    /// How the viewport is divided.
    layout: PaneLayout,
    /// The pane keys act on.
    active: PaneId,
    /// True while the side panes still need fitting to the model in their own size.
    are_sides_unfitted: bool,
    /// What each side pane shows, by [`PaneId::index`] (the 3D pane's entry is unused).
    side_views: [SideView; 4],
}

impl ViewPanes {
    /// One 3D pane with `main`, and side panes looking along the standard directions of its
    /// up axis, orthographic. `viewport_size` is the size the viewport is assumed to have.
    pub fn new(main: CameraState, viewport_size: DVec2) -> Self {
        let mut panes = Self {
            cameras: [main; 4],
            transitions: [None; 4],
            sizes: [
                viewport_size,
                viewport_size / 2.0,
                viewport_size / 2.0,
                viewport_size / 2.0,
            ],
            layout: PaneLayout::Single(PaneId::Main),
            active: PaneId::Main,
            are_sides_unfitted: true,
            side_views: PaneId::ALL
                .map(|pane| SideView::Standard(pane.side_view().unwrap_or(StandardView::Front))),
        };
        panes.reset_sides();
        panes
    }

    /// The camera of `pane` as shown now (part way through a move, if one is under way).
    pub fn camera(&self, pane: PaneId) -> &CameraState {
        &self.cameras[pane.index()]
    }

    /// The camera of `pane`, to change it directly; stops a move under way in it first, at
    /// its end, so the change applies to where the move was going.
    pub fn camera_mut(&mut self, pane: PaneId) -> &mut CameraState {
        self.finish_move(pane);
        &mut self.cameras[pane.index()]
    }

    /// The 3D pane's camera.
    pub fn main(&self) -> &CameraState {
        self.camera(PaneId::Main)
    }

    /// The 3D pane's camera, to change it directly (see [`Self::camera_mut`]).
    pub fn main_mut(&mut self) -> &mut CameraState {
        self.camera_mut(PaneId::Main)
    }

    /// The camera `pane` ends on: the end of its move, or its camera if it is not moving.
    /// New moves start from here, so pressing a key twice goes twice as far.
    pub fn end_camera(&self, pane: PaneId) -> CameraState {
        self.transitions[pane.index()]
            .as_ref()
            .map_or(self.cameras[pane.index()], |t| *t.end())
    }

    /// Moves the camera of `pane` to `to`: animated if `is_animated`, else at once.
    pub fn move_camera(&mut self, pane: PaneId, to: CameraState, is_animated: bool) {
        let index = pane.index();
        if is_animated && to != self.cameras[index] {
            self.transitions[index] = Some(CameraTransition::new(self.cameras[index], to));
        } else {
            self.transitions[index] = None;
            self.cameras[index] = to;
        }
    }

    /// Ends the move under way in `pane`, if any, on its end camera.
    pub fn finish_move(&mut self, pane: PaneId) {
        if let Some(transition) = self.transitions[pane.index()].take() {
            self.cameras[pane.index()] = *transition.end();
        }
    }

    /// Ends every move under way.
    pub fn finish_all_moves(&mut self) {
        for pane in PaneId::ALL {
            self.finish_move(pane);
        }
    }

    /// Advances the moves under way to time `now` (egui's seconds); true while any is still
    /// running, so the caller asks for another frame.
    pub fn advance_moves(&mut self, now: f64) -> bool {
        let mut is_running = false;
        for (camera, slot) in self.cameras.iter_mut().zip(&mut self.transitions) {
            if let Some(transition) = slot {
                let (at, is_over) = transition.camera_at(now);
                *camera = at;
                if is_over {
                    *slot = None;
                } else {
                    is_running = true;
                }
            }
        }
        is_running
    }

    /// The layout.
    pub fn layout(&self) -> PaneLayout {
        self.layout
    }

    /// True in the quad view.
    pub fn is_quad(&self) -> bool {
        self.layout == PaneLayout::Quad
    }

    /// The pane keys act on.
    pub fn active(&self) -> PaneId {
        self.active
    }

    /// Makes `pane` the one keys act on (in the quad view: the pane under the cursor).
    pub fn set_active(&mut self, pane: PaneId) {
        if self.is_quad() {
            self.active = pane;
        }
    }

    /// The space bar: from one pane to the quad view, with the side panes aligned again;
    /// from the quad view to `pane` alone (the pane under the cursor, or the active one when
    /// the cursor is elsewhere).
    pub fn toggle_quad(&mut self, pane_under_cursor: Option<PaneId>) {
        match self.layout {
            PaneLayout::Single(shown) => {
                self.layout = PaneLayout::Quad;
                self.active = shown;
                self.align_sides();
            }
            PaneLayout::Quad => {
                let shown = pane_under_cursor.unwrap_or(self.active);
                self.layout = PaneLayout::Single(shown);
                self.active = shown;
            }
        }
    }

    /// Turns every side pane back to its own standard view, orthographic, keeping its pan
    /// and zoom.
    pub fn align_sides(&mut self) {
        for pane in [PaneId::Top, PaneId::Front, PaneId::Right] {
            self.finish_move(pane);
            self.side_views[pane.index()].apply(&mut self.cameras[pane.index()]);
        }
    }

    /// Hands a side pane shown alone over to the 3D pane: the 3D camera takes the side
    /// camera's place and rotation, keeping its own projection (both projections frame the
    /// target alike), and the 3D pane is shown instead. The side pane is left as it was.
    /// Returns the pane now shown (`Main`).
    pub fn hand_over_to_main(&mut self, side: PaneId) -> PaneId {
        if side == PaneId::Main {
            return side;
        }
        self.finish_move(side);
        self.finish_move(PaneId::Main);
        self.cameras[PaneId::Main.index()] = self.handed_over_camera(side);
        self.layout = PaneLayout::Single(PaneId::Main);
        self.active = PaneId::Main;
        PaneId::Main
    }

    /// The 3D camera a hand-over from `side` would give: the side camera's place and
    /// rotation with the 3D camera's projection.
    fn handed_over_camera(&self, side: PaneId) -> CameraState {
        CameraState {
            projection: self.end_camera(PaneId::Main).projection,
            ..self.end_camera(side)
        }
    }

    /// The camera saved with a dictionary: the 3D view, as it would be after a hand-over
    /// when a side pane is shown alone. The quad layout is not saved, so a dictionary always
    /// reopens in the 3D view.
    pub fn camera_to_save(&self) -> CameraState {
        match self.layout {
            PaneLayout::Single(side) if side != PaneId::Main => self.handed_over_camera(side),
            _ => self.end_camera(PaneId::Main),
        }
    }

    /// The panes shown in `viewport_rect`, with their rectangles.
    pub fn shown_panes(&self, viewport_rect: egui::Rect) -> Vec<(PaneId, egui::Rect)> {
        match self.layout {
            PaneLayout::Single(pane) => vec![(pane, viewport_rect)],
            PaneLayout::Quad => {
                let half = (viewport_rect.size() - egui::Vec2::splat(PANE_GAP_PX)) / 2.0;
                let corner = |column: f32, row: f32| {
                    let min = viewport_rect.min
                        + egui::vec2(
                            column * (half.x + PANE_GAP_PX),
                            row * (half.y + PANE_GAP_PX),
                        );
                    egui::Rect::from_min_size(min, half)
                };
                vec![
                    (PaneId::Top, corner(0.0, 0.0)),
                    (PaneId::Main, corner(1.0, 0.0)),
                    (PaneId::Front, corner(0.0, 1.0)),
                    (PaneId::Right, corner(1.0, 1.0)),
                ]
            }
        }
    }

    /// The pane under `pointer`, if it is over one.
    pub fn pane_at(&self, viewport_rect: egui::Rect, pointer: egui::Pos2) -> Option<PaneId> {
        self.shown_panes(viewport_rect)
            .into_iter()
            .find(|(_, rect)| rect.contains(pointer))
            .map(|(pane, _)| pane)
    }

    /// The size `pane` had when it was last drawn (half the viewport for a side pane never
    /// drawn yet), in pixels.
    pub fn size(&self, pane: PaneId) -> DVec2 {
        self.sizes[pane.index()]
    }

    /// Records the size `pane` is drawn at this frame.
    pub fn set_size(&mut self, pane: PaneId, size: DVec2) {
        self.sizes[pane.index()] = size;
    }

    /// Points the side panes along their standard directions again, orthographic, with the
    /// 3D pane's target, distance and orbit settings, and marks them for fitting (a new
    /// dictionary).
    pub fn reset_sides(&mut self) {
        let main = self.cameras[PaneId::Main.index()];
        for pane in [PaneId::Top, PaneId::Front, PaneId::Right] {
            let mut camera = main;
            self.side_views[pane.index()].apply(&mut camera);
            self.transitions[pane.index()] = None;
            self.cameras[pane.index()] = camera;
        }
        self.are_sides_unfitted = true;
    }

    /// True once after [`Self::reset_sides`]: the side panes are about to be shown for the
    /// first time and need fitting in their own size.
    pub fn take_unfitted_sides(&mut self) -> bool {
        std::mem::take(&mut self.are_sides_unfitted)
    }

    /// Switches every pane to `orbit_mode`. A side pane that looked along a standard
    /// direction looks along the same-named one of the new up axis (Top stays Top).
    pub fn set_orbit_mode(&mut self, orbit_mode: OrbitMode) {
        self.finish_all_moves();
        for pane in PaneId::ALL {
            let camera = &mut self.cameras[pane.index()];
            let facing = camera.standard_view_facing();
            camera.set_orbit_mode(orbit_mode);
            if pane != PaneId::Main
                && let Some(view) = facing
            {
                camera.set_standard_view(view);
            }
        }
    }

    /// Makes `axis` every pane's up axis (see [`CameraState::set_up_axis`]). A side pane that
    /// looked along a standard direction looks along the same-named one of the new up axis.
    pub fn set_up_axis(&mut self, axis: UpAxis) {
        self.finish_all_moves();
        for pane in PaneId::ALL {
            let camera = &mut self.cameras[pane.index()];
            let facing = camera.standard_view_facing();
            camera.set_up_axis(axis);
            if pane != PaneId::Main
                && let Some(view) = facing
            {
                camera.set_standard_view(view);
            }
        }
    }

    /// What side pane `pane` shows; `None` for the 3D pane.
    pub fn side_view_of(&self, pane: PaneId) -> Option<&SideView> {
        (pane != PaneId::Main).then(|| &self.side_views[pane.index()])
    }

    /// Makes side pane `pane` show `view` and turns its camera to it at once (the caller
    /// fits it). Nothing for the 3D pane.
    pub fn set_side_view(&mut self, pane: PaneId, view: SideView) {
        if pane == PaneId::Main {
            return;
        }
        self.finish_move(pane);
        view.apply(&mut self.cameras[pane.index()]);
        self.side_views[pane.index()] = view;
    }

    /// The name shown over a pane: its view (`Top`; the plane's name for a plane view, if
    /// the pane still faces it; `Free` when it looks along no standard direction) and its
    /// projection.
    pub fn label(&self, pane: PaneId) -> String {
        let camera = self.camera(pane);
        let plane_name = match self.side_view_of(pane) {
            Some(SideView::Plane { name, back, .. })
                if camera.compute_eye_direction().dot(*back) > 1.0 - 1e-9 =>
            {
                Some(
                    name.clone()
                        .unwrap_or_else(|| text_src::label(labels::view::WORK_PLANE).to_string()),
                )
            }
            _ => None,
        };
        let view = plane_name.unwrap_or_else(|| {
            camera
                .standard_view_facing()
                .map_or(text_src::label(labels::view::FREE), StandardView::label)
                .to_string()
        });
        let projection = match camera.projection {
            Projection::Perspective => "perspective",
            Projection::Orthographic => "orthographic",
        };
        format!("{view} · {projection}")
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;
    use crate::viewport::camera::UpAxis;
    use crate::viewport::camera::transition::CAMERA_TRANSITION_SECONDS;

    fn panes() -> ViewPanes {
        ViewPanes::new(CameraState::home(), DVec2::new(1200.0, 800.0))
    }

    fn rect() -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1202.0, 802.0))
    }

    #[test]
    fn the_quad_view_has_top_over_front_and_right_beside_it_with_3d_in_the_corner() {
        let mut panes = panes();
        assert_eq!(panes.shown_panes(rect()), [(PaneId::Main, rect())]);
        panes.toggle_quad(None);
        let shown = panes.shown_panes(rect());
        let rect_of = |id| shown.iter().find(|(p, _)| *p == id).unwrap().1;
        assert_eq!(rect_of(PaneId::Top).size(), egui::vec2(600.0, 400.0));
        assert!(rect_of(PaneId::Top).max.y < rect_of(PaneId::Front).min.y);
        assert!(rect_of(PaneId::Front).max.x < rect_of(PaneId::Right).min.x);
        assert!(rect_of(PaneId::Top).max.x < rect_of(PaneId::Main).min.x);
        for (i, (_, a)) in shown.iter().enumerate() {
            assert!(shown[i + 1..].iter().all(|(_, b)| !a.intersects(*b)));
        }
        assert_eq!(
            panes.pane_at(rect(), egui::pos2(900.0, 700.0)),
            Some(PaneId::Right)
        );
    }

    #[test]
    fn a_second_press_shows_the_pane_under_the_cursor_alone() {
        let mut panes = panes();
        panes.toggle_quad(None);
        panes.toggle_quad(Some(PaneId::Front));
        assert_eq!(panes.layout(), PaneLayout::Single(PaneId::Front));
        assert_eq!(panes.active(), PaneId::Front);
        panes.toggle_quad(None);
        assert!(panes.is_quad());
        panes.set_active(PaneId::Top);
        panes.toggle_quad(None);
        assert_eq!(
            panes.layout(),
            PaneLayout::Single(PaneId::Top),
            "the active pane without a cursor"
        );
    }

    #[test]
    fn side_panes_are_orthographic_standard_views_and_keep_their_names_on_a_new_up_axis() {
        let mut panes = panes();
        assert_eq!(panes.label(PaneId::Top), "Top · orthographic");
        assert_eq!(panes.label(PaneId::Right), "Right · orthographic");
        panes.set_orbit_mode(OrbitMode::Turntable(UpAxis::Z));
        assert_eq!(panes.label(PaneId::Top), "Top · orthographic");
        assert!(
            (panes.camera(PaneId::Top).compute_basis().forward - -DVec3::Z).length() < 1e-9,
            "Top now looks down Z"
        );
        panes
            .camera_mut(PaneId::Top)
            .orbit(DVec2::new(30.0, -40.0), 0.01);
        assert_eq!(panes.label(PaneId::Top), "Free · orthographic");
    }

    #[test]
    fn the_quad_view_comes_back_with_its_side_panes_aligned() {
        let mut panes = panes();
        panes.toggle_quad(None);
        panes.toggle_quad(Some(PaneId::Front));
        panes
            .camera_mut(PaneId::Front)
            .orbit(DVec2::new(40.0, -30.0), 0.01);
        panes.camera_mut(PaneId::Front).projection = Projection::Perspective;
        assert_eq!(panes.label(PaneId::Front), "Free · perspective");
        panes.toggle_quad(None);
        assert_eq!(panes.label(PaneId::Front), "Front · orthographic");
    }

    #[test]
    fn a_side_pane_hands_over_to_the_3d_pane_where_it_stands_in_the_3d_projection() {
        let mut panes = panes();
        panes.toggle_quad(None);
        panes.toggle_quad(Some(PaneId::Top));
        let top = *panes.camera(PaneId::Top);
        assert_eq!(top.projection, Projection::Orthographic);
        assert_eq!(
            panes.camera_to_save(),
            CameraState {
                projection: Projection::Perspective,
                ..top
            }
        );
        assert_eq!(panes.hand_over_to_main(PaneId::Top), PaneId::Main);
        assert_eq!(panes.layout(), PaneLayout::Single(PaneId::Main));
        let main = panes.main();
        assert_eq!(main.projection, Projection::Perspective);
        assert_eq!(
            (main.orientation, main.world_target, main.distance),
            (top.orientation, top.world_target, top.distance)
        );

        panes.main_mut().projection = Projection::Orthographic;
        panes.toggle_quad(None);
        panes.toggle_quad(Some(PaneId::Front));
        panes.hand_over_to_main(PaneId::Front);
        assert_eq!(
            panes.main().projection,
            Projection::Orthographic,
            "an orthographic 3D view stays orthographic"
        );
    }

    #[test]
    fn a_move_glides_and_a_second_one_starts_where_the_first_ends() {
        let mut panes = panes();
        let mut to = panes.end_camera(PaneId::Main);
        to.distance *= 4.0;
        panes.move_camera(PaneId::Main, to, true);
        assert!(panes.advance_moves(1.0));
        assert!(panes.advance_moves(1.0 + CAMERA_TRANSITION_SECONDS / 2.0));
        let halfway = panes.main().distance;
        assert!(halfway > CameraState::home().distance && halfway < to.distance);
        let mut further = panes.end_camera(PaneId::Main);
        further.distance *= 2.0;
        assert_eq!(further.distance, to.distance * 2.0);
        panes.move_camera(PaneId::Main, further, true);
        panes.advance_moves(2.0);
        assert!(!panes.advance_moves(2.0 + CAMERA_TRANSITION_SECONDS));
        assert_eq!(*panes.main(), further);
        panes.move_camera(PaneId::Main, to, true);
        assert_eq!(
            panes.main_mut().distance,
            to.distance,
            "changing a moving camera ends its move first"
        );
    }
}
