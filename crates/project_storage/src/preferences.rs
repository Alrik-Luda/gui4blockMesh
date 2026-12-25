//! The preferences of the preferences window that are not about the viewport:
//! units, dialect, appearance, and what a project may override in its sidecar.
//!
//! A project's overrides ([`ProjectOverrides`]) cover everything about tool behaviour, units
//! and what is written to the dictionary; system settings (appearance, view, navigation,
//! keys) are the user's alone. The settings in force for a project are the user's settings
//! with its overrides laid over them ([`ProjectOverrides::applied_to`]).

use serde::{Deserialize, Serialize};

use crate::records::{EditingPreferences, RelationConflictSetting, UserSettings};

/// The default number of significant digits written for coordinates.
pub const DEFAULT_SIGNIFICANT_DIGITS: u32 = 12;

/// The default number of cells per direction of a new block.
pub const DEFAULT_BLOCK_CELLS: u32 = 10;

/// A length unit: the dictionary's own, or a named one (`m`, `mm`, `in`, …).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitSetting {
    /// As the dictionary has it (its `scale` or `convertToMeters`; metres without one).
    #[default]
    AsDictionary,
    /// A named unit, as blockMesh's `units` keyword knows it.
    Unit(String),
}

/// Units and numbers: what the user sees and types, and how an export writes them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UnitPreferences {
    /// The unit everything is shown and typed in: a conversion layer over the model, which
    /// stays in metres.
    pub display: UnitSetting,
    /// The unit the dictionary is written in on export.
    pub write_back: UnitSetting,
    /// Significant digits of written coordinates (12 by default; relative, so small
    /// geometry keeps its detail in any unit).
    pub significant_digits: u32,
    /// True to export the numbers the variables and expressions give, without the variables;
    /// off by default. The Export dialog starts with it.
    pub exports_numbers_only: bool,
    /// True to export without the comments gui4blockMesh writes for itself (steps, relations,
    /// locks, loose geometry); off by default. The Export dialog starts with it.
    pub exports_without_comments: bool,
}

impl Default for UnitPreferences {
    fn default() -> Self {
        Self {
            display: UnitSetting::AsDictionary,
            write_back: UnitSetting::AsDictionary,
            significant_digits: DEFAULT_SIGNIFICANT_DIGITS,
            exports_numbers_only: false,
            exports_without_comments: false,
        }
    }
}

/// Which OpenFOAM's blockMesh the dictionary is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DialectSetting {
    /// OpenFOAM 14 from the OpenFOAM Foundation (the only one built so far).
    #[default]
    OpenFoam14Foundation,
    /// The ESI (openfoam.com) blockMesh: planned, not built yet.
    OpenFoamEsi,
}

/// The colour theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeSetting {
    /// Dark or light, as the system is set.
    #[default]
    System,
    /// Dark.
    Dark,
    /// Light.
    Light,
    /// Dark with high contrast.
    DarkHighContrast,
    /// Light with high contrast.
    LightHighContrast,
}

/// How the program looks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearancePreferences {
    /// The theme.
    pub theme: ThemeSetting,
    /// A magnifier for the gizmos (transform gizmo, view axes, view cube, view ball and the
    /// direction marks): 1 is their normal size.
    pub gizmo_scale: f32,
    /// The size of the whole interface (text, windows, panels and the legend): 1 is the
    /// normal size.
    pub interface_scale: f32,
}

impl Default for AppearancePreferences {
    fn default() -> Self {
        Self {
            theme: ThemeSetting::System,
            gizmo_scale: 1.0,
            interface_scale: 1.0,
        }
    }
}

/// The smallest and largest gizmo magnifier.
pub const GIZMO_SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.5..=3.0;

/// The smallest and largest interface scale.
pub const INTERFACE_SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.75..=2.0;

/// What one project sets differently from the user (in its sidecar). `None` follows the user.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectOverrides {
    /// The display unit.
    pub display_unit: Option<UnitSetting>,
    /// The write-back unit.
    pub write_back_unit: Option<UnitSetting>,
    /// Significant digits on export.
    pub significant_digits: Option<u32>,
    /// Export numbers only, without the variables.
    pub exports_numbers_only: Option<bool>,
    /// Export without the program's own comments.
    pub exports_without_comments: Option<bool>,
    /// The dialect.
    pub dialect: Option<DialectSetting>,
    /// Close faces and blocks automatically.
    pub closes_automatically: Option<bool>,
    /// Merge coincident points automatically.
    pub merges_coincident_points: Option<bool>,
    /// Anchor the points typed or snapped.
    pub anchors_placed_points: Option<bool>,
    /// The check while dragging.
    pub has_live_check: Option<bool>,
    /// Typed values in the transform tools' dialogs apply at once.
    pub applies_typed_at_once: Option<bool>,
    /// Cells per direction of a new block.
    pub default_block_cells: Option<u32>,
    /// What happens to edits the relations do not allow.
    pub relation_conflicts: Option<RelationConflictSetting>,
    /// The largest aspect ratio an area relation may stretch a face to.
    pub max_face_aspect_ratio: Option<u32>,
    /// The smallest corner angle (degrees) an area relation may close a face to.
    pub min_face_corner_angle: Option<u32>,
}

impl ProjectOverrides {
    /// `user`'s settings with these overrides laid over them: the settings in force for the
    /// project.
    pub fn applied_to(&self, user: &UserSettings) -> UserSettings {
        let mut settings = user.clone();
        let units = &mut settings.units;
        if let Some(unit) = &self.display_unit {
            units.display = unit.clone();
        }
        if let Some(unit) = &self.write_back_unit {
            units.write_back = unit.clone();
        }
        if let Some(digits) = self.significant_digits {
            units.significant_digits = digits;
        }
        if let Some(value) = self.exports_numbers_only {
            units.exports_numbers_only = value;
        }
        if let Some(value) = self.exports_without_comments {
            units.exports_without_comments = value;
        }
        if let Some(dialect) = self.dialect {
            settings.dialect = dialect;
        }
        let editing: &mut EditingPreferences = &mut settings.editing;
        if let Some(value) = self.closes_automatically {
            editing.closes_automatically = value;
        }
        if let Some(value) = self.merges_coincident_points {
            editing.merges_coincident_points = value;
        }
        if let Some(value) = self.anchors_placed_points {
            editing.anchors_placed_points = value;
        }
        if let Some(value) = self.has_live_check {
            editing.has_live_check = value;
        }
        if let Some(value) = self.applies_typed_at_once {
            editing.applies_typed_at_once = value;
        }
        if let Some(value) = self.default_block_cells {
            editing.default_block_cells = value;
        }
        if let Some(value) = self.relation_conflicts {
            editing.relation_conflicts = value;
        }
        if let Some(value) = self.max_face_aspect_ratio {
            editing.max_face_aspect_ratio = value;
        }
        if let Some(value) = self.min_face_corner_angle {
            editing.min_face_corner_angle = value;
        }
        settings
    }

    /// True if the project overrides nothing.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_win_where_set_and_follow_the_user_elsewhere() {
        let mut user = UserSettings::default();
        user.units.display = UnitSetting::Unit("mm".into());
        user.editing.default_block_cells = 20;
        let overrides = ProjectOverrides {
            display_unit: Some(UnitSetting::Unit("in".into())),
            has_live_check: Some(false),
            exports_numbers_only: Some(true),
            ..ProjectOverrides::default()
        };
        let settings = overrides.applied_to(&user);
        assert_eq!(settings.units.display, UnitSetting::Unit("in".into()));
        assert!(!settings.editing.has_live_check);
        assert!(settings.units.exports_numbers_only);
        assert_eq!(settings.editing.default_block_cells, 20, "not overridden");
        assert!(ProjectOverrides::default().is_empty());
        assert!(!overrides.is_empty());
    }

    #[test]
    fn the_old_join_switch_loads_as_closing_automatically() {
        let editing: EditingPreferences = ron::from_str("(joins_automatically: true)").unwrap();
        assert!(editing.closes_automatically);
        assert!(editing.has_live_check, "new switches take their defaults");
        assert_eq!(editing.default_block_cells, DEFAULT_BLOCK_CELLS);
    }
}
