//! Help on screen: the hover text of every field and menu item, the record of what has help
//! under the pointer, and the Help window.
//!
//! Every tooltip goes through [`HelpHover`]: it shows the tip at once and adds the hint once
//! the pointer has rested for [`HINT_DELAY`], plus a line saying which key opens the full
//! documentation. While drawing, each widget and window notes its help entry when the
//! pointer is over it ([`window_area`], [`panel_area`]); a widget beats the window it sits
//! in. The help key then opens the [`HelpWindow`] on [`under_pointer`].
//!
//! Hints and bodies may link to other entries (`[[help::glossary::GRADING|grading]]`); a
//! link to a command without words is shown as the command's menu label and key in the
//! keymap in use, so a text never names a key that the user has bound differently.

use crate::input::keymap::Keymap;
use crate::input::shortcuts::{InputAction, MENU_ENTRIES, MENU_TITLES, MenuEntry};
use text_src::{HelpId, HelpMessage, HelpPiece, Message, labels};

/// How long the pointer rests before the hint is added to the tip, in seconds.
pub const HINT_DELAY: f32 = 1.0;

/// Rank of a note of an area (a window, a panel) under the pointer.
const RANK_AREA: u8 = 1;
/// Rank of a note of a widget under the pointer; beats its window.
const RANK_WIDGET: u8 = 2;

/// The help entry under the pointer this frame, with its values and the rank of what
/// noted it.
#[derive(Clone, Debug)]
struct UnderPointer {
    /// The entry, with the values its texts take.
    message: HelpMessage,
    /// [`RANK_AREA`] or [`RANK_WIDGET`].
    rank: u8,
}

/// Where the help entry under the pointer is kept in the context's data.
fn under_pointer_id() -> egui::Id {
    egui::Id::new("help_under_pointer")
}

/// Where the keymap in use is kept in the context's data, for the key names in tooltips.
fn keymap_id() -> egui::Id {
    egui::Id::new("help_keymap")
}

/// Starts a frame: forgets what was under the pointer and keeps the keymap in use for the
/// tooltips drawn in this frame.
pub fn begin_frame(ctx: &egui::Context, keymap: &Keymap) {
    ctx.data_mut(|data| {
        data.remove::<UnderPointer>(under_pointer_id());
        data.insert_temp(keymap_id(), keymap.clone());
    });
}

/// The help entry under the pointer in this frame, with its values, if anything with help
/// is there.
pub fn under_pointer(ctx: &egui::Context) -> Option<HelpMessage> {
    ctx.data(|data| data.get_temp::<UnderPointer>(under_pointer_id()))
        .map(|noted| noted.message)
}

/// Notes `message` as under the pointer, unless something of a higher rank already is.
fn note(ctx: &egui::Context, message: HelpMessage, rank: u8) {
    ctx.data_mut(|data| {
        let current = data.get_temp::<UnderPointer>(under_pointer_id());
        if current.is_none_or(|noted| rank >= noted.rank) {
            data.insert_temp(under_pointer_id(), UnderPointer { message, rank });
        }
    });
}

/// Notes the window `ui` belongs to as under the pointer when it is the topmost thing there.
/// Call it anywhere inside the window's contents with the window's entry.
pub fn window_area(ui: &egui::Ui, id: HelpId) {
    let ctx = ui.ctx();
    if let Some(pointer) = ctx.pointer_hover_pos()
        && ctx.layer_id_at(pointer) == Some(ui.layer_id())
    {
        note(ctx, HelpMessage::new(id), RANK_AREA);
    }
}

/// Notes a panel (the viewport, the start screen, the reports) as under the pointer when the
/// pointer is inside `ui` and no window covers it there.
pub fn panel_area(ui: &egui::Ui, id: HelpId) {
    let ctx = ui.ctx();
    if let Some(pointer) = ctx.pointer_hover_pos()
        && ui.max_rect().contains(pointer)
        && ctx.layer_id_at(pointer) == Some(ui.layer_id())
    {
        note(ctx, HelpMessage::new(id), RANK_AREA);
    }
}

/// The keymap kept for this frame by [`begin_frame`].
fn keymap_of(ctx: &egui::Context) -> Option<Keymap> {
    ctx.data(|data| data.get_temp::<Keymap>(keymap_id()))
}

/// How a command link without words is shown: the menu label, and the key if one is bound.
pub fn command_words(ctx: &egui::Context, keymap: Option<&Keymap>, command: HelpId) -> String {
    let Some(entry) = MenuEntry::of_help(command) else {
        return text_src::tip(command).to_string();
    };
    let label = text_src::label(entry.menu_path.1);
    match keymap.map(|keymap| keymap.key_text(ctx, entry.action)) {
        Some(key) if !key.is_empty() => format!("{label} ({key})"),
        _ => label.to_string(),
    }
}

/// A hint or body as plain text for a tooltip: links as their words, no `**` or backticks.
fn plain_text(ctx: &egui::Context, text: &str) -> String {
    let keymap = keymap_of(ctx);
    text_src::help_plain(text, |command| command_words(ctx, keymap.as_ref(), command))
        .replace("**", "")
        .replace('`', "")
}

/// What a tooltip shows, resolved when the widget is drawn.
struct HoverText {
    /// The entry with its values, for the record of what is under the pointer.
    message: HelpMessage,
    /// The tip.
    tip: String,
    /// The hint, if it has one.
    hint: Option<String>,
    /// Whether the entry has a body, so the Help window has more to say.
    has_body: bool,
}

impl HoverText {
    /// The texts of `id`, which takes no values.
    fn of(id: HelpId) -> Self {
        Self {
            message: HelpMessage::new(id),
            tip: text_src::tip(id).to_string(),
            hint: text_src::hint(id).map(str::to_string),
            has_body: text_src::full(id).is_some(),
        }
    }

    /// The texts of `message`, with its values filled in.
    fn of_message(message: &HelpMessage) -> Self {
        Self {
            message: message.clone(),
            tip: message.tip(),
            hint: message.hint(),
            has_body: message.full().is_some(),
        }
    }
}

/// Draws a tooltip: the tip, the hint once the pointer has rested, the key for more.
fn show_hover(ui: &mut egui::Ui, text: &HoverText) {
    ui.label(&text.tip);
    let ctx = ui.ctx().clone();
    if let Some(hint) = &text.hint {
        let rested = ctx.input(|i| i.pointer.time_since_last_movement());
        if rested >= HINT_DELAY {
            ui.add_space(4.0);
            ui.label(plain_text(&ctx, hint));
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f32(HINT_DELAY - rested));
        }
    }
    if text.has_body
        && let Some(keymap) = keymap_of(&ctx)
    {
        let key = keymap.key_text(&ctx, InputAction::ShowHelp);
        if !key.is_empty() {
            ui.add_space(4.0);
            let more = Message::new(labels::help_window::MORE).with("key", key);
            ui.label(egui::RichText::new(more.resolve()).small().weak());
        }
    }
}

/// Attaches `text` as the tooltip of `response` and notes it when the pointer is over it.
/// `is_for_disabled` shows it while the widget is disabled instead of while enabled.
fn attach(response: egui::Response, text: HoverText, is_for_disabled: bool) -> egui::Response {
    let is_pointed = if is_for_disabled {
        !response.enabled() && response.contains_pointer()
    } else {
        response.hovered()
    };
    if is_pointed {
        note(&response.ctx, text.message.clone(), RANK_WIDGET);
    }
    if is_for_disabled {
        response.on_disabled_hover_ui(move |ui| show_hover(ui, &text))
    } else {
        response.on_hover_ui(move |ui| show_hover(ui, &text))
    }
}

/// Help as the tooltip of a widget: the tip at once, the hint when the pointer rests, and the
/// entry noted for the help key. Use it in place of `on_hover_text`.
pub trait HelpHover: Sized {
    /// Shows the help entry `id`, which takes no values, while the widget is enabled.
    fn help(self, id: HelpId) -> Self;
    /// Shows `message`, with its values, while the widget is enabled.
    fn help_message(self, message: &HelpMessage) -> Self;
    /// Shows the help entry `id` while the widget is disabled: why it can't be used.
    fn disabled_help(self, id: HelpId) -> Self;
    /// Shows `message` while the widget is disabled.
    fn disabled_help_message(self, message: &HelpMessage) -> Self;
    /// Shows `message` next to the pointer rather than below the widget, for marks drawn
    /// in a large widget such as the viewport.
    fn help_message_at_pointer(self, message: &HelpMessage) -> Self;
    /// Shows the tip of `shown` (what a click does) and opens `more` with the help key: for
    /// a row whose explanation is a different entry, such as a report.
    fn help_with_more(self, shown: HelpId, more: HelpId) -> Self;
}

impl HelpHover for egui::Response {
    fn help(self, id: HelpId) -> Self {
        attach(self, HoverText::of(id), false)
    }

    fn help_message(self, message: &HelpMessage) -> Self {
        attach(self, HoverText::of_message(message), false)
    }

    fn disabled_help(self, id: HelpId) -> Self {
        attach(self, HoverText::of(id), true)
    }

    fn disabled_help_message(self, message: &HelpMessage) -> Self {
        attach(self, HoverText::of_message(message), true)
    }

    fn help_with_more(self, shown: HelpId, more: HelpId) -> Self {
        let text = HoverText {
            message: HelpMessage::new(more),
            tip: text_src::tip(shown).to_string(),
            hint: text_src::hint(shown).map(str::to_string),
            has_body: text_src::full(more).is_some(),
        };
        attach(self, text, false)
    }

    fn help_message_at_pointer(self, message: &HelpMessage) -> Self {
        let text = HoverText::of_message(message);
        if self.hovered() {
            note(&self.ctx, text.message.clone(), RANK_WIDGET);
        }
        self.on_hover_ui_at_pointer(move |ui| show_hover(ui, &text))
    }
}

/// A page of the Help window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Page {
    /// The glossary and every command.
    #[default]
    Contents,
    /// One help entry, with the values its texts take (none for an entry reached by a link
    /// or from the contents).
    Entry(HelpMessage),
}

/// The Help window: one help entry at a time, with links between entries and a way back.
#[derive(Debug, Default)]
pub struct HelpWindow {
    /// Whether it is shown.
    is_open: bool,
    /// The page shown.
    page: Page,
    /// The pages shown before, newest last.
    back: Vec<Page>,
}

impl HelpWindow {
    /// Opens the window on `message`, or on the contents for `None`. The page shown before
    /// is kept for Back.
    pub fn open_on(&mut self, message: Option<HelpMessage>) {
        let page = message.map_or(Page::Contents, Page::Entry);
        self.go_to(page);
        self.is_open = true;
    }

    /// Whether it is shown.
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// The entry shown; `None` on the contents.
    pub fn shown(&self) -> Option<HelpId> {
        match &self.page {
            Page::Contents => None,
            Page::Entry(message) => Some(message.id()),
        }
    }

    /// Shows `page`, keeping the current one for Back if the window was open on it.
    fn go_to(&mut self, page: Page) {
        if self.is_open && self.page != page {
            self.back.push(std::mem::take(&mut self.page));
        }
        self.page = page;
    }

    /// Draws the window, if it is open.
    pub fn show(&mut self, ctx: &egui::Context, keymap: &Keymap) {
        if !self.is_open {
            return;
        }
        let mut is_open = true;
        let mut chosen: Option<Page> = None;
        let mut is_back_clicked = false;
        egui::Window::new(text_src::label(labels::help_window::HELP))
            .id(egui::Id::new("help_window"))
            .open(&mut is_open)
            .default_size([460.0, 520.0])
            .show(ctx, |ui| {
                window_area(ui, help_window_entry());
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.back.is_empty(),
                            egui::Button::new(text_src::label(labels::help_window::BACK)),
                        )
                        .clicked()
                    {
                        is_back_clicked = true;
                    }
                    if ui
                        .add_enabled(
                            self.page != Page::Contents,
                            egui::Button::new(text_src::label(labels::help_window::CONTENTS)),
                        )
                        .clicked()
                    {
                        chosen = Some(Page::Contents);
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let followed = match &self.page {
                            Page::Contents => show_contents(ui, keymap),
                            Page::Entry(message) => show_entry(ui, keymap, message),
                        };
                        if let Some(id) = followed {
                            chosen = Some(Page::Entry(HelpMessage::new(id)));
                        }
                    });
            });
        if is_back_clicked && let Some(page) = self.back.pop() {
            self.page = page;
        } else if let Some(page) = chosen {
            self.go_to(page);
        }
        self.is_open = is_open;
        if !self.is_open {
            self.back.clear();
        }
    }
}

/// The help entry of the Help window itself: the command that opens its contents.
fn help_window_entry() -> HelpId {
    text_src::help::command::help::CONTENTS
}

/// Draws the contents: the glossary by title, then the commands menu by menu. Returns the
/// entry clicked, if any.
fn show_contents(ui: &mut egui::Ui, keymap: &Keymap) -> Option<HelpId> {
    let mut followed = None;
    ui.heading(text_src::label(labels::help_window::GLOSSARY));
    let mut terms: Vec<(&str, HelpId)> = HelpId::all_in("help.glossary")
        .into_iter()
        .map(|id| (text_src::title(id).unwrap_or_else(|| text_src::tip(id)), id))
        .collect();
    terms.sort_by_key(|(title, _)| title.to_lowercase());
    ui.horizontal_wrapped(|ui| {
        for (title, id) in terms {
            if ui.link(title).help(id).clicked() {
                followed = Some(id);
            }
            ui.add_space(8.0);
        }
    });
    ui.add_space(12.0);
    ui.heading(text_src::label(labels::help_window::REPORTS));
    let explanations = HelpId::all_in("help.report");
    let mut families: Vec<&str> = explanations.iter().map(|id| report_family(*id)).collect();
    families.dedup();
    for family in families {
        egui::CollapsingHeader::new(text_src::label(report_family_label(family)))
            .id_salt(("help_report_family", family))
            .show(ui, |ui| {
                for id in explanations
                    .iter()
                    .filter(|id| report_family(**id) == family)
                {
                    if ui.link(text_src::tip(*id)).clicked() {
                        followed = Some(*id);
                    }
                }
            });
    }
    ui.add_space(12.0);
    ui.heading(text_src::label(labels::help_window::COMMANDS));
    for title in MENU_TITLES {
        ui.add_space(6.0);
        ui.strong(text_src::label(title));
        for entry in MENU_ENTRIES.iter().filter(|e| e.menu_path.0 == title) {
            let id = entry.help_id();
            let words = command_words(ui.ctx(), Some(keymap), id);
            if ui.link(words).help(id).clicked() {
                followed = Some(id);
            }
        }
    }
    followed
}

/// The family of a report explanation: the first level under `help.report`
/// (`help.report.import.syntax.at_position` is in `import`).
pub(crate) fn report_family(id: HelpId) -> &'static str {
    id.key()
        .strip_prefix("help.report.")
        .and_then(|rest| rest.split('.').next())
        .unwrap_or_default()
}

/// The heading of a family of report explanations in the contents.
pub(crate) fn report_family_label(family: &str) -> text_src::LabelId {
    match family {
        "check" => labels::help_window::REPORTS_CHECK,
        "import" => labels::help_window::REPORTS_IMPORT,
        "geometry" => labels::help_window::REPORTS_GEOMETRY,
        "program" => labels::help_window::REPORTS_PROGRAM,
        "export" => labels::help_window::REPORTS_EXPORT,
        "relations" => labels::help_window::REPORTS_RELATIONS,
        "patches" => labels::help_window::REPORTS_PATCHES,
        "subdivide" => labels::help_window::REPORTS_SUBDIVIDE,
        "blocks" => labels::help_window::REPORTS_BLOCKS,
        "edges" => labels::help_window::REPORTS_EDGES,
        "replicate" => labels::help_window::REPORTS_REPLICATE,
        "create" => labels::help_window::REPORTS_CREATE,
        "extrude" => labels::help_window::REPORTS_EXTRUDE,
        "templates" => labels::help_window::REPORTS_TEMPLATES,
        "split" => labels::help_window::REPORTS_SPLIT,
        "history" => labels::help_window::REPORTS_HISTORY,
        "transform" => labels::help_window::REPORTS_TRANSFORM,
        "keys" => labels::help_window::REPORTS_KEYS,
        "tools" => labels::help_window::REPORTS_TOOLS,
        "edit" => labels::help_window::REPORTS_EDIT,
        _ => labels::help_window::REPORTS,
    }
}

/// Draws one entry: its heading, where a command is found, the hint and the body, with the
/// values of `message` filled in. Returns the entry of a link clicked, if any.
fn show_entry(ui: &mut egui::Ui, keymap: &Keymap, message: &HelpMessage) -> Option<HelpId> {
    let mut followed = None;
    let id = message.id();
    let command = MenuEntry::of_help(id);
    let tip = message.tip();
    let heading = text_src::title(id).or_else(|| command.map(|e| text_src::label(e.menu_path.1)));
    match heading {
        Some(heading) => {
            ui.heading(heading);
            ui.label(egui::RichText::new(tip).italics());
        }
        None => {
            ui.heading(tip);
        }
    }
    if let Some(entry) = command {
        ui.add_space(4.0);
        show_command_place(ui, keymap, entry);
    }
    let hint = message.hint();
    let body = message.full();
    let is_empty = hint.is_none() && body.is_none();
    for text in [hint, body].into_iter().flatten() {
        ui.add_space(8.0);
        if let Some(link) = show_text(ui, keymap, &text) {
            followed = Some(link);
        }
    }
    if is_empty {
        ui.add_space(8.0);
        ui.weak(text_src::label(labels::help_window::NOTHING_WRITTEN));
    }
    followed
}

/// Draws where a command is found: its menu path (or that it has keys only) and its key.
fn show_command_place(ui: &mut egui::Ui, keymap: &Keymap, entry: &MenuEntry) {
    if entry.is_listed {
        let path: Vec<&str> = [
            Some(entry.menu_path.0),
            entry.submenu,
            Some(entry.menu_path.1),
        ]
        .into_iter()
        .flatten()
        .map(text_src::label)
        .collect();
        let line = Message::new(labels::help_window::MENU_PATH).with("path", path.join(" › "));
        ui.label(line.resolve());
    } else {
        ui.label(text_src::label(labels::help_window::KEYS_ONLY));
    }
    let key = keymap.key_text(ui.ctx(), entry.action);
    if key.is_empty() {
        ui.label(text_src::label(labels::help_window::NO_KEY));
    } else {
        ui.label(
            Message::new(labels::help_window::KEY)
                .with("key", key)
                .resolve(),
        );
    }
}

/// Draws a hint or body: a paragraph per line, `- ` items as bullets, links clickable,
/// `` `code` `` and `**bold**` marked. Returns the entry of a link clicked, if any.
fn show_text(ui: &mut egui::Ui, keymap: &Keymap, text: &str) -> Option<HelpId> {
    let mut followed = None;
    for paragraph in text.split('\n') {
        let (is_item, paragraph) = match paragraph.strip_prefix("- ") {
            Some(rest) => (true, rest),
            None => (false, paragraph),
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if is_item {
                ui.label("•  ");
            }
            for piece in text_src::help_pieces(paragraph) {
                match piece {
                    HelpPiece::Words(words) => show_words(ui, words),
                    HelpPiece::Link { target, words } => {
                        let words = words.map_or_else(
                            || command_words(ui.ctx(), Some(keymap), target),
                            str::to_string,
                        );
                        if ui.link(words).help(target).clicked() {
                            followed = Some(target);
                        }
                    }
                }
            }
        });
        ui.add_space(6.0);
    }
    followed
}

/// Draws words with `` `code` `` and `**bold**` marked.
fn show_words(ui: &mut egui::Ui, words: &str) {
    for (index, part) in words.split('`').enumerate() {
        if part.is_empty() {
            continue;
        }
        if index % 2 == 1 {
            ui.label(egui::RichText::new(part).code());
            continue;
        }
        for (index, part) in part.split("**").enumerate() {
            if part.is_empty() {
                continue;
            }
            let text = egui::RichText::new(part);
            ui.label(if index % 2 == 1 { text.strong() } else { text });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_widget_beats_the_window_it_sits_in() {
        let ctx = egui::Context::default();
        let window = text_src::help::edit_block::WINDOW;
        let widget = text_src::help::edit_block::RATIO;
        note(&ctx, HelpMessage::new(widget), RANK_WIDGET);
        note(&ctx, HelpMessage::new(window), RANK_AREA);
        assert_eq!(under_pointer(&ctx).map(|m| m.id()), Some(widget));
        begin_frame(&ctx, &Keymap::default());
        assert_eq!(under_pointer(&ctx), None);
        note(&ctx, HelpMessage::new(window), RANK_AREA);
        assert_eq!(under_pointer(&ctx).map(|m| m.id()), Some(window));
    }

    #[test]
    fn a_command_link_shows_the_menu_label_and_the_key_in_use() {
        let ctx = egui::Context::default();
        let keymap = Keymap::default();
        let words = command_words(&ctx, Some(&keymap), text_src::help::command::help::SHOW);
        assert!(words.starts_with(text_src::label(labels::menu::help::SHOW)));
        assert!(words.contains("F1"), "{words}");
    }

    #[test]
    fn every_family_of_report_explanations_has_a_heading() {
        for id in HelpId::all_in("help.report") {
            let family = report_family(id);
            assert_ne!(
                report_family_label(family),
                labels::help_window::REPORTS,
                "`{family}` needs a heading in `report_family_label`"
            );
        }
    }

    #[test]
    fn the_help_window_keeps_the_way_back() {
        let mut window = HelpWindow::default();
        let grading = HelpMessage::new(text_src::help::glossary::GRADING);
        window.open_on(None);
        window.open_on(Some(grading.clone()));
        window.open_on(Some(HelpMessage::new(
            text_src::help::glossary::EXPANSION_RATIO,
        )));
        assert_eq!(window.back, vec![Page::Contents, Page::Entry(grading)]);
    }
}
