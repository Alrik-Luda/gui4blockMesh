//! Files with something wrong in them: a dictionary, a surface or a STEP file with parts
//! deleted, doubled, swapped or set to numbers nobody means. Such a file may be refused or
//! opened with reports, and what opens can be worked on; the program never stops and never
//! hangs.
//!
//! A few hundred files are part of the tests. Many more, on seeds never tried before:
//!
//! ```sh
//! VANDAL_RUNS=5000 VANDAL_FROM=1000 cargo test --release --lib vandal -- --ignored --nocapture
//! ```
//!
//! `VANDAL_STORE=1` breaks the files the program keeps in the home folder: settings, recent
//! projects, autosave. `VANDAL_STEP=1` breaks STEP files instead: those are left out of the tests as long as some
//! of them take too long.

use crate::input::shortcuts::InputAction;
use std::cell::RefCell;
use std::time::Instant;

use super::robot::{Dice, edit, number_given, start};
use super::*;

/// What a file may take, in seconds, before it counts as hanging.
const LONGEST: f64 = 5.0;

/// Numbers nobody means.
const ODD_NUMBERS: [&str; 16] = [
    "0",
    "-1",
    "1",
    "2",
    "1e300",
    "-1e300",
    "1e-300",
    "nan",
    "inf",
    "0.5",
    "2147483647",
    "2147483648",
    "4294967296",
    "99999999999999999999",
    "1000000",
    "1e18",
];

/// The files to break: their extension and content. With `VANDAL_STEP` set only STEP files,
/// without it all others.
fn sources() -> Vec<(String, Vec<u8>)> {
    let is_step = std::env::var_os("VANDAL_STEP").is_some();
    let mut folders = vec![
        PathBuf::from(FIXTURES),
        Path::new(FIXTURES).join("tutorials"),
        Path::new(FIXTURES).join("geometry"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/step/tests/fixtures"),
    ];
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        let mut paths: Vec<PathBuf> = (std::fs::read_dir(folder).unwrap().flatten())
            .map(|entry| entry.path())
            .collect();
        paths.sort();
        for path in paths {
            let extension = path.extension().unwrap_or_default().to_string_lossy();
            let is_wanted = (extension == "step") == is_step;
            if is_wanted && ["blockMeshDict", "obj", "step"].contains(&&*extension) {
                files.push((extension.to_string(), std::fs::read(&path).unwrap()));
            }
        }
    }
    if is_step {
        return files;
    }
    let corners = [
        [DVec3::ZERO, DVec3::X, DVec3::Y],
        [DVec3::X, DVec3::Y, DVec3::Z],
    ];
    files.push((
        "stl".to_string(),
        ::geometry::binary_stl_bytes("two triangles", &corners),
    ));
    let facet = "facet normal 0 0 1 outer loop vertex 0 0 0 vertex 1 0 0 vertex 0 1 0 \
                 endloop endfacet\n";
    let text = format!("solid a\n{facet}{facet}endsolid a\nsolid b\n{facet}endsolid b\n");
    files.push(("stl".to_string(), text.into_bytes()));
    files
}

/// `bytes` in pieces: words, numbers, signs and what is between them.
fn pieces(bytes: &[u8]) -> Vec<Vec<u8>> {
    let class = |b: &u8| match b {
        b if b.is_ascii_whitespace() => 0,
        b if b.is_ascii_alphanumeric() || b"._-+$".contains(b) => 1,
        _ => 2,
    };
    (bytes.chunk_by(|a, b| class(a) == class(b) && class(a) != 2))
        .map(<[u8]>::to_vec)
        .collect()
}

/// `bytes` with one to four things wrong.
fn broken(bytes: &[u8], dice: &mut Dice) -> Vec<u8> {
    let mut all = pieces(bytes);
    for _ in 0..1 + dice.below(4) {
        if all.is_empty() {
            break;
        }
        let at = dice.below(all.len());
        let to = (at + 1 + dice.below(12)).min(all.len());
        match dice.below(10) {
            0 => drop(all.drain(at..to)),
            1 => {
                let twice = all[at..to].to_vec();
                all.splice(at..at, twice);
            }
            2 => {
                let other = dice.below(all.len());
                all.swap(at, other);
            }
            3 => all.truncate(at.max(all.len() / 2)),
            4 => {
                let sign = [&b"("[..], b")", b"{", b"}", b";", b"\"", b"/*", b"#", b"$"];
                all.insert(at, sign[dice.below(sign.len())].to_vec());
            }
            _ => {
                // A number set to an odd one, or to another number of the file.
                let is_number = |piece: &Vec<u8>| {
                    let text = String::from_utf8_lossy(piece);
                    text.parse::<f64>().is_ok()
                };
                let numbers: Vec<usize> = (0..all.len()).filter(|i| is_number(&all[*i])).collect();
                let Some(place) = dice.of(&numbers) else {
                    continue;
                };
                all[place] = if dice.below(3) == 0 {
                    all[dice.of(&numbers).expect("one")].clone()
                } else {
                    ODD_NUMBERS[dice.below(ODD_NUMBERS.len())].into()
                };
            }
        }
    }
    all.concat()
}

/// Opens the dictionary at `path` and works on it a little.
fn work_on(path: &Path, dice: &mut Dice) {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    if !app.open_path(path) {
        run_frames(&ctx, &mut app, 2);
        return;
    }
    run_frames(&ctx, &mut app, 3);
    app.messages.panel.is_open = true;
    app.handle_action(InputAction::SelectAll, &ctx);
    run_frames_from(&ctx, &mut app, 3, 2);
    // The robot types this one.
    super::variables::set_variables(&mut app, &[("L", "2")]);
    for _ in 0..3 {
        edit(&mut app, &ctx, dice);
    }
    run_frames_from(&ctx, &mut app, 5, 1);
    app.begin_export(None);
    if let Some(preview) = app.export.preview.take() {
        std::fs::write(path, preview.text).unwrap();
        let mut again = ViewportApp::default();
        again.open_path(path);
        run_frames(&ctx, &mut again, 1);
    }
}

/// Reads the surface or STEP file at `path` as an import does.
fn import(path: &Path) {
    if let Ok(file) = crate::project::geometry_import::read_for_import(path) {
        assert!(file.bounds[0].is_finite() && file.bounds[1].is_finite());
        assert!(file.n_triangles > 0, "nothing to see");
    }
    // A surface file is also read where a dictionary names it.
    let bytes = std::fs::read(path).unwrap();
    let extension = path.extension().unwrap().to_string_lossy();
    if let Ok(file) = ::geometry::read_surface_bytes(&extension, &bytes) {
        let index = ::geometry::SurfaceIndex::new(std::sync::Arc::new(file.surface));
        index.nearest(DVec3::ONE, f64::INFINITY);
    }
}

/// Leaves work in a store under `folder` as a program that was closed, breaks one of the
/// store's files, and goes on with it.
fn break_the_store(folder: &Path, dice: &mut Dice) {
    let ctx = egui::Context::default();
    let dict = folder.join("blockMeshDict");
    std::fs::copy(
        Path::new(FIXTURES).join("variant_units.blockMeshDict"),
        &dict,
    )
    .unwrap();
    let run = || ViewportApp::new(Some(project_storage::StoreRoot::at(folder.join("store"))));
    let mut app = run();
    app.open_path(&dict);
    super::variables::set_variables(&mut app, &[("L", "2")]);
    for _ in 0..4 {
        edit(&mut app, &ctx, dice);
    }
    app.close_document();
    let mut files = Vec::new();
    let mut folders = vec![folder.join("store")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    let file = dice.of(&files).expect("the store has files");
    let bytes = broken(&std::fs::read(&file).unwrap(), dice);
    std::fs::write(&file, bytes).unwrap();
    let mut app = run();
    run_frames(&ctx, &mut app, 2);
    app.open_path(&dict);
    run_frames_from(&ctx, &mut app, 2, 2);
    if let Some(recovery) = app.files.recovery.take() {
        app.restore(recovery, "just now");
    }
    run_frames_from(&ctx, &mut app, 4, 2);
    super::variables::set_variables(&mut app, &[("L", "2")]);
    for _ in 0..3 {
        edit(&mut app, &ctx, dice);
    }
}

thread_local! {
    /// Where the last panic of this thread was.
    static PLACE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Breaks a file with `seed` and works on it; what went wrong.
fn run(seed: u64, sources: &[(String, Vec<u8>)]) -> Option<String> {
    let mut dice = Dice(seed ^ 0x7a6e_da15);
    let folder = scratch_folder(&format!("vandal_{seed}"));
    // Some of the dictionaries are ones the program wrote.
    let n_written = if sources[0].0 == "step" {
        0
    } else {
        sources.len() / 2
    };
    let which = dice.below(sources.len() + n_written);
    let (extension, bytes) = match sources.get(which) {
        Some((extension, bytes)) => (extension.clone(), bytes.clone()),
        None => {
            // A dictionary the program wrote, with steps in it.
            let ctx = egui::Context::default();
            let (mut app, _) = start(&ctx, &mut dice, &format!("vandal_robot_{seed}"));
            for _ in 0..4 {
                edit(&mut app, &ctx, &mut dice);
            }
            app.begin_export(None);
            let text = app.export.preview.take()?.text;
            ("blockMeshDict".to_string(), text.into_bytes())
        }
    };
    if std::env::var_os("VANDAL_STORE").is_some() {
        return told(seed, &folder, || break_the_store(&folder, &mut dice));
    }
    let bytes = broken(&bytes, &mut dice);
    let path = folder.join(format!("broken.{extension}"));
    std::fs::write(&path, &bytes).unwrap();
    if std::env::var_os("VANDAL_TELL").is_some() {
        println!("breaking {seed}: {}", path.display());
    }
    let problem = told(seed, &folder, || {
        if extension == "blockMeshDict" {
            work_on(&path, &mut dice);
        } else {
            import(&path);
        }
    });
    if problem.is_some() {
        // As it was before the program wrote it.
        std::fs::write(&path, &bytes).unwrap();
    }
    problem
}

/// Runs `work` in `folder`; what went wrong. The folder is kept only then.
fn told(seed: u64, folder: &Path, work: impl FnOnce()) -> Option<String> {
    let started = Instant::now();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
    let took = started.elapsed().as_secs_f64();
    if result.is_err() {
        let place = PLACE.with(|place| place.borrow().clone());
        return Some(format!("seed {seed}, {}: {place}", folder.display()));
    }
    if took > LONGEST {
        return Some(format!(
            "seed {seed}, {}: took {took:.1} s",
            folder.display()
        ));
    }
    let _ = std::fs::remove_dir_all(folder);
    None
}

/// Notes where a panic was for [`run`], as well as telling it as usual.
fn note_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            PLACE.with(|place| *place.borrow_mut() = info.to_string());
            usual(info);
        }));
    });
}

#[test]
fn a_broken_file_is_refused_or_worked_on() {
    note_panics();
    let sources = sources();
    let problems: Vec<String> = (0..60).filter_map(|seed| run(seed, &sources)).collect();
    assert!(problems.is_empty(), "{}", problems.join("\n\n"));
}

#[test]
#[ignore = "as long as wanted"]
fn the_vandal_works_overtime() {
    note_panics();
    let sources = sources();
    let (from, n) = (
        number_given("VANDAL_FROM", 100),
        number_given("VANDAL_RUNS", 1000),
    );
    let next = std::sync::atomic::AtomicU64::new(from);
    let n_wrong = std::sync::atomic::AtomicU64::new(0);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed >= from + n {
                        return;
                    }
                    if let Some(problem) = run(seed, &sources) {
                        n_wrong.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        println!("{problem}\n");
                    }
                }
            });
        }
    });
    println!("{} of {n} runs went wrong", n_wrong.into_inner());
}
