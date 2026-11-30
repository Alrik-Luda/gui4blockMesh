//! Build script: gives the Windows executable its icon. Does nothing for other targets.

/// The icon file, with the sizes Windows shows in Explorer and the taskbar.
const ICON_PATH: &str = "assets/icon/gui4blockMesh.ico";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON_PATH}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon(ICON_PATH);
        resource
            .compile()
            .expect("the icon resource of the Windows executable could not be built");
    }
}
