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
mod kinds;
mod locks;
pub mod measure;
pub mod solve;

use serde::{Deserialize, Serialize};

pub use self::kinds::{AreaLimits, RelationKind, ValueUnit};
pub use self::locks::{LockAxes, LockedElement, locked_coordinates, pinned_coordinates};
use crate::ids::{LineId, VertexId};
use crate::model::BlockMeshModel;

/// The largest residual (a share of the model's size, or the sine of an angle) at which a
/// relation still counts as met. Generous on purpose: a dictionary written with few
/// significant digits rounds the coordinates, and a relation should survive the trip.
pub const MET_TOLERANCE: f64 = 1e-6;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Axis;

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
