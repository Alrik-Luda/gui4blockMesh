//! A system message box for errors the window cannot show: a failed start, or a crash. A
//! Windows release build has no console, and a Mac app started from the Finder none either,
//! so without it such errors would go unseen. Linux is started from a terminal or logs its
//! output, and gets no dialog.

/// Shows `text` under `title` in an error message box and waits until it is closed.
/// Does nothing on Linux, nor on macOS outside the main thread, where the system allows no
/// dialogs (the crash report is written either way).
pub fn show_error_dialog(title: &str, text: &str) {
    #[cfg(target_os = "macos")]
    if std::thread::current().name() != Some("main") {
        return;
    }
    #[cfg(any(windows, target_os = "macos"))]
    {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(title)
            .set_description(text)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = (title, text);
}
