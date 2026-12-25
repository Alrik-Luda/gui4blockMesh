//! The open dictionary as the viewport draws it: its points, its lines (curves sampled once
//! when the model is loaded), its faces (filled in from their boundary lines), its blocks and,
//! on request, the cell divisions on every block face, in one of three display modes, with the
//! hovered, the highlighted and the selected elements. It also finds what is under the cursor
//! (points, lines, faces, blocks, as the selection filter allows) and what a selection box
//! encloses.
//!
//! egui's painter has no depth test, so faces are drawn back to front and a software depth
//! buffer (`depth::DepthBuffer`) decides which lines and points are hidden behind them.
//! Everything that depends on the camera is computed once per view and pane and reused while
//! only the pointer moves.
//!
//! This file holds the scene's data, how it is built from the model, and what is asked of it
//! outside drawing (boxes, highlights, focusing, selection keys, the patch rows of the
//! legend); `draw.rs` draws it into a pane and finds what is under the pointer; `faces.rs`,
//! `surface.rs`, `divisions.rs`, `stacks.rs`, `depth.rs`, `palette.rs` and `legend.rs`
//! hold the parts named after them.

mod depth;
mod divisions;
mod draw;
mod faces;
pub mod legend;
mod palette;
mod projection;
mod stacks;
mod surface;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use glam::{DVec2, DVec3};
use mesh_model::ids::point_list;
use mesh_model::{
    BlockId, BlockMeshModel, ElementKey, FaceId, FaceKind, HEX_EDGE_CORNERS, LineId, LineShape,
    VertexId, sample_line_shape,
};

use self::depth::DepthBuffer;
use self::divisions::{DivisionLine, division_lines};
pub use self::draw::draw_ring;
pub use self::faces::FaceRole;
use self::faces::{FaceInfo, PatchSummary, SceneFace, build_face, face_infos, patches_in_order};
use self::palette::{
    DEFAULT_PATCH_COLOUR, INTERNAL_FACE_COLOUR, LOOSE_FACE_COLOUR, mixed, patch_colour,
};
pub use self::projection::{EDGE_PREVIEW_POINTS, ProjectionCache, ProjectionPreview};
pub use self::stacks::{PositionKey, SceneStack, position_key};
use self::stacks::{StackCandidate, find_stacks};
use self::surface::{blocks_by_face, face_key};
use super::bounds_of;
use super::camera::{CameraBasis, CameraState, DEFAULT_FOCAL_LENGTH_PX, Projection};
use crate::selection::{ElementKind, PickKinds, Selection, SelectionFilter};
use text_src::{Message, labels, status};

/// Points per quarter circle or spline segment when sampling curves.
const CURVE_SAMPLES_PER_SPAN: usize = 12;
/// How close the pointer must be to a point to hover it, in pixels.
const HOVER_DISTANCE_PX: f32 = 8.0;
/// Smallest box half-size used when focusing an element, as a share of the model's half
/// diagonal, so a single point is shown with its surroundings.
/// Share of the viewport width the longest visible dimension of a focused element takes
/// (`F`), whatever its size, so working across scales looks the same.
pub const FOCUS_WIDTH_SHARE: f64 = 0.2;
/// The size a focused point (no extent of its own) counts as, as a share of the model's
/// diagonal.
const POINT_FOCUS_SIZE_FRACTION: f64 = 0.02;
/// Colour of selected elements: orange, apart from the theme's accent used for hover and
/// highlight.
pub const SELECTION_COLOUR: egui::Color32 = egui::Color32::from_rgb(255, 150, 40);

/// How much of the model is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisplayMode {
    /// Points and lines only.
    Skeleton,
    /// Opaque external faces in their patch colours; hidden lines and points are not drawn.
    #[default]
    Surface,
    /// See-through faces, internal ones included; every line and point is drawn.
    XRay,
}

impl DisplayMode {
    /// The name shown in the menu and in notices.
    pub fn label(self) -> &'static str {
        match self {
            DisplayMode::Skeleton => text_src::label(labels::view::SKELETON),
            DisplayMode::Surface => text_src::label(labels::view::SURFACE),
            DisplayMode::XRay => text_src::label(labels::view::X_RAY),
        }
    }

    /// The word a saved view stores for the mode.
    pub fn key(self) -> &'static str {
        match self {
            DisplayMode::Skeleton => "skeleton",
            DisplayMode::Surface => "surface",
            DisplayMode::XRay => "xray",
        }
    }

    /// The mode a saved view's word stands for; `None` for an unknown word.
    pub fn from_key(key: &str) -> Option<Self> {
        [
            DisplayMode::Skeleton,
            DisplayMode::Surface,
            DisplayMode::XRay,
        ]
        .into_iter()
        .find(|mode| mode.key() == key)
    }

    /// True if faces are drawn.
    pub fn draws_faces(self) -> bool {
        self != DisplayMode::Skeleton
    }
}

/// How the viewport draws the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewOptions {
    /// What is drawn.
    pub mode: DisplayMode,
    /// Whether X-ray shows the faces between blocks.
    pub show_internal_faces: bool,
    /// Whether the cell divisions are drawn as a grid on the block faces, in every mode.
    pub show_divisions: bool,
    /// True to colour the outer faces by the region (cell zone) of their block instead of by
    /// their patch (`F3`).
    pub colours_by_region: bool,
    /// Whether the surfaces of the dictionary's geometry are drawn (`Alt+G`); each of them
    /// can also be switched off on its own.
    pub show_geometry: bool,
    /// Whether a small mark shows the world origin.
    pub show_origin: bool,
    /// Whether faint lines show the world X, Y and Z axes through the origin.
    pub show_world_axes: bool,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            mode: DisplayMode::default(),
            show_internal_faces: true,
            show_divisions: false,
            colours_by_region: false,
            show_geometry: true,
            show_origin: true,
            show_world_axes: true,
        }
    }
}

/// One line of the model, ready to draw.
#[derive(Clone, Debug)]
struct SceneLine {
    /// Points along the curve in metres, from start to end.
    points: Vec<DVec3>,
    /// End points, to orient the samples when a face side runs the other way.
    ends: (VertexId, VertexId),
    /// A projected line that could not be put onto its geometry (its surface is not read, or
    /// it follows a curve geometry): it is drawn straight and dashed, as a stand-in.
    is_stand_in: bool,
    /// No face of the model has this line as a side: in the Surface mode it gets a light
    /// halo, like the points, so it shows over the background on a dark theme.
    is_free: bool,
}

/// One point of the model, ready to draw.
#[derive(Clone, Debug)]
struct ScenePoint {
    id: VertexId,
    position: DVec3,
    name: Option<String>,
    is_projected: bool,
    /// Where the dictionary has the point, if blockMesh will move it from there onto its
    /// geometry: `position` is then where it will be.
    written: Option<DVec3>,
}

/// One block of the model: its corner points and its faces.
#[derive(Clone, Debug)]
struct SceneBlock {
    id: BlockId,
    /// Its distinct corner points, sorted (fewer than eight for a collapsed block).
    corners: Vec<VertexId>,
    /// Its faces, by their position in the scene.
    faces: Vec<usize>,
    /// Its region, by its position in [`ModelScene::region_names`]; `None` for the default
    /// region.
    region: Option<usize>,
}

/// Lines, points and faces to highlight, by their position in the scene.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Highlight {
    lines: BTreeSet<usize>,
    points: BTreeSet<usize>,
    faces: BTreeSet<usize>,
}

impl Highlight {
    /// True if nothing is highlighted.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.points.is_empty() && self.faces.is_empty()
    }
}

/// The hovered point, for the status bar.
#[derive(Clone, Debug, PartialEq)]
pub struct HoveredPoint {
    /// The point.
    pub id: VertexId,
    /// Its name in the dictionary, if any.
    pub name: Option<String>,
    /// Where it is, in metres.
    pub position: DVec3,
}

/// The hovered face, for the status bar.
#[derive(Clone, Debug, PartialEq)]
pub struct HoveredFace {
    /// The face.
    pub id: FaceId,
    /// Its corners, as the dictionary numbers them.
    pub corners: Vec<VertexId>,
    /// What it belongs to, for example `patch inlet (patch)` or `internal face`.
    pub owner: String,
}

/// The hovered line, for the status bar.
#[derive(Clone, Debug, PartialEq)]
pub struct HoveredLine {
    /// Its end points.
    pub ends: (VertexId, VertexId),
}

/// The hovered block, for the status bar.
#[derive(Clone, Debug, PartialEq)]
pub struct HoveredBlock {
    /// The block.
    pub id: BlockId,
    /// Its distinct corner points.
    pub corners: Vec<VertexId>,
}

/// The element under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub enum Hovered {
    /// A point (points win over the lines and faces behind them).
    Point(HoveredPoint),
    /// A line (lines win over the faces behind them).
    Line(HoveredLine),
    /// A face.
    Face(HoveredFace),
    /// A block (only with the block filter).
    Block(HoveredBlock),
}

impl Hovered {
    /// Its kind.
    pub fn kind(&self) -> ElementKind {
        match self {
            Hovered::Point(_) => ElementKind::Point,
            Hovered::Line(_) => ElementKind::Line,
            Hovered::Face(_) => ElementKind::Face,
            Hovered::Block(_) => ElementKind::Block,
        }
    }

    /// Its points, as the selection stores them.
    pub fn points(&self) -> Vec<VertexId> {
        match self {
            Hovered::Point(point) => vec![point.id],
            Hovered::Line(line) => vec![line.ends.0, line.ends.1],
            Hovered::Face(face) => face.corners.clone(),
            Hovered::Block(block) => block.corners.clone(),
        }
    }
}

/// What one pane draws: the camera and options, what is highlighted and selected, which
/// kinds the filter dims and the cursor may find, and the pointer.
#[derive(Clone, Copy, Debug)]
pub struct SceneView<'a> {
    /// The pane's camera.
    pub camera: &'a CameraState,
    /// The pane.
    pub rect: egui::Rect,
    /// Display mode and toggles.
    pub options: &'a ViewOptions,
    /// What a report click highlighted.
    pub highlight: &'a Highlight,
    /// The selected points.
    pub selection: &'a Selection,
    /// The selection filter, which dims the kinds it excludes.
    pub filter: SelectionFilter,
    /// The kinds the pointer may find now.
    pub pick: PickKinds,
    /// The pointer, if it is over the pane.
    pub pointer: Option<egui::Pos2>,
    /// The geometry surfaces as one shape ([`crate::viewport::geometry::GeometryLayer`]),
    /// drawn over the model's faces and under its lines and points.
    pub geometry: Option<&'a egui::Shape>,
}

/// What a drawn view depends on; while it stays the same, the view is reused.
#[derive(Clone, Debug, PartialEq)]
struct ViewKey {
    camera: CameraState,
    rect: egui::Rect,
    options: ViewOptions,
    highlight: Highlight,
    accent: egui::Color32,
    /// Faces whose corners are all selected.
    selected_faces: BTreeSet<usize>,
}

/// A visible point and where it is on screen.
#[derive(Clone, Copy, Debug)]
struct PointMark {
    index: usize,
    screen: egui::Pos2,
}

/// A visible stretch of a line on screen.
#[derive(Clone, Debug)]
struct LineRun {
    points: Vec<egui::Pos2>,
    is_stand_in: bool,
    /// The line it belongs to, by its position in the scene.
    line: usize,
}

/// Everything drawn for one camera and set of options.
#[derive(Clone, Debug)]
struct DrawnView {
    key: ViewKey,
    /// Drawn with a coarser depth buffer, while the view moved.
    is_coarse: bool,
    /// When (egui seconds) the key last changed.
    changed_at: f64,
    face_mesh: Option<Arc<egui::Mesh>>,
    depth: Option<DepthBuffer>,
    division_runs: Vec<Vec<egui::Pos2>>,
    line_runs: Vec<LineRun>,
    /// Visible points that are not highlighted.
    point_marks: Vec<PointMark>,
    /// Highlighted points, drawn with a ring and never hidden.
    highlighted_marks: Vec<PointMark>,
    /// Visible stack rings: the stack and where its ring is on screen.
    stack_marks: Vec<(usize, egui::Pos2)>,
    /// For each visible point that blockMesh will move onto its geometry: from where it is
    /// drawn (on the geometry) to where the dictionary has it.
    projection_leaders: Vec<[egui::Pos2; 2]>,
}

impl DrawnView {
    /// The drawn line nearest to `pointer` within hover distance (by its scene position).
    fn nearest_line(&self, pointer: egui::Pos2) -> Option<usize> {
        self.line_runs
            .iter()
            .flat_map(|run| {
                run.points.windows(2).map(move |pair| {
                    (
                        crate::viewport::distance_to_segment(pointer, pair[0], pair[1]),
                        run.line,
                    )
                })
            })
            .filter(|(distance, _)| *distance <= HOVER_DISTANCE_PX)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, line)| line)
    }

    /// The drawn point nearest to `pointer` within hover distance, highlighted ones included:
    /// what hovering shows and what an orbit started there turns around.
    fn nearest_mark(&self, pointer: egui::Pos2) -> Option<&PointMark> {
        self.point_marks
            .iter()
            .chain(&self.highlighted_marks)
            .map(|mark| (mark.screen.distance(pointer), mark))
            .filter(|(distance, _)| *distance <= HOVER_DISTANCE_PX)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, mark)| mark)
    }
}

/// One small quad of a face, projected and coloured, waiting to be sorted back to front.
struct ProjectedCell {
    /// Mean view depth, the sort key.
    depth: f64,
    /// Corners on screen (three to five after clipping at the near plane).
    screen: Vec<egui::Pos2>,
    /// Depth key at each corner, for the depth buffer.
    depth_keys: Vec<f32>,
    /// Fill colour, lit and with its X-ray opacity.
    colour: egui::Color32,
    /// The face it belongs to, by its position in the scene.
    face_index: u32,
}

/// Camera projection with the basis computed once.
struct Projector<'a> {
    camera: &'a CameraState,
    basis: CameraBasis,
    centre: DVec2,
    near: f64,
}

impl Projector<'_> {
    fn view(&self, world: DVec3) -> DVec3 {
        self.camera.world_to_view_in(&self.basis, world)
    }

    fn screen(&self, view: DVec3) -> Option<egui::Pos2> {
        self.camera
            .project_view_to_screen(view, self.centre, DEFAULT_FOCAL_LENGTH_PX)
            .map(|s| egui::pos2(s.x as f32, s.y as f32))
    }

    /// The depth key of a view-space point, for the depth buffer.
    fn depth_key(&self, view: DVec3) -> f32 {
        self.camera.depth_key(view) as f32
    }

    /// How far a depth key may lie behind a surface and still count as on it.
    fn tolerance(&self, depth_key: f32) -> f32 {
        self.camera.depth_key_tolerance(depth_key as f64) as f32
    }

    /// Unit vector from a world point toward the viewer: toward the eye in perspective, against
    /// the viewing direction everywhere in orthographic.
    fn toward_viewer(&self, world: DVec3) -> DVec3 {
        match self.camera.projection {
            Projection::Perspective => {
                (self.camera.compute_eye_position() - world).normalize_or_zero()
            }
            Projection::Orthographic => -self.basis.forward,
        }
    }
}

/// The drawable form of a model.
#[derive(Clone, Debug, Default)]
pub struct ModelScene {
    lines: Vec<SceneLine>,
    points: Vec<ScenePoint>,
    faces: Vec<SceneFace>,
    /// Grid lines of the cell divisions on the block faces.
    divisions: Vec<DivisionLine>,
    line_index: HashMap<LineId, usize>,
    /// Lines by their end points, smaller id first.
    line_by_ends: HashMap<(VertexId, VertexId), usize>,
    point_index: HashMap<VertexId, usize>,
    face_index: HashMap<FaceId, usize>,
    patches: Vec<PatchSummary>,
    /// Name and type word of the dictionary's `defaultPatch`, if it has one.
    default_patch: Option<(String, String)>,
    bounds: Option<(DVec3, DVec3)>,
    /// The blocks.
    blocks: Vec<SceneBlock>,
    /// The blocks each face belongs to (one, or two for a face between blocks).
    blocks_of_face: Vec<Vec<usize>>,
    /// The view drawn last in each slot (one per viewport pane), reused while nothing it
    /// depends on changes.
    drawn: Vec<Option<DrawnView>>,
    /// Seconds the last full-resolution drawing of a view took: above
    /// `COARSE_ABOVE_S`, a moving view is drawn with a coarser depth buffer.
    last_full_draw_s: Option<f64>,
    /// Points, lines and faces lying exactly on top of each other.
    stacks: Vec<SceneStack>,
    /// The region names, sorted; their position picks their colour.
    regions: Vec<String>,
    /// What is neither drawn nor picked, though it is in the model.
    hidden: HiddenElements,
}

/// Elements of the model that are hidden in the view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HiddenElements {
    /// The points.
    pub points: HashSet<VertexId>,
    /// The edges, by their sorted ends.
    pub lines: HashSet<Vec<VertexId>>,
    /// The faces, by their sorted corners.
    pub faces: HashSet<Vec<VertexId>>,
    /// The blocks, by their sorted corners.
    pub blocks: HashSet<Vec<VertexId>>,
}

impl HiddenElements {
    /// True if nothing is hidden.
    fn is_empty(&self) -> bool {
        self.points.is_empty()
            && self.lines.is_empty()
            && self.faces.is_empty()
            && self.blocks.is_empty()
    }
}

impl ModelScene {
    /// Hides `hidden`: it is neither drawn nor picked. Its curves and positions stay known,
    /// so what is built on it is drawn as before.
    pub fn hide(&mut self, hidden: HiddenElements) {
        if hidden.is_empty() && self.hidden.is_empty() {
            return;
        }
        self.hidden = hidden;
        // An edge none of whose faces shows stands free: it gets the halo of free edges.
        let sides: HashSet<(VertexId, VertexId)> = (0..self.faces.len())
            .filter(|index| !self.is_face_hidden(*index))
            .flat_map(|index| {
                let corners = &self.faces[index].corners;
                let n = corners.len();
                (0..n).map(move |i| ordered_pair(corners[i], corners[(i + 1) % n]))
            })
            .collect();
        for line in &mut self.lines {
            line.is_free = !sides.contains(&ordered_pair(line.ends.0, line.ends.1));
        }
        self.stacks = self.find_all_stacks();
        self.drawn.clear();
    }

    /// True if point `index` is hidden.
    fn is_point_hidden(&self, index: usize) -> bool {
        self.hidden.points.contains(&self.points[index].id)
    }

    /// True if line `index` is hidden.
    fn is_line_hidden(&self, index: usize) -> bool {
        let (a, b) = self.lines[index].ends;
        !self.hidden.lines.is_empty() && self.hidden.lines.contains(&face_key([a, b]))
    }

    /// True if face `index` is hidden.
    fn is_face_hidden(&self, index: usize) -> bool {
        !self.hidden.faces.is_empty()
            && self
                .hidden
                .faces
                .contains(&face_key(self.faces[index].corners.iter().copied()))
    }

    /// True if a pane's view is drawn with a coarse depth buffer, as while it moves; it is
    /// drawn in full once the view has rested.
    pub fn has_coarse_view(&self) -> bool {
        self.drawn.iter().flatten().any(|drawn| drawn.is_coarse)
    }

    /// The sampled block edges, each as points in metres: for drawings of the model outside
    /// the viewport, such as the template preview.
    pub fn edge_polylines(&self) -> impl Iterator<Item = &[DVec3]> {
        self.lines.iter().map(|line| line.points.as_slice())
    }

    /// The grid lines of the cell divisions, each as points in metres, with true for those
    /// inside the mesh.
    pub fn division_polylines(&self) -> impl Iterator<Item = (&[DVec3], bool)> {
        self.divisions
            .iter()
            .map(|line| (line.points.as_slice(), line.is_internal))
    }

    /// Samples every line, fills in every face and collects every point of `model`. What is
    /// projected onto geometry is drawn where it is written, lines as dashed stand-ins.
    pub fn from_model(model: &BlockMeshModel) -> Self {
        Self::from_model_previewing(model, None)
    }

    /// [`Self::from_model`], with what is projected onto geometry put where blockMesh will
    /// put it, as far as `preview` has the surfaces: projected points sit on their geometry
    /// (and everything that ends at them starts there), projected edges run along it, and
    /// projected faces and their cell divisions lie on it.
    pub fn from_model_previewing(
        model: &BlockMeshModel,
        preview: Option<&ProjectionPreview>,
    ) -> Self {
        let metres_per_unit =
            dialects::openfoam14::metres_per_dictionary_unit(&model.settings().scaling);
        let mut scene = Self::default();
        for (id, vertex) in model.iter_vertices() {
            let written = vertex.world_position;
            let projected = preview
                .and_then(|p| p.point(written, &vertex.projection_geometry))
                .filter(|on_geometry| on_geometry.is_finite());
            scene.point_index.insert(id, scene.points.len());
            scene.points.push(ScenePoint {
                id,
                position: projected.unwrap_or(written),
                name: vertex.name.clone(),
                is_projected: !vertex.projection_geometry.is_empty(),
                written: projected
                    .filter(|on_geometry| *on_geometry != written)
                    .map(|_| written),
            });
        }
        let face_sides: HashSet<(VertexId, VertexId)> = model
            .iter_faces()
            .flat_map(|(_, face)| {
                let n = face.vertices.len();
                (0..n)
                    .map(move |i| ordered_pair(face.vertices[i], face.vertices[(i + 1) % n]))
                    .collect::<Vec<_>>()
            })
            .chain(model.iter_blocks().flat_map(|(_, block)| {
                HEX_EDGE_CORNERS
                    .iter()
                    .map(|[a, b]| ordered_pair(block.vertices[*a], block.vertices[*b]))
                    .collect::<Vec<_>>()
            }))
            .collect();
        for (id, line) in model.iter_lines() {
            let position_of =
                |id: &VertexId| scene.point_index.get(id).map(|i| scene.points[*i].position);
            let (Some(start), Some(end)) = (position_of(&line.start), position_of(&line.end))
            else {
                continue;
            };
            let on_geometry = match (&line.shape, preview) {
                (LineShape::Project(names), Some(preview)) => preview
                    .drawn_edge(start, end, names, metres_per_unit)
                    .filter(|points| points.iter().all(|p| p.is_finite())),
                _ => None,
            };
            let is_stand_in = on_geometry.is_none()
                && matches!(
                    line.shape,
                    LineShape::Project(_) | LineShape::ProjectCurve(_)
                );
            let points = match on_geometry {
                Some(points) => points.as_ref().clone(),
                None => sample_line_shape(start, end, &line.shape, CURVE_SAMPLES_PER_SPAN),
            };
            scene.line_index.insert(id, scene.lines.len());
            scene
                .line_by_ends
                .insert(ordered_pair(line.start, line.end), scene.lines.len());
            scene.lines.push(SceneLine {
                points,
                ends: (line.start, line.end),
                is_stand_in,
                is_free: !face_sides.contains(&ordered_pair(line.start, line.end)),
            });
        }
        scene.patches = patches_in_order(model);
        scene.default_patch = model
            .settings()
            .default_patch
            .as_ref()
            .map(|p| (p.name.clone(), p.patch_type.type_word().to_string()));
        let infos = face_infos(model, &scene.patches);
        for (id, face) in model.iter_faces() {
            let info = infos.get(&id).cloned().unwrap_or(FaceInfo {
                role: FaceRole::Loose,
                owner_centre: None,
            });
            let side_between = |from: VertexId, to: VertexId| scene.side_between(from, to);
            let onto_geometry = |points: &[DVec3], n: (usize, usize)| match (&face.kind, preview) {
                (FaceKind::Project(name), Some(preview)) => {
                    preview.face(name, points, n, metres_per_unit)
                }
                _ => None,
            };
            let projection: Option<&faces::GridProjection> =
                matches!(face.kind, FaceKind::Project(_)).then_some(&onto_geometry);
            if let Some(built) = build_face(id, info, &face.vertices, side_between, projection) {
                scene.face_index.insert(id, scene.faces.len());
                scene.faces.push(built);
            }
        }
        let users = blocks_by_face(model);
        scene.regions = crate::editing::regions::region_names(model);
        let block_index: HashMap<BlockId, usize> = model
            .iter_blocks()
            .enumerate()
            .map(|(i, (id, _))| (id, i))
            .collect();
        scene.blocks = model
            .iter_blocks()
            .map(|(id, block)| SceneBlock {
                id,
                corners: face_key(block.vertices.iter().copied()),
                faces: Vec::new(),
                region: block
                    .zone
                    .as_ref()
                    .and_then(|zone| scene.regions.iter().position(|r| r == zone)),
            })
            .collect();
        scene.blocks_of_face = vec![Vec::new(); scene.faces.len()];
        for (face_index, face) in scene.faces.iter().enumerate() {
            let key = face_key(face.corners.iter().copied());
            for block_id in users.get(&key).into_iter().flatten() {
                if let Some(block) = block_index.get(block_id) {
                    scene.blocks[*block].faces.push(face_index);
                    scene.blocks_of_face[face_index].push(*block);
                }
            }
        }
        let projected_faces: HashMap<Vec<VertexId>, &str> = model
            .iter_faces()
            .filter_map(|(_, face)| match &face.kind {
                FaceKind::Project(name) => {
                    Some((face_key(face.vertices.iter().copied()), name.as_str()))
                }
                _ => None,
            })
            .collect();
        scene.divisions = division_lines(
            model,
            |from, to| scene.side_between(from, to),
            &|face, points, n| {
                let name = projected_faces.get(face)?;
                preview?.face(name, points, n, metres_per_unit)
            },
        );
        scene.stacks = scene.find_all_stacks();
        scene.bounds = bounds_of(
            scene
                .points
                .iter()
                .map(|p| p.position)
                .chain(scene.lines.iter().flat_map(|l| l.points.iter().copied())),
        );
        scene
    }

    /// The stacks of points, lines and faces: points by their position, lines by the
    /// positions of their ends, faces by those of their corners.
    fn find_all_stacks(&self) -> Vec<SceneStack> {
        let position_of =
            |id: &VertexId| self.point_index.get(id).map(|i| self.points[*i].position);
        let mut stacks = find_stacks(
            ElementKind::Point,
            self.points
                .iter()
                .filter(|p| !self.hidden.points.contains(&p.id))
                .map(|p| StackCandidate {
                    key: vec![p.id],
                    positions: vec![p.position],
                    anchor: p.position,
                }),
        );
        stacks.extend(find_stacks(
            ElementKind::Line,
            self.lines
                .iter()
                .enumerate()
                .filter(|(i, _)| !self.is_line_hidden(*i))
                .filter_map(|(_, line)| {
                    let ends = [line.ends.0, line.ends.1];
                    Some(StackCandidate {
                        key: face_key(ends),
                        positions: ends.iter().map(position_of).collect::<Option<Vec<_>>>()?,
                        anchor: line.points[line.points.len() / 2],
                    })
                }),
        ));
        stacks.extend(find_stacks(
            ElementKind::Face,
            self.faces
                .iter()
                .enumerate()
                .filter(|(i, _)| !self.is_face_hidden(*i))
                .filter_map(|(_, face)| {
                    let key = face_key(face.corners.iter().copied());
                    let positions = key.iter().map(position_of).collect::<Option<Vec<_>>>()?;
                    let anchor = positions.iter().sum::<DVec3>() / positions.len().max(1) as f64;
                    Some(StackCandidate {
                        key,
                        positions,
                        anchor,
                    })
                }),
        ));
        stacks
    }

    /// The stacks: points, lines and faces lying exactly on top of each other.
    pub fn stacks(&self) -> &[SceneStack] {
        &self.stacks
    }

    /// The stack whose ring is nearest to `pointer` within hover distance, in the view drawn
    /// last in `slot`.
    pub fn stack_at(&self, slot: usize, pointer: egui::Pos2) -> Option<usize> {
        let drawn = self.drawn.get(slot)?.as_ref()?;
        drawn
            .stack_marks
            .iter()
            .map(|(stack, screen)| (screen.distance(pointer), *stack))
            .filter(|(distance, _)| *distance <= HOVER_DISTANCE_PX)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, stack)| stack)
    }

    /// Where the ring of stack `index` is in the view drawn last in `slot`, if visible.
    pub fn stack_mark(&self, slot: usize, index: usize) -> Option<egui::Pos2> {
        let drawn = self.drawn.get(slot)?.as_ref()?;
        drawn
            .stack_marks
            .iter()
            .find(|(stack, _)| *stack == index)
            .map(|(_, screen)| *screen)
    }

    /// The point nearest to `pointer` within `radius` pixels in the view drawn last in
    /// `slot`, leaving out those `is_excluded` names: only visible points, or every point
    /// with `include_hidden` (X-ray). Its id and position, for snapping.
    pub fn nearest_point(
        &self,
        slot: usize,
        pointer: egui::Pos2,
        radius: f32,
        include_hidden: bool,
        is_excluded: impl Fn(VertexId) -> bool,
    ) -> Option<(VertexId, DVec3)> {
        let drawn = self.drawn.get(slot)?.as_ref()?;
        let on_screen: Vec<(usize, egui::Pos2)> = if include_hidden {
            let camera = &drawn.key.camera;
            let centre = drawn.key.rect.center();
            let centre = DVec2::new(centre.x as f64, centre.y as f64);
            self.points
                .iter()
                .enumerate()
                .filter(|(index, _)| !self.is_point_hidden(*index))
                .filter_map(|(index, p)| {
                    let s = camera.project_world_to_screen(
                        p.position,
                        centre,
                        DEFAULT_FOCAL_LENGTH_PX,
                    )?;
                    Some((index, egui::pos2(s.x as f32, s.y as f32)))
                })
                .collect()
        } else {
            drawn
                .point_marks
                .iter()
                .chain(&drawn.highlighted_marks)
                .map(|mark| (mark.index, mark.screen))
                .collect()
        };
        on_screen
            .into_iter()
            .filter(|(index, _)| !is_excluded(self.points[*index].id))
            .map(|(index, screen)| (screen.distance(pointer), index))
            .filter(|(distance, _)| *distance <= radius)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, index)| (self.points[index].id, self.points[index].position))
    }

    /// Where point `id` is drawn: where the dictionary has it, or for a projected point
    /// whose geometry is read, where blockMesh will put it.
    pub fn point_position(&self, id: VertexId) -> Option<DVec3> {
        self.point_index.get(&id).map(|i| self.points[*i].position)
    }

    /// The points blockMesh will move onto their geometry: each with where the dictionary
    /// has it and where it will be.
    #[cfg(test)]
    pub fn moved_by_projection(&self) -> Vec<(VertexId, DVec3, DVec3)> {
        self.points
            .iter()
            .filter_map(|p| Some((p.id, p.written?, p.position)))
            .collect()
    }

    /// The points along the line between `a` and `b` as it is drawn, and whether it is a
    /// dashed stand-in for a projection that could not be shown; `None` if there is no line.
    #[cfg(test)]
    pub fn line_between(&self, a: VertexId, b: VertexId) -> Option<(&[DVec3], bool)> {
        let line = &self.lines[*self.line_by_ends.get(&ordered_pair(a, b))?];
        Some((&line.points, line.is_stand_in))
    }

    /// The sampled line from `from` to `to`, or a straight one if the model has none.
    fn side_between(&self, from: VertexId, to: VertexId) -> Vec<DVec3> {
        if from == to {
            return self
                .point_index
                .get(&from)
                .map(|i| vec![self.points[*i].position])
                .unwrap_or_default();
        }
        if let Some(line) = self
            .line_by_ends
            .get(&ordered_pair(from, to))
            .map(|i| &self.lines[*i])
        {
            return if line.ends.0 == from {
                line.points.clone()
            } else {
                line.points.iter().rev().copied().collect()
            };
        }
        match (self.point_index.get(&from), self.point_index.get(&to)) {
            (Some(a), Some(b)) => vec![self.points[*a].position, self.points[*b].position],
            _ => Vec::new(),
        }
    }

    /// Number of lines, points and faces.
    pub fn counts(&self) -> (usize, usize, usize) {
        (self.lines.len(), self.points.len(), self.faces.len())
    }

    /// The smallest box around everything, as (min, max); `None` for an empty model.
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        self.bounds
    }

    /// The patch groups, in the order they first appear in the patch order.
    pub fn group_names(&self) -> Vec<String> {
        let mut groups: Vec<String> = Vec::new();
        for patch in &self.patches {
            for group in &patch.groups {
                if !groups.contains(group) {
                    groups.push(group.clone());
                }
            }
        }
        groups
    }

    /// The lines, points and faces that make up `key` in `model`: a face with its sides, a
    /// block's six faces and twelve edges, every face of a patch.
    pub fn highlight_of(&self, model: &BlockMeshModel, key: &ElementKey) -> Highlight {
        let mut highlight = Highlight::default();
        let add_loop = |highlight: &mut Highlight, loop_ids: &[VertexId]| {
            for (i, a) in loop_ids.iter().enumerate() {
                let b = loop_ids[(i + 1) % loop_ids.len()];
                self.add_point(highlight, *a);
                if let Some(line) = model.find_line_between(*a, b) {
                    self.add_line(highlight, line);
                }
            }
            if let Some(face) = model.find_face_by_loop(loop_ids) {
                self.add_face(highlight, face);
            }
        };
        match key {
            ElementKey::Vertex(id) => self.add_point(&mut highlight, *id),
            ElementKey::Line(id) => {
                self.add_line(&mut highlight, *id);
                if let Some(line) = model.line(*id) {
                    self.add_point(&mut highlight, line.start);
                    self.add_point(&mut highlight, line.end);
                }
            }
            ElementKey::Face(id) => {
                if let Some(face) = model.face(*id) {
                    add_loop(&mut highlight, &face.vertices);
                }
            }
            ElementKey::Block(id) => {
                if let Some(block) = model.block(*id) {
                    for loop_ids in mesh_model::hex_face_loops(&block.vertices) {
                        add_loop(&mut highlight, &loop_ids);
                    }
                }
            }
            ElementKey::Patch(name) => {
                if let Some(patch) = model.patch(name) {
                    for face in patch.faces.iter().filter_map(|f| model.face(*f)) {
                        add_loop(&mut highlight, &face.vertices);
                    }
                }
            }
            ElementKey::Settings => {}
        }
        highlight
    }

    /// The highlight of the blocks in `region` (`None`: the blocks in no region), as the
    /// region legend shows them while hovered.
    pub fn highlight_of_region(&self, model: &BlockMeshModel, region: Option<&str>) -> Highlight {
        let mut highlight = Highlight::default();
        for (id, _) in model
            .iter_blocks()
            .filter(|(_, b)| b.zone.as_deref() == region)
        {
            let one = self.highlight_of(model, &ElementKey::Block(id));
            highlight.lines.extend(one.lines);
            highlight.points.extend(one.points);
            highlight.faces.extend(one.faces);
        }
        highlight
    }

    fn add_point(&self, highlight: &mut Highlight, id: VertexId) {
        if let Some(index) = self
            .point_index
            .get(&id)
            .filter(|i| !self.is_point_hidden(**i))
        {
            highlight.points.insert(*index);
        }
    }

    fn add_line(&self, highlight: &mut Highlight, id: LineId) {
        if let Some(index) = self
            .line_index
            .get(&id)
            .filter(|i| !self.is_line_hidden(**i))
        {
            highlight.lines.insert(*index);
        }
    }

    fn add_face(&self, highlight: &mut Highlight, id: FaceId) {
        if let Some(index) = self
            .face_index
            .get(&id)
            .filter(|i| !self.is_face_hidden(**i))
        {
            highlight.faces.insert(*index);
        }
    }

    /// The smallest box around a highlight.
    pub fn bounds_of_highlight(&self, highlight: &Highlight) -> Option<(DVec3, DVec3)> {
        bounds_of(
            highlight
                .points
                .iter()
                .map(|i| self.points[*i].position)
                .chain(
                    highlight
                        .lines
                        .iter()
                        .flat_map(|i| self.lines[*i].points.iter().copied()),
                ),
        )
    }

    /// Moves the camera so the whole model fills the viewport.
    pub fn fit_camera(&self, camera: &mut CameraState, viewport_size_px: DVec2) {
        if let Some((min, max)) = self.bounds {
            fit_box(camera, min, max, viewport_size_px);
        }
    }

    /// Moves the camera onto a highlighted element so its longest visible dimension takes
    /// [`FOCUS_WIDTH_SHARE`] of the viewport width (seen from where the camera looks now).
    pub fn focus_camera(
        &self,
        camera: &mut CameraState,
        highlight: &Highlight,
        viewport_size_px: DVec2,
    ) {
        let (Some((min, max)), Some((model_min, model_max))) =
            (self.bounds_of_highlight(highlight), self.bounds)
        else {
            return;
        };
        let point_size = (model_max - model_min).length() * POINT_FOCUS_SIZE_FRACTION;
        focus_box(camera, min, max, point_size, viewport_size_px);
    }

    /// Moves the camera onto the selected points so their longest visible dimension takes
    /// [`FOCUS_WIDTH_SHARE`] of the viewport width (seen from where the camera looks now).
    pub fn focus_on_points(
        &self,
        camera: &mut CameraState,
        points: &BTreeSet<VertexId>,
        viewport_size_px: DVec2,
    ) {
        let positions = points
            .iter()
            .filter_map(|id| self.point_index.get(id))
            .map(|i| self.points[*i].position);
        let (Some((min, max)), Some((model_min, model_max))) = (bounds_of(positions), self.bounds)
        else {
            return;
        };
        let point_size = (model_max - model_min).length() * POINT_FOCUS_SIZE_FRACTION;
        focus_box(camera, min, max, point_size, viewport_size_px);
    }

    /// How many elements of `kind` are selected, as (picked or part of something picked,
    /// implied). Points have no implied ones.
    pub fn count_selected(&self, kind: ElementKind, selection: &Selection) -> (usize, usize) {
        if kind == ElementKind::Point {
            return (selection.points().len(), 0);
        }
        self.elements_of(kind)
            .iter()
            .filter(|e| selection.contains_all(e))
            .fold((0, 0), |(covered, implied), e| {
                if selection.is_covered(kind, e) {
                    (covered + 1, implied)
                } else {
                    (covered, implied + 1)
                }
            })
    }

    /// The elements of `kind` that lie wholly inside `rect` in the view drawn last in `slot`,
    /// each as its points. With `include_hidden` (X-ray) every point counts. Without it,
    /// points, lines and faces count only if all their points are visible (points hidden
    /// behind faces in Surface do not); a block counts if all its corners are inside, seen
    /// or not, and at least one is seen, since its back corners are always behind its own
    /// faces.
    pub fn elements_in_rect(
        &self,
        slot: usize,
        rect: egui::Rect,
        kind: ElementKind,
        include_hidden: bool,
    ) -> Vec<Vec<VertexId>> {
        let Some(Some(drawn)) = self.drawn.get(slot) else {
            return Vec::new();
        };
        let projected = || -> HashMap<VertexId, egui::Pos2> {
            let camera = &drawn.key.camera;
            let centre = drawn.key.rect.center();
            let centre = DVec2::new(centre.x as f64, centre.y as f64);
            self.points
                .iter()
                .filter_map(|p| {
                    let s = camera.project_world_to_screen(
                        p.position,
                        centre,
                        DEFAULT_FOCAL_LENGTH_PX,
                    )?;
                    Some((p.id, egui::pos2(s.x as f32, s.y as f32)))
                })
                .collect()
        };
        let visible = || -> HashMap<VertexId, egui::Pos2> {
            drawn
                .point_marks
                .iter()
                .chain(&drawn.highlighted_marks)
                .map(|mark| (self.points[mark.index].id, mark.screen))
                .collect()
        };
        let all_inside = |points: &[VertexId], on_screen: &HashMap<VertexId, egui::Pos2>| {
            !points.is_empty()
                && points
                    .iter()
                    .all(|id| on_screen.get(id).is_some_and(|s| rect.contains(*s)))
        };
        let elements = self.elements_of(kind).into_iter();
        if include_hidden {
            let on_screen = projected();
            elements.filter(|e| all_inside(e, &on_screen)).collect()
        } else if kind == ElementKind::Block {
            let (on_screen, seen) = (projected(), visible());
            elements
                .filter(|e| all_inside(e, &on_screen) && e.iter().any(|id| seen.contains_key(id)))
                .collect()
        } else {
            let on_screen = visible();
            elements.filter(|e| all_inside(e, &on_screen)).collect()
        }
    }

    /// Every element of `kind` that is not hidden, each as its sorted distinct points (as the
    /// selection keys them).
    pub fn elements_of(&self, kind: ElementKind) -> Vec<Vec<VertexId>> {
        match kind {
            ElementKind::Point => (self.points.iter())
                .filter(|p| !self.hidden.points.contains(&p.id))
                .map(|p| vec![p.id])
                .collect(),
            ElementKind::Line => (self.lines.iter())
                .map(|l| face_key([l.ends.0, l.ends.1]))
                .filter(|key| !self.hidden.lines.contains(key))
                .collect(),
            ElementKind::Face => (self.faces.iter())
                .map(|f| face_key(f.corners.iter().copied()))
                .filter(|key| !self.hidden.faces.contains(key))
                .collect(),
            ElementKind::Block => (self.blocks.iter())
                .map(|b| b.corners.clone())
                .filter(|key| !self.hidden.blocks.contains(key))
                .collect(),
        }
    }

    /// What a report about `key` selects: the element itself, or all faces of a patch.
    /// `None` for what has no element (the model settings) or is not in the scene.
    pub fn selection_of(&self, key: &ElementKey) -> Option<(ElementKind, Vec<Vec<VertexId>>)> {
        match key {
            ElementKey::Vertex(id) => self
                .point_index
                .contains_key(id)
                .then(|| (ElementKind::Point, vec![vec![*id]])),
            ElementKey::Line(id) => {
                let line = &self.lines[*self.line_index.get(id)?];
                Some((
                    ElementKind::Line,
                    vec![face_key([line.ends.0, line.ends.1])],
                ))
            }
            ElementKey::Face(id) => {
                let face = &self.faces[*self.face_index.get(id)?];
                Some((
                    ElementKind::Face,
                    vec![face_key(face.corners.iter().copied())],
                ))
            }
            ElementKey::Block(id) => {
                let block = self.blocks.iter().find(|b| b.id == *id)?;
                Some((ElementKind::Block, vec![block.corners.clone()]))
            }
            ElementKey::Patch(name) => {
                let is_default = self
                    .default_patch
                    .as_ref()
                    .is_some_and(|(default, _)| default == name);
                let group = match self.patches.iter().position(|p| p.name == *name) {
                    Some(index) => FaceRole::Patch(index),
                    None if is_default => FaceRole::DefaultPatch,
                    None => return None,
                };
                Some((ElementKind::Face, self.faces_with_role(&group)))
            }
            ElementKey::Settings => None,
        }
    }

    /// The name of the patch at `index` of the patch order, if there is one.
    pub fn patch_name(&self, index: usize) -> Option<&str> {
        self.patches.get(index).map(|p| p.name.as_str())
    }

    /// The names of the patches, in their order.
    pub fn patch_names(&self) -> Vec<String> {
        self.patches.iter().map(|p| p.name.clone()).collect()
    }

    /// The faces with `role` (a patch, a patch group, the default patch, internal or loose
    /// faces), each as its sorted distinct corners: what a click on a legend row selects.
    pub fn faces_with_role(&self, role: &FaceRole) -> Vec<Vec<VertexId>> {
        let is_in_group = |face_role: &FaceRole, group: &str| match face_role {
            FaceRole::Patch(index) => self.patches[*index].groups.iter().any(|g| g == group),
            _ => false,
        };
        self.faces
            .iter()
            .filter(|f| match role {
                FaceRole::Group(group) => is_in_group(&f.role, group),
                _ => f.role == *role,
            })
            .map(|f| face_key(f.corners.iter().copied()))
            .collect()
    }

    /// What a face belongs to, in words.
    fn owner_of(&self, role: &FaceRole) -> String {
        let message = match role {
            FaceRole::Patch(index) => {
                let patch = &self.patches[*index];
                Message::new(status::element::OWNER_PATCH)
                    .with("name", &patch.name)
                    .with("patch_type", &patch.type_word)
            }
            FaceRole::DefaultPatch => match &self.default_patch {
                Some((name, type_word)) => Message::new(status::element::OWNER_DEFAULT_PATCH)
                    .with("name", name)
                    .with("patch_type", type_word),
                None => Message::new(status::element::OWNER_DEFAULT_FACES),
            },
            FaceRole::Internal => Message::new(status::element::OWNER_INTERNAL),
            FaceRole::Loose => Message::new(status::element::OWNER_LOOSE),
            FaceRole::Group(group) => {
                Message::new(status::element::OWNER_GROUP).with("group", group)
            }
        };
        message.resolve()
    }

    /// The region names, sorted.
    pub fn region_names(&self) -> &[String] {
        &self.regions
    }

    /// Each region with its block count, and the blocks in no region (`None`, always, even
    /// with none), in legend order; regions without blocks are left out.
    pub fn region_counts(&self) -> Vec<(Option<usize>, usize)> {
        let mut counts: Vec<(Option<usize>, usize)> = (0..self.regions.len())
            .map(|i| {
                let n = self.blocks.iter().filter(|b| b.region == Some(i)).count();
                (Some(i), n)
            })
            .collect();
        counts.retain(|(_, n)| *n > 0);
        counts.push((
            None,
            self.blocks.iter().filter(|b| b.region.is_none()).count(),
        ));
        counts
    }

    /// The colour of the face at `face_index` before lighting: by its role, or, colouring by
    /// region, an outer face of one block by that block's region.
    fn face_colour(&self, face_index: usize, role: &FaceRole, by_region: bool) -> egui::Color32 {
        if by_region
            && matches!(role, FaceRole::Patch(_) | FaceRole::DefaultPatch)
            && let [block] = self.blocks_of_face[face_index].as_slice()
        {
            return match self.blocks[*block].region {
                Some(region) => patch_colour(region),
                None => DEFAULT_PATCH_COLOUR,
            };
        }
        self.base_colour(role)
    }

    /// The colour of a face cell before lighting.
    fn base_colour(&self, role: &FaceRole) -> egui::Color32 {
        match role {
            FaceRole::Patch(index) => patch_colour(*index),
            FaceRole::DefaultPatch => DEFAULT_PATCH_COLOUR,
            FaceRole::Loose => LOOSE_FACE_COLOUR,
            FaceRole::Internal | FaceRole::Group(_) => INTERNAL_FACE_COLOUR,
        }
    }
}

/// Two point ids with the smaller first, as a key for the line between them.
fn ordered_pair(a: VertexId, b: VertexId) -> (VertexId, VertexId) {
    (a.min(b), a.max(b))
}

/// How a point is named on screen: its position in the `vertices` list, then its dictionary
/// name in brackets if it has one, for example `v17 (inletTop)`.
pub fn point_label(id: VertexId, name: Option<&str>) -> String {
    match name {
        Some(name) => Message::new(status::element::POINT_NAMED)
            .with("point", id)
            .with("name", name)
            .resolve(),
        None => id.to_string(),
    }
}

/// How a line is named on screen: its end points, for example `line (v0 v1)`.
pub fn line_label(ends: (VertexId, VertexId)) -> String {
    Message::new(status::element::LINE)
        .with("points", point_list(&[ends.0, ends.1]))
        .resolve()
}

/// How a face is named on screen: its corners as the dictionary lists them, for example
/// `face (v0 v1 v5 v4)`.
pub fn face_label(corners: &[VertexId]) -> String {
    Message::new(status::element::FACE)
        .with("points", point_list(corners))
        .resolve()
}

/// How a block is named on screen: its id and corner points, for example
/// `block b9 (v0 v1 v2 v3 v4 v5 v6 v7)`.
pub fn block_label(id: BlockId, corners: &[VertexId]) -> String {
    Message::new(status::element::BLOCK)
        .with("block", id)
        .with("points", point_list(corners))
        .resolve()
}

/// Fits the camera to the eight corners of a box.
fn fit_box(camera: &mut CameraState, min: DVec3, max: DVec3, size: DVec2) {
    camera.fit_points(&box_corners(min, max), size, DEFAULT_FOCAL_LENGTH_PX);
}

/// The eight corners of the box from `min` to `max`.
fn box_corners(min: DVec3, max: DVec3) -> Vec<DVec3> {
    (0..8)
        .map(|i| {
            DVec3::new(
                if i & 1 == 0 { min.x } else { max.x },
                if i & 2 == 0 { min.y } else { max.y },
                if i & 4 == 0 { min.z } else { max.z },
            )
        })
        .collect()
}

/// Points the camera at the middle of the box from `min` to `max`, from where it looks now,
/// at the distance where the box's longest dimension across the view (its width or height
/// on screen, at the middle's depth) takes [`FOCUS_WIDTH_SHARE`] of the viewport width, so
/// a focused point, edge, face or block looks the same size whatever its size in metres. A
/// box with no extent across the view (a point, an edge seen end-on) counts as
/// `point_size` across.
fn focus_box(camera: &mut CameraState, min: DVec3, max: DVec3, point_size: f64, size: DVec2) {
    let centre = (min + max) / 2.0;
    let basis = camera.compute_basis();
    let (mut lo, mut hi) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
    for corner in box_corners(min, max) {
        let offset = corner - centre;
        let across = DVec2::new(offset.dot(basis.right), offset.dot(basis.up));
        lo = lo.min(across);
        hi = hi.max(across);
    }
    let extent = (hi - lo).max_element();
    let extent = if extent > point_size * 1e-3 {
        extent
    } else {
        point_size.max(f64::MIN_POSITIVE)
    };
    let width_px = size.x.max(1.0) * FOCUS_WIDTH_SHARE;
    // Pixels per metre at the target are focal / distance in either projection.
    camera.world_target = centre;
    camera.distance =
        (DEFAULT_FOCAL_LENGTH_PX * extent / width_px).max(super::camera::MIN_CAMERA_DISTANCE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;

    /// The model read from a fixture under `tests/fixtures/blockMeshDict`.
    pub(super) fn model_of(fixture: &str) -> BlockMeshModel {
        let path = format!(
            "{}/tests/fixtures/blockMeshDict/{fixture}",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        dialects::openfoam14::OpenFoam14
            .read(&text, &foam_dict::NoIncludes)
            .unwrap()
            .model
    }

    fn master_model() -> BlockMeshModel {
        model_of("master.blockMeshDict")
    }

    /// Draws `scene` into a 800 × 600 viewport looking at it from the front.
    fn draw_front(
        scene: &mut ModelScene,
        options: ViewOptions,
        pointer: Option<egui::Pos2>,
    ) -> (Option<Hovered>, CameraState) {
        let ctx = egui::Context::default();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut camera = CameraState::home();
        camera.set_standard_view(crate::viewport::camera::StandardView::Front);
        scene.fit_camera(&mut camera, DVec2::new(800.0, 600.0));
        let mut hovered = None;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.painter_at(rect);
            hovered = scene.draw(
                0,
                &painter,
                &SceneView {
                    camera: &camera,
                    rect,
                    options: &options,
                    highlight: &Highlight::default(),
                    selection: &Selection::default(),
                    filter: SelectionFilter::Auto,
                    pick: PickKinds::for_filter(SelectionFilter::Auto, ElementKind::Point, false),
                    pointer,
                    geometry: None,
                },
            );
        });
        output.textures_delta.clear();
        (hovered, camera)
    }

    #[test]
    fn a_named_point_shows_its_name_in_brackets() {
        assert_eq!(point_label(VertexId(17), Some("v15")), "v17 (v15)");
        assert_eq!(point_label(VertexId(3), None), "v3");
        assert_eq!(
            face_label(&[VertexId(0), VertexId(1), VertexId(5)]),
            "face (v0 v1 v5)"
        );
    }

    #[test]
    fn every_line_point_and_face_of_the_master_fixture_is_in_the_scene() {
        let model = master_model();
        let scene = ModelScene::from_model(&model);
        assert_eq!(
            scene.counts(),
            (
                model.iter_lines().count(),
                model.iter_vertices().count(),
                model.iter_faces().count()
            )
        );
        let curved = scene.lines.iter().filter(|l| l.points.len() > 2).count();
        assert!(curved > 0, "the arcs and splines of region C are sampled");
        assert!(
            scene.faces.iter().any(|f| f.cells.len() > 1),
            "curved faces are divided"
        );
    }

    #[test]
    fn only_lines_on_no_face_or_block_are_free() {
        let mut model = master_model();
        assert!(
            ModelScene::from_model(&model)
                .lines
                .iter()
                .all(|line| !line.is_free),
            "every line of the master fixture is the side of a face or block"
        );
        let ends = [DVec3::new(9.0, 9.0, 9.0), DVec3::new(9.5, 9.0, 9.0)].map(|at| {
            let id = model.allocate_vertex_id();
            mesh_model::ModelCommand::add_vertex(id, mesh_model::Vertex::at(at))
                .apply(&mut model)
                .unwrap();
            id
        });
        let line = model.allocate_line_id();
        mesh_model::ModelCommand::add_line(
            line,
            mesh_model::Line {
                start: ends[0],
                end: ends[1],
                shape: LineShape::Straight,
            },
        )
        .apply(&mut model)
        .unwrap();
        let scene = ModelScene::from_model(&model);
        let free: Vec<_> = scene
            .lines
            .iter()
            .filter(|line| line.is_free)
            .map(|line| line.ends)
            .collect();
        assert_eq!(free, vec![(ends[0], ends[1])]);
    }

    #[test]
    fn faces_know_their_patch_and_shared_faces_are_internal() {
        let model = model_of("tutorials/rotatingCube.blockMeshDict");
        let scene = ModelScene::from_model(&model);
        let n_internal = scene
            .faces
            .iter()
            .filter(|f| f.role == FaceRole::Internal)
            .count();
        let n_patched = scene
            .faces
            .iter()
            .filter(|f| matches!(f.role, FaceRole::Patch(_)))
            .count();
        let n_in_patches: usize = scene.patches.iter().map(|p| p.n_faces).sum();
        assert!(n_internal > 0);
        assert_eq!(n_patched, n_in_patches);
        let n_default = scene
            .faces
            .iter()
            .filter(|f| f.role == FaceRole::DefaultPatch)
            .count();
        assert_eq!(n_internal + n_patched + n_default, scene.faces.len());
    }

    #[test]
    fn after_fitting_every_point_is_inside_the_viewport() {
        let scene = ModelScene::from_model(&master_model());
        let size = DVec2::new(1000.0, 700.0);
        let mut camera = CameraState::home();
        scene.fit_camera(&mut camera, size);
        for point in &scene.points {
            let screen = camera
                .project_world_to_screen(point.position, size / 2.0, DEFAULT_FOCAL_LENGTH_PX)
                .expect("in front of the camera");
            assert!(screen.x >= 0.0 && screen.x <= size.x, "{screen}");
            assert!(screen.y >= 0.0 && screen.y <= size.y, "{screen}");
        }
    }

    #[test]
    fn a_block_highlights_its_faces_edges_and_corners() {
        let model = master_model();
        let scene = ModelScene::from_model(&model);
        let (id, block) = model
            .iter_blocks()
            .find(|(_, b)| b.vertices.iter().collect::<BTreeSet<_>>().len() == 8)
            .unwrap();
        let highlight = scene.highlight_of(&model, &ElementKey::Block(id));
        assert_eq!(highlight.points.len(), 8, "{block:?}");
        assert_eq!(highlight.lines.len(), 12);
        assert_eq!(highlight.faces.len(), 6);
    }

    #[test]
    fn focusing_a_point_keeps_a_sensible_distance() {
        let model = master_model();
        let scene = ModelScene::from_model(&model);
        let (id, vertex) = model.iter_vertices().next().unwrap();
        let highlight = scene.highlight_of(&model, &ElementKey::Vertex(id));
        let mut camera = CameraState::home();
        scene.focus_camera(&mut camera, &highlight, DVec2::new(800.0, 600.0));
        assert_eq!(camera.world_target, vertex.world_position);
        let mut whole = CameraState::home();
        scene.fit_camera(&mut whole, DVec2::new(800.0, 600.0));
        assert!(camera.distance > 0.0);
        assert!(camera.distance < whole.distance);
    }

    #[test]
    fn focused_elements_take_the_same_share_of_the_screen_whatever_their_size() {
        let size = DVec2::new(1000.0, 600.0);
        for scale in [1e-4, 1.0, 1e3] {
            let text = format!(
                "vertices ((0 0 0) ({s} 0 0) ({s} {s} 0) (0 {s} 0) (0 0 {s}) ({s} 0 {s}) \
                 ({s} {s} {s}) (0 {s} {s}) ({t} 0 0) ({t} {s} 0) ({t} 0 {s}) ({t} {s} {s}));
                 blocks (hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1)
                         hex (1 8 9 2 5 10 11 6) (1 1 1) simpleGrading (1 1 1));",
                s = scale,
                t = 100.0 * scale
            );
            let model = dialects::openfoam14::OpenFoam14
                .read(&text, &foam_dict::NoIncludes)
                .unwrap()
                .model;
            let scene = ModelScene::from_model(&model);
            let (id, _) = model.iter_blocks().next().unwrap();
            let highlight = scene.highlight_of(&model, &ElementKey::Block(id));
            for camera in [CameraState::home(), {
                let mut ortho = CameraState::home();
                ortho.projection = Projection::Orthographic;
                ortho
            }] {
                let mut camera = camera;
                scene.focus_camera(&mut camera, &highlight, size);
                let (min, max) = scene.bounds_of_highlight(&highlight).unwrap();
                let basis = camera.compute_basis();
                let extent = box_corners(min, max)
                    .iter()
                    .map(|c| (*c - (min + max) / 2.0).dot(basis.right))
                    .fold(0.0_f64, |m, x| m.max(x.abs()))
                    * 2.0;
                let px = extent * DEFAULT_FOCAL_LENGTH_PX / camera.distance;
                assert!(
                    px <= size.x * FOCUS_WIDTH_SHARE * 1.0001 && px > size.x * 0.1,
                    "scale {scale}: {px} px of {}",
                    size.x
                );
            }
        }
    }

    #[test]
    fn the_surface_hides_the_back_and_the_skeleton_and_xray_show_it() {
        let model = model_of("variant_units.blockMeshDict");
        let mut scene = ModelScene::from_model(&model);
        let all_points = scene.points.len();
        let drawn_points = |scene: &mut ModelScene, mode| {
            draw_front(
                scene,
                ViewOptions {
                    mode,
                    ..ViewOptions::default()
                },
                None,
            );
            scene.drawn[0].as_ref().unwrap().point_marks.len()
        };
        assert_eq!(drawn_points(&mut scene, DisplayMode::Skeleton), all_points);
        assert_eq!(drawn_points(&mut scene, DisplayMode::XRay), all_points);
        let in_surface = drawn_points(&mut scene, DisplayMode::Surface);
        assert!(
            in_surface < all_points && in_surface > 0,
            "{in_surface} of {all_points} points are seen from the front"
        );
    }

    #[test]
    fn hovering_the_middle_of_the_view_finds_a_face_with_its_patch() {
        let model = model_of("variant_units.blockMeshDict");
        let mut scene = ModelScene::from_model(&model);
        let options = ViewOptions::default();
        let (hovered, camera) = draw_front(&mut scene, options, Some(egui::pos2(400.0, 300.0)));
        let hovered = hovered.expect("something under the pointer");
        match hovered {
            Hovered::Face(face) => {
                assert!(face.corners.len() >= 3, "{face:?}");
                assert!(!face.owner.is_empty());
            }
            Hovered::Line(_) | Hovered::Block(_) => {}
            Hovered::Point(point) => {
                let screen = camera
                    .project_world_to_screen(
                        point.position,
                        DVec2::new(400.0, 300.0),
                        DEFAULT_FOCAL_LENGTH_PX,
                    )
                    .unwrap();
                assert!(screen.distance(DVec2::new(400.0, 300.0)) <= HOVER_DISTANCE_PX as f64);
            }
        }
        let (in_skeleton, _) = draw_front(
            &mut scene,
            ViewOptions {
                mode: DisplayMode::Skeleton,
                ..options
            },
            Some(egui::pos2(5.0, 5.0)),
        );
        assert!(in_skeleton.is_none(), "no faces to hover in the skeleton");
    }

    #[test]
    fn cell_divisions_are_drawn_only_when_asked_for() {
        let model = model_of("tutorials/rotatingCube.blockMeshDict");
        let mut scene = ModelScene::from_model(&model);
        assert!(!scene.divisions.is_empty());
        let n_runs = |scene: &mut ModelScene, mode, show_divisions| {
            draw_front(
                scene,
                ViewOptions {
                    mode,
                    show_divisions,
                    ..ViewOptions::default()
                },
                None,
            );
            scene.drawn[0].as_ref().unwrap().division_runs.len()
        };
        assert_eq!(n_runs(&mut scene, DisplayMode::Surface, false), 0);
        let in_surface = n_runs(&mut scene, DisplayMode::Surface, true);
        let in_skeleton = n_runs(&mut scene, DisplayMode::Skeleton, true);
        assert!(in_surface > 0);
        assert!(
            in_skeleton > in_surface,
            "the skeleton shows the grid behind and inside too"
        );
    }

    #[test]
    fn the_model_point_under_the_pointer_lies_on_the_face_or_point_there() {
        let model = model_of("variant_units.blockMeshDict");
        let mut scene = ModelScene::from_model(&model);
        let (_, camera) = draw_front(&mut scene, ViewOptions::default(), None);
        let (min, max) = scene.bounds().unwrap();
        let on_face = scene
            .model_point_at(0, egui::pos2(400.0, 300.0))
            .expect("a face in the middle of the view");
        let front_z = max.z;
        let is_on_point = scene
            .points
            .iter()
            .any(|p| p.position.distance(on_face) < 1e-12);
        assert!(
            is_on_point || (on_face.z - front_z).abs() < (max - min).length() * 1e-2,
            "{on_face} lies on the front of the model (z = {front_z})"
        );
        let screen = camera
            .project_world_to_screen(on_face, DVec2::new(400.0, 300.0), DEFAULT_FOCAL_LENGTH_PX)
            .unwrap();
        assert!(screen.distance(DVec2::new(400.0, 300.0)) <= HOVER_DISTANCE_PX as f64 + 1.0);
        assert!(
            scene.model_point_at(0, egui::pos2(2.0, 2.0)).is_none(),
            "empty space"
        );
    }

    #[test]
    fn a_highlighted_point_is_found_like_any_other_under_the_pointer() {
        let model = model_of("variant_units.blockMeshDict");
        let mut scene = ModelScene::from_model(&model);
        let (id, vertex) = model.iter_vertices().next().unwrap();
        let highlight = scene.highlight_of(&model, &ElementKey::Vertex(id));
        let ctx = egui::Context::default();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut camera = CameraState::home();
        scene.fit_camera(&mut camera, DVec2::new(800.0, 600.0));
        let screen = camera
            .project_world_to_screen(
                vertex.world_position,
                DVec2::new(400.0, 300.0),
                DEFAULT_FOCAL_LENGTH_PX,
            )
            .unwrap();
        let pointer = egui::pos2(screen.x as f32 + 1.0, screen.y as f32);
        let mut hovered = None;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.painter_at(rect);
            hovered = scene.draw(
                0,
                &painter,
                &SceneView {
                    camera: &camera,
                    rect,
                    options: &ViewOptions::default(),
                    highlight: &highlight,
                    selection: &Selection::default(),
                    filter: SelectionFilter::Auto,
                    pick: PickKinds::for_filter(SelectionFilter::Auto, ElementKind::Point, false),
                    pointer: Some(pointer),
                    geometry: None,
                },
            );
        });
        output.textures_delta.clear();
        assert!(matches!(hovered, Some(Hovered::Point(ref p)) if p.id == id));
        assert_eq!(
            scene.model_point_at(0, pointer),
            Some(vertex.world_position)
        );
    }
}
