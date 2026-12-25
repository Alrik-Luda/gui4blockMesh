//! The Keys tab of the preferences: the keymap preset, and every
//! action with its keys, to rebind.
//!
//! A click on an action's keys waits for the next key press, which becomes the action's key
//! (`Esc` cancels); "none" leaves it without a key, "reset" gives it the preset's again.
//! Rebinding while a shipped preset is active starts the custom keymap from that preset, so
//! every other key stays as it was. Clashes show at once, on the rows that share a key; of
//! two actions on one key, the earlier in the menus wins.

use super::ViewportApp;
use super::preferences::PreferencesWindow;
use crate::input::keymap::{KeyChord, Keymap, KeymapPreset};
use crate::input::shortcuts::{InputAction, MENU_ENTRIES};
use crate::ui::help::HelpHover;
use diagnostics::Severity;
use text_src::{Message, help, labels, report, status};

/// Height of the scrolled list of actions, in points.
const KEY_LIST_HEIGHT: f32 = 330.0;

/// True for the keys a binding cannot use: the modifiers alone are no keys in egui, but
/// `Esc` cancels the capture and so cannot be bound here.
fn is_unbindable(key: egui::Key) -> bool {
    key == egui::Key::Escape
}

/// The chord of a key press, normalised (`Ctrl` stands for `Cmd` on macOS).
fn chord_of(key: egui::Key, modifiers: egui::Modifiers) -> KeyChord {
    let mut held = egui::Modifiers::NONE;
    if modifiers.command || modifiers.ctrl || modifiers.mac_cmd {
        held = held.plus(egui::Modifiers::COMMAND);
    }
    if modifiers.alt {
        held = held.plus(egui::Modifiers::ALT);
    }
    if modifiers.shift {
        held = held.plus(egui::Modifiers::SHIFT);
    }
    KeyChord::new(held, key)
}

/// Where an action sits in the menus: `View > Views > Front`; an action without a menu
/// item (a setting the preferences hold, `Esc`) is marked as keys only.
fn menu_path_text(action: InputAction) -> String {
    let entry = MENU_ENTRIES
        .iter()
        .find(|e| e.action == action)
        .expect("every action has a menu entry");
    let path = match entry.submenu {
        Some(submenu) => format!(
            "{} > {} > {}",
            text_src::label(entry.menu_path.0),
            text_src::label(submenu),
            text_src::label(entry.menu_path.1)
        ),
        None => format!(
            "{} > {}",
            text_src::label(entry.menu_path.0),
            text_src::label(entry.menu_path.1)
        ),
    };
    if entry.is_listed {
        path
    } else {
        Message::new(status::window::key_bindings::KEYS_ONLY)
            .with("path", path)
            .resolve()
    }
}

/// The keys of `action` as text, `none` without any.
fn keys_text(keymap: &Keymap, action: InputAction) -> String {
    let keys: Vec<String> = keymap.keys_of(action).map(|c| c.display_text()).collect();
    if keys.is_empty() {
        Message::new(status::window::key_bindings::NO_KEYS).resolve()
    } else {
        keys.join(", ")
    }
}

/// The Keys tab: the preset (with the base of the custom keymap), a filter, and the list of
/// actions with their keys. Edits `keymap` and the window's capture state.
pub(super) fn show_keys_tab(
    ui: &mut egui::Ui,
    keymap: &mut Keymap,
    window: &mut PreferencesWindow,
) {
    ui.horizontal(|ui| {
        ui.label(text_src::label(labels::key_bindings::KEYMAP));
        let mut preset = keymap.preset();
        egui::ComboBox::from_id_salt("keymap_preset")
            .selected_text(preset.label())
            .width(140.0)
            .show_ui(ui, |ui| {
                for option in KeymapPreset::ALL {
                    ui.selectable_value(&mut preset, option, option.label());
                }
            });
        if preset != keymap.preset() {
            keymap.set_preset(preset);
            window.capturing = None;
        }
        if keymap.preset() == KeymapPreset::Custom {
            ui.label(text_src::label(labels::key_bindings::BASED_ON));
            let mut base = keymap.custom_base();
            egui::ComboBox::from_id_salt("keymap_base")
                .selected_text(base.label())
                .width(120.0)
                .show_ui(ui, |ui| {
                    for option in KeymapPreset::ALL
                        .into_iter()
                        .filter(|p| *p != KeymapPreset::Custom)
                    {
                        ui.selectable_value(&mut base, option, option.label());
                    }
                });
            if base != keymap.custom_base() {
                keymap.set_custom_base(base);
            }
            if ui
                .add_enabled(
                    !keymap.custom_keys().is_empty(),
                    egui::Button::new(text_src::label(labels::key_bindings::RESET_ALL)),
                )
                .help(help::key_bindings::RESET_ALL)
                .clicked()
            {
                keymap.reset_all_custom_keys();
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label(text_src::label(labels::key_bindings::FIND));
        ui.add(
            egui::TextEdit::singleline(&mut window.key_filter)
                .hint_text(text_src::label(labels::key_bindings::ACTION_OR_KEY))
                .desired_width(200.0),
        );
        let n_clashes = keymap.clashes().len();
        if n_clashes > 0 {
            let colour = crate::reports::severity_colour(ui.visuals(), Severity::Warning);
            ui.label(
                egui::RichText::new(
                    Message::new(status::window::key_bindings::BOUND_TWICE)
                        .with("n", n_clashes)
                        .resolve(),
                )
                .color(colour),
            );
        }
    });
    ui.label(
        egui::RichText::new(text_src::label(
            labels::key_bindings::CLICK_ACTION_S_KEYS_AND,
        ))
        .small()
        .weak(),
    );
    ui.separator();
    let clashes = keymap.clashes();
    let filter = window.key_filter.to_lowercase();
    let mut change: Option<(InputAction, Option<Vec<KeyChord>>)> = None;
    egui::ScrollArea::vertical()
        .max_height(KEY_LIST_HEIGHT)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new("key_list")
                .num_columns(4)
                .striped(true)
                .spacing([10.0, 4.0])
                .show(ui, |ui| {
                    for entry in MENU_ENTRIES {
                        let action = entry.action;
                        let path = menu_path_text(action);
                        let keys = keys_text(keymap, action);
                        if !filter.is_empty()
                            && !path.to_lowercase().contains(&filter)
                            && !keys.to_lowercase().contains(&filter)
                        {
                            continue;
                        }
                        ui.label(path);
                        let is_capturing = window.capturing == Some(action);
                        let shown = if is_capturing {
                            text_src::label(labels::key_bindings::PRESS_KEY).to_string()
                        } else {
                            keys
                        };
                        if ui
                            .add(egui::Button::selectable(is_capturing, shown))
                            .help(help::key_bindings::CAPTURE_KEY)
                            .clicked()
                        {
                            window.capturing = if is_capturing { None } else { Some(action) };
                        }
                        ui.horizontal(|ui| {
                            if ui
                                .small_button(text_src::label(labels::common::NONE_2))
                                .help(help::key_bindings::NO_KEY)
                                .clicked()
                            {
                                change = Some((action, Some(Vec::new())));
                            }
                            if keymap.preset() == KeymapPreset::Custom
                                && keymap.is_custom_changed(action)
                                && ui
                                    .small_button(text_src::label(labels::key_bindings::RESET))
                                    .help(help::key_bindings::RESET_KEY)
                                    .clicked()
                            {
                                change = Some((action, None));
                            }
                        });
                        let others: Vec<&str> = clashes
                            .iter()
                            .filter(|c| c.actions.contains(&action))
                            .flat_map(|c| c.actions.iter().filter(|a| **a != action))
                            .map(|a| a.menu_item())
                            .collect();
                        if others.is_empty() {
                            ui.label("");
                        } else {
                            let colour =
                                crate::reports::severity_colour(ui.visuals(), Severity::Warning);
                            ui.label(
                                egui::RichText::new(
                                    Message::new(labels::key_bindings::ALSO)
                                        .with_text(
                                            "keys",
                                            text_src::joined_names(
                                                &others,
                                                report::common::LIST_COMMA,
                                            )
                                            .expect("not empty"),
                                        )
                                        .resolve(),
                                )
                                .small()
                                .color(colour),
                            );
                        }
                        ui.end_row();
                    }
                });
        });
    match change {
        Some((action, Some(chords))) => {
            keymap.rebind(action, chords);
            window.capturing = None;
        }
        Some((action, None)) => keymap.reset_custom_keys(action),
        None => {}
    }
}

impl ViewportApp {
    /// While the Keys tab waits for a key: takes this frame's first key press out of the
    /// input and binds it (`Esc` cancels). True while it waits, so no key acts meanwhile.
    pub(super) fn capture_key_for_binding(&mut self, ctx: &egui::Context) -> bool {
        let Some(action) = self
            .preferences_window
            .as_ref()
            .and_then(|window| window.capturing)
        else {
            return false;
        };
        let pressed = ctx.input_mut(|input| {
            let found = input.events.iter().find_map(|event| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            });
            if found.is_some() {
                input
                    .events
                    .retain(|e| !matches!(e, egui::Event::Key { .. }));
            }
            found
        });
        let Some((key, modifiers)) = pressed else {
            return true;
        };
        if let Some(window) = &mut self.preferences_window {
            window.capturing = None;
        }
        if is_unbindable(key) {
            return true;
        }
        let chord = chord_of(key, modifiers);
        self.change_keymap(|keymap| keymap.rebind(action, vec![chord]));
        self.notices.post(
            Severity::Note,
            Message::new(report::keys::KEY_ASSIGNED)
                .with("action", action.menu_item())
                .with("key", chord.display_text()),
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chord_is_normalised_and_every_action_has_a_menu_path() {
        let chord = chord_of(
            egui::Key::K,
            egui::Modifiers {
                ctrl: true,
                shift: true,
                ..egui::Modifiers::NONE
            },
        );
        assert_eq!(chord.to_text(), "Ctrl+Shift+K");
        assert_eq!(KeyChord::parse(&chord.to_text()), Some(chord));
        for entry in MENU_ENTRIES {
            assert!(menu_path_text(entry.action).contains(" > "));
        }
        assert!(is_unbindable(egui::Key::Escape));
    }
}
