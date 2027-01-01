//! Plays the shots without a window, to see that their scripts still do what the pictures and
//! the tutorials' texts say.

use super::{Stage, Step, scenes};
use crate::app::ViewportApp;
use project_storage::StoreRoot;
use std::path::{Path, PathBuf};

/// The app played on, with its frames counted.
struct Player {
    app: ViewportApp,
    ctx: egui::Context,
    frame: usize,
    modifiers: egui::Modifiers,
    scratch: PathBuf,
}

impl Player {
    /// A fresh app whose cases go into a folder named `name`.
    fn new(name: &str) -> Self {
        let scratch = std::env::temp_dir().join(format!("gui4blockmesh_shots/{name}"));
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).unwrap();
        Self {
            app: ViewportApp::new(Some(StoreRoot::at(scratch.join(".gui4blockMesh")))),
            ctx: egui::Context::default(),
            frame: 0,
            modifiers: egui::Modifiers::NONE,
            scratch,
        }
    }

    /// One frame of the window the pictures are taken of.
    fn draw(&mut self, mut events: Vec<egui::Event>) {
        events.insert(0, egui::Event::ModifiersChanged(self.modifiers));
        let size = egui::Vec2::from(super::WINDOW_SIZE);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(self.frame as f64 * 0.05),
            events,
            ..Default::default()
        };
        self.frame += 1;
        let mut output = self.ctx.run_ui(input, |ui| self.app.show(ui));
        output.textures_delta.clear();
    }

    /// Frames until nothing is under way, a few at least.
    fn settle(&mut self) {
        for n in 0.. {
            self.draw(Vec::new());
            if n >= 3 && !self.app.is_busy() {
                return;
            }
            assert!(n < 5000, "still busy");
            std::thread::sleep(std::time::Duration::from_millis(u64::from(n > 3)));
        }
    }

    /// Does one step of a shot.
    fn play(&mut self, step: &Step) {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/blockMeshDict");
        let mut stage = Stage {
            app: &mut self.app,
            ctx: &self.ctx,
            fixtures: &fixtures,
            scratch: &self.scratch,
        };
        match step {
            Step::Do(action) => action(&mut stage),
            Step::Events(events) => {
                let events = events(&mut stage);
                self.draw(events);
            }
            Step::Hold(modifiers) => self.modifiers = *modifiers,
            Step::Wait(_) | Step::Snap | Step::SnapAs(_) => {}
        }
        self.settle();
    }
}

/// The folder of the tutorials' cases, for the readers.
const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/user/examples");

/// The files below `folder`, by their path in it, without the backups of the export.
fn files_below(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .map(|entry| entry.unwrap().path())
        .flat_map(|path| match path.is_dir() {
            true => files_below(&path),
            false => vec![path],
        })
        .filter(|path| path.extension().is_none_or(|ending| ending != "bak"))
        .collect();
    files.sort();
    files
}

/// How far two numbers may be apart, as a share: where relations shape the curves, as in the
/// turbine, the solver stops a little elsewhere on every system.
const SAME: f64 = 5e-3;

/// The words of a dictionary that are the same on every system. Where a comment of the steps is
/// broken into lines goes by the length of its numbers, the fingerprint of the file by their last
/// digits, and whether the file holds the order of the ids by whether they settle a tie.
fn words(text: &str) -> Vec<String> {
    let whole = text
        .replace("\r\n", "\n")
        .replace("\n// gui4blockMesh + ", " ");
    let lines = (whole.lines()).filter(|line| !line.starts_with("// gui4blockMesh ids "));
    let lines = lines.map(|line| match line.starts_with("// gui4blockMesh steps ") {
        true => line.split(" body ").next().unwrap_or_default(),
        false => line,
    });
    lines
        .flat_map(|line| line.split(|c: char| c.is_whitespace() || "();{}".contains(c)))
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}

/// Where two files say something else: word by word, numbers but for what
/// differs from system to system ([`SAME`]). `None` if they are alike.
fn difference(kept: &str, made: &str) -> Option<String> {
    let (kept, made) = (words(kept), words(made));
    let is_same = |(a, b): (&String, &String)| match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(a), Ok(b)) => (a - b).abs() <= SAME * a.abs().max(1.0),
        _ => a == b,
    };
    let place = kept.iter().zip(&made).position(|pair| !is_same(pair));
    let n_common = kept.len().min(made.len());
    let place = place.or((kept.len() != made.len()).then_some(n_common))?;
    let around =
        |words: &[String]| words[place.saturating_sub(8)..(place + 4).min(words.len())].join(" ");
    Some(format!(
        "\"{}\" became \"{}\"",
        around(&kept),
        around(&made)
    ))
}

/// Compares the cases a shot left in `cases` with those in the examples, or replaces them with
/// `GUI4BLOCKMESH_UPDATE_DOCS` set. The case `repair` starts from an example, so its result is
/// kept as `repair-finished`. Says what is another.
fn compare_with_examples(cases: &Path) -> Vec<String> {
    let mut others = Vec::new();
    for file in files_below(cases) {
        let inside = file.strip_prefix(cases).unwrap().to_str().unwrap();
        let inside = inside.replace('\\', "/");
        let inside = inside.replacen("repair/", "repair-finished/", 1);
        let example = Path::new(EXAMPLES).join(&inside);
        let made = std::fs::read_to_string(&file).unwrap();
        if std::env::var_os("GUI4BLOCKMESH_UPDATE_DOCS").is_some() {
            std::fs::create_dir_all(example.parent().unwrap()).unwrap();
            std::fs::write(&example, &made).unwrap();
        }
        let kept = std::fs::read_to_string(&example).unwrap_or_default();
        others.extend(difference(&kept, &made).map(|what| format!("{inside}: {what}")));
    }
    others
}

#[test]
fn examples_may_differ_as_systems_do_and_no_further() {
    let text = "a 1.5;\n// gui4blockMesh steps 1 digits 12 body abc\n\
                // gui4blockMesh step move x\n// gui4blockMesh + 0.30000000000000004 y 2\n";
    let other = "a 1.5000000000001;\r\n// gui4blockMesh steps 1 digits 12 body def\r\n\
                 // gui4blockMesh step move x 0.3\r\n// gui4blockMesh + y 2\r\n\
                 // gui4blockMesh ids edges 1 (1.1 1.2)\r\n";
    assert_eq!(difference(text, other), None);
    assert!(difference(text, &other.replace("y 2", "y 3")).is_some());
    assert!(difference(text, &other.replace("y 2", "y 2 z")).is_some());
}

/// Plays the tutorials, or the one `SHOT` names. Each asserts at its end that its mesh passes
/// the check.
#[test]
fn every_tutorial_makes_its_example() {
    let only = std::env::var("SHOT").ok();
    let mut others = Vec::new();
    for shot in scenes::all() {
        if !shot.name.starts_with("tutorial-") || only.as_ref().is_some_and(|n| n != shot.name) {
            continue;
        }
        let mut player = Player::new(shot.name);
        for step in &shot.steps {
            player.play(step);
        }
        others.extend(compare_with_examples(&player.scratch.join("cases")));
    }
    let others = others.join("\n");
    assert!(others.is_empty(), "see docs/development.md:\n{others}");
}
