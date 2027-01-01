//! The crash report: when the program stops unexpectedly, what happened is written to a file
//! the user can attach to a bug report. Saving the autosave first is planned.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use text_src::{Message, report};

/// Writes `text` as `crash-<seconds since 1970>.txt` in `folder`, creating the folder.
///
/// # Errors
/// The folder or the file cannot be written.
pub fn write_crash_report(folder: &Path, text: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let path = folder.join(format!("crash-{seconds}.txt"));
    std::fs::write(&path, text)?;
    Ok(path)
}

/// From now on, a panic also writes a crash report into `folder` before the program stops.
/// The usual panic message on the terminal stays.
pub fn install_crash_report_hook(folder: PathBuf) {
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if std::thread::current().name() == Some(step::WORKER_NAME) {
            // Caught there: the program goes on, and the import says what is missing.
            previous_hook(info);
            return;
        }
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| Message::new(report::crash::NO_MESSAGE).english());
        let location = info.location().map(|l| l.to_string());
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();
        let text = diagnostics::crash_report_text(
            env!("CARGO_PKG_VERSION"),
            &message,
            location.as_deref(),
            &backtrace,
        );
        let written = write_crash_report(&folder, &text);
        if let Ok(path) = &written {
            let line = Message::new(report::crash::WRITTEN_TERMINAL).with("path", path.display());
            eprintln!("{}", line.english());
        }
        previous_hook(info);
        let report_message = match &written {
            Ok(path) => Message::new(report::crash::WRITTEN).with("path", path.display()),
            Err(error) => Message::new(report::crash::NOT_WRITTEN).with("error", error),
        };
        // Paragraphs are separated by an empty line.
        let dialog_text = [
            Message::new(report::crash::STOPPED_BECAUSE).english(),
            message,
            report_message.english(),
        ]
        .join("\n\n");
        super::error_dialog::show_error_dialog(
            &Message::new(report::crash::DIALOG_TITLE).english(),
            &dialog_text,
        );
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_report_lands_in_its_folder() {
        let folder = std::env::temp_dir()
            .join("gui4blockmesh_crash_tests")
            .join(std::process::id().to_string());
        let _ = std::fs::remove_dir_all(&folder);
        let text = diagnostics::crash_report_text("0.1.0", "boom", Some("src/app.rs:1:1"), "");
        let path = write_crash_report(&folder, &text).unwrap();
        let written = std::fs::read_to_string(path).unwrap();
        assert!(written.contains("Message: boom"));
        assert!(written.contains("Location: src/app.rs:1:1"));
    }
}
