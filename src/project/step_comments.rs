//! The steps of the step tree in the dictionary, as comments blockMesh skips.
//!
//! ```text
//! // gui4blockMesh steps 1 digits 12 loose yes body 0c5e…
//! // gui4blockMesh opened| vertices
//! // gui4blockMesh opened| (
//! // gui4blockMesh opened| );
//! // gui4blockMesh opened-points 0 1 -
//! // gui4blockMesh opened-couples …
//! // gui4blockMesh step vertex new 2 (0 0 0)
//! // gui4blockMesh step off edge o1 1.1
//! // gui4blockMesh step auto face 1.1 2.1 3.1 edges 4 (1.1 2.1) 5 (2.1 3.1) 6 (1.1 3.1)
//! // gui4blockMesh step block 1.1 … new 7 (4=L*2 1 0) cells 10 typed (10 7=n 10)
//! // gui4blockMesh + faces 9 (1.1 2.1 3.1 4.1) 0 (o1 o2 o3 o4)
//! // gui4blockMesh step extrude depth 2=L toward (0 0 1) cells 10 typed 5=n faces 9 (1.1 2.1 3.1 4.1)
//! // gui4blockMesh + copies 1.1 8 2.1 9 3.1 10 4.1 11
//! // gui4blockMesh step move x by 0.5=L/4 y to 1 z onto 2.1 0 pivot middle anchored blocks 10 (1.1 …)
//! // gui4blockMesh step rotate 30 axis (0 0 1) pivot 1.1 points 2.1 edges 4 (1.1 2.1)
//! // gui4blockMesh step scale (2 1 1) axes (1 0 0 0 1 0 0 0 1) pivot at (0 0 0) faces 9 (…)
//! // gui4blockMesh step delete faces 9 (…)
//! // gui4blockMesh step outside at 1.1 (0.5 0 0)
//! ```
//!
//! The lines of Revolve, Pattern, Subdivide, Split, Join and Merge are described in `builds`,
//! those of edge shapes, cells, grading and block lengths in `adjustments`, those of patches,
//! regions, references and non-conformal couples in `marks`, those of relations and locks in
//! `relations`. `references A B` after what was picked are the picked
//! reference planes and axes.
//!
//! The first line holds the format's version, how the file was written, and the fingerprint
//! of everything else in it. `opened|` holds the model before the first step as a dictionary
//! of its own; `opened-points` the label each of its points has in the file (`-`: none);
//! `opened-couples` its non-conformal couples, which a dictionary does not hold. Its elements
//! are steps too, made again from it when it is read (`editing::step_opened`); `opened-off`
//! has the places of those switched off by hand (from 0).
//! Then a line per step, in order; `+` goes on with the line before. `off` is a step
//! switched off by hand, `auto` one a preference made.
//!
//! A point is `o4`, the fourth of the opened model (from 0), or `3.1`, the first corner of
//! step 3. `copies` lists the points a step copied, each with its copy's label in the file; the
//! second copy of step 11 is `11.2`. `new` makes a point: its label in the file and its position (dictionary units; `4=L*2`
//! is an expression with what it gave, `~` for a space and square brackets for round ones). A
//! picked edge, face or block is the number of the step that made it (0: the opened model) and
//! its points. A move goes `by` a distance, `to` a place, or `onto` a point (with where that
//! was along the axis); `axes` holds the directions of a move in local coordinates.
//!
//! # Reading
//!
//! The file is the truth. If its fingerprint is still that of the text the steps were
//! written with, carrying them out gives the model. If it was changed outside the program,
//! `follow` makes the steps follow it: what a step made and the file lacks suppresses the
//! step, moved points become a step of their own at the end, what was added becomes steps
//! that create it, and other cells, gradings, edge shapes, patches and regions steps that set
//! them. If the model still differs, the steps are left out and the file is opened
//! as it is.

mod adjustments;
mod builds;
mod marks;
mod relations;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use diagnostics::Severity;
use dialects::openfoam14::{OpenFoam14, PROGRAM_COMMENT, exact, metres_per_dictionary_unit};
use dialects::{Dialect, ExportOptions};
use foam_dict::IncludeResolver;
use glam::{DMat3, DVec3};
use mesh_model::{
    BlockId, BlockMeshModel, FaceId, FaceKind, LineId, LineShape, ModelCommand, NonConformalSetup,
    Reference, Settings, VertexId, handle_points,
};
use text_src::{Message, ReportId, report};

use crate::editing::patches::PatchTarget;
use crate::editing::step_adjustments::{Adjustment, CellSettings, curve};
use crate::editing::step_changes::{Change, MoveAlong, StepPivot, Transform};
use crate::editing::step_marks::{Mark, StepName};
use crate::editing::steps::{
    Part, Placed, Step, StepAction, StepCells, StepCorner, StepCount, StepOutcome, StepTree,
    StepValue, direction_along, points_of_part,
};
use crate::editing::variables::cell_links;
use crate::selection::element_key;

/// The version of the format written.
const VERSION: u32 = 1;
/// The significant digits the opened model keeps at least, however few the file has.
const OPENED_DIGITS: u32 = 12;
/// The longest line written, in characters; a longer step goes on in the next line.
const LINE_WIDTH: usize = 110;
/// How far two unit directions may differ and count as the same.
const SAME_DIRECTION: f64 = 1e-5;

/// The words after [`PROGRAM_COMMENT`] that start the lines of the steps.
const STEPS_WORD: &str = "steps ";
const OPENED_WORD: &str = "opened|";
const OPENED_POINTS_WORD: &str = "opened-points";
const OPENED_COUPLES_WORD: &str = "opened-couples";
const OPENED_OFF_WORD: &str = "opened-off";
const STEP_WORD: &str = "step ";
const MORE_WORD: &str = "+ ";

/// What a line of the steps holds after the marker; `None` for any other line.
fn step_line(line: &str) -> Option<&str> {
    let rest = line
        .trim_start()
        .strip_prefix(PROGRAM_COMMENT)?
        .strip_prefix(' ')?;
    [
        STEPS_WORD,
        OPENED_WORD,
        OPENED_POINTS_WORD,
        OPENED_COUPLES_WORD,
        OPENED_OFF_WORD,
        STEP_WORD,
        MORE_WORD,
    ]
    .iter()
    .any(|word| rest.starts_with(word))
    .then_some(rest)
}

/// The fingerprint of everything in `text` but the lines of the steps, spaces at line ends
/// and empty lines.
fn body_fingerprint(text: &str) -> String {
    let mut body = String::new();
    for line in text.lines().map(str::trim_end) {
        if !line.is_empty() && step_line(line).is_none() {
            body.push_str(line);
            body.push('\n');
        }
    }
    project_storage::fingerprint_bytes(body.as_bytes())
}

/// An expression as one word: `~` for a space, square brackets for round ones.
fn expression_word(expression: &str) -> String {
    (expression.trim().chars())
        .map(|c| match c {
            '(' => '[',
            ')' => ']',
            c if c.is_whitespace() => '~',
            other => other,
        })
        .collect()
}

/// Writes the steps of a model for its dictionary.
struct Writer<'a> {
    /// The name of each point in the comments.
    names: BTreeMap<VertexId, String>,
    /// The label each point has in the file.
    labels: &'a BTreeMap<VertexId, String>,
    /// Metres per unit of the file.
    factor: f64,
    /// Units of the file per unit of the expressions.
    ratio: f64,
    /// True to write the numbers expressions give instead.
    evaluates: bool,
}

impl Writer<'_> {
    fn name(&self, id: VertexId) -> &str {
        self.names.get(&id).map_or("?", String::as_str)
    }

    /// `number`, with the expression that gives it.
    fn value(&self, number: String, expression: Option<&str>, ratio: f64) -> String {
        match expression.filter(|_| !self.evaluates) {
            None => number,
            Some(e) if (ratio - 1.0).abs() < 1e-12 => format!("{number}={}", expression_word(e)),
            Some(e) => format!("{number}=[{}]*{}", expression_word(e), exact(ratio)),
        }
    }

    fn position(&self, placed: &Placed) -> String {
        let axes: [String; 3] = std::array::from_fn(|axis| {
            let number = exact(placed.position[axis] / self.factor);
            self.value(number, placed.expressions[axis].as_deref(), self.ratio)
        });
        format!("({})", axes.join(" "))
    }

    fn corner(&self, corner: &StepCorner) -> String {
        match &corner.placed {
            None => self.name(corner.point).to_string(),
            Some(placed) => {
                let label = self.labels.get(&corner.point).map_or("-", String::as_str);
                format!("new {label} {}", self.position(placed))
            }
        }
    }

    fn corners(&self, corners: &[StepCorner]) -> String {
        let corners: Vec<String> = corners.iter().map(|c| self.corner(c)).collect();
        corners.join(" ")
    }

    fn points(&self, points: &[VertexId]) -> String {
        let names: Vec<&str> = points.iter().map(|id| self.name(*id)).collect();
        format!("({})", names.join(" "))
    }

    /// `value` in units of `unit`, an expression in it giving `ratio` of that.
    fn step_value(&self, value: &StepValue, unit: f64, ratio: f64) -> String {
        self.value(
            exact(value.value / unit),
            value.expression.as_deref(),
            ratio,
        )
    }

    /// `parts` by kind, `number_of` giving the step that made each:
    /// ` points 1.1 blocks 10 (…)`.
    fn parts(
        &self,
        parts: &[Part],
        tree: &StepTree,
        base: &BlockMeshModel,
        number_of: impl Fn(Part) -> usize,
    ) -> String {
        let mut text = String::new();
        let mut last = "";
        for part in parts {
            let word = match part {
                Part::Point(_) => "points",
                Part::Line(_) => "edges",
                Part::Face(_) => "faces",
                Part::Block(_) => "blocks",
            };
            if word != last {
                let _ = write!(text, " {word}");
                last = word;
            }
            let _ = match part {
                Part::Point(id) => write!(text, " {}", self.name(*id)),
                part => {
                    let points = self.points(&key_of(tree, base, *part));
                    write!(text, " {} {points}", number_of(*part))
                }
            };
        }
        text
    }

    /// A move, turn or scale, without what was picked.
    fn transform(&self, transform: &Transform) -> String {
        let length = |value: &StepValue| self.step_value(value, self.factor, self.ratio);
        let plain = |value: &StepValue| self.step_value(value, 1.0, 1.0);
        let mut line = match &transform.change {
            Change::Move { frame, along: axes } => {
                let mut line = "move".to_string();
                for (axis, along) in ["x", "y", "z"].iter().zip(axes) {
                    let _ = match along {
                        MoveAlong::By(by) => write!(line, " {axis} by {}", length(by)),
                        MoveAlong::To(to) => write!(line, " {axis} to {}", length(to)),
                        MoveAlong::Onto(point, last) => write!(
                            line,
                            " {axis} onto {} {}",
                            self.name(*point),
                            exact(last / self.factor)
                        ),
                    };
                }
                if *frame != DMat3::IDENTITY {
                    let frame = frame.to_cols_array().map(exact).join(" ");
                    let _ = write!(line, " axes ({frame})");
                }
                line
            }
            Change::Rotate { axis, angle } => {
                let axis = axis.to_array().map(exact).join(" ");
                format!("rotate {} axis ({axis})", plain(angle))
            }
            Change::Scale { axes, factors } => {
                let factors = factors.each_ref().map(plain).join(" ");
                let axes = axes.to_cols_array().map(exact).join(" ");
                format!("scale ({factors}) axes ({axes})")
            }
        };
        let _ = match &transform.pivot {
            StepPivot::Middle => write!(line, " pivot middle"),
            StepPivot::Point(id) => write!(line, " pivot {}", self.name(*id)),
            StepPivot::At(at) => {
                let at = (*at / self.factor).to_array().map(exact).join(" ");
                write!(line, " pivot at ({at})")
            }
        };
        if transform.is_anchored {
            line.push_str(" anchored");
        }
        line
    }
}

/// The comment lines that hold `tree` in the dictionary `text` written of `model` with
/// `options`; empty without steps or if the options leave the comments out.
pub fn write(
    tree: &StepTree,
    model: &BlockMeshModel,
    options: &ExportOptions,
    text: &str,
) -> String {
    let (tree, suppressed) = &tree.as_written();
    let has_steps = !tree.steps().is_empty() || !suppressed.is_empty();
    let (Some(base), true) = (tree.base(), has_steps) else {
        return String::new();
    };
    let scaling = (options.scaling.clone()).unwrap_or_else(|| model.settings().scaling.clone());
    let digits = options.significant_digits.unwrap_or(OPENED_DIGITS);
    let opened = OpenFoam14.entries_text(
        base,
        &ExportOptions {
            scaling: Some(scaling.clone()),
            keeps_loose_geometry: true,
            significant_digits: Some(digits.max(OPENED_DIGITS)),
            evaluates_expressions: options.evaluates_expressions,
            leaves_comments_out: false,
        },
    );
    let (Ok(opened), false) = (opened, options.leaves_comments_out) else {
        return String::new();
    };
    let labels = OpenFoam14.point_labels(model);
    let mut names = BTreeMap::new();
    for (index, (id, _)) in base.iter_vertices().enumerate() {
        names.insert(id, format!("o{index}"));
    }
    for (number, step) in (1..).zip(tree.steps()) {
        let new: BTreeSet<VertexId> = step.new_points().collect();
        for (place, corner) in (1..).zip(step.action.corners()) {
            if new.contains(&corner.point) {
                names.insert(corner.point, format!("{number}.{place}"));
            }
        }
        for (place, copy) in (1..).zip(step.made.copies.values()) {
            names.insert(*copy, format!("{number}.{place}"));
        }
        for (place, point) in (1..).zip(&step.made.points) {
            names.insert(point.id, format!("{number}.{place}"));
        }
    }
    let factor = metres_per_dictionary_unit(&scaling);
    let writer = Writer {
        names,
        labels: &labels,
        factor,
        ratio: metres_per_dictionary_unit(&model.settings().scaling) / factor,
        evaluates: options.evaluates_expressions,
    };
    let makers = tree.makers();
    let number_of = |part: Part| makers.get(&part).map_or(0, |index| index + 1);

    let loose = if options.keeps_loose_geometry {
        "yes"
    } else {
        "no"
    };
    let mut lines = vec![format!(
        "{STEPS_WORD}{VERSION} digits {digits} loose {loose} body {}",
        body_fingerprint(text)
    )];
    lines.extend(
        (opened.lines().filter(|line| !line.trim().is_empty()))
            .map(|line| format!("{OPENED_WORD} {line}")),
    );
    let base_labels: Vec<&str> = (base.iter_vertices())
        .map(|(id, _)| labels.get(&id).map_or("-", String::as_str))
        .collect();
    lines.push(format!("{OPENED_POINTS_WORD} {}", base_labels.join(" ")));
    let couples = |model: &BlockMeshModel| model.settings().non_conformal.couples.clone();
    if !couples(base).is_empty() || !couples(model).is_empty() {
        let packed = marks::packed(&couples(base));
        lines.push(format!("{OPENED_COUPLES_WORD} {packed}"));
    }
    if !suppressed.is_empty() {
        let places: Vec<String> = suppressed.iter().map(usize::to_string).collect();
        lines.push(format!("{OPENED_OFF_WORD} {}", places.join(" ")));
    }
    for step in tree.steps() {
        let mut line = STEP_WORD.to_string();
        if step.is_suppressed {
            line.push_str("off ");
        }
        if step.is_automatic {
            line.push_str("auto ");
        }
        match &step.action {
            StepAction::Vertex { corner } => {
                let _ = write!(line, "vertex {}", writer.corner(corner));
            }
            StepAction::Edge { corners } => {
                let _ = write!(line, "edge {}", writer.corners(corners));
            }
            StepAction::Face { corners, edges } => {
                let _ = write!(line, "face {}", writer.corners(corners));
                if !edges.is_empty() {
                    line.push_str(" edges");
                }
                for id in edges {
                    let points = key_of(tree, base, Part::Line(*id));
                    let number = number_of(Part::Line(*id));
                    let _ = write!(line, " {number} {}", writer.points(&points));
                }
            }
            StepAction::Block {
                corners,
                faces,
                cells,
            } => {
                let corners = writer.corners(corners.as_slice());
                let _ = write!(line, "block {corners} cells {}", cells.fallback);
                if let Some(typed) = cells.typed {
                    let counts: [String; 3] = std::array::from_fn(|d| {
                        writer.value(typed[d].to_string(), cells.links[d].as_deref(), 1.0)
                    });
                    let _ = write!(line, " typed ({})", counts.join(" "));
                }
                if !faces.is_empty() {
                    line.push_str(" faces");
                }
                for id in faces {
                    let points = key_of(tree, base, Part::Face(*id));
                    let number = number_of(Part::Face(*id));
                    let _ = write!(line, " {number} {}", writer.points(&points));
                }
            }
            StepAction::Extrude {
                faces,
                depth,
                toward,
                along,
            } => {
                let number = exact(depth.value / factor);
                let depth = writer.value(number, depth.expression.as_deref(), writer.ratio);
                let toward = toward.to_array().map(exact).join(" ");
                let _ = write!(
                    line,
                    "extrude depth {depth} toward ({toward}) cells {}",
                    along.fallback
                );
                if let Some(typed) = along.typed {
                    let count = writer.value(typed.to_string(), along.link.as_deref(), 1.0);
                    let _ = write!(line, " typed {count}");
                }
                line.push_str(" faces");
                for id in faces {
                    let points = key_of(tree, base, Part::Face(*id));
                    let number = number_of(Part::Face(*id));
                    let _ = write!(line, " {number} {}", writer.points(&points));
                }
                line.push_str(" copies");
                for (from, copy) in &step.made.copies {
                    let label = labels.get(copy).map_or("-", String::as_str);
                    let _ = write!(line, " {} {label}", writer.name(*from));
                }
            }
            StepAction::Transform(transform) => {
                line.push_str(&writer.transform(transform));
                line.push_str(&writer.parts(&transform.picked, tree, base, number_of));
                line.push_str(&marks::references_text(&transform.references));
            }
            StepAction::Build(build) => {
                let parts = Parts {
                    writer: &writer,
                    tree,
                    base,
                    makers: &makers,
                };
                line.push_str(&writer.build(build, step, &parts));
            }
            StepAction::Adjust(adjustment) => {
                let parts = Parts {
                    writer: &writer,
                    tree,
                    base,
                    makers: &makers,
                };
                line.push_str(&writer.adjustment(adjustment, &parts));
            }
            StepAction::Mark(mark) => {
                let parts = Parts {
                    writer: &writer,
                    tree,
                    base,
                    makers: &makers,
                };
                line.push_str(&writer.mark(mark, &parts));
            }
            StepAction::Relate(relate) => {
                let parts = Parts {
                    writer: &writer,
                    tree,
                    base,
                    makers: &makers,
                };
                line.push_str(&writer.relate(relate, &parts));
            }
            StepAction::Delete { picked, references } => {
                line.push_str("delete");
                line.push_str(&writer.parts(picked, tree, base, number_of));
                line.push_str(&marks::references_text(references));
            }
            StepAction::Outside { points } => {
                line.push_str("outside");
                for corner in points {
                    if let Some(placed) = &corner.placed {
                        let (name, at) = (writer.name(corner.point), writer.position(placed));
                        let _ = write!(line, " at {name} {at}");
                    }
                }
            }
        }
        lines.extend(wrapped(&line));
    }
    let mut out = String::new();
    for line in lines {
        let _ = writeln!(out, "{PROGRAM_COMMENT} {}", line.trim_end());
    }
    out
}

/// Writes parts for the lines of builds.
struct Parts<'a> {
    writer: &'a Writer<'a>,
    tree: &'a StepTree,
    base: &'a BlockMeshModel,
    makers: &'a BTreeMap<Part, usize>,
}

impl Parts<'_> {
    fn number_of(&self, part: Part) -> usize {
        self.makers.get(&part).map_or(0, |index| index + 1)
    }
}

impl builds::PartWriter for Parts<'_> {
    fn list(&self, parts: &[Part]) -> String {
        (self.writer).parts(parts, self.tree, self.base, |part| self.number_of(part))
    }

    fn single(&self, part: Part) -> String {
        let points = self.writer.points(&key_of(self.tree, self.base, part));
        format!("{} {points}", self.number_of(part))
    }
}

/// The points a picked edge, face or block runs through, sorted: from the step that makes it, or
/// the opened model.
fn key_of(tree: &StepTree, base: &BlockMeshModel, part: Part) -> Vec<VertexId> {
    let from_steps = tree.steps().iter().find_map(|step| match part {
        Part::Line(id) => {
            (step.made.lines.iter()).find_map(|(key, made)| (*made == id).then_some(key))
        }
        Part::Face(id) => {
            (step.made.faces.iter()).find_map(|(key, made)| (*made == id).then_some(key))
        }
        Part::Block(id) => {
            (step.made.blocks.iter()).find_map(|(key, made)| (*made == id).then_some(key))
        }
        Part::Point(_) => None,
    });
    from_steps
        .cloned()
        .unwrap_or_else(|| element_key(&points_of_part(base, part)))
}

/// `line` broken at spaces into lines of at most [`LINE_WIDTH`] characters, all but the
/// first starting with [`MORE_WORD`].
fn wrapped(line: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in line.split(' ') {
        let current = lines.last_mut().expect("one line at least");
        if !current.is_empty() && current.len() + 1 + word.len() > LINE_WIDTH {
            lines.push(format!("{MORE_WORD}{word}"));
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
    }
    lines
}

/// The steps read with a dictionary.
#[derive(Clone, Debug)]
pub struct ReadSteps {
    /// The steps, carried out; none if they had to be left out.
    pub tree: StepTree,
    /// The model they give, or the file's if they had to be left out.
    pub model: BlockMeshModel,
    /// What to say about it.
    pub note: (Severity, Message<ReportId>),
}

/// Reads the steps in `text`, the dictionary (or, from an autosave, the lines of the steps
/// alone) that gave `file`. `None` if it holds none.
pub fn read(
    text: &str,
    file: &BlockMeshModel,
    includes: &dyn IncludeResolver,
) -> Option<ReadSteps> {
    let lines = logical_lines(text);
    let header = lines
        .iter()
        .find_map(|line| line.strip_prefix(STEPS_WORD))?;
    let left_out = |id: ReportId, reason: Option<Message<ReportId>>, n: usize| ReadSteps {
        tree: StepTree::default(),
        model: file.clone(),
        note: (
            Severity::Warning,
            match reason {
                Some(reason) => Message::new(id).with_text("reason", reason),
                None => Message::new(id).with("n", n),
            },
        ),
    };
    let written = match read_written(header, &lines, file, includes) {
        Ok(written) => written,
        Err(reason) => return Some(left_out(report::steps::READ_UNREADABLE, Some(reason), 0)),
    };
    let n = written.tree.steps().len();
    let written = Written {
        tree: (written.tree).with_file_as_steps(&written.suppressed),
        ..written
    };
    let (tree, model) = written.tree.redone(&written.ids);
    let is_alone = text
        .lines()
        .all(|line| line.is_empty() || step_line(line).is_some());
    let is_body_same = is_alone || written.body == body_fingerprint(text);
    let tolerance = tolerance(file, written.digits);
    if is_body_same {
        let points = match_points(&model, file, &written.labels, tolerance);
        // The blocks and the curved edges get their ids in the file's order, so that they are
        // written in that order again.
        let (tree, model) = match in_order_of(&tree, &model, file, &points) {
            Some(tree) => tree.redone(&model),
            None => (tree.clone(), model),
        };
        if is_same(&model, file, &points, tolerance, written.has_loose, true) {
            return Some(ReadSteps {
                tree,
                model,
                note: (
                    Severity::Note,
                    Message::new(report::steps::READ).with("n", n),
                ),
            });
        }
    }
    let followed = follow(&tree, file, &written, tolerance);
    Some(match followed {
        Some((tree, model, changes)) => ReadSteps {
            tree,
            model,
            note: (
                Severity::Warning,
                Message::new(report::steps::READ_CHANGED).with_text("changes", changes),
            ),
        },
        None => left_out(report::steps::READ_NOT_FOLLOWED, None, n),
    })
}

/// The ids of `in_file`, elements in the order a file has them, with those that give them that
/// order; none if they have it already.
fn ids_in_order<Id: Copy + Ord>(in_file: Vec<Id>) -> BTreeMap<Id, Id> {
    let mut in_order = in_file.clone();
    in_order.sort();
    if in_order == in_file {
        return BTreeMap::new();
    }
    in_file.into_iter().zip(in_order).collect()
}

/// `tree` with the blocks and curved edges its steps made (`model`) numbered in the order
/// `file` has them, its points being those of `file` by `points`; `None` if they are already,
/// or do not match.
fn in_order_of(
    tree: &StepTree,
    model: &BlockMeshModel,
    file: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
) -> Option<StepTree> {
    let base = tree.base()?;
    let own: BTreeMap<Vec<VertexId>, BlockId> = (model.iter_blocks())
        .filter_map(|(id, block)| Some((mapped(&block.vertices, points)?, id)))
        .collect();
    let in_file: Option<Vec<BlockId>> = (file.iter_blocks())
        .map(|(_, block)| own.get(&element_key(&block.vertices)).copied())
        .collect();
    let blocks = (in_file?.into_iter()).filter(|id| base.block(*id).is_none());
    let own: BTreeMap<Vec<VertexId>, LineId> = (model.iter_lines())
        .filter_map(|(id, line)| Some((mapped(&[line.start, line.end], points)?, id)))
        .collect();
    let lines = (file.iter_lines())
        .filter(|(_, line)| line.shape != LineShape::Straight)
        .filter_map(|(_, line)| own.get(&element_key(&[line.start, line.end])).copied())
        .filter(|id| base.line(*id).is_none());
    let (blocks, lines) = (
        ids_in_order(blocks.collect()),
        ids_in_order(lines.collect()),
    );
    (!blocks.is_empty() || !lines.is_empty()).then(|| tree.with_ids(&blocks, &lines))
}

/// The lines of the steps in `text`, without the marker, those that go on joined.
fn logical_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for rest in text.lines().filter_map(step_line) {
        match (rest.strip_prefix(MORE_WORD), lines.last_mut()) {
            (Some(more), Some(line)) => {
                line.push(' ');
                line.push_str(more.trim());
            }
            _ => lines.push(rest.trim_end().to_string()),
        }
    }
    lines
}

/// What the lines of the steps hold.
struct Written {
    /// The steps, not carried out yet.
    tree: StepTree,
    /// The places of the steps of the opened elements that are switched off.
    suppressed: Vec<usize>,
    /// A model that has given out every id the steps use.
    ids: BlockMeshModel,
    /// The label each point had in the file.
    labels: BTreeMap<VertexId, String>,
    /// The significant digits of the file.
    digits: u32,
    /// True if the file held the loose edges and faces.
    has_loose: bool,
    /// The fingerprint of the rest of the file when it was written.
    body: String,
}

/// A piece of a line: a word, or the words in a pair of brackets.
#[derive(Clone, Debug, PartialEq)]
enum Token<'a> {
    Word(&'a str),
    Group(Vec<&'a str>),
}

/// `line` in pieces; `None` if a bracket is left open.
fn tokens(line: &str) -> Option<Vec<Token<'_>>> {
    let mut found = Vec::new();
    let mut rest = line.trim_start();
    while !rest.is_empty() {
        if let Some(inside) = rest.strip_prefix('(') {
            let close = inside.find(')')?;
            found.push(Token::Group(inside[..close].split_whitespace().collect()));
            rest = inside[close + 1..].trim_start();
        } else {
            let end = rest.find([' ', '(']).unwrap_or(rest.len());
            found.push(Token::Word(&rest[..end]));
            rest = rest[end..].trim_start();
        }
    }
    Some(found)
}

/// A value and the expression that gives it, from `4=L*2` or `4`.
fn value_of(word: &str) -> Option<(f64, Option<String>)> {
    let (number, expression) = match word.split_once('=') {
        Some((number, expression)) => (number, Some(expression)),
        None => (word, None),
    };
    let number: f64 = number.parse().ok()?;
    let expression = expression.map(|e| e.replace('[', "(").replace(']', ")").replace('~', " "));
    number.is_finite().then_some((number, expression))
}

/// `word` as the value of a step, in units of `unit`.
fn step_value(word: &str, unit: f64) -> Option<StepValue> {
    let (value, expression) = value_of(word)?;
    Some(StepValue {
        value: value * unit,
        expression,
    })
}

/// Reads the lines of the steps after their `header`.
///
/// # Errors
/// Why they cannot be read.
fn read_written(
    header: &str,
    lines: &[String],
    file: &BlockMeshModel,
    includes: &dyn IncludeResolver,
) -> Result<Written, Message<ReportId>> {
    let unreadable =
        |line: &str| Message::new(report::steps::REASON_LINE).with("line", line.trim());
    let words: Vec<&str> = header.split_whitespace().collect();
    let entry = |name: &str| {
        (words.iter().position(|w| *w == name)).and_then(|i| words.get(i + 1).copied())
    };
    if words.first().and_then(|v| v.parse().ok()) != Some(VERSION) {
        return Err(Message::new(report::steps::REASON_VERSION));
    }
    let (Some(digits), Some(loose), Some(body)) = (
        entry("digits").and_then(|d| d.parse().ok()),
        entry("loose"),
        entry("body"),
    ) else {
        return Err(unreadable(header));
    };
    let opened: Vec<&str> = (lines.iter())
        .filter_map(|line| line.strip_prefix(OPENED_WORD))
        .collect();
    let mut base = (OpenFoam14.read(&opened.join("\n"), includes))
        .map_err(|error| error.message())?
        .model;
    // What else the file with the couples holds is no matter of the steps.
    let mut settings = base.settings().clone();
    settings.non_conformal = file.settings().non_conformal.clone();
    if let Some(line) = (lines.iter()).find_map(|line| line.strip_prefix(OPENED_COUPLES_WORD)) {
        settings.non_conformal.couples =
            marks::unpacked(line.trim()).ok_or_else(|| unreadable(line))?;
    }
    let _ = ModelCommand::set_settings(settings).apply(&mut base);
    base.mark_exported();

    let mut reader = Reader {
        ids: base.clone(),
        factor: metres_per_dictionary_unit(&base.settings().scaling),
        points: BTreeMap::new(),
        labels: BTreeMap::new(),
        ids_by_label: BTreeMap::new(),
        steps: Vec::new(),
    };
    let base_labels = (lines.iter())
        .find_map(|line| line.strip_prefix(OPENED_POINTS_WORD))
        .unwrap_or_default();
    let mut base_labels = base_labels.split_whitespace();
    for (index, (id, _)) in base.iter_vertices().enumerate() {
        reader.points.insert(format!("o{index}"), id);
        if let Some(label) = base_labels.next().filter(|label| *label != "-") {
            reader.labels.insert(id, label.to_string());
        }
    }
    // The other points of the file get their ids in its order, so that it is written in the
    // same order again.
    let taken: BTreeSet<&String> = reader.labels.values().collect();
    let free: Vec<String> = (OpenFoam14.point_labels(file).into_values())
        .filter(|label| !taken.contains(label))
        .collect();
    for label in free {
        let id = reader.ids.allocate_vertex_id();
        reader.ids_by_label.insert(label, id);
    }
    for line in lines.iter().filter_map(|line| line.strip_prefix(STEP_WORD)) {
        let step = tokens(line).and_then(|tokens| reader.step(&base, &tokens));
        reader.steps.push(step.ok_or_else(|| unreadable(line))?);
    }
    let suppressed = (lines.iter())
        .find_map(|line| line.strip_prefix(OPENED_OFF_WORD))
        .map_or_else(Vec::new, |places| {
            (places.split_whitespace())
                .filter_map(|place| place.parse().ok())
                .collect()
        });
    Ok(Written {
        suppressed,
        tree: StepTree::from_parts(base, reader.steps),
        ids: reader.ids,
        labels: reader.labels,
        digits,
        has_loose: loose != "no",
        body: body.to_string(),
    })
}

/// Reads one step after the other.
struct Reader {
    /// Gives out the ids.
    ids: BlockMeshModel,
    /// Metres per unit of the file.
    factor: f64,
    /// The points by their names in the comments.
    points: BTreeMap<String, VertexId>,
    /// The label each point had in the file.
    labels: BTreeMap<VertexId, String>,
    /// The id each label of the file that no opened point has stands for.
    ids_by_label: BTreeMap<String, VertexId>,
    /// The steps read so far.
    steps: Vec<Step>,
}

/// A corner as read: a point by name, or a new one with its label.
enum CornerText<'a> {
    Named(&'a str),
    New(&'a str, Placed),
}

impl Reader {
    /// The point a step makes that has `label` in the file (`-`: none), called `name`.
    fn new_point(&mut self, name: String, label: &str) -> VertexId {
        let id = (self.ids_by_label.remove(label)).unwrap_or_else(|| self.ids.allocate_vertex_id());
        self.points.insert(name, id);
        if label != "-" {
            self.labels.insert(id, label.to_string());
        }
        id
    }

    /// The extrusion of `tokens`, the line after the word `extrude`, and its copies.
    fn extrusion(
        &mut self,
        base: &BlockMeshModel,
        tokens: &[Token],
    ) -> Option<(StepAction, BTreeMap<VertexId, VertexId>)> {
        let [
            Token::Word("depth"),
            Token::Word(depth),
            Token::Word("toward"),
            Token::Group(toward),
            Token::Word("cells"),
            Token::Word(fallback),
            rest @ ..,
        ] = tokens
        else {
            return None;
        };
        let (value, expression) = value_of(depth)?;
        let toward: Option<Vec<f64>> = toward.iter().map(|x| x.parse().ok()).collect();
        let toward: [f64; 3] = toward?.try_into().ok()?;
        let (typed, rest) = match rest {
            [Token::Word("typed"), Token::Word(count), rest @ ..] => (Some(value_of(count)?), rest),
            rest => (None, rest),
        };
        let split = rest.iter().position(|t| *t == Token::Word("copies"))?;
        let faces = self.faces(base, &rest[..split])?;
        let number = self.steps.len() + 1;
        let mut copies = BTreeMap::new();
        for (place, pair) in (1..).zip(rest[split + 1..].chunks(2)) {
            let [Token::Word(from), Token::Word(label)] = pair else {
                return None;
            };
            let from = *self.points.get(*from)?;
            copies.insert(from, self.new_point(format!("{number}.{place}"), label));
        }
        let action = StepAction::Extrude {
            faces,
            depth: StepValue {
                value: value * self.factor,
                expression,
            },
            toward: DVec3::from_array(toward),
            along: StepCount {
                fallback: fallback.parse().ok()?,
                typed: typed.as_ref().map(|(n, _)| n.max(1.0) as u32),
                link: typed.and_then(|(_, e)| e),
            },
        };
        Some((action, copies))
    }

    /// The move, turn or scale `kind` of `tokens`, the line after that word.
    fn transform(
        &mut self,
        base: &BlockMeshModel,
        kind: &str,
        tokens: &[Token],
    ) -> Option<Transform> {
        let numbers =
            |group: &[&str]| -> Option<Vec<f64>> { group.iter().map(|x| x.parse().ok()).collect() };
        let mut rest = tokens;
        let change = match kind {
            "move" => {
                let mut axes = Vec::new();
                for name in ["x", "y", "z"] {
                    let [
                        Token::Word(axis),
                        Token::Word(how),
                        Token::Word(what),
                        tail @ ..,
                    ] = rest
                    else {
                        return None;
                    };
                    if *axis != name {
                        return None;
                    }
                    rest = tail;
                    axes.push(match *how {
                        "by" => MoveAlong::By(step_value(what, self.factor)?),
                        "to" => MoveAlong::To(step_value(what, self.factor)?),
                        "onto" => {
                            let [Token::Word(last), tail @ ..] = rest else {
                                return None;
                            };
                            rest = tail;
                            let last: f64 = last.parse().ok()?;
                            MoveAlong::Onto(*self.points.get(*what)?, last * self.factor)
                        }
                        _ => return None,
                    });
                }
                let frame = match rest {
                    [Token::Word("axes"), Token::Group(frame), tail @ ..] => {
                        rest = tail;
                        DMat3::from_cols_array(&numbers(frame)?.try_into().ok()?)
                    }
                    _ => DMat3::IDENTITY,
                };
                Change::Move {
                    frame,
                    along: axes.try_into().ok()?,
                }
            }
            "rotate" => {
                let [
                    Token::Word(angle),
                    Token::Word("axis"),
                    Token::Group(axis),
                    tail @ ..,
                ] = rest
                else {
                    return None;
                };
                rest = tail;
                Change::Rotate {
                    axis: DVec3::from_array(numbers(axis)?.try_into().ok()?),
                    angle: step_value(angle, 1.0)?,
                }
            }
            _ => {
                let [
                    Token::Group(factors),
                    Token::Word("axes"),
                    Token::Group(axes),
                    tail @ ..,
                ] = rest
                else {
                    return None;
                };
                rest = tail;
                let factors: Option<Vec<StepValue>> =
                    factors.iter().map(|f| step_value(f, 1.0)).collect();
                let axes: [f64; 9] = numbers(axes)?.try_into().ok()?;
                Change::Scale {
                    axes: DMat3::from_cols_array(&axes),
                    factors: factors?.try_into().ok()?,
                }
            }
        };
        let (pivot, tail) = match rest {
            [Token::Word("pivot"), Token::Word("middle"), tail @ ..] => (StepPivot::Middle, tail),
            [
                Token::Word("pivot"),
                Token::Word("at"),
                Token::Group(at),
                tail @ ..,
            ] => {
                let at = DVec3::from_array(numbers(at)?.try_into().ok()?);
                (StepPivot::At(at * self.factor), tail)
            }
            [Token::Word("pivot"), Token::Word(name), tail @ ..] => {
                (StepPivot::Point(*self.points.get(*name)?), tail)
            }
            _ => return None,
        };
        let (is_anchored, tail) = match tail {
            [Token::Word("anchored"), tail @ ..] => (true, tail),
            tail => (false, tail),
        };
        let (picked, references) = marks::split_references(tail)?;
        Some(Transform {
            picked: self.picks(base, picked, &references)?,
            references,
            pivot,
            change,
            is_anchored,
        })
    }

    /// [`Self::parts`]; there may be none beside `references`.
    fn picks(
        &mut self,
        base: &BlockMeshModel,
        tokens: &[Token],
        references: &[String],
    ) -> Option<Vec<Part>> {
        if tokens.is_empty() && !references.is_empty() {
            return Some(Vec::new());
        }
        self.parts(base, tokens)
    }

    /// What was picked: `points`, `edges`, `faces` and `blocks`, each word followed by those
    /// of its kind. `None` if there is nothing, or something else.
    fn parts(&mut self, base: &BlockMeshModel, tokens: &[Token]) -> Option<Vec<Part>> {
        let mut parts = self.parts_in_order(base, tokens)?;
        parts.sort();
        (!parts.is_empty()).then_some(parts)
    }

    /// [`Self::parts`] in the order they are written; there may be none.
    fn parts_in_order(&mut self, base: &BlockMeshModel, tokens: &[Token]) -> Option<Vec<Part>> {
        let is_kind =
            |token: &Token| matches!(token, Token::Word("points" | "edges" | "faces" | "blocks"));
        let mut parts = Vec::new();
        let mut rest = tokens;
        while let [Token::Word(kind), tail @ ..] = rest {
            let end = tail.iter().position(is_kind).unwrap_or(tail.len()) + 1;
            let own = &rest[..end];
            match *kind {
                "points" => {
                    for token in &own[1..] {
                        let Token::Word(name) = token else {
                            return None;
                        };
                        parts.push(Part::Point(*self.points.get(*name)?));
                    }
                }
                "edges" => parts.extend(self.edges(base, own)?.into_iter().map(Part::Line)),
                "faces" => parts.extend(self.faces(base, own)?.into_iter().map(Part::Face)),
                "blocks" => parts.extend(self.blocks(base, own)?.into_iter().map(Part::Block)),
                _ => return None,
            }
            rest = &rest[end..];
        }
        rest.is_empty().then_some(parts)
    }

    /// The picked blocks after the word `blocks`, as [`Self::edges`].
    fn blocks(&mut self, base: &BlockMeshModel, tokens: &[Token]) -> Option<Vec<BlockId>> {
        let mut found = Vec::new();
        for (maker, points) in made_parts(tokens, "blocks")? {
            let key = self.key(points)?;
            found.push(match maker.checked_sub(1) {
                None => {
                    (base.iter_blocks())
                        .find(|(_, block)| element_key(&block.vertices) == key)?
                        .0
                }
                Some(index) => {
                    let step = self.steps.get_mut(index)?;
                    let ids = &mut self.ids;
                    *(step.made.blocks.entry(key)).or_insert_with(|| ids.allocate_block_id())
                }
            });
        }
        Some(found)
    }

    fn placed(&self, group: &[&str]) -> Option<Placed> {
        let [x, y, z] = group else {
            return None;
        };
        let [x, y, z] = [value_of(x)?, value_of(y)?, value_of(z)?];
        Some(Placed {
            position: DVec3::new(x.0, y.0, z.0) * self.factor,
            expressions: [x.1, y.1, z.1],
        })
    }

    /// The corners at the start of `tokens`, and what follows them.
    fn corners<'t, 'a>(
        &mut self,
        tokens: &'t [Token<'a>],
    ) -> Option<(Vec<StepCorner>, &'t [Token<'a>])> {
        let mut texts = Vec::new();
        let mut rest = tokens;
        loop {
            match rest {
                [
                    Token::Word("new"),
                    Token::Word(label),
                    Token::Group(at),
                    tail @ ..,
                ] => {
                    texts.push(CornerText::New(label, self.placed(at)?));
                    rest = tail;
                }
                [Token::Word(name), tail @ ..] if self.points.contains_key(*name) => {
                    texts.push(CornerText::Named(name));
                    rest = tail;
                }
                _ => break,
            }
        }
        let number = self.steps.len() + 1;
        let mut corners = Vec::new();
        for (place, text) in (1..).zip(texts) {
            corners.push(match text {
                CornerText::Named(name) => StepCorner::picked(self.points[name]),
                CornerText::New(label, placed) => StepCorner {
                    point: self.new_point(format!("{number}.{place}"), label),
                    placed: Some(placed),
                },
            });
        }
        Some((corners, rest))
    }

    /// The points named in a bracket, sorted as an element's key.
    fn key(&self, group: &[&str]) -> Option<Vec<VertexId>> {
        let points: Option<Vec<VertexId>> = group
            .iter()
            .map(|name| self.points.get(*name).copied())
            .collect();
        points.map(|points| element_key(&points))
    }

    /// The step of `tokens`, the line after its first word.
    fn step(&mut self, base: &BlockMeshModel, tokens: &[Token]) -> Option<Step> {
        let (mut is_suppressed, mut is_automatic) = (false, false);
        let mut rest = tokens;
        while let [Token::Word(word @ ("off" | "auto")), tail @ ..] = rest {
            is_suppressed |= *word == "off";
            is_automatic |= *word == "auto";
            rest = tail;
        }
        let [Token::Word(kind), rest @ ..] = rest else {
            return None;
        };
        let mut copies = BTreeMap::new();
        let mut points = Vec::new();
        let action = if builds::WORDS.contains(kind) {
            let action;
            (action, points) = self.build(base, kind, rest)?;
            action
        } else if adjustments::WORDS.contains(kind) {
            self.adjustment(base, kind, rest)?
        } else if marks::WORDS.contains(kind) {
            self.mark(base, kind, rest)?
        } else if relations::WORDS.contains(kind) {
            self.relate(base, kind, rest)?
        } else if *kind == "extrude" {
            let action;
            (action, copies) = self.extrusion(base, rest)?;
            action
        } else if let "move" | "rotate" | "scale" = *kind {
            StepAction::Transform(Box::new(self.transform(base, kind, rest)?))
        } else if *kind == "delete" {
            let (picked, references) = marks::split_references(rest)?;
            StepAction::Delete {
                picked: self.picks(base, picked, &references)?,
                references,
            }
        } else if *kind == "outside" {
            let mut points = Vec::new();
            let mut rest = rest;
            while let [
                Token::Word("at"),
                Token::Word(name),
                Token::Group(at),
                tail @ ..,
            ] = rest
            {
                points.push(StepCorner {
                    point: *self.points.get(*name)?,
                    placed: Some(self.placed(at)?),
                });
                rest = tail;
            }
            (rest.is_empty() && !points.is_empty()).then_some(StepAction::Outside { points })?
        } else {
            let (corners, rest) = self.corners(rest)?;
            match (*kind, rest) {
                ("vertex", []) => {
                    let [corner] = <[StepCorner; 1]>::try_from(corners).ok()?;
                    corner.placed.as_ref()?;
                    StepAction::Vertex { corner }
                }
                ("edge", []) => StepAction::Edge {
                    corners: corners.try_into().ok()?,
                },
                ("face", rest) if (3..=4).contains(&corners.len()) => StepAction::Face {
                    corners,
                    edges: self.edges(base, rest)?,
                },
                ("block", [Token::Word("cells"), Token::Word(fallback), rest @ ..]) => {
                    let (typed, links, rest) = match rest {
                        [Token::Word("typed"), Token::Group(counts), rest @ ..] => {
                            let [a, b, c] = counts.as_slice() else {
                                return None;
                            };
                            let counts = [value_of(a)?, value_of(b)?, value_of(c)?];
                            let cells = counts.each_ref().map(|(n, _)| n.max(1.0) as u32);
                            (Some(cells), counts.map(|(_, e)| e), rest)
                        }
                        rest => (None, Default::default(), rest),
                    };
                    StepAction::Block {
                        corners: Box::new(corners.try_into().ok()?),
                        faces: self.faces(base, rest)?,
                        cells: StepCells {
                            fallback: fallback.parse().ok()?,
                            typed,
                            links,
                        },
                    }
                }
                _ => return None,
            }
        };
        let mut step = Step::new(action);
        step.is_suppressed = is_suppressed;
        step.is_automatic = is_automatic;
        step.made.copies = copies;
        step.made.points = points;
        Some(step)
    }

    /// The picked edges after the word `edges`, if it is there: each the number of the step
    /// that made it and its points.
    fn edges(
        &mut self,
        base: &BlockMeshModel,
        tokens: &[Token],
    ) -> Option<Vec<mesh_model::LineId>> {
        let mut found = Vec::new();
        for (maker, points) in made_parts(tokens, "edges")? {
            let key = self.key(points)?;
            found.push(match maker.checked_sub(1) {
                None => base.find_line_between(*key.first()?, *key.last()?)?,
                Some(index) => {
                    let step = self.steps.get_mut(index)?;
                    let ids = &mut self.ids;
                    *(step.made.lines.entry(key)).or_insert_with(|| ids.allocate_line_id())
                }
            });
        }
        Some(found)
    }

    /// The picked faces after the word `faces`, as [`Self::edges`].
    fn faces(
        &mut self,
        base: &BlockMeshModel,
        tokens: &[Token],
    ) -> Option<Vec<mesh_model::FaceId>> {
        let mut found = Vec::new();
        for (maker, points) in made_parts(tokens, "faces")? {
            let key = self.key(points)?;
            found.push(match maker.checked_sub(1) {
                None => {
                    (base.iter_faces())
                        .find(|(_, face)| element_key(&face.vertices) == key)?
                        .0
                }
                Some(index) => {
                    let step = self.steps.get_mut(index)?;
                    let ids = &mut self.ids;
                    *(step.made.faces.entry(key)).or_insert_with(|| ids.allocate_face_id())
                }
            });
        }
        Some(found)
    }
}

/// The numbers and brackets after `word` in `tokens`: none if there is nothing; `None` if
/// there is something else.
fn made_parts<'t>(tokens: &'t [Token], word: &str) -> Option<Vec<(usize, &'t [&'t str])>> {
    let rest = match tokens {
        [] => return Some(Vec::new()),
        [Token::Word(first), rest @ ..] if *first == word => rest,
        _ => return None,
    };
    rest.chunks(2)
        .map(|pair| match pair {
            [Token::Word(maker), Token::Group(points)] => {
                Some((maker.parse().ok()?, points.as_slice()))
            }
            _ => None,
        })
        .collect()
}

/// How far apart two positions may be and count as the same in a file of `digits`
/// significant digits.
fn tolerance(file: &BlockMeshModel, digits: u32) -> f64 {
    let furthest = (file.iter_vertices())
        .map(|(_, v)| v.world_position.abs().max_element())
        .fold(0.0, f64::max);
    furthest.max(f64::MIN_POSITIVE) * 10_f64.powi(1 - digits.min(15) as i32)
}

/// The point of `file` each point of `made` is: the one with its label, if it is where it
/// should be; else the only one left in its place; else the one with its label, moved.
fn match_points(
    made: &BlockMeshModel,
    file: &BlockMeshModel,
    labels: &BTreeMap<VertexId, String>,
    tolerance: f64,
) -> BTreeMap<VertexId, VertexId> {
    let by_label: BTreeMap<String, VertexId> = (OpenFoam14.point_labels(file).into_iter())
        .map(|(id, label)| (label, id))
        .collect();
    let labelled = |id: &VertexId| by_label.get(labels.get(id)?).copied();
    let at = |model: &BlockMeshModel, id: VertexId| model.vertex(id).map(|v| v.world_position);
    let is_near = |id: VertexId, other: VertexId| matches!((at(made, id), at(file, other)), (Some(a), Some(b)) if a.distance(b) <= tolerance);
    let mut found = BTreeMap::new();
    let mut taken = BTreeSet::new();
    let ids: Vec<VertexId> = made.iter_vertices().map(|(id, _)| id).collect();
    for id in &ids {
        if let Some(other) = labelled(id).filter(|other| is_near(*id, *other)) {
            found.insert(*id, other);
            taken.insert(other);
        }
    }
    for id in &ids {
        if found.contains_key(id) {
            continue;
        }
        let mut near = (file.iter_vertices())
            .map(|(other, _)| other)
            .filter(|other| !taken.contains(other) && is_near(*id, *other));
        if let (Some(only), None) = (near.next(), near.next()) {
            found.insert(*id, only);
            taken.insert(only);
        }
    }
    for id in &ids {
        if let Some(other) = labelled(id).filter(|other| !taken.contains(other))
            && !found.contains_key(id)
        {
            found.insert(*id, other);
            taken.insert(other);
        }
    }
    found
}

/// `points` through `map`, sorted; `None` if one is not in it.
fn mapped(points: &[VertexId], map: &BTreeMap<VertexId, VertexId>) -> Option<Vec<VertexId>> {
    let points: Option<Vec<VertexId>> = points.iter().map(|id| map.get(id).copied()).collect();
    points.map(|points| element_key(&points))
}

/// The expressions of a point's coordinates or a block's cells, without their spaces.
fn expressions(bounds: Option<&[Option<mesh_model::Bound>; 3]>) -> [Option<String>; 3] {
    std::array::from_fn(|i| {
        let expression = &bounds?[i].as_ref()?.expression;
        Some(expression.split_whitespace().collect())
    })
}

/// True if `made`, its points being those of `file` by `points`, is the same mesh: points,
/// curves, faces, blocks, patches and settings. Loose edges and faces count only if the file
/// has them, and the order of the patches only with `has_order`.
fn is_same(
    made: &BlockMeshModel,
    file: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
    tolerance: f64,
    has_loose: bool,
    has_order: bool,
) -> bool {
    let n_points = file.iter_vertices().count();
    if made.iter_vertices().count() != n_points || points.len() != n_points {
        return false;
    }
    let (made_settings, file_settings) = (made.settings(), file.settings());
    for (id, other) in points {
        let (Some(a), Some(b)) = (made.vertex(*id), file.vertex(*other)) else {
            return false;
        };
        if a.world_position.distance(b.world_position) > tolerance
            || a.name != b.name
            || a.projection_geometry != b.projection_geometry
            || expressions(made_settings.point_expressions.get(id))
                != expressions(file_settings.point_expressions.get(other))
        {
            return false;
        }
    }
    let mut blocks: BTreeMap<[VertexId; 8], BlockId> = BTreeMap::new();
    for (id, block) in made.iter_blocks() {
        let corners = block.vertices.map(|v| points.get(&v).copied());
        if corners.iter().any(Option::is_none) {
            return false;
        }
        blocks.insert(corners.map(|c| c.expect("checked above")), id);
    }
    if blocks.len() != file.iter_blocks().count() {
        return false;
    }
    let mut block_loops: BTreeSet<Vec<VertexId>> = BTreeSet::new();
    let mut block_sides: BTreeSet<Vec<VertexId>> = BTreeSet::new();
    for (id, block) in file.iter_blocks() {
        let Some(own) = blocks.get(&block.vertices) else {
            return false;
        };
        let Some(other) = made.block(*own) else {
            return false;
        };
        if (block.cells, &block.zone, &block.name, &block.grading)
            != (other.cells, &other.zone, &other.name, &other.grading)
            || expressions(made_settings.cell_expressions.get(own))
                != expressions(file_settings.cell_expressions.get(&id))
        {
            return false;
        }
        for loop_ids in mesh_model::hex_face_loops(&block.vertices) {
            let n = loop_ids.len();
            block_sides.extend((0..n).map(|i| element_key(&[loop_ids[i], loop_ids[(i + 1) % n]])));
            block_loops.insert(element_key(&loop_ids));
        }
    }
    // Faces and edges by their points; the loose ones only if the file has them.
    let faces = |model: &BlockMeshModel, map: Option<&BTreeMap<VertexId, VertexId>>| {
        let mut found: BTreeMap<Vec<VertexId>, FaceKind> = BTreeMap::new();
        for (_, face) in model.iter_faces() {
            let key = match map {
                Some(map) => mapped(&face.vertices, map)?,
                None => element_key(&face.vertices),
            };
            if has_loose || block_loops.contains(&key) || face.kind != FaceKind::Plain {
                found.insert(key, face.kind.clone());
            }
        }
        Some(found)
    };
    if faces(made, Some(points)) != faces(file, None) {
        return false;
    }
    let curves = |model: &BlockMeshModel, map: Option<&BTreeMap<VertexId, VertexId>>| {
        let mut found: BTreeMap<Vec<VertexId>, Curve> = BTreeMap::new();
        for (_, line) in model.iter_lines() {
            let ends = match map {
                Some(map) => [*map.get(&line.start)?, *map.get(&line.end)?],
                None => [line.start, line.end],
            };
            let key = element_key(&ends);
            let is_plain = matches!(line.shape, LineShape::Straight);
            if has_loose || block_sides.contains(&key) || !is_plain {
                let start = model.vertex(line.start)?.world_position;
                let end = model.vertex(line.end)?.world_position;
                let curve = Curve::of(start, end, &line.shape, ends[0] > ends[1]);
                found.insert(key, curve);
            }
        }
        Some(found)
    };
    let (Some(made_curves), Some(file_curves)) = (curves(made, Some(points)), curves(file, None))
    else {
        return false;
    };
    let are_curves_same = made_curves.len() == file_curves.len()
        && (made_curves.iter().zip(&file_curves))
            .all(|((a, x), (b, y))| a == b && x.is_close_to(y, tolerance));
    if !are_curves_same {
        return false;
    }
    let patches = |model: &BlockMeshModel, map: Option<&BTreeMap<VertexId, VertexId>>| {
        let mut found = Vec::new();
        for patch in model.iter_patches() {
            let mut keys = BTreeSet::new();
            for face in patch.faces.iter().filter_map(|id| model.face(*id)) {
                keys.insert(match map {
                    Some(map) => mapped(&face.vertices, map)?,
                    None => element_key(&face.vertices),
                });
            }
            found.push((
                patch.name.clone(),
                patch.patch_type.clone(),
                patch.groups.clone(),
                keys,
            ));
        }
        Some(found)
    };
    patches(made, Some(points)) == patches(file, None)
        && (!has_order || patch_order(made) == patch_order(file))
        && plain_settings(made_settings) == plain_settings(file_settings)
        && relations::differences(made, file, points, tolerance, has_loose).is_empty()
        && marks::couples_in_file(made, file, tolerance).is_empty()
        && are_references_same(made_settings, file_settings, tolerance)
}

/// True if both have the same planes and axes, up to `tolerance` and the digits of a file.
fn are_references_same(made: &Settings, file: &Settings, tolerance: f64) -> bool {
    let is_same = |(a, b): (&Reference, &Reference)| {
        a.name == b.name
            && a.is_plane() == b.is_plane()
            && a.origin().distance(b.origin()) <= 100.0 * tolerance
            && a.direction().distance(b.direction()) <= SAME_DIRECTION
    };
    made.references.len() == file.references.len()
        && made.references.iter().zip(&file.references).all(is_same)
}

/// The patches of `model` in the order they are written: those listed, then the others.
fn patch_order(model: &BlockMeshModel) -> Vec<String> {
    let listed = &model.settings().patch_order;
    let mut names: Vec<String> = model.iter_patches().map(|p| p.name.clone()).collect();
    names.sort_by_key(|name| {
        let place = listed.iter().position(|listed| listed == name);
        (place.unwrap_or(usize::MAX), name.clone())
    });
    names
}

/// `settings` without what names elements by id, the order of the patches ([`patch_order`])
/// and the references ([`are_references_same`]) and the couples ([`marks::couples_in_file`]).
fn plain_settings(settings: &Settings) -> Settings {
    Settings {
        patch_order: Vec::new(),
        references: Vec::new(),
        relations: Vec::new(),
        locks: BTreeMap::new(),
        point_expressions: BTreeMap::new(),
        cell_expressions: BTreeMap::new(),
        patch_degenerate_faces: BTreeMap::new(),
        non_conformal: NonConformalSetup {
            couples: Vec::new(),
            ..settings.non_conformal.clone()
        },
        ..settings.clone()
    }
}

/// An edge's curve, from its lower to its higher end.
struct Curve {
    /// Its kind, with the names of a projection.
    kind: String,
    /// The points that shape it.
    points: Vec<DVec3>,
}

impl Curve {
    fn of(start: DVec3, end: DVec3, shape: &LineShape, is_reversed: bool) -> Self {
        let kind = match shape {
            LineShape::Straight => "straight".to_string(),
            LineShape::ArcThroughPoint(_) => "arc".to_string(),
            LineShape::ArcAngleAxis { .. } => "angle".to_string(),
            LineShape::Spline(_) => "spline".to_string(),
            LineShape::PolyLine(_) => "polyLine".to_string(),
            LineShape::BSpline(_) => "BSpline".to_string(),
            LineShape::Project(names) => format!("project {}", names.join(" ")),
            LineShape::ProjectCurve(names) => format!("projectCurve {}", names.join(" ")),
        };
        let mut points = handle_points(start, end, shape);
        if is_reversed {
            points.reverse();
        }
        Self { kind, points }
    }

    fn is_close_to(&self, other: &Self, tolerance: f64) -> bool {
        self.kind == other.kind
            && self.points.len() == other.points.len()
            && (self.points.iter().zip(&other.points))
                .all(|(a, b)| a.distance(*b) <= 100.0 * tolerance)
    }
}

/// The steps that give `model`, its points being those of `file` by `points`, the cells,
/// gradings, edge shapes and what is marked and related in `file` where they differ.
fn set_in_file(
    model: &BlockMeshModel,
    file: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
    tolerance: f64,
    has_loose: bool,
) -> Vec<StepAction> {
    let own: BTreeMap<VertexId, VertexId> =
        points.iter().map(|(id, other)| (*other, *id)).collect();
    let mut set = Vec::new();
    for (id, line) in file.iter_lines() {
        let (Some(a), Some(b)) = (own.get(&line.start), own.get(&line.end)) else {
            continue;
        };
        let standing = (model.find_line_between(*a, *b)).and_then(|id| model.line(id));
        let ends = |model: &BlockMeshModel, line: &mesh_model::Line| {
            let at = |id: VertexId| model.vertex(id).map(|v| v.world_position);
            Some((at(line.start)?, at(line.end)?))
        };
        let (Some(standing), Some((start, end))) = (standing, ends(file, line)) else {
            continue;
        };
        let Some((own_start, own_end)) = ends(model, standing) else {
            continue;
        };
        let in_file = Curve::of(start, end, &line.shape, false);
        let in_model = Curve::of(own_start, own_end, &standing.shape, standing.start != *a);
        if !in_file.is_close_to(&in_model, tolerance) && file.line(id).is_some() {
            set.extend(curve(model, *a, *b, &line.shape));
        }
    }
    for (id, block) in file.iter_blocks() {
        let corners: Option<Vec<VertexId>> = (block.vertices.iter())
            .map(|v| own.get(v).copied())
            .collect();
        let Some(own_id) = corners.and_then(|corners| model.find_block_by_corners(&corners)) else {
            continue;
        };
        let Some(standing) = model.block(own_id) else {
            continue;
        };
        let (links, own_links) = (cell_links(file, id), cell_links(model, own_id));
        let entries = block.grading.edge_entries();
        let own_entries = standing.grading.edge_entries();
        let settings = CellSettings {
            counts: std::array::from_fn(|d| {
                let is_same = block.cells[d] == standing.cells[d] && links[d] == own_links[d];
                (!is_same).then(|| StepValue {
                    value: f64::from(block.cells[d]),
                    expression: links[d].clone(),
                })
            }),
            gradings: Default::default(),
            edges: (entries.into_iter().zip(own_entries).enumerate())
                .filter(|(_, (entry, own))| entry != own)
                .map(|(edge, (entry, _))| (edge, entry))
                .collect(),
        };
        if !settings.is_empty() {
            let block = own_id;
            set.push(Adjustment::Cells { block, settings });
        }
    }
    (set.into_iter())
        .map(|adjustment| StepAction::Adjust(Box::new(adjustment)))
        .chain(marks_in_file(model, file, points))
        .chain(marks::couples_in_file(model, file, tolerance))
        .chain(relations::differences(
            model, file, points, tolerance, has_loose,
        ))
        .collect()
}

/// The steps that give `model`, its points being those of `file` by `points`, the patches and
/// regions of `file` where they differ.
fn marks_in_file(
    model: &BlockMeshModel,
    file: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
) -> Vec<StepAction> {
    let own: BTreeMap<VertexId, VertexId> =
        points.iter().map(|(id, other)| (*other, *id)).collect();
    let mut marks = Vec::new();
    let mut in_patches: BTreeSet<FaceId> = BTreeSet::new();
    for patch in file.iter_patches() {
        let faces: BTreeSet<FaceId> = (patch.faces.iter())
            .filter_map(|id| {
                let corners = &file.face(*id)?.vertices;
                let corners: Option<Vec<VertexId>> =
                    corners.iter().map(|v| own.get(v).copied()).collect();
                model.find_face_by_loop(&corners?)
            })
            .collect();
        in_patches.extend(&faces);
        let (name, patch_type) = (patch.name.clone(), patch.patch_type.clone());
        let groups = patch.groups.clone();
        let Some(standing) = model.patch(&name) else {
            marks.push(Mark::Faces {
                faces: faces.into_iter().collect(),
                to: Some(PatchTarget::New {
                    name,
                    patch_type,
                    groups,
                }),
            });
            continue;
        };
        let new: Vec<FaceId> = (faces.into_iter())
            .filter(|id| !standing.faces.contains(id))
            .collect();
        let is_edited = (&standing.patch_type, &standing.groups) != (&patch_type, &groups);
        if !new.is_empty() {
            marks.push(Mark::Faces {
                faces: new,
                to: Some(PatchTarget::Existing(name.clone())),
            });
        }
        if is_edited {
            marks.push(Mark::EditPatch {
                patch: Some(name.clone()),
                name,
                patch_type,
                groups,
                couples_partner: false,
            });
        }
    }
    let is_kept = |name: &str| file.patch(name).is_some();
    let freed: Vec<FaceId> = (model.iter_patches().filter(|patch| is_kept(&patch.name)))
        .flat_map(|patch| patch.faces.iter().copied())
        .filter(|id| !in_patches.contains(id))
        .collect();
    if !freed.is_empty() {
        marks.push(Mark::Faces {
            faces: freed,
            to: None,
        });
    }
    let gone = model.iter_patches().filter(|patch| !is_kept(&patch.name));
    marks.extend(gone.map(|patch| Mark::DeletePatch(patch.name.clone())));
    if let Some(default) = &file.settings().default_patch
        && model.settings().default_patch.as_ref() != Some(default)
    {
        marks.push(Mark::EditPatch {
            patch: None,
            name: default.name.clone(),
            patch_type: default.patch_type.clone(),
            groups: Vec::new(),
            couples_partner: false,
        });
    }
    let mut regions: BTreeMap<Option<String>, Vec<BlockId>> = BTreeMap::new();
    for (_, block) in file.iter_blocks() {
        let corners: Option<Vec<VertexId>> = (block.vertices.iter())
            .map(|v| own.get(v).copied())
            .collect();
        let id = corners.and_then(|corners| model.find_block_by_corners(&corners));
        if let Some(id) = id.filter(|id| model.block(*id).is_some_and(|b| b.zone != block.zone)) {
            regions.entry(block.zone.clone()).or_default().push(id);
        }
    }
    marks.extend(
        regions
            .into_iter()
            .map(|(region, blocks)| Mark::Region { blocks, region }),
    );
    (marks.into_iter())
        .map(|mark| StepAction::Mark(Box::new(mark)))
        .collect()
}

/// True if what `step` made is not in `model` any more: a later step deleted it.
fn is_deleted(step: &Step, model: &BlockMeshModel) -> bool {
    let made = &step.made;
    match &step.action {
        StepAction::Vertex { corner } => model.vertex(corner.point).is_none(),
        StepAction::Edge { .. } => made.lines.values().all(|id| model.line(*id).is_none()),
        StepAction::Face { .. } => made.faces.values().all(|id| model.face(*id).is_none()),
        StepAction::Block { .. } => made.blocks.values().all(|id| model.block(*id).is_none()),
        _ => false,
    }
}

/// Makes the steps of `tree` (carried out) follow `file`, which was changed outside the
/// program: the tree, its model and what changed. `None` if they cannot.
fn follow(
    tree: &StepTree,
    file: &BlockMeshModel,
    written: &Written,
    tolerance: f64,
) -> Option<(StepTree, BlockMeshModel, Message<ReportId>)> {
    let ids = &written.ids;
    let mut ids = ids.clone();
    ids.reserve_ids_of(file);
    // Units and names, geometry, variables: what holds for the whole file is as it says.
    let mut base = tree.base()?.clone();
    let own = base.settings().clone();
    let of_steps: BTreeSet<StepName> = (tree.steps().iter())
        .flat_map(|step| step.action.names_made())
        .collect();
    let in_file = file.settings();
    let settings = Settings {
        // What the steps make is not there before them.
        references: (in_file.references.iter())
            .filter(|own| !of_steps.contains(&StepName::Reference(own.name.clone())))
            .cloned()
            .collect(),
        geometry: (in_file.geometry.iter())
            .filter(|own| !of_steps.contains(&StepName::Geometry(own.name.clone())))
            .cloned()
            .collect(),
        patch_order: own.patch_order,
        relations: own.relations,
        locks: own.locks,
        point_expressions: own.point_expressions,
        cell_expressions: own.cell_expressions,
        patch_degenerate_faces: own.patch_degenerate_faces,
        non_conformal: NonConformalSetup {
            couples: own.non_conformal.couples,
            ..in_file.non_conformal.clone()
        },
        ..in_file.clone()
    };
    ModelCommand::set_settings(settings).apply(&mut base).ok()?;
    for patch in file.iter_patches() {
        if let Some(own) = base.patch(&patch.name) {
            let changed = mesh_model::Patch {
                faces: own.faces.clone(),
                ..patch.clone()
            };
            ModelCommand::set_patch(changed).apply(&mut base).ok()?;
        }
    }
    let mut tree = tree.with_base(base);
    let is_active = |step: &Step| step.outcome == StepOutcome::Active;
    let file_blocks: BTreeSet<Vec<VertexId>> = file
        .iter_blocks()
        .map(|(_, b)| element_key(&b.vertices))
        .collect();
    let file_faces: BTreeSet<Vec<VertexId>> = file
        .iter_faces()
        .map(|(_, f)| element_key(&f.vertices))
        .collect();
    let file_lines: BTreeSet<Vec<VertexId>> = file
        .iter_lines()
        .map(|(_, l)| element_key(&[l.start, l.end]))
        .collect();

    // What a step made and the file lacks switches the step off, until nothing is left over.
    let mut n_gone = 0;
    let (mut model, mut points);
    loop {
        (tree, model) = tree.redone(&ids);
        points = match_points(&model, file, &written.labels, tolerance);
        let gone: Vec<usize> = (tree.steps().iter().enumerate())
            .filter(|(_, step)| is_active(step) && !is_deleted(step, &model))
            .filter(|(_, step)| {
                let corners: Vec<VertexId> =
                    step.action.corners().iter().map(|c| c.point).collect();
                let key = mapped(&corners, &points);
                let is_there = |elements: &BTreeSet<Vec<VertexId>>| {
                    key.as_ref().is_some_and(|key| elements.contains(key))
                };
                match &step.action {
                    StepAction::Outside { .. }
                    | StepAction::Transform(_)
                    | StepAction::Adjust(_)
                    | StepAction::Mark(_)
                    | StepAction::Relate(_)
                    | StepAction::Delete { .. } => false,
                    StepAction::Vertex { .. } => key.is_none(),
                    StepAction::Edge { .. } if written.has_loose => !is_there(&file_lines),
                    StepAction::Face { .. } if written.has_loose => !is_there(&file_faces),
                    StepAction::Edge { .. } | StepAction::Face { .. } => key.is_none(),
                    StepAction::Block { .. } => !is_there(&file_blocks),
                    StepAction::Extrude { .. } | StepAction::Build(_) => {
                        let standing =
                            (step.made.blocks.iter()).filter(|(_, id)| model.block(**id).is_some());
                        standing.into_iter().any(|(key, _)| {
                            !mapped(key, &points).is_some_and(|key| file_blocks.contains(&key))
                        })
                    }
                }
            })
            .map(|(index, _)| index)
            .collect();
        if gone.is_empty() {
            break;
        }
        n_gone += gone.len();
        for index in gone {
            tree = tree.with_suppressed(index, true);
        }
    }

    // Cells of a step's blocks that were changed belong to the step.
    let mut has_new_values = tree.base()?.settings().variables != own.variables;
    for (index, step) in tree.clone().steps().iter().enumerate() {
        if !is_active(step) {
            continue;
        }
        for (own_key, own_id) in &step.made.blocks {
            let Some(standing) = model.block(*own_id) else {
                continue;
            };
            let key = mapped(own_key, &points)?;
            let (id, block) = file
                .iter_blocks()
                .find(|(_, b)| element_key(&b.vertices) == key)?;
            let links = cell_links(file, id);
            if block.cells == standing.cells && links == cell_links(&model, *own_id) {
                continue;
            }
            has_new_values = true;
            let along_direction = direction_along(&standing.vertices, &step.made.copies);
            tree = tree.with_changed(index, |step| match &mut step.action {
                StepAction::Block { cells, .. } => {
                    cells.typed = Some(block.cells);
                    cells.links = links;
                }
                StepAction::Extrude { along, .. } => {
                    if let Some(d) = along_direction {
                        along.typed = Some(block.cells[d]);
                        along.link.clone_from(&links[d]);
                    }
                }
                _ => {}
            });
        }
    }

    // Points that are elsewhere now: one step at the end.
    let placed_in_file = |id: VertexId| -> Option<Placed> {
        let bounds = file.settings().point_expressions.get(&id);
        Some(Placed {
            position: file.vertex(id)?.world_position,
            expressions: std::array::from_fn(|axis| {
                Some(bounds?[axis].as_ref()?.expression.clone())
            }),
        })
    };
    let mut moved = Vec::new();
    for (id, other) in &points {
        let is_elsewhere = model
            .vertex(*id)?
            .world_position
            .distance(file.vertex(*other)?.world_position)
            > tolerance;
        let is_given_otherwise = expressions(model.settings().point_expressions.get(id))
            != expressions(file.settings().point_expressions.get(other));
        if is_elsewhere || is_given_otherwise {
            moved.push(StepCorner {
                point: *id,
                placed: Some(placed_in_file(*other)?),
            });
        }
    }
    let n_moved = moved.len();
    let mut new = Vec::new();
    if !moved.is_empty() {
        new.push(StepAction::Outside { points: moved });
    }

    // What the steps do not make: steps that create it.
    let n_before = new.len();
    let mut to_made: BTreeMap<VertexId, VertexId> =
        points.iter().map(|(id, other)| (*other, *id)).collect();
    let made_keys = |keys: Vec<Vec<VertexId>>| -> BTreeSet<Vec<VertexId>> {
        keys.iter().filter_map(|key| mapped(key, &points)).collect()
    };
    let made_blocks = made_keys(
        model
            .iter_blocks()
            .map(|(_, b)| element_key(&b.vertices))
            .collect(),
    );
    let new_blocks: Vec<(BlockId, &mesh_model::Block)> = (file.iter_blocks())
        .filter(|(_, b)| !made_blocks.contains(&element_key(&b.vertices)))
        .collect();
    let in_new_blocks: BTreeSet<VertexId> =
        new_blocks.iter().flat_map(|(_, b)| b.vertices).collect();
    for (id, _) in file.iter_vertices() {
        if !to_made.contains_key(&id) && !in_new_blocks.contains(&id) {
            let point = ids.allocate_vertex_id();
            to_made.insert(id, point);
            let corner = StepCorner {
                point,
                placed: placed_in_file(id),
            };
            new.push(StepAction::Vertex { corner });
        }
    }
    let mut block_loops = BTreeSet::new();
    let mut block_sides = BTreeSet::new();
    for (_, block) in file.iter_blocks() {
        for loop_ids in mesh_model::hex_face_loops(&block.vertices) {
            let n = loop_ids.len();
            block_sides.extend((0..n).map(|i| element_key(&[loop_ids[i], loop_ids[(i + 1) % n]])));
            block_loops.insert(element_key(&loop_ids));
        }
    }
    for (id, block) in new_blocks {
        let corners = block.vertices.map(|v| {
            let is_new = !to_made.contains_key(&v);
            let point = *to_made.entry(v).or_insert_with(|| ids.allocate_vertex_id());
            StepCorner {
                point,
                placed: is_new.then(|| placed_in_file(v)).flatten(),
            }
        });
        new.push(StepAction::Block {
            corners: Box::new(corners),
            faces: Vec::new(),
            cells: StepCells {
                fallback: crate::editing::blocks::NEW_BLOCK_CELLS,
                typed: Some(block.cells),
                links: cell_links(file, id),
            },
        });
    }
    let pick = |points: &[VertexId]| -> Option<Vec<StepCorner>> {
        (points.iter())
            .map(|v| Some(StepCorner::picked(*to_made.get(v)?)))
            .collect()
    };
    let made_faces = made_keys(
        model
            .iter_faces()
            .map(|(_, f)| element_key(&f.vertices))
            .collect(),
    );
    let mut sides = block_sides;
    for (_, face) in file.iter_faces() {
        let key = element_key(&face.vertices);
        let n = face.vertices.len();
        sides.extend((0..n).map(|i| element_key(&[face.vertices[i], face.vertices[(i + 1) % n]])));
        if !block_loops.contains(&key) && !made_faces.contains(&key) {
            new.push(StepAction::Face {
                corners: pick(&face.vertices)?,
                edges: Vec::new(),
            });
        }
    }
    let made_lines = made_keys(
        model
            .iter_lines()
            .map(|(_, l)| element_key(&[l.start, l.end]))
            .collect(),
    );
    for key in &file_lines {
        if !sides.contains(key) && !made_lines.contains(key) {
            new.push(StepAction::Edge {
                corners: pick(key)?.try_into().ok()?,
            });
        }
    }
    let n_new = new.len() - n_before;
    if !new.is_empty() {
        let base = tree.base()?.clone();
        tree = tree.with_new(&base, new.into_iter().map(Step::new).collect());
    }

    let (mut tree, mut model) = tree.redone(&ids);
    let points: BTreeMap<VertexId, VertexId> = (to_made.into_iter())
        .map(|(other, id)| (id, other))
        .collect();
    // Cells, gradings and shapes that differ still: steps that set them.
    let set = set_in_file(&model, file, &points, tolerance, written.has_loose);
    if !set.is_empty() {
        has_new_values = true;
        let base = tree.base()?.clone();
        (tree, model) = tree
            .with_new(&base, set.into_iter().map(Step::new).collect())
            .redone(&model);
    }
    // The patches of new steps come after the others.
    if !is_same(&model, file, &points, tolerance, written.has_loose, false) {
        return None;
    }
    let count = |id: ReportId, n: usize| (n > 0).then(|| Message::new(id).with("n", n));
    let mut changes: Vec<Message<ReportId>> = [
        count(report::steps::CHANGED_MOVED, n_moved),
        count(report::steps::CHANGED_GONE, n_gone),
        count(report::steps::CHANGED_NEW, n_new),
    ]
    .into_iter()
    .flatten()
    .collect();
    if has_new_values || changes.is_empty() {
        changes.push(Message::new(report::steps::CHANGED_VALUES));
    }
    let changes = text_src::joined(changes, report::common::LIST_AND)?;
    Some((tree, model, changes))
}
