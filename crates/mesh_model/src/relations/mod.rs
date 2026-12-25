//! Relations between edges and points, and locks.
//!
//! A relation is a promise the model keeps: "these two edges stay parallel", "this point
//! sits in the middle of that edge", "this arc keeps a radius of 25 mm". Relations are
//! *hard*: an edit that would break one is either solved around it (the other points give
//! way) or refused, unless the user asks to break it (then it is removed, and the notice
//! says so). blockMesh never hears about any of this; the export writes plain coordinates
//! and keeps the relations as marked comments for the next time the file is opened.
//!
//! The catalogue follows SolidWorks' sketch relations, in their 3D-sketch flavour where the
//! two differ:
//!
//! | Kind | Elements | Holds when |
//! |---|---|---|
//! | Along X / Y / Z | 1 edge | the edge runs along the axis |
//! | Parallel to a plane | 1 edge | its ends lie level: parallel to the XY, YZ or XZ plane |
//! | In a plane | 1 arc or spline | the whole curve lies flat, parallel to the XY, YZ or XZ plane |
//! | Parallel | 2+ edges | they all point the same way (or exactly the other way) |
//! | Perpendicular | 2 edges | they meet at 90° (they need not touch) |
//! | Collinear | 2+ edges | they all lie on one infinite line |
//! | Equal length | 2+ straight edges | same length |
//! | Equal radius | 2+ arcs | same radius |
//! | Fixed length / radius | 1 edge | the length (straight) or radius (arc) is the value |
//! | Concentric | arcs, or arcs and a point | the circles share their centre (the point is it) |
//! | Coradial | 2+ arcs | they lie on one circle: same centre, radius and plane |
//! | Midpoint | a point and an edge | the point is the middle of the edge (of an arc's curve) |
//! | Coincident | a point and an edge | the point lies on the edge's line, or on an arc's circle |
//! | Symmetric about a plane | 2 points or 2 edges | mirror images about the plane `x = value` (or y, z) |
//! | Symmetric about an edge | 2 points or 2 edges, and an edge | a half turn about the edge's line swaps them |
//! | Tangent | 2 edges sharing a point, one curved | they leave the point along one line |
//! | On a plane | 1+ points and a reference plane | the points lie on the plane ([`Relation::plane`]) |
//! | Distance | 2 points | their distance in space is the value |
//! | Distance along X / Y / Z | 2 points | the second's coordinate less the first's is the value |
//! | Angle | 2 edges | the angle between their directions is the value (radians) |
//! | Length ratio | 2+ straight edges or arcs | each after the first is the value times as long (along its course) |
//! | Fixed area | 1 face | its area is the value (m²) |
//! | Equal area | 2+ faces | each after the first has the first's area |
//! | Area ratio | 2 faces | the second's area is the value times the first's |
//!
//! A face is named by its four corners in [`Relation::points`], in loop order (a collapsed
//! face repeats a corner), four after four for several faces. Its area is the geometric
//! one, the surface blockMesh spans between its edges ([`measure::face_area`]); the sides
//! are free to follow, within the limits of [`AreaLimits`].
//!
//! Tangency reads how each edge leaves the point they share: a straight edge along itself,
//! an arc along its circle, and a spline, poly-line or B-spline towards its nearest interior
//! point (blockMesh's splines start along the line to their first point, the end point
//! reflected). So a tangent whose follower is the spline *pins* that interior point to the
//! line through the shared end along the partner's direction; how far along stays free.
//! (Pick the partner first and the spline second for that; picked the other way round,
//! the spline is the reference and the partner turns to meet it.) The pin is whichever point is
//! nearest the shared end, so inserting a point before it makes the new one the pinned one,
//! and deleting it hands the pin to its neighbour, projected in the same step. An edge that
//! falls back to straight loses its tangent (removed and named, never replaced).
//!
//! Symmetry about an edge is the 3D reading of SolidWorks' mirror line: the two points are
//! a half turn apart about the line (their middle lies on it, the line between them crosses
//! it at right angles), which in a flat sketch is exactly the mirror image. Two symmetric
//! edges pair their ends whichever way round fits better, and two arcs also their middles.
//!
//! The direction relations (along an axis, parallel to a plane, parallel, perpendicular,
//! collinear) look at an edge's *chord*, the straight line through its two ends. On a
//! straight edge that is the edge; on a curved one it is the line its ends span, so making
//! an edge curved keeps its direction relations instead of quietly dropping them. Lengths
//! are for straight edges and radii for arcs: a relation whose edge changes kind so that it
//! no longer fits (an arc of "equal radius" made straight) is removed with a notice.
//!
//! Locks pin elements down ([`LockAxes`]): a point keeps chosen coordinates; an edge, face or
//! block also keeps the directions of its edges as seen along chosen axes (it does not turn
//! about them). Locked coordinates are fixed inputs to the solver and the transform tools
//! leave them alone.
//!
//! # Who moves: reference and followers
//!
//! A relation has a direction. Its elements are kept in the order they were picked; the
//! first [`RelationKind::reference_count`] of them are its *reference*, which stays, the
//! rest are its *followers*, which move to meet it. The relations to the world (along an
//! axis, parallel to a plane, a fixed length or radius) have the world as their reference:
//! every element follows. Symmetry about an edge has two: the mirror and the first of the
//! mirrored pair. [`Relation::swapped`] turns the roles round (the window's Swap, and the
//! add command when the follower cannot move).
//!
//! That gives the rules a person can follow (`editing::relations` carries them out):
//!
//! - The world, locks and anchored points are the ground: no relation moves them.
//! - Adding a relation moves its followers, never its reference.
//! - Moving a reference moves its followers, and theirs after them; moving a follower moves
//!   it only as far as its relations leave it free. Nothing upstream ever moves.
//! - Inside a follower the smallest part moves first: its arc point or spline pin, then a
//!   loose point, then one end (the hinge stays), then both ends.
//!
//! So a point nothing follows from stays exactly where it is, bit for bit: there is no
//! "a little" in who moves.
//!
//! Everything a relation measures is in [`measure`]; the solver that moves points until
//! the relations hold is [`solve`]. Both work in metres, like the model.

pub mod freedom;
pub mod measure;
pub mod solve;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ids::{BlockId, FaceId, LineId, VertexId};
use crate::model::BlockMeshModel;
use crate::vector::Axis;
use text_src::{Message, ReportId, labels, report};

/// The largest residual (a share of the model's size, or the sine of an angle) at which a
/// relation still counts as met. Generous on purpose: a dictionary written with few
/// significant digits rounds the coordinates, and a relation should survive the trip.
pub const MET_TOLERANCE: f64 = 1e-6;

/// The kinds of relation. The ones with a [`Relation::value`] say so in
/// [`RelationKind::has_value`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RelationKind {
    /// One edge runs along a world axis.
    AlongAxis(Axis),
    /// One edge lies parallel to the world plane perpendicular to this axis (`Z`: the XY
    /// plane): its two ends share their coordinate along the axis; a curve's handles stay
    /// free.
    ParallelToPlane(Axis),
    /// One curved edge (arc or spline) lies flat in a plane parallel to the world plane
    /// perpendicular to this axis: its ends and every handle (arc point, spline points)
    /// share their coordinate along the axis.
    InPlane(Axis),
    /// Two or more edges point the same way.
    Parallel,
    /// Two edges are at right angles.
    Perpendicular,
    /// Two or more edges lie on one infinite line.
    Collinear,
    /// Two or more straight edges have the same length.
    EqualLength,
    /// Two or more arcs have the same radius.
    EqualRadius,
    /// One straight edge has the length [`Relation::value`] (metres).
    FixedLength,
    /// One arc has the radius [`Relation::value`] (metres).
    FixedRadius,
    /// Arcs share their centre; with a point, the point is that centre.
    Concentric,
    /// Two or more arcs lie on one circle.
    Coradial,
    /// A point is the middle of an edge (of a straight edge or an arc).
    Midpoint,
    /// A point lies on an edge's line, or on an arc's circle.
    Coincident,
    /// Two points or two edges are mirror images about the plane perpendicular to the axis
    /// at the coordinate [`Relation::value`] (metres): `X` and `0.5` is the plane `x = 0.5`.
    SymmetricAboutPlane(Axis),
    /// Two points or two edges are mirror images about the first edge's line.
    SymmetricAboutEdge,
    /// Two edges sharing a point leave it along one line (at least one is curved).
    Tangent,
    /// Two points are [`Relation::value`] metres apart (a dimension).
    Distance,
    /// The second point's coordinate along the axis less the first's is [`Relation::value`]
    /// metres (a dimension; it has a sign).
    DistanceAlong(Axis),
    /// The directions of two edges make the angle [`Relation::value`] (radians, 0 to π; a
    /// dimension).
    Angle,
    /// One or more points lie on the reference plane named in [`Relation::plane`]; the plane
    /// is ground: the points follow it, it never moves for them.
    OnPlane,
    /// Every edge after the first (straight or arcs) is [`Relation::value`] times as long as
    /// the first, measured along its course.
    LengthRatio,
    /// One face has the area [`Relation::value`] (square metres).
    FixedArea,
    /// Every face after the first has the first's area.
    EqualArea,
    /// The second face's area is [`Relation::value`] times the first's.
    AreaRatio,
}

/// What a relation's value measures, which sets how it is shown and scaled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueUnit {
    /// A length or coordinate, in metres; scaled by the dictionary's unit.
    Length,
    /// An angle, in radians; shown in degrees, never scaled.
    Angle,
    /// An area, in square metres; scaled by the dictionary's unit squared.
    Area,
    /// A plain number, a ratio; never scaled.
    Ratio,
}

impl ValueUnit {
    /// How many times a value in it is divided by the dictionary's metres per unit to be
    /// written in the dictionary's units: 1 for a length, 2 for an area, 0 otherwise.
    pub fn length_power(self) -> i32 {
        match self {
            ValueUnit::Length => 1,
            ValueUnit::Area => 2,
            ValueUnit::Angle | ValueUnit::Ratio => 0,
        }
    }

    /// `value` (metres, square metres, radians or a ratio) as a person reads it in a unit of
    /// `metres_per_unit`: lengths and areas in that unit, angles in degrees.
    pub fn shown(self, value: f64, metres_per_unit: f64) -> f64 {
        match self {
            ValueUnit::Angle => value.to_degrees(),
            unit => value / metres_per_unit.powi(unit.length_power()),
        }
    }

    /// The value a person gave as `shown` in a unit of `metres_per_unit`, back in metres,
    /// square metres, radians or as the ratio ([`Self::shown`] the other way).
    pub fn from_shown(self, shown: f64, metres_per_unit: f64) -> f64 {
        match self {
            ValueUnit::Angle => shown.to_radians(),
            unit => shown * metres_per_unit.powi(unit.length_power()),
        }
    }
}

/// How far a face may be reshaped to keep its area: beyond these, an edit is refused rather
/// than squash the face (the user's preferences; [`Self::default`] are the defaults).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AreaLimits {
    /// The largest aspect ratio ([`measure::face_shape`]).
    pub max_aspect_ratio: f64,
    /// The smallest corner angle, in degrees.
    pub min_corner_angle_deg: f64,
}

impl Default for AreaLimits {
    fn default() -> Self {
        Self {
            max_aspect_ratio: 100.0,
            min_corner_angle_deg: 10.0,
        }
    }
}

impl RelationKind {
    /// Every kind, in the order the menus list them.
    pub const ALL: [RelationKind; 34] = [
        RelationKind::AlongAxis(Axis::X),
        RelationKind::AlongAxis(Axis::Y),
        RelationKind::AlongAxis(Axis::Z),
        RelationKind::ParallelToPlane(Axis::Z),
        RelationKind::ParallelToPlane(Axis::X),
        RelationKind::ParallelToPlane(Axis::Y),
        RelationKind::InPlane(Axis::Z),
        RelationKind::InPlane(Axis::X),
        RelationKind::InPlane(Axis::Y),
        RelationKind::Parallel,
        RelationKind::Perpendicular,
        RelationKind::Collinear,
        RelationKind::EqualLength,
        RelationKind::EqualRadius,
        RelationKind::FixedLength,
        RelationKind::FixedRadius,
        RelationKind::Concentric,
        RelationKind::Coradial,
        RelationKind::Midpoint,
        RelationKind::Coincident,
        RelationKind::SymmetricAboutPlane(Axis::X),
        RelationKind::SymmetricAboutPlane(Axis::Y),
        RelationKind::SymmetricAboutPlane(Axis::Z),
        RelationKind::SymmetricAboutEdge,
        RelationKind::Tangent,
        RelationKind::Distance,
        RelationKind::DistanceAlong(Axis::X),
        RelationKind::DistanceAlong(Axis::Y),
        RelationKind::DistanceAlong(Axis::Z),
        RelationKind::Angle,
        RelationKind::LengthRatio,
        RelationKind::FixedArea,
        RelationKind::EqualArea,
        RelationKind::AreaRatio,
    ];

    /// The name shown, such as "Along X" or "Parallel to the XY plane".
    pub fn label(self) -> String {
        match self {
            RelationKind::AlongAxis(axis) => Message::new(text_src::labels::relations::ALONG)
                .with("axis", axis.label())
                .resolve(),
            RelationKind::ParallelToPlane(axis) => {
                Message::new(text_src::labels::relations::PARALLEL_TO)
                    .with("plane", axis.plane_label())
                    .resolve()
            }
            RelationKind::InPlane(axis) => Message::new(text_src::labels::relations::IN_PLANE)
                .with("plane", axis.plane_label())
                .resolve(),
            RelationKind::Parallel => text_src::label(labels::relations::PARALLEL).to_string(),
            RelationKind::Perpendicular => {
                text_src::label(labels::relations::PERPENDICULAR).to_string()
            }
            RelationKind::Collinear => text_src::label(labels::relations::COLLINEAR).to_string(),
            RelationKind::EqualLength => {
                text_src::label(labels::relations::EQUAL_LENGTH).to_string()
            }
            RelationKind::EqualRadius => {
                text_src::label(labels::relations::EQUAL_RADIUS).to_string()
            }
            RelationKind::FixedLength => {
                text_src::label(labels::relations::FIXED_LENGTH).to_string()
            }
            RelationKind::FixedRadius => {
                text_src::label(labels::relations::FIXED_RADIUS).to_string()
            }
            RelationKind::Concentric => text_src::label(labels::relations::CONCENTRIC).to_string(),
            RelationKind::Coradial => text_src::label(labels::relations::CORADIAL).to_string(),
            RelationKind::Midpoint => text_src::label(labels::relations::MIDPOINT).to_string(),
            RelationKind::Coincident => text_src::label(labels::relations::COINCIDENT).to_string(),
            RelationKind::SymmetricAboutPlane(axis) => {
                Message::new(text_src::labels::relations::SYMMETRIC_ABOUT)
                    .with("plane", axis.plane_label())
                    .resolve()
            }
            RelationKind::SymmetricAboutEdge => {
                text_src::label(labels::relations::SYMMETRIC_ABOUT_EDGE).to_string()
            }
            RelationKind::Tangent => text_src::label(labels::relations::TANGENT).to_string(),
            RelationKind::OnPlane => text_src::label(labels::relations::ON_PLANE).to_string(),
            RelationKind::Distance => text_src::label(labels::relations::DISTANCE).to_string(),
            RelationKind::DistanceAlong(axis) => {
                Message::new(text_src::labels::relations::DISTANCE_ALONG)
                    .with("axis", axis.label())
                    .resolve()
            }
            RelationKind::Angle => text_src::label(labels::relations::ANGLE).to_string(),
            RelationKind::LengthRatio => {
                text_src::label(labels::relations::LENGTH_RATIO).to_string()
            }
            RelationKind::FixedArea => text_src::label(labels::relations::FIXED_AREA).to_string(),
            RelationKind::EqualArea => text_src::label(labels::relations::EQUAL_AREA).to_string(),
            RelationKind::AreaRatio => text_src::label(labels::relations::AREA_RATIO).to_string(),
        }
    }

    /// The word that names the kind in a dictionary comment, such as `along-x` or
    /// `symmetric-about-yz`: lower case, hyphenated, and never containing a space, so a
    /// comment line splits cleanly.
    pub fn word(self) -> String {
        let plane = |axis: Axis| match axis {
            Axis::X => "yz",
            Axis::Y => "xz",
            Axis::Z => "xy",
        };
        match self {
            RelationKind::AlongAxis(axis) => format!("along-{}", axis.label().to_lowercase()),
            RelationKind::ParallelToPlane(axis) => format!("parallel-to-{}", plane(axis)),
            RelationKind::InPlane(axis) => format!("in-{}", plane(axis)),
            RelationKind::Parallel => "parallel".to_string(),
            RelationKind::Perpendicular => "perpendicular".to_string(),
            RelationKind::Collinear => "collinear".to_string(),
            RelationKind::EqualLength => "equal-length".to_string(),
            RelationKind::EqualRadius => "equal-radius".to_string(),
            RelationKind::FixedLength => "fixed-length".to_string(),
            RelationKind::FixedRadius => "fixed-radius".to_string(),
            RelationKind::Concentric => "concentric".to_string(),
            RelationKind::Coradial => "coradial".to_string(),
            RelationKind::Midpoint => "midpoint".to_string(),
            RelationKind::Coincident => "coincident".to_string(),
            RelationKind::SymmetricAboutPlane(axis) => format!("symmetric-about-{}", plane(axis)),
            RelationKind::SymmetricAboutEdge => "symmetric-about-edge".to_string(),
            RelationKind::Tangent => "tangent".to_string(),
            RelationKind::OnPlane => "on-plane".to_string(),
            RelationKind::Distance => "distance".to_string(),
            RelationKind::DistanceAlong(axis) => {
                format!("distance-{}", axis.label().to_lowercase())
            }
            RelationKind::Angle => "angle".to_string(),
            RelationKind::LengthRatio => "length-ratio".to_string(),
            RelationKind::FixedArea => "fixed-area".to_string(),
            RelationKind::EqualArea => "equal-area".to_string(),
            RelationKind::AreaRatio => "area-ratio".to_string(),
        }
    }

    /// The kind a comment word names; `None` for a word no kind uses. On a plane is not in
    /// [`Self::ALL`] (the Relations dialog's list: it takes a reference plane, which Mesh >
    /// Lock to plane gives it), but is read all the same.
    pub fn from_word(word: &str) -> Option<RelationKind> {
        RelationKind::ALL
            .into_iter()
            .chain([RelationKind::OnPlane])
            .find(|kind| kind.word() == word)
    }

    /// What it takes (report::relations::TAKES_ARCS), for menus and notices.
    pub fn takes(self) -> Message<ReportId> {
        Message::new(match self {
            RelationKind::AlongAxis(_) | RelationKind::ParallelToPlane(_) => {
                report::relations::TAKES_ONE_EDGE
            }
            RelationKind::InPlane(_) => report::relations::TAKES_ONE_CURVE,
            RelationKind::Parallel | RelationKind::Collinear => report::relations::TAKES_EDGES,
            RelationKind::Perpendicular => report::relations::TAKES_TWO_EDGES,
            RelationKind::EqualLength => report::relations::TAKES_STRAIGHT_EDGES,
            RelationKind::EqualRadius => report::relations::TAKES_ARCS,
            RelationKind::FixedLength => report::relations::TAKES_ONE_STRAIGHT_EDGE,
            RelationKind::FixedRadius => report::relations::TAKES_ONE_ARC,
            RelationKind::Concentric => report::relations::TAKES_ARCS_OR_POINT,
            RelationKind::Coradial => report::relations::TAKES_ARCS,
            RelationKind::Midpoint | RelationKind::Coincident => {
                report::relations::TAKES_POINT_AND_EDGE
            }
            RelationKind::SymmetricAboutPlane(_) => report::relations::TAKES_POINTS_OR_EDGES,
            RelationKind::SymmetricAboutEdge => report::relations::TAKES_MIRROR_ABOUT_EDGE,
            RelationKind::Tangent => report::relations::TAKES_TANGENT_EDGES,
            RelationKind::OnPlane => report::relations::TAKES_POINTS_AND_PLANE,
            RelationKind::Distance | RelationKind::DistanceAlong(_) => {
                report::relations::TAKES_TWO_POINTS
            }
            RelationKind::Angle => report::relations::TAKES_TWO_EDGES,
            RelationKind::LengthRatio => report::relations::TAKES_STRAIGHT_EDGES_OR_ARCS,
            RelationKind::FixedArea => report::relations::TAKES_ONE_FACE,
            RelationKind::EqualArea => report::relations::TAKES_FACES,
            RelationKind::AreaRatio => report::relations::TAKES_TWO_FACES,
        })
    }

    /// True for the kinds with a number: the fixed length or radius, the mirror plane's
    /// place.
    pub fn has_value(self) -> bool {
        matches!(
            self,
            RelationKind::FixedLength
                | RelationKind::FixedRadius
                | RelationKind::SymmetricAboutPlane(_)
                | RelationKind::Distance
                | RelationKind::DistanceAlong(_)
                | RelationKind::Angle
                | RelationKind::LengthRatio
                | RelationKind::FixedArea
                | RelationKind::AreaRatio
        )
    }

    /// What the value measures (a length for the kinds without one).
    pub fn value_unit(self) -> ValueUnit {
        match self {
            RelationKind::Angle => ValueUnit::Angle,
            RelationKind::FixedArea => ValueUnit::Area,
            RelationKind::LengthRatio | RelationKind::AreaRatio => ValueUnit::Ratio,
            _ => ValueUnit::Length,
        }
    }

    /// True for the kinds that name faces, four corners after four in the points.
    pub fn takes_faces(self) -> bool {
        matches!(
            self,
            RelationKind::FixedArea | RelationKind::EqualArea | RelationKind::AreaRatio
        )
    }

    /// How many of a relation's first elements are its reference (they stay): none for
    /// the relations to the world (along an axis, parallel to a plane, a fixed length or
    /// radius: every element follows), two for symmetry about an edge (the mirror and the
    /// first of the pair), one for the rest.
    pub fn reference_count(self) -> usize {
        match self {
            RelationKind::AlongAxis(_)
            | RelationKind::ParallelToPlane(_)
            | RelationKind::InPlane(_)
            | RelationKind::FixedLength
            | RelationKind::FixedRadius
            | RelationKind::FixedArea
            | RelationKind::OnPlane => 0,
            RelationKind::SymmetricAboutEdge => 2,
            // The first face: its four corners.
            RelationKind::EqualArea | RelationKind::AreaRatio => 4,
            _ => 1,
        }
    }

    /// True for the kinds that look at the curve of an edge (its circle, its middle), not
    /// only at its two ends: their arcs' points take part in a solve.
    pub fn uses_shapes(self) -> bool {
        matches!(
            self,
            RelationKind::InPlane(_)
                | RelationKind::EqualRadius
                | RelationKind::FixedRadius
                | RelationKind::Concentric
                | RelationKind::Coradial
                | RelationKind::Midpoint
                | RelationKind::Coincident
                | RelationKind::SymmetricAboutPlane(_)
                | RelationKind::SymmetricAboutEdge
                | RelationKind::Tangent
                | RelationKind::LengthRatio
        )
    }
}

/// One element of a relation: a point or an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RelatedElement {
    /// A point.
    Point(VertexId),
    /// An edge, by line.
    Edge(LineId),
}

/// A relation between edges and points.
///
/// Which elements a kind takes is in the module's table. The elements are in pick order
/// ([`Relation::elements`]): the edges in their list and the points in theirs, the points
/// first when [`Relation::points_first`] says so; the first ones are the reference, the
/// others follow (see the module documentation). Symmetry about an edge always lists its
/// mirror first. [`measure::fit_problem`] says whether a relation makes sense for the model
/// as it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Relation {
    /// What it keeps.
    pub kind: RelationKind,
    /// The edges, by line.
    pub edges: Vec<LineId>,
    /// The points.
    pub points: Vec<VertexId>,
    /// The number of a kind that has one ([`RelationKind::has_value`]), in metres; 0
    /// otherwise.
    #[serde(default)]
    pub value: f64,
    /// True if the points come before the edges in the relation's order (a point was
    /// picked first, so a point is the reference). Only meaningful with both points and
    /// edges; false otherwise, so that equal relations compare equal.
    #[serde(default)]
    pub points_first: bool,
    /// True to take the other of the two ways a kind can hold ([`Self::can_flip`]):
    /// a tangent whose edges leave the shared point the same way (a cusp) instead of
    /// carrying on smoothly through it; two symmetric edges paired start to end instead of
    /// start to start.
    #[serde(default)]
    pub is_flipped: bool,
    /// The reference plane an [`RelationKind::OnPlane`] relation keeps its points on, by
    /// name; `None` for every other kind.
    #[serde(default)]
    pub plane: Option<String>,
    /// The expression a dimension's value comes from (dictionary units, degrees for an
    /// angle), if it is given by the variables; `None` for a plain number.
    #[serde(default)]
    pub expression: Option<String>,
    /// How far a face may be reshaped for a relation of areas, if it has limits of its own;
    /// `None`: those of the edit.
    #[serde(default)]
    pub limits: Option<AreaLimits>,
}

impl Relation {
    /// A relation of `kind` between `edges` and `points`, without a value.
    pub fn new(kind: RelationKind, edges: Vec<LineId>, points: Vec<VertexId>) -> Self {
        Self {
            kind,
            edges,
            points,
            value: 0.0,
            points_first: false,
            is_flipped: false,
            plane: None,
            expression: None,
            limits: None,
        }
    }

    /// Keeps `points` on the reference plane `plane`.
    pub fn on_plane(plane: impl Into<String>, points: Vec<VertexId>) -> Self {
        Self {
            plane: Some(plane.into()),
            ..Self::new(RelationKind::OnPlane, Vec::new(), points)
        }
    }

    /// True if the relation can hold two ways that look alike to a solver, so the user
    /// picks one with [`Self::flipped`]: a tangent, and a symmetry of two edges.
    pub fn can_flip(&self) -> bool {
        match self.kind {
            RelationKind::Tangent => true,
            RelationKind::SymmetricAboutPlane(_) | RelationKind::SymmetricAboutEdge => {
                self.points.is_empty()
            }
            _ => false,
        }
    }

    /// The same relation held the other way ([`Self::is_flipped`] turned), if it can be.
    pub fn flipped(&self) -> Option<Relation> {
        self.can_flip().then(|| Relation {
            is_flipped: !self.is_flipped,
            ..self.clone()
        })
    }

    /// The same relation with the points before the edges (a point is the reference), if it
    /// has both; the mirror of a symmetry about an edge stays first whatever is asked.
    pub fn with_points_first(mut self, points_first: bool) -> Self {
        self.points_first = points_first
            && !self.points.is_empty()
            && !self.edges.is_empty()
            && self.kind != RelationKind::SymmetricAboutEdge;
        self
    }

    /// Its elements in order: the first [`RelationKind::reference_count`] are the reference.
    pub fn elements(&self) -> Vec<RelatedElement> {
        let points = self.points.iter().map(|p| RelatedElement::Point(*p));
        let edges = self.edges.iter().map(|e| RelatedElement::Edge(*e));
        if self.points_first {
            points.chain(edges).collect()
        } else {
            edges.chain(points).collect()
        }
    }

    /// The elements that stay (none for a relation to the world).
    pub fn references(&self) -> Vec<RelatedElement> {
        let mut elements = self.elements();
        elements.truncate(self.kind.reference_count());
        elements
    }

    /// The elements that move to meet it.
    pub fn followers(&self) -> Vec<RelatedElement> {
        let elements = self.elements();
        elements[self.kind.reference_count().min(elements.len())..].to_vec()
    }

    /// The same relation with the roles turned round: its first follower becomes the
    /// (last) reference and that reference follows. `None` for a relation to the world,
    /// which has nothing to swap with.
    pub fn swapped(&self) -> Option<Relation> {
        let n_references = self.kind.reference_count();
        // A ratio turns round with its roles: one over it. With more followers it could not
        // say one value for them all.
        let is_ratio = matches!(
            self.kind,
            RelationKind::LengthRatio | RelationKind::AreaRatio
        );
        if is_ratio && self.elements().len() != 2 * n_references.max(1) {
            return None;
        }
        let value = if is_ratio && self.value != 0.0 {
            1.0 / self.value
        } else {
            self.value
        };
        // Faces swap whole: the first face for the second.
        if self.kind.takes_faces() {
            if n_references == 0 || self.points.len() < 2 * n_references {
                return None;
            }
            let mut points = self.points.clone();
            points[..2 * n_references].rotate_left(n_references);
            return Some(Relation {
                points,
                value,
                expression: None,
                ..self.clone()
            });
        }
        let mut order = self.elements();
        if n_references == 0 || order.len() <= n_references {
            return None;
        }
        order.swap(n_references - 1, n_references);
        // Points and edges stay in one block each: the kind of the new first element leads.
        let leads_with_point = matches!(order[0], RelatedElement::Point(_));
        let mut swapped = Relation {
            edges: Vec::new(),
            points: Vec::new(),
            points_first: false,
            value,
            expression: if is_ratio {
                None
            } else {
                self.expression.clone()
            },
            ..self.clone()
        };
        for element in order {
            match element {
                RelatedElement::Point(p) => swapped.points.push(p),
                RelatedElement::Edge(e) => swapped.edges.push(e),
            }
        }
        Some(swapped.with_points_first(leads_with_point))
    }

    /// The same relation with the number `value` (metres).
    pub fn with_value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// True if it names `point`, itself or as an end of one of its edges.
    pub fn touches_point(&self, model: &BlockMeshModel, point: VertexId) -> bool {
        self.points.contains(&point) || self.touches_point_through_edges(model, point)
    }

    /// True if `point` is an end of one of its edges.
    pub fn touches_point_through_edges(&self, model: &BlockMeshModel, point: VertexId) -> bool {
        self.edges.iter().any(|id| {
            model
                .line(*id)
                .is_some_and(|line| line.start == point || line.end == point)
        })
    }

    /// The elements with their roles, as the user sees them: `(v0 v1) -> (v3 v2)` (the
    /// reference, an arrow, the followers; the arrow is ASCII because the interface font
    /// has no `→`); a relation to the world just lists its elements.
    pub fn roles_text(&self, model: &BlockMeshModel) -> String {
        if self.kind.takes_faces() {
            let faces = self.faces_texts();
            return match self.kind.reference_count() {
                0 => faces.join(", "),
                _ => format!("{} -> {}", faces[0], faces[1..].join(", ")),
            };
        }
        let join = |elements: Vec<RelatedElement>| {
            elements
                .into_iter()
                .map(|element| element_text(element, model))
                .collect::<Vec<_>>()
                .join(", ")
        };
        if self.kind.reference_count() == 0 {
            return self.elements_text(model);
        }
        format!("{} -> {}", join(self.references()), join(self.followers()))
    }

    /// The handles it reads, by line and handle index, whatever their role: the arc point
    /// of each arc of a kind that reads shapes, for a tangent the pin of each spline (its
    /// interior point next to the shared end, [`crate::end_handle`]), and for a curve in a
    /// plane every handle of it.
    pub fn read_handles(&self, model: &BlockMeshModel) -> Vec<(LineId, usize)> {
        use measure::{Positions, ShapeClass, shared_point};
        if !self.kind.uses_shapes() {
            return Vec::new();
        }
        if let RelationKind::InPlane(_) = self.kind {
            return self
                .edges
                .iter()
                .filter_map(|id| Some((*id, model.edge(*id)?)))
                .flat_map(|(id, (start, end, shape))| {
                    let count = crate::curve::handle_points(start, end, &shape).len();
                    (0..count).map(move |index| (id, index))
                })
                .collect();
        }
        let shared = match self.edges[..] {
            [one, other] if self.kind == RelationKind::Tangent => shared_point(model, one, other),
            _ => None,
        };
        self.edges
            .iter()
            .filter_map(|id| {
                let line = model.line(*id)?;
                let index = match ShapeClass::of(&line.shape) {
                    ShapeClass::Arc => 0,
                    ShapeClass::OtherCurve => {
                        crate::end_handle(&line.shape, line.start == shared?)?
                    }
                    ShapeClass::Straight => return None,
                };
                Some((*id, index))
            })
            .collect()
    }

    /// The elements as the user sees them, in order: points by id, edges by their ends,
    /// such as `(v0 v1), (v3 v2)` or `(v0 v1), v5`. Missing elements show as `?`.
    pub fn elements_text(&self, model: &BlockMeshModel) -> String {
        if self.kind.takes_faces() {
            return self.faces_texts().join(", ");
        }
        self.elements()
            .iter()
            .map(|element| element_text(*element, model))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl Relation {
    /// Each face of an area relation by its corners, `(v0 v1 v2 v3)`.
    fn faces_texts(&self) -> Vec<String> {
        self.points.chunks(4).map(crate::ids::point_list).collect()
    }
}

/// One related element as the user sees it: `v5`, or an edge by its ends `(v0 v1)`.
pub fn element_text(element: RelatedElement, model: &BlockMeshModel) -> String {
    match element {
        RelatedElement::Point(p) => p.to_string(),
        RelatedElement::Edge(id) => match model.line(id) {
            Some(line) => crate::ids::point_list(&[line.start, line.end]),
            None => "(?)".to_string(),
        },
    }
}

/// What a lock keeps: coordinates of the element's points, and directions of its edges.
///
/// Translation along an axis is locked point by point: every point of the element keeps
/// that coordinate (a 2D mesh's points stay on their planes, a locked block stays where it
/// is). Rotation about an axis (edges, faces and blocks) keeps the directions of the
/// element's edges as seen along that axis: the element may still move and stretch, but it
/// does not turn about it. A lock with every box ticked is "locked in place".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockAxes {
    /// The coordinates its points keep, per axis (x, y, z).
    pub translation: [bool; 3],
    /// The axes it does not turn about (x, y, z); points cannot turn, so theirs are off.
    pub rotation: [bool; 3],
}

impl LockAxes {
    /// Locked in place: nothing moves and nothing turns.
    pub const IN_PLACE: LockAxes = LockAxes {
        translation: [true; 3],
        rotation: [true; 3],
    };

    /// The lock as `element` can have it: a point keeps coordinates only, since it has no
    /// direction to turn.
    pub fn fitted_to(mut self, element: LockedElement) -> LockAxes {
        if !element.can_turn() {
            self.rotation = [false; 3];
        }
        self
    }

    /// True if nothing is locked (such a lock is not kept).
    pub fn is_free(&self) -> bool {
        !self.translation.iter().chain(&self.rotation).any(|b| *b)
    }

    /// True if every coordinate is locked (then the rotation boxes do not matter: points
    /// that cannot move cannot turn either).
    pub fn is_in_place(&self) -> bool {
        self.translation.iter().all(|b| *b)
    }

    /// The axes as a short text for the window's list, such as `x y` or `x y z, no turns z`
    /// (it keeps x, y and z and does not turn about z).
    pub fn text(&self) -> String {
        let named = |flags: &[bool; 3]| -> Vec<&'static str> {
            Axis::ALL
                .iter()
                .filter(|axis| flags[axis.index()])
                .map(|axis| match axis {
                    Axis::X => "x",
                    Axis::Y => "y",
                    Axis::Z => "z",
                })
                .collect()
        };
        let moves = named(&self.translation);
        let turns = named(&self.rotation);
        match (moves.is_empty(), turns.is_empty()) {
            (_, true) => moves.join(" "),
            (true, false) => format!("no turns {}", turns.join(" ")),
            (false, false) => format!("{}, no turns {}", moves.join(" "), turns.join(" ")),
        }
    }
}

/// An element a lock pins down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LockedElement {
    /// A point.
    Point(VertexId),
    /// An edge.
    Edge(LineId),
    /// A face.
    Face(FaceId),
    /// A block.
    Block(BlockId),
}

impl LockedElement {
    /// True for the elements that can turn (all but points).
    pub fn can_turn(self) -> bool {
        !matches!(self, LockedElement::Point(_))
    }

    /// The element's points, each once.
    pub fn points(self, model: &BlockMeshModel) -> Vec<VertexId> {
        let mut points: Vec<VertexId> = match self {
            LockedElement::Point(id) => vec![id],
            LockedElement::Edge(id) => model
                .line(id)
                .map(|line| vec![line.start, line.end])
                .unwrap_or_default(),
            LockedElement::Face(id) => model
                .face(id)
                .map(|face| face.vertices.clone())
                .unwrap_or_default(),
            LockedElement::Block(id) => model
                .block(id)
                .map(|block| block.vertices.to_vec())
                .unwrap_or_default(),
        };
        points.sort();
        points.dedup();
        points
    }

    /// The edges whose directions a rotation lock keeps, as pairs of points: the edge
    /// itself, a face's sides, a block's twelve edges (collapsed ones left out).
    pub fn edge_ends(self, model: &BlockMeshModel) -> Vec<(VertexId, VertexId)> {
        let mut ends = match self {
            LockedElement::Point(_) => Vec::new(),
            LockedElement::Edge(id) => model
                .line(id)
                .map(|line| vec![(line.start, line.end)])
                .unwrap_or_default(),
            LockedElement::Face(id) => model
                .face(id)
                .map(|face| {
                    let n = face.vertices.len();
                    (0..n)
                        .map(|i| (face.vertices[i], face.vertices[(i + 1) % n]))
                        .collect()
                })
                .unwrap_or_default(),
            LockedElement::Block(id) => model
                .block(id)
                .map(|block| {
                    crate::HEX_EDGE_CORNERS
                        .iter()
                        .map(|[i, j]| (block.vertices[*i], block.vertices[*j]))
                        .collect()
                })
                .unwrap_or_default(),
        };
        ends.retain(|(a, b)| a != b);
        ends.sort();
        ends.dedup();
        ends
    }

    /// True if the element exists in `model`.
    pub fn exists(self, model: &BlockMeshModel) -> bool {
        match self {
            LockedElement::Point(id) => model.vertex(id).is_some(),
            LockedElement::Edge(id) => model.line(id).is_some(),
            LockedElement::Face(id) => model.face(id).is_some(),
            LockedElement::Block(id) => model.block(id).is_some(),
        }
    }
}

/// Every locked coordinate of the model: per point, which of x, y, z it keeps (all its
/// elements' translation locks together).
pub fn locked_coordinates(
    model: &BlockMeshModel,
    locks: &BTreeMap<LockedElement, LockAxes>,
) -> BTreeMap<VertexId, [bool; 3]> {
    let mut locked: BTreeMap<VertexId, [bool; 3]> = BTreeMap::new();
    for (element, axes) in locks {
        if !axes.translation.iter().any(|b| *b) {
            continue;
        }
        for point in element.points(model) {
            let flags = locked.entry(point).or_default();
            for (flag, is_locked) in flags.iter_mut().zip(axes.translation) {
                *flag |= is_locked;
            }
        }
    }
    locked
}

/// What no relation may move: the locked coordinates of [`locked_coordinates`] and every
/// coordinate of each anchored point.
pub fn pinned_coordinates(
    model: &BlockMeshModel,
    locks: &BTreeMap<LockedElement, LockAxes>,
) -> BTreeMap<VertexId, [bool; 3]> {
    let mut pinned = locked_coordinates(model, locks);
    for (id, _) in model.iter_anchored() {
        pinned.insert(id, [true; 3]);
    }
    pinned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_elements_stay_and_swapping_turns_the_roles_round() {
        let (a, b, c) = (LineId(1), LineId(2), LineId(3));
        let p = VertexId(7);
        let parallel = Relation::new(RelationKind::Parallel, vec![a, b, c], vec![]);
        assert_eq!(parallel.references(), vec![RelatedElement::Edge(a)]);
        assert_eq!(
            parallel.swapped().unwrap().edges,
            vec![b, a, c],
            "the first follower stays now"
        );
        let along = Relation::new(RelationKind::AlongAxis(Axis::X), vec![a], vec![]);
        assert!(along.references().is_empty(), "the world is its reference");
        assert_eq!(along.swapped(), None);
        let midpoint = Relation::new(RelationKind::Midpoint, vec![a], vec![p]);
        assert_eq!(midpoint.followers(), vec![RelatedElement::Point(p)]);
        let turned = midpoint.swapped().unwrap();
        assert!(turned.points_first);
        assert_eq!(turned.followers(), vec![RelatedElement::Edge(a)]);
        assert_eq!(turned.swapped().unwrap(), midpoint, "twice is no change");
        let mirror = Relation::new(RelationKind::SymmetricAboutEdge, vec![a, b, c], vec![]);
        assert_eq!(mirror.followers(), vec![RelatedElement::Edge(c)]);
        assert_eq!(
            mirror.swapped().unwrap().edges,
            vec![a, c, b],
            "the mirror stays"
        );
        assert!(
            !Relation::new(RelationKind::Parallel, vec![a], vec![])
                .with_points_first(true)
                .points_first,
            "no points, nothing to put first"
        );
    }

    #[test]
    fn every_kind_has_its_own_word_and_reads_back() {
        for kind in RelationKind::ALL {
            let word = kind.word();
            assert!(!word.contains(' '), "{word}");
            assert_eq!(RelationKind::from_word(&word), Some(kind), "{word}");
        }
        assert_eq!(
            RelationKind::from_word("pierce"),
            None,
            "left out on purpose"
        );
        assert_eq!(
            RelationKind::ParallelToPlane(Axis::Z).label(),
            "Parallel to the XY plane"
        );
    }

    #[test]
    fn lock_texts_say_what_is_kept() {
        assert_eq!(LockAxes::IN_PLACE.text(), "x y z, no turns x y z");
        let turning = LockAxes {
            translation: [false; 3],
            rotation: [false, false, true],
        };
        assert_eq!(turning.text(), "no turns z");
        assert!(!turning.is_free() && !turning.is_in_place());
        assert!(LockAxes::default().is_free());
    }
}
