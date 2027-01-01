//! Writing the steps as comments.

use super::{
    EXACT_DIGITS, LINE_WIDTH, MORE_WORD, OPENED_COUPLES_WORD, OPENED_OFF_WORD, OPENED_POINTS_WORD,
    OPENED_WORD, STEP_WORD, STEPS_WORD, VERSION, body_fingerprint, expression_word,
};
use crate::editing::NewPoint;
use crate::editing::step_changes::{Change, MoveAlong, StepPivot, Transform};
use crate::editing::steps::{
    Part, Placed, Step, StepAction, StepCells, StepCorner, StepTree, StepValue, points_of_part,
};
use crate::project::step_comments::ids::{comes_back, id_lines};
use crate::project::step_comments::marks;
use dialects::ExportOptions;
use dialects::openfoam14::{OpenFoam14, PROGRAM_COMMENT, exact, metres_per_dictionary_unit};
use glam::DMat3;
use mesh_model::{BlockMeshModel, FaceId, VertexId};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Writes the steps of a model for its dictionary.
pub(super) struct Writer<'a> {
    /// The name of each point in the comments.
    pub(super) names: Names,
    /// What the steps made: the step of each part, counted from 1, and its points.
    pub(super) makers: BTreeMap<Part, (usize, &'a [VertexId])>,
    /// The model before the steps.
    pub(super) base: &'a BlockMeshModel,
    /// The label each point has in the file.
    pub(super) labels: &'a BTreeMap<VertexId, String>,
    /// Metres per unit of the file.
    pub(super) factor: f64,
    /// Units of the file per unit of the expressions.
    pub(super) ratio: f64,
    /// True to write the numbers expressions give instead.
    pub(super) evaluates: bool,
}

impl Writer<'_> {
    pub(super) fn name(&self, id: VertexId) -> &str {
        self.names.names.get(&id).map_or("?", String::as_str)
    }

    /// The step that made `part`, counted from 1 (0: it was there before), and its points, in
    /// the order of their names.
    fn origin(&self, part: Part) -> (usize, Vec<VertexId>) {
        let (number, mut points) = match self.makers.get(&part) {
            Some((number, points)) => (*number, points.to_vec()),
            None => (0, points_of_part(self.base, part)),
        };
        points.sort_by_key(|id| self.names.rank(*id));
        (number, points)
    }

    /// `number`, with the expression that gives it.
    pub(super) fn value(&self, number: String, expression: Option<&str>, ratio: f64) -> String {
        match expression.filter(|_| !self.evaluates) {
            None => number,
            Some(e) if (ratio - 1.0).abs() < 1e-12 => format!("{number}={}", expression_word(e)),
            Some(e) => format!("{number}=[{}]*{}", expression_word(e), exact(ratio)),
        }
    }

    pub(super) fn position(&self, placed: &Placed) -> String {
        let axes: [String; 3] = std::array::from_fn(|axis| {
            let number = exact(placed.position[axis] / self.factor);
            self.value(number, placed.expressions[axis].as_deref(), self.ratio)
        });
        format!("({})", axes.join(" "))
    }

    /// Where a step puts a point, and whether that is typed.
    fn placed_point(&self, placed: &Placed) -> String {
        let word = if placed.is_anchored { " anchored" } else { "" };
        self.position(placed) + word
    }

    fn corner(&self, corner: &StepCorner) -> String {
        match &corner.placed {
            None => self.name(corner.point).to_string(),
            Some(placed) => {
                let label = self.labels.get(&corner.point).map_or("-", String::as_str);
                format!("new {label} {}", self.placed_point(placed))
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
    pub(super) fn step_value(&self, value: &StepValue, unit: f64, ratio: f64) -> String {
        self.value(
            exact(value.value / unit),
            value.expression.as_deref(),
            ratio,
        )
    }

    /// The one part `part`: the number of its step and its points.
    pub(super) fn single(&self, part: Part) -> String {
        let (number, points) = self.origin(part);
        format!("{number} {}", self.points(&points))
    }

    /// `parts` by kind, sorted so that the same steps are always written the same way:
    /// ` points 1.1 blocks 10 (…)`.
    pub(super) fn list(&self, parts: &[Part]) -> String {
        let mut sorted = parts.to_vec();
        sorted.sort_by_cached_key(|part| {
            let kind = match part {
                Part::Point(_) => 0,
                Part::Line(_) => 1,
                Part::Face(_) => 2,
                Part::Block(_) => 3,
            };
            let (number, points) = match part {
                Part::Point(id) => (0, vec![*id]),
                part => self.origin(*part),
            };
            let ranks: Vec<usize> = points.iter().map(|id| self.names.rank(*id)).collect();
            (kind, number, ranks)
        });
        self.list_in_order(&sorted)
    }

    /// [`Self::list`] of `parts` whose order means something.
    pub(super) fn list_in_order(&self, parts: &[Part]) -> String {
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
                part => write!(text, " {}", self.single(*part)),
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

impl Writer<'_> {
    /// The label of a point in the file; `-` if it is not in it.
    fn label(&self, id: VertexId) -> &str {
        self.labels.get(&id).map_or("-", String::as_str)
    }

    /// What `step` does, as its line says it.
    fn action(&self, step: &Step) -> String {
        match &step.action {
            StepAction::Vertex { corner } => format!("vertex {}", self.corner(corner)),
            StepAction::Edge { corners } => format!("edge {}", self.corners(corners)),
            StepAction::Face { corners, edges } => {
                let mut line = format!("face {}", self.corners(corners));
                line += if edges.is_empty() { "" } else { " edges" };
                for id in edges {
                    let _ = write!(line, " {}", self.single(Part::Line(*id)));
                }
                line
            }
            StepAction::Block {
                corners,
                faces,
                cells,
            } => self.block(corners, faces, cells),
            StepAction::Extrude { .. } => self.extrusion(step),
            StepAction::Transform(transform) => {
                self.transform(transform)
                    + &self.list(&transform.picked)
                    + &marks::references_text(&transform.references)
            }
            StepAction::Build(build) => self.build(build, step),
            StepAction::Adjust(adjustment) => self.adjustment(adjustment),
            StepAction::Mark(mark) => self.mark(mark),
            StepAction::Relate(relate) => self.relate(relate),
            StepAction::Delete { picked, references } => {
                format!(
                    "delete{}{}",
                    self.list(picked),
                    marks::references_text(references)
                )
            }
            StepAction::Outside { points } => {
                let mut line = "outside".to_string();
                for corner in points {
                    if let Some(placed) = &corner.placed {
                        let (name, at) = (self.name(corner.point), self.placed_point(placed));
                        let _ = write!(line, " at {name} {at}");
                    }
                }
                line
            }
        }
    }

    /// A block of its own: its corners, its cells and the faces it was made from.
    fn block(&self, corners: &[StepCorner; 8], faces: &[FaceId], cells: &StepCells) -> String {
        let corners = self.corners(corners);
        let mut line = format!("block {corners} cells {}", cells.fallback);
        if let Some(typed) = cells.typed {
            let counts: [String; 3] = std::array::from_fn(|d| {
                self.value(typed[d].to_string(), cells.links[d].as_deref(), 1.0)
            });
            let _ = write!(line, " typed ({})", counts.join(" "));
        }
        line += if faces.is_empty() { "" } else { " faces" };
        for id in faces {
            let _ = write!(line, " {}", self.single(Part::Face(*id)));
        }
        line
    }

    /// An extrusion: its depth and direction, its cells, the faces and the copies of their
    /// points. Empty for another step.
    fn extrusion(&self, step: &Step) -> String {
        let StepAction::Extrude {
            faces,
            depth,
            toward,
            along,
        } = &step.action
        else {
            return String::new();
        };
        let number = exact(depth.value / self.factor);
        let depth = self.value(number, depth.expression.as_deref(), self.ratio);
        let toward = toward.to_array().map(exact).join(" ");
        let mut line = format!(
            "extrude depth {depth} toward ({toward}) cells {}",
            along.fallback
        );
        if let Some(typed) = along.typed {
            let count = self.value(typed.to_string(), along.link.as_deref(), 1.0);
            let _ = write!(line, " typed {count}");
        }
        let faces: Vec<Part> = faces.iter().copied().map(Part::Face).collect();
        line += &self.list(&faces);
        line += " copies";
        for (from, copy) in self.names.copies_of(step) {
            let _ = write!(line, " {} {}", self.name(from), self.label(copy));
        }
        line
    }
}

/// The comment lines that hold `tree` in the dictionary `text` written of `model` with
/// `options` (none: they go into an autosave); empty without steps or if the options leave the
/// comments out. If reading them back would give another mesh or another order, they also hold
/// the order of the ids (`ids`).
pub fn write(
    tree: &StepTree,
    model: &BlockMeshModel,
    options: &ExportOptions,
    text: &str,
) -> String {
    let lines = |with_ids: bool| lines_of(tree, model, options, text, with_ids);
    if text.is_empty() {
        return lines(true);
    }
    let plain = lines(false);
    if plain.is_empty() || comes_back(text, &plain, model) {
        plain
    } else {
        lines(true)
    }
}

/// [`write`], with or without the order of the ids.
fn lines_of(
    tree: &StepTree,
    model: &BlockMeshModel,
    options: &ExportOptions,
    text: &str,
    with_ids: bool,
) -> String {
    let (tree, suppressed) = &tree.as_written();
    let has_steps = !tree.steps().is_empty() || !suppressed.is_empty();
    let (Some(base), true) = (tree.base(), has_steps) else {
        return String::new();
    };
    let scaling = (options.scaling.clone()).unwrap_or_else(|| model.settings().scaling.clone());
    let digits = options.significant_digits.unwrap_or(EXACT_DIGITS);
    let opened = OpenFoam14.entries_text(
        base,
        &ExportOptions {
            scaling: Some(scaling.clone()),
            keeps_loose_geometry: true,
            // Exactly, however few the file has: the steps work on from it.
            significant_digits: None,
            evaluates_expressions: options.evaluates_expressions,
            leaves_comments_out: false,
        },
    );
    let (Ok(opened), false) = (opened, options.leaves_comments_out) else {
        return String::new();
    };
    let labels = OpenFoam14.point_labels(model);
    let factor = metres_per_dictionary_unit(&scaling);
    let names = Names::of(tree, base);
    let writer = Writer {
        names,
        makers: makers_of(tree),
        base,
        labels: &labels,
        factor,
        ratio: metres_per_dictionary_unit(&model.settings().scaling) / factor,
        evaluates: options.evaluates_expressions,
    };
    let loose = if options.keeps_loose_geometry {
        "yes"
    } else {
        "no"
    };
    let header = format!(
        "{STEPS_WORD}{VERSION} digits {digits} loose {loose} body {}{}",
        body_fingerprint(text),
        writer.names.gone(base, &labels)
    );
    let mut lines = wrapped(&header);
    lines.extend(
        (opened.lines().filter(|line| !line.trim().is_empty()))
            .map(|line| format!("{OPENED_WORD} {line}")),
    );
    let base_labels: Vec<&str> = base
        .iter_vertices()
        .map(|(id, _)| writer.label(id))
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
        let suppressed = if step.is_suppressed { "off " } else { "" };
        let automatic = if step.is_automatic { "auto " } else { "" };
        let action = writer.action(step);
        lines.extend(wrapped(&format!(
            "{STEP_WORD}{suppressed}{automatic}{action}"
        )));
    }
    if with_ids {
        lines.extend(id_lines(tree, &writer.names));
    }
    let mut out = String::new();
    for line in lines {
        let _ = writeln!(out, "{PROGRAM_COMMENT} {}", line.trim_end());
    }
    out
}

/// For each element a step made, the number of that step and the element's key in it.
pub(super) fn makers_of(tree: &StepTree) -> BTreeMap<Part, (usize, &[VertexId])> {
    let mut makers: BTreeMap<Part, (usize, &[VertexId])> = BTreeMap::new();
    for (number, step) in (1..).zip(tree.steps()) {
        let made = &step.made;
        let parts = (made.lines.iter().map(|(key, id)| (Part::Line(*id), key)))
            .chain(made.faces.iter().map(|(key, id)| (Part::Face(*id), key)))
            .chain(made.blocks.iter().map(|(key, id)| (Part::Block(*id), key)));
        for (part, key) in parts {
            makers.entry(part).or_insert((number, key));
        }
    }
    makers
}

/// `line` broken at spaces into lines of at most [`LINE_WIDTH`] characters, all but the
/// first starting with [`MORE_WORD`].
pub(super) fn wrapped(line: &str) -> Vec<String> {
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

/// The names of the points in the comments, and their order: that of the steps and, within a
/// step, that of the points each is made of. The ids play no part, since they are given out
/// anew when a file is opened.
#[derive(Default)]
pub(super) struct Names {
    pub(super) names: BTreeMap<VertexId, String>,
    pub(super) ranks: BTreeMap<VertexId, usize>,
}

impl Names {
    /// The names of the points of `base` (`o3`) and of those the steps of `tree` make (`2.4`).
    fn of(tree: &StepTree, base: &BlockMeshModel) -> Self {
        let mut own = Self::default();
        for (index, (id, _)) in base.iter_vertices().enumerate() {
            own.add(id, format!("o{index}"));
        }
        for (number, step) in (1..).zip(tree.steps()) {
            let new: BTreeSet<VertexId> = step.new_points().collect();
            for (place, corner) in (1..).zip(step.action.corners()) {
                if new.contains(&corner.point) {
                    own.add(corner.point, format!("{number}.{place}"));
                }
            }
            for (place, (_, copy)) in (1..).zip(own.copies_of(step)) {
                own.add(copy, format!("{number}.{place}"));
            }
            for (place, point) in (1..).zip(own.points_to_name(step)) {
                own.add(point.id, format!("{number}.{place}"));
            }
        }
        own
    }

    /// ` gone 2.4 7 …`: the points of steps without a label in the file, by their ids, each with
    /// the label that comes next.
    fn gone(&self, base: &BlockMeshModel, labels: &BTreeMap<VertexId, String>) -> String {
        let mut words = Vec::new();
        let mut next = "-";
        let of_steps = self
            .names
            .iter()
            .filter(|(id, _)| base.vertex(**id).is_none());
        for (id, name) in of_steps.rev() {
            match labels.get(id) {
                Some(label) => next = label,
                None => words.push(format!("{name} {next}")),
            }
        }
        words.reverse();
        let word = if words.is_empty() { "" } else { " gone " };
        format!("{word}{}", words.join(" "))
    }

    fn add(&mut self, id: VertexId, name: String) {
        self.names.insert(id, name);
        self.ranks.insert(id, self.ranks.len());
    }

    /// The place of `id` in the order of the names; last for one that has none (yet).
    pub(super) fn rank(&self, id: VertexId) -> usize {
        self.ranks.get(&id).copied().unwrap_or(usize::MAX)
    }

    /// The copies `step` made, in the order they are written: each point with its copy.
    fn copies_of(&self, step: &Step) -> Vec<(VertexId, VertexId)> {
        let mut copies: Vec<(VertexId, VertexId)> = (step.made.copies.iter())
            .map(|(from, copy)| (*from, *copy))
            .collect();
        copies.sort_by_key(|(from, _)| self.rank(*from));
        copies
    }

    /// The points `step` made of others, in the order they are written.
    pub(super) fn points_of<'s>(&self, step: &'s Step) -> Vec<&'s NewPoint> {
        let mut points: Vec<&NewPoint> = step.made.points.iter().collect();
        points.sort_by_key(|point| self.rank(point.id));
        points
    }

    /// The points `step` made of others, in the order they get their names: that of what they
    /// are made of. A cut can be made of cuts of the same step: those come after them.
    fn points_to_name<'s>(&self, step: &'s Step) -> Vec<&'s NewPoint> {
        let mut left: Vec<&NewPoint> = step.made.points.iter().collect();
        let mut ranks: BTreeMap<VertexId, usize> = BTreeMap::new();
        let mut sorted = Vec::with_capacity(left.len());
        while !left.is_empty() {
            let is_known = |id: &VertexId| self.ranks.contains_key(id) || ranks.contains_key(id);
            let (mut ready, rest): (Vec<_>, Vec<_>) =
                (left.into_iter()).partition(|point| point.from.iter().all(is_known));
            if ready.is_empty() {
                sorted.extend(rest);
                break;
            }
            let rank = |id: &VertexId| ranks.get(id).copied().unwrap_or_else(|| self.rank(*id));
            ready.sort_by_cached_key(|point| {
                let mut from: Vec<usize> = point.from.iter().map(rank).collect();
                from.sort_unstable();
                (point.index, from)
            });
            for point in &ready {
                ranks.insert(point.id, self.ranks.len() + ranks.len());
            }
            sorted.extend(ready);
            left = rest;
        }
        sorted
    }
}
