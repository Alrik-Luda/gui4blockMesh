//! Reads curves and surfaces from their entities.

use glam::DVec3;

use crate::curves::{Curve, Frame};
use crate::part21::{Entity, Part21, Value};
use crate::splines::{Knots, SplineCurve, SplineSurface, weighted};
use crate::surfaces::{Kind, Surface};

/// Deepest nesting of curves and surfaces made of others.
const DEEPEST: usize = 8;

/// Reads shapes from a file whose lengths and angles are in units of a representation.
#[derive(Clone, Copy)]
pub struct Shapes<'a> {
    /// The file.
    pub file: &'a Part21,
    /// What to multiply its lengths by.
    pub length: f64,
    /// What to multiply its angles by, for radians.
    pub angle: f64,
}

impl Shapes<'_> {
    /// The three numbers of `value`, or as many as there are.
    fn numbers(value: &Value) -> DVec3 {
        let n = |i: usize| value.list().get(i).and_then(Value::number).unwrap_or(0.0);
        DVec3::new(n(0), n(1), n(2))
    }

    /// The point a `CARTESIAN_POINT` stands for, or that of a `VERTEX_POINT`.
    pub fn point(&self, id: u64) -> Option<DVec3> {
        let entity = self.file.entity(id);
        match entity.name() {
            "CARTESIAN_POINT" => {
                let point = Self::numbers(entity.arg(1)) * self.length;
                point.is_finite().then_some(point)
            }
            "VERTEX_POINT" => self.point(entity.arg(1).entity()?),
            _ => None,
        }
    }

    /// The direction a `DIRECTION` stands for.
    fn direction(&self, value: &Value) -> Option<DVec3> {
        let entity = self.file.entity(value.entity()?);
        (entity.name() == "DIRECTION").then(|| Self::numbers(entity.arg(1)))
    }

    /// The place and directions of an `AXIS2_PLACEMENT_3D` or `AXIS1_PLACEMENT`.
    pub fn frame(&self, id: u64) -> Option<Frame> {
        let entity = self.file.entity(id);
        let origin = self.point(entity.arg(1).entity()?)?;
        let reference = self.direction(entity.arg(3));
        Some(Frame::new(origin, self.direction(entity.arg(2)), reference))
    }

    /// The vector a `VECTOR` stands for.
    fn vector(&self, id: u64) -> Option<DVec3> {
        let entity = self.file.entity(id);
        let direction = self.direction(entity.arg(1))?.try_normalize()?;
        Some(direction * entity.arg(2).number()? * self.length)
    }

    /// Curve `id`.
    pub fn curve(&self, id: u64) -> Option<Curve> {
        self.curve_within(id, 0)
    }

    fn curve_within(&self, id: u64, depth: usize) -> Option<Curve> {
        if depth > DEEPEST {
            return None;
        }
        let entity = self.file.entity(id);
        let length = |index: usize| Some(entity.arg(index).number()? * self.length);
        let frame = || self.frame(entity.arg(1).entity()?);
        match entity.name() {
            "LINE" => {
                let direction = self.vector(entity.arg(2).entity()?)?;
                (direction != DVec3::ZERO)
                    .then_some(Curve::Line(self.point(entity.arg(1).entity()?)?, direction))
            }
            "CIRCLE" => Some(Curve::Ellipse(frame()?, length(2)?, length(2)?)),
            "ELLIPSE" => Some(Curve::Ellipse(frame()?, length(2)?, length(3)?)),
            "HYPERBOLA" => Some(Curve::Hyperbola(frame()?, length(2)?, length(3)?)),
            "PARABOLA" => Some(Curve::Parabola(frame()?, length(2)?)),
            "POLYLINE" => {
                let points: Vec<DVec3> = (entity.arg(1).entities().into_iter())
                    .filter_map(|id| self.point(id))
                    .collect();
                (points.len() > 1).then_some(Curve::Pieces(points))
            }
            // The same curve, with what it is on surfaces beside it; or a part of one, which
            // the ends of its edge say as well.
            "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE" | "TRIMMED_CURVE" => {
                self.curve_within(entity.arg(1).entity()?, depth + 1)
            }
            _ => self.spline_curve(&entity),
        }
    }

    /// The control points of `ids` with `weights`, all 1 if there are none.
    fn controls(&self, ids: &[u64], weights: Option<Vec<f64>>) -> Option<Vec<glam::DVec4>> {
        (ids.iter().enumerate())
            .map(|(i, id)| {
                let weight = weights.as_ref().map_or(Some(1.0), |w| w.get(i).copied())?;
                Some(weighted(self.point(*id)?, weight))
            })
            .collect()
    }

    /// The B-spline curve `entity` is, whatever way it is written.
    fn spline_curve(&self, entity: &Entity) -> Option<Curve> {
        let base = own_args(entity, "B_SPLINE_CURVE")?;
        let degree = base.first()?.number()? as usize;
        let ids = base.get(1)?.entities();
        let weights = entity
            .part("RATIONAL_B_SPLINE_CURVE")
            .map(|args| numbers(args.first()));
        let written = knots_of(entity, "B_SPLINE_CURVE_WITH_KNOTS");
        let all = match written.as_deref() {
            Some([multiplicities, knots, ..]) => spread(multiplicities, knots),
            _ => knots_by_kind(entity, "CURVE", degree, ids.len()),
        };
        Some(Curve::Spline(SplineCurve {
            knots: Knots::new(degree, all, ids.len())?,
            points: self.controls(&ids, weights)?,
        }))
    }

    /// Surface `id` of a face around `about`, no larger than `reach`.
    pub fn surface(&self, id: u64, about: DVec3, reach: f64) -> Option<Surface> {
        let kind = self.kind(id, about, reach, 0)?;
        Some(Surface::new(kind, about, reach))
    }

    fn kind(&self, id: u64, about: DVec3, reach: f64, depth: usize) -> Option<Kind> {
        if depth > DEEPEST {
            return None;
        }
        let entity = self.file.entity(id);
        let length = |index: usize| Some(entity.arg(index).number()? * self.length);
        let frame = || self.frame(entity.arg(1).entity()?);
        let within = |id: u64| self.kind(id, about, reach, depth + 1);
        let positive = |length: f64| (length > 0.0).then_some(length);
        match entity.name() {
            "PLANE" => Some(Kind::Plane(frame()?)),
            "CYLINDRICAL_SURFACE" => Some(Kind::Cylinder(frame()?, positive(length(2)?)?)),
            "CONICAL_SURFACE" => {
                let growth = (entity.arg(3).number()? * self.angle).tan();
                let (frame, radius) = (frame()?, length(2)?);
                Some(if growth.abs() < 1e-12 {
                    Kind::Cylinder(frame, positive(radius)?)
                } else {
                    Kind::Cone(frame, radius, growth)
                })
            }
            "SPHERICAL_SURFACE" => Some(Kind::Sphere(frame()?, positive(length(2)?)?)),
            "TOROIDAL_SURFACE" | "DEGENERATE_TOROIDAL_SURFACE" => {
                Some(Kind::Torus(frame()?, length(2)?, positive(length(3)?)?))
            }
            "SURFACE_OF_LINEAR_EXTRUSION" => {
                let curve = self.curve(entity.arg(1).entity()?)?;
                let direction = self.vector(entity.arg(2).entity()?)?;
                (direction != DVec3::ZERO).then_some(Kind::Extruded(curve, direction))
            }
            "SURFACE_OF_REVOLUTION" => {
                let curve = self.curve(entity.arg(1).entity()?)?;
                Some(Kind::Revolved(curve, self.frame(entity.arg(2).entity()?)?))
            }
            "RECTANGULAR_TRIMMED_SURFACE" | "CURVE_BOUNDED_SURFACE" => {
                within(entity.arg(1).entity()?)
            }
            "OFFSET_SURFACE" => {
                let base = Surface::new(within(entity.arg(1).entity()?)?, about, reach);
                Some(Kind::Offset(Box::new(base), length(2)?))
            }
            _ => self.spline_surface(&entity),
        }
    }

    /// The B-spline surface `entity` is, whatever way it is written.
    fn spline_surface(&self, entity: &Entity) -> Option<Kind> {
        let base = own_args(entity, "B_SPLINE_SURFACE")?;
        let degrees = [
            base.first()?.number()? as usize,
            base.get(1)?.number()? as usize,
        ];
        let rows: Vec<Vec<u64>> = base.get(2)?.list().iter().map(Value::entities).collect();
        let counts = [rows.len(), rows.first()?.len()];
        if rows.iter().any(|row| row.len() != counts[1]) {
            return None;
        }
        let weights = entity.part("RATIONAL_B_SPLINE_SURFACE").map(|args| {
            let rows = args.first().map(Value::list).unwrap_or_default();
            rows.iter().flat_map(|row| numbers(Some(row))).collect()
        });
        let written = knots_of(entity, "B_SPLINE_SURFACE_WITH_KNOTS");
        let knots = |i: usize| {
            let all = match &written {
                Some(lists) if lists.len() >= 4 => spread(&lists[i], &lists[i + 2]),
                _ => knots_by_kind(entity, "SURFACE", degrees[i], counts[i]),
            };
            Knots::new(degrees[i], all, counts[i])
        };
        Some(Kind::Spline(Box::new(SplineSurface {
            u: knots(0)?,
            v: knots(1)?,
            points: self.controls(&rows.concat(), weights)?,
        })))
    }
}

/// The numbers of a list.
fn numbers(value: Option<&Value>) -> Vec<f64> {
    let items = value.map(Value::list).unwrap_or_default();
    items.iter().filter_map(Value::number).collect()
}

/// The arguments the B-spline `entity` has of the type `base`: from its part of that name,
/// or, written as one name, those after its own name.
fn own_args<'a>(entity: &'a Entity, base: &str) -> Option<&'a [Value]> {
    if let Some(args) = entity.part(base).filter(|_| entity.parts.len() > 1) {
        return Some(args);
    }
    let what = base.rsplit('_').next()?;
    let is_one = ["_WITH_KNOTS", ""]
        .iter()
        .any(|end| entity.name() == format!("{base}{end}"))
        || ["BEZIER", "UNIFORM", "QUASI_UNIFORM"]
            .iter()
            .any(|kind| entity.name() == format!("{kind}_{what}"));
    is_one.then(|| entity.parts[0].1.get(1..))?
}

/// The lists of the part that holds the knots: multiplicities, then knots. Written as one
/// name, they follow the base type's arguments.
fn knots_of(entity: &Entity, name: &str) -> Option<Vec<Vec<f64>>> {
    let args = entity.part(name)?;
    let is_apart = entity.parts.len() > 1;
    let n_base = if name.contains("SURFACE") { 8 } else { 6 };
    let args = if is_apart { args } else { args.get(n_base..)? };
    let lists: Vec<Vec<f64>> = (args.iter())
        .take_while(|arg| matches!(arg, Value::List(_)))
        .map(|arg| numbers(Some(arg)))
        .collect();
    (lists.len() >= 2).then_some(lists)
}

/// Each knot as often as its multiplicity says.
fn spread(multiplicities: &[f64], knots: &[f64]) -> Vec<f64> {
    (multiplicities.iter().zip(knots))
        .flat_map(|(n, knot)| std::iter::repeat_n(*knot, n.clamp(0.0, 1000.0) as usize))
        .collect()
}

/// The knots of a B-spline that does not write them, by its kind: Bézier pieces, uniform, or
/// uniform but for its ends.
fn knots_by_kind(entity: &Entity, what: &str, degree: usize, n: usize) -> Vec<f64> {
    let is = |kind: &str| entity.part(&format!("{kind}_{what}")).is_some();
    if degree == 0 || n <= degree {
        return Vec::new();
    }
    if is("BEZIER") {
        let n_pieces = (n - 1) / degree;
        let inner = (1..n_pieces).flat_map(|i| std::iter::repeat_n(i as f64, degree));
        let ends = |t: f64| std::iter::repeat_n(t, degree + 1);
        ends(0.0)
            .chain(inner)
            .chain(ends(n_pieces as f64))
            .collect()
    } else if is("UNIFORM") {
        (0..=n + degree).map(|i| i as f64 - degree as f64).collect()
    } else {
        let last = (n - degree) as f64;
        (0..=n + degree)
            .map(|i| (i as f64 - degree as f64).clamp(0.0, last))
            .collect()
    }
}
