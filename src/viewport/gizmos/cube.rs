//! The view cube: a small cube at the top of the controls side that turns with the camera.
//!
//! Its faces carry the names of the standard views around the camera's up axis. Clicking a
//! face looks at it; clicking near an edge or a corner looks from that edge or corner (the
//! outer quarter of a face belongs to the edge, the corner squares to the corner), so 26
//! directions are one click away. Dragging the cube orbits. Two arrows above it turn the view
//! a quarter turn counter-clockwise (left) or clockwise (right).
//!
//! The cube is drawn with an orthographic projection of the camera's rotation, like the axes
//! gizmo, so only the rotation matters.

use glam::{DVec2, DVec3};

use super::{GizmoEvent, show_turn_arrows};
use crate::ui::overlay::{OverlayEdge, OverlayLayout, OverlaySide};
use crate::viewport::camera::{CameraState, StandardView, UpAxis};
use text_src::labels;

/// Width and height of the cube's square, in points.
pub const VIEW_CUBE_SIZE_PX: f32 = 84.0;
/// Height of the row of turn arrows above the cube, in points.
pub const VIEW_CUBE_ARROW_ROW_PX: f32 = 20.0;
/// Half the cube's edge on screen as a share of the square: the cube seen along a diagonal
/// spans √3 times that each side of the middle, which still fits.
const CUBE_SCALE_FRACTION: f32 = 0.28;
/// Where a face's middle region ends and its edge regions begin, as a share of the half edge.
const EDGE_REGION_START: f64 = 0.5;
/// Faces seen more edge-on than this (cosine of the angle to the view) carry no name.
const MIN_LABEL_FACING: f64 = 0.15;
/// Font size the face names are laid out in before they are mapped onto a face, in points.
const LABEL_FONT_SIZE: f32 = 24.0;
/// Width the longest face name takes on its face, as a share of the face's width.
const LABEL_WIDTH_SHARE: f64 = 0.8;
/// How far the copies of a face name are shifted for the faux bold, in points of the flat
/// layout (`LABEL_FONT_SIZE`); larger is bolder.
const LABEL_BOLD_OFFSET: f32 = 1.2;

/// One face of the cube: its outward normal and the two axes across it.
#[derive(Clone, Copy, Debug)]
struct CubeFace {
    normal: DVec3,
    across: DVec3,
    along: DVec3,
}

/// The six faces of the cube from -1 to 1 on each world axis.
fn cube_faces() -> [CubeFace; 6] {
    let face = |normal: DVec3, across: DVec3, along: DVec3| CubeFace {
        normal,
        across,
        along,
    };
    [
        face(DVec3::X, DVec3::Y, DVec3::Z),
        face(-DVec3::X, DVec3::Y, DVec3::Z),
        face(DVec3::Y, DVec3::Z, DVec3::X),
        face(-DVec3::Y, DVec3::Z, DVec3::X),
        face(DVec3::Z, DVec3::X, DVec3::Y),
        face(-DVec3::Z, DVec3::X, DVec3::Y),
    ]
}

/// The cube's projection for one camera: its middle on screen and the size of one unit.
#[derive(Clone, Copy, Debug)]
struct CubeProjection {
    right: DVec3,
    up: DVec3,
    toward_viewer: DVec3,
    centre: DVec2,
    scale: f64,
}

impl CubeProjection {
    fn new(camera: &CameraState, centre: egui::Pos2, scale: f32) -> Self {
        let basis = camera.compute_basis();
        Self {
            right: basis.right,
            up: basis.up,
            toward_viewer: -basis.forward,
            centre: DVec2::new(centre.x as f64, centre.y as f64),
            scale: scale as f64,
        }
    }

    /// A direction in cube units, on screen relative to nothing (for vectors).
    fn screen_vector(&self, v: DVec3) -> DVec2 {
        DVec2::new(v.dot(self.right), -v.dot(self.up)) * self.scale
    }

    /// A point of the cube on screen.
    fn screen_point(&self, p: DVec3) -> egui::Pos2 {
        let s = self.centre + self.screen_vector(p);
        egui::pos2(s.x as f32, s.y as f32)
    }

    /// How squarely `face` faces the viewer (1 head-on, 0 or less unseen).
    fn facing(&self, face: &CubeFace) -> f64 {
        face.normal.dot(self.toward_viewer)
    }

    /// Where `pointer` hits `face`, in the face's own coordinates (-1 to 1 across and along),
    /// if the face is seen and the pointer is on it.
    fn hit(&self, face: &CubeFace, pointer: egui::Pos2) -> Option<(f64, f64)> {
        if self.facing(face) <= 1.0e-6 {
            return None;
        }
        let middle = self.centre + self.screen_vector(face.normal);
        let offset = DVec2::new(pointer.x as f64, pointer.y as f64) - middle;
        let (a, b) = (
            self.screen_vector(face.across),
            self.screen_vector(face.along),
        );
        let determinant = a.x * b.y - a.y * b.x;
        if determinant.abs() < 1.0e-9 {
            return None;
        }
        let u = (offset.x * b.y - offset.y * b.x) / determinant;
        let v = (a.x * offset.y - a.y * offset.x) / determinant;
        (u.abs() <= 1.0 && v.abs() <= 1.0).then_some((u, v))
    }
}

/// -1, 0 or 1: which third of a face (edge region, middle, other edge region) `share` is in.
fn region_sign(share: f64) -> f64 {
    if share > EDGE_REGION_START {
        1.0
    } else if share < -EDGE_REGION_START {
        -1.0
    } else {
        0.0
    }
}

/// The direction the pointer picks on the cube (face, edge or corner), if it is on the cube.
fn picked_direction(projection: &CubeProjection, pointer: egui::Pos2) -> Option<DVec3> {
    cube_faces().iter().find_map(|face| {
        let (u, v) = projection.hit(face, pointer)?;
        Some(face.normal + face.across * region_sign(u) + face.along * region_sign(v))
    })
}

/// The corners on screen of the part of `face` that belongs to `direction`, if any: its
/// middle for the face's own direction, a strip along an edge, or a corner square.
fn region_polygon(
    projection: &CubeProjection,
    face: &CubeFace,
    direction: DVec3,
) -> Option<[egui::Pos2; 4]> {
    if (direction.dot(face.normal) - 1.0).abs() > 1.0e-9 {
        return None;
    }
    let span = |sign: f64| match sign {
        s if s > 0.5 => (EDGE_REGION_START, 1.0),
        s if s < -0.5 => (-1.0, -EDGE_REGION_START),
        _ => (-EDGE_REGION_START, EDGE_REGION_START),
    };
    let (u0, u1) = span(direction.dot(face.across));
    let (v0, v1) = span(direction.dot(face.along));
    let point =
        |u: f64, v: f64| projection.screen_point(face.normal + face.across * u + face.along * v);
    Some([point(u0, v0), point(u1, v0), point(u1, v1), point(u0, v1)])
}

/// The standard view whose name a face with outward `normal` carries around `up_axis`.
fn view_on_face(normal: DVec3, up_axis: UpAxis) -> Option<StandardView> {
    StandardView::ALL
        .into_iter()
        .find(|view| view.eye_direction(up_axis).dot(normal) > 0.5)
}

/// The name `text` printed on a cube face: laid out flat, then every glyph corner mapped onto
/// the face by `on_face`, which takes face coordinates (x to the right, y down, the middle
/// at 0, the face from -1 to 1) and gives the screen point. The text thus turns, tilts and
/// foreshortens with the face, as if printed on it.
fn face_text_mesh(
    ctx: &egui::Context,
    painter: &egui::Painter,
    text: &str,
    colour: egui::Color32,
    on_face: impl Fn(f64, f64) -> egui::Pos2,
) -> egui::Mesh {
    let galley = painter.layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(LABEL_FONT_SIZE),
        colour,
    );
    // Every name gets the same scale, set by the widest one, so the faces match.
    let widest = painter
        .layout_no_wrap(
            text_src::label(labels::view::BOTTOM).to_string(),
            egui::FontId::proportional(LABEL_FONT_SIZE),
            colour,
        )
        .size()
        .x
        .max(1.0);
    let scale = 2.0 * LABEL_WIDTH_SHARE / widest as f64;
    let half = galley.size() / 2.0;
    let mut mesh = egui::Mesh::default();
    let font_image_size = ctx.fonts(|fonts| fonts.font_image_size());
    let mut tessellator = egui::epaint::Tessellator::new(
        ctx.pixels_per_point(),
        egui::epaint::TessellationOptions::default(),
        font_image_size,
        Vec::new(),
    );
    // Faux bold: the name four times, shifted by a fraction of a point.
    for offset in [
        egui::vec2(0.0, 0.0),
        egui::vec2(LABEL_BOLD_OFFSET, 0.0),
        egui::vec2(0.0, LABEL_BOLD_OFFSET),
        egui::vec2(LABEL_BOLD_OFFSET, LABEL_BOLD_OFFSET),
    ] {
        tessellator.tessellate_text(
            &egui::epaint::TextShape::new(egui::Pos2::ZERO + offset, galley.clone(), colour),
            &mut mesh,
        );
    }
    for vertex in &mut mesh.vertices {
        let x = (vertex.pos.x - half.x) as f64 * scale;
        let y = (vertex.pos.y - half.y) as f64 * scale;
        vertex.pos = on_face(x, y);
    }
    mesh
}

/// Draws the view cube with its turn arrows at the top of the controls side and returns what
/// the user did with it this frame. `id` must be unique per pane.
pub fn show_view_cube(
    ui: &mut egui::Ui,
    id: egui::Id,
    camera: &CameraState,
    overlay: &mut OverlayLayout,
) -> Option<GizmoEvent> {
    let scale = overlay.gizmo_scale();
    let (size, arrow_row) = (VIEW_CUBE_SIZE_PX * scale, VIEW_CUBE_ARROW_ROW_PX * scale);
    let place = overlay.place(
        OverlaySide::Controls,
        OverlayEdge::Top,
        egui::vec2(size, size + arrow_row),
    );
    let cube_rect = egui::Rect::from_min_max(place.min + egui::vec2(0.0, arrow_row), place.max);

    let visuals = ui.visuals().clone();
    let ink = visuals.text_color();
    let accent = visuals.selection.stroke.color;
    let painter = ui.painter_at(place.expand(2.0));
    let mut event = None;

    if let Some(direction) = show_turn_arrows(
        ui,
        id,
        egui::Rect::from_min_size(place.min, egui::vec2(place.width(), arrow_row)),
        &painter,
    ) {
        event = Some(GizmoEvent::Roll(direction));
    }

    let projection = CubeProjection::new(camera, cube_rect.center(), size * CUBE_SCALE_FRACTION);
    let response = ui.interact(cube_rect, id.with("cube"), egui::Sense::click_and_drag());
    let hovered_direction = response
        .hover_pos()
        .filter(|_| !response.dragged())
        .and_then(|p| picked_direction(&projection, p));
    if hovered_direction.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let mut faces: Vec<(CubeFace, f64)> = cube_faces()
        .into_iter()
        .map(|face| (face, projection.facing(&face)))
        .filter(|(_, facing)| *facing > 1.0e-6)
        .collect();
    faces.sort_by(|a, b| a.1.total_cmp(&b.1));
    let base = visuals.widgets.inactive.bg_fill;
    let outline = egui::Stroke::new(1.5, ink.gamma_multiply(0.75));
    for (face, facing) in &faces {
        let corners: Vec<egui::Pos2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|(u, v)| projection.screen_point(face.normal + face.across * *u + face.along * *v))
            .collect();
        let light = 0.75 + 0.25 * *facing as f32;
        let fill = egui::Color32::from_rgb(
            (base.r() as f32 * light) as u8,
            (base.g() as f32 * light) as u8,
            (base.b() as f32 * light) as u8,
        );
        painter.add(egui::Shape::convex_polygon(corners, fill, outline));
        if let Some(direction) = hovered_direction
            && let Some(region) = region_polygon(&projection, face, direction)
        {
            painter.add(egui::Shape::convex_polygon(
                region.to_vec(),
                accent.gamma_multiply(0.45),
                egui::Stroke::NONE,
            ));
        }
        if *facing > MIN_LABEL_FACING
            && let Some(view) = view_on_face(face.normal, camera.up_axis)
        {
            let orientation = view.orientation(camera.up_axis);
            let text = face_text_mesh(
                ui.ctx(),
                &painter,
                view.label(),
                visuals.strong_text_color(),
                |x, y| {
                    projection.screen_point(
                        face.normal + orientation * DVec3::X * x - orientation * DVec3::Y * y,
                    )
                },
            );
            painter.add(egui::Shape::mesh(text));
        }
    }

    if response.dragged() {
        let delta = response.drag_delta();
        event = Some(GizmoEvent::Orbit(DVec2::new(
            delta.x as f64,
            delta.y as f64,
        )));
    } else if response.clicked()
        && let Some(direction) = response
            .interact_pointer_pos()
            .and_then(|p| picked_direction(&projection, p))
    {
        event = Some(GizmoEvent::LookFrom(direction));
    }
    event
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::camera::OrbitMode;

    fn projection_of(camera: &CameraState) -> CubeProjection {
        CubeProjection::new(camera, egui::pos2(100.0, 100.0), 20.0)
    }

    #[test]
    fn the_middle_of_a_face_picks_its_view_and_the_rims_pick_edges_and_corners() {
        let mut camera = CameraState::home();
        camera.set_standard_view(StandardView::Front);
        let projection = projection_of(&camera);
        assert_eq!(
            picked_direction(&projection, egui::pos2(100.0, 100.0)),
            Some(DVec3::Z)
        );
        assert_eq!(
            picked_direction(&projection, egui::pos2(100.0, 82.0)),
            Some(DVec3::Z + DVec3::Y),
            "near the top edge: the front-top edge"
        );
        assert_eq!(
            picked_direction(&projection, egui::pos2(118.0, 118.0)),
            Some(DVec3::Z + DVec3::X - DVec3::Y),
            "the lower right corner"
        );
        assert_eq!(
            picked_direction(&projection, egui::pos2(130.0, 100.0)),
            None
        );
    }

    #[test]
    fn the_faces_carry_the_names_of_the_up_axis_views() {
        assert_eq!(view_on_face(DVec3::Z, UpAxis::Y), Some(StandardView::Front));
        assert_eq!(view_on_face(DVec3::Z, UpAxis::Z), Some(StandardView::Top));
        assert_eq!(
            view_on_face(-DVec3::Y, UpAxis::Z),
            Some(StandardView::Front)
        );
        assert_eq!(view_on_face(DVec3::X, UpAxis::X), Some(StandardView::Top));
    }

    #[test]
    fn a_hovered_edge_lights_up_on_both_of_its_faces() {
        let mut camera = CameraState::home_for(OrbitMode::Trackball, UpAxis::Y);
        camera.set_view_from(DVec3::new(0.0, 1.0, 1.0));
        let projection = projection_of(&camera);
        let edge = DVec3::Y + DVec3::Z;
        let lit = cube_faces()
            .iter()
            .filter(|face| projection.facing(face) > 1.0e-6)
            .filter(|face| region_polygon(&projection, face, edge).is_some())
            .count();
        assert_eq!(lit, 2);
    }
}
