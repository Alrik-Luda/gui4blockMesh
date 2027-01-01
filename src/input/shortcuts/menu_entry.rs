//! One item of the menus, the kinds of items there are, and the menus themselves.

use text_src::{LabelId, labels};

use super::{InputAction, MENU_ENTRIES};

/// One menu item. Its documentation is the command entry named after its id
/// (`help::command::view::FRONT` for `view.front`), see [`MenuEntry::help_id`].
#[derive(Clone, Copy, Debug)]
pub struct MenuEntry {
    /// Action fired by the item (and by its keys).
    pub action: InputAction,
    /// Stable name of the action in settings files, such as `view.front`.
    pub id: &'static str,
    /// Menu path as `(menu, item)`.
    pub menu_path: (LabelId, LabelId),
    /// The submenu the item sits in, if any (Tools > Selection).
    pub submenu: Option<LabelId>,
    /// False for an action that only has keys and no menu item (`Esc` to leave a tool).
    pub is_listed: bool,
}

impl MenuEntry {
    /// Its command entry in the help texts, named after its id.
    pub fn help_id(&self) -> text_src::HelpId {
        text_src::HelpId::command(self.id).expect("every action has a command entry")
    }

    /// The menu entry whose command entry is `help`, if it is one.
    pub fn of_help(help: text_src::HelpId) -> Option<&'static MenuEntry> {
        let id = help.action_id()?;
        MENU_ENTRIES.iter().find(|e| e.id == id)
    }
}

/// The menus of the menu bar, in order; every entry names one of them. File:
/// files. Edit: how the program works (undo, history, settings), not the mesh. View: how the
/// model is shown. Mesh: what builds and changes the mesh (Create; Shape, Pattern and Assign,
/// the rows of the side panel's Tool section; the Edit windows, Delete). Tools: the rows
/// Select and Transform.
/// Help: the documentation.
pub const MENU_TITLES: [LabelId; 6] = [
    labels::menu::FILE,
    labels::menu::EDIT,
    labels::menu::VIEW,
    labels::menu::MESH,
    labels::menu::TOOLS,
    labels::menu::HELP,
];

/// A menu entry.
pub(super) const fn entry(
    action: InputAction,
    id: &'static str,
    menu: LabelId,
    item: LabelId,
) -> MenuEntry {
    MenuEntry {
        action,
        id,
        menu_path: (menu, item),
        submenu: None,
        is_listed: true,
    }
}

/// An action with keys but no menu item; `menu` and `item` still name it in the key list.
pub(super) const fn key_only_entry(
    action: InputAction,
    id: &'static str,
    menu: LabelId,
    item: LabelId,
) -> MenuEntry {
    MenuEntry {
        action,
        id,
        menu_path: (menu, item),
        submenu: None,
        is_listed: false,
    }
}

/// A menu entry in a submenu.
pub(super) const fn sub_entry(
    action: InputAction,
    id: &'static str,
    menu: LabelId,
    submenu: LabelId,
    item: LabelId,
) -> MenuEntry {
    MenuEntry {
        action,
        id,
        menu_path: (menu, item),
        submenu: Some(submenu),
        is_listed: true,
    }
}
