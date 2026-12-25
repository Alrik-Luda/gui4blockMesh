//! Entry point of the gui4blockMesh desktop application.
//!
//! `gui4blockMesh [path/to/blockMeshDict]` opens the dictionary right away.

// A release build on Windows is a window program: no console opens beside it, unless it
// is built with the `console` feature for diagnosing problems.
#![cfg_attr(
    all(windows, not(debug_assertions), not(feature = "console")),
    windows_subsystem = "windows"
)]

use std::path::PathBuf;

use gui4blockmesh::app::ViewportApp;
use gui4blockmesh::reports::crash::{install_crash_report_hook, write_crash_report};
use gui4blockmesh::reports::error_dialog::show_error_dialog;
use project_storage::StoreRoot;
use text_src::{Message, report};

/// Window size at start, matching the 720p hardware floor.
const INITIAL_WINDOW_SIZE: [f32; 2] = [1280.0, 720.0];

/// The program icon, 256 px, shown by the window and the taskbar.
const ICON_PNG: &[u8] = include_bytes!("../assets/icon/icon-256.png");

/// Folder for crash reports inside the store (`~/.gui4blockMesh`).
const CRASH_REPORT_FOLDER: &str = "crash-reports";

/// Environment variable that chooses the renderer tried first: `glow` (OpenGL) or `wgpu`
/// (DirectX 12, Vulkan or Metal; the default).
const RENDERER_VARIABLE: &str = "GUI4BLOCKMESH_RENDERER";

/// The renderers in the order they are tried. If the first cannot start on this computer
/// (an old graphics driver, a virtual machine, a remote desktop), the other one is tried.
fn renderers_to_try() -> [eframe::Renderer; 2] {
    use eframe::Renderer::{Glow, Wgpu};
    match std::env::var(RENDERER_VARIABLE).as_deref() {
        Ok("glow") => [Glow, Wgpu],
        _ => [Wgpu, Glow],
    }
}

/// The wgpu settings. On Windows only DirectX 12 and OpenGL are tried: Vulkan drivers and
/// the layers other programs install for it (overlays, recorders) can crash the program
/// outright, as seen on a test machine where DirectX 12 and OpenGL worked. `WGPU_BACKEND`
/// still chooses a backend explicitly (for example `vulkan`).
fn wgpu_options() -> eframe::WgpuConfiguration {
    let mut options = eframe::WgpuConfiguration::default();
    if cfg!(windows) && std::env::var_os("WGPU_BACKEND").is_none() {
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_setup {
            setup.instance_descriptor.backends =
                eframe::wgpu::Backends::DX12 | eframe::wgpu::Backends::GL;
        }
    }
    options
}

/// Opens the window with one renderer and runs the program until the window closes.
fn run_with(
    renderer: eframe::Renderer,
    viewport: egui::ViewportBuilder,
    store_root: Option<StoreRoot>,
    dictionary_path: Option<PathBuf>,
) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport,
        renderer,
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    eframe::run_native(
        "gui4blockMesh",
        options,
        Box::new(move |_creation_context| {
            let mut app = ViewportApp::new(store_root).with_step_tree();
            if let Some(path) = &dictionary_path {
                app.open_path(path);
            }
            Ok(Box::new(app))
        }),
    )
}

/// Says why the window could not be opened: on the terminal, in a report file and (on
/// Windows) in a message box.
fn report_failed_start(store_root: Option<&StoreRoot>, failures: &[String]) {
    let details = failures.join("\n");
    // Paragraphs are separated by an empty line; start problems are never translated.
    let text = [
        Message::new(report::crash::START_FAILED).english(),
        details,
        Message::new(report::crash::START_FAILED_ADVICE).english(),
    ]
    .join("\n\n");
    eprintln!("{text}");
    let report = store_root.and_then(|root| {
        let folder = root.folder().join(CRASH_REPORT_FOLDER);
        write_crash_report(&folder, &text).ok()
    });
    let where_written = report
        .map(|path| {
            let saved = Message::new(report::crash::MESSAGE_SAVED).with("path", path.display());
            format!("\n\n{}", saved.english())
        })
        .unwrap_or_default();
    show_error_dialog(
        &Message::new(report::crash::START_DIALOG_TITLE).english(),
        &format!("{text}{where_written}"),
    );
}

fn main() -> eframe::Result {
    // Log output of the program and its libraries (graphics adapter, renderer) on the
    // terminal when `RUST_LOG` asks for it, for example `RUST_LOG=info`; silent otherwise.
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("off")).init();
    let mut arguments = std::env::args_os().skip(1);
    let dictionary_path = arguments.next().map(PathBuf::from);
    if dictionary_path
        .as_ref()
        .is_some_and(|p| p.as_os_str() == "--help" || p.as_os_str() == "-h")
    {
        println!("usage: gui4blockMesh [--version] [path/to/blockMeshDict]");
        return Ok(());
    }
    if dictionary_path
        .as_ref()
        .is_some_and(|p| p.as_os_str() == "--version" || p.as_os_str() == "-V")
    {
        println!("{}", gui4blockmesh::app::APP_TITLE);
        return Ok(());
    }
    let store_root = StoreRoot::for_current_user();
    if let Some(root) = &store_root {
        install_crash_report_hook(root.folder().join(CRASH_REPORT_FOLDER));
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(gui4blockmesh::app::APP_TITLE)
        .with_app_id("gui4blockMesh")
        .with_inner_size(INITIAL_WINDOW_SIZE);
    // A broken icon file must never stop the program; the window then has the default one.
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }
    let mut failures = Vec::new();
    let mut last_error = None;
    for renderer in renderers_to_try() {
        match run_with(
            renderer,
            viewport.clone(),
            store_root.clone(),
            dictionary_path.clone(),
        ) {
            Ok(()) => return Ok(()),
            Err(error) => {
                let line = Message::new(report::crash::RENDERER_FAILED)
                    .with("renderer", renderer)
                    .with("error", &error);
                eprintln!("{}", line.english());
                failures.push(format!("{renderer}: {error}"));
                // Without a window system no renderer can help; only renderer errors retry.
                let is_window_system_error = matches!(error, eframe::Error::WinitEventLoop(_));
                last_error = Some(error);
                if is_window_system_error {
                    break;
                }
            }
        }
    }
    report_failed_start(store_root.as_ref(), &failures);
    last_error.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_decodes_to_a_square_of_256_pixels() {
        let icon = eframe::icon_data::from_png_bytes(ICON_PNG).expect("a valid PNG");
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    }
}
