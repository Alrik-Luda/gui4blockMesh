//! Relations, locks and anchors among the steps in the dictionary.
//!
//! ```text
//! relate parallel edges 4 (1.1 2.1) 0 (o1 o2)
//! relate fixed-length value 0.5=L edges 4 (1.1 2.1)
//! relate equal-area limits (100 10) points 1.1 2.1 3.1 4.1 1.2 2.2 3.2 4.2
//! relate tangent flipped edges 4 (…) 5 (…) and tangent edges 6 (…) 7 (…)
//! relate midpoint points-first edges 4 (…) points 3.1
//! relate on-plane plane (Plane1) points 1.1 2.1
//! change-relation swap parallel edges 0 (o1 o2) 4 (1.1 2.1)
//! remove-relation parallel edges 4 (1.1 2.1) 0 (o1 o2)
//! lock (x y) (z) faces 9 (…)
//! unlock faces 9 (…)
//! anchor points 1.1
//! release-anchors points 1.1
//! ```
//!
//! A value is in the units of the file, an angle in degrees. `lock` has the coordinates the
//! elements keep and the axes they do not turn about. `change-relation` holds what is done
//! (`value`, `swap`, `flip`, `solve`) and the relation as it is after that.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use mesh_model::{
    AreaLimits, Axis, BlockMeshModel, LockAxes, LockedElement, Relation, RelationKind, VertexId,
};

use super::builds::{meaning_of, word_of};
use super::{Reader, Token, Writer, mapped, value_of};
use crate::editing::step_relations::{Relate, RelationChange, locked_element, part_of, place_of};
use crate::editing::steps::{Part, StepAction, points_of_part};
use crate::selection::element_key;

/// The words of these steps.
pub(super) const WORDS: [&str; 7] = [
    "relate",
    "change-relation",
    "remove-relation",
    "lock",
    "unlock",
    "anchor",
    "release-anchors",
];

const CHANGE_WORDS: [(RelationChange, &str); 4] = [
    (RelationChange::Value, "value"),
    (RelationChange::Swap, "swap"),
    (RelationChange::Flip, "flip"),
    (RelationChange::Solve, "solve"),
];

/// The share two values may differ by and count as the same: a file has fewer digits.
const SAME_VALUE: f64 = 1e-6;

/// The names of the axes that are on, in brackets.
fn axes_group(flags: [bool; 3]) -> String {
    let names: Vec<String> = (Axis::ALL.iter())
        .filter(|axis| flags[axis.index()])
        .map(|axis| axis.label().to_lowercase())
        .collect();
    format!("({})", names.join(" "))
}

fn axes_of(group: &[&str]) -> Option<[bool; 3]> {
    let mut flags = [false; 3];
    for name in group {
        flags[["x", "y", "z"].iter().position(|own| own == name)?] = true;
    }
    Some(flags)
}

impl Writer<'_> {
    /// The line of `relate`, after its number.
    pub(super) fn relate(&self, relate: &Relate) -> String {
        let all = |relations: &[Relation]| {
            let texts: Vec<String> = relations.iter().map(|r| self.relation(r)).collect();
            texts.join(" and ")
        };
        match relate {
            Relate::Add(relations) => format!("relate {}", all(relations)),
            Relate::Remove(relations) => format!("remove-relation {}", all(relations)),
            Relate::Change { change, to } => format!(
                "change-relation {} {}",
                word_of(&CHANGE_WORDS, change),
                self.relation(to)
            ),
            Relate::Lock { elements, axes } if axes.is_free() => {
                format!("unlock{}", self.list(elements))
            }
            Relate::Lock { elements, axes } => format!(
                "lock {} {}{}",
                axes_group(axes.translation),
                axes_group(axes.rotation),
                self.list(elements)
            ),
            Relate::Anchor { is_anchored, .. } => {
                let word = if *is_anchored {
                    "anchor"
                } else {
                    "release-anchors"
                };
                format!("{word}{}", self.list(&relate.targets()))
            }
        }
    }

    fn relation(&self, relation: &Relation) -> String {
        let mut text = relation.kind.word();
        if let Some(plane) = &relation.plane {
            let _ = write!(text, " plane ({plane})");
        }
        if relation.kind.has_value() {
            let unit = relation.kind.value_unit();
            let number = super::exact(unit.shown(relation.value, self.factor));
            let ratio = self.ratio.powi(unit.length_power());
            let value = self.value(number, relation.expression.as_deref(), ratio);
            let _ = write!(text, " value {value}");
        }
        if let Some(limits) = relation.limits {
            let [ratio, angle] =
                [limits.max_aspect_ratio, limits.min_corner_angle_deg].map(super::exact);
            let _ = write!(text, " limits ({ratio} {angle})");
        }
        if relation.is_flipped {
            text.push_str(" flipped");
        }
        if relation.points_first {
            text.push_str(" points-first");
        }
        let edges: Vec<Part> = relation.edges.iter().copied().map(Part::Line).collect();
        let points: Vec<Part> = relation.points.iter().copied().map(Part::Point).collect();
        text + &self.list_in_order(&edges) + &self.list_in_order(&points)
    }
}

impl Reader {
    /// The step `kind` of `tokens`, the line after that word.
    pub(super) fn relate(
        &mut self,
        base: &BlockMeshModel,
        kind: &str,
        tokens: &[Token],
    ) -> Option<StepAction> {
        let relate = match (kind, tokens) {
            ("relate", rest) => Relate::Add(self.relations(base, rest)?),
            ("remove-relation", rest) => Relate::Remove(self.relations(base, rest)?),
            ("change-relation", [Token::Word(change), rest @ ..]) => Relate::Change {
                change: meaning_of(&CHANGE_WORDS, change)?,
                to: self.relation(base, rest)?,
            },
            ("lock", [Token::Group(keeps), Token::Group(turns), rest @ ..]) => Relate::Lock {
                axes: LockAxes {
                    translation: axes_of(keeps)?,
                    rotation: axes_of(turns)?,
                },
                elements: self.parts(base, rest)?,
            },
            ("unlock", rest) => Relate::Lock {
                axes: LockAxes::default(),
                elements: self.parts(base, rest)?,
            },
            ("anchor" | "release-anchors", rest) => Relate::Anchor {
                points: points_of(self.parts(base, rest)?)?,
                is_anchored: kind == "anchor",
            },
            _ => return None,
        };
        Some(StepAction::Relate(Box::new(relate)))
    }

    fn relations(&mut self, base: &BlockMeshModel, tokens: &[Token]) -> Option<Vec<Relation>> {
        tokens
            .split(|token| *token == Token::Word("and"))
            .map(|own| self.relation(base, own))
            .collect()
    }

    fn relation(&mut self, base: &BlockMeshModel, tokens: &[Token]) -> Option<Relation> {
        let [Token::Word(kind), rest @ ..] = tokens else {
            return None;
        };
        let mut relation = Relation::new(RelationKind::from_word(kind)?, Vec::new(), Vec::new());
        let mut rest = rest;
        if let [Token::Word("plane"), Token::Group(name), tail @ ..] = rest {
            relation.plane = Some(name.join(" "));
            rest = tail;
        }
        if let [Token::Word("value"), Token::Word(value), tail @ ..] = rest {
            let (value, expression) = value_of(value)?;
            relation.value = (relation.kind.value_unit()).from_shown(value, self.factor);
            relation.expression = expression;
            rest = tail;
        }
        if let [Token::Word("limits"), Token::Group(limits), tail @ ..] = rest {
            let [ratio, angle] = limits.as_slice() else {
                return None;
            };
            relation.limits = Some(AreaLimits {
                max_aspect_ratio: ratio.parse().ok()?,
                min_corner_angle_deg: angle.parse().ok()?,
            });
            rest = tail;
        }
        if let [Token::Word("flipped"), tail @ ..] = rest {
            relation.is_flipped = true;
            rest = tail;
        }
        if let [Token::Word("points-first"), tail @ ..] = rest {
            relation.points_first = true;
            rest = tail;
        }
        for part in self.parts_in_order(base, rest)? {
            match part {
                Part::Line(id) => relation.edges.push(id),
                Part::Point(id) => relation.points.push(id),
                _ => return None,
            }
        }
        Some(relation)
    }
}

fn points_of(parts: Vec<Part>) -> Option<Vec<VertexId>> {
    (parts.into_iter())
        .map(|part| match part {
            Part::Point(id) => Some(id),
            _ => None,
        })
        .collect()
}

/// `relation` of `from` as `to` has it, `points` giving its points there; `None` if one of its
/// elements is not in `to`.
fn carried(
    relation: &Relation,
    from: &BlockMeshModel,
    to: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
) -> Option<Relation> {
    let edges: Option<Vec<_>> = (relation.edges.iter())
        .map(|id| {
            let line = from.line(*id)?;
            to.find_line_between(*points.get(&line.start)?, *points.get(&line.end)?)
        })
        .collect();
    let own: Option<Vec<_>> = (relation.points.iter())
        .map(|id| points.get(id).copied())
        .collect();
    Some(Relation {
        edges: edges?,
        points: own?,
        ..relation.clone()
    })
}

/// True if two relations of one model are the same, their values up to `tolerance` and the
/// digits of a file.
fn is_same_relation(a: &Relation, b: &Relation, tolerance: f64) -> bool {
    let compact = |relation: &Relation| -> Option<String> {
        let expression = relation.expression.as_ref()?;
        Some(expression.split_whitespace().collect())
    };
    let value = |value: f64, expression: &Relation| Relation {
        value,
        expression: None,
        ..expression.clone()
    };
    (a.value - b.value).abs() <= SAME_VALUE * a.value.abs().max(b.value.abs()) + 100.0 * tolerance
        && compact(a) == compact(b)
        && value(0.0, a) == value(0.0, b)
}

/// The locks of `from` by the points of their elements as `to` has them.
fn locks(
    from: &BlockMeshModel,
    points: Option<&BTreeMap<VertexId, VertexId>>,
) -> BTreeMap<(u8, Vec<VertexId>), (LockedElement, LockAxes)> {
    let mut found = BTreeMap::new();
    for (element, axes) in &from.settings().locks {
        let own = points_of_part(from, part_of(*element));
        let key = match points {
            Some(points) => mapped(&own, points),
            None => Some(element_key(&own)),
        };
        let kind = match element {
            LockedElement::Point(_) => 0,
            LockedElement::Edge(_) => 1,
            LockedElement::Face(_) => 2,
            LockedElement::Block(_) => 3,
        };
        if let Some(key) = key.filter(|key| !key.is_empty()) {
            found.insert((kind, key), (*element, *axes));
        }
    }
    found
}

/// The steps that give `model`, its points being those of `file` by `points`, the relations,
/// locks and anchors of `file` where they differ; none if they are the same. Without
/// `has_loose` the file lacks those of loose elements.
pub(super) fn differences(
    model: &BlockMeshModel,
    file: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
    tolerance: f64,
    has_loose: bool,
) -> Vec<StepAction> {
    let own: BTreeMap<VertexId, VertexId> =
        points.iter().map(|(id, other)| (*other, *id)).collect();
    let mut steps = Vec::new();
    let in_file: Vec<Relation> = (file.settings().relations.iter())
        .filter_map(|relation| carried(relation, file, model, &own))
        .collect();
    let standing = &model.settings().relations;
    let is_kept = |own: &Relation| in_file.iter().any(|r| is_same_relation(own, r, tolerance));
    let can_be_lacking = |own: &Relation| !has_loose && carried(own, model, file, points).is_none();
    let removed: Vec<Relation> = (standing.iter())
        .filter(|own| !is_kept(own) && !can_be_lacking(own))
        .cloned()
        .collect();
    let mut added = Vec::new();
    let mut given = Vec::new();
    for relation in in_file {
        if (standing.iter()).any(|own| is_same_relation(own, &relation, tolerance)) {
            continue;
        }
        let place = place_of(model, &relation).map(|place| &standing[place]);
        match place {
            // Only the value is another one.
            Some(own)
                if own.elements() == relation.elements()
                    && own.is_flipped == relation.is_flipped
                    && own.limits == relation.limits =>
            {
                given.push(Relate::Change {
                    change: RelationChange::Value,
                    to: relation,
                });
            }
            _ => added.push(relation),
        }
    }
    let removed: Vec<Relation> = (removed.into_iter())
        .filter(|own| {
            !(given.iter().flat_map(Relate::relations)).any(|to| to.elements() == own.elements())
        })
        .collect();
    if !removed.is_empty() {
        steps.push(Relate::Remove(removed));
    }
    steps.extend(given);
    steps.extend(
        added
            .into_iter()
            .map(|relation| Relate::Add(vec![relation])),
    );

    let (own_locks, file_locks) = (locks(model, Some(points)), locks(file, None));
    // The lock of a face the file does not have (a projected one of no block) is not in it.
    let is_in_file = |element: &LockedElement| match element {
        LockedElement::Face(id) => (model.face(*id))
            .and_then(|face| {
                let corners = face.vertices.iter().map(|id| points.get(id).copied());
                corners.collect::<Option<Vec<VertexId>>>()
            })
            .is_some_and(|corners| file.find_face_by_loop(&corners).is_some()),
        _ => true,
    };
    let gone: BTreeSet<Part> = (own_locks.iter())
        .filter(|(key, _)| !file_locks.contains_key(*key))
        .filter(|(_, (element, _))| is_in_file(element))
        .map(|(_, (element, _))| part_of(*element))
        .filter(|_| has_loose)
        .collect();
    if !gone.is_empty() {
        steps.push(Relate::Lock {
            elements: gone.into_iter().collect(),
            axes: LockAxes::default(),
        });
    }
    for (key, (element, axes)) in &file_locks {
        if own_locks.get(key).is_some_and(|(_, own)| own == axes) {
            continue;
        }
        let corners: Option<Vec<VertexId>> = (points_of_part(file, part_of(*element)).iter())
            .map(|id| own.get(id).copied())
            .collect();
        let Some(corners) = corners else {
            continue;
        };
        let found = match element {
            LockedElement::Point(_) => corners.first().copied().map(Part::Point),
            LockedElement::Edge(_) => {
                (model.find_line_between(corners[0], corners[1])).map(Part::Line)
            }
            LockedElement::Face(_) => model.find_face_by_loop(&corners).map(Part::Face),
            LockedElement::Block(_) => model.find_block_by_corners(&corners).map(Part::Block),
        };
        if let Some(part) = found {
            steps.push(Relate::Lock {
                elements: vec![part],
                axes: axes.fitted_to(locked_element(part)),
            });
        }
    }
    for is_anchored in [false, true] {
        let changed: Vec<VertexId> = (points.iter())
            .filter(|(id, other)| {
                let state = |model: &BlockMeshModel, id| model.vertex(id).map(|v| v.is_anchored);
                state(file, **other) == Some(is_anchored)
                    && state(model, **id) == Some(!is_anchored)
            })
            .map(|(id, _)| *id)
            .collect();
        if !changed.is_empty() {
            steps.push(Relate::Anchor {
                points: changed,
                is_anchored,
            });
        }
    }
    (steps.into_iter())
        .map(|relate| StepAction::Relate(Box::new(relate)))
        .collect()
}
