//! A robot user: random edits through the program's own tools, on small meshes and on the
//! test dictionaries, with what must hold after every one of them:
//!
//! - nothing in the model names an element that is gone;
//! - carrying out all steps again gives the mesh as it is;
//! - undoing everything gives the start, redoing everything the end;
//! - suppressing a step and bringing it back changes nothing;
//! - the written file, read again, gives the same mesh and the same steps, and is written the
//!   same once more.
//!
//! A few runs are part of the tests. Many more, on seeds never tried before:
//!
//! ```sh
//! ROBOT_RUNS=500 ROBOT_FROM=1000 ROBOT_EDITS=25 \
//!     cargo test --release --lib robot -- --ignored --nocapture
//! ```
//!
//! With `ROBOT_KEEP=folder` each last mesh is kept there, for blockMesh to say what it thinks.

use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use std::fmt::Write;

use super::step_tree::{active, app_with_tree, exported};
use super::*;
use crate::app::relations::RelationButton;
use crate::app::step_tree::Typed;
use crate::app::transform::Placement;
use crate::editing::patches::PatchTarget;
use crate::editing::steps::{StepAction, StepOutcome};
use crate::editing::templates::TemplateKind;
use crate::input::shortcuts::EdgeShapeChoice;
use crate::input::shortcuts::ReplicateKind;
use mesh_model::{BlockMeshModel, LineShape, PatchType, VertexId};

/// Random numbers that are the same for the same seed (splitmix64).
pub(super) struct Dice(pub(super) u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number below `n`.
    pub(super) fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    /// One of `items`.
    pub(super) fn of<T: Clone>(&mut self, items: &[T]) -> Option<T> {
        (!items.is_empty()).then(|| items[self.below(items.len())].clone())
    }

    /// A round number from -2 to 2, sometimes an odd one.
    fn length(&mut self) -> f64 {
        match self.below(8) {
            0 => 0.137,
            1 => -1.0 / 3.0,
            _ => (self.below(9) as f64 - 4.0) / 2.0,
        }
    }

    fn vector(&mut self) -> DVec3 {
        match self.below(3) {
            0 => DVec3::new(self.length(), self.length(), self.length()),
            1 => DVec3::X * self.length(),
            _ => DVec3::Z * self.length(),
        }
    }
}

fn model(app: &ViewportApp) -> &BlockMeshModel {
    &app.document().expect("open").model
}

/// Everything of the model that counts, a line for each element.
fn written_out(m: &BlockMeshModel) -> String {
    let mut out = String::new();
    m.iter_vertices()
        .for_each(|v| writeln!(out, "{v:?}").unwrap());
    m.iter_lines().for_each(|v| writeln!(out, "{v:?}").unwrap());
    m.iter_faces().for_each(|v| writeln!(out, "{v:?}").unwrap());
    m.iter_blocks()
        .for_each(|v| writeln!(out, "{v:?}").unwrap());
    m.iter_patches()
        .for_each(|v| writeln!(out, "{v:?}").unwrap());
    let s = m.settings();
    writeln!(out, "{:?}\n{:?}", s.relations, s.locks).unwrap();
    writeln!(out, "{:?}\n{:?}", s.references, s.variables).unwrap();
    writeln!(out, "{:?}\n{:?}", s.point_expressions, s.cell_expressions).unwrap();
    writeln!(out, "{:?}\n{:?}", s.patch_order, s.non_conformal).unwrap();
    writeln!(out, "{:?}\n{:?}", s.patch_degenerate_faces, s.geometry).unwrap();
    writeln!(out, "{:?}\n{:?}", s.merge_patch_pairs, s.default_patch).unwrap();
    out
}

/// True if two lines of a dictionary say the same: their numbers may differ in the last
/// digits, and the fingerprint of the file with them.
fn is_same_line(a: &str, b: &str) -> bool {
    let words = |line: &str| -> Vec<String> {
        let line = line.replace(['(', ')', ';', '='], " ");
        line.split_whitespace().map(ToString::to_string).collect()
    };
    if a == b || (a.starts_with("// gui4blockMesh steps") && b.starts_with(&a[..24])) {
        return true;
    }
    let (a, b) = (words(a), words(b));
    let is_same = |(a, b): (&String, &String)| {
        let numbers = (a.parse::<f64>(), b.parse::<f64>());
        a == b || matches!(numbers, (Ok(a), Ok(b)) if (a - b).abs() <= 1e-9 * a.abs().max(1.0))
    };
    // An edge or a loose face may run the other way round.
    let sorted = |words: &[String]| {
        let mut words = words.to_vec();
        words.sort();
        words
    };
    a.len() == b.len() && (a.iter().zip(&b).all(is_same) || sorted(&a) == sorted(&b))
}

/// [`difference`] of two dictionaries but for the order of faces and curves.
fn difference_of_files(a: &str, b: &str) -> Option<String> {
    let sorted = |text: &str| {
        let mut lines: Vec<&str> = text.lines().collect();
        // Faces and curves, not the points and blocks.
        let is_face = |line: &str| {
            let is_listed = |start: &str| (line.trim_start()).starts_with(start);
            line.starts_with("            (")
                || line.starts_with("    ") && !["(", "hex", "type"].into_iter().any(is_listed)
        };
        for run in lines.chunk_by_mut(|a, b| is_face(a) && is_face(b)) {
            run.sort_unstable();
        }
        lines.join("\n")
    };
    difference(a, b).and_then(|_| difference(&sorted(a), &sorted(b)))
}

/// The first line that differs, from both.
fn difference(a: &str, b: &str) -> Option<String> {
    if a == b {
        return None;
    }
    let short = |line: &str| line.chars().take(900).collect::<String>();
    let mut others = b.lines();
    for line in a.lines() {
        let other = others.next().unwrap_or("<nothing>");
        if !is_same_line(line, other) {
            return Some(format!("\n   {}\n   {}", short(line), short(other)));
        }
    }
    let other = others.next()?;
    Some(format!("\n   <nothing>\n   {}", short(other)))
}

/// What the model names but does not have.
fn loose_ends(m: &BlockMeshModel) -> Vec<String> {
    let mut found = Vec::new();
    let mut want = |is_there: bool, what: String| {
        if !is_there {
            found.push(what);
        }
    };
    let has = |id: &VertexId| m.vertex(*id).is_some();
    for (id, vertex) in m.iter_vertices() {
        want(
            vertex.world_position.is_finite(),
            format!("{id:?} is nowhere"),
        );
    }
    for (id, line) in m.iter_lines() {
        want(
            has(&line.start) && has(&line.end),
            format!("ends of {id:?}"),
        );
        want(line.start != line.end, format!("{id:?} is a point"));
        if let LineShape::ArcThroughPoint(p) = line.shape {
            want(p.is_finite(), format!("the arc of {id:?} is nowhere"));
        }
    }
    let mut pairs = std::collections::BTreeSet::new();
    for (id, line) in m.iter_lines() {
        let pair = (line.start.min(line.end), line.start.max(line.end));
        want(pairs.insert(pair), format!("{id:?} doubles another"));
    }
    for (id, face) in m.iter_faces() {
        want(face.vertices.iter().all(has), format!("corners of {id:?}"));
    }
    for patch in m.iter_patches() {
        for face in &patch.faces {
            want(
                m.face(*face).is_some(),
                format!("{face:?} of patch {}", patch.name),
            );
        }
    }
    for (id, block) in m.iter_blocks() {
        want(block.vertices.iter().all(has), format!("corners of {id:?}"));
        want(
            block.cells.iter().all(|n| *n > 0),
            format!("cells of {id:?}"),
        );
    }
    // A block has all its faces and edges, a face its edges.
    let mut loops: Vec<(String, Vec<VertexId>)> = Vec::new();
    for (id, block) in m.iter_blocks() {
        for corners in mesh_model::hex_face_loops(&block.vertices) {
            if corners.len() >= 3 {
                want(
                    m.find_face_by_loop(&corners).is_some(),
                    format!("face {corners:?} of {id:?}"),
                );
            }
            loops.push((format!("{id:?}"), corners));
        }
    }
    loops.extend((m.iter_faces()).map(|(id, f)| (format!("{id:?}"), f.vertices.clone())));
    for (of, corners) in loops {
        for (i, a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            want(
                *a == b || m.find_line_between(*a, b).is_some(),
                format!("edge {a:?} {b:?} of {of}"),
            );
        }
    }
    let s = m.settings();
    for relation in &s.relations {
        let is_whole = relation.edges.iter().all(|e| m.line(*e).is_some())
            && relation.points.iter().all(has)
            && (relation.plane.iter()).all(|p| s.references.iter().any(|r| r.name == *p));
        want(is_whole, format!("elements of {relation:?}"));
    }
    want(
        s.point_expressions.keys().all(has),
        "point of a variable".into(),
    );
    let is_block = |id: &mesh_model::BlockId| m.block(*id).is_some();
    want(
        s.cell_expressions.keys().all(is_block),
        "block of a variable".into(),
    );
    for couple in &s.non_conformal.couples {
        for name in [&couple.owner_patch, &couple.neighbour_patch] {
            want(m.patch(name).is_some(), format!("patch {name} of a couple"));
        }
    }
    found
}

/// Picks up to `most` random elements of `kind`; how many.
fn pick(app: &mut ViewportApp, dice: &mut Dice, kind: ElementKind, most: usize) -> usize {
    let mut all = app.scene.elements_of(kind);
    let mut keys = Vec::new();
    for _ in 0..1 + dice.below(most) {
        if all.is_empty() {
            break;
        }
        keys.push(all.swap_remove(dice.below(all.len())));
    }
    if keys.is_empty() {
        app.pick.selection.clear();
    } else {
        app.select_explicitly(kind, &keys);
    }
    keys.len()
}

const KINDS: [ElementKind; 4] = [
    ElementKind::Point,
    ElementKind::Line,
    ElementKind::Face,
    ElementKind::Block,
];

/// Undoes or redoes `n` steps and waits for it.
fn go(app: &mut ViewportApp, ctx: &egui::Context, is_undo: bool, n: usize) {
    app.request_history_steps(is_undo, n, 0.0);
    while app.is_busy() {
        app.poll_history_job(ctx);
        std::thread::yield_now();
    }
}

/// One random edit; what it was.
pub(super) fn edit(app: &mut ViewportApp, ctx: &egui::Context, dice: &mut Dice) -> String {
    let any = |dice: &mut Dice| KINDS[dice.below(4)];
    match dice.below(30) {
        0..=2 => {
            let kind = any(dice);
            let n = pick(app, dice, kind, 3);
            let by = dice.vector();
            app.move_selection_by(by, Placement::Dragged);
            format!("move {n} {kind:?} by {by}")
        }
        3 | 4 => {
            let kind = any(dice);
            let n = pick(app, dice, kind, 2);
            let tool = [MouseTool::Rotate, MouseTool::Scale][dice.below(2)];
            app.pick.mouse_tool = tool;
            app.sync_tool_step();
            if app.tool_total().is_some() {
                let text = if tool == MouseTool::Rotate {
                    ["90", "30", "-45", "360"][dice.below(4)]
                } else {
                    ["2", "0.5", "-1", "1.3"][dice.below(4)]
                };
                let axis = dice.below(3);
                app.type_in_tool(tool, axis, text);
                app.pick.mouse_tool = MouseTool::Select;
                app.sync_tool_step();
                return format!("{tool:?} {n} {kind:?} by {text} about/along {axis}");
            }
            app.pick.mouse_tool = MouseTool::Select;
            "nothing to turn".into()
        }
        5..=7 => {
            let n = pick(app, dice, ElementKind::Face, 2);
            app.handle_action(InputAction::ExtrudeFaces, ctx);
            format!("extrude {n} faces")
        }
        8 => {
            let kind = any(dice);
            let n = pick(app, dice, kind, 2);
            app.handle_action(InputAction::DeleteSelection, ctx);
            format!("delete {n} {kind:?}")
        }
        9 | 10 => {
            let n = pick(app, dice, ElementKind::Block, 2);
            let mode = [
                ReplicateKind::Mirror,
                ReplicateKind::Linear,
                ReplicateKind::Polar,
            ][dice.below(3)];
            app.open_replicate_window(mode);
            let copies = 1 + dice.below(3) as u32;
            if let Some(window) = &mut app.windows.replicate {
                window.copies = copies;
                window.is_one_instance = dice.below(2) == 0;
                window.is_full_rotation = dice.below(2) == 0;
                window.point += dice.vector();
            }
            app.apply_replicate_window();
            app.windows.replicate = None;
            format!("{mode:?} {n} blocks, {copies} copies")
        }
        11 => {
            let n = pick(app, dice, ElementKind::Face, 2);
            app.open_revolve_window();
            if let Some(window) = &mut app.windows.revolve {
                window.segments = 1 + dice.below(3) as u32;
                window.angle_deg = [30.0, 90.0][dice.below(2)];
                window.point += dice.vector();
            }
            app.apply_revolve_window();
            app.windows.revolve = None;
            format!("revolve {n} faces")
        }
        12 | 13 => {
            let Some(key) = dice.of(&app.scene.elements_of(ElementKind::Line)) else {
                return "no edge to cut".into();
            };
            let cuts = 1 + dice.below(2) as u32;
            let fraction = [0.5, 0.25, 0.8][dice.below(3)];
            app.take_subdivision((key[0], key[1]), cuts, fraction);
            format!("cut {key:?} {cuts} times at {fraction}")
        }
        14 | 15 => {
            let n = pick(app, dice, ElementKind::Line, 2);
            let choice = [
                EdgeShapeChoice::Arc,
                EdgeShapeChoice::Spline,
                EdgeShapeChoice::PolyLine,
                EdgeShapeChoice::BSpline,
                EdgeShapeChoice::Straight,
            ][dice.below(5)];
            app.handle_action(InputAction::SetEdgeShape(choice), ctx);
            format!("{choice:?} for {n} edges")
        }
        16 | 17 => {
            pick(app, dice, ElementKind::Block, 1);
            app.open_block_window();
            let axis = dice.below(3);
            let cells = 1 + dice.below(12) as u32;
            if let Some(window) = &mut app.windows.block {
                window.counts[axis] = cells;
                window.links[axis] = None;
            }
            app.apply_block_window();
            app.windows.block = None;
            format!("{cells} cells along {axis}")
        }
        18 => {
            let n = pick(app, dice, ElementKind::Block, 2);
            app.handle_action(InputAction::JoinBlocks, ctx);
            format!("join {n} blocks")
        }
        19 => {
            let n = pick(app, dice, ElementKind::Point, 2);
            app.open_merge_window();
            if let Some(window) = &mut app.windows.merge {
                window.how = dice.below(2);
            }
            app.apply_merge_window();
            app.windows.merge = None;
            format!("merge {n} points")
        }
        20 | 21 => {
            let n = pick(app, dice, ElementKind::Face, 3);
            let faces: Vec<_> = app
                .pick
                .selection
                .explicit(ElementKind::Face)
                .iter()
                .cloned()
                .collect();
            let name = ["inlet", "outlet", "walls"][dice.below(3)];
            let target = if model(app).patch(name).is_some() {
                PatchTarget::Existing(name.into())
            } else {
                PatchTarget::New {
                    name: name.into(),
                    patch_type: PatchType::Patch,
                    groups: Vec::new(),
                }
            };
            app.assign_faces_to(&faces, target);
            format!("{n} faces into {name}")
        }
        22 | 23 => {
            let kind = any(dice);
            let n = pick(app, dice, kind, 3);
            let Some(button) = dice.of(&app.applicable_relation_buttons()) else {
                return format!("no relation for {n} {kind:?}");
            };
            app.add_relation_button(button);
            match button {
                RelationButton::Kind(kind) => format!("relation {kind:?}"),
                RelationButton::Faces(_) => "relation of faces".into(),
            }
        }
        24 => {
            let kind = any(dice);
            let n = pick(app, dice, kind, 2);
            app.handle_action(InputAction::LockInPlace, ctx);
            format!("lock {n} {kind:?}")
        }
        25 => {
            let n = app.history.edits.steps().steps().len();
            if n == 0 {
                return "no step".into();
            }
            let index = dice.below(n);
            let is_off = app.history.edits.steps().steps()[index].is_suppressed;
            app.suppress_step(index, !is_off);
            format!("step {index} {}", if is_off { "on" } else { "off" })
        }
        26 => {
            let expression = ["1", "3", "0.5"][dice.below(3)];
            app.apply_variable_edit(variables_window::VariableEdit::Expression(
                0,
                expression.into(),
            ));
            format!("the first variable is {expression}")
        }
        27 => type_in_a_step(app, dice),
        28 => {
            app.settings.overrides.merges_coincident_points = Some(false);
            app.pick.selection.clear();
            app.open_split_window();
            app.apply_split_window();
            app.windows.split = None;
            app.settings.overrides.merges_coincident_points = None;
            "split".into()
        }
        _ => {
            pick(app, dice, ElementKind::Block, 1);
            app.handle_action(InputAction::ReorderVertices, ctx);
            "reorder".into()
        }
    }
}

/// Another place for a corner of a step, or another depth of an extrusion.
fn type_in_a_step(app: &mut ViewportApp, dice: &mut Dice) -> String {
    let n = app.history.edits.steps().steps().len();
    let index = dice.below(n);
    let Some(step) = app.history.edits.steps().steps().get(index) else {
        return "no step".into();
    };
    if step.outcome != StepOutcome::Active {
        return "a step that is off".into();
    }
    let read = |app: &ViewportApp, text: &str| {
        let unit = crate::ui::number_field::FieldUnit::Length;
        crate::ui::number_field::read(&app.field_variables(), text, unit).expect("a number")
    };
    let text = ["0.7", "$L * 2", "-1.5", "3"][dice.below(4)];
    let typed = match &step.action {
        StepAction::Extrude { .. } => Typed::Depth(read(app, text)),
        action => {
            let own: Vec<usize> = (action.corners().iter().enumerate())
                .filter(|(_, corner)| corner.placed.is_some())
                .map(|(i, _)| i)
                .collect();
            match dice.of(&own) {
                Some(corner) => Typed::Coordinate(corner, dice.below(3), read(app, text)),
                None => return "a step without a place".into(),
            }
        }
    };
    app.take_typed(index, typed);
    format!("step {index} gets {text}")
}

/// What must hold now and does not.
fn broken_promise(
    app: &mut ViewportApp,
    ctx: &egui::Context,
    dice: &mut Dice,
    name: &str,
    is_thorough: bool,
) -> Option<String> {
    let loose = loose_ends(model(app));
    if !loose.is_empty() {
        return Some(format!("loose ends: {loose:?}"));
    }
    let now = written_out(model(app));
    let (tree, made) = app.history.edits.steps().redone(model(app));
    if let Some(difference) = difference(&now, &written_out(&made)) {
        return Some(format!("the steps again give another mesh: {difference}"));
    }
    if tree.steps() != app.history.edits.steps().steps() {
        return Some("the steps again are other steps".into());
    }
    if !is_thorough {
        return None;
    }

    // A step off and on again.
    let n = app.history.edits.steps().steps().len();
    if n > 0 {
        let index = dice.below(n);
        if app.history.edits.steps().steps()[index].outcome == StepOutcome::Active {
            app.suppress_step(index, true);
            let loose = loose_ends(model(app));
            if !loose.is_empty() {
                return Some(format!("step {index} off leaves loose ends: {loose:?}"));
            }
            app.suppress_step(index, false);
            if let Some(difference) = difference(&now, &written_out(model(app))) {
                return Some(format!("step {index} off and on: {difference}"));
            }
            go(app, ctx, true, 2);
            if let Some(difference) = difference(&now, &written_out(model(app))) {
                return Some(format!("step {index} off and on, undone: {difference}"));
            }
        }
    }

    // Everything undone and redone.
    let n_done = app.history.edits.position();
    go(app, ctx, true, n_done);
    let start = written_out(model(app));
    go(app, ctx, false, n_done);
    if let Some(difference) = difference(&now, &written_out(model(app))) {
        return Some(format!("undone and redone: {difference}"));
    }
    go(app, ctx, true, n_done);
    if let Some(difference) = difference(&start, &written_out(model(app))) {
        return Some(format!("undone twice: {difference}"));
    }
    go(app, ctx, false, n_done);

    // Written and read again.
    app.begin_export(None);
    let text = app.export.preview.take()?.text;
    let path = scratch_folder(name).join("blockMeshDict");
    std::fs::write(&path, &text).expect("written");
    let mut back = ViewportApp::default();
    if !back.open_path(&path) {
        return Some(format!("cannot be opened again: {:?}", back.notice_text()));
    }
    if active(&back) != active(app) {
        return Some(format!(
            "other steps after reopening ({:?}): {:?} {:?}, {:?}",
            back.notice_text(),
            active(app),
            active(&back),
            path
        ));
    }
    let steps = app.history.edits.steps().steps();
    if (steps.iter()).any(|step| matches!(step.action, StepAction::Relate(_))) {
        // Solving relations again may end a little beside where it did.
        return None;
    }
    let again = exported(&mut back);
    if let Some(difference) = difference_of_files(&text, &again) {
        return Some(format!(
            "written again, another file ({path:?}): {difference}"
        ));
    }
    None
}

/// The mesh run `seed` starts with.
pub(super) fn start(ctx: &egui::Context, dice: &mut Dice, name: &str) -> (ViewportApp, String) {
    match dice.below(4) {
        0 => {
            // Those that open, and are not so large that the robot only waits.
            let fixtures: Vec<PathBuf> = (super::step_opened::dictionaries().into_iter())
                .filter(|path| std::fs::metadata(path).is_ok_and(|file| file.len() < 12_000))
                .collect();
            loop {
                let file = &fixtures[dice.below(fixtures.len())];
                let path = scratch_folder(name).join("blockMeshDict");
                std::fs::copy(file, &path).expect("copied");
                let mut app = ViewportApp::default();
                if app.open_path(&path) && !app.history.edits.steps().steps().is_empty() {
                    super::variables::set_variables(&mut app, &[("L", "2")]);
                    let file = file.strip_prefix(FIXTURES).unwrap_or(file);
                    return (app, file.display().to_string());
                }
            }
        }
        1 => {
            let mut app = app_with_tree(ctx, name);
            let kind = TemplateKind::ALL[dice.below(12)];
            app.open_template_window();
            let window = app.windows.template.as_mut().expect("open");
            window.kind = kind;
            window.size.scale = kind.default_scale();
            app.insert_template();
            (app, format!("{kind:?}"))
        }
        _ => {
            let mut app = app_with_tree(ctx, name);
            super::step_tree::draw_box(&mut app);
            (app, "a box".into())
        }
    }
}

/// Writes `m` into a folder of `ROBOT_KEEP`, if that is set, to see whether blockMesh agrees with
/// the program: with its errors in `checks`, none for a mesh it finds good.
fn keep_for_blockmesh(m: &BlockMeshModel, name: &str) {
    let Some(folder) = std::env::var_os("ROBOT_KEEP") else {
        return;
    };
    let of = |severity: diagnostics::Severity| -> String {
        let reports = crate::project::check_reports(m);
        let texts = (reports.iter().filter(|report| report.severity == severity))
            .map(|report| report.message.to_string() + "\n");
        texts.collect()
    };
    let written = dialects::Dialect::write(
        &dialects::openfoam14::OpenFoam14,
        m,
        &dialects::ExportOptions::default(),
    );
    if let Ok(written) = written {
        let folder = Path::new(&folder).join(name);
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("blockMeshDict"), written.text).expect("written");
        std::fs::write(folder.join("checks"), of(Severity::Error)).expect("written");
        std::fs::write(folder.join("warnings"), of(Severity::Warning)).expect("written");
    }
}

/// Lets the robot make `n_edits` edits from `seed` on; what went wrong, with all edits.
fn run(seed: u64, n_edits: usize) -> Option<String> {
    let ctx = egui::Context::default();
    let mut dice = Dice(seed);
    let name = format!("robot_{seed}");
    let mut done = Vec::new();
    let mut slowest = (0.0, String::new());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (mut app, what) = start(&ctx, &mut dice, &name);
        done.push(what);
        for k in 0..n_edits {
            done.push("?".into());
            let started = std::time::Instant::now();
            let what = edit(&mut app, &ctx, &mut dice);
            let took = started.elapsed().as_secs_f64();
            if took > slowest.0 {
                slowest = (
                    took,
                    format!("{what}, {} blocks", model(&app).iter_blocks().count()),
                );
            }
            *done.last_mut().expect("one") = what;
            let is_thorough = k % 6 == 5 || k + 1 == n_edits;
            let problem = broken_promise(&mut app, &ctx, &mut dice, &name, is_thorough);
            if problem.is_some() {
                return problem;
            }
            // Large meshes only take time.
            if model(&app).iter_blocks().count() > 150 {
                break;
            }
        }
        keep_for_blockmesh(model(&app), &name);
        None
    }));
    if slowest.0 > 2.0 {
        println!("slow {seed}: {:.1} s for {}", slowest.0, slowest.1);
    }
    let problem = result.unwrap_or_else(|panic| {
        let text = (panic.downcast_ref::<String>().cloned())
            .or_else(|| panic.downcast_ref::<&str>().map(ToString::to_string));
        Some(format!("PANIC {}", text.unwrap_or_default()))
    })?;
    Some(format!(
        "seed {seed} after {} edits ({}): {problem}",
        done.len() - 1,
        done.join("; ")
    ))
}

/// The number the environment variable `name` gives, or `usual`.
pub(super) fn number_given(name: &str, usual: u64) -> u64 {
    let given = std::env::var(name).ok();
    given.and_then(|n| n.parse().ok()).unwrap_or(usual)
}

#[test]
fn a_robot_user_finds_every_promise_kept() {
    let problems: Vec<String> = (0..12).filter_map(|seed| run(seed, 12)).collect();
    assert!(problems.is_empty(), "{}", problems.join("\n\n"));
}

#[test]
fn files_that_once_reopened_otherwise_come_back_as_they_were() {
    // Runs whose file once opened in another order, without its steps, or with a step on that
    // was off.
    let runs = [
        (95, 30),
        (20118, 30),
        (30185, 30),
        (50216, 30),
        (50250, 30),
        (50296, 60),
        (100136, 20),
    ];
    let problems: Vec<String> = (runs.into_iter())
        .filter_map(|(seed, n_edits)| run(seed, n_edits))
        .collect();
    assert!(problems.is_empty(), "{}", problems.join("\n\n"));
}

#[test]
#[ignore = "as long as wanted"]
fn the_robot_works_overtime() {
    let (from, n) = (
        number_given("ROBOT_FROM", 100),
        number_given("ROBOT_RUNS", 100),
    );
    let n_edits = number_given("ROBOT_EDITS", 20) as usize;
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
                    if let Some(problem) = run(seed, n_edits) {
                        n_wrong.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        println!("{problem}\n");
                    }
                }
            });
        }
    });
    println!("{} of {n} runs went wrong", n_wrong.into_inner());
}
