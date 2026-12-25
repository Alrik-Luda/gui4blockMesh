//! The small records: sidecar, user settings and the recent-projects list.

use mesh_model::{BlockMeshModel, History, Scaling};
use serde::{Deserialize, Serialize};

use crate::io::Versioned;
use crate::preferences::{
    AppearancePreferences, DialectSetting, ProjectOverrides, UnitPreferences,
};
use text_src::labels;

/// How many recent projects are remembered.
const MAX_RECENT_PROJECTS: usize = 10;

/// The camera and display state of a project, so it opens as it was left.
///
/// Plain numbers, so this crate does not depend on the viewport.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewState {
    /// The point the camera looks at, in metres.
    pub world_target: [f64; 3],
    /// Distance from the target.
    pub distance: f64,
    /// Rotation about the vertical axis, radians. Only read when `orientation` is missing
    /// (views saved by early development versions); still written for them.
    pub yaw_rad: f64,
    /// Tilt, radians. Only read when `orientation` is missing, like `yaw_rad`.
    pub pitch_rad: f64,
    /// The camera's rotation as a unit quaternion `[x, y, z, w]`.
    #[serde(default)]
    pub orientation: Option<[f64; 4]>,
    /// True for an orthographic view.
    #[serde(default)]
    pub is_orthographic: bool,
    /// How the model was drawn; `None` in views saved before it was remembered.
    #[serde(default)]
    pub display: Option<DisplayState>,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            world_target: [0.0; 3],
            distance: 5.0,
            yaw_rad: 0.0,
            pitch_rad: 0.0,
            orientation: None,
            is_orthographic: false,
            display: None,
        }
    }
}

/// How a project's model was drawn, so it reopens the same way. Plain values, so this crate
/// does not depend on the viewport.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayState {
    /// Display mode: `skeleton`, `surface` or `xray`.
    pub mode: String,
    /// Whether X-ray shows the faces between blocks.
    pub show_internal_faces: bool,
    /// Whether the cell divisions are drawn.
    pub show_divisions: bool,
    /// Whether the faces are coloured by region instead of by patch (false in older files).
    #[serde(default)]
    pub colours_by_region: bool,
    /// Whether the geometry surfaces are drawn (true in older files).
    #[serde(default = "shown_by_default")]
    pub show_geometry: bool,
    /// Whether the world origin is marked (true in older files).
    #[serde(default = "shown_by_default")]
    pub show_origin: bool,
    /// Whether the world axes are drawn (true in older files).
    #[serde(default = "shown_by_default")]
    pub show_world_axes: bool,
}

/// The value of a display switch that is on unless a file says otherwise.
fn shown_by_default() -> bool {
    true
}

/// How the camera orbits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrbitModeSetting {
    /// Free rotation in every direction (the default).
    #[default]
    Trackball,
    /// Turntable around the world X axis (X up).
    TurntableX,
    /// Turntable around the world Y axis (Y up).
    TurntableY,
    /// Turntable around the world Z axis (Z up, common in CFD).
    TurntableZ,
}

/// The world axis up the screen in the standard views and the home view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpAxisSetting {
    /// +X up.
    X,
    /// +Y up (the default).
    #[default]
    Y,
    /// +Z up.
    Z,
}

/// Which orientation gizmo the 3D view shows at the bottom of the controls side. Side views
/// always show the axes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrientationGizmoSetting {
    /// The axes (the default).
    #[default]
    Axes,
    /// The view ball: clickable axis bubbles.
    ViewBall,
}

/// Which mouse buttons navigate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavigationPresetSetting {
    /// Right drag orbits, middle drag pans, the wheel zooms (the default).
    #[default]
    Gui4BlockMesh,
    /// Middle drag orbits, `Shift` + middle pans, `Ctrl` + middle zooms.
    Blender,
    /// Left drag orbits, middle drag pans, right drag zooms.
    ParaView,
}

/// The user's viewport preferences. Every field has a default, so settings files written
/// before a field existed still load.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewportPreferences {
    /// How the camera orbits by default.
    pub orbit_mode: OrbitModeSetting,
    /// The up axis of the standard views and the home view: the axis of the last turntable
    /// the user picked (Y until then); the trackball keeps it.
    pub up_axis: UpAxisSetting,
    /// True to keep a side view (Top, Front, Right) shown alone fixed, so right drag pans;
    /// false (default) to hand it over to the 3D view, in perspective, when it is rotated.
    /// In the quad view the side views never rotate.
    pub is_orthographic_orbit_locked: bool,
    /// Animated camera transitions.
    pub has_transitions: bool,
    /// The orientation gizmo of the 3D view: the axes or the view ball. (Early settings
    /// files had a `shows_axes` switch instead; it is ignored.)
    pub orientation_gizmo: OrientationGizmoSetting,
    /// The view cube.
    pub shows_view_cube: bool,
    /// The side panel, which holds the open dialog and Relations and locks; hidden, they
    /// float as windows.
    pub shows_side_panel: bool,
    /// True to put the controls (gizmos, tools) on the right and the information (legend,
    /// notices) on the left; false (default) for the other way round.
    pub has_controls_on_right: bool,
    /// Which mouse buttons navigate.
    pub navigation: NavigationPresetSetting,
}

impl Default for ViewportPreferences {
    fn default() -> Self {
        Self {
            orbit_mode: OrbitModeSetting::default(),
            up_axis: UpAxisSetting::default(),
            is_orthographic_orbit_locked: false,
            has_transitions: true,
            orientation_gizmo: OrientationGizmoSetting::default(),
            shows_view_cube: true,
            shows_side_panel: true,
            has_controls_on_right: false,
            navigation: NavigationPresetSetting::default(),
        }
    }
}

/// Editing preferences. Fields default when missing, so settings files
/// written before a field existed still load.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditingPreferences {
    /// True to close faces and blocks automatically: a new edge that closes a loop of three
    /// or four edges makes its face, a new face that closes a shell makes its block. Off by
    /// default. (Read from `joins_automatically` too, its earlier name.)
    #[serde(alias = "joins_automatically")]
    pub closes_automatically: bool,
    /// True to merge a point dropped exactly onto another (as a `Ctrl` snap does) into the
    /// one already there. Off by default.
    pub merges_coincident_points: bool,
    /// True if a point the user typed or snapped is anchored: relations never move it.
    /// On by default.
    pub anchors_placed_points: bool,
    /// True to run the check on every change while dragging (on by default); false to run
    /// it when the drag ends.
    pub has_live_check: bool,
    /// True if a value typed in a transform tool's dialog applies when its field is left
    /// (on by default); false to keep the typed values until Apply.
    pub applies_typed_at_once: bool,
    /// Cells per direction of a new block where no neighbour decides (10 by default).
    pub default_block_cells: u32,
    /// What happens to an edit that the relations between edges do not allow.
    pub relation_conflicts: RelationConflictSetting,
    /// The largest aspect ratio an area relation may stretch a face to (100 by default).
    pub max_face_aspect_ratio: u32,
    /// The smallest corner angle, in degrees, an area relation may close a face to (10 by
    /// default).
    pub min_face_corner_angle: u32,
}

impl EditingPreferences {
    /// How far the area relations may reshape a face, as the solver takes it.
    pub fn area_limits(&self) -> mesh_model::AreaLimits {
        mesh_model::AreaLimits {
            max_aspect_ratio: f64::from(self.max_face_aspect_ratio.max(1)),
            min_corner_angle_deg: f64::from(self.min_face_corner_angle.min(89)),
        }
    }
}

impl Default for EditingPreferences {
    fn default() -> Self {
        Self {
            closes_automatically: false,
            merges_coincident_points: false,
            anchors_placed_points: true,
            has_live_check: true,
            applies_typed_at_once: true,
            default_block_cells: crate::preferences::DEFAULT_BLOCK_CELLS,
            relation_conflicts: RelationConflictSetting::default(),
            max_face_aspect_ratio: mesh_model::AreaLimits::default().max_aspect_ratio as u32,
            min_face_corner_angle: mesh_model::AreaLimits::default().min_corner_angle_deg as u32,
        }
    }
}

/// What happens to an edit that the relations between edges do not allow, when nothing
/// can give way. Relations are hard: breaking one removes it for good (undo
/// brings it back), and the notice names it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelationConflictSetting {
    /// The edit is refused and the notice says which relations stop it (the default).
    #[default]
    Refuse,
    /// Refused, unless `Alt` is held: then the relations in the way are broken.
    BreakWithKey,
    /// The relations in the way are always broken.
    AlwaysBreak,
}

impl RelationConflictSetting {
    /// Every choice, in the order the preferences list them.
    pub const ALL: [RelationConflictSetting; 3] = [
        RelationConflictSetting::Refuse,
        RelationConflictSetting::BreakWithKey,
        RelationConflictSetting::AlwaysBreak,
    ];

    /// The name shown.
    pub fn label(self) -> &'static str {
        match self {
            RelationConflictSetting::Refuse => text_src::label(labels::preferences::ARE_REFUSED),
            RelationConflictSetting::BreakWithKey => {
                text_src::label(labels::preferences::BREAK_RELATIONS_WHILE_ALT_IS)
            }
            RelationConflictSetting::AlwaysBreak => {
                text_src::label(labels::preferences::ALWAYS_BREAK_RELATIONS)
            }
        }
    }
}

/// A keymap preset: the key bindings shipped with the program, or the user's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeymapPresetSetting {
    /// The gui4blockMesh keys (the default).
    #[default]
    Gui4BlockMesh,
    /// Keys as in Blender.
    Blender,
    /// Keys as in ParaView.
    ParaView,
    /// The user's own keys: a preset with some actions bound differently.
    Custom,
}

/// The keys of one action in the custom keymap, replacing the ones its base preset gives it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomKeySetting {
    /// The action's identifier, such as `view.front`.
    pub action: String,
    /// Its keys, such as `Alt+Shift+1`; empty to leave the action without a key.
    pub keys: Vec<String>,
}

/// Which keys trigger which actions. Plain strings, so this crate does not depend on the
/// GUI toolkit; names it does not know are reported and skipped when the keymap is built.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeymapSettings {
    /// The active preset.
    pub preset: KeymapPresetSetting,
    /// The preset the custom keymap starts from (`Custom` counts as the default preset).
    pub custom_base: KeymapPresetSetting,
    /// The actions the custom keymap binds differently from its base; kept while another
    /// preset is active, so switching back restores them.
    pub custom_keys: Vec<CustomKeySetting>,
}

/// The sidecar of one project (`sidecar.ron`), written when the user saves the GUI project.
///
/// It holds what the dictionary cannot: the working model with its unexported edits (whose
/// change flags are the baseline for the changes display style), the undo history, the view
/// and the export choices. It is only valid for the dictionary it was saved against: if the
/// file on disk no longer matches `baseline_fingerprint`, the sidecar and its undo history are
/// discarded (see [`dict_status`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectRecord {
    /// File format version.
    pub format_version: u32,
    /// Absolute path of the dictionary this record belongs to.
    pub dict_path: String,
    /// Fingerprint of the dictionary when the GUI last read or wrote it. If the file on disk
    /// differs, it was changed outside the GUI.
    pub baseline_fingerprint: Option<String>,
    /// The units or scale chosen in the last export dialog.
    pub export_scaling: Option<Scaling>,
    /// Camera state.
    pub view: ViewState,
    /// The model as it was when the project was saved, including its change flags.
    /// `None` when nothing was edited (the dictionary alone describes the model).
    pub working_model: Option<BlockMeshModel>,
    /// The undo history that belongs to `working_model`.
    pub undo_history: Option<History>,
    /// The settings this project sets differently from the user.
    #[serde(default)]
    pub overrides: ProjectOverrides,
    /// The reports dismissed in this project, by their dismissal keys.
    #[serde(default)]
    pub dismissed_reports: Vec<String>,
}

impl Versioned for ProjectRecord {
    const FORMAT_VERSION: u32 = 1;
}

impl ProjectRecord {
    /// A fresh record for a dictionary path.
    pub fn new(dict_path: impl Into<String>) -> Self {
        Self {
            format_version: Self::FORMAT_VERSION,
            dict_path: dict_path.into(),
            baseline_fingerprint: None,
            export_scaling: None,
            view: ViewState::default(),
            working_model: None,
            undo_history: None,
            overrides: ProjectOverrides::default(),
            dismissed_reports: Vec::new(),
        }
    }
}

/// Per-user settings (`settings.ron`). Files may still carry fields that are no longer read
/// (`input_preset`, `shows_axes`); they are ignored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserSettings {
    /// File format version.
    pub format_version: u32,
    /// Units used for new projects before the unit preferences existed (`Scaling::None` means metres); kept
    /// so older files load, superseded by `units`.
    pub default_scaling: Scaling,
    /// Language code of the interface (`en`). Settings files written before it was renamed
    /// call it `locale`.
    #[serde(alias = "locale")]
    pub language: String,
    /// Seconds between autosaves while there are unexported changes (default 300:
    /// every 5 minutes).
    pub autosave_interval_seconds: u32,
    /// Viewport preferences; defaults when missing from an older settings file.
    #[serde(default)]
    pub viewport: ViewportPreferences,
    /// Key bindings; the default preset when missing from an older settings file.
    #[serde(default)]
    pub keymap: KeymapSettings,
    /// How many steps the undo history keeps (default 100). Each step stores commands, not
    /// a copy of the model, so a longer history costs little memory; jumping far back takes
    /// longer, one step after the other.
    #[serde(default = "default_history_limit")]
    pub history_limit: usize,
    /// Editing preferences; defaults when missing from an older settings file.
    #[serde(default)]
    pub editing: EditingPreferences,
    /// Units: display, write-back and precision.
    #[serde(default)]
    pub units: UnitPreferences,
    /// The OpenFOAM dialect.
    #[serde(default)]
    pub dialect: DialectSetting,
    /// How the program looks.
    #[serde(default)]
    pub appearance: AppearancePreferences,
}

/// The default length of the undo history.
pub const DEFAULT_HISTORY_LIMIT: usize = 100;

/// [`DEFAULT_HISTORY_LIMIT`], for settings files written before the setting existed.
fn default_history_limit() -> usize {
    DEFAULT_HISTORY_LIMIT
}

impl Versioned for UserSettings {
    const FORMAT_VERSION: u32 = 1;
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            format_version: Self::FORMAT_VERSION,
            default_scaling: Scaling::None,
            language: "en".to_string(),
            autosave_interval_seconds: 300,
            viewport: ViewportPreferences::default(),
            keymap: KeymapSettings::default(),
            history_limit: DEFAULT_HISTORY_LIMIT,
            editing: EditingPreferences::default(),
            units: UnitPreferences::default(),
            dialect: DialectSetting::default(),
            appearance: AppearancePreferences::default(),
        }
    }
}

/// One entry of the recent-projects list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentProject {
    /// Absolute path of the dictionary.
    pub dict_path: String,
    /// When it was last opened, in seconds since 1970.
    pub last_opened_unix_seconds: u64,
}

/// The most recently opened projects, newest first (`recent.ron`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentProjects {
    /// File format version.
    pub format_version: u32,
    /// Newest first, at most ten.
    pub projects: Vec<RecentProject>,
}

impl Versioned for RecentProjects {
    const FORMAT_VERSION: u32 = 1;
}

impl Default for RecentProjects {
    fn default() -> Self {
        Self {
            format_version: Self::FORMAT_VERSION,
            projects: Vec::new(),
        }
    }
}

impl RecentProjects {
    /// Moves (or adds) a project to the front and drops the oldest beyond ten.
    pub fn record_opened(&mut self, dict_path: &str, now_unix_seconds: u64) {
        self.projects.retain(|p| p.dict_path != dict_path);
        self.projects.insert(
            0,
            RecentProject {
                dict_path: dict_path.to_string(),
                last_opened_unix_seconds: now_unix_seconds,
            },
        );
        self.projects.truncate(MAX_RECENT_PROJECTS);
    }

    /// Removes a project from the list (for example when its file is gone).
    pub fn forget(&mut self, dict_path: &str) {
        self.projects.retain(|p| p.dict_path != dict_path);
    }
}

/// How the dictionary on disk compares with what the GUI last saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictStatus {
    /// The file does not exist (any more).
    Missing,
    /// No baseline is known, so nothing can be compared.
    NoBaseline,
    /// The file is exactly as the GUI last read or wrote it.
    Unchanged,
    /// The file differs: it was edited outside the GUI.
    ChangedOutside,
}

/// Compares the file's current fingerprint (`None` if absent) with the record's baseline.
pub fn dict_status(record: &ProjectRecord, current_fingerprint: Option<&str>) -> DictStatus {
    match (current_fingerprint, record.baseline_fingerprint.as_deref()) {
        (None, _) => DictStatus::Missing,
        (Some(_), None) => DictStatus::NoBaseline,
        (Some(now), Some(then)) if now == then => DictStatus::Unchanged,
        (Some(_), Some(_)) => DictStatus::ChangedOutside,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_saved_before_the_geometry_switch_shows_the_geometry() {
        let older: DisplayState =
            ron::from_str("(mode: \"surface\", show_internal_faces: true, show_divisions: false)")
                .unwrap();
        assert!(older.show_geometry);
        assert!(!older.colours_by_region);
        let hidden = DisplayState {
            show_geometry: false,
            ..older
        };
        let text = ron::to_string(&hidden).unwrap();
        assert_eq!(ron::from_str::<DisplayState>(&text).unwrap(), hidden);
    }

    #[test]
    fn settings_written_before_the_keymap_and_the_up_axis_existed_still_load() {
        let text = "(format_version: 1, default_scaling: None, input_preset: \"paraview\", \
                    locale: \"en\", autosave_interval_seconds: 300, \
                    viewport: (orbit_mode: TurntableZ))";
        let settings: UserSettings = ron::from_str(text).unwrap();
        assert_eq!(settings.viewport.orbit_mode, OrbitModeSetting::TurntableZ);
        assert_eq!(settings.viewport.up_axis, UpAxisSetting::Y);
        assert_eq!(settings.language, "en", "read from the old name `locale`");
        assert_eq!(settings.keymap, KeymapSettings::default());
    }

    #[test]
    fn the_language_is_written_under_its_new_name_and_read_under_both() {
        let old = "(format_version: 1, default_scaling: None, locale: \"de\", \
                   autosave_interval_seconds: 300)";
        let settings: UserSettings = ron::from_str(old).unwrap();
        assert_eq!(settings.language, "de");
        let text = ron::to_string(&settings).unwrap();
        assert!(
            text.contains("language:") && !text.contains("locale"),
            "{text}"
        );
        assert_eq!(ron::from_str::<UserSettings>(&text).unwrap(), settings);
    }

    #[test]
    fn the_keymap_examples_of_the_readme_load() {
        let settings = |keymap: &str| {
            let text = format!(
                "(format_version: 1, default_scaling: None, input_preset: \"paraview\", \
                 locale: \"en\", autosave_interval_seconds: 300, keymap: {keymap})"
            );
            ron::from_str::<UserSettings>(&text).unwrap().keymap
        };
        assert_eq!(
            settings("(preset: Blender)").preset,
            KeymapPresetSetting::Blender
        );
        let custom = settings(
            "(preset: Custom, custom_base: Blender, custom_keys: [(action: \"view.front\", \
             keys: [\"Alt+Shift+F\"])])",
        );
        assert_eq!(custom.custom_base, KeymapPresetSetting::Blender);
        assert_eq!(custom.custom_keys[0].keys, ["Alt+Shift+F"]);
    }

    #[test]
    fn a_settings_file_with_the_old_axes_switch_still_loads() {
        let text = "(format_version: 1, default_scaling: None, input_preset: \"paraview\", \
                    locale: \"en\", autosave_interval_seconds: 300, \
                    viewport: (shows_axes: false, has_controls_on_right: true))";
        let settings: UserSettings = ron::from_str(text).unwrap();
        assert!(settings.viewport.has_controls_on_right);
        assert_eq!(
            settings.viewport.orientation_gizmo,
            OrientationGizmoSetting::Axes
        );
    }

    #[test]
    fn a_custom_keymap_round_trips() {
        let settings = UserSettings {
            keymap: KeymapSettings {
                preset: KeymapPresetSetting::Custom,
                custom_base: KeymapPresetSetting::Blender,
                custom_keys: vec![CustomKeySetting {
                    action: "view.front".into(),
                    keys: vec!["Alt+Shift+1".into(), "Ctrl+F".into()],
                }],
            },
            ..UserSettings::default()
        };
        let text = ron::to_string(&settings).unwrap();
        assert_eq!(ron::from_str::<UserSettings>(&text).unwrap(), settings);
    }
}
