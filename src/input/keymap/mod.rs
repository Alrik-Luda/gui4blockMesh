//! The keymap: which keys trigger which actions.
//!
//! A keymap is one of four presets: the gui4blockMesh keys (the default), Blender's,
//! ParaView's, or the user's own. The custom keymap starts from one of the shipped presets
//! and keeps only the actions the user binds differently, so later changes to that preset
//! still reach every other action. The keymap only decides keys: the actions, the menus and
//! their order are the same in every preset, and the menus show the active preset's keys.
//!
//! Keys are matched by their meaning (`Ctrl+Z` is the key labelled Z on any layout), except
//! digits, which are matched by their place on the number row: `Alt+Shift+1` is the key
//! labelled 1 with `Alt` and `Shift`, whatever character `Shift` turns it into on the layout.
//!
//! The Keys tab of the Preferences window edits the keymap through [`Keymap::rebind`] and
//! shows [`Keymap::clashes`].

mod built_in;

use diagnostics::{Report, ReportSource, Severity};
use project_storage::{CustomKeySetting, KeymapPresetSetting, KeymapSettings};

use crate::input::shortcuts::{InputAction, MENU_ENTRIES};
use text_src::{Message, labels, report};

pub use built_in::{BLENDER_CHANGES, GUI4BLOCKMESH_KEYS, PARAVIEW_CHANGES, PresetRow};

/// A key with the modifiers it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyChord {
    /// The key.
    pub key: egui::Key,
    /// The modifiers that must be held. `command` stands for `Ctrl`, or `Cmd` on macOS.
    pub modifiers: egui::Modifiers,
}

/// True for the keys of the number row, which are matched by their place on the keyboard.
fn is_digit_key(key: egui::Key) -> bool {
    use egui::Key::{Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9};
    matches!(
        key,
        Num0 | Num1 | Num2 | Num3 | Num4 | Num5 | Num6 | Num7 | Num8 | Num9
    )
}

impl KeyChord {
    /// A key with modifiers.
    pub const fn new(modifiers: egui::Modifiers, key: egui::Key) -> Self {
        Self { key, modifiers }
    }

    /// True if a pressed key with `pressed_modifiers` triggers this chord. `logical_key` is
    /// what the key means on the layout, `physical_key` its place on the keyboard.
    ///
    /// Digits match by place and need exactly the chord's modifiers (`Alt+1` does not fire
    /// for `Alt+Shift+1`). Other keys match by meaning and ignore an extra `Shift` or `Alt`,
    /// which some layouts need to type them (`+` is `Shift+=` on a US keyboard); that is why
    /// [`Keymap::take_pressed_actions`] tries chords with more modifiers first.
    pub fn matches(
        &self,
        logical_key: egui::Key,
        physical_key: Option<egui::Key>,
        pressed_modifiers: egui::Modifiers,
    ) -> bool {
        if is_digit_key(self.key) {
            (logical_key == self.key || physical_key == Some(self.key))
                && pressed_modifiers.matches_exact(self.modifiers)
        } else {
            logical_key == self.key && pressed_modifiers.matches_logically(self.modifiers)
        }
    }

    /// How many modifiers the chord needs; chords needing more are tried first.
    fn specificity(&self) -> u8 {
        u8::from(self.modifiers.shift)
            + u8::from(self.modifiers.alt)
            + u8::from(self.modifiers.command || self.modifiers.ctrl)
    }

    /// True if the chord still works while a text field has the keyboard: only chords with
    /// `Ctrl` (`Cmd` on macOS) do, so typing `f` in a file name does not fit the view.
    fn works_while_typing(&self) -> bool {
        self.modifiers.command || self.modifiers.ctrl
    }

    /// The chord as the settings file stores it: `Ctrl+Alt+Shift+` and the key's name, such
    /// as `Alt+Shift+1` or `Ctrl+O`. `Ctrl` means `Cmd` on macOS.
    pub fn to_text(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if self.modifiers.command || self.modifiers.ctrl || self.modifiers.mac_cmd {
            parts.push("Ctrl");
        }
        if self.modifiers.alt {
            parts.push("Alt");
        }
        if self.modifiers.shift {
            parts.push("Shift");
        }
        parts.push(self.key.name());
        parts.join("+")
    }

    /// The chord as the program shows it on this computer: [`Self::to_text`], but `Cmd` and
    /// `Option` for `Ctrl` and `Alt` on macOS, as Mac keyboards name them. The files and the
    /// generated docs keep [`Self::to_text`], so they read the same on every computer.
    pub fn display_text(&self) -> String {
        self.text_for(cfg!(target_os = "macos"))
    }

    /// [`Self::display_text`] for a Mac (`is_mac`) or any other computer.
    fn text_for(&self, is_mac: bool) -> String {
        let text = self.to_text();
        if !is_mac {
            return text;
        }
        text.split('+')
            .map(|part| match part {
                "Ctrl" => "Cmd",
                "Alt" => "Option",
                other => other,
            })
            .collect::<Vec<_>>()
            .join("+")
    }

    /// Reads a chord written by [`Self::to_text`]; modifier names ignore case and may come in
    /// any order (`Cmd` and `Command` mean `Ctrl`, `Option` means `Alt`). `None` if a part
    /// is not a known modifier or key.
    pub fn parse(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let (key_name, modifier_names) = parts.split_last()?;
        let key = egui::Key::from_name(key_name)?;
        let mut modifiers = egui::Modifiers::NONE;
        for name in modifier_names {
            match name.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmd" | "command" => {
                    modifiers = modifiers.plus(egui::Modifiers::COMMAND);
                }
                "alt" | "option" => modifiers = modifiers.plus(egui::Modifiers::ALT),
                "shift" => modifiers = modifiers.plus(egui::Modifiers::SHIFT),
                _ => return None,
            }
        }
        Some(Self { key, modifiers })
    }
}

/// A keymap preset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeymapPreset {
    /// The keys gui4blockMesh ships with.
    #[default]
    Gui4BlockMesh,
    /// Keys as in Blender, for users who know it.
    Blender,
    /// Keys as in ParaView, for users who know it.
    ParaView,
    /// The user's own keys: a shipped preset with some actions bound differently.
    Custom,
}

impl KeymapPreset {
    /// Every preset, in the order a preferences window would list them.
    pub const ALL: [KeymapPreset; 4] = [
        KeymapPreset::Gui4BlockMesh,
        KeymapPreset::Blender,
        KeymapPreset::ParaView,
        KeymapPreset::Custom,
    ];

    /// The name shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            KeymapPreset::Gui4BlockMesh => text_src::label(labels::keys::GUI4BLOCKMESH),
            KeymapPreset::Blender => text_src::label(labels::keys::BLENDER),
            KeymapPreset::ParaView => text_src::label(labels::keys::PARAVIEW),
            KeymapPreset::Custom => text_src::label(labels::keys::CUSTOM),
        }
    }

    /// The actions this preset binds differently from the gui4blockMesh keys (none for the
    /// custom preset, whose changes the user makes).
    fn changes(self) -> &'static [PresetRow] {
        match self {
            KeymapPreset::Blender => BLENDER_CHANGES,
            KeymapPreset::ParaView => PARAVIEW_CHANGES,
            KeymapPreset::Gui4BlockMesh | KeymapPreset::Custom => &[],
        }
    }

    /// The preset for a stored setting.
    fn from_setting(setting: KeymapPresetSetting) -> Self {
        match setting {
            KeymapPresetSetting::Gui4BlockMesh => KeymapPreset::Gui4BlockMesh,
            KeymapPresetSetting::Blender => KeymapPreset::Blender,
            KeymapPresetSetting::ParaView => KeymapPreset::ParaView,
            KeymapPresetSetting::Custom => KeymapPreset::Custom,
        }
    }

    /// The stored setting for the preset.
    fn to_setting(self) -> KeymapPresetSetting {
        match self {
            KeymapPreset::Gui4BlockMesh => KeymapPresetSetting::Gui4BlockMesh,
            KeymapPreset::Blender => KeymapPresetSetting::Blender,
            KeymapPreset::ParaView => KeymapPresetSetting::ParaView,
            KeymapPreset::Custom => KeymapPresetSetting::Custom,
        }
    }
}

/// One key bound to more than one action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyClash {
    /// The key.
    pub chord: KeyChord,
    /// The actions it is bound to, in menu order; the first one wins.
    pub actions: Vec<InputAction>,
}

/// The active key bindings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymap {
    /// The active preset.
    preset: KeymapPreset,
    /// The shipped preset the custom keymap starts from (never [`KeymapPreset::Custom`]).
    custom_base: KeymapPreset,
    /// The actions the custom keymap binds differently from its base, with their keys; kept
    /// while another preset is active.
    custom_keys: Vec<(InputAction, Vec<KeyChord>)>,
    /// Every action's keys in the active preset, in menu order (an action may have several).
    bindings: Vec<(InputAction, KeyChord)>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self::new(KeymapPreset::default(), KeymapPreset::default(), Vec::new())
    }
}

impl Keymap {
    /// The keymap of `preset`; `custom_base` and `custom_keys` describe the custom keymap,
    /// used when `preset` is [`KeymapPreset::Custom`] and kept otherwise.
    pub fn new(
        preset: KeymapPreset,
        custom_base: KeymapPreset,
        custom_keys: Vec<(InputAction, Vec<KeyChord>)>,
    ) -> Self {
        let custom_base = if custom_base == KeymapPreset::Custom {
            KeymapPreset::default()
        } else {
            custom_base
        };
        let mut keymap = Self {
            preset,
            custom_base,
            custom_keys,
            bindings: Vec::new(),
        };
        keymap.resolve();
        keymap
    }

    /// The keymap the settings describe, with a warning for every action or key name it does
    /// not know (those are skipped) and every key bound twice.
    pub fn from_settings(settings: &KeymapSettings) -> (Self, Vec<Report>) {
        let mut problems = Vec::new();
        let mut custom_keys = Vec::new();
        for entry in &settings.custom_keys {
            let Some(action) = InputAction::from_id(&entry.action) else {
                problems.push(
                    Message::new(report::keys::UNKNOWN_ACTION)
                        .with("action", format!("{:?}", entry.action)),
                );
                continue;
            };
            let mut chords = Vec::new();
            for text in &entry.keys {
                match KeyChord::parse(text) {
                    Some(chord) => chords.push(chord),
                    None => problems.push(
                        Message::new(report::keys::UNKNOWN_KEY)
                            .with("action", format!("{:?}", entry.action))
                            .with("key", format!("{:?}", text)),
                    ),
                }
            }
            custom_keys.push((action, chords));
        }
        let keymap = Self::new(
            KeymapPreset::from_setting(settings.preset),
            KeymapPreset::from_setting(settings.custom_base),
            custom_keys,
        );
        for clash in keymap.clashes() {
            let names: Vec<String> = clash
                .actions
                .iter()
                .map(|a| format!("\"{}\"", a.menu_item()))
                .collect();
            problems.push(
                Message::new(report::keys::KEY_CLASH)
                    .with("key", clash.chord.display_text())
                    .with_text(
                        "actions",
                        text_src::joined_names(&names, report::common::LIST_AND)
                            .expect("not empty"),
                    )
                    .with("action", &names[0]),
            );
        }
        let reports = problems
            .into_iter()
            .map(|message| Report::new(Severity::Warning, ReportSource::Program, message))
            .collect();
        (keymap, reports)
    }

    /// The settings that describe this keymap.
    pub fn to_settings(&self) -> KeymapSettings {
        KeymapSettings {
            preset: self.preset.to_setting(),
            custom_base: self.custom_base.to_setting(),
            custom_keys: self
                .custom_keys
                .iter()
                .map(|(action, chords)| CustomKeySetting {
                    action: action.id().to_string(),
                    keys: chords.iter().map(KeyChord::to_text).collect(),
                })
                .collect(),
        }
    }

    /// The active preset.
    pub fn preset(&self) -> KeymapPreset {
        self.preset
    }

    /// The shipped preset the custom keymap starts from.
    pub fn custom_base(&self) -> KeymapPreset {
        self.custom_base
    }

    /// The actions the custom keymap binds differently from its base, with their keys.
    pub fn custom_keys(&self) -> &[(InputAction, Vec<KeyChord>)] {
        &self.custom_keys
    }

    /// Makes `preset` the active one; the custom keys are kept for switching back.
    pub fn set_preset(&mut self, preset: KeymapPreset) {
        self.preset = preset;
        self.resolve();
    }

    /// Makes `base` the preset the custom keymap starts from, keeping the user's changes.
    /// [`KeymapPreset::Custom`] counts as the default preset.
    pub fn set_custom_base(&mut self, base: KeymapPreset) {
        self.custom_base = if base == KeymapPreset::Custom {
            KeymapPreset::default()
        } else {
            base
        };
        self.custom_keys
            .retain(|(action, chords)| *chords != keys_in_preset(self.custom_base, *action));
        self.resolve();
    }

    /// Gives `action` the keys `chords` in the custom keymap (none leaves it without a key).
    /// Keys equal to the base preset's are not stored as a change.
    pub fn set_custom_keys(&mut self, action: InputAction, chords: Vec<KeyChord>) {
        self.custom_keys.retain(|(a, _)| *a != action);
        if chords != keys_in_preset(self.custom_base, action) {
            self.custom_keys.push((action, chords));
        }
        self.resolve();
    }

    /// Gives `action` its base preset's keys again in the custom keymap.
    pub fn reset_custom_keys(&mut self, action: InputAction) {
        self.custom_keys.retain(|(a, _)| *a != action);
        self.resolve();
    }

    /// Gives every action its base preset's keys again in the custom keymap.
    pub fn reset_all_custom_keys(&mut self) {
        self.custom_keys.clear();
        self.resolve();
    }

    /// True if the custom keymap binds `action` differently from its base preset.
    pub fn is_custom_changed(&self, action: InputAction) -> bool {
        self.custom_keys.iter().any(|(a, _)| *a == action)
    }

    /// Gives `action` the keys `chords` for the user: in the custom keymap, which takes over
    /// from a shipped preset (as its base) if one is active, so the change keeps every other
    /// key as it was.
    pub fn rebind(&mut self, action: InputAction, chords: Vec<KeyChord>) {
        if self.preset != KeymapPreset::Custom {
            let base = self.preset;
            self.custom_keys.clear();
            self.custom_base = base;
            self.preset = KeymapPreset::Custom;
        }
        self.set_custom_keys(action, chords);
    }

    /// The keys of `action` in the active preset; the first is the one the menus show.
    pub fn keys_of(&self, action: InputAction) -> impl Iterator<Item = KeyChord> + '_ {
        self.bindings
            .iter()
            .filter(move |(a, _)| *a == action)
            .map(|(_, chord)| *chord)
    }

    /// The key the menus show for `action`, if it has one.
    pub fn primary_key(&self, action: InputAction) -> Option<KeyChord> {
        self.keys_of(action).next()
    }

    /// The key of `action` for display (`Ctrl+O`, `Cmd+O` on macOS); empty without one.
    pub fn key_text(&self, ctx: &egui::Context, action: InputAction) -> String {
        self.primary_key(action).map_or_else(String::new, |chord| {
            ctx.format_shortcut(&egui::KeyboardShortcut::new(chord.modifiers, chord.key))
        })
    }

    /// The keys bound to more than one action in the active preset.
    pub fn clashes(&self) -> Vec<KeyClash> {
        let mut clashes: Vec<KeyClash> = Vec::new();
        for (action, chord) in &self.bindings {
            match clashes.iter_mut().find(|c| {
                c.chord == *chord
                    && c.actions
                        .iter()
                        .any(|a| a.key_scope().overlaps(action.key_scope()))
            }) {
                Some(clash) if !clash.actions.contains(action) => clash.actions.push(*action),
                Some(_) => {}
                None => clashes.push(KeyClash {
                    chord: *chord,
                    actions: vec![*action],
                }),
            }
        }
        clashes.retain(|c| c.actions.len() > 1);
        clashes
    }

    /// Takes this frame's key presses that trigger an action out of the input and returns
    /// those actions, in the order the keys were pressed: for a key bound in several scopes
    /// the first, see [`Keymap::take_pressed_keys`].
    pub fn take_pressed_actions(&self, ctx: &egui::Context) -> Vec<InputAction> {
        self.take_pressed_keys(ctx)
            .into_iter()
            .filter_map(|actions| actions.first().copied())
            .collect()
    }

    /// Takes this frame's key presses that trigger an action out of the input and returns,
    /// for each press in order, the actions of its chord: one, or several for a key bound in
    /// different scopes (the caller picks the one that applies). While a text field has the
    /// keyboard only chords with `Ctrl` count. Chords needing more modifiers are tried first.
    pub fn take_pressed_keys(&self, ctx: &egui::Context) -> Vec<Vec<InputAction>> {
        let is_typing = ctx.egui_wants_keyboard_input();
        let mut candidates: Vec<&(InputAction, KeyChord)> = self
            .bindings
            .iter()
            .filter(|(_, chord)| !is_typing || chord.works_while_typing())
            .collect();
        candidates.sort_by_key(|(_, chord)| std::cmp::Reverse(chord.specificity()));
        ctx.input_mut(|input| {
            let mut presses = Vec::new();
            input.events.retain(|event| {
                let egui::Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                else {
                    return true;
                };
                let Some((_, first)) = candidates
                    .iter()
                    .find(|(_, chord)| chord.matches(*key, *physical_key, *modifiers))
                else {
                    return true;
                };
                let actions: Vec<InputAction> = candidates
                    .iter()
                    .filter(|(_, chord)| chord == first)
                    .map(|(action, _)| *action)
                    .collect();
                presses.push(actions);
                false
            });
            presses
        })
    }

    /// Rebuilds the bindings of the active preset.
    fn resolve(&mut self) {
        self.bindings = MENU_ENTRIES
            .iter()
            .flat_map(|entry| {
                self.keys_in_active(entry.action)
                    .into_iter()
                    .map(move |chord| (entry.action, chord))
            })
            .collect();
    }

    /// The keys of `action` in the active preset.
    fn keys_in_active(&self, action: InputAction) -> Vec<KeyChord> {
        if self.preset == KeymapPreset::Custom
            && let Some((_, chords)) = self.custom_keys.iter().find(|(a, _)| *a == action)
        {
            return chords.clone();
        }
        let preset = if self.preset == KeymapPreset::Custom {
            self.custom_base
        } else {
            self.preset
        };
        keys_in_preset(preset, action)
    }
}

/// The keys of `action` in a shipped preset: its own change if it has one, else the
/// gui4blockMesh keys.
fn keys_in_preset(preset: KeymapPreset, action: InputAction) -> Vec<KeyChord> {
    preset
        .changes()
        .iter()
        .chain(GUI4BLOCKMESH_KEYS)
        .find(|(a, _)| *a == action)
        .map_or_else(Vec::new, |(_, chords)| chords.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::camera::StandardView;

    const ALT: egui::Modifiers = egui::Modifiers::ALT;
    const ALT_SHIFT: egui::Modifiers = egui::Modifiers::ALT.plus(egui::Modifiers::SHIFT);

    /// The actions a keymap fires for `events` in one frame.
    fn actions_for(keymap: &Keymap, events: Vec<egui::Event>) -> Vec<InputAction> {
        let ctx = egui::Context::default();
        let mut actions = Vec::new();
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| actions = keymap.take_pressed_actions(ui.ctx()));
        output.textures_delta.clear();
        actions
    }

    /// A key press as egui reports it.
    fn press(
        key: egui::Key,
        physical_key: Option<egui::Key>,
        modifiers: egui::Modifiers,
    ) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn rebinding_a_shipped_preset_starts_a_custom_keymap_from_it() {
        let mut keymap = Keymap::default();
        keymap.set_preset(KeymapPreset::Blender);
        let fit = keymap.primary_key(InputAction::FitView);
        let chord = KeyChord::new(egui::Modifiers::NONE, egui::Key::F12);
        keymap.rebind(InputAction::ShowHistory, vec![chord]);
        assert_eq!(keymap.preset(), KeymapPreset::Custom);
        assert_eq!(keymap.custom_base(), KeymapPreset::Blender);
        assert_eq!(keymap.primary_key(InputAction::ShowHistory), Some(chord));
        assert_eq!(
            keymap.primary_key(InputAction::FitView),
            fit,
            "the rest stays"
        );
        assert!(keymap.is_custom_changed(InputAction::ShowHistory));
        keymap.rebind(
            InputAction::FitAll,
            keymap.keys_of(InputAction::FitView).collect(),
        );
        assert!(!keymap.clashes().is_empty(), "the clash shows at once");
        keymap.reset_all_custom_keys();
        assert!(keymap.clashes().is_empty());
        assert_eq!(keymap.primary_key(InputAction::ShowHistory), None);
    }

    #[test]
    fn every_action_has_a_row_in_the_default_preset() {
        for entry in MENU_ENTRIES {
            assert!(
                GUI4BLOCKMESH_KEYS.iter().any(|(a, _)| *a == entry.action),
                "{:?}",
                entry.action
            );
        }
    }

    #[test]
    fn no_shipped_preset_binds_a_key_twice() {
        for preset in [
            KeymapPreset::Gui4BlockMesh,
            KeymapPreset::Blender,
            KeymapPreset::ParaView,
        ] {
            let keymap = Keymap::new(preset, preset, Vec::new());
            assert_eq!(keymap.clashes(), [], "{preset:?}");
        }
    }

    #[test]
    fn the_views_sit_side_by_side_with_shift_for_the_opposite_side() {
        let keymap = Keymap::default();
        let key = |view| keymap.primary_key(InputAction::SetStandardView(view));
        assert_eq!(
            key(StandardView::Front),
            Some(KeyChord::new(ALT, egui::Key::Num1))
        );
        assert_eq!(
            key(StandardView::Right),
            Some(KeyChord::new(ALT, egui::Key::Num2))
        );
        assert_eq!(
            key(StandardView::Top),
            Some(KeyChord::new(ALT, egui::Key::Num3))
        );
        assert_eq!(
            key(StandardView::Bottom),
            Some(KeyChord::new(ALT_SHIFT, egui::Key::Num3))
        );
        let blender = Keymap::new(KeymapPreset::Blender, KeymapPreset::Blender, Vec::new());
        assert_eq!(
            blender.primary_key(InputAction::SetStandardView(StandardView::Top)),
            Some(KeyChord::new(ALT, egui::Key::Num7))
        );
        assert_eq!(
            blender.primary_key(InputAction::ToggleRotationLock),
            keymap.primary_key(InputAction::ToggleRotationLock),
            "what Blender does not change comes from the default"
        );
    }

    #[test]
    fn a_shifted_digit_reaches_its_view_whatever_character_the_layout_gives_it() {
        let keymap = Keymap::default();
        let actions = actions_for(
            &keymap,
            vec![
                // US layout: Shift+1 types "!".
                press(egui::Key::Exclamationmark, Some(egui::Key::Num1), ALT_SHIFT),
                press(egui::Key::Num2, Some(egui::Key::Num2), ALT),
                press(egui::Key::F, None, egui::Modifiers::SHIFT),
            ],
        );
        assert_eq!(
            actions,
            [
                InputAction::SetStandardView(StandardView::Back),
                InputAction::SetStandardView(StandardView::Right),
                InputAction::FitAll,
            ]
        );
    }

    #[test]
    fn a_digit_needs_exactly_its_modifiers() {
        let keymap = Keymap::default();
        let actions = actions_for(
            &keymap,
            vec![press(
                egui::Key::Num1,
                Some(egui::Key::Num1),
                egui::Modifiers::NONE,
            )],
        );
        assert_eq!(
            actions,
            [InputAction::SetSelectionFilter(
                crate::selection::SelectionFilter::Only(crate::selection::ElementKind::Point)
            )],
            "plain 1 is the point filter"
        );
        let actions = actions_for(
            &keymap,
            vec![press(
                egui::Key::Exclamationmark,
                Some(egui::Key::Num1),
                egui::Modifiers::SHIFT,
            )],
        );
        assert_eq!(
            actions,
            [],
            "Shift+1 is not bound, and not the point filter"
        );
    }

    #[test]
    fn the_custom_keymap_keeps_only_its_changes_and_follows_its_base() {
        let mut keymap = Keymap::default();
        let front = InputAction::SetStandardView(StandardView::Front);
        let new_key = KeyChord::new(egui::Modifiers::NONE, egui::Key::Num8);
        keymap.set_custom_keys(front, vec![new_key]);
        assert_eq!(
            keymap.primary_key(front),
            Some(KeyChord::new(ALT, egui::Key::Num1)),
            "changes apply only while the custom preset is active"
        );
        keymap.set_preset(KeymapPreset::Custom);
        assert_eq!(keymap.primary_key(front), Some(new_key));
        keymap.set_custom_keys(
            InputAction::FitAll,
            vec![KeyChord::new(egui::Modifiers::SHIFT, egui::Key::F)],
        );
        assert_eq!(
            keymap.custom_keys().len(),
            1,
            "a key equal to the base is no change"
        );
        keymap.set_custom_base(KeymapPreset::Blender);
        assert_eq!(
            keymap.primary_key(InputAction::ToggleProjection),
            Some(KeyChord::new(ALT, egui::Key::Num5)),
            "the rest comes from the base"
        );
        assert_eq!(keymap.primary_key(front), Some(new_key));
        keymap.reset_custom_keys(front);
        assert_eq!(
            keymap.primary_key(front),
            Some(KeyChord::new(ALT, egui::Key::Num1))
        );
    }

    #[test]
    fn a_custom_keymap_survives_the_settings_file_and_reports_what_it_cannot_read() {
        let mut keymap = Keymap::new(KeymapPreset::Custom, KeymapPreset::ParaView, Vec::new());
        keymap.set_custom_keys(InputAction::ToggleDivisions, Vec::new());
        keymap.set_custom_keys(
            InputAction::FitView,
            vec![KeyChord::new(egui::Modifiers::COMMAND, egui::Key::Plus)],
        );
        let settings = keymap.to_settings();
        let (again, problems) = Keymap::from_settings(&settings);
        assert_eq!(again, keymap);
        assert_eq!(problems, []);
        assert_eq!(again.primary_key(InputAction::ToggleDivisions), None);

        let mut damaged = settings.clone();
        damaged.custom_keys.push(CustomKeySetting {
            action: "view.teleport".into(),
            keys: vec!["Ctrl+T".into()],
        });
        damaged.custom_keys.push(CustomKeySetting {
            action: "view.top".into(),
            keys: vec!["Hyper+T".into(), "O".into()],
        });
        let (keymap, problems) = Keymap::from_settings(&damaged);
        assert_eq!(
            problems.len(),
            3,
            "unknown action, unknown key, O bound twice"
        );
        assert_eq!(
            keymap.primary_key(InputAction::SetStandardView(StandardView::Top)),
            Some(KeyChord::new(egui::Modifiers::NONE, egui::Key::O)),
            "of two actions on one key the earlier in the menus wins"
        );
        assert_eq!(keymap.clashes().len(), 1);
    }

    #[test]
    fn a_mac_shows_cmd_and_option_and_reads_them_back() {
        let chord = KeyChord::parse("Ctrl+Alt+Shift+O").unwrap();
        assert_eq!(chord.text_for(true), "Cmd+Option+Shift+O");
        assert_eq!(chord.text_for(false), "Ctrl+Alt+Shift+O");
        assert_eq!(KeyChord::parse(&chord.text_for(true)), Some(chord));
    }

    #[test]
    fn chords_read_back_as_written() {
        for text in [
            "Ctrl+Shift+O",
            "Alt+Shift+1",
            "F5",
            "Ctrl+Alt+7",
            "Plus",
            "Alt+Period",
        ] {
            assert_eq!(KeyChord::parse(text).unwrap().to_text(), text);
        }
        assert_eq!(
            KeyChord::parse("shift+alt+1"),
            KeyChord::parse("Alt+Shift+1")
        );
        assert_eq!(KeyChord::parse("Super+1"), None);
        assert_eq!(KeyChord::parse("Alt+Nope"), None);
    }
}

/// The key reference of the user documentation, generated from the menus and the default
/// keys so that it cannot drift from the program.
#[cfg(test)]
mod key_reference {
    use super::*;
    use crate::input::shortcuts::{MENU_ENTRIES, MENU_TITLES};

    use text_src::{Language, labels};

    /// Set to `1` to rewrite the files instead of checking them.
    const UPDATE_VARIABLE: &str = "GUI4BLOCKMESH_UPDATE_DOCS";

    /// The generated file in `lang`, relative to the package root:
    /// `docs/user/<code>/keys.md`.
    fn key_reference_path(lang: Language) -> String {
        format!("docs/user/{}/keys.md", lang.code())
    }

    /// The reference in `lang` as markdown: one table per menu, in menu order.
    fn key_reference_text(lang: Language) -> String {
        let label = |id| text_src::label_in(id, lang);
        let keymap = Keymap::default();
        let mut text = format!(
            "# {title}\n\n_{generated_for} {version}_\n\n\
             <!-- Generated from the program by a test; do not edit by hand. Rewrite with\n\
             `GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh key_reference`. -->\n\n\
             {intro}\n",
            title = label(labels::user_docs::KEYS_TITLE),
            generated_for = label(labels::user_docs::GENERATED_FOR),
            version = env!("CARGO_PKG_VERSION"),
            intro = label(labels::user_docs::KEYS_INTRO),
        );
        for title in MENU_TITLES {
            text.push_str(&format!(
                "\n## {}\n\n| {} | {} |\n|---|---|\n",
                label(title),
                label(labels::user_docs::COMMAND),
                label(labels::user_docs::KEYS),
            ));
            for entry in MENU_ENTRIES.iter().filter(|e| e.menu_path.0 == title) {
                let mut name = match entry.submenu {
                    Some(submenu) => {
                        format!("{} > {}", label(submenu), label(entry.menu_path.1))
                    }
                    None => label(entry.menu_path.1).to_string(),
                };
                if !entry.is_listed {
                    name.push_str(&format!(" ({})", label(labels::user_docs::KEYS_ONLY)));
                }
                let keys: Vec<String> = keymap
                    .keys_of(entry.action)
                    .map(|k| format!("`{}`", k.to_text()))
                    .collect();
                let keys = if keys.is_empty() {
                    "–".to_string()
                } else {
                    keys.join(", ")
                };
                text.push_str(&format!("| {} | {keys} |\n", name.replace('|', "\\|")));
            }
        }
        text
    }

    #[test]
    fn the_key_reference_in_the_docs_is_current() {
        for lang in Language::ALL {
            let relative = key_reference_path(lang);
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(&relative);
            let expected = key_reference_text(lang);
            if std::env::var(UPDATE_VARIABLE).as_deref() == Ok("1") {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, &expected).unwrap();
            }
            let written = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(
                written == expected,
                "{relative} is out of date; rewrite it with \
                 {UPDATE_VARIABLE}=1 cargo test -p gui4blockmesh key_reference"
            );
        }
    }
}
