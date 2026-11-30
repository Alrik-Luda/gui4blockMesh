//! A small software rasteriser for the geometry surfaces: triangles in, an image out.
//!
//! egui's painter would have to tessellate and upload every triangle of a surface on every
//! frame, which a surface of half a million triangles makes far too slow, above all without
//! a GPU (the hardware floor). Here the triangles are projected and filled into a depth
//! buffer on the CPU, in horizontal bands on several threads, and the result is one image
//! that egui shows as a texture until the view changes.
//!
//! Only the surface nearest to the eye is kept per pixel. It is shaded by how much it faces
//! the eye and made more opaque where it turns away, so a see-through shape still reads as a
//! shape.

use glam::DVec3;

use geometry::TriSurface;

use crate::viewport::camera::{CameraBasis, CameraState, DEFAULT_FOCAL_LENGTH_PX, Projection};

/// Light on a surface seen edge-on, as a share of the light on one facing the eye.
const MIN_LIGHT: f32 = 0.6;
/// Opacity of a surface facing the eye.
const FACING_ALPHA: f32 = 0.40;
/// Opacity of a surface seen edge-on.
const GRAZING_ALPHA: f32 = 0.85;
/// How far outside a triangle (as a share of it) a pixel centre still counts as inside, so
/// rounding never leaves a crack between two triangles that share an edge.
const EDGE_TOLERANCE: f32 = 1.0e-5;
/// Marks a pixel no triangle covers.
const NO_TRIANGLE: u32 = u32::MAX;
/// Below this many triangles one thread draws everything: starting threads would cost more.
const SINGLE_THREAD_BELOW: usize = 20_000;
/// The most threads that share the image.
const MAX_THREADS: usize = 8;

/// A triangulated surface laid out for drawing: single-precision positions around its own
/// middle (so precision does not depend on where the surface sits in the world) and one
/// unit normal per triangle.
#[derive(Clone, Debug)]
pub struct DrawMesh {
    /// The world position the positions are measured from.
    origin: DVec3,
    positions: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    normals: Vec<[f32; 3]>,
}

impl DrawMesh {
    /// The drawing form of `surface`.
    pub fn new(surface: &TriSurface) -> Self {
        let origin = surface
            .bounds()
            .map_or(DVec3::ZERO, |(min, max)| (min + max) / 2.0);
        let positions = surface
            .points()
            .iter()
            .map(|p| (*p - origin).as_vec3().to_array())
            .collect();
        let normals = (0..surface.n_triangles())
            .map(|i| surface.unit_normal(i).as_vec3().to_array())
            .collect();
        Self {
            origin,
            positions,
            triangles: surface.triangles().to_vec(),
            normals,
        }
    }

    /// How many triangles it has.
    pub fn n_triangles(&self) -> usize {
        self.triangles.len()
    }
}

/// How world points get into an image: a camera, and where the image sits on screen.
#[derive(Clone, Copy, Debug)]
pub struct RasterView {
    basis: CameraBasis,
    world_target: DVec3,
    distance: f64,
    is_perspective: bool,
    near_plane: f64,
    /// Image pixels per metre at view depth 1 (perspective) or everywhere (orthographic,
    /// already divided by the distance).
    scale: f64,
    /// The image pixel the camera's target shows at.
    centre: (f64, f64),
}

impl RasterView {
    /// The view of `camera` into an image that covers `rect` of the screen with
    /// `pixels_per_point` image pixels per screen point.
    pub fn new(camera: &CameraState, rect: egui::Rect, pixels_per_point: f32) -> Self {
        let per_point = f64::from(pixels_per_point);
        let is_perspective = camera.projection == Projection::Perspective;
        let scale = DEFAULT_FOCAL_LENGTH_PX * per_point;
        Self {
            basis: camera.compute_basis(),
            world_target: camera.world_target,
            distance: camera.distance,
            is_perspective,
            near_plane: camera.near_plane(),
            scale: if is_perspective {
                scale
            } else {
                scale / camera.distance
            },
            centre: (
                f64::from(rect.width()) / 2.0 * per_point,
                f64::from(rect.height()) / 2.0 * per_point,
            ),
        }
    }

    /// A world point in view space: x right, y up, z along the view from the eye.
    fn view_of(&self, world: DVec3) -> DVec3 {
        let offset = world - self.world_target;
        DVec3::new(
            offset.dot(self.basis.right),
            offset.dot(self.basis.up),
            offset.dot(self.basis.forward) + self.distance,
        )
    }

    /// A view-space point as image x, image y and depth key (larger is nearer: `1/z` in
    /// perspective, `-z` in orthographic, as [`CameraState::depth_key`]).
    fn image_of(&self, view: DVec3) -> [f32; 3] {
        let (scale, key) = if self.is_perspective {
            (self.scale / view.z, 1.0 / view.z)
        } else {
            (self.scale, -view.z)
        };
        [
            (self.centre.0 + view.x * scale) as f32,
            (self.centre.1 - view.y * scale) as f32,
            key as f32,
        ]
    }
}

/// One surface to draw: its mesh and its colour.
#[derive(Clone, Copy, Debug)]
pub struct RasterSurface<'a> {
    /// The triangles.
    pub mesh: &'a DrawMesh,
    /// The colour of the surface where it faces the eye, opaque.
    pub colour: egui::Color32,
}

/// The buffers of the rasteriser, kept between frames so drawing allocates nothing.
#[derive(Clone, Debug, Default)]
pub struct SurfaceRaster {
    depth: Vec<f32>,
    owners: Vec<u32>,
    /// Image position and depth key of every point of the mesh being drawn, and its view
    /// depth for the near-plane test.
    projected: Vec<[f32; 4]>,
}

/// One horizontal band of the image, owned by one thread.
struct Band<'a> {
    first_row: usize,
    n_rows: usize,
    width: usize,
    depth: &'a mut [f32],
    owners: &'a mut [u32],
    pixels: &'a mut [egui::Color32],
}

impl SurfaceRaster {
    /// Draws `surfaces` as seen through `view` into an image of `width` by `height` pixels,
    /// transparent where there is no surface.
    pub fn render(
        &mut self,
        surfaces: &[RasterSurface],
        view: &RasterView,
        width: usize,
        height: usize,
    ) -> egui::ColorImage {
        let n_pixels = width * height;
        let mut pixels = vec![egui::Color32::TRANSPARENT; n_pixels];
        if n_pixels == 0 {
            return egui::ColorImage::new([width, height], pixels);
        }
        self.depth.clear();
        self.depth.resize(n_pixels, f32::NEG_INFINITY);
        self.owners.clear();
        self.owners.resize(n_pixels, NO_TRIANGLE);
        let n_triangles: usize = surfaces.iter().map(|s| s.mesh.n_triangles()).sum();
        let n_threads = if n_triangles < SINGLE_THREAD_BELOW {
            1
        } else {
            std::thread::available_parallelism()
                .map_or(1, usize::from)
                .clamp(1, MAX_THREADS)
                .min(height)
        };
        let rows_per_band = height.div_ceil(n_threads);
        let mut first_triangle = 0u32;
        for surface in surfaces {
            self.project(surface.mesh, view);
            let projected = &self.projected;
            let bands = band_slices(
                &mut self.depth,
                &mut self.owners,
                &mut pixels,
                width,
                rows_per_band,
            );
            let offset = first_triangle;
            if n_threads == 1 {
                for mut band in bands {
                    fill_band(&mut band, surface.mesh, projected, view, offset);
                }
            } else {
                std::thread::scope(|scope| {
                    for mut band in bands {
                        scope.spawn(move || {
                            fill_band(&mut band, surface.mesh, projected, view, offset);
                        });
                    }
                });
            }
            first_triangle += surface.mesh.n_triangles() as u32;
        }
        let forward = view.basis.forward.as_vec3().to_array();
        let bands = band_slices(
            &mut self.depth,
            &mut self.owners,
            &mut pixels,
            width,
            rows_per_band,
        );
        if n_threads == 1 {
            for mut band in bands {
                shade_band(&mut band, surfaces, forward);
            }
        } else {
            std::thread::scope(|scope| {
                for mut band in bands {
                    scope.spawn(move || shade_band(&mut band, surfaces, forward));
                }
            });
        }
        egui::ColorImage::new([width, height], pixels)
    }

    /// Projects every point of `mesh` once.
    fn project(&mut self, mesh: &DrawMesh, view: &RasterView) {
        let origin_in_view = view.view_of(mesh.origin);
        let (right, up, forward) = (
            view.basis.right.as_vec3(),
            view.basis.up.as_vec3(),
            view.basis.forward.as_vec3(),
        );
        let origin = origin_in_view.as_vec3();
        let (scale, centre_x, centre_y) = (
            view.scale as f32,
            view.centre.0 as f32,
            view.centre.1 as f32,
        );
        let is_perspective = view.is_perspective;
        self.projected.clear();
        self.projected.extend(mesh.positions.iter().map(|p| {
            let p = glam::Vec3::from_array(*p);
            let (x, y, z) = (
                p.dot(right) + origin.x,
                p.dot(up) + origin.y,
                p.dot(forward) + origin.z,
            );
            if is_perspective {
                let inverse = 1.0 / z;
                [
                    centre_x + x * scale * inverse,
                    centre_y - y * scale * inverse,
                    inverse,
                    z,
                ]
            } else {
                [centre_x + x * scale, centre_y - y * scale, -z, z]
            }
        }));
    }
}

/// Cuts the three buffers into the same horizontal bands.
fn band_slices<'a>(
    depth: &'a mut [f32],
    owners: &'a mut [u32],
    pixels: &'a mut [egui::Color32],
    width: usize,
    rows_per_band: usize,
) -> Vec<Band<'a>> {
    let band_len = rows_per_band * width;
    depth
        .chunks_mut(band_len)
        .zip(owners.chunks_mut(band_len))
        .zip(pixels.chunks_mut(band_len))
        .enumerate()
        .map(|(index, ((depth, owners), pixels))| Band {
            first_row: index * rows_per_band,
            n_rows: depth.len() / width,
            width,
            depth,
            owners,
            pixels,
        })
        .collect()
}

/// Fills the triangles of `mesh` into one band; triangle `i` is noted as `offset + i`.
fn fill_band(
    band: &mut Band,
    mesh: &DrawMesh,
    projected: &[[f32; 4]],
    view: &RasterView,
    offset: u32,
) {
    let near = view.near_plane as f32;
    for (index, triangle) in mesh.triangles.iter().enumerate() {
        let [a, b, c] = triangle.map(|i| projected[i as usize]);
        let n_behind =
            usize::from(a[3] < near) + usize::from(b[3] < near) + usize::from(c[3] < near);
        let owner = offset + index as u32;
        match n_behind {
            0 => fill_triangle(band, [a, b, c], owner),
            3 => {}
            _ => {
                let corners = triangle.map(|i| {
                    let p = mesh.positions[i as usize];
                    view.view_of(mesh.origin + DVec3::new(p[0].into(), p[1].into(), p[2].into()))
                });
                let kept = clip_at_near_plane(&corners, view.near_plane);
                for k in 1..kept.len().saturating_sub(1) {
                    let image = [kept[0], kept[k], kept[k + 1]].map(|v| {
                        let [x, y, key] = view.image_of(v);
                        [x, y, key, v.z as f32]
                    });
                    fill_triangle(band, image, owner);
                }
            }
        }
    }
}

/// The part of a view-space triangle at or beyond the near plane, as a polygon; points cut
/// in are put exactly on the plane.
fn clip_at_near_plane(corners: &[DVec3; 3], near_plane: f64) -> Vec<DVec3> {
    let mut kept = Vec::with_capacity(4);
    for i in 0..3 {
        let (from, to) = (corners[i], corners[(i + 1) % 3]);
        if from.z >= near_plane {
            kept.push(from);
        }
        if (from.z >= near_plane) != (to.z >= near_plane) {
            let share = (near_plane - from.z) / (to.z - from.z);
            let mut cut = from + (to - from) * share;
            cut.z = near_plane;
            kept.push(cut);
        }
    }
    kept
}

/// Fills one projected triangle into a band: every pixel whose centre it covers, where it is
/// nearer than what is there.
#[inline]
fn fill_triangle(band: &mut Band, corners: [[f32; 4]; 3], owner: u32) {
    let [a, b, c] = corners;
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if area == 0.0 || !area.is_finite() {
        return;
    }
    let min_x = a[0].min(b[0]).min(c[0]);
    let max_x = a[0].max(b[0]).max(c[0]);
    let min_y = a[1].min(b[1]).min(c[1]);
    let max_y = a[1].max(b[1]).max(c[1]);
    let (band_top, band_bottom) = (band.first_row as f32, (band.first_row + band.n_rows) as f32);
    if max_x < 0.0 || min_x > band.width as f32 || max_y < band_top || min_y > band_bottom {
        return;
    }
    let first_x = (min_x - 0.5).ceil().max(0.0) as usize;
    let last_x = ((max_x - 0.5).floor().min(band.width as f32 - 1.0)) as isize;
    let first_y = (min_y - 0.5).ceil().max(band_top) as usize;
    let last_y = ((max_y - 0.5).floor().min(band_bottom - 1.0)) as isize;
    if last_x < first_x as isize || last_y < first_y as isize {
        return;
    }
    let inverse_area = 1.0 / area;
    // Each weight is linear in the pixel: weight = at_origin + per_x * x + per_y * y.
    let weight_of = |p: [f32; 4], q: [f32; 4]| {
        let per_x = -(q[1] - p[1]) * inverse_area;
        let per_y = (q[0] - p[0]) * inverse_area;
        (-(per_x * p[0] + per_y * p[1]), per_x, per_y)
    };
    let (wa0, wa_x, wa_y) = weight_of(b, c);
    let (wb0, wb_x, wb_y) = weight_of(c, a);
    let (wc0, wc_x, wc_y) = weight_of(a, b);
    for y in first_y..=last_y as usize {
        let centre_y = y as f32 + 0.5;
        let centre_x = first_x as f32 + 0.5;
        let mut wa = wa0 + wa_x * centre_x + wa_y * centre_y;
        let mut wb = wb0 + wb_x * centre_x + wb_y * centre_y;
        let mut wc = wc0 + wc_x * centre_x + wc_y * centre_y;
        let row = (y - band.first_row) * band.width;
        for x in first_x..=last_x as usize {
            if wa >= -EDGE_TOLERANCE && wb >= -EDGE_TOLERANCE && wc >= -EDGE_TOLERANCE {
                let key = wa * a[2] + wb * b[2] + wc * c[2];
                let at = row + x;
                if key > band.depth[at] {
                    band.depth[at] = key;
                    band.owners[at] = owner;
                }
            }
            wa += wa_x;
            wb += wb_x;
            wc += wc_x;
        }
    }
}

/// Colours the pixels of one band from the triangles noted in it.
fn shade_band(band: &mut Band, surfaces: &[RasterSurface], forward: [f32; 3]) {
    let mut first_of: Vec<u32> = Vec::with_capacity(surfaces.len());
    let mut next = 0u32;
    for surface in surfaces {
        first_of.push(next);
        next += surface.mesh.n_triangles() as u32;
    }
    for (pixel, owner) in band.pixels.iter_mut().zip(band.owners.iter()) {
        if *owner == NO_TRIANGLE {
            continue;
        }
        let which = first_of.partition_point(|first| *first <= *owner) - 1;
        let surface = &surfaces[which];
        let normal = surface.mesh.normals[(*owner - first_of[which]) as usize];
        let facing =
            (normal[0] * forward[0] + normal[1] * forward[1] + normal[2] * forward[2]).abs();
        let light = MIN_LIGHT + (1.0 - MIN_LIGHT) * facing;
        let away = (1.0 - facing) * (1.0 - facing);
        let alpha = FACING_ALPHA + (GRAZING_ALPHA - FACING_ALPHA) * away;
        let channel = |value: u8| (f32::from(value) * light * alpha) as u8;
        *pixel = egui::Color32::from_rgba_premultiplied(
            channel(surface.colour.r()),
            channel(surface.colour.g()),
            channel(surface.colour.b()),
            (alpha * 255.0) as u8,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::camera::StandardView;

    const WHITE: egui::Color32 = egui::Color32::WHITE;

    fn front_camera(distance: f64) -> CameraState {
        let mut camera = CameraState::home();
        camera.set_standard_view(StandardView::Front);
        camera.world_target = DVec3::ZERO;
        camera.distance = distance;
        camera
    }

    fn rect(width: f32, height: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))
    }

    /// A square of side 2 in the plane z = `z`, facing the front camera.
    fn square(z: f64) -> DrawMesh {
        let surface = TriSurface::new(
            vec![
                DVec3::new(-1.0, -1.0, z),
                DVec3::new(1.0, -1.0, z),
                DVec3::new(1.0, 1.0, z),
                DVec3::new(-1.0, 1.0, z),
            ],
            vec![[0, 1, 2], [0, 2, 3]],
        )
        .unwrap();
        DrawMesh::new(&surface)
    }

    fn render(
        surfaces: &[RasterSurface],
        camera: &CameraState,
        size: (usize, usize),
    ) -> egui::ColorImage {
        let view = RasterView::new(camera, rect(size.0 as f32, size.1 as f32), 1.0);
        SurfaceRaster::default().render(surfaces, &view, size.0, size.1)
    }

    #[test]
    fn a_square_facing_the_eye_fills_the_pixels_it_projects_to_and_no_others() {
        let mesh = square(0.0);
        let camera = front_camera(10.0);
        let image = render(
            &[RasterSurface {
                mesh: &mesh,
                colour: WHITE,
            }],
            &camera,
            (400, 300),
        );
        // 1000 px focal length at distance 10: the square of side 2 covers 200 pixels.
        let n_filled = image.pixels.iter().filter(|p| p.a() > 0).count();
        assert_eq!(n_filled, 200 * 200);
        let centre = image.pixels[150 * 400 + 200];
        assert_eq!(centre.a(), (FACING_ALPHA * 255.0) as u8);
        assert_eq!(
            image.pixels[150 * 400 + 99].a(),
            0,
            "just left of the square"
        );
        assert_eq!(image.pixels[150 * 400 + 100].a(), centre.a());
        assert_eq!(image.pixels[49 * 400 + 200].a(), 0, "just above the square");
    }

    #[test]
    fn the_nearer_surface_wins_whatever_the_order() {
        let (near, far) = (square(1.0), square(-1.0));
        let red = egui::Color32::from_rgb(255, 0, 0);
        let blue = egui::Color32::from_rgb(0, 0, 255);
        let camera = front_camera(10.0);
        for surfaces in [
            [
                RasterSurface {
                    mesh: &near,
                    colour: red,
                },
                RasterSurface {
                    mesh: &far,
                    colour: blue,
                },
            ],
            [
                RasterSurface {
                    mesh: &far,
                    colour: blue,
                },
                RasterSurface {
                    mesh: &near,
                    colour: red,
                },
            ],
        ] {
            let image = render(&surfaces, &camera, (400, 300));
            let centre = image.pixels[150 * 400 + 200];
            assert!(centre.r() > 0 && centre.b() == 0, "{centre:?}");
        }
    }

    #[test]
    fn an_orthographic_view_draws_the_same_square() {
        let mesh = square(0.0);
        let mut camera = front_camera(10.0);
        camera.projection = Projection::Orthographic;
        let image = render(
            &[RasterSurface {
                mesh: &mesh,
                colour: WHITE,
            }],
            &camera,
            (400, 300),
        );
        assert_eq!(image.pixels.iter().filter(|p| p.a() > 0).count(), 200 * 200);
    }

    #[test]
    fn a_surface_through_the_eye_is_cut_at_the_near_plane_not_dropped() {
        // A long strip along the view direction, from far in front to behind the eye.
        let strip = TriSurface::new(
            vec![
                DVec3::new(-1.0, -0.5, -50.0),
                DVec3::new(1.0, -0.5, -50.0),
                DVec3::new(1.0, -0.5, 50.0),
                DVec3::new(-1.0, -0.5, 50.0),
            ],
            vec![[0, 1, 2], [0, 2, 3]],
        )
        .unwrap();
        let mesh = DrawMesh::new(&strip);
        let camera = front_camera(10.0);
        let image = render(
            &[RasterSurface {
                mesh: &mesh,
                colour: WHITE,
            }],
            &camera,
            (400, 300),
        );
        let n_filled = image.pixels.iter().filter(|p| p.a() > 0).count();
        assert!(n_filled > 5_000, "only {n_filled} pixels");
        assert!(
            image.pixels[299 * 400 + 200].a() > 0,
            "it reaches the bottom edge"
        );
        assert_eq!(
            image.pixels[10 * 400 + 200].a(),
            0,
            "nothing above the horizon"
        );
    }

    #[test]
    fn a_surface_seen_at_an_angle_is_darker_and_more_opaque() {
        let tilted = TriSurface::new(
            vec![
                DVec3::new(-1.0, -1.0, -1.5),
                DVec3::new(1.0, -1.0, 1.5),
                DVec3::new(1.0, 1.0, 1.5),
                DVec3::new(-1.0, 1.0, -1.5),
            ],
            vec![[0, 1, 2], [0, 2, 3]],
        )
        .unwrap();
        let (flat, tilted) = (square(0.0), DrawMesh::new(&tilted));
        let camera = front_camera(10.0);
        let centre_of = |mesh: &DrawMesh| {
            render(
                &[RasterSurface {
                    mesh,
                    colour: WHITE,
                }],
                &camera,
                (400, 300),
            )
            .pixels[150 * 400 + 200]
        };
        let (facing, grazing) = (centre_of(&flat), centre_of(&tilted));
        assert!(grazing.a() > facing.a());
        let brightness = |c: egui::Color32| f32::from(c.r()) / f32::from(c.a());
        assert!(brightness(grazing) < brightness(facing));
    }

    #[test]
    fn many_small_triangles_leave_no_holes_and_threads_agree_with_one_thread() {
        // 160 x 160 cells over the square: 51 200 triangles of about a pixel each, enough to
        // run on several threads.
        let fine = TriSurface::from_grid(160, 160, |u, v| {
            DVec3::new(2.0 * u - 1.0, 2.0 * v - 1.0, 0.0)
        });
        let mesh = DrawMesh::new(&fine);
        assert!(mesh.n_triangles() >= SINGLE_THREAD_BELOW);
        let camera = front_camera(10.0);
        let image = render(
            &[RasterSurface {
                mesh: &mesh,
                colour: WHITE,
            }],
            &camera,
            (400, 300),
        );
        let coarse = square(0.0);
        let reference = render(
            &[RasterSurface {
                mesh: &coarse,
                colour: WHITE,
            }],
            &camera,
            (400, 300),
        );
        assert_eq!(image.pixels, reference.pixels);
    }
}
