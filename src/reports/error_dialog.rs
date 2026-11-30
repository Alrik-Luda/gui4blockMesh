//! A system message box for errors the window cannot show: a failed start, or a crash. A
//! Windows release build has no console, so without it such errors would go unseen. Other
//! platforms are started from a terminal or log their output, and get no dialog.

/// Shows `text` under `title` in an error message box and waits until it is closed.
/// Does nothing outside Windows.
pub fn show_error_dialog(title: &str, text: &str) {
    #[cfg(windows)]
    {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(title)
            .set_description(text)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
    #[cfg(not(windows))]
    let _ = (title, text);
}
