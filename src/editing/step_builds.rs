//! Revolve, Pattern, Subdivide, Split, Join and Merge as steps of the step tree: what each was
//! given and its values, and the edit it comes to on a model.
//!
//! Each of them works on the model with ids that are new; [`super::steps`] puts the ids the
//! points and elements had before in their place, by where each comes from
//! ([`super::NewPoint`]).

use std::collections::{BTreeMap, BTreeSet};

use glam::DVec3;
use mesh_model::{
    BlockId, BlockMeshModel, LineId, ModelCommand, Settings, VertexId, same_position_tolerance,
};
use text_src::{LabelId, Message, ReportId, StatusId, labels, report, status};

use super::patches::PairKind;
use super::references::reference_named;
use super::replicate::{
    JoinChoice, MergeTarget, ReplicaSource, Replication, axis_of_edge, cell_mismatches,
    commands_to_merge_points, commands_to_merge_within, commands_to_remove_original,
    commands_to_replicate, commands_to_replicate_keeping_apart, commands_to_resolve_mismatches,
    extent_along, full_circle_angle, points_to_keep_apart,
};
use super::revolve::{Revolution, RevolveSource, Revolved, commands_to_revolve};
use super::split::commands_to_split;
use super::steps::{Part, Placed, StepOutcome, StepValue, points_of_part};
use super::subdivide::{
    commands_to_join_blocks, commands_to_subdivide, commands_to_subdivide_evenly,
};
use super::templates::{TemplateKind, TemplateSize, commands_to_insert, template_model};
use super::{NewPoint, apply_to_scratch};
use crate::selection::{ElementKind, element_key};

/// The most copies, segments or cuts a value can ask for.
const MAX_COUNT: f64 = 10_000.0;

/// A line with a direction: the axis of a turn, or a plane by a point and its normal.
#[derive(Clone, Debug, PartialEq)]
pub struct StepAxis {
    /// The edge it runs along, if it was picked; the place and the direction follow it.
    pub edge: Option<LineId>,
    /// The reference it is, if it was picked; it is followed as an edge is.
    pub reference: Option<String>,
    /// A point of it.
    pub at: Placed,
    /// Its direction.
    pub direction: DVec3,
}

/// What a pattern does.
#[derive(Clone, Debug, PartialEq)]
pub enum PatternKind {
    /// One mirror image.
    Mirror {
        /// The plane, by a point and its normal.
        plane: StepAxis,
        /// True to take the original away.
        removes_original: bool,
    },
    /// Copies in a row.
    Linear {
        /// The way they go.
        direction: DVec3,
        /// How many.
        copies: StepValue,
        /// How far apart (metres); `None` for one instance apart.
        spacing: Option<StepValue>,
    },
    /// Copies about an axis.
    Polar {
        /// The axis.
        axis: StepAxis,
        /// How many.
        copies: StepValue,
        /// The angle between them (degrees); `None` for all the way round.
        angle: Option<StepValue>,
    },
}

/// What points are merged into.
#[derive(Clone, Debug, PartialEq)]
pub enum MergeInto {
    /// This one of them, where it is.
    Point(VertexId),
    /// One in their middle.
    Middle,
    /// One at a place.
    At(Placed),
    /// Each into one closer than this (metres).
    Closer(StepValue),
}

/// A step that makes elements out of others, or joins them.
#[derive(Clone, Debug, PartialEq)]
pub enum Build {
    /// Revolve.
    Revolve {
        /// The points, edges and faces to sweep.
        picked: Vec<Part>,
        /// The axis.
        axis: StepAxis,
        /// Blocks along the turn.
        segments: StepValue,
        /// The turn of each segment (degrees); `None` for all the way round.
        angle: Option<StepValue>,
        /// Cells of each block along the turn.
        cells: StepValue,
        /// Cells where no neighbouring block decides.
        fallback: u32,
    },
    /// Mirror, linear or polar pattern.
    Pattern {
        /// What is copied: these, and all that lies between their points.
        picked: Vec<Part>,
        /// How.
        kind: PatternKind,
        /// The answer to copies that join blocks with other cell counts, if it was asked for.
        join: Option<JoinChoice>,
    },
    /// Subdivide.
    Subdivide {
        /// The edge that is cut, and with it the ring of blocks.
        edge: LineId,
        /// The end the fraction counts from.
        from: VertexId,
        /// How many cuts; more than one are spread evenly.
        cuts: StepValue,
        /// Where a single one is, as a share of the edge's length.
        fraction: StepValue,
    },
    /// Split.
    Split {
        /// The plane, by a point and its normal.
        plane: StepAxis,
        /// The name of the patch pair.
        name: String,
        /// What the pair becomes.
        pair: PairKind,
    },
    /// Join blocks.
    Join {
        /// The two blocks.
        blocks: [BlockId; 2],
    },
    /// Insert template.
    Template {
        /// Which one.
        kind: TemplateKind,
        /// Its sizes, in the order of [`TEMPLATE_SIZES`].
        sizes: [StepValue; TEMPLATE_SIZES.len()],
        /// Where its origin goes.
        at: Placed,
        /// How close its points may come to those there to be the same (metres).
        tolerance: f64,
    },
    /// Merge points.
    Merge {
        /// The points.
        picked: Vec<Part>,
        /// Into what.
        into: MergeInto,
    },
}

/// The sizes of a template, in the order a step keeps them.
pub const TEMPLATE_SIZES: [TemplateValue; 7] = [
    TemplateValue::Scale,
    TemplateValue::Angle,
    TemplateValue::Length,
    TemplateValue::Height,
    TemplateValue::Depth,
    TemplateValue::Radius,
    TemplateValue::Cells,
];

/// One of the sizes of a template ([`TemplateSize`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateValue {
    /// [`TemplateSize::scale`].
    Scale,
    /// [`TemplateSize::angle_deg`].
    Angle,
    /// [`TemplateSize::length`].
    Length,
    /// [`TemplateSize::height`].
    Height,
    /// [`TemplateSize::depth`].
    Depth,
    /// [`TemplateSize::radius`].
    Radius,
    /// [`TemplateSize::cells`].
    Cells,
}

impl TemplateValue {
    /// True for a length.
    pub fn is_length(self) -> bool {
        !matches!(self, TemplateValue::Angle | TemplateValue::Cells)
    }

    /// Its value in `size`.
    pub fn of(self, size: &TemplateSize) -> f64 {
        match self {
            TemplateValue::Scale => size.scale,
            TemplateValue::Angle => size.angle_deg,
            TemplateValue::Length => size.length,
            TemplateValue::Height => size.height,
            TemplateValue::Depth => size.depth,
            TemplateValue::Radius => size.radius,
            TemplateValue::Cells => f64::from(size.cells),
        }
    }

    /// Sets it in `size`.
    fn set(self, size: &mut TemplateSize, value: f64) {
        match self {
            TemplateValue::Scale => size.scale = value,
            TemplateValue::Angle => size.angle_deg = value,
            TemplateValue::Length => size.length = value,
            TemplateValue::Height => size.height = value,
            TemplateValue::Depth => size.depth = value,
            TemplateValue::Radius => size.radius = value,
            TemplateValue::Cells => size.cells = count(value),
        }
    }
}

/// How what a build takes away lives on, for the later steps that were given it.
#[derive(Clone, Debug, PartialEq)]
pub enum StandIns {
    /// Not at all.
    Nothing,
    /// Cut up: the pieces stand in.
    Cut,
    /// Joined: what became of both stands in.
    Joined,
    /// Merged: each point's target stands in.
    Merged(Vec<(VertexId, VertexId)>),
}

/// What a build comes to on a model, with new ids.
#[derive(Clone, Debug)]
pub struct Built {
    /// The commands.
    pub commands: Vec<ModelCommand>,
    /// Where the new points come from.
    pub origins: Vec<NewPoint>,
    /// What is picked afterwards, by kind.
    pub picks: Vec<(ElementKind, Vec<Vec<VertexId>>)>,
    /// How what it takes away lives on.
    pub stand_ins: StandIns,
    /// How many of its targets make nothing here.
    pub n_left_out: usize,
}

/// A whole number of at least 1 out of `value`.
fn count(value: f64) -> u32 {
    value.round().clamp(1.0, MAX_COUNT) as u32
}

impl StepAxis {
    /// Follows the edge, or the expressions of its place, `unit` metres being one dictionary
    /// unit; a point of it and its direction.
    pub(super) fn follow(
        &mut self,
        model: &BlockMeshModel,
        unit: f64,
    ) -> Result<(DVec3, DVec3), StepOutcome> {
        if let Some(line) = self.edge.and_then(|edge| model.line(edge))
            && let Some((point, direction)) = axis_of_edge(model, line.start, line.end)
        {
            self.at.position = point;
            self.direction = direction;
        } else if let Some(name) = &self.reference {
            let Some(reference) = reference_named(model, name) else {
                return Err(StepOutcome::Refused(
                    Message::new(report::steps::NO_REFERENCE_NAMED).with("name", name),
                ));
            };
            self.at.position = reference.origin();
            self.direction = reference.direction();
        } else {
            self.at.follow(model.settings(), unit)?;
        }
        Ok((self.at.position, self.direction))
    }

    /// The edge as a part.
    fn part(&self) -> Option<Part> {
        self.edge.map(Part::Line)
    }
}

impl Placed {
    /// Takes the coordinates its expressions give, `unit` metres being one dictionary unit.
    pub(super) fn follow(&mut self, settings: &Settings, unit: f64) -> Result<(), StepOutcome> {
        for axis in 0..3 {
            let mut value = StepValue {
                value: self.position[axis],
                expression: self.expressions[axis].take(),
            };
            let followed = value.follow(settings, unit);
            self.expressions[axis] = value.expression;
            self.position[axis] = followed?;
        }
        Ok(())
    }
}

impl PatternKind {
    /// The name of its tool.
    pub fn label(&self) -> LabelId {
        match self {
            PatternKind::Mirror { .. } => labels::tools::MIRROR,
            PatternKind::Linear { .. } => labels::tools::LINEAR,
            PatternKind::Polar { .. } => labels::tools::POLAR,
        }
    }
}

impl Build {
    /// Its name, as the undo history has it.
    pub fn title(&self) -> Message<StatusId> {
        match self {
            Build::Revolve { .. } => Message::new(status::step::REVOLVE),
            Build::Pattern { kind, .. } => Message::new(status::step::REPLICATE)
                .with("family", text_src::label(labels::tools::PATTERN))
                .with("mode", text_src::label(kind.label()).to_lowercase()),
            Build::Subdivide { .. } => Message::new(status::step::SUBDIVIDE),
            Build::Split { .. } => Message::new(status::step::SPLIT),
            Build::Join { .. } => Message::new(status::step::JOIN_BLOCKS),
            Build::Template { kind, .. } => {
                Message::new(status::step::INSERT_TEMPLATE).with("template", kind.label())
            }
            Build::Merge { .. } => Message::new(status::step::MERGE_POINTS),
        }
    }

    /// What it does the same to, each on its own.
    pub fn targets(&self) -> Vec<Part> {
        match self {
            Build::Revolve { picked, .. }
            | Build::Pattern { picked, .. }
            | Build::Merge { picked, .. } => picked.clone(),
            Build::Subdivide { .. }
            | Build::Split { .. }
            | Build::Template { .. }
            | Build::Join { .. } => Vec::new(),
        }
    }

    /// What it cannot do without.
    pub fn parts(&self) -> Vec<Part> {
        match self {
            Build::Revolve { axis, .. }
            | Build::Pattern {
                kind: PatternKind::Polar { axis, .. } | PatternKind::Mirror { plane: axis, .. },
                ..
            } => axis.part().into_iter().collect(),
            Build::Subdivide { edge, from, .. } => vec![Part::Line(*edge), Part::Point(*from)],
            Build::Join { blocks } => blocks.map(Part::Block).to_vec(),
            Build::Pattern { .. }
            | Build::Split { .. }
            | Build::Template { .. }
            | Build::Merge { .. } => Vec::new(),
        }
    }

    /// The axis or the plane it works about.
    pub fn axis(&self) -> Option<&StepAxis> {
        match self {
            Build::Revolve { axis, .. }
            | Build::Split { plane: axis, .. }
            | Build::Pattern {
                kind: PatternKind::Polar { axis, .. } | PatternKind::Mirror { plane: axis, .. },
                ..
            } => Some(axis),
            _ => None,
        }
    }

    /// [`Self::axis`], to change.
    pub fn axis_mut(&mut self) -> Option<&mut StepAxis> {
        match self {
            Build::Revolve { axis, .. }
            | Build::Split { plane: axis, .. }
            | Build::Pattern {
                kind: PatternKind::Polar { axis, .. } | PatternKind::Mirror { plane: axis, .. },
                ..
            } => Some(axis),
            _ => None,
        }
    }

    /// It with `one` in place of each part and `all` in place of what it was picked for.
    pub(super) fn with_stand_ins(
        &self,
        one: &dyn Fn(Part) -> Part,
        all: &dyn Fn(&[Part]) -> Vec<Part>,
    ) -> Self {
        let line = |id: LineId| match one(Part::Line(id)) {
            Part::Line(id) => id,
            _ => id,
        };
        let point = |id: VertexId| match one(Part::Point(id)) {
            Part::Point(id) => id,
            _ => id,
        };
        let mut build = self.clone();
        match &mut build {
            Build::Revolve { picked, axis, .. } => {
                *picked = all(picked);
                axis.edge = axis.edge.map(line);
            }
            Build::Pattern { picked, kind, .. } => {
                *picked = all(picked);
                if let PatternKind::Polar { axis, .. } | PatternKind::Mirror { plane: axis, .. } =
                    kind
                {
                    axis.edge = axis.edge.map(line);
                }
            }
            Build::Subdivide { edge, from, .. } => {
                *edge = line(*edge);
                *from = point(*from);
            }
            Build::Join { blocks } => {
                *blocks = blocks.map(|id| match one(Part::Block(id)) {
                    Part::Block(id) => id,
                    _ => id,
                });
            }
            Build::Merge { picked, into } => {
                *picked = all(picked);
                if let MergeInto::Point(kept) = into {
                    *kept = point(*kept);
                }
            }
            Build::Split { .. } | Build::Template { .. } => {}
        }
        build
    }

    /// Its values, in a fixed order.
    pub fn values_mut(&mut self) -> Vec<&mut StepValue> {
        match self {
            Build::Revolve {
                segments,
                angle,
                cells,
                ..
            } => [segments, cells].into_iter().chain(angle).collect(),
            Build::Pattern { kind, .. } => match kind {
                PatternKind::Mirror { .. } => Vec::new(),
                PatternKind::Linear {
                    copies, spacing, ..
                } => std::iter::once(copies).chain(spacing).collect(),
                PatternKind::Polar { copies, angle, .. } => {
                    std::iter::once(copies).chain(angle).collect()
                }
            },
            Build::Subdivide { cuts, fraction, .. } => vec![cuts, fraction],
            Build::Merge {
                into: MergeInto::Closer(distance),
                ..
            } => vec![distance],
            Build::Template { sizes, .. } => sizes.iter_mut().collect(),
            Build::Split { .. } | Build::Join { .. } | Build::Merge { .. } => Vec::new(),
        }
    }

    /// The place it has besides its values: of its axis, a template or the merged point.
    pub(super) fn place_mut(&mut self) -> Option<&mut Placed> {
        match self {
            Build::Template { at, .. }
            | Build::Merge {
                into: MergeInto::At(at),
                ..
            } => Some(at),
            build => build.axis_mut().map(|axis| &mut axis.at),
        }
    }

    /// Works it out on `model`, `unit` metres being one dictionary unit. Its values follow
    /// their expressions.
    ///
    /// # Errors
    /// Why it cannot be done.
    pub(super) fn work_out(
        &mut self,
        model: &BlockMeshModel,
        unit: f64,
    ) -> Result<Built, StepOutcome> {
        let settings = model.settings();
        let refused = StepOutcome::Refused;
        match self {
            Build::Revolve {
                picked,
                axis,
                segments,
                angle,
                cells,
                fallback,
            } => {
                let (point, direction) = axis.follow(model, unit)?;
                let segments = count(segments.follow(settings, 1.0)?);
                let angle = match angle {
                    None => std::f64::consts::TAU,
                    Some(angle) => angle.follow(settings, 1.0)?.to_radians() * f64::from(segments),
                };
                let revolution = Revolution {
                    point,
                    direction,
                    angle,
                    segments,
                    cells_per_segment: count(cells.follow(settings, 1.0)?),
                };
                let source = source_of_revolve(model, picked);
                let revolved =
                    commands_to_revolve(model, &source, &revolution, *fallback).map_err(refused)?;
                Ok(Built {
                    picks: picks_after_revolve(&revolved),
                    n_left_out: revolved.n_skipped,
                    commands: revolved.commands,
                    origins: revolved.origins,
                    stand_ins: StandIns::Nothing,
                })
            }
            Build::Pattern { picked, kind, join } => {
                let points: BTreeSet<VertexId> = (picked.iter())
                    .flat_map(|part| points_of_part(model, *part))
                    .collect();
                pattern(model, &points, kind, *join, unit)
            }
            Build::Subdivide {
                edge,
                from,
                cuts,
                fraction,
            } => {
                let cuts = count(cuts.follow(settings, 1.0)?);
                let fraction = fraction.follow(settings, 1.0)?;
                let line = model.line(*edge).expect("its parts are there");
                let to = if line.start == *from {
                    line.end
                } else {
                    line.start
                };
                let subdivision = if cuts == 1 {
                    commands_to_subdivide(model, *from, to, fraction)
                } else {
                    commands_to_subdivide_evenly(model, *from, to, cuts)
                }
                .map_err(refused)?;
                let points = subdivision.new_points.iter().map(|p| vec![*p]).collect();
                Ok(Built {
                    commands: subdivision.commands,
                    origins: subdivision.origins,
                    picks: vec![(ElementKind::Point, points)],
                    stand_ins: StandIns::Cut,
                    n_left_out: 0,
                })
            }
            Build::Split { plane, name, pair } => {
                let (point, normal) = plane.follow(model, unit)?;
                let tolerance = same_position_tolerance(model);
                let split = commands_to_split(model, point, normal, name, *pair, tolerance)
                    .map_err(|problem| refused(problem.message))?;
                Ok(Built {
                    commands: split.commands,
                    origins: split.origins,
                    picks: Vec::new(),
                    stand_ins: StandIns::Cut,
                    n_left_out: 0,
                })
            }
            Build::Template {
                kind,
                sizes,
                at,
                tolerance,
            } => {
                let mut size = TemplateSize::default();
                for (which, value) in TEMPLATE_SIZES.into_iter().zip(sizes) {
                    let unit = if which.is_length() { unit } else { 1.0 };
                    which.set(&mut size, value.follow(settings, unit)?);
                }
                at.follow(settings, unit)?;
                let template = template_model(*kind, &size).map_err(refused)?;
                let inserted = commands_to_insert(model, &template, at.position, *tolerance)
                    .map_err(refused)?;
                // A point is known by its number in the template.
                let numbers: BTreeMap<VertexId, u32> = (template.iter_vertices().zip(0..))
                    .map(|((id, _), number)| (id, number))
                    .collect();
                let origins = (inserted.origins.into_iter())
                    .map(|point| NewPoint {
                        id: point.id,
                        index: (point.from.first()).map_or(0, |from| numbers[from]),
                        from: Vec::new(),
                    })
                    .collect();
                let blocks = inserted.blocks.iter().map(|b| element_key(b)).collect();
                Ok(Built {
                    commands: inserted.commands,
                    origins,
                    picks: vec![(ElementKind::Block, blocks)],
                    stand_ins: StandIns::Nothing,
                    n_left_out: 0,
                })
            }
            Build::Join { blocks: [a, b] } => {
                let joining = commands_to_join_blocks(model, *a, *b).map_err(refused)?;
                let blocks = joining.blocks.iter().map(|b| element_key(b)).collect();
                Ok(Built {
                    commands: joining.commands,
                    origins: Vec::new(),
                    picks: vec![(ElementKind::Block, blocks)],
                    stand_ins: StandIns::Joined,
                    n_left_out: 0,
                })
            }
            Build::Merge { picked, into } => {
                let points: Vec<VertexId> = (picked.iter())
                    .flat_map(|part| points_of_part(model, *part))
                    .collect();
                let merge = match into {
                    MergeInto::Closer(distance) => {
                        let scope = points.iter().copied().collect();
                        let distance = distance.follow(settings, unit)?;
                        commands_to_merge_within(model, &scope, distance)
                    }
                    into => {
                        let mut order = points;
                        let target = match into {
                            MergeInto::Point(kept) => {
                                order.sort_by_key(|id| id != kept);
                                MergeTarget::First
                            }
                            MergeInto::At(at) => {
                                at.follow(settings, unit)?;
                                MergeTarget::At(at.position)
                            }
                            _ => MergeTarget::Centroid,
                        };
                        commands_to_merge_points(model, &order, target)
                    }
                }
                .map_err(refused)?;
                if merge.n_merged == 0 {
                    return Err(refused(Message::new(report::replicate::NOTHING_TO_MERGE)));
                }
                let kept = merge.kept.iter().map(|p| vec![*p]).collect();
                Ok(Built {
                    commands: merge.commands,
                    origins: Vec::new(),
                    picks: vec![(ElementKind::Point, kept)],
                    stand_ins: StandIns::Merged(merge.pairs),
                    n_left_out: 0,
                })
            }
        }
    }
}

/// `picked` as Revolve takes it.
fn source_of_revolve(model: &BlockMeshModel, picked: &[Part]) -> RevolveSource {
    let mut source = RevolveSource::default();
    for part in picked {
        match part {
            Part::Point(id) => source.points.push(*id),
            Part::Line(id) => {
                if let Some(line) = model.line(*id) {
                    source.edges.push((line.start, line.end));
                }
            }
            Part::Face(id) => source.faces.push(*id),
            Part::Block(_) => {}
        }
    }
    source
}

/// What is picked after a revolve, by kind, the highest first: the ends of a partial turn, or
/// what a full one made.
pub fn picks_after_revolve(revolved: &Revolved) -> Vec<(ElementKind, Vec<Vec<VertexId>>)> {
    let edges = |edges: &[(VertexId, VertexId)]| -> Vec<Vec<VertexId>> {
        edges.iter().map(|(a, b)| element_key(&[*a, *b])).collect()
    };
    let faces = |loops: &[Vec<VertexId>]| loops.iter().map(|l| element_key(l)).collect();
    let is_full = revolved.end_faces.is_empty()
        && revolved.end_edges.is_empty()
        && revolved.end_points.is_empty();
    let mut picks = if is_full {
        vec![
            (
                ElementKind::Block,
                revolved.blocks.iter().map(|b| element_key(b)).collect(),
            ),
            (ElementKind::Face, faces(&revolved.faces)),
            (ElementKind::Line, edges(&revolved.arcs)),
        ]
    } else {
        vec![
            (ElementKind::Face, faces(&revolved.end_faces)),
            (ElementKind::Line, edges(&revolved.end_edges)),
            (
                ElementKind::Point,
                revolved.end_points.iter().map(|p| vec![*p]).collect(),
            ),
        ]
    };
    picks.retain(|(_, elements)| !elements.is_empty());
    picks
}

/// The pattern `kind` of what lies between `points`. Copies that join blocks with other cell
/// counts are treated by `join`; if that was never asked, they take the counts they meet.
fn pattern(
    model: &BlockMeshModel,
    points: &BTreeSet<VertexId>,
    kind: &mut PatternKind,
    join: Option<JoinChoice>,
    unit: f64,
) -> Result<Built, StepOutcome> {
    let settings = model.settings();
    let refused = StepOutcome::Refused;
    let failed = |problem: Message<ReportId>| StepOutcome::Refused(problem);
    let source = ReplicaSource::of(model, points);
    let mut removes = false;
    let replication = match kind {
        PatternKind::Mirror {
            plane,
            removes_original,
        } => {
            let (point, normal) = plane.follow(model, unit)?;
            removes = *removes_original;
            Replication::Mirror { point, normal }
        }
        PatternKind::Linear {
            direction,
            copies,
            spacing,
        } => Replication::Linear {
            direction: *direction,
            spacing: match spacing {
                Some(spacing) => spacing.follow(settings, unit)?,
                None => extent_along(model, &source.points, *direction),
            },
            copies: count(copies.follow(settings, 1.0)?),
        },
        PatternKind::Polar {
            axis,
            copies,
            angle,
        } => {
            let (point, direction) = axis.follow(model, unit)?;
            let copies = count(copies.follow(settings, 1.0)?);
            Replication::Polar {
                point,
                direction,
                angle: match angle {
                    Some(angle) => angle.follow(settings, 1.0)?.to_radians(),
                    None => full_circle_angle(copies),
                },
                copies,
            }
        }
    };
    let tolerance = same_position_tolerance(model);
    let mut replica =
        commands_to_replicate(model, &source, &replication, tolerance).map_err(refused)?;
    let mut after = model.clone();
    apply_to_scratch(&mut after, &replica.commands).map_err(failed)?;
    let mismatches = cell_mismatches(&after, &replica.blocks);
    if !mismatches.is_empty() {
        let choice = join.unwrap_or(JoinChoice::AdaptCopy);
        if choice == JoinChoice::ThinWall {
            let apart = points_to_keep_apart(&after, &replica.blocks, &mismatches);
            replica = commands_to_replicate_keeping_apart(
                model,
                &source,
                &replication,
                tolerance,
                &apart,
            )
            .map_err(failed)?;
        } else {
            let fix =
                commands_to_resolve_mismatches(&after, &replica.blocks, choice).map_err(failed)?;
            replica.commands.extend(fix);
        }
    }
    if removes {
        let mut after = model.clone();
        apply_to_scratch(&mut after, &replica.commands).map_err(failed)?;
        let removal = commands_to_remove_original(&after, &source, &replica);
        replica.commands.extend(removal);
    }
    let picks = if replica.blocks.is_empty() {
        let points = replica.points.iter().map(|p| vec![*p]).collect();
        (ElementKind::Point, points)
    } else {
        let blocks = replica.blocks.iter().map(|b| element_key(b)).collect();
        (ElementKind::Block, blocks)
    };
    Ok(Built {
        commands: replica.commands,
        origins: replica.origins,
        picks: vec![picks],
        stand_ins: StandIns::Nothing,
        n_left_out: 0,
    })
}
