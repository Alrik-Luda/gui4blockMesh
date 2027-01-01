//! Small widgets that many windows show the same way.

use text_src::LabelId;

use super::number_field::NumberField;

/// A remark in small, weak letters.
pub fn remark(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    ui.label(egui::RichText::new(text).small().weak())
}

/// A button called `name`, which can be pressed only if it `is_enabled`.
pub fn button_if(ui: &mut egui::Ui, is_enabled: bool, name: LabelId) -> egui::Response {
    ui.add_enabled(is_enabled, egui::Button::new(text_src::label(name)))
}

/// The field of a length kept in metres and shown in `factor` metres per `unit`; true if it
/// was changed.
pub fn length_field(ui: &mut egui::Ui, metres: &mut f64, factor: f64, unit: &str) -> bool {
    let mut shown = *metres / factor;
    let field = NumberField::new(&mut shown)
        .speed(0.01)
        .max_decimals(6)
        .suffix(format!(" {unit}"))
        .length();
    let is_changed = ui.add(field).changed();
    if is_changed {
        *metres = shown * factor;
    }
    is_changed
}
