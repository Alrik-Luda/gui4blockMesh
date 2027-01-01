//! Menu bar, generated from the menu entries so every action has a menu item; each item shows
//! its key in the active keymap. Entries with a submenu (Tools > Selection) are gathered into
//! it where the first of them stands.

use crate::input::keymap::Keymap;
use crate::input::shortcuts::{InputAction, MENU_ENTRIES, MENU_TITLES, MenuEntry};
use crate::ui::help::HelpHover;
use text_src::LabelId;

/// Draws one menu item with its key; true if it was clicked (the menu then closes).
fn show_item(
    ui: &mut egui::Ui,
    keymap: &Keymap,
    entry: &MenuEntry,
    is_enabled: &impl Fn(InputAction) -> bool,
    is_selected: &impl Fn(InputAction) -> bool,
) -> bool {
    let item = egui::Button::new(text_src::label(entry.menu_path.1))
        .selected(is_selected(entry.action))
        .shortcut_text(keymap.key_text(ui.ctx(), entry.action));
    let is_clicked = ui
        .add_enabled(is_enabled(entry.action), item)
        .help(entry.help_id())
        .disabled_help(entry.help_id())
        .clicked();
    if is_clicked {
        ui.close();
    }
    is_clicked
}

/// Draws `action` as a menu item, with its menu text, key and help, as the menu bar does; true
/// if it was clicked (the menu then closes). For right-click menus that offer menu commands.
pub fn action_item(
    ui: &mut egui::Ui,
    keymap: &Keymap,
    action: InputAction,
    is_enabled: bool,
) -> bool {
    let entry = action.menu_entry();
    let item =
        egui::Button::new(action.menu_item()).shortcut_text(keymap.key_text(ui.ctx(), action));
    let is_clicked = ui
        .add_enabled(is_enabled, item)
        .help(entry.help_id())
        .disabled_help(entry.help_id())
        .clicked();
    if is_clicked {
        ui.close();
    }
    is_clicked
}

/// Draws the menu bar and returns the action of the item clicked this frame, if any.
///
/// `keymap` gives the key shown next to each item; `is_enabled` greys out items that do
/// nothing right now (Export with no dictionary open); `is_selected` marks the items that are
/// switched on (the current display mode).
pub fn show_menu_bar(
    ui: &mut egui::Ui,
    keymap: &Keymap,
    is_enabled: impl Fn(InputAction) -> bool,
    is_selected: impl Fn(InputAction) -> bool,
) -> Option<InputAction> {
    let mut clicked = None;
    let mut show = |ui: &mut egui::Ui, entries: &mut dyn Iterator<Item = &'static MenuEntry>| {
        let mut previous_group = None;
        for entry in entries {
            let group = entry.action.menu_group();
            if previous_group.is_some_and(|g| g != group) {
                ui.separator();
            }
            previous_group = Some(group);
            if show_item(ui, keymap, entry, &is_enabled, &is_selected) {
                clicked = Some(entry.action);
            }
        }
    };
    egui::MenuBar::new().ui(ui, |ui| {
        for title in MENU_TITLES {
            let entries =
                || (MENU_ENTRIES.iter()).filter(move |e| e.menu_path.0 == title && e.is_listed);
            ui.menu_button(text_src::label(title), |ui| {
                show_menu(ui, entries, &mut show);
            });
        }
    });
    clicked
}

/// A menu's items in their order, each submenu in place of its first one, between lines.
fn show_menu<I: Iterator<Item = &'static MenuEntry>>(
    ui: &mut egui::Ui,
    entries: impl Fn() -> I,
    show: &mut dyn FnMut(&mut egui::Ui, &mut dyn Iterator<Item = &'static MenuEntry>),
) {
    let mut submenus: Vec<LabelId> = Vec::new();
    let mut is_new = |submenu: LabelId| {
        let is_new = !submenus.contains(&submenu);
        submenus.push(submenu);
        is_new
    };
    let shown: Vec<&'static MenuEntry> = entries()
        .filter(|entry| entry.submenu.is_none_or(&mut is_new))
        .collect();
    // The items between two submenus are shown in one go.
    let runs = shown.chunk_by(|a, b| a.submenu.is_none() && b.submenu.is_none());
    for (i, run) in runs.enumerate() {
        if i > 0 {
            ui.separator();
        }
        let Some(submenu) = run[0].submenu else {
            show(ui, &mut run.iter().copied());
            continue;
        };
        ui.menu_button(text_src::label(submenu), |ui| {
            show(ui, &mut entries().filter(|e| e.submenu == Some(submenu)));
        });
    }
}
