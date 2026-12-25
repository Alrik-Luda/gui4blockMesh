//! Patches, regions, references and geometry among the steps in the dictionary.
//!
//! ```text
//! assign-faces new inlet type Patch groups (sides) faces 9 (…)
//! assign-faces to inlet faces 9 (…)
//! unassign-faces faces 9 (…)
//! assign-group walls patches (inlet outlet)
//! edit-patch inlet name inflow type Patch groups () coupled
//! edit-default-patch name rest type Wall
//! delete-patch inlet
//! assign-region solid blocks 10 (…)
//! unassign-region blocks 10 (…)
//! reference plane offset 0.5=L flipped name Plane1 from faces 9 (…) references Plane0
//! geometry …
//! add-couple …
//! edit-couple interface …
//! remove-couple interface
//! ```
//!
//! A patch type, a geometry and a couple are values of the program in RON, with spaces, brackets and `%`
//! written as `%20` and so on, so that each is one word.

use std::fmt::Write as _;

use glam::DVec3;
use mesh_model::{BlockMeshModel, CoupleTransform, NonConformalCouple, PatchType};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::builds::{PartWriter, meaning_of, named, word_of};
use super::{Reader, Token, Writer, step_value};
use crate::editing::patches::PatchTarget;
use crate::editing::references::{AxisMethod, PlaneMethod};
use crate::editing::step_marks::{Mark, ReferenceStep, ReferenceWay};
use crate::editing::steps::{Part, StepAction, StepValue};

/// The words of these steps.
pub(super) const WORDS: [&str; 13] = [
    "assign-faces",
    "unassign-faces",
    "assign-group",
    "edit-patch",
    "edit-default-patch",
    "delete-patch",
    "assign-region",
    "unassign-region",
    "reference",
    "geometry",
    "add-couple",
    "edit-couple",
    "remove-couple",
];

/// The ways a reference is made; the values stand beside them.
const WAY_WORDS: [(ReferenceWay, &str); 18] = [
    (ReferenceWay::Plane(PlaneMethod::Offset(0.0)), "offset"),
    (
        ReferenceWay::Plane(PlaneMethod::ParallelThroughPoint),
        "parallel",
    ),
    (ReferenceWay::Plane(PlaneMethod::AtAngle(0.0)), "angle"),
    (
        ReferenceWay::Plane(PlaneMethod::ThreePoints),
        "three-points",
    ),
    (
        ReferenceWay::Plane(PlaneMethod::LineAndPoint),
        "line-and-point",
    ),
    (ReferenceWay::Plane(PlaneMethod::MidPlane), "middle"),
    (ReferenceWay::Plane(PlaneMethod::NormalToLine), "normal"),
    (ReferenceWay::Plane(PlaneMethod::World(0)), "yz"),
    (ReferenceWay::Plane(PlaneMethod::World(1)), "zx"),
    (ReferenceWay::Plane(PlaneMethod::World(2)), "xy"),
    (ReferenceWay::Axis(AxisMethod::AlongLine), "along"),
    (ReferenceWay::Axis(AxisMethod::TwoPoints), "two-points"),
    (ReferenceWay::Axis(AxisMethod::TwoPlanes), "two-planes"),
    (
        ReferenceWay::Axis(AxisMethod::NormalThroughPoint),
        "normal-to-plane",
    ),
    (ReferenceWay::Axis(AxisMethod::ArcAxis), "arc"),
    (ReferenceWay::Axis(AxisMethod::World(0)), "x"),
    (ReferenceWay::Axis(AxisMethod::World(1)), "y"),
    (ReferenceWay::Axis(AxisMethod::World(2)), "z"),
];

const ESCAPES: [(char, &str); 6] = [
    ('%', "%25"),
    (' ', "%20"),
    ('(', "%28"),
    (')', "%29"),
    ('\n', "%0A"),
    ('*', "%2A"),
];

/// `value` as one word.
pub(super) fn packed(value: &impl Serialize) -> String {
    let text = ron::to_string(value).unwrap_or_default();
    let escaped = |c: char| (ESCAPES.iter().find(|(known, _)| *known == c)).map(|(_, code)| *code);
    (text.chars()).fold(String::new(), |mut word, c| {
        match escaped(c) {
            Some(code) => word.push_str(code),
            None => word.push(c),
        }
        word
    })
}

pub(super) fn unpacked<T: DeserializeOwned>(word: &str) -> Option<T> {
    let mut text = word.to_string();
    for (c, code) in ESCAPES.iter().rev() {
        text = text.replace(code, &c.to_string());
    }
    ron::from_str(&text).ok()
}

/// The way as [`WAY_WORDS`] has it, without its value.
fn plain_way(way: ReferenceWay) -> ReferenceWay {
    match way {
        ReferenceWay::Plane(PlaneMethod::Offset(_)) => {
            ReferenceWay::Plane(PlaneMethod::Offset(0.0))
        }
        ReferenceWay::Plane(PlaneMethod::AtAngle(_)) => {
            ReferenceWay::Plane(PlaneMethod::AtAngle(0.0))
        }
        way => way,
    }
}

fn is_length(way: ReferenceWay) -> bool {
    matches!(way, ReferenceWay::Plane(PlaneMethod::Offset(_)))
}

fn type_and_groups(patch_type: &PatchType, groups: &[String]) -> String {
    format!("type {} groups ({})", packed(patch_type), groups.join(" "))
}

/// The names in a bracket.
fn names(group: &[&str]) -> Vec<String> {
    group.iter().map(ToString::to_string).collect()
}

impl Writer<'_> {
    /// The line of `mark`, after its number.
    pub(super) fn mark(&self, mark: &Mark, parts: &dyn PartWriter) -> String {
        match mark {
            Mark::Faces { to, .. } => {
                let mut line = match to {
                    None => "unassign-faces".to_string(),
                    Some(PatchTarget::Existing(name)) => format!("assign-faces to {name}"),
                    Some(PatchTarget::New {
                        name,
                        patch_type,
                        groups,
                    }) => format!(
                        "assign-faces new {name} {}",
                        type_and_groups(patch_type, groups)
                    ),
                };
                line.push_str(&parts.list(&mark.targets()));
                line
            }
            Mark::Group { patches, group } => {
                format!("assign-group {group} patches ({})", patches.join(" "))
            }
            Mark::EditPatch {
                patch,
                name,
                patch_type,
                groups,
                couples_partner,
            } => match patch {
                Some(patch) => {
                    let coupled = if *couples_partner { " coupled" } else { "" };
                    format!(
                        "edit-patch {patch} name {name} {}{coupled}",
                        type_and_groups(patch_type, groups)
                    )
                }
                None => format!("edit-default-patch name {name} type {}", packed(patch_type)),
            },
            Mark::DeletePatch(name) => format!("delete-patch {name}"),
            Mark::Region { region, .. } => {
                let line = match region {
                    Some(region) => format!("assign-region {region}"),
                    None => "unassign-region".to_string(),
                };
                line + &parts.list(&mark.targets())
            }
            Mark::Reference(reference) => {
                let kind = match reference.way {
                    ReferenceWay::Plane(_) => "plane",
                    ReferenceWay::Axis(_) => "axis",
                };
                let mut line = format!(
                    "reference {kind} {}",
                    word_of(&WAY_WORDS, &plain_way(reference.way))
                );
                if reference.way.has_value() {
                    let value = if is_length(reference.way) {
                        self.step_value(&reference.value, self.factor, self.ratio)
                    } else {
                        self.step_value(&reference.value, 1.0, 1.0)
                    };
                    let _ = write!(line, " {value}");
                }
                if reference.is_flipped {
                    line.push_str(" flipped");
                }
                let _ = write!(line, " name {} from", reference.name);
                line.push_str(&parts.list(&reference.parts));
                line.push_str(&references_text(&reference.references));
                line
            }
            Mark::Geometry(entry) => format!("geometry {}", packed(entry)),
            Mark::Couple { couple: None, to } => format!("add-couple {}", packed(to)),
            Mark::Couple {
                couple: Some(name),
                to,
            } => format!("edit-couple {name} {}", packed(to)),
            Mark::RemoveCouple(name) => format!("remove-couple {name}"),
        }
    }
}

/// ` references A B`, or nothing without any.
pub(super) fn references_text(names: &[String]) -> String {
    if names.is_empty() {
        String::new()
    } else {
        format!(" references {}", names.join(" "))
    }
}

/// `tokens` without the references named at their end, and those.
pub(super) fn split_references<'t, 'a>(
    tokens: &'t [Token<'a>],
) -> Option<(&'t [Token<'a>], Vec<String>)> {
    let Some(at) = (tokens.iter()).position(|token| *token == Token::Word("references")) else {
        return Some((tokens, Vec::new()));
    };
    let names: Option<Vec<String>> = (tokens[at + 1..].iter())
        .map(|token| match token {
            Token::Word(name) => Some(name.to_string()),
            Token::Group(_) => None,
        })
        .collect();
    Some((&tokens[..at], names?))
}

/// The type and the groups at the start of `tokens`, and what follows.
fn read_type_and_groups<'t, 'a>(
    tokens: &'t [Token<'a>],
) -> Option<(PatchType, Vec<String>, &'t [Token<'a>])> {
    let (patch_type, rest) = named(tokens, "type")?;
    let [Token::Word("groups"), Token::Group(groups), rest @ ..] = rest else {
        return None;
    };
    Some((unpacked(patch_type)?, names(groups), rest))
}

impl Reader {
    /// The step `kind` of `tokens`, the line after that word.
    pub(super) fn mark(
        &mut self,
        base: &BlockMeshModel,
        kind: &str,
        tokens: &[Token],
    ) -> Option<StepAction> {
        let faces_of = |parts: Vec<Part>| {
            (parts.into_iter())
                .map(|part| match part {
                    Part::Face(id) => Some(id),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
        };
        let blocks_of = |parts: Vec<Part>| {
            (parts.into_iter())
                .map(|part| match part {
                    Part::Block(id) => Some(id),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
        };
        let mark = match (kind, tokens) {
            ("assign-faces", [Token::Word("to"), Token::Word(name), rest @ ..]) => Mark::Faces {
                faces: faces_of(self.parts(base, rest)?)?,
                to: Some(PatchTarget::Existing(name.to_string())),
            },
            ("assign-faces", [Token::Word("new"), Token::Word(name), rest @ ..]) => {
                let (patch_type, groups, rest) = read_type_and_groups(rest)?;
                let mut faces = faces_of(self.parts_in_order(base, rest)?)?;
                faces.sort();
                Mark::Faces {
                    faces,
                    to: Some(PatchTarget::New {
                        name: name.to_string(),
                        patch_type,
                        groups,
                    }),
                }
            }
            ("unassign-faces", rest) => Mark::Faces {
                faces: faces_of(self.parts(base, rest)?)?,
                to: None,
            },
            (
                "assign-group",
                [
                    Token::Word(group),
                    Token::Word("patches"),
                    Token::Group(patches),
                ],
            ) => Mark::Group {
                patches: names(patches),
                group: group.to_string(),
            },
            ("edit-patch", [Token::Word(patch), rest @ ..]) => {
                let (name, rest) = named(rest, "name")?;
                let (patch_type, groups, rest) = read_type_and_groups(rest)?;
                let couples_partner = match rest {
                    [] => false,
                    [Token::Word("coupled")] => true,
                    _ => return None,
                };
                Mark::EditPatch {
                    patch: Some(patch.to_string()),
                    name: name.to_string(),
                    patch_type,
                    groups,
                    couples_partner,
                }
            }
            ("edit-default-patch", rest) => {
                let (name, rest) = named(rest, "name")?;
                let (patch_type, rest) = named(rest, "type")?;
                rest.is_empty().then_some(())?;
                Mark::EditPatch {
                    patch: None,
                    name: name.to_string(),
                    patch_type: unpacked(patch_type)?,
                    groups: Vec::new(),
                    couples_partner: false,
                }
            }
            ("delete-patch", [Token::Word(name)]) => Mark::DeletePatch(name.to_string()),
            ("assign-region", [Token::Word(region), rest @ ..]) => Mark::Region {
                blocks: blocks_of(self.parts(base, rest)?)?,
                region: Some(region.to_string()),
            },
            ("unassign-region", rest) => Mark::Region {
                blocks: blocks_of(self.parts(base, rest)?)?,
                region: None,
            },
            ("reference", [Token::Word(_), Token::Word(way), rest @ ..]) => {
                Mark::Reference(self.reference(base, meaning_of(&WAY_WORDS, way)?, rest)?)
            }
            ("geometry", [Token::Word(entry)]) => Mark::Geometry(unpacked(entry)?),
            ("add-couple", [Token::Word(to)]) => Mark::Couple {
                couple: None,
                to: unpacked(to)?,
            },
            ("edit-couple", [Token::Word(name), Token::Word(to)]) => Mark::Couple {
                couple: Some(name.to_string()),
                to: unpacked(to)?,
            },
            ("remove-couple", [Token::Word(name)]) => Mark::RemoveCouple(name.to_string()),
            _ => return None,
        };
        Some(StepAction::Mark(Box::new(mark)))
    }

    /// A reference made in the way `way`, from the rest of its line.
    fn reference(
        &mut self,
        base: &BlockMeshModel,
        way: ReferenceWay,
        tokens: &[Token],
    ) -> Option<ReferenceStep> {
        let (value, rest) = match tokens {
            [Token::Word(value), rest @ ..] if way.has_value() => {
                let unit = if is_length(way) { self.factor } else { 1.0 };
                (step_value(value, unit)?, rest)
            }
            rest => (StepValue::number(0.0), rest),
        };
        let (is_flipped, rest) = match rest {
            [Token::Word("flipped"), rest @ ..] => (true, rest),
            rest => (false, rest),
        };
        let (name, rest) = named(rest, "name")?;
        let [Token::Word("from"), rest @ ..] = rest else {
            return None;
        };
        let (rest, references) = split_references(rest)?;
        Some(ReferenceStep {
            name: name.to_string(),
            way,
            value,
            is_flipped,
            parts: self.parts_in_order(base, rest)?,
            references,
        })
    }
}

/// The steps that give `model` the non-conformal couples of `file` where they differ, their
/// numbers up to `tolerance` and the digits of a file.
pub(super) fn couples_in_file(
    model: &BlockMeshModel,
    file: &BlockMeshModel,
    tolerance: f64,
) -> Vec<StepAction> {
    let couples = |model: &BlockMeshModel| model.settings().non_conformal.couples.clone();
    let (own, in_file) = (couples(model), couples(file));
    let find = |all: &[NonConformalCouple], name: &str| {
        all.iter().find(|couple| couple.name == name).cloned()
    };
    let gone = (own.iter())
        .filter(|couple| find(&in_file, &couple.name).is_none())
        .map(|couple| Mark::RemoveCouple(couple.name.clone()));
    let set = in_file.iter().filter_map(|couple| {
        let standing = find(&own, &couple.name);
        let is_same = standing.as_ref().is_some_and(|own| {
            own.owner_patch == couple.owner_patch
                && own.neighbour_patch == couple.neighbour_patch
                && is_same_transform(&own.transform, &couple.transform, tolerance)
        });
        (!is_same).then(|| Mark::Couple {
            couple: standing.map(|own| own.name),
            to: couple.clone(),
        })
    });
    (gone.chain(set))
        .map(|mark| StepAction::Mark(Box::new(mark)))
        .collect()
}

fn is_same_transform(a: &CoupleTransform, b: &CoupleTransform, tolerance: f64) -> bool {
    let is_near =
        |a: DVec3, b: DVec3| a.distance(b) <= 100.0 * tolerance + 1e-6 * a.length().max(b.length());
    match (a, b) {
        (
            CoupleTransform::Rotational {
                axis,
                centre,
                angle_degrees,
            },
            CoupleTransform::Rotational {
                axis: other_axis,
                centre: other_centre,
                angle_degrees: other_angle,
            },
        ) => {
            is_near(*axis, *other_axis)
                && is_near(*centre, *other_centre)
                && match (angle_degrees, other_angle) {
                    (Some(a), Some(b)) => (a - b).abs() <= 1e-4,
                    (a, b) => a == b,
                }
        }
        (
            CoupleTransform::Translational {
                separation: Some(a),
            },
            CoupleTransform::Translational {
                separation: Some(b),
            },
        ) => is_near(*a, *b),
        (a, b) => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_type_is_one_word_and_comes_back() {
        for patch_type in [
            PatchType::Wall,
            PatchType::Other("my%Type".to_string()),
            PatchType::Cyclic {
                neighbour_patch: "b".to_string(),
                transform: CoupleTransform::Rotational {
                    axis: glam::DVec3::Z,
                    centre: glam::DVec3::new(0.5, 0.0, 1e-3),
                    angle_degrees: Some(-30.0),
                },
            },
        ] {
            let word = packed(&patch_type);
            assert!(!word.contains([' ', '(', ')']), "{word}");
            assert_eq!(unpacked::<PatchType>(&word), Some(patch_type));
        }
    }
}
