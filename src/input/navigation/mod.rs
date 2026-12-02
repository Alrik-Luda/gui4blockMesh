//! Mouse navigation presets: which buttons orbit, pan, zoom and roll (three
//! presets).
//!
//! A preset maps a held button with the modifiers held to a [`NavigationGesture`], says which
//! modifier makes moves fine and what the wheel does. The left button belongs to the active
//! tool; only the ParaView-like preset orbits with it, and only while the select tool is
//! active, whose clicks still select. Each preset comes with the keymap of the same name.

use project_storage::NavigationPresetSetting;

use crate::input::keymap::KeymapPreset;
use text_src::labels;

/// A mouse navigation preset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NavigationPreset {
    /// Right drag orbits (around the model point under the cursor, if any), middle drag pans,
    /// the wheel zooms toward the cursor; `Shift` makes orbiting and panning fine and turns
    /// the wheel into flying along the view. The left button is left to the active tool.
    #[default]
    Gui4BlockMesh,
    /// As in Blender: middle drag orbits, `Shift` + middle drag pans, `Ctrl` + middle drag
    /// zooms, the wheel zooms toward the cursor. No fine modifier.
    Blender,
    /// As in ParaView: left drag orbits (with the select tool; other tools keep the left
    /// button), `Shift` + left drag rolls, `Ctrl` + left drag zooms, middle drag pans, right
    /// drag zooms, the wheel zooms toward the cursor. No fine modifier.
    ParaView,
}

/// What a drag with a mouse button does to the camera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationGesture {
    /// Turn the camera around the pivot (pans where orbiting is locked).
    Orbit,
    /// Move the camera in the view plane.
    Pan,
    /// Move toward or away from the target: dragging up zooms in.
    Zoom,
    /// Turn the view about its viewing direction.
    Roll,
}

/// The modifiers that tell gestures apart: `Shift`, `Ctrl` (`Cmd` on macOS) and `Alt`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldModifiers {
    /// `Shift`.
    pub is_shift: bool,
    /// `Ctrl` or `Cmd`.
    pub is_command: bool,
    /// `Alt`.
    pub is_alt: bool,
}

impl HeldModifiers {
    /// The modifiers of an egui frame.
    pub fn of(modifiers: egui::Modifiers) -> Self {
        Self {
            is_shift: modifiers.shift,
            is_command: modifiers.command,
            is_alt: modifiers.alt,
        }
    }
}

impl NavigationPreset {
    /// Every preset, in the order the preferences list them.
    pub const ALL: [NavigationPreset; 3] = [
        NavigationPreset::Gui4BlockMesh,
        NavigationPreset::Blender,
        NavigationPreset::ParaView,
    ];

    /// The name shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            NavigationPreset::Gui4BlockMesh => text_src::label(labels::navigation::GUI4BLOCKMESH),
            NavigationPreset::Blender => text_src::label(labels::navigation::BLENDER_LIKE),
            NavigationPreset::ParaView => text_src::label(labels::navigation::PARAVIEW_LIKE),
        }
    }

    /// One line on what the buttons do, for the preferences.
    pub fn summary(self) -> &'static str {
        match self {
            NavigationPreset::Gui4BlockMesh => {
                text_src::label(labels::navigation::RIGHT_DRAG_ORBITS_MIDDLE_DRAG)
            }
            NavigationPreset::Blender => {
                text_src::label(labels::navigation::MIDDLE_DRAG_ORBITS_SHIFT_MIDDLE)
            }
            NavigationPreset::ParaView => {
                text_src::label(labels::navigation::LEFT_DRAG_ORBITS_SELECT_TOOL)
            }
        }
    }

    /// The keymap that goes with it.
    pub fn matching_keymap(self) -> KeymapPreset {
        match self {
            NavigationPreset::Gui4BlockMesh => KeymapPreset::Gui4BlockMesh,
            NavigationPreset::Blender => KeymapPreset::Blender,
            NavigationPreset::ParaView => KeymapPreset::ParaView,
        }
    }

    /// The preset for a stored setting.
    pub fn from_setting(setting: NavigationPresetSetting) -> Self {
        match setting {
            NavigationPresetSetting::Gui4BlockMesh => NavigationPreset::Gui4BlockMesh,
            NavigationPresetSetting::Blender => NavigationPreset::Blender,
            NavigationPresetSetting::ParaView => NavigationPreset::ParaView,
        }
    }

    /// The stored setting for the preset.
    pub fn to_setting(self) -> NavigationPresetSetting {
        match self {
            NavigationPreset::Gui4BlockMesh => NavigationPresetSetting::Gui4BlockMesh,
            NavigationPreset::Blender => NavigationPresetSetting::Blender,
            NavigationPreset::ParaView => NavigationPresetSetting::ParaView,
        }
    }

    /// True if the preset may navigate with the left button (while the select tool is
    /// active).
    pub fn uses_primary_button(self) -> bool {
        self == NavigationPreset::ParaView
    }

    /// The gesture of a drag with `button` while `held` are down, if it navigates.
    pub fn gesture(
        self,
        button: egui::PointerButton,
        held: HeldModifiers,
    ) -> Option<NavigationGesture> {
        use egui::PointerButton::{Middle, Primary, Secondary};
        match (self, button) {
            (NavigationPreset::Gui4BlockMesh, Secondary) => Some(NavigationGesture::Orbit),
            (NavigationPreset::Gui4BlockMesh, Middle) => Some(NavigationGesture::Pan),
            (NavigationPreset::Blender, Middle) if held.is_shift => Some(NavigationGesture::Pan),
            (NavigationPreset::Blender, Middle) if held.is_command => Some(NavigationGesture::Zoom),
            (NavigationPreset::Blender, Middle) => Some(NavigationGesture::Orbit),
            (NavigationPreset::ParaView, Primary) if held.is_shift => Some(NavigationGesture::Roll),
            (NavigationPreset::ParaView, Primary) if held.is_command => {
                Some(NavigationGesture::Zoom)
            }
            (NavigationPreset::ParaView, Primary) => Some(NavigationGesture::Orbit),
            (NavigationPreset::ParaView, Middle) => Some(NavigationGesture::Pan),
            (NavigationPreset::ParaView, Secondary) => Some(NavigationGesture::Zoom),
            _ => None,
        }
    }

    /// True if `held` makes orbiting and panning fine (and the wheel fly).
    pub fn is_fine(self, held: HeldModifiers) -> bool {
        self == NavigationPreset::Gui4BlockMesh && held.is_shift
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::PointerButton::{Middle, Primary, Secondary};

    const NONE: HeldModifiers = HeldModifiers {
        is_shift: false,
        is_command: false,
        is_alt: false,
    };
    const SHIFT: HeldModifiers = HeldModifiers {
        is_shift: true,
        ..NONE
    };
    const COMMAND: HeldModifiers = HeldModifiers {
        is_command: true,
        ..NONE
    };

    #[test]
    fn each_preset_maps_its_buttons() {
        use NavigationGesture::{Orbit, Pan, Roll, Zoom};
        let gui = NavigationPreset::Gui4BlockMesh;
        assert_eq!(gui.gesture(Secondary, NONE), Some(Orbit));
        assert_eq!(
            gui.gesture(Secondary, SHIFT),
            Some(Orbit),
            "Shift is fine, not other"
        );
        assert_eq!(gui.gesture(Middle, NONE), Some(Pan));
        assert_eq!(
            gui.gesture(Primary, NONE),
            None,
            "the left button is the tool's"
        );
        assert!(gui.is_fine(SHIFT));

        let blender = NavigationPreset::Blender;
        assert_eq!(blender.gesture(Middle, NONE), Some(Orbit));
        assert_eq!(blender.gesture(Middle, SHIFT), Some(Pan));
        assert_eq!(blender.gesture(Middle, COMMAND), Some(Zoom));
        assert_eq!(blender.gesture(Secondary, NONE), None);
        assert!(!blender.is_fine(SHIFT));

        let paraview = NavigationPreset::ParaView;
        assert_eq!(paraview.gesture(Primary, NONE), Some(Orbit));
        assert_eq!(paraview.gesture(Primary, SHIFT), Some(Roll));
        assert_eq!(paraview.gesture(Primary, COMMAND), Some(Zoom));
        assert_eq!(paraview.gesture(Middle, NONE), Some(Pan));
        assert_eq!(paraview.gesture(Secondary, NONE), Some(Zoom));
        assert!(paraview.uses_primary_button() && !gui.uses_primary_button());
    }

    #[test]
    fn presets_round_trip_through_the_settings_and_name_their_keymap() {
        for preset in NavigationPreset::ALL {
            assert_eq!(NavigationPreset::from_setting(preset.to_setting()), preset);
        }
        assert_eq!(
            NavigationPreset::Blender.matching_keymap(),
            KeymapPreset::Blender
        );
    }
}
