//! The theme and the size of the interface, set from the preferences when they change.

use crate::app::ViewportApp;
use project_storage::{INTERFACE_SCALE_RANGE, ThemeSetting};

/// The visuals of a high-contrast theme: black on white or white on black, with strong
/// outlines.
pub(in crate::app) fn high_contrast_visuals(is_dark: bool) -> egui::Visuals {
    let mut visuals = if is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let (background, ink) = if is_dark {
        (egui::Color32::BLACK, egui::Color32::WHITE)
    } else {
        (egui::Color32::WHITE, egui::Color32::BLACK)
    };
    let raised = if is_dark {
        egui::Color32::from_gray(40)
    } else {
        egui::Color32::from_gray(215)
    };
    visuals.override_text_color = Some(ink);
    visuals.panel_fill = background;
    visuals.window_fill = background;
    visuals.extreme_bg_color = background;
    visuals.faint_bg_color = raised;
    visuals.window_stroke = egui::Stroke::new(1.5, ink);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.fg_stroke = egui::Stroke::new(1.5, ink);
        widget.bg_stroke = egui::Stroke::new(1.0, ink);
    }
    // `bg_fill` of inactive widgets is also the rail of sliders and the box of check boxes,
    // so it must stand out from the background; buttons use `weak_bg_fill`.
    visuals.widgets.inactive.bg_fill = if is_dark {
        egui::Color32::from_gray(80)
    } else {
        egui::Color32::from_gray(175)
    };
    visuals.widgets.inactive.weak_bg_fill = background;
    visuals.widgets.hovered.bg_fill = raised;
    visuals.widgets.hovered.weak_bg_fill = raised;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(2.0, ink);
    visuals.widgets.active.bg_fill = raised;
    visuals.widgets.active.weak_bg_fill = raised;
    visuals.selection.bg_fill = if is_dark {
        egui::Color32::from_rgb(0, 90, 200)
    } else {
        egui::Color32::from_rgb(255, 210, 0)
    };
    visuals.selection.stroke = egui::Stroke::new(2.0, ink);
    visuals.hyperlink_color = ink;
    visuals
}

impl ViewportApp {
    /// Sizes the whole interface from the preference when it changed; the stored value is
    /// held to [`INTERFACE_SCALE_RANGE`]. Not while the pointer is down, so a drag of the
    /// slider is not resized under the pointer.
    pub(in crate::app) fn apply_interface_scale(&mut self, ctx: &egui::Context) {
        let scale = self
            .settings
            .session
            .settings()
            .appearance
            .interface_scale
            .clamp(*INTERFACE_SCALE_RANGE.start(), *INTERFACE_SCALE_RANGE.end());
        if self.settings.applied_interface_scale == Some(scale)
            || ctx.input(|i| i.pointer.any_down())
        {
            return;
        }
        self.settings.applied_interface_scale = Some(scale);
        ctx.set_zoom_factor(scale);
    }

    /// Sets egui's theme from the preference when it changed.
    pub(in crate::app) fn apply_theme(&mut self, ctx: &egui::Context) {
        let theme = self.settings.session.settings().appearance.theme;
        if self.settings.applied_theme == Some(theme) {
            return;
        }
        self.settings.applied_theme = Some(theme);
        let (preference, dark, light) = match theme {
            ThemeSetting::System => (
                egui::ThemePreference::System,
                egui::Visuals::dark(),
                egui::Visuals::light(),
            ),
            ThemeSetting::Dark => (
                egui::ThemePreference::Dark,
                egui::Visuals::dark(),
                egui::Visuals::light(),
            ),
            ThemeSetting::Light => (
                egui::ThemePreference::Light,
                egui::Visuals::dark(),
                egui::Visuals::light(),
            ),
            ThemeSetting::DarkHighContrast => (
                egui::ThemePreference::Dark,
                high_contrast_visuals(true),
                egui::Visuals::light(),
            ),
            ThemeSetting::LightHighContrast => (
                egui::ThemePreference::Light,
                egui::Visuals::dark(),
                high_contrast_visuals(false),
            ),
        };
        ctx.set_visuals_of(egui::Theme::Dark, dark);
        ctx.set_visuals_of(egui::Theme::Light, light);
        ctx.set_theme(preference);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_contrast_is_black_on_white_or_white_on_black() {
        let dark = high_contrast_visuals(true);
        assert_eq!(dark.panel_fill, egui::Color32::BLACK);
        assert_eq!(dark.override_text_color, Some(egui::Color32::WHITE));
        let light = high_contrast_visuals(false);
        assert_eq!(light.panel_fill, egui::Color32::WHITE);
        assert_eq!(light.override_text_color, Some(egui::Color32::BLACK));
    }
}
