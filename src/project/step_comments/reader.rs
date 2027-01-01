//! Reading the step comments back.

use super::{
    IDS_WORD, MORE_WORD, OPENED_COUPLES_WORD, OPENED_OFF_WORD, OPENED_POINTS_WORD, OPENED_WORD,
    STEP_WORD, VERSION, step_line,
};
use crate::editing::step_changes::{Change, MoveAlong, StepPivot, Transform};
use crate::editing::steps::{
    Part, Placed, Step, StepAction, StepCells, StepCorner, StepCount, StepTree, StepValue,
};
use crate::project::step_comments::adjustments;
use crate::project::step_comments::builds;
use crate::project::step_comments::ids::GivenIds;
use crate::project::step_comments::marks;
use crate::project::step_comments::relations;
use crate::selection::element_key;
use dialects::Dialect;
use dialects::openfoam14::{OpenFoam14, metres_per_dictionary_unit};
use foam_dict::IncludeResolver;
use glam::{DMat3, DVec3};
use mesh_model::{BlockId, BlockMeshModel, ModelCommand, VertexId};
use std::collections::{BTreeMap, BTreeSet};
use text_src::{Message, ReportId, report};

/// Reads one step after the other.
pub(super) struct Reader {
    /// Gives out the ids.
    pub(super) ids: BlockMeshModel,
    /// Metres per unit of the file.
    pub(super) factor: f64,
    /// The points by their names in the comments.
    pub(super) points: BTreeMap<String, VertexId>,
    /// The label each point had in the file.
    pub(super) labels: BTreeMap<VertexId, String>,
    /// The id each label of the file that no opened point has stands for.
    pub(super) ids_by_label: BTreeMap<String, VertexId>,
    /// The id of each point of a step that is not in the file.
    pub(super) ids_by_name: BTreeMap<String, VertexId>,
    /// The ids of the elements of the steps, if the file gives them.
    pub(super) given: GivenIds,
    /// The steps read so far.
    pub(super) steps: Vec<Step>,
}

impl Reader {
    /// Gives the other points of `file` their ids in its order, so that it is written in the same
    /// order again; those not in it any more (`gone` in `words`, the first line of the steps) get
    /// the places they had among them.
    fn name_file_points(&mut self, words: &[&str], file: &BlockMeshModel) {
        let gone = words.iter().position(|word| *word == "gone");
        let gone: Vec<(&str, &str)> = (gone.map_or(&[][..], |at| &words[at + 1..]).chunks(2))
            .filter_map(|pair| Some((*pair.first()?, *pair.get(1)?)))
            .collect();
        let taken: BTreeSet<&String> = self.labels.values().collect();
        let free: Vec<String> = (OpenFoam14.point_labels(file).into_values())
            .filter(|label| !taken.contains(label))
            .collect();
        for label in free.into_iter().map(Some).chain([None]) {
            let next = label.as_deref().unwrap_or("-");
            for (name, _) in gone.iter().filter(|(_, before)| *before == next) {
                let id = self.ids.allocate_vertex_id();
                self.ids_by_name.insert((*name).to_string(), id);
            }
            if let Some(label) = label {
                let id = self.ids.allocate_vertex_id();
                self.ids_by_label.insert(label, id);
            }
        }
    }

    /// The point a step makes that has `label` in the file (`-`: none), called `name`.
    pub(super) fn new_point(&mut self, name: String, label: &str) -> VertexId {
        let id = (self.ids_by_label.remove(label))
            .or_else(|| self.ids_by_name.remove(&name))
            .unwrap_or_else(|| self.ids.allocate_vertex_id());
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
    pub(super) fn parts(&mut self, base: &BlockMeshModel, tokens: &[Token]) -> Option<Vec<Part>> {
        let mut parts = self.parts_in_order(base, tokens)?;
        parts.sort();
        (!parts.is_empty()).then_some(parts)
    }

    /// [`Self::parts`] in the order they are written; there may be none.
    pub(super) fn parts_in_order(
        &mut self,
        base: &BlockMeshModel,
        tokens: &[Token],
    ) -> Option<Vec<Part>> {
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
    pub(super) fn blocks(
        &mut self,
        base: &BlockMeshModel,
        tokens: &[Token],
    ) -> Option<Vec<BlockId>> {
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
                    let given = self.given.block(maker, points);
                    *(step.made.blocks.entry(key))
                        .or_insert_with(|| given.unwrap_or_else(|| ids.allocate_block_id()))
                }
            });
        }
        Some(found)
    }

    pub(super) fn placed(&self, group: &[&str]) -> Option<Placed> {
        let [x, y, z] = group else {
            return None;
        };
        let [x, y, z] = [value_of(x)?, value_of(y)?, value_of(z)?];
        Some(Placed {
            position: DVec3::new(x.0, y.0, z.0) * self.factor,
            expressions: [x.1, y.1, z.1],
            is_anchored: false,
        })
    }

    /// The position `at` of a point, `anchored` if `rest` says so; and what follows that.
    fn placed_point<'t, 'a>(
        &self,
        at: &[&str],
        rest: &'t [Token<'a>],
    ) -> Option<(Placed, &'t [Token<'a>])> {
        let mut placed = self.placed(at)?;
        if let [Token::Word("anchored"), tail @ ..] = rest {
            placed.is_anchored = true;
            return Some((placed, tail));
        }
        Some((placed, rest))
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
                    let (placed, tail) = self.placed_point(at, tail)?;
                    texts.push(CornerText::New(label, placed));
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
    pub(super) fn key(&self, group: &[&str]) -> Option<Vec<VertexId>> {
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
                let (placed, tail) = self.placed_point(at, tail)?;
                points.push(StepCorner {
                    point: *self.points.get(*name)?,
                    placed: Some(placed),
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
    pub(super) fn edges(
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
                    let given = self.given.line(maker, points);
                    *(step.made.lines.entry(key))
                        .or_insert_with(|| given.unwrap_or_else(|| ids.allocate_line_id()))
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
                    let given = self.given.face(maker, points);
                    *(step.made.faces.entry(key))
                        .or_insert_with(|| given.unwrap_or_else(|| ids.allocate_face_id()))
                }
            });
        }
        Some(found)
    }
}

/// A corner as read: a point by name, or a new one with its label.
pub(super) enum CornerText<'a> {
    Named(&'a str),
    New(&'a str, Placed),
}

/// Reads the lines of the steps after their `header`.
///
/// # Errors
/// Why they cannot be read.
pub(super) fn read_written(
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

    let mut reader = Reader {
        ids: base.clone(),
        factor: metres_per_dictionary_unit(&base.settings().scaling),
        points: BTreeMap::new(),
        labels: BTreeMap::new(),
        ids_by_label: BTreeMap::new(),
        ids_by_name: BTreeMap::new(),
        given: GivenIds::default(),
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
    reader.name_file_points(&words, file);
    for line in lines.iter().filter_map(|line| line.strip_prefix(IDS_WORD)) {
        let taken = reader.given.take(line, &mut reader.ids);
        taken.ok_or_else(|| unreadable(line))?;
    }
    let has_ids = !reader.given.is_empty();
    for line in lines.iter().filter_map(|line| line.strip_prefix(STEP_WORD)) {
        let step = tokens(line).and_then(|tokens| reader.step(&base, &tokens));
        reader.steps.push(step.ok_or_else(|| unreadable(line))?);
    }
    reader.give_ids();
    let suppressed = (lines.iter())
        .find_map(|line| line.strip_prefix(OPENED_OFF_WORD))
        .map_or_else(Vec::new, |places| {
            (places.split_whitespace())
                .filter_map(|place| place.parse().ok())
                .collect()
        });
    Ok(Written {
        suppressed,
        tree: match has_ids {
            true => StepTree::from_parts(base, reader.steps).with_sorted_picks(),
            false => StepTree::from_parts(base, reader.steps),
        },
        ids: reader.ids,
        has_ids,
        labels: reader.labels,
        digits,
        has_loose: loose != "no",
        body: body.to_string(),
    })
}

/// What the lines of the steps hold.
pub(super) struct Written {
    /// The steps, not carried out yet.
    pub(super) tree: StepTree,
    /// The places of the steps of the opened elements that are switched off.
    pub(super) suppressed: Vec<usize>,
    /// A model that has given out every id the steps use.
    pub(super) ids: BlockMeshModel,
    /// True if the file says the order of the ids of what the steps made.
    pub(super) has_ids: bool,
    /// The label each point had in the file.
    pub(super) labels: BTreeMap<VertexId, String>,
    /// The significant digits of the file.
    pub(super) digits: u32,
    /// True if the file held the loose edges and faces.
    pub(super) has_loose: bool,
    /// The fingerprint of the rest of the file when it was written.
    pub(super) body: String,
}

/// A piece of a line: a word, or the words in a pair of brackets.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Token<'a> {
    Word(&'a str),
    Group(Vec<&'a str>),
}

/// `line` in pieces; `None` if a bracket is left open.
pub(super) fn tokens(line: &str) -> Option<Vec<Token<'_>>> {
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
pub(super) fn value_of(word: &str) -> Option<(f64, Option<String>)> {
    let (number, expression) = match word.split_once('=') {
        Some((number, expression)) => (number, Some(expression)),
        None => (word, None),
    };
    let number: f64 = number.parse().ok()?;
    let expression = expression.map(|e| e.replace('[', "(").replace(']', ")").replace('~', " "));
    number.is_finite().then_some((number, expression))
}

/// `word` as the value of a step, in units of `unit`.
pub(super) fn step_value(word: &str, unit: f64) -> Option<StepValue> {
    let (value, expression) = value_of(word)?;
    Some(StepValue {
        value: value * unit,
        expression,
    })
}

/// The lines of the steps in `text`, without the marker, those that go on joined.
pub(super) fn logical_lines(text: &str) -> Vec<String> {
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

/// The numbers and brackets after `word` in `tokens`: none if there is nothing; `None` if
/// there is something else.
pub(super) fn made_parts<'t>(
    tokens: &'t [Token],
    word: &str,
) -> Option<Vec<(usize, &'t [&'t str])>> {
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
