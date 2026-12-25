//! The preview of a template shown when the pointer rests on its name in the Templates
//! window: its block edges and cell divisions drawn as a wireframe that turns slowly, from
//! the very dictionary the template would write, so it always matches what is inserted. A
//! flat template (2D, one cell thick along z) is seen face-on and still instead, where its
//! cells can be read.

use std::sync::Arc;

use glam::{DQuat, DVec3};

use crate::editing::templates::{TemplateKind, TemplateSize, template_model};
use crate::viewport::scene::ModelScene;

/// Size of the preview in points.
pub(super) const PREVIEW_SIZE: egui::Vec2 = egui::vec2(280.0, 210.0);

/// Turns per second of the preview about the vertical.
const TURN_RAD_PER_S: f64 = 0.4;

/// How far the preview is tilted toward the viewer from above (radians).
const TILT_RAD: f64 = 0.45;

/// A template's lines, ready to draw.
#[derive(Debug, Default)]
pub(super) struct TemplatePreview {
    /// Block edges, in metres.
    edges: Vec<Vec<DVec3>>,
    /// Cell division lines, in metres.
    cells: Vec<Vec<DVec3>>,
    /// The middle of its bounds.
    centre: DVec3,
    /// Half the diagonal of its bounds.
    radius: f64,
    /// Thin along z: seen face-on, not turning.
    is_flat: bool,
    /// Width and height of a flat template's bounds, to fill the preview with it.
    flat_extent: (f64, f64),
}

impl TemplatePreview {
    /// The preview of `kind` at `size`; empty if the template cannot be read.
    fn of(kind: TemplateKind, size: &TemplateSize) -> Self {
        let Ok(model) = template_model(kind, size) else {
            return Self::default();
        };
        let scene = ModelScene::from_model(&model);
        let edges: Vec<Vec<DVec3>> = scene.edge_polylines().map(<[DVec3]>::to_vec).collect();
        let cells = scene
            .division_polylines()
            .map(|(points, _)| points.to_vec())
            .collect();
        let (low, high) = scene.bounds().unwrap_or((DVec3::NEG_ONE, DVec3::ONE));
        let extent = high - low;
        let is_flat = extent.z < 0.2 * extent.x.max(extent.y);
        let radius = if is_flat {
            0.5 * extent.truncate().length()
        } else {
            0.5 * extent.length()
        };
        Self {
            edges,
            cells,
            centre: 0.5 * (low + high),
            radius: radius.max(1e-12),
            is_flat,
            flat_extent: (extent.x.max(1e-12), extent.y.max(1e-12)),
        }
    }
}

/// The cache key of a preview: the template and its sizes, by bits.
fn cache_id(kind: TemplateKind, size: &TemplateSize) -> egui::Id {
    egui::Id::new((
        "template_preview",
        kind,
        size.length.to_bits(),
        size.height.to_bits(),
        size.depth.to_bits(),
        size.radius.to_bits(),
        size.scale.to_bits(),
        size.angle_deg.to_bits(),
        size.cells,
    ))
}

/// Draws the preview of `kind` at `size` into a new area of [`PREVIEW_SIZE`], turning with
/// the time; it is built once per template and size and kept by egui.
pub(super) fn show_template_preview(ui: &mut egui::Ui, kind: TemplateKind, size: &TemplateSize) {
    let id = cache_id(kind, size);
    let preview = ui
        .ctx()
        .data_mut(|data| data.get_temp::<Arc<TemplatePreview>>(id));
    let preview = preview.unwrap_or_else(|| {
        let built = Arc::new(TemplatePreview::of(kind, size));
        ui.ctx()
            .data_mut(|data| data.insert_temp(id, built.clone()));
        built
    });
    let (rect, _) = ui.allocate_exact_size(PREVIEW_SIZE, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let visuals = ui.visuals();
    painter.rect_filled(rect, 4.0, visuals.extreme_bg_color);
    let time = ui.input(|input| input.time);
    let turn = if preview.is_flat {
        DQuat::IDENTITY
    } else {
        DQuat::from_rotation_x(TILT_RAD) * DQuat::from_rotation_y(time * TURN_RAD_PER_S)
    };
    let (width, height) = (f64::from(rect.width()), f64::from(rect.height()));
    let scale = if preview.is_flat {
        0.92 * (width / preview.flat_extent.0).min(height / preview.flat_extent.1)
    } else {
        0.92 * width.min(height) / (2.0 * preview.radius)
    };
    let centre = rect.center();
    let to_screen = |p: DVec3| {
        let v = turn * (p - preview.centre);
        egui::pos2(
            centre.x + (v.x * scale) as f32,
            centre.y - (v.y * scale) as f32,
        )
    };
    let draw = |lines: &[Vec<DVec3>], stroke: egui::Stroke| {
        for line in lines {
            let points: Vec<egui::Pos2> = line.iter().map(|p| to_screen(*p)).collect();
            painter.add(egui::Shape::line(points, stroke));
        }
    };
    let text = visuals.text_color();
    draw(
        &preview.cells,
        egui::Stroke::new(0.5, text.gamma_multiply(0.35)),
    );
    draw(&preview.edges, egui::Stroke::new(1.2, text));
    if !preview.is_flat {
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_has_lines_to_preview() {
        for kind in TemplateKind::ALL {
            let size = TemplateSize {
                scale: kind.default_scale(),
                ..TemplateSize::default()
            };
            let preview = TemplatePreview::of(kind, &size);
            assert!(!preview.edges.is_empty(), "{}", kind.label());
            assert!(!preview.cells.is_empty(), "{}", kind.label());
        }
    }
}
