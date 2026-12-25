//! Tabbing into a text field selects its whole text, so a new value can be typed straight
//! over the old one and Tab goes on to the next field.
//!
//! egui's drag values already do this; its plain text fields keep the cursor where it was.
//! Rather than handle every field, [`TabSelect`] watches the keyboard focus once per frame:
//! when a Tab press moved it onto a text field, the field's text is selected. A click into a
//! field is left alone, so the cursor still lands where the click was.

/// Watches the focus and selects a text field's text when Tab brings the focus to it.
#[derive(Debug, Default)]
pub struct TabSelect {
    /// The widget that had the focus at the last look.
    last_focused: Option<egui::Id>,
    /// True from a Tab press until the focus has moved (egui moves it at the end of the
    /// frame the key came in, so the new field shows up a frame later).
    is_tab_pressed: bool,
    /// A field Tab moved to whose text could not be selected yet, because it has not been
    /// drawn once; tried again next frame.
    pending: Option<egui::Id>,
}

impl TabSelect {
    /// Looks at the focus; call once per frame, before the fields are drawn.
    pub fn update(&mut self, ctx: &egui::Context) {
        let is_tab = ctx.input(|i| i.key_pressed(egui::Key::Tab));
        let focused = ctx.memory(|m| m.focused());
        if focused != self.last_focused {
            self.pending = if self.is_tab_pressed || is_tab {
                focused
            } else {
                None
            };
            self.last_focused = focused;
            self.is_tab_pressed = false;
        }
        if is_tab {
            self.is_tab_pressed = true;
        }
        if let Some(id) = self.pending
            && select_all(ctx, id)
        {
            self.pending = None;
        }
    }
}

/// Selects all the text of the text field `id`; false if it has no state yet (not drawn) or
/// is no text field.
fn select_all(ctx: &egui::Context, id: egui::Id) -> bool {
    let Some(mut state) = egui::TextEdit::load_state(ctx, id) else {
        return false;
    };
    // The end is clamped to the text's length when the field is drawn.
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(usize::MAX),
        )));
    state.store(ctx, id);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame with `events`, drawing two text fields; the ids of the two fields.
    fn frame(
        ctx: &egui::Context,
        tab_select: &mut TabSelect,
        texts: &mut [String; 2],
        events: Vec<egui::Event>,
    ) -> [egui::Id; 2] {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut ids = [egui::Id::NULL; 2];
        let mut output = ctx.run_ui(input, |ui| {
            tab_select.update(ui.ctx());
            egui::CentralPanel::default().show(ui, |ui| {
                for (i, text) in texts.iter_mut().enumerate() {
                    ids[i] = ui.text_edit_singleline(text).id;
                }
            });
        });
        output.textures_delta.clear();
        ids
    }

    fn tab() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn tabbing_into_a_field_selects_its_whole_text() {
        let ctx = egui::Context::default();
        let mut tab_select = TabSelect::default();
        let mut texts = ["12.5".to_string(), "3.75".to_string()];
        let ids = frame(&ctx, &mut tab_select, &mut texts, vec![]);
        ctx.memory_mut(|m| m.request_focus(ids[0]));
        frame(&ctx, &mut tab_select, &mut texts, vec![]);
        // Tab moves on to the second field; a frame or two later its text is selected.
        frame(&ctx, &mut tab_select, &mut texts, vec![tab()]);
        for _ in 0..3 {
            frame(&ctx, &mut tab_select, &mut texts, vec![]);
        }
        assert_eq!(ctx.memory(|m| m.focused()), Some(ids[1]));
        // Typing replaces the selected text.
        frame(
            &ctx,
            &mut tab_select,
            &mut texts,
            vec![egui::Event::Text("9".to_string())],
        );
        assert_eq!(texts[1], "9");
    }

    #[test]
    fn a_focus_given_without_tab_keeps_the_cursor() {
        let ctx = egui::Context::default();
        let mut tab_select = TabSelect::default();
        let mut texts = ["12.5".to_string(), "3.75".to_string()];
        let ids = frame(&ctx, &mut tab_select, &mut texts, vec![]);
        ctx.memory_mut(|m| m.request_focus(ids[1]));
        for _ in 0..3 {
            frame(&ctx, &mut tab_select, &mut texts, vec![]);
        }
        frame(
            &ctx,
            &mut tab_select,
            &mut texts,
            vec![egui::Event::Text("9".to_string())],
        );
        assert_ne!(texts[1], "9", "nothing was selected, so the 9 was added");
    }
}
