//! Edge shapes, cells, grading and block lengths among the steps in the dictionary.
//!
//! ```text
//! edge-shape arc side (0 0 1) edges 5 (1.1 2.1)
//! edge-shape project side (0 0 1) onto (ground wall) edges 5 (1.1 2.1)
//! shape-edge 5 (1.1 2.1) from 1.1 at (0 0 0) (1 0 0) beside (0 1 0) arc (0.5 -0.2 0)
//! edge-point 5 (1.1 2.1) from 1.1 insert 2
//! delete-points 5 (1.1 2.1) from 1.1 (0 2) 6 (…) from 3.1 (0)
//! copy-shape 5 (1.1 2.1) from 1.1
//! grade-edge 5 (1.1 2.1) from 1.1 (2)
//! cells 10 (…) counts (20=n - -) x2 (0.2 0.3 4 0.8 0.7 1) edge 5 (2)
//! length 10 (…) x1 2.5=L
//! reorder toward (1 0 0) (0 1 0) blocks 10 (…)
//! reorder inside-out blocks 10 (…)
//! snap reference Plane1 at (0 0 0) along (0 0 1) points 1.1
//! ```
//!
//! An edge is seen `from` one of its ends. A typed curve holds where its edge was (`at`) and
//! the way from its start to the corner `beside` it, if it is in a block; then its shape: `straight`, `arc` with a
//! point, `angle` with the degrees and an axis, `spline`, `polyLine` or `BSpline` with their
//! points, `project` or `projectCurve` with names. A grading is one ratio, or three numbers
//! per segment: length, cells, ratio. Counts that are not set are `-`.

use std::fmt::Write as _;

use glam::DVec3;
use mesh_model::{BlockMeshModel, GradingEntry, GradingSegment, LineShape};

use super::builds::{PartWriter, direction, meaning_of, named, word_of};
use super::{Reader, Token, Writer, exact, step_value};
use crate::editing::edge_shapes::ShapeKind;
use crate::editing::step_adjustments::{Adjustment, CellSettings, CurvePlace, EdgeFrom, PointEdit};
use crate::editing::steps::{Part, StepAction};

/// The words of these steps.
pub(super) const WORDS: [&str; 10] = [
    "reorder",
    "snap",
    "edge-shape",
    "shape-edge",
    "edge-point",
    "delete-points",
    "copy-shape",
    "grade-edge",
    "cells",
    "length",
];

const KIND_WORDS: [(ShapeKind, &str); 7] = [
    (ShapeKind::Straight, "straight"),
    (ShapeKind::Arc, "arc"),
    (ShapeKind::Spline, "spline"),
    (ShapeKind::PolyLine, "polyLine"),
    (ShapeKind::BSpline, "BSpline"),
    (ShapeKind::Project, "project"),
    (ShapeKind::ProjectCurve, "projectCurve"),
];

/// The word of an arc given by its angle and axis.
const ANGLE_WORD: &str = "angle";

/// The words of the directions of a block.
const DIRECTION_WORDS: [(usize, &str); 3] = [(0, "x1"), (1, "x2"), (2, "x3")];

fn grading(entry: &GradingEntry) -> String {
    let numbers: Vec<String> = match entry {
        GradingEntry::Single(ratio) => vec![exact(*ratio)],
        GradingEntry::Multi(segments) => (segments.iter())
            .flat_map(|s| [s.fraction, s.cells, s.expansion].map(exact))
            .collect(),
    };
    format!("({})", numbers.join(" "))
}

fn read_grading(group: &[&str]) -> Option<GradingEntry> {
    let numbers: Option<Vec<f64>> = group.iter().map(|x| x.parse().ok()).collect();
    match numbers?.as_slice() {
        [ratio] => Some(GradingEntry::Single(*ratio)),
        numbers if !numbers.is_empty() && numbers.len() % 3 == 0 => {
            let segments = (numbers.chunks(3)).map(|s| GradingSegment {
                fraction: s[0],
                cells: s[1],
                expansion: s[2],
            });
            Some(GradingEntry::Multi(segments.collect()))
        }
        _ => None,
    }
}

impl Writer<'_> {
    fn plain_place(&self, at: DVec3) -> String {
        let at = (at / self.factor).to_array().map(exact).join(" ");
        format!("({at})")
    }

    fn edge_from(&self, edge: &EdgeFrom, parts: &dyn PartWriter) -> String {
        format!(
            "{} from {}",
            parts.single(Part::Line(edge.line)),
            self.name(edge.from)
        )
    }

    fn shape(&self, shape: &LineShape) -> String {
        let word = word_of(&KIND_WORDS, &ShapeKind::of(shape));
        let points = |points: &[DVec3]| {
            let points: Vec<String> = points.iter().map(|p| self.plain_place(*p)).collect();
            format!("{word} {}", points.join(" "))
        };
        match shape {
            LineShape::Straight => word.to_string(),
            LineShape::ArcThroughPoint(point) => points(&[*point]),
            LineShape::ArcAngleAxis { angle_deg, axis } => {
                let axis = axis.to_array().map(exact).join(" ");
                format!("{ANGLE_WORD} {} ({axis})", exact(*angle_deg))
            }
            LineShape::Spline(all) | LineShape::PolyLine(all) | LineShape::BSpline(all) => {
                points(all)
            }
            LineShape::Project(names) | LineShape::ProjectCurve(names) => {
                format!("{word} ({})", names.join(" "))
            }
        }
    }

    /// The line of `adjustment`, after its number.
    pub(super) fn adjustment(&self, adjustment: &Adjustment, parts: &dyn PartWriter) -> String {
        match adjustment {
            Adjustment::Shape {
                edges,
                kind,
                geometry,
                side,
            } => {
                let side = side.to_array().map(exact).join(" ");
                let mut line = format!("edge-shape {} side ({side})", word_of(&KIND_WORDS, kind));
                if !geometry.is_empty() {
                    let _ = write!(line, " onto ({})", geometry.join(" "));
                }
                let edges: Vec<Part> = edges.iter().copied().map(Part::Line).collect();
                line + &parts.list(&edges)
            }
            Adjustment::Curve { edge, shape, place } => {
                let beside = (place.beside).map_or_else(String::new, |beside| {
                    format!("beside {} ", self.plain_place(beside))
                });
                format!(
                    "shape-edge {} at {} {} {beside}{}",
                    self.edge_from(edge, parts),
                    self.plain_place(place.start),
                    self.plain_place(place.end),
                    self.shape(shape)
                )
            }
            Adjustment::EditPoint { edge, edit } => {
                let edit = match edit {
                    PointEdit::Insert(at) => format!("insert {at}"),
                    PointEdit::Remove(index) => format!("remove {index}"),
                    PointEdit::Flip => "flip".to_string(),
                };
                format!("edge-point {} {edit}", self.edge_from(edge, parts))
            }
            Adjustment::RemovePoints(points) => {
                let mut line = "delete-points".to_string();
                for (edge, indices) in points {
                    let indices: Vec<String> = indices.iter().map(usize::to_string).collect();
                    let edge = self.edge_from(edge, parts);
                    let _ = write!(line, " {edge} ({})", indices.join(" "));
                }
                line
            }
            Adjustment::CopyShape(edge) => format!("copy-shape {}", self.edge_from(edge, parts)),
            Adjustment::Grade { edge, entry } => {
                format!(
                    "grade-edge {} {}",
                    self.edge_from(edge, parts),
                    grading(entry)
                )
            }
            Adjustment::Cells { block, settings } => {
                let mut line = format!("cells {}", parts.single(Part::Block(*block)));
                if settings.counts.iter().any(Option::is_some) {
                    let counts = settings.counts.each_ref().map(|count| {
                        (count.as_ref()).map_or("-".to_string(), |c| self.step_value(c, 1.0, 1.0))
                    });
                    let _ = write!(line, " counts ({})", counts.join(" "));
                }
                for (direction, word) in DIRECTION_WORDS {
                    if let Some(entry) = &settings.gradings[direction] {
                        let _ = write!(line, " {word} {}", grading(entry));
                    }
                }
                for (edge, entry) in &settings.edges {
                    let _ = write!(line, " edge {edge} {}", grading(entry));
                }
                line
            }
            Adjustment::Reorder { blocks, toward } => {
                let line = match toward {
                    Some(axes) => {
                        let axes =
                            axes.map(|axis| format!("({})", axis.to_array().map(exact).join(" ")));
                        format!("reorder toward {}", axes.join(" "))
                    }
                    None => "reorder inside-out".to_string(),
                };
                let blocks: Vec<Part> = blocks.iter().copied().map(Part::Block).collect();
                line + &parts.list(&blocks)
            }
            Adjustment::Snap { picked, plane } => {
                format!("snap {}{}", self.axis(plane, parts), parts.list(picked))
            }
            Adjustment::Length {
                block,
                direction,
                length,
            } => format!(
                "length {} {} {}",
                parts.single(Part::Block(*block)),
                word_of(&DIRECTION_WORDS, direction),
                self.step_value(length, self.factor, self.ratio)
            ),
        }
    }
}

impl Reader {
    /// The edge at the start of `tokens`, seen from one end, and what follows.
    fn edge_from<'t, 'a>(
        &mut self,
        base: &BlockMeshModel,
        tokens: &'t [Token<'a>],
    ) -> Option<(EdgeFrom, &'t [Token<'a>])> {
        let line = self.single_edge(base, tokens)?;
        let (from, rest) = named(tokens.get(2..)?, "from")?;
        let from = *self.points.get(from)?;
        Some((EdgeFrom { line, from }, rest))
    }

    fn place_of(&self, group: &[&str]) -> Option<DVec3> {
        Some(direction(group)? * self.factor)
    }

    fn shape_of(&self, tokens: &[Token]) -> Option<LineShape> {
        let [Token::Word(word), rest @ ..] = tokens else {
            return None;
        };
        if let (&ANGLE_WORD, [Token::Word(angle), Token::Group(axis)]) = (word, rest) {
            return Some(LineShape::ArcAngleAxis {
                angle_deg: angle.parse().ok()?,
                axis: direction(axis)?,
            });
        }
        let kind = meaning_of(&KIND_WORDS, word)?;
        if let (ShapeKind::Project | ShapeKind::ProjectCurve, [Token::Group(names)]) = (kind, rest)
        {
            let names = names.iter().map(ToString::to_string).collect();
            return Some(match kind {
                ShapeKind::Project => LineShape::Project(names),
                _ => LineShape::ProjectCurve(names),
            });
        }
        let points: Option<Vec<DVec3>> = (rest.iter())
            .map(|token| match token {
                Token::Group(at) => self.place_of(at),
                Token::Word(_) => None,
            })
            .collect();
        let points = points?;
        match (kind, points.as_slice()) {
            (ShapeKind::Straight, []) => Some(LineShape::Straight),
            (ShapeKind::Arc, [point]) => Some(LineShape::ArcThroughPoint(*point)),
            (ShapeKind::Spline, [_, ..]) => Some(LineShape::Spline(points)),
            (ShapeKind::PolyLine, [_, ..]) => Some(LineShape::PolyLine(points)),
            (ShapeKind::BSpline, [_, ..]) => Some(LineShape::BSpline(points)),
            _ => None,
        }
    }

    /// The step `kind` of `tokens`, the line after that word.
    pub(super) fn adjustment(
        &mut self,
        base: &BlockMeshModel,
        kind: &str,
        tokens: &[Token],
    ) -> Option<StepAction> {
        let adjustment = match kind {
            "edge-shape" => {
                let [
                    Token::Word(word),
                    Token::Word("side"),
                    Token::Group(side),
                    rest @ ..,
                ] = tokens
                else {
                    return None;
                };
                let (geometry, rest) = match rest {
                    [Token::Word("onto"), Token::Group(names), rest @ ..] => {
                        (names.iter().map(ToString::to_string).collect(), rest)
                    }
                    rest => (Vec::new(), rest),
                };
                let edges = self.edges(base, rest)?;
                (!edges.is_empty()).then_some(Adjustment::Shape {
                    edges,
                    kind: meaning_of(&KIND_WORDS, word)?,
                    geometry,
                    side: direction(side)?,
                })?
            }
            "shape-edge" => {
                let (edge, rest) = self.edge_from(base, tokens)?;
                let [
                    Token::Word("at"),
                    Token::Group(start),
                    Token::Group(end),
                    rest @ ..,
                ] = rest
                else {
                    return None;
                };
                let (beside, rest) = match rest {
                    [Token::Word("beside"), Token::Group(beside), rest @ ..] => {
                        (Some(self.place_of(beside)?), rest)
                    }
                    rest => (None, rest),
                };
                Adjustment::Curve {
                    edge,
                    shape: self.shape_of(rest)?,
                    place: CurvePlace {
                        start: self.place_of(start)?,
                        end: self.place_of(end)?,
                        beside,
                    },
                }
            }
            "edge-point" => {
                let (edge, rest) = self.edge_from(base, tokens)?;
                let edit = match rest {
                    [Token::Word("insert"), Token::Word(at)] => PointEdit::Insert(at.parse().ok()?),
                    [Token::Word("remove"), Token::Word(index)] => {
                        PointEdit::Remove(index.parse().ok()?)
                    }
                    [Token::Word("flip")] => PointEdit::Flip,
                    _ => return None,
                };
                Adjustment::EditPoint { edge, edit }
            }
            "delete-points" => {
                let mut points = Vec::new();
                let mut rest = tokens;
                while !rest.is_empty() {
                    let (edge, tail) = self.edge_from(base, rest)?;
                    let [Token::Group(indices), tail @ ..] = tail else {
                        return None;
                    };
                    let indices: Option<Vec<usize>> =
                        indices.iter().map(|i| i.parse().ok()).collect();
                    points.push((edge, indices?));
                    rest = tail;
                }
                (!points.is_empty()).then_some(Adjustment::RemovePoints(points))?
            }
            "copy-shape" => match self.edge_from(base, tokens)? {
                (edge, []) => Adjustment::CopyShape(edge),
                _ => return None,
            },
            "grade-edge" => match self.edge_from(base, tokens)? {
                (edge, [Token::Group(entry)]) => Adjustment::Grade {
                    edge,
                    entry: read_grading(entry)?,
                },
                _ => return None,
            },
            "reorder" => {
                let (toward, rest) = match tokens {
                    [
                        Token::Word("toward"),
                        Token::Group(x1),
                        Token::Group(x2),
                        rest @ ..,
                    ] => (Some([direction(x1)?, direction(x2)?]), rest),
                    [Token::Word("inside-out"), rest @ ..] => (None, rest),
                    _ => return None,
                };
                let blocks = self.blocks(base, rest)?;
                (!blocks.is_empty()).then_some(Adjustment::Reorder { blocks, toward })?
            }
            "snap" => {
                let (plane, rest) = self.axis(base, tokens)?;
                Adjustment::Snap {
                    picked: self.parts(base, rest)?,
                    plane,
                }
            }
            "cells" => {
                let block = self.single_block(base, tokens)?;
                Adjustment::Cells {
                    block,
                    settings: cell_settings(tokens.get(2..)?)?,
                }
            }
            _ => {
                let block = self.single_block(base, tokens)?;
                let [Token::Word(direction), Token::Word(length)] = tokens.get(2..)? else {
                    return None;
                };
                Adjustment::Length {
                    block,
                    direction: meaning_of(&DIRECTION_WORDS, direction)?,
                    length: step_value(length, self.factor)?,
                }
            }
        };
        Some(StepAction::Adjust(Box::new(adjustment)))
    }

    fn single_block(
        &mut self,
        base: &BlockMeshModel,
        tokens: &[Token],
    ) -> Option<mesh_model::BlockId> {
        let mut own = vec![Token::Word("blocks")];
        own.extend(tokens.iter().take(2).cloned());
        self.blocks(base, &own)?.first().copied()
    }
}

fn cell_settings(tokens: &[Token]) -> Option<CellSettings> {
    let mut settings = CellSettings::default();
    let mut rest = tokens;
    while !rest.is_empty() {
        rest = match rest {
            [Token::Word("counts"), Token::Group(counts), rest @ ..] if counts.len() == 3 => {
                for (direction, count) in counts.iter().enumerate() {
                    if *count != "-" {
                        settings.counts[direction] = Some(step_value(count, 1.0)?);
                    }
                }
                rest
            }
            [
                Token::Word("edge"),
                Token::Word(edge),
                Token::Group(entry),
                rest @ ..,
            ] => {
                let edge: usize = edge.parse().ok().filter(|edge| *edge < 12)?;
                settings.edges.insert(edge, read_grading(entry)?);
                rest
            }
            [Token::Word(direction), Token::Group(entry), rest @ ..] => {
                let direction = meaning_of(&DIRECTION_WORDS, direction)?;
                settings.gradings[direction] = Some(read_grading(entry)?);
                rest
            }
            _ => return None,
        };
    }
    (!settings.is_empty()).then_some(settings)
}
