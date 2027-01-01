//! The kinds of relations and what each takes and measures.

use crate::vector::Axis;
use serde::{Deserialize, Serialize};
use text_src::{Message, ReportId, labels, report};

/// The kinds of relation. The ones with a [`Relation::value`](super::Relation::value) say so in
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
    /// One straight edge has the length [`Relation::value`](super::Relation::value) (metres).
    FixedLength,
    /// One arc has the radius [`Relation::value`](super::Relation::value) (metres).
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
    /// at the coordinate [`Relation::value`](super::Relation::value) (metres): `X` and `0.5` is the plane `x = 0.5`.
    SymmetricAboutPlane(Axis),
    /// Two points or two edges are mirror images about the first edge's line.
    SymmetricAboutEdge,
    /// Two edges sharing a point leave it along one line (at least one is curved).
    Tangent,
    /// Two points are [`Relation::value`](super::Relation::value) metres apart (a dimension).
    Distance,
    /// The second point's coordinate along the axis less the first's is [`Relation::value`](super::Relation::value)
    /// metres (a dimension; it has a sign).
    DistanceAlong(Axis),
    /// The directions of two edges make the angle [`Relation::value`](super::Relation::value) (radians, 0 to π; a
    /// dimension).
    Angle,
    /// One or more points lie on the reference plane named in [`Relation::plane`](super::Relation::plane); the plane
    /// is ground: the points follow it, it never moves for them.
    OnPlane,
    /// Every edge after the first (straight or arcs) is [`Relation::value`](super::Relation::value) times as long as
    /// the first, measured along its course.
    LengthRatio,
    /// One face has the area [`Relation::value`](super::Relation::value) (square metres).
    FixedArea,
    /// Every face after the first has the first's area.
    EqualArea,
    /// The second face's area is [`Relation::value`](super::Relation::value) times the first's.
    AreaRatio,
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
    /// The largest aspect ratio ([`measure::face_shape`](super::measure::face_shape)).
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
