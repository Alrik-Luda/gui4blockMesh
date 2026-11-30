# Building from source

_Last changed: 2026-11-30_

gui4blockMesh is written in Rust with [egui](https://github.com/emilk/egui). The toolchain
version is pinned in `rust-toolchain.toml`; [rustup](https://rustup.rs) installs it on the
first build.

```sh
cargo run --release                                  # welcome screen
cargo run --release -- path/to/system/blockMeshDict  # open a dictionary directly
cargo run --release -- --version
```

On Linux, the build needs the development files of xkbcommon, Wayland, OpenGL and X11
(on Debian and Ubuntu: `libxkbcommon-dev libwayland-dev libgl1-mesa-dev libx11-dev`).

## Checks

Every change must pass:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The key reference in `docs/user/keys.md` is generated from the program; a test fails when
it is out of date. Rewrite it with:

```sh
GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh key_reference
```

## Diagnosing problems on Windows

A Windows release build has no console. Building with the `console` feature keeps one, and
`RUST_LOG` turns on log output, for example which graphics adapter was chosen:

```powershell
cargo build --release --features console
$env:RUST_LOG = "info"; .\target\release\gui4blockMesh.exe
```

On Windows the program draws with DirectX 12, falling back to OpenGL; Vulkan is left out
because some Vulkan drivers crash. `WGPU_BACKEND` (`dx12`, `vulkan`, `gl`) chooses one
explicitly, and `GUI4BLOCKMESH_RENDERER=glow` uses the OpenGL renderer directly.

## Layout

| Path | Purpose |
|---|---|
| `src/` | The application, one folder per component: `app/`, `viewport/`, `selection/`, `editing/`, `ui/`, `input/`, `reports/`, `compatibility/`, `project/` |
| `crates/` | Single-purpose parts without a GUI, listed below (not published separately) |
| `tests/` | Test dictionaries and fixtures |
| `docs/` | Documentation |

| Crate | Does one thing |
|---|---|
| `foam_dict` | Parses, resolves (`$var`, `${var}`, `#include`, `#calc`, and the openfoam.com `#eval` / `${{ }}`) and writes OpenFOAM dictionaries |
| `mesh_model` | The model: points, lines, faces, blocks, patches, grading, relations; commands and undo |
| `geometry` | Geometry entries and surface files (STL, OBJ), nearest points and blockMesh's projections |
| `dialects` | Reading, checking and writing OpenFOAM 14 dictionaries |
| `project_storage` | The settings folder: settings, recent files, per-project records, autosaves |
| `foam_io` | OpenFOAM case files: finding dictionaries, `#include` files, safe writing with a backup |
| `diagnostics` | The report type every part of the program uses |

## Testing against OpenFOAM

A harness meshes the test dictionaries with OpenFOAM 14's blockMesh before and after a
round trip through gui4blockMesh and compares the meshes. It runs where OpenFOAM 14 is
installed and skips elsewhere:

```sh
source /opt/openfoam14/etc/bashrc
cargo test -p dialects --test blockmesh_harness -- --nocapture
cargo test -p dialects --test blockmesh_harness tutorial -- --ignored --nocapture  # all tutorials, slow
```

Results land in `target/tmp/blockmesh_harness/`.
