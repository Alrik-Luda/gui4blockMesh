# Building from source

_Last changed: 2026-12-26_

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

### Debug builds

Debug builds keep only file and line numbers, not full debug information
(`[profile.dev] debug = "line-tables-only"` in `Cargo.toml`): panics and backtraces still
name the line, `target/` stays much smaller and links are faster. To step through the code
in a debugger with variables shown, build with full debug information for that session:
`CARGO_PROFILE_DEV_DEBUG=true cargo build`. On Linux, Rust links with LLD by default
(since 1.90), so no linker setting is needed.

## Checks

Every change must pass:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CI does the same on Linux, macOS and Windows, before each release and for every pull request.

The user documentation lives in one folder per language: `docs/user/en`, `docs/user/de`; the
English pictures are in `docs/user/images`, the German ones in `docs/user/images/de`. The key reference in `docs/user/<code>/keys.md` is
generated from the program; a test fails when it is out of date. Rewrite it with:

```sh
GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh key_reference
```

`tools.md`, `reference.md`, `glossary.md` and `reports.md` in each language folder are generated
from the help texts in `crates/text_src/<code>/help` by `src/user_docs.rs`, which also checks that its
outline lists every window and command once, that every picture is used, and that links
between the user docs reach an anchor. Change the help texts, not these pages, and rewrite
them with:

```sh
GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test -p gui4blockmesh user_docs
```

A new window or command needs a place in the outline (`SECTIONS` in `src/user_docs.rs`); a
new control with a help entry goes into `OPTIONS` under its window, paired with the label it
shows (or with a `title:` in its entry when it has no label), or into `NOT_OPTIONS`; a new
picture in `tools.md` needs its caption in `labels/user_docs/picture.md`.

The help coverage table in `docs/help-coverage.md` works the same way. Rewrite it after
adding or changing help texts with:

```sh
GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test --test help_coverage
```

### Longer runs

Two tests do at random what nobody thinks of. A few of their runs are part of the tests; many
more are worth it after larger changes:

```sh
# Random edits; steps, undo and the written file must agree with the mesh after each.
ROBOT_RUNS=500 ROBOT_FROM=1000 ROBOT_EDITS=25 cargo test --release --lib robot -- --ignored --nocapture
# Files with parts deleted, doubled or set to odd numbers; none may stop the program.
VANDAL_RUNS=5000 VANDAL_FROM=1000 cargo test --release --lib vandal -- --ignored --nocapture
```

`edit_times` measures how long edits take: `PERF_SIZES="4 8 16" cargo test --release --lib
edit_times -- --ignored --nocapture`.

## Licences of the libraries

Every release archive contains `THIRD-PARTY-LICENSES.txt`, the licence texts of the libraries
and fonts inside the program. The release workflow writes it; to see it, run:

```sh
python3 licensing/third_party_licenses.py target/THIRD-PARTY-LICENSES.txt
```

It needs no care when libraries change: the texts are copied from the packages Cargo
downloaded. It stops when a library ships no licence text and its licence needs one with a
copyright line (MIT, for example); the script's own text says how the file is put together.
Which licences are allowed is set in `deny.toml`.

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

`GUI4BLOCKMESH_LOG_POINTER=1` prints a line for every create command (Alt+V and the like):
the pointer position the 3D view reported, the one remembered from before, the pivot, and
where the new geometry went. It is for the case where new points land at the origin or on
the last point instead of under the cursor:

```powershell
cargo build --release --features console
$env:GUI4BLOCKMESH_LOG_POINTER = "1"; .\target\release\gui4blockMesh.exe
```

## Layout

| Path | Purpose |
|---|---|
| `src/` | The application, one folder per component: `app/`, `viewport/`, `selection/`, `editing/`, `ui/`, `input/`, `reports/`, `compatibility/`, `project/` |
| `crates/` | Single-purpose parts without a GUI, listed below (not published separately) |
| `tests/` | Test dictionaries and fixtures |
| `docs/` | Documentation |
| `licensing/` | The script that collects the licence texts of the libraries for a release |

| Crate | Does one thing |
|---|---|
| `foam_dict` | Parses, resolves (`$var`, `${var}`, `#include`, `#calc`, and the openfoam.com `#eval` / `${{ }}`) and writes OpenFOAM dictionaries |
| `mesh_model` | The model: points, lines, faces, blocks, patches, grading, relations; commands and undo |
| `geometry` | Geometry entries and surface files (STL, OBJ), nearest points and blockMesh's projections |
| `step` | STEP files: their solids, surfaces and assemblies, and the triangles they become |
| `dialects` | Reading, checking and writing OpenFOAM 14 dictionaries |
| `mesh_quality` | The cells blockMesh would make, and the quality checkMesh would report for them |
| `project_storage` | The settings folder: settings, recent files, per-project records, autosaves |
| `foam_io` | OpenFOAM case files: finding dictionaries, `#include` files, safe writing with a backup |
| `diagnostics` | The report type every part of the program uses |
| `text_src` | Every text the interface shows, by id, in each language, and how numbers are written for it |

### Where things live

Every part may use the parts below it, never above; `tests/layering.rs` checks it (the
crates by their `Cargo.toml`, the components by the `crate::…` paths their code names; test
code may use anything).

| Layer | Parts | Must not contain |
|---|---|---|
| Crates, from the bottom | `text_src`; `foam_dict`, `geometry`, `step`; `foam_io`, `mesh_model`; `diagnostics`, `project_storage`; `dialects`; `mesh_quality` | egui; file access except in `foam_io` and `project_storage` |
| Selection and platform | `src/selection`, `src/compatibility` | egui |
| Editing | `src/editing`: every change to the model as commands | egui, drawing |
| The open dictionary | `src/project`: reading, checking, writing, the session | egui |
| Drawing | `src/viewport`, `src/ui`, `src/reports`, `src/input`, which may use one another | model changes (they call `editing`) |
| The application | `src/app`: state, dialogs, the frame | model arithmetic (it calls `editing`) |

Every error and report reaches the user through `text_src`; every number shown or typed
goes through `text_src::numbers`.

### How the code is kept in shape

A limit is a reason to look, not to cut: code is split only if both halves make sense by
themselves. `tests/limits.rs` checks the first four; what is longer is on its lists, which may
only get shorter.

| Criterion | Limit |
|---|---|
| One function, one job | 100 lines; more only for plain lists, such as one line per command |
| One file, one topic | 800 lines without its tests; above 1000 it is split, or the reason is noted |
| Nesting | 6 levels |
| Parameters | 6, then they are grouped into a type |
| Said once | the same logic or number stands in one place |
| No dead paths | code the program cannot reach is removed |
| Layers | windows show and ask; what is calculated stands in `editing` or a crate and works without a screen |
| No silent failure | every `expect` says why it cannot happen; everything else is a proper report |
| Names and docs | a name says its purpose, a docstring what and why, and both match the code |

## Texts

Every text the interface shows is written in `crates/text_src/<language>/` and named in
code by id; the format is described in `crates/text_src/README.md`. The build turns the
English entries into id constants and stops on any malformed entry, and
`tests/text_in_code.rs` fails on a text typed into the code and on an entry nothing refers
to. A new text therefore gets its entry first:

- fixed text of widgets and menus: `text_src::label(labels::family::NAME)`;
- hover texts: `text_src::tip(help::family::NAME)`, or the `HelpHover` helpers in
  `src/ui/help`, which also give the longer hint and the Help window entry;
- reports, notices and failure texts: a `Message<ReportId>`, an id with values. Give
  counted phrases and reasons as texts (`with_text`), never as words joined in code, and
  use `diagnostics::joined_sentences` for a report of several sentences;
- undo step names and texts that change with the state (status bar, window summaries):
  `status::...` ids.

## Testing against OpenFOAM

A harness meshes the test dictionaries with OpenFOAM 14's blockMesh before and after a
round trip through gui4blockMesh and compares the meshes. It runs where OpenFOAM 14 is
installed and skips elsewhere:

```sh
source /opt/openfoam14/etc/bashrc
cargo test -p dialects --test blockmesh_harness -- --nocapture
cargo test -p dialects --test blockmesh_harness tutorial -- --ignored --nocapture  # all tutorials, slow
```

Run it as an ordinary user: OpenFOAM refuses to compile `#calc` for root, so as root the
case with macros fails and the one with written expressions is skipped.

Results land in `target/tmp/blockmesh_harness/`.

## Screenshots for the user docs

The pictures in `docs/user/images` are taken by the program itself: the `screenshots` binary
(feature `screenshots`) opens the test dictionaries, plays the steps of each shot
(`src/app/screenshots/scenes.rs`) and saves what it draws. On Linux without a screen it runs
under Xvfb with software OpenGL:

```sh
cargo build --features screenshots --bin screenshots
mkdir -p /tmp/shots-home
LIBGL_ALWAYS_SOFTWARE=1 HOME=/tmp/shots-home \
  xvfb-run -a -s "-screen 0 1400x900x24" target/debug/screenshots              # all shots
LIBGL_ALWAYS_SOFTWARE=1 HOME=/tmp/shots-home \
  xvfb-run -a -s "-screen 0 1400x900x24" target/debug/screenshots tools-split  # some, by name
```

`HOME` points to a scratch folder: the shots copy the dictionaries into its `cases` folder
and keep their settings in its `.gui4blockMesh`, wiped before every shot, so nothing of
your own settings shows. The pictures in the repository were taken with `HOME=/home/user`,
which is the path they show. If anything in the windows change during development, the script
can be run again and the new shots will be committed.

The pictures are in two folders. `images/tools/` holds the pictures of the tools, named
after their shot, for `tools.md` and the getting-started page. `images/workflow/` holds the
step pictures of the workflows, named `<workflow>-<index>-<operation>.png`, such as
`basic-01-new.png`: each workflow is one shot chain on one model that grows from step to
step (`Step::SnapAs`), and a moment that both pages show is saved into both folders. A shot
can also hold modifier keys (`Step::Hold`). Every picture is used by a page in
`docs/user`, which a test checks.

With `SCREENSHOT_LANGUAGE=de` the binary shows German windows and writes into the same folders
below `images/de/`, which the German pages show. When a picture changes, take both.

The tutorials' shots (`src/app/screenshots/scenes/tutorials`) write into `images/tutorial/`. They
build their meshes with the functions of `scenes/kit.rs`, which make the edits a reader makes. A
test plays them without a window (`src/app/screenshots/headless.rs`), asserts that each mesh
passes the check, and compares what they export with the cases in `docs/user/examples`. After a
wanted change, write the examples anew and look at the difference:

```sh
GUI4BLOCKMESH_UPDATE_DOCS=1 cargo test --release --lib every_tutorial
SHOT=tutorial-nozzle cargo test --release --lib every_tutorial   # only one
```

`tests/doc_links.rs` checks that links and pictures of the user docs are there, and that both
languages of the tutorials show every picture. When a step of a tutorial changes, change its text
in both languages.
