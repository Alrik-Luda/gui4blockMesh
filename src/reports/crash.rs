//! The crash report: when the program stops unexpectedly, what happened is written to a file
//! the user can attach to a bug report. Saving the autosave first is planned.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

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
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(no message)".to_string());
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
            eprintln!(
                "gui4blockMesh: a crash report was written to {}",
                path.display()
            );
        }
        previous_hook(info);
        let report_text = match &written {
            Ok(path) => format!("A crash report was written to\n{}", path.display()),
            Err(error) => format!("The crash report could not be written: {error}"),
        };
        super::error_dialog::show_error_dialog(
            "gui4blockMesh stopped",
            &format!("gui4blockMesh stopped because of an error:\n\n{message}\n\n{report_text}"),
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
