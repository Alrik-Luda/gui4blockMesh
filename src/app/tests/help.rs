//! The help key and the Help window: `F1` opens the entry of what is under the pointer.

use super::*;

/// The window rectangle of the Help window, once it has been drawn.
fn help_window_rect(ctx: &egui::Context) -> egui::Rect {
    ctx.memory(|memory| memory.area_rect(egui::Id::new("help_window")))
        .expect("the Help window has been drawn")
}

#[test]
fn the_help_key_over_the_start_screen_opens_its_entry() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    run_frames(&ctx, &mut app, 3);
    press_with_cursor_at(
        &ctx,
        &mut app,
        10,
        egui::pos2(640.0, 400.0),
        egui::Key::F1,
        egui::Modifiers::NONE,
    );
    assert!(app.help_window.is_open());
    assert_eq!(
        app.help_window.shown(),
        Some(text_src::help::welcome::WINDOW)
    );
}

#[test]
fn the_help_key_over_the_viewport_opens_its_entry_and_over_a_window_that_window() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let spot = free_spot(&app);
    press_with_cursor_at(
        &ctx,
        &mut app,
        20,
        spot,
        egui::Key::F1,
        egui::Modifiers::NONE,
    );
    assert_eq!(
        app.help_window.shown(),
        Some(text_src::help::viewport::WINDOW)
    );

    run_frames_from(&ctx, &mut app, 22, 2);
    let inside = help_window_rect(&ctx).center();
    press_with_cursor_at(
        &ctx,
        &mut app,
        30,
        inside,
        egui::Key::F1,
        egui::Modifiers::NONE,
    );
    assert_eq!(
        app.help_window.shown(),
        Some(text_src::help::command::help::CONTENTS),
        "the Help window's own entry"
    );
}

#[test]
fn every_written_entry_and_the_contents_are_drawn() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    app.help_window.open_on(None);
    run_frames(&ctx, &mut app, 2);
    let written = text_src::HelpId::all_in("help")
        .into_iter()
        .filter(|id| !id.takes_values())
        .filter(|id| text_src::full(*id).is_some() || text_src::hint(*id).is_some());
    for (k, id) in written.enumerate() {
        app.help_window
            .open_on(Some(text_src::HelpMessage::new(id)));
        run_frames_from(&ctx, &mut app, 10 + 2 * k, 2);
        assert_eq!(app.help_window.shown(), Some(id));
    }
}

#[test]
fn an_entry_with_values_is_shown_with_them() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    let steep = text_src::help::edit_block::STEEP_GRADING;
    assert!(steep.takes_values());
    app.help_window
        .open_on(Some(text_src::HelpMessage::new(steep).with("factor", 1.5)));
    run_frames(&ctx, &mut app, 2);
    assert_eq!(app.help_window.shown(), Some(steep));
}
