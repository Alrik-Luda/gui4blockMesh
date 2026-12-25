//! The geometry surfaces in the viewport: the shapes and surface files of the dictionary's
//! `geometry` entries, drawn see-through behind the model's lines and points.
//!
//! Each surface can be switched on and off. The surfaces are drawn by a software rasteriser
//! ([`raster`]) into one image per pane, which is kept until the camera, the pane or the set
//! of shown surfaces changes, so a still view costs nothing however large the surfaces are.
//! While the view moves, a surface too large to draw in time is replaced by a thinned-out
//! stand-in; the full surface comes back as soon as the view rests.

pub mod raster;

use std::sync::Arc;
use std::time::Instant;

use glam::{DVec2, DVec3};

use geometry::{SightRay, SnapKind, Surface, SurfaceIndex, TriSurface, snap_to_surfaces};

use self::raster::{DrawMesh, RasterSurface, RasterView, SurfaceRaster};
use super::camera::{CameraState, DEFAULT_FOCAL_LENGTH_PX, Projection};
use crate::project::geometry::CaseGeometry;

/// The colours of the surfaces, in entry order (repeating after the last): muted, and away
/// from the reds and oranges that mark warnings and the selection.
pub const SURFACE_COLOURS: [egui::Color32; 5] = [
    egui::Color32::from_rgb(110, 170, 235),
    egui::Color32::from_rgb(96, 200, 160),
    egui::Color32::from_rgb(196, 140, 220),
    egui::Color32::from_rgb(222, 196, 112),
    egui::Color32::from_rgb(150, 168, 196),
];
/// A surface with more triangles than this gets a thinned-out stand-in for moving views.
pub const STAND_IN_ABOVE_TRIANGLES: usize = 150_000;
/// The most triangles of a stand-in.
pub const STAND_IN_TRIANGLES: usize = 60_000;
/// A full drawing slower than this (seconds) makes moving views use the stand-ins: 30 ms
/// leaves room for the rest of a frame at 20 frames a second, the hardware floor.
const FULL_DRAW_BUDGET_S: f64 = 0.030;
/// A full drawing slower than this (seconds) makes moving views draw at a coarser
/// resolution ([`MOVING_RESOLUTION`]): zoomed in, a surface covers most of the pane and its
/// pixels, not its triangles, are what take the time.
const COARSE_DRAW_BUDGET_S: f64 = 0.008;
/// The share of the resolution (per direction) a moving view is drawn at, when coarse.
const MOVING_RESOLUTION: f32 = 0.5;
/// Seconds a view must rest before the stand-ins are replaced by the full surfaces.
const REST_BEFORE_FULL_S: f64 = 0.15;
/// The most image pixels drawn per pane; a larger pane is drawn coarser and stretched.
const MAX_IMAGE_PIXELS: f32 = 2_400_000.0;
/// How far a plane is drawn, as a multiple of the size of everything else.
const PLANE_REACH_FACTOR: f64 = 0.75;

/// One surface as the layer draws it, made once when the geometry is read.
#[derive(Clone, Debug)]
pub struct PreparedSurface {
    /// The entry's name.
    pub name: String,
    /// The surface.
    pub surface: Arc<Surface>,
    /// Its triangles; for a plane, the square drawn for the extent it was prepared with.
    pub triangles: Arc<TriSurface>,
    /// The triangles with their search tree and features, for snapping.
    pub index: Arc<SurfaceIndex>,
    mesh: Arc<DrawMesh>,
    /// The thinned-out stand-in of a large surface.
    stand_in: Option<Arc<DrawMesh>>,
}

impl PreparedSurface {
    /// Makes the drawing form of `surface`; a plane is sized for `extent` (the box around
    /// everything else, if there is anything).
    fn new(name: &str, surface: &Arc<Surface>, extent: Option<(DVec3, DVec3)>) -> Self {
        let (centre, reach) = extent.map_or((DVec3::ZERO, 1.0), |(min, max)| {
            (
                (min + max) / 2.0,
                ((max - min).length() * PLANE_REACH_FACTOR).max(f64::MIN_POSITIVE),
            )
        });
        let triangles = surface.triangulated(centre, reach);
        let stand_in = (triangles.n_triangles() > STAND_IN_ABOVE_TRIANGLES)
            .then(|| Arc::new(DrawMesh::new(&triangles.thinned(STAND_IN_TRIANGLES))));
        Self {
            name: name.to_string(),
            surface: Arc::clone(surface),
            index: SurfaceIndex::of_shape(surface, Arc::clone(&triangles)),
            mesh: Arc::new(DrawMesh::new(&triangles)),
            triangles,
            stand_in,
        }
    }

    /// How many triangles are drawn for it when the view rests.
    pub fn n_triangles(&self) -> usize {
        self.mesh.n_triangles()
    }

    /// How many triangles its stand-in for moving views has, if it has one.
    pub fn n_stand_in_triangles(&self) -> Option<usize> {
        self.stand_in.as_ref().map(|mesh| mesh.n_triangles())
    }
}

/// The surfaces of `geometry` in drawing form, with planes sized for `model_bounds` and the
/// bounded surfaces together. This is the slow part of showing a large surface, so it is
/// done where the geometry is read, off the window's thread.
pub fn prepare_surfaces(
    geometry: &CaseGeometry,
    model_bounds: Option<(DVec3, DVec3)>,
) -> Vec<PreparedSurface> {
    let extent = extent_of(geometry, model_bounds);
    geometry
        .items()
        .iter()
        .filter_map(|item| Some(PreparedSurface::new(&item.name, item.surface()?, extent)))
        .collect()
}

/// The box around the model and every bounded surface.
fn extent_of(
    geometry: &CaseGeometry,
    model_bounds: Option<(DVec3, DVec3)>,
) -> Option<(DVec3, DVec3)> {
    geometry
        .items()
        .iter()
        .filter_map(|item| item.surface()?.bounds())
        .chain(model_bounds)
        .reduce(|(min, max), (other_min, other_max)| (min.min(other_min), max.max(other_max)))
}

/// Where the cursor snapped onto a geometry surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerSnap {
    /// The point, on the surface itself (not on a facet standing in for it).
    pub point: DVec3,
    /// A vertex, an edge or the face.
    pub kind: SnapKind,
    /// The surface, by its position in the layer.
    pub surface: usize,
}

/// The cursor at `pointer` in the pane `rect` of `camera` as a sight ray with a snap circle
/// of `radius_px` screen pixels around it.
pub fn sight_ray(
    camera: &CameraState,
    rect: egui::Rect,
    pointer: egui::Pos2,
    radius_px: f32,
) -> SightRay {
    let centre = super::rect_centre(rect);
    let (origin, direction) = camera.ray_through(
        DVec2::new(f64::from(pointer.x), f64::from(pointer.y)),
        centre,
        DEFAULT_FOCAL_LENGTH_PX,
    );
    let pixels = f64::from(radius_px) / DEFAULT_FOCAL_LENGTH_PX;
    match camera.projection {
        // A pixel spans its view depth over the focal length; the ray starts on the near
        // plane and gains depth by the cosine of its angle to the view direction.
        Projection::Perspective => SightRay {
            origin,
            direction,
            eye: Some(camera.compute_eye_position()),
            radius_at_origin: pixels * camera.near_plane(),
            radius_growth: pixels * direction.dot(camera.compute_basis().forward),
        },
        Projection::Orthographic => SightRay {
            origin,
            direction,
            eye: None,
            radius_at_origin: pixels * camera.distance,
            radius_growth: 0.0,
        },
    }
}

/// What a drawn image depends on; while it stays the same, the image is reused.
#[derive(Clone, Debug, PartialEq)]
struct LayerKey {
    camera: CameraState,
    rect: egui::Rect,
    pixels_per_point: f32,
    /// Counts changes to the surfaces and to which of them are shown.
    revision: u64,
}

/// The image drawn last in one pane.
struct DrawnLayer {
    key: LayerKey,
    texture: egui::TextureHandle,
    /// True if stand-ins were drawn in place of large surfaces.
    is_stand_in: bool,
    /// When the key last changed, in egui's time.
    changed_at: f64,
}

/// The geometry surfaces as the viewport draws them.
#[derive(Default)]
pub struct GeometryLayer {
    surfaces: Vec<PreparedSurface>,
    /// Which surfaces are switched off, by position.
    is_hidden: Vec<bool>,
    /// What the planes were sized for.
    extent: Option<(DVec3, DVec3)>,
    revision: u64,
    drawn: Vec<Option<DrawnLayer>>,
    raster: SurfaceRaster,
    /// How long the last drawing of every shown surface in full took, in seconds.
    last_full_draw_s: Option<f64>,
}

impl GeometryLayer {
    /// Replaces the surfaces by `surfaces`, made by [`prepare_surfaces`] for `geometry`.
    /// Surfaces that were switched off stay off if they are still there by name.
    pub fn set_surfaces(
        &mut self,
        surfaces: Vec<PreparedSurface>,
        geometry: &CaseGeometry,
        model_bounds: Option<(DVec3, DVec3)>,
    ) {
        let hidden_names: Vec<String> = self
            .surfaces
            .iter()
            .zip(&self.is_hidden)
            .filter(|(_, hidden)| **hidden)
            .map(|(surface, _)| surface.name.clone())
            .collect();
        self.is_hidden = surfaces
            .iter()
            .map(|surface| hidden_names.contains(&surface.name))
            .collect();
        self.surfaces = surfaces;
        self.extent = extent_of(geometry, model_bounds);
        self.last_full_draw_s = None;
        self.revision += 1;
    }

    /// Sizes the planes again when the model has grown or shrunk by more than a tenth, so
    /// they keep reaching past it. Cheap: a plane is two triangles.
    pub fn follow_model(&mut self, geometry: &CaseGeometry, model_bounds: Option<(DVec3, DVec3)>) {
        if !self
            .surfaces
            .iter()
            .any(|s| matches!(*s.surface, Surface::Plane { .. }))
        {
            return;
        }
        let extent = extent_of(geometry, model_bounds);
        let size = |e: Option<(DVec3, DVec3)>| e.map_or(0.0, |(min, max)| (max - min).length());
        let centre =
            |e: Option<(DVec3, DVec3)>| e.map_or(DVec3::ZERO, |(min, max)| (min + max) / 2.0);
        let (old_size, new_size) = (size(self.extent), size(extent));
        let has_moved = (centre(extent) - centre(self.extent)).length() > 0.1 * old_size;
        if (new_size - old_size).abs() <= 0.1 * old_size && !has_moved {
            return;
        }
        for surface in &mut self.surfaces {
            if matches!(*surface.surface, Surface::Plane { .. }) {
                *surface = PreparedSurface::new(&surface.name, &surface.surface, extent);
            }
        }
        self.extent = extent;
        self.revision += 1;
    }

    /// The surfaces, in entry order.
    pub fn surfaces(&self) -> &[PreparedSurface] {
        &self.surfaces
    }

    /// The position of the surface called `name`.
    pub fn position_of(&self, name: &str) -> Option<usize> {
        self.surfaces.iter().position(|s| s.name == name)
    }

    /// The colour of the surface at `index`.
    pub fn colour_of(&self, index: usize) -> egui::Color32 {
        SURFACE_COLOURS[index % SURFACE_COLOURS.len()]
    }

    /// True if the surface at `index` is switched on.
    pub fn is_shown(&self, index: usize) -> bool {
        self.is_hidden.get(index).is_some_and(|hidden| !hidden)
    }

    /// Switches the surface at `index` on or off.
    pub fn set_shown(&mut self, index: usize, is_shown: bool) {
        if let Some(hidden) = self.is_hidden.get_mut(index)
            && *hidden == is_shown
        {
            *hidden = !is_shown;
            self.revision += 1;
        }
    }

    /// The surfaces that are switched on, with their positions.
    pub fn shown(&self) -> impl Iterator<Item = (usize, &PreparedSurface)> {
        self.surfaces
            .iter()
            .enumerate()
            .filter(|(index, _)| self.is_shown(*index))
    }

    /// The box around the shown surfaces as they are drawn.
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        self.shown()
            .filter_map(|(_, surface)| surface.triangles.bounds())
            .reduce(|(min, max), (other_min, other_max)| (min.min(other_min), max.max(other_max)))
    }

    /// What the cursor `ray` snaps to on the shown surfaces: a corner in its snap circle,
    /// else a feature edge, else the face it meets ([`snap_to_surfaces`]); with
    /// `sees_hidden`, corners and edges behind other surfaces too. The point lies on the
    /// surface itself.
    pub fn snap(&self, ray: &SightRay, sees_hidden: bool) -> Option<LayerSnap> {
        let shown: Vec<(usize, &PreparedSurface)> = self.shown().collect();
        let indices: Vec<&SurfaceIndex> = shown.iter().map(|(_, s)| s.index.as_ref()).collect();
        let snap = snap_to_surfaces(&indices, ray, sees_hidden)?;
        let (position, surface) = shown[snap.surface];
        Some(LayerSnap {
            point: surface.surface.refined_snap(snap.point, snap.kind),
            kind: snap.kind,
            surface: position,
        })
    }

    /// True if any pane's image is a stand-in drawing (coarser, for a moving view).
    pub fn has_stand_in_drawn(&self) -> bool {
        self.drawn.iter().flatten().any(|drawn| drawn.is_stand_in)
    }

    /// True if the image drawn last in `slot` used stand-ins for large surfaces.
    pub fn is_stand_in_drawn(&self, slot: usize) -> bool {
        self.drawn
            .get(slot)
            .and_then(Option::as_ref)
            .is_some_and(|drawn| drawn.is_stand_in)
    }

    /// The shape that shows the surfaces in the pane `slot` at `rect`, seen by `camera`;
    /// `None` when no surface is shown. The image is drawn again only when the view or the
    /// shown surfaces changed; `now` is egui's time.
    pub fn shape(
        &mut self,
        slot: usize,
        ctx: &egui::Context,
        camera: &CameraState,
        rect: egui::Rect,
        now: f64,
    ) -> Option<egui::Shape> {
        if self.shown().next().is_none() || rect.width() < 1.0 || rect.height() < 1.0 {
            return None;
        }
        if self.drawn.len() <= slot {
            self.drawn.resize_with(slot + 1, || None);
        }
        let key = LayerKey {
            camera: *camera,
            rect,
            pixels_per_point: ctx.pixels_per_point(),
            revision: self.revision,
        };
        let has_stand_ins = self.shown().any(|(_, s)| s.stand_in.is_some());
        let is_full_slow = self
            .last_full_draw_s
            .is_some_and(|seconds| seconds > FULL_DRAW_BUDGET_S);
        let is_full_coarse_worthy = self
            .last_full_draw_s
            .is_some_and(|seconds| seconds > COARSE_DRAW_BUDGET_S);
        let state = self.drawn[slot]
            .as_ref()
            .map(|drawn| (drawn.key == key, drawn.is_stand_in, drawn.changed_at));
        let draw_stand_in = match state {
            // The view changed: stand-ins if the full surfaces are known to be too slow.
            Some((false, _, _)) => Some((has_stand_ins && is_full_slow) || is_full_coarse_worthy),
            // The view rests on stand-ins: the full surfaces once it has rested long enough.
            Some((true, true, changed_at)) => {
                if now - changed_at >= REST_BEFORE_FULL_S {
                    Some(false)
                } else {
                    ctx.request_repaint_after_secs(REST_BEFORE_FULL_S as f32);
                    None
                }
            }
            Some((true, false, _)) => None,
            None => Some(false),
        };
        if let Some(is_stand_in) = draw_stand_in {
            let image = self.render(&key, is_stand_in);
            let changed_at = match state {
                Some((true, _, changed_at)) => changed_at,
                _ => now,
            };
            let options = egui::TextureOptions::LINEAR;
            let texture = match self.drawn[slot].take() {
                Some(mut drawn) => {
                    drawn.texture.set(image, options);
                    drawn.texture
                }
                None => ctx.load_texture(format!("geometry_layer_{slot}"), image, options),
            };
            self.drawn[slot] = Some(DrawnLayer {
                key,
                texture,
                is_stand_in,
                changed_at,
            });
            if is_stand_in {
                ctx.request_repaint_after_secs(REST_BEFORE_FULL_S as f32);
            }
        }
        let drawn = self.drawn[slot].as_ref()?;
        let mut mesh = egui::Mesh::with_texture(drawn.texture.id());
        mesh.add_rect_with_uv(
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        Some(egui::Shape::mesh(mesh))
    }

    /// Draws the shown surfaces for `key`, and notes how long a full drawing took. A stand-in
    /// drawing (for a moving view) is at a coarser resolution, with the thinned-out
    /// stand-ins of large surfaces in place of them when full drawings are very slow.
    fn render(&mut self, key: &LayerKey, is_stand_in: bool) -> egui::ColorImage {
        let resolution = if is_stand_in { MOVING_RESOLUTION } else { 1.0 };
        let (width, height, scale) = image_size(key.rect, key.pixels_per_point * resolution);
        let thins = is_stand_in
            && self
                .last_full_draw_s
                .is_some_and(|seconds| seconds > FULL_DRAW_BUDGET_S);
        let view = RasterView::new(&key.camera, key.rect, scale);
        let meshes: Vec<(Arc<DrawMesh>, egui::Color32)> = self
            .shown()
            .map(|(index, surface)| {
                let mesh = match (&surface.stand_in, thins) {
                    (Some(stand_in), true) => stand_in,
                    _ => &surface.mesh,
                };
                (Arc::clone(mesh), self.colour_of(index))
            })
            .collect();
        let surfaces: Vec<RasterSurface> = meshes
            .iter()
            .map(|(mesh, colour)| RasterSurface {
                mesh,
                colour: *colour,
            })
            .collect();
        let started = Instant::now();
        let image = self.raster.render(&surfaces, &view, width, height);
        if !is_stand_in {
            self.last_full_draw_s = Some(started.elapsed().as_secs_f64());
        }
        image
    }
}

/// The size of the image for a pane, and its pixels per screen point: the screen's own
/// resolution, or coarser for a pane of more than [`MAX_IMAGE_PIXELS`].
fn image_size(rect: egui::Rect, pixels_per_point: f32) -> (usize, usize, f32) {
    let wanted = rect.width() * rect.height() * pixels_per_point * pixels_per_point;
    let scale = if wanted > MAX_IMAGE_PIXELS {
        pixels_per_point * (MAX_IMAGE_PIXELS / wanted).sqrt()
    } else {
        pixels_per_point
    };
    (
        ((rect.width() * scale).round() as usize).max(1),
        ((rect.height() * scale).round() as usize).max(1),
        scale,
    )
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use geometry::{GeometryEntry, GeometryShape};

    use super::*;

    /// The geometry of a dictionary with a sphere, a box and a plane, no files.
    fn shapes() -> CaseGeometry {
        let entries = [
            GeometryEntry {
                name: "ball".to_string(),
                shape: GeometryShape::Sphere {
                    centre: DVec3::ZERO,
                    radius: 1.0,
                },
            },
            GeometryEntry {
                name: "crate".to_string(),
                shape: GeometryShape::Box {
                    min: DVec3::splat(2.0),
                    max: DVec3::splat(3.0),
                },
            },
            GeometryEntry {
                name: "floor".to_string(),
                shape: GeometryShape::External {
                    type_name: "plane".to_string(),
                    entries: vec![
                        ("point".to_string(), "(0 -1 0)".to_string()),
                        ("normal".to_string(), "(0 1 0)".to_string()),
                    ],
                    authored_scale: 1.0,
                    sub_dicts: Vec::new(),
                },
            },
        ];
        CaseGeometry::load(std::path::Path::new("/nowhere"), &entries).0
    }

    fn layer_of(geometry: &CaseGeometry) -> GeometryLayer {
        let mut layer = GeometryLayer::default();
        layer.set_surfaces(prepare_surfaces(geometry, None), geometry, None);
        layer
    }

    fn front_camera() -> CameraState {
        crate::test_support::front_camera_at(10.0)
    }

    const PANE: egui::Rect = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(640.0, 480.0));

    #[test]
    fn every_readable_entry_becomes_a_surface_and_the_plane_reaches_past_the_rest() {
        let geometry = shapes();
        let layer = layer_of(&geometry);
        let names: Vec<&str> = layer.surfaces().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["ball", "crate", "floor"]);
        assert_eq!(layer.surfaces()[1].n_triangles(), 12);
        let (min, max) = layer.surfaces()[2].triangles.bounds().unwrap();
        assert!(min.x < -1.0 && max.x > 3.0 && min.z < -1.0 && max.z > 3.0);
        assert!((min.y + 1.0).abs() < 1e-12 && (max.y + 1.0).abs() < 1e-12);
        assert_ne!(layer.colour_of(0), layer.colour_of(1));
    }

    #[test]
    fn a_shape_is_returned_only_while_something_is_shown() {
        let geometry = shapes();
        let mut layer = layer_of(&geometry);
        let ctx = egui::Context::default();
        let camera = front_camera();
        assert!(layer.shape(0, &ctx, &camera, PANE, 0.0).is_some());
        for index in 0..3 {
            layer.set_shown(index, false);
        }
        assert!(layer.shape(0, &ctx, &camera, PANE, 0.1).is_none());
        layer.set_shown(1, true);
        assert!(layer.is_shown(1) && !layer.is_shown(0));
        assert!(layer.shape(0, &ctx, &camera, PANE, 0.2).is_some());
        assert_eq!(
            layer.bounds(),
            Some((DVec3::splat(2.0), DVec3::splat(3.0))),
            "only the crate is shown"
        );
    }

    #[test]
    fn the_image_is_drawn_again_only_when_the_view_or_the_surfaces_change() {
        let geometry = shapes();
        let mut layer = layer_of(&geometry);
        let ctx = egui::Context::default();
        let mut camera = front_camera();
        layer.shape(0, &ctx, &camera, PANE, 0.0);
        let first = layer.last_full_draw_s;
        layer.last_full_draw_s = None;
        layer.shape(0, &ctx, &camera, PANE, 0.1);
        assert_eq!(
            layer.last_full_draw_s, None,
            "a still view is not drawn again"
        );
        camera.distance = 12.0;
        layer.shape(0, &ctx, &camera, PANE, 0.2);
        assert!(layer.last_full_draw_s.is_some());
        layer.last_full_draw_s = None;
        layer.set_shown(0, false);
        layer.shape(0, &ctx, &camera, PANE, 0.3);
        assert!(
            layer.last_full_draw_s.is_some(),
            "hiding a surface draws again"
        );
        assert!(first.is_some());
    }

    #[test]
    fn switched_off_surfaces_stay_off_when_the_geometry_is_read_again() {
        let geometry = shapes();
        let mut layer = layer_of(&geometry);
        layer.set_shown(1, false);
        layer.set_surfaces(prepare_surfaces(&geometry, None), &geometry, None);
        assert!(layer.is_shown(0) && !layer.is_shown(1) && layer.is_shown(2));
    }

    #[test]
    fn a_plane_follows_a_model_that_grows() {
        let geometry = shapes();
        let mut layer = layer_of(&geometry);
        let before = layer.surfaces()[2].triangles.bounds().unwrap();
        layer.follow_model(&geometry, Some((DVec3::splat(-0.5), DVec3::splat(0.5))));
        assert_eq!(layer.surfaces()[2].triangles.bounds().unwrap(), before);
        layer.follow_model(&geometry, Some((DVec3::splat(-40.0), DVec3::splat(40.0))));
        let (min, max) = layer.surfaces()[2].triangles.bounds().unwrap();
        assert!(min.x < -40.0 && max.x > 40.0);
    }

    #[test]
    fn a_large_surface_moves_as_its_stand_in_once_drawing_it_in_full_is_known_to_be_slow() {
        let wavy = TriSurface::from_grid(300, 300, |u, v| {
            DVec3::new(4.0 * u - 2.0, 4.0 * v - 2.0, 0.2 * (TAU * u).sin())
        });
        assert!(wavy.n_triangles() > STAND_IN_ABOVE_TRIANGLES);
        let surface = Arc::new(Surface::from_triangles(wavy));
        let mut layer = GeometryLayer::default();
        let prepared = PreparedSurface::new("wavy", &surface, None);
        let n_stand_in = prepared.n_stand_in_triangles().expect("a stand-in");
        assert!(n_stand_in <= STAND_IN_TRIANGLES && n_stand_in > 1_000);
        layer.set_surfaces(vec![prepared], &CaseGeometry::default(), None);
        let ctx = egui::Context::default();
        let mut camera = front_camera();
        layer.shape(0, &ctx, &camera, PANE, 0.0);
        assert!(
            !layer.is_stand_in_drawn(0),
            "the first drawing is the full surface"
        );

        // A machine on which the full surface takes too long.
        layer.last_full_draw_s = Some(0.2);
        camera.distance = 11.0;
        layer.shape(0, &ctx, &camera, PANE, 1.0);
        assert!(
            layer.is_stand_in_drawn(0),
            "a moving view shows the stand-in"
        );
        layer.shape(0, &ctx, &camera, PANE, 1.05);
        assert!(layer.is_stand_in_drawn(0), "not rested long enough yet");
        layer.shape(0, &ctx, &camera, PANE, 1.0 + REST_BEFORE_FULL_S + 0.01);
        assert!(
            !layer.is_stand_in_drawn(0),
            "a resting view gets the full surface"
        );

        // A machine that draws it in time never switches.
        layer.last_full_draw_s = Some(0.005);
        camera.distance = 12.0;
        layer.shape(0, &ctx, &camera, PANE, 2.0);
        assert!(!layer.is_stand_in_drawn(0));
    }

    #[test]
    fn a_pane_larger_than_the_pixel_limit_is_drawn_coarser() {
        let small = image_size(PANE, 1.0);
        assert_eq!(small, (640, 480, 1.0));
        let huge = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(3840.0, 2160.0));
        let (width, height, scale) = image_size(huge, 2.0);
        assert!((width * height) as f32 <= MAX_IMAGE_PIXELS * 1.01);
        assert!(scale < 1.0);
    }
}

/// Timings on a large surface, for the hardware floor. Not part of the
/// ordinary test run: `cargo test --release -p gui4blockmesh --lib -- --ignored --nocapture
/// timing`.
#[cfg(test)]
mod timing {
    use std::f64::consts::TAU;

    use super::*;
    use crate::viewport::camera::StandardView;

    /// A bumpy torus of `2 * n * n` triangles: closed, curved everywhere, with front and
    /// back layers like a real part.
    pub(crate) fn bumpy_torus(n: usize) -> TriSurface {
        TriSurface::from_grid(n, n, |u, v| {
            let (around, across) = (TAU * u, TAU * v);
            let tube = 0.35 + 0.03 * (9.0 * around).sin() * (7.0 * across).cos();
            let ring = 1.0 + tube * across.cos();
            DVec3::new(
                ring * around.cos(),
                ring * around.sin(),
                tube * across.sin(),
            )
        })
    }

    #[test]
    #[ignore = "a timing, not a check; run it in release with --ignored --nocapture"]
    fn timing_of_drawing_large_surfaces() {
        let pane = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let mut camera = CameraState::home();
        camera.set_standard_view(StandardView::Front);
        camera.world_target = DVec3::ZERO;
        camera.distance = 5.0;
        println!(
            "threads available: {}",
            std::thread::available_parallelism().map_or(1, usize::from)
        );
        for n in [250, 500, 710, 1000] {
            let torus = bumpy_torus(n);
            let n_triangles = torus.n_triangles();
            let started = Instant::now();
            let surface = Arc::new(Surface::from_triangles(torus));
            let prepared = PreparedSurface::new("torus", &surface, None);
            let prepare_ms = started.elapsed().as_secs_f64() * 1000.0;
            let n_stand_in = prepared.n_stand_in_triangles();
            let mut layer = GeometryLayer::default();
            layer.set_surfaces(vec![prepared], &CaseGeometry::default(), None);
            let mut time_of = |is_stand_in: bool| {
                let mut best = f64::INFINITY;
                for turn in 0..8 {
                    let mut moved = camera;
                    moved.orbit(glam::DVec2::new(40.0 * f64::from(turn), 25.0), 0.01);
                    let key = LayerKey {
                        camera: moved,
                        rect: pane,
                        pixels_per_point: 1.0,
                        revision: 0,
                    };
                    let started = Instant::now();
                    let image = layer.render(&key, is_stand_in);
                    best = best.min(started.elapsed().as_secs_f64() * 1000.0);
                    assert!(image.pixels.iter().any(|p| p.a() > 0));
                }
                best
            };
            let full_ms = time_of(false);
            let stand_in_ms = n_stand_in.map(|_| time_of(true));
            println!(
                "{n_triangles:>9} triangles: prepare {prepare_ms:7.1} ms, full frame \
                 {full_ms:6.1} ms, stand-in {} ",
                match (n_stand_in, stand_in_ms) {
                    (Some(n), Some(ms)) => format!("({n} triangles) {ms:5.1} ms"),
                    _ => "none".to_string(),
                }
            );
        }
    }
}
