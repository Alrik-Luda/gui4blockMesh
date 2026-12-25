//! Drawing the scene into a pane (the other half of [`ModelScene`]): the faces back to front
//! with their software depth buffer, the lines and points with hidden parts left out, the
//! cell divisions, the hatch of implied faces, highlights, selection and hover, and finding
//! the element or the model point under the pointer in what was drawn.

use super::palette::{
    HIGHLIGHT_MIX, LOOSE_STRIPE_COLOUR, SURFACE_EDGE_COLOUR, XRAY_FACE_ALPHA,
    XRAY_INTERNAL_FACE_ALPHA, shaded, with_alpha,
};
use super::*;
use crate::viewport::{clip_segment_at_near_plane, on_near_plane};
use mesh_model::CoonsPatch;

/// Radius of a drawn point, in pixels.
const POINT_RADIUS_PX: f32 = 2.5;
/// Width of the light ring around the dark points of the Surface mode, so a point that
/// lies over the background (a free vertex) shows on a dark theme as well as on faces; also
/// the width of the halo on each side of a free line.
const POINT_RING_WIDTH_PX: f32 = 1.0;
/// Colour of that ring and of the halo of free lines: light and half see-through, so it
/// reads on a dark background and stays faint on a light one.
const HALO_COLOUR: egui::Color32 = egui::Color32::from_rgba_premultiplied(110, 110, 110, 110);
/// Line width of ordinary lines, in pixels.
const LINE_WIDTH_PX: f32 = 1.2;
/// Line width of the cell division lines, in pixels.
const DIVISION_WIDTH_PX: f32 = 0.8;
/// Opacity of the cell division lines.
const DIVISION_ALPHA: f32 = 0.45;
/// Line width of highlighted lines, in pixels.
const HIGHLIGHT_WIDTH_PX: f32 = 3.0;
/// Line width of the outline of the hovered face, in pixels.
const HOVER_OUTLINE_WIDTH_PX: f32 = 2.0;
/// Dash and gap length for projected lines that have no preview, drawn straight.
const DASH_PX: f32 = 6.0;
/// Radius of the ring around a highlighted point, in pixels.
const HIGHLIGHT_RING_RADIUS_PX: f32 = 7.0;
/// Length of the pieces a line is cut into for the hidden-line test, in pixels.
const VISIBILITY_STEP_PX: f32 = 3.0;
/// Most pieces one line segment is cut into for the hidden-line test.
const MAX_PIECES_PER_SEGMENT: usize = 4000;
/// Faces are lit from the eye: a face seen edge-on gets this share of its colour, one seen
/// face-on all of it.
const MIN_LIGHT: f64 = 0.55;
/// Share of the selection colour mixed into a selected face.
const SELECTION_FACE_MIX: f32 = 0.55;
/// Line width of selected (picked, or part of something picked) lines, in pixels.
const SELECTION_WIDTH_PX: f32 = 2.4;
/// Line width of implied lines, which are dashed, in pixels.
const IMPLIED_WIDTH_PX: f32 = 1.6;
/// Largest size of a hatch cell of an implied face on screen (the mean of its two sides,
/// so a face seen at a glancing angle gets denser like a texture would), in pixels; cells
/// are halved down to it, so they are between half of it and it.
const HATCH_CELL_PX: f32 = 28.0;
/// Most times a face's hatch cells are halved when zooming in.
const MAX_HATCH_HALVINGS: u32 = 7;
/// Line width of the hatch lines of an implied face, in pixels.
const HATCH_WIDTH_PX: f32 = 1.0;
/// Line width of the stripes over loose faces, in pixels.
const LOOSE_STRIPE_WIDTH_PX: f32 = 1.6;
/// Opacity of points and lines a set filter dims.
const DIMMED_ALPHA: f32 = 0.25;
/// Radius of the ring that marks a stack (elements exactly on top of each other), in pixels.
const STACK_RING_RADIUS_PX: f32 = 6.0;

/// A full drawing of a view slower than this (seconds) makes moving views use a coarse depth
/// buffer: zoomed in, the faces cover the screen several layers deep and filling the buffer
/// is most of a frame.
const COARSE_ABOVE_S: f64 = 0.004;
/// The share of the depth buffer's resolution (per direction) a moving view gets.
const COARSE_FRACTION: f32 = 0.5;
/// Seconds a view must rest before a coarse drawing is replaced by a full one.
const REST_BEFORE_FULL_S: f64 = 0.15;
impl ModelScene {
    /// Draws the scene into one pane and returns the element under the pointer that the pick
    /// kinds allow, if any. `slot` names the pane (from 0): each pane keeps its own drawn view.
    ///
    /// Selected points, lines whose ends are both selected and faces whose corners all are
    /// are drawn in the selection colour. A set filter dims the points and lines of the other
    /// kinds (selected ones stay bright). Hovering finds a point, else a line, else a face or
    /// the block of the front face, as far as the pick kinds allow.
    pub fn draw(
        &mut self,
        slot: usize,
        painter: &egui::Painter,
        view: &SceneView,
    ) -> Option<Hovered> {
        let SceneView {
            camera,
            rect,
            options,
            highlight,
            selection,
            filter,
            pick,
            pointer,
            geometry,
        } = *view;
        let visuals = painter.ctx().global_style().visuals.clone();
        let ink = visuals.text_color();
        let accent = visuals.selection.stroke.color;
        let projector = Projector {
            camera,
            basis: camera.compute_basis(),
            centre: crate::viewport::rect_centre(rect),
            near: camera.near_plane(),
        };
        let (selected_faces, implied_faces): (BTreeSet<usize>, Vec<usize>) = if selection.is_empty()
        {
            (BTreeSet::new(), Vec::new())
        } else {
            let mut covered = BTreeSet::new();
            let mut implied = Vec::new();
            for (i, face) in self.faces.iter().enumerate() {
                if self.is_face_hidden(i) || !selection.contains_all(&face.corners) {
                    continue;
                }
                if selection.is_covered(ElementKind::Face, &face.corners) {
                    covered.insert(i);
                } else {
                    implied.push(i);
                }
            }
            (covered, implied)
        };
        let key = ViewKey {
            camera: *camera,
            rect,
            options: *options,
            highlight: highlight.clone(),
            accent,
            selected_faces,
        };
        if self.drawn.len() <= slot {
            self.drawn.resize(slot + 1, None);
        }
        // A moving view (only its camera changed) is drawn with a coarse depth buffer when
        // full drawings are slow, and again in full once it has rested.
        let now = painter.ctx().input(|i| i.time);
        let is_slow = self
            .last_full_draw_s
            .is_some_and(|seconds| seconds > COARSE_ABOVE_S);
        let redraw = match self.drawn[slot].as_ref() {
            None => Some((false, now)),
            Some(drawn) if drawn.key != key => {
                let is_moving = drawn.key.camera != key.camera
                    && ViewKey {
                        camera: key.camera,
                        ..drawn.key.clone()
                    } == key;
                Some((is_moving && is_slow, now))
            }
            Some(drawn) if drawn.is_coarse => {
                if now - drawn.changed_at >= REST_BEFORE_FULL_S {
                    Some((false, drawn.changed_at))
                } else {
                    painter
                        .ctx()
                        .request_repaint_after_secs(REST_BEFORE_FULL_S as f32);
                    None
                }
            }
            Some(_) => None,
        };
        if let Some((is_coarse, changed_at)) = redraw {
            let started = std::time::Instant::now();
            let mut drawn = self.draw_view(key, &projector, is_coarse);
            if is_coarse {
                painter
                    .ctx()
                    .request_repaint_after_secs(REST_BEFORE_FULL_S as f32);
            } else {
                self.last_full_draw_s = Some(started.elapsed().as_secs_f64());
            }
            drawn.changed_at = changed_at;
            self.drawn[slot] = Some(drawn);
        }
        let Some(drawn) = &self.drawn[slot] else {
            return None;
        };

        let (line_colour, point_colour) = if options.mode == DisplayMode::Surface {
            (SURFACE_EDGE_COLOUR, SURFACE_EDGE_COLOUR)
        } else {
            (ink.gamma_multiply(0.8), ink)
        };
        let dim = |colour: egui::Color32, kind: ElementKind| {
            if filter.dims(kind) {
                colour.gamma_multiply(DIMMED_ALPHA)
            } else {
                colour
            }
        };
        let mut shapes = Vec::new();
        if let Some(mesh) = &drawn.face_mesh {
            shapes.push(egui::Shape::Mesh(mesh.clone()));
        }
        shapes.extend(geometry.cloned());
        let division_stroke = egui::Stroke::new(
            DIVISION_WIDTH_PX,
            line_colour.gamma_multiply(DIVISION_ALPHA),
        );
        for run in &drawn.division_runs {
            shapes.push(egui::Shape::line(run.clone(), division_stroke));
        }
        let line_stroke = egui::Stroke::new(LINE_WIDTH_PX, dim(line_colour, ElementKind::Line));
        let selected_stroke = egui::Stroke::new(SELECTION_WIDTH_PX, SELECTION_COLOUR);
        let implied_stroke = egui::Stroke::new(IMPLIED_WIDTH_PX, SELECTION_COLOUR);
        if options.mode.draws_faces() {
            let stripe_colour = if options.mode == DisplayMode::XRay {
                LOOSE_STRIPE_COLOUR.gamma_multiply(0.5)
            } else {
                LOOSE_STRIPE_COLOUR
            };
            let stripe_stroke = egui::Stroke::new(LOOSE_STRIPE_WIDTH_PX, stripe_colour);
            let front_test = (options.mode == DisplayMode::Surface)
                .then_some(drawn.depth.as_ref())
                .flatten();
            for (index, face) in self.faces.iter().enumerate() {
                if face.role != FaceRole::Loose
                    || implied_faces.contains(&index)
                    || self.is_face_hidden(index)
                {
                    continue;
                }
                for run in face_hatch(&face.patch, &projector, true) {
                    for pair in run.windows(2) {
                        for piece in front_pieces(pair[0], pair[1], index, front_test) {
                            shapes.push(egui::Shape::line_segment(piece, stripe_stroke));
                        }
                    }
                }
            }
            let hatch_stroke =
                egui::Stroke::new(HATCH_WIDTH_PX, SELECTION_COLOUR.gamma_multiply(0.7));
            let front_test = (options.mode == DisplayMode::Surface)
                .then_some(drawn.depth.as_ref())
                .flatten();
            for index in &implied_faces {
                for run in face_hatch(&self.faces[*index].patch, &projector, false) {
                    for pair in run.windows(2) {
                        for piece in front_pieces(pair[0], pair[1], *index, front_test) {
                            shapes.push(egui::Shape::line_segment(piece, hatch_stroke));
                        }
                    }
                }
            }
        }
        if options.mode == DisplayMode::Surface {
            let halo = egui::Stroke::new(
                LINE_WIDTH_PX + 2.0 * POINT_RING_WIDTH_PX,
                dim(HALO_COLOUR, ElementKind::Line),
            );
            for run in &drawn.line_runs {
                let line = &self.lines[run.line];
                let (a, b) = line.ends;
                if line.is_free && !(selection.contains(a) && selection.contains(b)) {
                    push_run(&mut shapes, run, halo);
                }
            }
        }
        for run in &drawn.line_runs {
            let (a, b) = self.lines[run.line].ends;
            if !(selection.contains(a) && selection.contains(b)) {
                push_run(&mut shapes, run, line_stroke);
            } else if selection.is_covered(ElementKind::Line, &[a, b]) {
                push_run(&mut shapes, run, selected_stroke);
            } else {
                shapes.extend(egui::Shape::dashed_line(
                    &run.points,
                    implied_stroke,
                    DASH_PX,
                    DASH_PX * 0.6,
                ));
            }
        }
        let leader_stroke =
            egui::Stroke::new(1.0, dim(ink, ElementKind::Point).gamma_multiply(0.6));
        for [on_geometry, written] in &drawn.projection_leaders {
            // A thin dashed line from the point on its geometry back to a small cross where
            // the dictionary has it.
            shapes.extend(egui::Shape::dashed_line(
                &[*on_geometry, *written],
                leader_stroke,
                DASH_PX * 0.5,
                DASH_PX * 0.5,
            ));
            let r = POINT_RADIUS_PX;
            for diagonal in [egui::vec2(r, r), egui::vec2(r, -r)] {
                shapes.push(egui::Shape::line_segment(
                    [*written - diagonal, *written + diagonal],
                    leader_stroke,
                ));
            }
        }
        let point_colour = dim(point_colour, ElementKind::Point);
        let point_ring = (options.mode == DisplayMode::Surface)
            .then(|| egui::Stroke::new(POINT_RING_WIDTH_PX, dim(HALO_COLOUR, ElementKind::Point)));
        for mark in &drawn.point_marks {
            let point = &self.points[mark.index];
            if selection.contains(point.id) {
                shapes.push(egui::Shape::circle_filled(
                    mark.screen,
                    POINT_RADIUS_PX * 1.5,
                    SELECTION_COLOUR,
                ));
            } else if point.is_projected {
                shapes.push(egui::Shape::circle_stroke(
                    mark.screen,
                    POINT_RADIUS_PX,
                    egui::Stroke::new(1.2, point_colour),
                ));
            } else {
                shapes.push(egui::Shape::circle_filled(
                    mark.screen,
                    POINT_RADIUS_PX,
                    point_colour,
                ));
                if let Some(ring) = point_ring {
                    shapes.push(egui::Shape::circle_stroke(
                        mark.screen,
                        POINT_RADIUS_PX + POINT_RING_WIDTH_PX / 2.0,
                        ring,
                    ));
                }
            }
        }
        for (index, screen) in &drawn.stack_marks {
            let colour = dim(ink, self.stacks[*index].kind);
            shapes.push(egui::Shape::circle_stroke(
                *screen,
                STACK_RING_RADIUS_PX,
                egui::Stroke::new(1.3, colour.gamma_multiply(0.85)),
            ));
        }
        let highlight_stroke = egui::Stroke::new(HIGHLIGHT_WIDTH_PX, accent);
        for index in &highlight.lines {
            let line = &self.lines[*index];
            for run in visible_runs(&line.points, &projector, None, rect) {
                push_run(
                    &mut shapes,
                    &LineRun {
                        points: run,
                        is_stand_in: line.is_stand_in,
                        line: *index,
                    },
                    highlight_stroke,
                );
            }
        }
        for mark in &drawn.highlighted_marks {
            shapes.push(egui::Shape::circle_stroke(
                mark.screen,
                HIGHLIGHT_RING_RADIUS_PX,
                egui::Stroke::new(2.0, accent),
            ));
            shapes.push(egui::Shape::circle_filled(
                mark.screen,
                POINT_RADIUS_PX * 1.6,
                accent,
            ));
        }
        painter.extend(shapes);

        let pointer = pointer.filter(|p| rect.contains(*p))?;
        if pick.points
            && let Some(mark) = drawn.nearest_mark(pointer)
        {
            let point = &self.points[mark.index];
            draw_ring(painter, mark.screen, POINT_RADIUS_PX * 2.4, accent);
            painter.text(
                mark.screen + egui::vec2(8.0, -8.0),
                egui::Align2::LEFT_BOTTOM,
                point_label(point.id, point.name.as_deref()),
                egui::FontId::proportional(13.0),
                ink,
            );
            return Some(Hovered::Point(HoveredPoint {
                id: point.id,
                name: point.name.clone(),
                position: point.position,
            }));
        }
        if pick.lines
            && let Some(index) = drawn.nearest_line(pointer)
        {
            let line = &self.lines[index];
            let stroke = egui::Stroke::new(HOVER_OUTLINE_WIDTH_PX + 0.5, accent);
            for run in visible_runs(&line.points, &projector, None, rect) {
                painter.add(egui::Shape::line(run, stroke));
            }
            return Some(Hovered::Line(HoveredLine { ends: line.ends }));
        }
        if !pick.faces && !pick.blocks {
            return None;
        }
        let face_index = drawn.depth.as_ref()?.face_at(pointer)?;
        let outline_stroke = egui::Stroke::new(HOVER_OUTLINE_WIDTH_PX, accent);
        if pick.faces {
            let face = &self.faces[face_index];
            for run in visible_runs(&face.outline, &projector, None, rect) {
                painter.add(egui::Shape::line(run, outline_stroke));
            }
            return Some(Hovered::Face(HoveredFace {
                id: face.id,
                corners: face.corners.clone(),
                owner: self.owner_of(&face.role),
            }));
        }
        let block = (self.blocks_of_face.get(face_index)?.iter())
            .map(|index| &self.blocks[*index])
            .find(|block| !self.hidden.blocks.contains(&block.corners))?;
        for face in &block.faces {
            for run in visible_runs(&self.faces[*face].outline, &projector, None, rect) {
                painter.add(egui::Shape::line(run, outline_stroke));
            }
        }
        Some(Hovered::Block(HoveredBlock {
            id: block.id,
            corners: block.corners.clone(),
        }))
    }

    /// The point of the model under `pointer` in the view drawn last in `slot`, in metres: a
    /// drawn point within hover distance (highlighted or not, as hovering finds it), else the
    /// front face there (Surface and X-ray). `None` over empty space, or in Skeleton away from
    /// a point. Used as the pivot of an orbit and the centre of a wheel zoom.
    pub fn model_point_at(&self, slot: usize, pointer: egui::Pos2) -> Option<DVec3> {
        let drawn = self.drawn.get(slot)?.as_ref()?;
        if let Some(mark) = drawn.nearest_mark(pointer) {
            return Some(self.points[mark.index].position);
        }
        let depth_key = drawn.depth.as_ref()?.depth_key_at(pointer)? as f64;
        let camera = &drawn.key.camera;
        let z = camera.depth_of_key(depth_key);
        if !z.is_finite() || z < camera.near_plane() {
            return None;
        }
        let centre = drawn.key.rect.center();
        Some(camera.unproject(
            DVec2::new(pointer.x as f64, pointer.y as f64),
            DVec2::new(centre.x as f64, centre.y as f64),
            DEFAULT_FOCAL_LENGTH_PX,
            z,
        ))
    }

    /// Computes everything that depends on the camera and the options.
    fn draw_view(&self, key: ViewKey, projector: &Projector, is_coarse: bool) -> DrawnView {
        let options = key.options;
        let mut face_mesh = None;
        let mut depth = None;
        if options.mode.draws_faces() {
            let (mesh, buffer) = self.draw_faces(projector, &key, is_coarse);
            face_mesh = Some(Arc::new(mesh));
            depth = Some(buffer);
        }
        let hidden_line_test = if options.mode == DisplayMode::Surface {
            depth.as_ref()
        } else {
            None
        };
        let mut division_runs = Vec::new();
        if options.show_divisions {
            let shows_internal = match options.mode {
                DisplayMode::Skeleton => true,
                DisplayMode::Surface => false,
                DisplayMode::XRay => options.show_internal_faces,
            };
            let mut faces_by_key: HashMap<Vec<VertexId>, Vec<usize>> = HashMap::new();
            for (index, face) in self.faces.iter().enumerate() {
                faces_by_key
                    .entry(face_key(face.corners.iter().copied()))
                    .or_default()
                    .push(index);
            }
            for line in &self.divisions {
                if (line.is_internal && !shows_internal) || self.hidden.faces.contains(&line.face) {
                    continue;
                }
                let own_faces = faces_by_key.get(&line.face).map_or(&[][..], Vec::as_slice);
                division_runs.extend(visible_runs_on(
                    &line.points,
                    projector,
                    hidden_line_test,
                    key.rect,
                    own_faces,
                ));
            }
        }
        let mut line_runs = Vec::new();
        for (index, line) in self.lines.iter().enumerate() {
            if key.highlight.lines.contains(&index) || self.is_line_hidden(index) {
                continue;
            }
            for run in visible_runs(&line.points, projector, hidden_line_test, key.rect) {
                line_runs.push(LineRun {
                    points: run,
                    is_stand_in: line.is_stand_in,
                    line: index,
                });
            }
        }
        let mut point_marks = Vec::new();
        for (index, point) in self.points.iter().enumerate() {
            if key.highlight.points.contains(&index) || self.is_point_hidden(index) {
                continue;
            }
            let view = projector.view(point.position);
            let Some(screen) = projector.screen(view) else {
                continue;
            };
            let depth_key = projector.depth_key(view);
            let is_hidden = hidden_line_test.is_some_and(|buffer| {
                !buffer.is_visible(screen, depth_key, projector.tolerance(depth_key))
            });
            if !is_hidden {
                point_marks.push(PointMark { index, screen });
            }
        }
        let highlighted_marks = key
            .highlight
            .points
            .iter()
            .filter_map(|index| {
                let view = projector.view(self.points[*index].position);
                let screen = projector.screen(view)?;
                Some(PointMark {
                    index: *index,
                    screen,
                })
            })
            .collect();
        let stack_marks = self
            .stacks
            .iter()
            .enumerate()
            .filter_map(|(index, stack)| {
                let view = projector.view(stack.anchor);
                let screen = projector.screen(view)?;
                let depth_key = projector.depth_key(view);
                let is_hidden = hidden_line_test.is_some_and(|buffer| {
                    !buffer.is_visible(screen, depth_key, projector.tolerance(depth_key))
                });
                (!is_hidden).then_some((index, screen))
            })
            .collect();
        let projection_leaders = point_marks
            .iter()
            .filter_map(|mark| {
                let written = self.points[mark.index].written?;
                let (_, written_in_view) = clip_segment_at_near_plane(
                    projector.view(self.points[mark.index].position),
                    projector.view(written),
                    projector.near,
                )?;
                Some([mark.screen, projector.screen(written_in_view)?])
            })
            .collect();
        DrawnView {
            is_coarse,
            changed_at: 0.0,
            key,
            face_mesh,
            depth,
            division_runs,
            line_runs,
            point_marks,
            highlighted_marks,
            stack_marks,
            projection_leaders,
        }
    }

    /// The faces as one mesh drawn back to front, and the depth buffer of the same faces.
    fn draw_faces(
        &self,
        projector: &Projector,
        key: &ViewKey,
        is_coarse: bool,
    ) -> (egui::Mesh, DepthBuffer) {
        let options = key.options;
        let is_xray = options.mode == DisplayMode::XRay;
        let mut cells: Vec<ProjectedCell> = Vec::new();
        for (face_index, face) in self.faces.iter().enumerate() {
            if self.is_face_hidden(face_index) {
                continue;
            }
            let alpha = match face.role {
                FaceRole::Internal if !(is_xray && options.show_internal_faces) => continue,
                FaceRole::Internal => XRAY_INTERNAL_FACE_ALPHA,
                _ => XRAY_FACE_ALPHA,
            };
            let is_highlighted = key.highlight.faces.contains(&face_index);
            let is_culled = !is_xray && face.is_one_sided;
            for cell in &face.cells {
                let centre = cell.corners.iter().sum::<DVec3>() / 4.0;
                let toward_viewer = projector.toward_viewer(centre);
                if is_culled && cell.normal.dot(toward_viewer) < -1.0e-6 {
                    continue;
                }
                let view: Vec<DVec3> = cell.corners.iter().map(|c| projector.view(*c)).collect();
                let clipped = clip_polygon_at_near_plane(&view, projector.near);
                if clipped.len() < 3 {
                    continue;
                }
                let screen: Option<Vec<egui::Pos2>> =
                    clipped.iter().map(|v| projector.screen(*v)).collect();
                let Some(screen) = screen else {
                    continue;
                };
                let facing = cell.normal.dot(toward_viewer).abs();
                let light = if cell.normal == DVec3::ZERO {
                    1.0
                } else {
                    MIN_LIGHT + (1.0 - MIN_LIGHT) * facing
                };
                let mut colour =
                    self.face_colour(face_index, &face.role, options.colours_by_region);
                if key.selected_faces.contains(&face_index) {
                    colour = mixed(colour, SELECTION_COLOUR, SELECTION_FACE_MIX);
                }
                if is_highlighted {
                    colour = mixed(colour, key.accent, HIGHLIGHT_MIX);
                }
                colour = shaded(colour, light as f32);
                if is_xray {
                    colour = with_alpha(colour, alpha);
                }
                cells.push(ProjectedCell {
                    depth: clipped.iter().map(|v| v.z).sum::<f64>() / clipped.len() as f64,
                    screen,
                    depth_keys: clipped.iter().map(|v| projector.depth_key(*v)).collect(),
                    colour,
                    face_index: face_index as u32,
                });
            }
        }
        cells.sort_by(|a, b| b.depth.total_cmp(&a.depth));
        let mut mesh = egui::Mesh::default();
        let mut buffer = if is_coarse {
            DepthBuffer::with_scale(key.rect, COARSE_FRACTION)
        } else {
            DepthBuffer::new(key.rect)
        };
        for cell in &cells {
            let (screen, depth_keys) = (&cell.screen, &cell.depth_keys);
            let first = mesh.vertices.len() as u32;
            for position in screen {
                mesh.colored_vertex(*position, cell.colour);
            }
            for k in 1..screen.len() - 1 {
                mesh.add_triangle(first, first + k as u32, first + k as u32 + 1);
                buffer.draw_triangle(
                    [screen[0], screen[k], screen[k + 1]],
                    [depth_keys[0], depth_keys[k], depth_keys[k + 1]],
                    cell.face_index,
                );
            }
        }
        (mesh, buffer)
    }
}

/// The ring around a dot that is hovered or picked: a point in the view, a step in the tree.
pub fn draw_ring(painter: &egui::Painter, at: egui::Pos2, radius: f32, colour: egui::Color32) {
    painter.circle_stroke(at, radius, egui::Stroke::new(1.5, colour));
}

/// The cross-hatch of a face on screen, as runs of screen points. The hatch lives in the
/// face's own coordinates ([`CoonsPatch::hatch_lines`]), so it turns and bends with the face
/// and stops at its edges. Its cells start square-ish in metres (whole numbers of cells
/// along each side, in proportion to the side lengths) and are halved, all lines kept, until
/// they are at most [`HATCH_CELL_PX`] on screen (on average over the two sides), so zooming adds lines without moving any.
///
/// With `is_one_way` only the lines of one diagonal are drawn: the stripes of a loose face,
/// which the cross-hatch of an implied selection can never be taken for.
fn face_hatch(patch: &CoonsPatch, projector: &Projector, is_one_way: bool) -> Vec<Vec<egui::Pos2>> {
    let on_screen = |u: f64, v: f64| projector.screen(projector.view(patch.point(u, v)));
    let ends = [(0.0, 0.5), (1.0, 0.5), (0.5, 0.0), (0.5, 1.0)];
    let world: Vec<DVec3> = ends.iter().map(|(u, v)| patch.point(*u, *v)).collect();
    let Some(screen) = ends
        .iter()
        .map(|(u, v)| on_screen(*u, *v))
        .collect::<Option<Vec<_>>>()
    else {
        return Vec::new();
    };
    let (length_u, length_v) = (world[0].distance(world[1]), world[2].distance(world[3]));
    let longest = length_u.max(length_v);
    if longest <= 0.0 {
        return Vec::new();
    }
    let cell = length_u.min(length_v).max(longest / 8.0);
    let base_u = ((length_u / cell).round() as usize).max(1);
    let base_v = ((length_v / cell).round() as usize).max(1);
    let screen_cell = ((screen[0].distance(screen[1]) / base_u as f32)
        * (screen[2].distance(screen[3]) / base_v as f32))
        .sqrt();
    let mut n_halvings = 0;
    while n_halvings < MAX_HATCH_HALVINGS
        && screen_cell / (1u32 << n_halvings) as f32 > HATCH_CELL_PX
    {
        n_halvings += 1;
    }
    let steps = if patch.is_curved() { 8 } else { 1 };
    let (n_u, n_v) = (base_u << n_halvings, base_v << n_halvings);
    let lines = patch.hatch_lines(n_u, n_v, steps);
    let n_kept = if is_one_way {
        (n_u + n_v - 1).min(lines.len())
    } else {
        lines.len()
    };
    lines[..n_kept]
        .iter()
        .flat_map(|line| {
            let mut runs: Vec<Vec<egui::Pos2>> = vec![Vec::new()];
            for point in line {
                match projector.screen(projector.view(*point)) {
                    Some(p) => runs.last_mut().unwrap().push(p),
                    None => runs.push(Vec::new()),
                }
            }
            runs.into_iter().filter(|run| run.len() > 1)
        })
        .collect()
}

/// The pieces of the segment from `start` to `end` where face `face` is the front face
/// (`front_test`, in Surface); the whole segment without a test (X-ray).
fn front_pieces(
    start: egui::Pos2,
    end: egui::Pos2,
    face: usize,
    front_test: Option<&DepthBuffer>,
) -> Vec<[egui::Pos2; 2]> {
    let Some(buffer) = front_test else {
        return vec![[start, end]];
    };
    let n_steps = ((start.distance(end) / VISIBILITY_STEP_PX).ceil() as usize).max(1);
    let mut pieces = Vec::new();
    let mut piece_start: Option<egui::Pos2> = None;
    for k in 0..=n_steps {
        let at = start + (end - start) * (k as f32 / n_steps as f32);
        let is_front = buffer.face_at(at) == Some(face);
        match (is_front, piece_start) {
            (true, None) => piece_start = Some(at),
            (false, Some(from)) => {
                pieces.push([from, at]);
                piece_start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = piece_start {
        pieces.push([from, end]);
    }
    pieces
}

/// Adds a line run as a solid or dashed line.
fn push_run(shapes: &mut Vec<egui::Shape>, run: &LineRun, stroke: egui::Stroke) {
    if run.is_stand_in {
        shapes.extend(egui::Shape::dashed_line(
            &run.points,
            stroke,
            DASH_PX,
            DASH_PX,
        ));
    } else {
        shapes.push(egui::Shape::line(run.points.clone(), stroke));
    }
}

/// The parts of a polyline that are in front of the camera and, with a depth buffer, not
/// hidden behind faces, as screen polylines.
fn visible_runs(
    world: &[DVec3],
    projector: &Projector,
    depth: Option<&DepthBuffer>,
    rect: egui::Rect,
) -> Vec<Vec<egui::Pos2>> {
    visible_runs_on(world, projector, depth, rect, &[])
}

/// [`visible_runs`] for a curve lying on the faces `own_faces` (by their position in the
/// scene): where one of them is the front face, the curve shows whatever the depths say, so
/// a face's flat tessellation cannot hide the grid drawn on its true, curved surface.
fn visible_runs_on(
    world: &[DVec3],
    projector: &Projector,
    depth: Option<&DepthBuffer>,
    rect: egui::Rect,
    own_faces: &[usize],
) -> Vec<Vec<egui::Pos2>> {
    let mut runs = Vec::new();
    let mut current: Vec<egui::Pos2> = Vec::new();
    let flush = |current: &mut Vec<egui::Pos2>, runs: &mut Vec<Vec<egui::Pos2>>| {
        if current.len() >= 2 {
            runs.push(std::mem::take(current));
        } else {
            current.clear();
        }
    };
    let view: Vec<DVec3> = world.iter().map(|p| projector.view(*p)).collect();
    for pair in view.windows(2) {
        let Some((a, b)) = clip_segment_at_near_plane(pair[0], pair[1], projector.near) else {
            flush(&mut current, &mut runs);
            continue;
        };
        let (Some(start), Some(end)) = (projector.screen(a), projector.screen(b)) else {
            flush(&mut current, &mut runs);
            continue;
        };
        let Some(depth) = depth else {
            if current.last() != Some(&start) {
                flush(&mut current, &mut runs);
                current.push(start);
            }
            current.push(end);
            continue;
        };
        let Some((s_from, s_to)) = clip_to_rect(start, end, rect.expand(4.0)) else {
            flush(&mut current, &mut runs);
            continue;
        };
        if s_from > 0.0 {
            flush(&mut current, &mut runs);
        }
        let (key_a, key_b) = (projector.depth_key(a), projector.depth_key(b));
        let at = |s: f32| start + (end - start) * s;
        let length = start.distance(end) * (s_to - s_from);
        let n_pieces =
            ((length / VISIBILITY_STEP_PX).ceil() as usize).clamp(1, MAX_PIECES_PER_SEGMENT);
        for k in 0..n_pieces {
            let s_a = s_from + (s_to - s_from) * k as f32 / n_pieces as f32;
            let s_b = s_from + (s_to - s_from) * (k + 1) as f32 / n_pieces as f32;
            let s_mid = (s_a + s_b) / 2.0;
            let key_mid = key_a + (key_b - key_a) * s_mid;
            let is_on_own_face = !own_faces.is_empty()
                && depth
                    .face_at(at(s_mid))
                    .is_some_and(|face| own_faces.contains(&face));
            if is_on_own_face || depth.is_visible(at(s_mid), key_mid, projector.tolerance(key_mid))
            {
                if current.is_empty() {
                    current.push(at(s_a));
                }
                current.push(at(s_b));
            } else {
                flush(&mut current, &mut runs);
            }
        }
        if s_to < 1.0 {
            flush(&mut current, &mut runs);
        }
    }
    flush(&mut current, &mut runs);
    runs
}

/// The parameter range `[s_from, s_to]` of the segment from `start` to `end` inside `rect`
/// (Liang–Barsky), or `None` if it misses.
fn clip_to_rect(start: egui::Pos2, end: egui::Pos2, rect: egui::Rect) -> Option<(f32, f32)> {
    let delta = end - start;
    let mut range = (0.0f32, 1.0f32);
    for (p, q) in [
        (-delta.x, start.x - rect.min.x),
        (delta.x, rect.max.x - start.x),
        (-delta.y, start.y - rect.min.y),
        (delta.y, rect.max.y - start.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                range.0 = range.0.max(t);
            } else {
                range.1 = range.1.min(t);
            }
        }
    }
    (range.0 <= range.1).then_some(range)
}

/// Clips a view-space polygon to `z >= near_plane` (Sutherland–Hodgman with one plane).
fn clip_polygon_at_near_plane(polygon: &[DVec3], near_plane: f64) -> Vec<DVec3> {
    let mut clipped = Vec::with_capacity(polygon.len() + 1);
    for (i, current) in polygon.iter().enumerate() {
        let next = polygon[(i + 1) % polygon.len()];
        let (is_current_in, is_next_in) = (current.z >= near_plane, next.z >= near_plane);
        if is_current_in {
            clipped.push(*current);
        }
        if is_current_in != is_next_in {
            let t = (near_plane - current.z) / (next.z - current.z);
            clipped.push(on_near_plane(*current + (next - *current) * t, near_plane));
        }
    }
    clipped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::scene::tests::model_of;

    #[test]
    fn lines_and_faces_through_the_camera_are_cut_not_dropped() {
        let model = model_of("tutorials/rotatingCube.blockMeshDict");
        let scene = ModelScene::from_model(&model);
        let (min, max) = scene.bounds().unwrap();
        let mut camera = CameraState::home();
        camera.world_target = (min + max) / 2.0;
        camera.distance = (max - min).length() * 0.05;
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let projector = Projector {
            camera: &camera,
            basis: camera.compute_basis(),
            centre: DVec2::new(400.0, 300.0),
            near: camera.near_plane(),
        };
        let mut n_crossing = 0;
        for line in &scene.lines {
            let depths: Vec<f64> = line.points.iter().map(|p| projector.view(*p).z).collect();
            let is_crossing = depths.iter().any(|z| *z < projector.near)
                && depths.iter().any(|z| *z > projector.near * 2.0);
            if !is_crossing {
                continue;
            }
            n_crossing += 1;
            assert!(
                !visible_runs(&line.points, &projector, None, rect).is_empty(),
                "a line through the near plane keeps its part in front"
            );
        }
        assert!(n_crossing > 0, "the camera sits inside the model");
        let key = ViewKey {
            camera,
            rect,
            options: ViewOptions {
                mode: DisplayMode::XRay,
                ..ViewOptions::default()
            },
            highlight: Highlight::default(),
            accent: egui::Color32::WHITE,
            selected_faces: BTreeSet::new(),
        };
        let (mesh, _) = scene.draw_faces(&projector, &key, false);
        let n_faces_cut = scene
            .faces
            .iter()
            .filter(|f| {
                let depths: Vec<f64> = f
                    .cells
                    .iter()
                    .flat_map(|c| c.corners)
                    .map(|p| projector.view(p).z)
                    .collect();
                depths.iter().any(|z| *z < projector.near)
                    && depths.iter().any(|z| *z > projector.near)
            })
            .count();
        assert!(n_faces_cut > 0);
        assert!(
            !mesh.vertices.is_empty(),
            "faces cut by the near plane are still drawn"
        );
    }

    #[test]
    fn segments_are_clipped_to_the_rectangle_and_polygons_to_the_near_plane() {
        let rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(10.0, 10.0));
        let (from, to) = clip_to_rect(egui::pos2(-10.0, 5.0), egui::pos2(20.0, 5.0), rect).unwrap();
        assert!((from - 1.0 / 3.0).abs() < 1e-6 && (to - 2.0 / 3.0).abs() < 1e-6);
        assert!(clip_to_rect(egui::pos2(-5.0, -5.0), egui::pos2(-1.0, 20.0), rect).is_none());
        let polygon = [
            DVec3::new(0.0, 0.0, -1.0),
            DVec3::new(1.0, 0.0, 1.0),
            DVec3::new(0.0, 1.0, 1.0),
        ];
        let clipped = clip_polygon_at_near_plane(&polygon, 0.5);
        assert_eq!(clipped.len(), 4);
        assert!(
            clipped.iter().all(|v| v.z >= 0.5),
            "cut corners lie exactly on the plane, never in front of it"
        );
    }
}
