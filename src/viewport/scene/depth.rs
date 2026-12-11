//! A software depth buffer for the viewport.
//!
//! egui's painter draws in order and has no depth test, so opaque faces are drawn back to
//! front and this buffer answers the questions the painter cannot: which face is in front
//! at a pixel (hover) and whether a line or point is hidden behind a face. It stores the
//! depth key of the nearest face at each pixel (see `CameraState::depth_key`: it grows toward
//! the viewer and is linear across a projected triangle, `1/z` in perspective and `-z` in
//! orthographic), and that face's index.

/// Most pixels the buffer holds; larger viewports are sampled more coarsely.
const MAX_PIXELS: usize = 2_400_000;
/// No face at this pixel.
const NO_FACE: u32 = u32::MAX;
/// Pixels around a test position that are compared, in each direction. A line on the border
/// of a face is visible if any nearby pixel is not clearly in front of it.
const NEIGHBOURHOOD_PX: isize = 2;

/// Nearest-face depth and face index per pixel of the viewport.
#[derive(Clone, Debug)]
pub struct DepthBuffer {
    origin: egui::Pos2,
    /// Buffer pixels per screen point.
    scale: f32,
    width: usize,
    height: usize,
    depth_key: Vec<f32>,
    face: Vec<u32>,
}

impl DepthBuffer {
    /// An empty buffer covering `rect` (screen points).
    pub fn new(rect: egui::Rect) -> Self {
        let area = (rect.width().max(1.0) * rect.height().max(1.0)) as f64;
        let scale = (MAX_PIXELS as f64 / area).sqrt().min(1.0) as f32;
        let width = (rect.width() * scale).ceil().max(1.0) as usize;
        let height = (rect.height() * scale).ceil().max(1.0) as usize;
        Self {
            origin: rect.min,
            scale,
            width,
            height,
            depth_key: vec![f32::NEG_INFINITY; width * height],
            face: vec![NO_FACE; width * height],
        }
    }

    /// Position of a screen point in buffer pixels.
    fn to_buffer(&self, screen: egui::Pos2) -> (f32, f32) {
        (
            (screen.x - self.origin.x) * self.scale,
            (screen.y - self.origin.y) * self.scale,
        )
    }

    /// Draws a triangle given in screen points with the depth key at each corner; nearer
    /// surfaces (larger keys) win.
    ///
    /// The coverage and weights are worked out in `f64`: a face cut at the near plane has
    /// corners hundreds of thousands of pixels off screen, and in `f32` the edge functions of
    /// pixels near its on-screen edge lose to cancellation, leaving gaps that hidden lines
    /// show through.
    pub fn draw_triangle(&mut self, corners: [egui::Pos2; 3], depth_keys: [f32; 3], face: u32) {
        let [a, b, c] = corners.map(|p| {
            let (x, y) = self.to_buffer(p);
            (f64::from(x), f64::from(y))
        });
        let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        if area.abs() < 1.0e-9 || !area.is_finite() {
            return;
        }
        let min_x = a.0.min(b.0).min(c.0).floor().max(0.0) as usize;
        let max_x = (a.0.max(b.0).max(c.0).ceil() as isize).min(self.width as isize - 1);
        let min_y = a.1.min(b.1).min(c.1).floor().max(0.0) as usize;
        let max_y = (a.1.max(b.1).max(c.1).ceil() as isize).min(self.height as isize - 1);
        if max_x < min_x as isize || max_y < min_y as isize {
            return;
        }
        let edge = |p: (f64, f64), q: (f64, f64), x: f64, y: f64| {
            (q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0)
        };
        let keys = depth_keys.map(f64::from);
        for y in min_y..=max_y as usize {
            let py = y as f64 + 0.5;
            for x in min_x..=max_x as usize {
                let px = x as f64 + 0.5;
                let w_a = edge(b, c, px, py) / area;
                let w_b = edge(c, a, px, py) / area;
                let w_c = 1.0 - w_a - w_b;
                if w_a < -1.0e-4 || w_b < -1.0e-4 || w_c < -1.0e-4 {
                    continue;
                }
                let depth_key = (w_a * keys[0] + w_b * keys[1] + w_c * keys[2]) as f32;
                let index = y * self.width + x;
                if self.face[index] == NO_FACE || depth_key > self.depth_key[index] {
                    self.depth_key[index] = depth_key;
                    self.face[index] = face;
                }
            }
        }
    }

    /// The buffer index of a screen point, if it is inside.
    fn index_at(&self, screen: egui::Pos2) -> Option<(isize, isize)> {
        let (x, y) = self.to_buffer(screen);
        let (x, y) = (x.floor() as isize, y.floor() as isize);
        (x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height)
            .then_some((x, y))
    }

    /// The front face at a screen point, if any.
    pub fn face_at(&self, screen: egui::Pos2) -> Option<usize> {
        let (x, y) = self.index_at(screen)?;
        let face = self.face[y as usize * self.width + x as usize];
        (face != NO_FACE).then_some(face as usize)
    }

    /// The depth key of the front face at a screen point, if there is one.
    pub fn depth_key_at(&self, screen: egui::Pos2) -> Option<f32> {
        let (x, y) = self.index_at(screen)?;
        let index = y as usize * self.width + x as usize;
        (self.face[index] != NO_FACE).then_some(self.depth_key[index])
    }

    /// True if something at `screen` with depth key `depth_key` is not hidden behind a face:
    /// some pixel nearby is empty, or no farther in front of it than `tolerance` (so lines
    /// lying on a face count as visible).
    pub fn is_visible(&self, screen: egui::Pos2, depth_key: f32, tolerance: f32) -> bool {
        let Some((x, y)) = self.index_at(screen) else {
            return true;
        };
        let mut farthest = f32::INFINITY;
        for dy in -NEIGHBOURHOOD_PX..=NEIGHBOURHOOD_PX {
            for dx in -NEIGHBOURHOOD_PX..=NEIGHBOURHOOD_PX {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx as usize >= self.width || ny as usize >= self.height {
                    continue;
                }
                let index = ny as usize * self.width + nx as usize;
                if self.face[index] == NO_FACE {
                    return true;
                }
                farthest = farthest.min(self.depth_key[index]);
            }
        }
        depth_key >= farthest - tolerance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The perspective tolerance for a depth key.
    fn tolerance(key: f32) -> f32 {
        key * 3.0e-3
    }

    #[test]
    fn a_face_cut_at_the_near_plane_covers_the_pixels_along_its_edge_on_screen() {
        // A long wall cell of the turbine tutorial, seen from close up: its far corners were
        // cut at the near plane and lie hundreds of thousands of pixels off screen. The
        // pixel 0.65 px inside its on-screen edge is covered.
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 700.0));
        let mut buffer = DepthBuffer::new(rect);
        let corners = [
            egui::pos2(584.0, 211.8),
            egui::pos2(556.7, 207.4),
            egui::pos2(-398_898.0, 179_423.8),
            egui::pos2(-373_831.0, 181_066.0),
        ];
        buffer.draw_triangle([corners[0], corners[1], corners[2]], [1.0; 3], 1);
        buffer.draw_triangle([corners[0], corners[2], corners[3]], [1.0; 3], 1);
        assert_eq!(buffer.face_at(egui::pos2(559.5, 208.5)), Some(1));
        assert_eq!(
            buffer.face_at(egui::pos2(559.5, 205.5)),
            None,
            "outside stays empty"
        );
    }

    fn square(buffer: &mut DepthBuffer, z: f32, face: u32) {
        let [a, b, c, d] = [
            egui::pos2(20.0, 20.0),
            egui::pos2(80.0, 20.0),
            egui::pos2(80.0, 80.0),
            egui::pos2(20.0, 80.0),
        ];
        buffer.draw_triangle([a, b, c], [1.0 / z; 3], face);
        buffer.draw_triangle([a, c, d], [1.0 / z; 3], face);
    }

    #[test]
    fn the_nearer_face_wins_whatever_the_drawing_order() {
        let mut buffer = DepthBuffer::new(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(100.0, 100.0),
        ));
        square(&mut buffer, 2.0, 7);
        square(&mut buffer, 5.0, 3);
        assert_eq!(buffer.face_at(egui::pos2(50.0, 50.0)), Some(7));
        assert_eq!(buffer.face_at(egui::pos2(5.0, 5.0)), None);
    }

    #[test]
    fn things_behind_a_face_are_hidden_and_things_on_it_or_beside_it_are_not() {
        let mut buffer = DepthBuffer::new(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(100.0, 100.0),
        ));
        square(&mut buffer, 2.0, 0);
        let centre = egui::pos2(50.0, 50.0);
        assert!(
            !buffer.is_visible(centre, 1.0 / 3.0, tolerance(1.0 / 3.0)),
            "behind"
        );
        assert!(
            buffer.is_visible(centre, 1.0 / 2.0, tolerance(1.0 / 2.0)),
            "on the face"
        );
        assert!(buffer.is_visible(centre, 1.0, tolerance(1.0)), "in front");
        assert!(
            buffer.is_visible(egui::pos2(20.5, 50.0), 1.0 / 3.0, tolerance(1.0 / 3.0)),
            "on its border"
        );
        assert!(
            buffer.is_visible(egui::pos2(5.0, 5.0), 1.0 / 3.0, tolerance(1.0 / 3.0)),
            "beside it"
        );
    }

    #[test]
    fn negative_keys_of_an_orthographic_view_work_the_same() {
        let mut buffer = DepthBuffer::new(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(100.0, 100.0),
        ));
        let [a, b, c] = [
            egui::pos2(0.0, 0.0),
            egui::pos2(100.0, 0.0),
            egui::pos2(0.0, 100.0),
        ];
        buffer.draw_triangle([a, b, c], [-5.0; 3], 1);
        buffer.draw_triangle([a, b, c], [-9.0; 3], 2);
        assert_eq!(
            buffer.face_at(egui::pos2(20.0, 20.0)),
            Some(1),
            "-5 is nearer than -9"
        );
        assert_eq!(buffer.depth_key_at(egui::pos2(20.0, 20.0)), Some(-5.0));
        assert!(!buffer.is_visible(egui::pos2(20.0, 20.0), -7.0, 0.01));
        assert!(buffer.is_visible(egui::pos2(20.0, 20.0), -5.005, 0.01));
    }

    #[test]
    fn a_large_viewport_is_sampled_more_coarsely() {
        let buffer = DepthBuffer::new(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(4000.0, 3000.0),
        ));
        assert!(buffer.width * buffer.height <= MAX_PIXELS + buffer.width + buffer.height);
    }
}
