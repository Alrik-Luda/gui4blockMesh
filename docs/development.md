# Building from source

_Last changed: 2026-12-02_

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

`docs/user/tools.md`, `reference.md`, `glossary.md` and `reports.md` are generated from the
help texts in `crates/text_src/en/help` by `src/user_docs.rs`, which also checks that its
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
| `text_src` | Every text the interface shows, by id, in each language |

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
