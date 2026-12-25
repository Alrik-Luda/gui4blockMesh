//! Revolve, Pattern, Subdivide, Split, Join and Merge among the steps in the dictionary.
//!
//! ```text
//! revolve segments 4 angle full cells 10 fallback 10 at (0 0 0) along (0 0 1) faces 9 (…) made 1.1 8 1.1#2 9 …
//! mirror at (0 0 0) along (1 0 0) alone blocks 10 (…) made …
//! linear (1 0 0) copies 3=n spacing one join copy blocks 10 (…) made …
//! polar copies 3 angle 30 edge 5 (1.1 2.1) at (0 0 0) along (0 0 1) blocks 10 (…) made …
//! subdivide 5 (1.1 2.1) from 1.1 cuts 1 at 0.5 made 1.1+2.1 12 …
//! split at (0.5 0 0) along (1 0 0) pair cyclic name interface made …
//! join 10 (…) 11 (…)
//! merge closer 0.001 points 1.1 2.1
//! template OGrid sizes (0.1 90 1 0.2 0.2 0.1=R 10) at (0 0 0) within 1e-09 made @0 8 @1 9 …
//! ```
//!
//! An axis or a plane is a point `at` and a direction `along`, after the edge it follows if
//! it was picked; a picked reference stands before it as `reference A`. `made` lists the new points: what each was made of (one point for a copy,
//! two joined by `+` for a cut), `#2` for the third of several, `@4` for the fifth of a template, and its label in the file.

use std::fmt::Write as _;

use glam::DVec3;
use mesh_model::{BlockMeshModel, LineId};

use super::{Reader, Token, Writer, exact, step_value, value_of};
use crate::editing::NewPoint;
use crate::editing::patches::PairKind;
use crate::editing::replicate::JoinChoice;
use crate::editing::step_builds::{Build, MergeInto, PatternKind, StepAxis, TEMPLATE_SIZES};
use crate::editing::steps::{Part, Step, StepAction, StepValue};
use crate::editing::templates::TemplateKind;

/// The words of these steps.
pub(super) const WORDS: [&str; 9] = [
    "template",
    "revolve",
    "mirror",
    "linear",
    "polar",
    "subdivide",
    "split",
    "join",
    "merge",
];

const PAIR_WORDS: [(PairKind, &str); 5] = [
    (PairKind::Uncoupled, "uncoupled"),
    (PairKind::Cyclic, "cyclic"),
    (PairKind::MappedWalls, "mappedWalls"),
    (PairKind::Walls, "walls"),
    (PairKind::NonConformal, "nonConformal"),
];

const JOIN_WORDS: [(JoinChoice, &str); 3] = [
    (JoinChoice::AdaptCopy, "copy"),
    (JoinChoice::AdaptExisting, "existing"),
    (JoinChoice::ThinWall, "wall"),
];

/// The word of `value` in `words`.
pub(super) fn word_of<T: PartialEq>(words: &[(T, &'static str)], value: &T) -> &'static str {
    (words.iter().find(|(known, _)| known == value)).map_or("", |(_, word)| word)
}

/// The value `word` stands for in `words`.
pub(super) fn meaning_of<T: Copy>(words: &[(T, &str)], word: &str) -> Option<T> {
    (words.iter().find(|(_, known)| *known == word)).map(|(value, _)| *value)
}

/// Writes parts by kind, and one alone by its step's number and points.
pub(super) trait PartWriter {
    fn list(&self, parts: &[Part]) -> String;
    fn single(&self, part: Part) -> String;
}

impl Writer<'_> {
    fn plain(&self, value: &StepValue) -> String {
        self.step_value(value, 1.0, 1.0)
    }

    fn length(&self, value: &StepValue) -> String {
        self.step_value(value, self.factor, self.ratio)
    }

    pub(super) fn axis(&self, axis: &StepAxis, parts: &dyn PartWriter) -> String {
        let edge = (axis.edge).map_or_else(String::new, |edge| {
            format!("edge {} ", parts.single(Part::Line(edge)))
        });
        let edge = match &axis.reference {
            Some(name) => format!("reference {name} "),
            None => edge,
        };
        let along = axis.direction.to_array().map(exact).join(" ");
        format!("{edge}at {} along ({along})", self.position(&axis.at))
    }

    /// The line of `build`, the step `step`, after its number.
    pub(super) fn build(&self, build: &Build, step: &Step, parts: &dyn PartWriter) -> String {
        let or = |value: &Option<StepValue>, word: &str, text: &dyn Fn(&StepValue) -> String| {
            value.as_ref().map_or_else(|| word.to_string(), text)
        };
        let mut line = match build {
            Build::Revolve {
                picked,
                axis,
                segments,
                angle,
                cells,
                fallback,
            } => format!(
                "revolve segments {} angle {} cells {} fallback {fallback} {}{}",
                self.plain(segments),
                or(angle, "full", &|v| self.plain(v)),
                self.plain(cells),
                self.axis(axis, parts),
                parts.list(picked)
            ),
            Build::Pattern { picked, kind, join } => {
                let mut line = match kind {
                    PatternKind::Mirror {
                        plane,
                        removes_original,
                    } => {
                        let alone = if *removes_original { " alone" } else { "" };
                        format!("mirror {}{alone}", self.axis(plane, parts))
                    }
                    PatternKind::Linear {
                        direction,
                        copies,
                        spacing,
                    } => format!(
                        "linear ({}) copies {} spacing {}",
                        direction.to_array().map(exact).join(" "),
                        self.plain(copies),
                        or(spacing, "one", &|v| self.length(v))
                    ),
                    PatternKind::Polar {
                        axis,
                        copies,
                        angle,
                    } => format!(
                        "polar copies {} angle {} {}",
                        self.plain(copies),
                        or(angle, "full", &|v| self.plain(v)),
                        self.axis(axis, parts)
                    ),
                };
                if let Some(join) = join {
                    let _ = write!(line, " join {}", word_of(&JOIN_WORDS, join));
                }
                line + &parts.list(picked)
            }
            Build::Subdivide {
                edge,
                from,
                cuts,
                fraction,
            } => format!(
                "subdivide {} from {} cuts {} at {}",
                parts.single(Part::Line(*edge)),
                self.name(*from),
                self.plain(cuts),
                self.plain(fraction)
            ),
            Build::Split { plane, name, pair } => format!(
                "split {} pair {} name {name}",
                self.axis(plane, parts),
                word_of(&PAIR_WORDS, pair)
            ),
            Build::Template {
                kind,
                sizes,
                at,
                tolerance,
            } => {
                let sizes: Vec<String> = (TEMPLATE_SIZES.iter().zip(sizes))
                    .map(|(which, value)| match which.is_length() {
                        true => self.length(value),
                        false => self.plain(value),
                    })
                    .collect();
                format!(
                    "template {kind:?} sizes ({}) at {} within {}",
                    sizes.join(" "),
                    self.position(at),
                    exact(tolerance / self.factor)
                )
            }
            Build::Join { blocks: [a, b] } => format!(
                "join {} {}",
                parts.single(Part::Block(*a)),
                parts.single(Part::Block(*b))
            ),
            Build::Merge { picked, into } => {
                let into = match into {
                    MergeInto::Point(id) => format!("into {}", self.name(*id)),
                    MergeInto::Middle => "middle".to_string(),
                    MergeInto::At(at) => format!("at {}", self.position(at)),
                    MergeInto::Closer(distance) => format!("closer {}", self.length(distance)),
                };
                format!("merge {into}{}", parts.list(picked))
            }
        };
        if !step.made.points.is_empty() {
            line.push_str(" made");
        }
        for point in &step.made.points {
            let from: Vec<&str> = point.from.iter().map(|id| self.name(*id)).collect();
            let index = match point.index {
                index if from.is_empty() => format!("@{index}"),
                0 => String::new(),
                index => format!("#{index}"),
            };
            let label = self.labels.get(&point.id).map_or("-", String::as_str);
            let _ = write!(line, " {}{index} {label}", from.join("+"));
        }
        line
    }
}

/// `word`, a value in units of `unit`, or `None` inside for `other`, what stands for no value.
fn value_or(word: &str, other: &str, unit: f64) -> Option<Option<StepValue>> {
    if word == other {
        Some(None)
    } else {
        step_value(word, unit).map(Some)
    }
}

/// The word after `name` at the start of `tokens`, and what follows.
pub(super) fn named<'t, 'a>(
    tokens: &'t [Token<'a>],
    name: &str,
) -> Option<(&'a str, &'t [Token<'a>])> {
    match tokens {
        [Token::Word(first), Token::Word(value), rest @ ..] if *first == name => {
            Some((value, rest))
        }
        _ => None,
    }
}

impl Reader {
    pub(super) fn single_edge(
        &mut self,
        base: &BlockMeshModel,
        tokens: &[Token],
    ) -> Option<LineId> {
        let mut own = vec![Token::Word("edges")];
        own.extend(tokens.iter().take(2).cloned());
        self.edges(base, &own)?.first().copied()
    }

    /// The axis at the start of `tokens`, and what follows.
    pub(super) fn axis<'t, 'a>(
        &mut self,
        base: &BlockMeshModel,
        tokens: &'t [Token<'a>],
    ) -> Option<(StepAxis, &'t [Token<'a>])> {
        let (edge, tokens) = match tokens {
            [Token::Word("edge"), rest @ ..] => {
                (Some(self.single_edge(base, rest)?), rest.get(2..)?)
            }
            tokens => (None, tokens),
        };
        let (reference, tokens) = match tokens {
            [Token::Word("reference"), Token::Word(name), rest @ ..] => {
                (Some(name.to_string()), rest)
            }
            tokens => (None, tokens),
        };
        let [
            Token::Word("at"),
            Token::Group(at),
            Token::Word("along"),
            Token::Group(along),
            rest @ ..,
        ] = tokens
        else {
            return None;
        };
        let axis = StepAxis {
            edge,
            reference,
            at: self.placed(at)?,
            direction: direction(along)?,
        };
        Some((axis, rest))
    }

    /// The step `kind` of `tokens`, the line after that word, and its points.
    pub(super) fn build(
        &mut self,
        base: &BlockMeshModel,
        kind: &str,
        tokens: &[Token],
    ) -> Option<(StepAction, Vec<NewPoint>)> {
        let is_made = |token: &Token| *token == Token::Word("made");
        let end = tokens.iter().position(is_made).unwrap_or(tokens.len());
        let made = tokens.get(end + 1..).unwrap_or_default();
        let action = self.build_action(base, kind, &tokens[..end])?;
        // All get their ids first: a cut can be made of cuts further down the list.
        let number = self.steps.len() + 1;
        let mut points = Vec::new();
        for (place, pair) in (1..).zip(made.chunks(2)) {
            let [Token::Word(key), Token::Word(label)] = pair else {
                return None;
            };
            points.push((*key, self.new_point(format!("{number}.{place}"), label)));
        }
        let points: Option<Vec<NewPoint>> = (points.into_iter())
            .map(|(key, id)| {
                if let Some(index) = key.strip_prefix('@') {
                    return Some(NewPoint {
                        id,
                        from: Vec::new(),
                        index: index.parse().ok()?,
                    });
                }
                let (from, index) = match key.split_once('#') {
                    Some((from, index)) => (from, index.parse().ok()?),
                    None => (key, 0),
                };
                let from: Option<Vec<_>> = from
                    .split('+')
                    .map(|name| self.points.get(name).copied())
                    .collect();
                let mut from = from?;
                from.sort();
                Some(NewPoint { id, from, index })
            })
            .collect();
        Some((StepAction::Build(Box::new(action)), points?))
    }

    fn build_action(
        &mut self,
        base: &BlockMeshModel,
        kind: &str,
        tokens: &[Token],
    ) -> Option<Build> {
        match kind {
            "revolve" => {
                let (segments, rest) = named(tokens, "segments")?;
                let (angle, rest) = named(rest, "angle")?;
                let (cells, rest) = named(rest, "cells")?;
                let (fallback, rest) = named(rest, "fallback")?;
                let (axis, rest) = self.axis(base, rest)?;
                Some(Build::Revolve {
                    picked: self.parts(base, rest)?,
                    axis,
                    segments: step_value(segments, 1.0)?,
                    angle: value_or(angle, "full", 1.0)?,
                    cells: step_value(cells, 1.0)?,
                    fallback: fallback.parse().ok()?,
                })
            }
            "mirror" | "linear" | "polar" => self.pattern(base, kind, tokens),
            "subdivide" => {
                let edge = self.single_edge(base, tokens)?;
                let (from, rest) = named(tokens.get(2..)?, "from")?;
                let (cuts, rest) = named(rest, "cuts")?;
                let (at, rest) = named(rest, "at")?;
                rest.is_empty().then_some(())?;
                Some(Build::Subdivide {
                    edge,
                    from: *self.points.get(from)?,
                    cuts: step_value(cuts, 1.0)?,
                    fraction: step_value(at, 1.0)?,
                })
            }
            "split" => {
                let (plane, rest) = self.axis(base, tokens)?;
                let (pair, rest) = named(rest, "pair")?;
                let (name, rest) = named(rest, "name")?;
                rest.is_empty().then_some(())?;
                Some(Build::Split {
                    plane,
                    name: name.to_string(),
                    pair: meaning_of(&PAIR_WORDS, pair)?,
                })
            }
            "template" => {
                let [
                    Token::Word(name),
                    Token::Word("sizes"),
                    Token::Group(sizes),
                    Token::Word("at"),
                    Token::Group(at),
                    Token::Word("within"),
                    Token::Word(tolerance),
                ] = tokens
                else {
                    return None;
                };
                let sizes: Option<Vec<StepValue>> = (TEMPLATE_SIZES.iter().zip(sizes))
                    .map(|(which, value)| {
                        step_value(value, if which.is_length() { self.factor } else { 1.0 })
                    })
                    .collect();
                Some(Build::Template {
                    kind: (TemplateKind::ALL.into_iter())
                        .find(|kind| format!("{kind:?}") == *name)?,
                    sizes: sizes?.try_into().ok()?,
                    at: self.placed(at)?,
                    tolerance: tolerance.parse::<f64>().ok()? * self.factor,
                })
            }
            "join" => {
                let mut own = vec![Token::Word("blocks")];
                own.extend_from_slice(tokens);
                Some(Build::Join {
                    blocks: self.blocks(base, &own)?.try_into().ok()?,
                })
            }
            _ => {
                let (into, rest) = match tokens {
                    [Token::Word("into"), Token::Word(name), rest @ ..] => {
                        (MergeInto::Point(*self.points.get(*name)?), rest)
                    }
                    [Token::Word("middle"), rest @ ..] => (MergeInto::Middle, rest),
                    [Token::Word("at"), Token::Group(at), rest @ ..] => {
                        (MergeInto::At(self.placed(at)?), rest)
                    }
                    [Token::Word("closer"), Token::Word(distance), rest @ ..] => {
                        (MergeInto::Closer(step_value(distance, self.factor)?), rest)
                    }
                    _ => return None,
                };
                Some(Build::Merge {
                    picked: self.parts(base, rest)?,
                    into,
                })
            }
        }
    }

    fn pattern(&mut self, base: &BlockMeshModel, kind: &str, tokens: &[Token]) -> Option<Build> {
        let (kind, rest) = match kind {
            "mirror" => {
                let (plane, rest) = self.axis(base, tokens)?;
                let (removes_original, rest) = match rest {
                    [Token::Word("alone"), rest @ ..] => (true, rest),
                    rest => (false, rest),
                };
                let kind = PatternKind::Mirror {
                    plane,
                    removes_original,
                };
                (kind, rest)
            }
            "linear" => {
                let [Token::Group(along), rest @ ..] = tokens else {
                    return None;
                };
                let (copies, rest) = named(rest, "copies")?;
                let (spacing, rest) = named(rest, "spacing")?;
                let kind = PatternKind::Linear {
                    direction: direction(along)?,
                    copies: step_value(copies, 1.0)?,
                    spacing: value_or(spacing, "one", self.factor)?,
                };
                (kind, rest)
            }
            _ => {
                let (copies, rest) = named(tokens, "copies")?;
                let (angle, rest) = named(rest, "angle")?;
                let (axis, rest) = self.axis(base, rest)?;
                let kind = PatternKind::Polar {
                    axis,
                    copies: step_value(copies, 1.0)?,
                    angle: value_or(angle, "full", 1.0)?,
                };
                (kind, rest)
            }
        };
        let (join, rest) = match named(rest, "join") {
            Some((word, rest)) => (Some(meaning_of(&JOIN_WORDS, word)?), rest),
            None => (None, rest),
        };
        Some(Build::Pattern {
            picked: self.parts(base, rest)?,
            kind,
            join,
        })
    }
}

/// Three plain numbers.
pub(super) fn direction(group: &[&str]) -> Option<DVec3> {
    let [x, y, z] = group else {
        return None;
    };
    let plain = |word: &str| value_of(word).map(|(value, _)| value);
    Some(DVec3::new(plain(x)?, plain(y)?, plain(z)?))
}
