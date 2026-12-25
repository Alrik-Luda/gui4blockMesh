//! Relations and locks as marked comments.
//!
//! blockMesh has no idea what a relation is, and that is fine: the export writes plain
//! coordinates, and the relations and locks ride along as comments that blockMesh skips
//! and the reader picks up again, the same trick loose geometry uses. One line each:
//!
//! ```text
//! // gui4blockMesh: relations and locks between edges and points, kept for the GUI
//! // gui4blockMesh relation along-x (0 1)
//! // gui4blockMesh relation parallel (0 1) (3 2)
//! // gui4blockMesh relation fixed-length 0.5 (0 1)
//! // gui4blockMesh relation tangent flipped (0 1) (1 2)
//! // gui4blockMesh lock point 4 x y z
//! // gui4blockMesh lock block (0 1 2 3 4 5 6 7) z turns z
//! // gui4blockMesh anchor 0 1 4
//! // gui4blockMesh reference plane inletPlane (0.29 0 0) (1 0 0)
//! // gui4blockMesh reference axis Axis1 (0 0 0) (0 0 1)
//! ```
//!
//! After `relation` comes the kind's word ([`RelationKind::word`]), for `on-plane` the
//! reference plane's name, its value when it has one (in dictionary units, like the
//! coordinates), then `expr:` and the expression giving the value, if one does (no spaces,
//! square brackets for round ones, e.g. `expr:2*[L+H]`), for areas `limits:` with the largest
//! stretch and smallest corner angle of a face, `flipped` when it holds the other of its
//! two ways ([`Relation::is_flipped`]), then the elements in the relation's
//! order, reference first: an edge is its two point labels in brackets, a
//! point is a bare label. After `lock` comes the element (a
//! point label, or the labels of an edge, a face or a block's eight corners in brackets),
//! the coordinates it keeps and, after `turns`, the axes it does not turn about. After
//! `anchor` come the labels of the points relations may never move. Labels are
//! the ones the dictionary uses (indices, or names for named points), so the comments stay
//! true for exactly the file they are in.
//!
//! After `reference` come `plane` or `axis`, the name, a point (in dictionary units) and the
//! normal or direction.
//!
//! An element that is not written (a loose edge the export leaves out) takes its relations
//! and locks with it. A comment that names something missing, or a relation that no longer
//! makes sense, is reported and skipped on reading, never guessed at.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use glam::DVec3;
use mesh_model::relations::measure::fit_problem;
use mesh_model::{
    AreaLimits, Axis, BlockMeshModel, HEX_EDGE_CORNERS, LineId, LineShape, LockAxes, LockedElement,
    Reference, RelatedElement, Relation, RelationKind, ValueUnit, VertexId,
};

use super::format::{direction, exact, number, point};
use super::{ExportPlan, LOOSE_GEOMETRY_MARKER, LooseGeometry};
use crate::{ImportIssue, Severity};
use text_src::{Message, ReportId, report};

/// The word after the marker that starts a relation comment.
const RELATION_WORD: &str = "relation";
/// The word in a relation comment that says it holds the other way round.
const FLIPPED_WORD: &str = "flipped";
/// The word after the marker that starts a lock comment.
const LOCK_WORD: &str = "lock";
/// The word after the marker that starts the comment naming the anchored points.
const ANCHOR_WORD: &str = "anchor";
/// The word after the marker that starts a reference plane or axis comment.
const REFERENCE_WORD: &str = "reference";
/// The word of a reference plane.
const PLANE_WORD: &str = "plane";
/// The word of a reference axis.
const AXIS_WORD: &str = "axis";
/// The word in a lock comment before the axes it does not turn about.
const TURNS_WORD: &str = "turns";

/// The lines that exist again when the written file is read back: curved lines (the
/// `edges` list keeps them), the edges of written blocks and, when kept, the loose edges
/// and the sides of loose faces.
fn lines_read_back(
    model: &BlockMeshModel,
    plan: &ExportPlan,
    loose: Option<&LooseGeometry>,
) -> BTreeSet<LineId> {
    let pair = |a: VertexId, b: VertexId| (a.min(b), a.max(b));
    let mut ends: BTreeSet<(VertexId, VertexId)> = BTreeSet::new();
    for written in &plan.blocks {
        if let Some(block) = model.block(written.id) {
            ends.extend(
                HEX_EDGE_CORNERS
                    .iter()
                    .map(|[i, j]| pair(block.vertices[*i], block.vertices[*j])),
            );
        }
    }
    if let Some(loose) = loose {
        ends.extend(loose.edges.iter().map(|(a, b)| pair(*a, *b)));
        for face in &loose.faces {
            ends.extend((0..face.len()).map(|i| pair(face[i], face[(i + 1) % face.len()])));
        }
    }
    model
        .iter_lines()
        .filter(|(_, line)| {
            !matches!(line.shape, LineShape::Straight) || ends.contains(&pair(line.start, line.end))
        })
        .map(|(id, _)| id)
        .collect()
}

/// Writes the relations and locks of `model` whose elements are written, under a heading;
/// nothing without any. `loose` is the loose geometry the export keeps, if it keeps it.
pub(super) fn write(
    out: &mut String,
    model: &BlockMeshModel,
    plan: &ExportPlan,
    loose: Option<&LooseGeometry>,
) {
    let settings = model.settings();
    let anchored: Vec<&str> = model
        .iter_anchored()
        .map(|(id, _)| plan.label(id))
        .collect();
    if settings.relations.is_empty()
        && settings.locks.is_empty()
        && anchored.is_empty()
        && settings.references.is_empty()
    {
        return;
    }
    let read_back = lines_read_back(model, plan, loose);
    let edge_text = |id: &LineId| -> Option<String> {
        let line = model.line(*id).filter(|_| read_back.contains(id))?;
        Some(format!(
            "({} {})",
            plan.label(line.start),
            plan.label(line.end)
        ))
    };
    let mut lines = Vec::new();
    for relation in &settings.relations {
        let elements: Option<Vec<String>> = relation
            .elements()
            .iter()
            .map(|element| match element {
                RelatedElement::Point(p) => Some(plan.label(*p).to_string()),
                RelatedElement::Edge(id) => edge_text(id),
            })
            .collect();
        let Some(elements) = elements else {
            continue;
        };
        let mut words = vec![relation.kind.word()];
        if let Some(plane) = &relation.plane {
            words.push(plane.clone());
        }
        if relation.kind.has_value() {
            // In the dictionary's units (squared for an area), an angle in degrees.
            let unit = relation.kind.value_unit();
            let shown = unit.shown(relation.value, plan.factor);
            words.push(match unit {
                ValueUnit::Length => number(shown),
                ValueUnit::Angle | ValueUnit::Area | ValueUnit::Ratio => exact(shown),
            });
        }
        if let Some(expression) = &relation.expression
            && relation.kind.has_value()
        {
            words.push(expression_word(expression));
        }
        if let Some(limits) = relation.limits.filter(|_| relation.kind.takes_faces()) {
            words.push(limits_word(limits));
        }
        if relation.is_flipped {
            words.push(FLIPPED_WORD.to_string());
        }
        words.extend(elements);
        lines.push(format!(
            "{LOOSE_GEOMETRY_MARKER} {RELATION_WORD} {}",
            words.join(" ")
        ));
    }
    for (element, axes) in &settings.locks {
        let reference = match element {
            LockedElement::Point(id) => Some(plan.label(*id).to_string()),
            LockedElement::Edge(id) => edge_text(id),
            LockedElement::Face(id) => model
                .face(*id)
                .filter(|face| {
                    plan.count_blocks_using_loop(&face.vertices) > 0
                        || loose.is_some_and(|l| l.faces.contains(&face.vertices))
                })
                .map(|face| format!("({})", plan.loop_labels(&face.vertices))),
            LockedElement::Block(id) => plan
                .blocks
                .iter()
                .find(|written| written.id == *id)
                .and_then(|_| model.block(*id))
                .map(|block| {
                    let labels: Vec<&str> = block.vertices.iter().map(|v| plan.label(*v)).collect();
                    format!("({})", labels.join(" "))
                }),
        };
        let Some(reference) = reference else {
            continue;
        };
        lines.push(format!(
            "{LOOSE_GEOMETRY_MARKER} {LOCK_WORD} {} {reference} {}",
            element_word(*element),
            axes_words(axes)
        ));
    }
    if !anchored.is_empty() {
        lines.push(format!(
            "{LOOSE_GEOMETRY_MARKER} {ANCHOR_WORD} {}",
            anchored.join(" ")
        ));
    }
    for reference in &settings.references {
        let word = if reference.is_plane() {
            PLANE_WORD
        } else {
            AXIS_WORD
        };
        lines.push(format!(
            "{LOOSE_GEOMETRY_MARKER} {REFERENCE_WORD} {word} {} {} {}",
            reference.name,
            point(reference.origin(), plan.factor),
            direction(reference.direction())
        ));
    }
    if lines.is_empty() {
        return;
    }
    let _ = writeln!(
        out,
        "{LOOSE_GEOMETRY_MARKER}: relations, locks, anchors and reference geometry, kept for the GUI"
    );
    for line in lines {
        let _ = writeln!(out, "{line}");
    }
    out.push('\n');
}

/// The word of a locked element's kind.
fn element_word(element: LockedElement) -> &'static str {
    match element {
        LockedElement::Point(_) => "point",
        LockedElement::Edge(_) => "edge",
        LockedElement::Face(_) => "face",
        LockedElement::Block(_) => "block",
    }
}

/// The axes of a lock as the comment writes them: `x y z turns z`.
fn axes_words(axes: &LockAxes) -> String {
    let named = |flags: &[bool; 3]| -> Vec<String> {
        Axis::ALL
            .iter()
            .filter(|axis| flags[axis.index()])
            .map(|axis| axis.label().to_lowercase())
            .collect()
    };
    let mut words = named(&axes.translation);
    let turns = named(&axes.rotation);
    if !turns.is_empty() {
        words.push(TURNS_WORD.to_string());
        words.extend(turns);
    }
    words.join(" ")
}

/// The start of the word that carries a relation's expression.
const EXPRESSION_PREFIX: &str = "expr:";

/// The start of the word that carries the limits of an area relation.
const LIMITS_PREFIX: &str = "limits:";

/// `limits` as one comment word: `limits:100:10`.
fn limits_word(limits: AreaLimits) -> String {
    let [ratio, angle] = [limits.max_aspect_ratio, limits.min_corner_angle_deg].map(exact);
    format!("{LIMITS_PREFIX}{ratio}:{angle}")
}

/// The limits of a comment word written by [`limits_word`].
fn limits_from_word(word: &str) -> Option<AreaLimits> {
    let (ratio, angle) = word.strip_prefix(LIMITS_PREFIX)?.split_once(':')?;
    Some(AreaLimits {
        max_aspect_ratio: ratio.parse().ok()?,
        min_corner_angle_deg: angle.parse().ok()?,
    })
}

/// The expression of a relation as one comment word: no spaces, round brackets as square
/// ones (round ones group a comment's elements).
fn expression_word(expression: &str) -> String {
    let compact: String = expression
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '(' => '[',
            ')' => ']',
            other => other,
        })
        .collect();
    format!("{EXPRESSION_PREFIX}{compact}")
}

/// The expression of a comment word written by [`expression_word`].
fn expression_from_word(word: &str) -> Option<String> {
    let compact = word.strip_prefix(EXPRESSION_PREFIX)?;
    Some(compact.replace('[', "(").replace(']', ")"))
}

/// One piece of a comment line: a word, or the words inside a pair of brackets.
#[derive(Clone, Debug, PartialEq)]
enum Token<'a> {
    Word(&'a str),
    Group(Vec<&'a str>),
}

/// Splits the rest of a comment line into words and bracketed groups; `None` if a bracket
/// is left open or closes nothing.
fn tokens(text: &str) -> Option<Vec<Token<'_>>> {
    let mut found = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        if let Some(inside) = rest.strip_prefix('(') {
            let close = inside.find(')')?;
            found.push(Token::Group(inside[..close].split_whitespace().collect()));
            rest = inside[close + 1..].trim_start();
        } else {
            let end = rest
                .find(|c: char| c.is_whitespace() || c == '(' || c == ')')
                .unwrap_or(rest.len());
            if end == 0 {
                return None;
            }
            found.push(Token::Word(&rest[..end]));
            rest = rest[end..].trim_start();
        }
    }
    Some(found)
}

/// What the comments of a read dictionary held.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ReadRelations {
    /// The relations, in file order.
    pub(super) relations: Vec<Relation>,
    /// The locks.
    pub(super) locks: BTreeMap<LockedElement, LockAxes>,
    /// The anchored points.
    pub(super) anchored: BTreeSet<VertexId>,
    /// The reference planes and axes, in file order.
    pub(super) references: Vec<Reference>,
}

/// Reads the relation and lock comments of `text` against `model` (everything else of the
/// dictionary already read): `point` turns a label into a point, `factor` is metres per
/// dictionary unit. What cannot be read, names something missing or makes no sense is
/// reported in `issues` and skipped.
pub(super) fn read(
    text: &str,
    model: &BlockMeshModel,
    point: &dyn Fn(&str) -> Option<VertexId>,
    factor: f64,
    issues: &mut Vec<ImportIssue>,
) -> ReadRelations {
    let mut read = ReadRelations::default();
    // The reference planes first: a relation that keeps points on one needs it there.
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix(LOOSE_GEOMETRY_MARKER) else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix(REFERENCE_WORD) else {
            continue;
        };
        let outcome = read_reference(rest, factor).and_then(|reference| {
            if read.references.iter().any(|r| r.name == reference.name) {
                return Err(Message::new(
                    report::import::comments::REASON_REFERENCE_NAME_TAKEN,
                ));
            }
            read.references.push(reference);
            Ok(())
        });
        if let Err(reason) = outcome {
            issues.push(ImportIssue {
                severity: Severity::Warning,
                message: Message::new(report::import::comments::SKIPPED)
                    .with("line", line.trim())
                    .with_text("reason", reason),
            });
        }
    }
    let with_references;
    let model = if read.references.is_empty() {
        model
    } else {
        let mut copy = model.clone();
        let mut settings = copy.settings().clone();
        settings.references = read.references.clone();
        let _ = mesh_model::ModelCommand::set_settings(settings).apply(&mut copy);
        with_references = copy;
        &with_references
    };
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix(LOOSE_GEOMETRY_MARKER) else {
            continue;
        };
        let rest = rest.trim_start();
        let outcome = if let Some(rest) = rest.strip_prefix(RELATION_WORD) {
            read_relation(rest, model, point, factor).map(|relation| {
                read.relations.push(relation);
            })
        } else if let Some(rest) = rest.strip_prefix(LOCK_WORD) {
            read_lock(rest, model, point).map(|(element, axes)| {
                read.locks.insert(element, axes);
            })
        } else if rest.starts_with(REFERENCE_WORD) {
            // Read above.
            continue;
        } else if let Some(rest) = rest.strip_prefix(ANCHOR_WORD) {
            rest.split_whitespace()
                .map(|label| {
                    point(label).ok_or(Message::new(report::import::comments::REASON_POINT_MISSING))
                })
                .collect::<Result<Vec<_>, _>>()
                .map(|points| read.anchored.extend(points))
        } else {
            continue;
        };
        if let Err(reason) = outcome {
            issues.push(ImportIssue {
                severity: Severity::Warning,
                message: Message::new(report::import::comments::SKIPPED)
                    .with("line", line.trim())
                    .with_text("reason", reason),
            });
        }
    }
    read
}

/// A reference plane or axis from the rest of its comment: the kind word, the name, a point
/// (dictionary units, times `factor` for metres) and the normal or direction.
fn read_reference(text: &str, factor: f64) -> Result<Reference, Message<ReportId>> {
    let unreadable = || Message::new(report::import::comments::REASON_REFERENCE_UNREADABLE);
    let vector = |group: &[&str]| -> Option<DVec3> {
        let [x, y, z] = group else {
            return None;
        };
        Some(DVec3::new(
            x.parse().ok()?,
            y.parse().ok()?,
            z.parse().ok()?,
        ))
    };
    let tokens = tokens(text).ok_or_else(unreadable)?;
    let [
        Token::Word(kind),
        Token::Word(name),
        Token::Group(at),
        Token::Group(toward),
    ] = tokens.as_slice()
    else {
        return Err(unreadable());
    };
    let origin = vector(at).ok_or_else(unreadable)? * factor;
    let toward = vector(toward).ok_or_else(unreadable)?;
    match *kind {
        PLANE_WORD => Reference::plane(*name, origin, toward),
        AXIS_WORD => Reference::axis(*name, origin, toward),
        _ => None,
    }
    .ok_or_else(unreadable)
}

/// The edge between the two labels of `group`.
fn edge_of(
    group: &[&str],
    model: &BlockMeshModel,
    point: &dyn Fn(&str) -> Option<VertexId>,
) -> Result<LineId, Message<ReportId>> {
    let [a, b] = group else {
        return Err(Message::new(
            report::import::comments::REASON_EDGE_NEEDS_POINTS,
        ));
    };
    let (Some(a), Some(b)) = (point(a), point(b)) else {
        return Err(Message::new(report::import::comments::REASON_POINT_MISSING));
    };
    model
        .find_line_between(a, b)
        .ok_or_else(|| Message::new(report::import::comments::REASON_EDGE_MISSING))
}

/// One relation comment, after the `relation` word.
fn read_relation(
    rest: &str,
    model: &BlockMeshModel,
    point: &dyn Fn(&str) -> Option<VertexId>,
    factor: f64,
) -> Result<Relation, Message<ReportId>> {
    let tokens = tokens(rest).ok_or(Message::new(report::import::comments::REASON_UNREADABLE))?;
    let mut tokens = tokens.into_iter();
    let Some(Token::Word(word)) = tokens.next() else {
        return Err(Message::new(report::import::comments::REASON_NO_KIND));
    };
    let kind = RelationKind::from_word(word)
        .ok_or(Message::new(report::import::comments::REASON_KIND_UNKNOWN))?;
    let mut relation = Relation::new(kind, Vec::new(), Vec::new());
    if kind == RelationKind::OnPlane {
        let Some(Token::Word(plane)) = tokens.next() else {
            return Err(Message::new(report::import::comments::REASON_UNREADABLE));
        };
        relation.plane = Some(plane.to_string());
    }
    if kind.has_value() {
        let Some(Token::Word(value)) = tokens.next() else {
            return Err(Message::new(report::import::comments::REASON_VALUE_MISSING));
        };
        let value: f64 = value
            .parse()
            .map_err(|_| Message::new(report::import::comments::REASON_VALUE_NOT_NUMBER))?;
        relation.value = kind.value_unit().from_shown(value, factor);
    }
    let mut tokens = tokens.peekable();
    if let Some(Token::Word(word)) = tokens.peek()
        && let Some(expression) = expression_from_word(word)
    {
        tokens.next();
        relation.expression = Some(expression);
    }
    if let Some(Token::Word(word)) = tokens.peek()
        && let Some(limits) = limits_from_word(word)
    {
        tokens.next();
        relation.limits = Some(limits);
    }
    if tokens.peek() == Some(&Token::Word(FLIPPED_WORD)) {
        tokens.next();
        relation.is_flipped = true;
    }
    let points_first = matches!(tokens.peek(), Some(Token::Word(_)));
    for token in tokens {
        match token {
            Token::Group(group) => relation.edges.push(edge_of(&group, model, point)?),
            Token::Word(label) => relation.points.push(
                point(label).ok_or(Message::new(report::import::comments::REASON_POINT_MISSING))?,
            ),
        }
    }
    let relation = relation.with_points_first(points_first);
    match fit_problem(&relation, model) {
        Some(problem) => Err(problem),
        None => Ok(relation),
    }
}

/// One lock comment, after the `lock` word.
fn read_lock(
    rest: &str,
    model: &BlockMeshModel,
    point: &dyn Fn(&str) -> Option<VertexId>,
) -> Result<(LockedElement, LockAxes), Message<ReportId>> {
    let tokens = tokens(rest).ok_or(Message::new(report::import::comments::REASON_UNREADABLE))?;
    let mut tokens = tokens.into_iter();
    let (Some(Token::Word(kind)), Some(reference)) = (tokens.next(), tokens.next()) else {
        return Err(Message::new(report::import::comments::REASON_NO_ELEMENT));
    };
    let points = |labels: &[&str]| -> Result<Vec<VertexId>, Message<ReportId>> {
        labels
            .iter()
            .map(|label| {
                point(label)
                    .ok_or_else(|| Message::new(report::import::comments::REASON_POINT_MISSING))
            })
            .collect()
    };
    let element = match (kind, reference) {
        ("point", Token::Word(label)) => LockedElement::Point(
            point(label).ok_or(Message::new(report::import::comments::REASON_POINT_MISSING))?,
        ),
        ("edge", Token::Group(group)) => LockedElement::Edge(edge_of(&group, model, point)?),
        ("face", Token::Group(group)) => {
            let mut corners = points(&group)?;
            corners.dedup();
            if corners.len() > 1 && corners.first() == corners.last() {
                corners.pop();
            }
            LockedElement::Face(
                model
                    .find_face_by_loop(&corners)
                    .ok_or(Message::new(report::import::comments::REASON_FACE_MISSING))?,
            )
        }
        ("block", Token::Group(group)) => {
            let corners = points(&group)?;
            LockedElement::Block(
                model
                    .iter_blocks()
                    .find(|(_, block)| block.vertices.as_slice() == corners.as_slice())
                    .map(|(id, _)| id)
                    .ok_or(Message::new(report::import::comments::REASON_BLOCK_MISSING))?,
            )
        }
        _ => {
            return Err(Message::new(
                report::import::comments::REASON_ELEMENT_UNREADABLE,
            ));
        }
    };
    let mut axes = LockAxes::default();
    let mut is_turning = false;
    for token in tokens {
        let Token::Word(word) = token else {
            return Err(Message::new(
                report::import::comments::REASON_AXES_UNREADABLE,
            ));
        };
        if word == TURNS_WORD {
            is_turning = true;
            continue;
        }
        let axis = match word {
            "x" => Axis::X,
            "y" => Axis::Y,
            "z" => Axis::Z,
            _ => {
                return Err(
                    Message::new(report::import::comments::REASON_NO_AXIS).with("word", word)
                );
            }
        };
        if is_turning {
            axes.rotation[axis.index()] = true;
        } else {
            axes.translation[axis.index()] = true;
        }
    }
    let axes = axes.fitted_to(element);
    if axes.is_free() {
        return Err(Message::new(report::import::comments::REASON_LOCKS_NOTHING));
    }
    Ok((element, axes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comment_line_splits_into_words_and_groups() {
        assert_eq!(
            tokens("fixed-length 0.5 (0 1) 4").unwrap(),
            vec![
                Token::Word("fixed-length"),
                Token::Word("0.5"),
                Token::Group(vec!["0", "1"]),
                Token::Word("4")
            ]
        );
        assert_eq!(tokens("parallel (0 1"), None, "an open bracket");
        assert_eq!(
            axes_words(&LockAxes {
                translation: [true, false, true],
                rotation: [false, false, true]
            }),
            "x z turns z"
        );
    }
}
