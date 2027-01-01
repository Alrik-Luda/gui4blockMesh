//! The settings in force: the user's, with the open project's overrides laid over them.

use crate::app::ViewportApp;
use crate::ui::number_field::FieldVariables;
use dialects::openfoam14::{metres_per_unit, unit_display_name};
use mesh_model::ModelCommand;
use mesh_model::Scaling;
use project_storage::{GIZMO_SCALE_RANGE, RelationConflictSetting, UnitSetting};

impl ViewportApp {
    /// The unit everything is shown and typed in.
    pub(in crate::app) fn display_unit(&self) -> UnitSetting {
        self.settings
            .overrides
            .display_unit
            .clone()
            .unwrap_or_else(|| self.settings.session.settings().units.display.clone())
    }

    /// The scaling the dictionary gets on export: `None` keeps the model's own.
    pub(in crate::app) fn write_back_scaling(&self) -> Option<Scaling> {
        let unit = self
            .settings
            .overrides
            .write_back_unit
            .clone()
            .unwrap_or_else(|| self.settings.session.settings().units.write_back.clone());
        match unit {
            UnitSetting::AsDictionary => None,
            UnitSetting::Unit(name) => Some(Scaling::Units(name)),
        }
    }

    /// How an export writes: loose geometry and expressions as the export dialog left them,
    /// the write-back unit and the significant digits in force.
    pub(in crate::app) fn export_options(&self) -> dialects::ExportOptions {
        dialects::ExportOptions {
            scaling: self.write_back_scaling(),
            keeps_loose_geometry: self.export.keeps_loose_geometry,
            significant_digits: Some(self.significant_digits()),
            leaves_comments_out: self
                .export
                .leaves_out_comments
                .unwrap_or_else(|| self.exports_without_comments()),
            evaluates_expressions: self
                .export
                .evaluates_expressions
                .unwrap_or_else(|| self.exports_numbers_only()),
        }
    }

    /// True to export numbers only, without the variables, unless the Export dialog says
    /// otherwise.
    pub(in crate::app) fn exports_numbers_only(&self) -> bool {
        self.settings
            .overrides
            .exports_numbers_only
            .unwrap_or(self.settings.session.settings().units.exports_numbers_only)
    }

    /// True to export without the program's own comments (steps, relations, locks, loose
    /// geometry), unless the Export dialog says otherwise.
    pub(in crate::app) fn exports_without_comments(&self) -> bool {
        self.settings.overrides.exports_without_comments.unwrap_or(
            self.settings
                .session
                .settings()
                .units
                .exports_without_comments,
        )
    }

    /// Significant digits of written coordinates.
    pub(in crate::app) fn significant_digits(&self) -> u32 {
        self.settings
            .overrides
            .significant_digits
            .unwrap_or(self.settings.session.settings().units.significant_digits)
    }

    /// True to close faces and blocks automatically.
    pub(in crate::app) fn closes_automatically(&self) -> bool {
        self.settings.overrides.closes_automatically.unwrap_or(
            self.settings
                .session
                .settings()
                .editing
                .closes_automatically,
        )
    }

    /// True to merge points that land exactly on another point.
    pub(in crate::app) fn merges_coincident_points(&self) -> bool {
        self.settings.overrides.merges_coincident_points.unwrap_or(
            self.settings
                .session
                .settings()
                .editing
                .merges_coincident_points,
        )
    }

    /// True if typed and snapped points are anchored.
    pub(in crate::app) fn anchors_placed_points(&self) -> bool {
        self.settings.overrides.anchors_placed_points.unwrap_or(
            self.settings
                .session
                .settings()
                .editing
                .anchors_placed_points,
        )
    }

    /// True to run the check on every change while dragging.
    pub(in crate::app) fn has_live_check(&self) -> bool {
        self.settings
            .overrides
            .has_live_check
            .unwrap_or(self.settings.session.settings().editing.has_live_check)
    }

    /// What happens to edits the relations do not allow, in force for the open project.
    pub(in crate::app) fn relation_conflicts(&self) -> RelationConflictSetting {
        self.settings
            .overrides
            .relation_conflicts
            .unwrap_or(self.settings.session.settings().editing.relation_conflicts)
    }

    /// The limits a new relation of areas gets.
    pub(in crate::app) fn preferred_area_limits(&self) -> mesh_model::AreaLimits {
        let user = &self.settings.session.settings().editing;
        let project = &self.settings.overrides;
        project_storage::EditingPreferences {
            max_face_aspect_ratio: project
                .max_face_aspect_ratio
                .unwrap_or(user.max_face_aspect_ratio),
            min_face_corner_angle: project
                .min_face_corner_angle
                .unwrap_or(user.min_face_corner_angle),
            ..project_storage::EditingPreferences::default()
        }
        .area_limits()
    }

    /// Cells per direction of a new block where no neighbour decides.
    pub(in crate::app) fn default_block_cells(&self) -> u32 {
        self.settings
            .overrides
            .default_block_cells
            .unwrap_or(self.settings.session.settings().editing.default_block_cells)
            .max(1)
    }

    /// The gizmo magnifier.
    pub(in crate::app) fn gizmo_scale(&self) -> f32 {
        self.settings
            .session
            .settings()
            .appearance
            .gizmo_scale
            .clamp(*GIZMO_SCALE_RANGE.start(), *GIZMO_SCALE_RANGE.end())
    }

    /// Metres per unit of expressions and variables: the dictionary's own unit, as they are
    /// written into it (`L 2;` in a file in mm is 2 mm), whatever unit is shown.
    pub(in crate::app) fn expression_factor(&self) -> f64 {
        self.document.as_ref().map_or(1.0, |document| {
            dialects::openfoam14::metres_per_dictionary_unit(&document.model.settings().scaling)
        })
    }

    /// Gives a dictionary without anything in it yet the write-back unit as its own, so that
    /// variables, which are in the dictionary's unit, mean what the export will write.
    pub(in crate::app) fn adopt_write_back_unit(&mut self) {
        let Some(scaling) = self.write_back_scaling() else {
            return;
        };
        let has_steps = !self.history.edits.steps().steps().is_empty();
        let Some(document) = &mut self.document else {
            return;
        };
        let model = &mut document.model;
        let settings = model.settings();
        let is_empty = model.iter_vertices().next().is_none() && settings.variables.is_empty();
        if !is_empty || has_steps || settings.scaling == scaling {
            return;
        }
        let mut settings = settings.clone();
        settings.scaling = scaling;
        // Settings alone can always be set.
        let _ = ModelCommand::set_settings(settings).apply(model);
    }

    /// Works the variables out if they changed since the last time.
    pub(in crate::app) fn work_out_variables(&mut self) {
        let variables = self
            .document
            .as_ref()
            .map_or(&[][..], |d| d.model.settings().variables.as_slice());
        if self.variables.values.0 != variables {
            let values = crate::editing::variables::variable_values(variables).unwrap_or_default();
            self.variables.values = (variables.to_vec(), values);
        }
    }

    /// What number fields need to read an expression: the values of the model's variables
    /// and the units.
    pub(in crate::app) fn field_variables(&self) -> FieldVariables {
        let values = self.variables.values.1.clone();
        FieldVariables {
            values,
            metres_per_dictionary_unit: self.expression_factor(),
            metres_per_shown_unit: self.metres_per_unit(),
        }
    }

    /// Metres per display unit: the display unit's, or the dictionary's when it shows the
    /// dictionary's own.
    pub(in crate::app) fn metres_per_unit(&self) -> f64 {
        metres_per_unit(&self.shown_unit()).unwrap_or(1.0)
    }

    /// The name of the unit lengths are shown in, always a real unit: the one chosen, else
    /// the dictionary's own (`units [mm];` gives `mm`), else metres, the default (a bare
    /// factor such as `scale 0.1` names no unit).
    pub(in crate::app) fn shown_unit(&self) -> String {
        if let UnitSetting::Unit(name) = self.display_unit()
            && metres_per_unit(&name).is_some()
        {
            return name;
        }
        match self.document.as_ref().map(|d| &d.model.settings().scaling) {
            Some(Scaling::Units(unit)) if metres_per_unit(unit).is_some() => unit.clone(),
            _ => "m".to_string(),
        }
    }

    /// The display unit's name as shown (`µm` for `um`): see [`Self::shown_unit`].
    pub(in crate::app) fn unit_label(&self) -> String {
        unit_display_name(&self.shown_unit()).to_string()
    }
}
