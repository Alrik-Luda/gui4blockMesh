//! Reads STEP files (ISO 10303-21, AP203, AP214, AP242), the format CAD programs exchange
//! solids in, and turns them into triangles.
//!
//! OpenFOAM cannot read STEP, and projects onto triangles only; so the program converts such
//! a file once, as finely as asked, and the case gets a surface file.
//!
//! - [`StepFile::read`] takes the file apart: units, parts, assemblies.
//! - [`StepFile::triangles`] makes triangles of its solids and shells. The points of an edge
//!   are shared by the faces on both sides, so a closed solid gives a closed surface.
//!
//! Read are planes, cylinders, cones, spheres, tori, extruded and revolved curves, offsets,
//! and B-splines of any kind. Loose curves, drawings, colours and tolerances are not.
#![warn(missing_docs)]

mod curves;
mod faces;
mod model;
mod part21;
mod shapes;
mod splines;
mod surfaces;

use std::collections::HashMap;

use glam::DVec3;
use text_src::{Message, ReportId};

use curves::steps;
use faces::{FaceMesh, triangulated};
use model::{Body, Model};
use part21::Part21;
use shapes::Shapes;

/// Why a file cannot be read, as a sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepError(pub Message<ReportId>);

/// How finely curved faces are cut into triangles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fineness {
    /// The largest distance between a triangle and the face, in the file's unit.
    pub deviation: f64,
    /// The largest turn between two neighbouring triangles, in radians.
    pub angle: f64,
}

impl Fineness {
    /// Lengths from here down may turn as they like.
    fn smallest(&self) -> f64 {
        self.deviation
    }

    /// True if `point` is near enough to the straight line from `start` to `end`.
    fn is_near(&self, point: DVec3, start: DVec3, end: DVec3) -> bool {
        let way = end - start;
        let t = (point - start).dot(way) / way.length_squared();
        let t = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        point.distance_squared(start + way * t) <= self.deviation * self.deviation
    }
}

/// The triangles of one body.
#[derive(Clone, Debug, Default)]
pub struct BodyMesh {
    /// Its name in the file; may be empty.
    pub name: String,
    /// The points, in the file's unit.
    pub points: Vec<DVec3>,
    /// The triangles, outward by the right-hand rule.
    pub triangles: Vec<[u32; 3]>,
}

/// The triangles of a file.
#[derive(Clone, Debug, Default)]
pub struct Triangles {
    /// The bodies, one for each time a part is used.
    pub bodies: Vec<BodyMesh>,
    /// How many faces could not be converted.
    pub n_missing: usize,
}

/// A STEP file, taken apart.
pub struct StepFile {
    file: Part21,
    model: Model,
}

impl StepFile {
    /// Reads the content of a STEP file.
    ///
    /// # Errors
    /// Not a STEP file, or one without solids or surfaces.
    pub fn read(bytes: Vec<u8>) -> Result<Self, StepError> {
        let file = Part21::new(bytes)?;
        let model = model::read(&file);
        if model.bodies.iter().all(|body| body.faces.is_empty()) {
            return Err(StepError(Message::new(
                text_src::report::geometry::STEP_NO_SOLID,
            )));
        }
        Ok(Self { file, model })
    }

    /// Metres per unit of the file.
    pub fn metres_per_unit(&self) -> f64 {
        self.model.metres_per_unit
    }

    /// How many bodies there are, each counted as often as it is used.
    pub fn n_bodies(&self) -> usize {
        self.model.bodies.iter().map(|b| b.places.len()).sum()
    }

    /// How many faces the parts have, each part counted once.
    pub fn n_faces(&self) -> usize {
        self.model.bodies.iter().map(|b| b.faces.len()).sum()
    }

    /// About how large the whole is: the largest side of the box round the corners of all
    /// edges, in the file's unit.
    pub fn size(&self) -> f64 {
        let (mut low, mut high) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        for body in &self.model.bodies {
            let outline = Outline::of(&self.file, body);
            let (from, to) = outline.bounds();
            if from.x > to.x {
                continue;
            }
            for place in &body.places {
                for i in 0..8 {
                    let pick = |axis: usize| {
                        if i >> axis & 1 == 0 {
                            from[axis]
                        } else {
                            to[axis]
                        }
                    };
                    let corner = place.apply(DVec3::new(pick(0), pick(1), pick(2)));
                    (low, high) = (low.min(corner), high.max(corner));
                }
            }
        }
        (high - low).max_element().max(0.0)
    }

    /// The triangles of all bodies.
    pub fn triangles(&self, fineness: &Fineness) -> Triangles {
        let mut all = Triangles::default();
        // Finer than the numbers of the file are, no triangle would ever be fine enough.
        let fineness = Fineness {
            deviation: fineness.deviation.max(1e-6 * self.size()),
            angle: fineness.angle.clamp(0.01, 1.0),
        };
        for body in &self.model.bodies {
            let (mesh, n_missing) = body_mesh(&self.file, body, &fineness);
            all.n_missing += n_missing;
            for place in &body.places {
                all.bodies.push(BodyMesh {
                    name: mesh.name.clone(),
                    points: mesh.points.iter().map(|p| place.apply(*p)).collect(),
                    triangles: mesh.triangles.clone(),
                });
            }
        }
        all.bodies.retain(|body| !body.triangles.is_empty());
        all
    }
}

/// An edge of a body: its curve and its ends.
struct Edge {
    ends: [u32; 2],
    curve: Option<curves::Curve>,
    /// True if the curve goes from the first end to the second.
    is_along: bool,
}

/// The loop of a face: edges with whether they are passed from their first end to their
/// second, or corners.
enum Loop {
    Edges(Vec<(u64, bool)>),
    Corners(Vec<u32>),
}

/// The corners and edges of a body.
struct Outline {
    points: Vec<DVec3>,
    /// Points on faces without an edge, as a whole sphere is.
    closed: Vec<DVec3>,
    edges: HashMap<u64, Edge>,
    /// The faces: their surface, whether they are turned over, and their loops, which have
    /// the face on the left seen from outside.
    faces: Vec<(Option<u64>, bool, Vec<Loop>)>,
}

impl Outline {
    /// Reads the corners and edges of `body`.
    fn of(file: &Part21, body: &Body) -> Self {
        let shapes = Shapes {
            file,
            length: body.length,
            angle: body.angle,
        };
        let mut points: Vec<DVec3> = Vec::new();
        let mut corners: HashMap<u64, Option<u32>> = HashMap::new();
        let mut corner = |id: Option<u64>| -> Option<u32> {
            let id = id?;
            *corners.entry(id).or_insert_with(|| {
                points.push(shapes.point(id)?);
                Some(points.len() as u32 - 1)
            })
        };
        let mut edges: HashMap<u64, Edge> = HashMap::new();
        let mut faces = Vec::new();
        for (id, is_over) in &body.faces {
            let face = file.entity(*id);
            let mut loops = Vec::new();
            for bound in face.arg(1).entities() {
                let bound = file.entity(bound);
                let Some(path) = bound.arg(1).entity().map(|id| file.entity(id)) else {
                    continue;
                };
                let is_forward = bound.arg(2).is_true();
                match path.name() {
                    "EDGE_LOOP" => {
                        let mut passed = Vec::new();
                        for id in path.arg(1).entities() {
                            let oriented = file.entity(id);
                            let (edge, along) = if oriented.name() == "ORIENTED_EDGE" {
                                (oriented.arg(3).entity(), oriented.arg(4).is_true())
                            } else {
                                (Some(id), true)
                            };
                            let Some(edge) = edge else { continue };
                            if let std::collections::hash_map::Entry::Vacant(slot) =
                                edges.entry(edge)
                            {
                                let written = file.entity(edge);
                                let ends = [1, 2].map(|i| corner(written.arg(i).entity()));
                                let [Some(from), Some(to)] = ends else {
                                    continue;
                                };
                                let curve = written.arg(3).entity();
                                slot.insert(Edge {
                                    ends: [from, to],
                                    curve: curve.and_then(|id| shapes.curve(id)),
                                    is_along: written.arg(4).is_true(),
                                });
                            }
                            passed.push((edge, along));
                        }
                        if !is_forward {
                            passed.reverse();
                            passed.iter_mut().for_each(|(_, along)| *along = !*along);
                        }
                        loops.push(Loop::Edges(passed));
                    }
                    "POLY_LOOP" => {
                        let mut points: Vec<u32> = (path.arg(1).entities().into_iter())
                            .filter_map(|id| corner(Some(id)))
                            .collect();
                        if !is_forward {
                            points.reverse();
                        }
                        loops.push(Loop::Corners(points));
                    }
                    // A single vertex, as on a whole sphere: nothing to go round.
                    _ => {}
                }
            }
            let is_turned = !face.arg(3).is_true();
            faces.push((face.arg(2).entity(), is_turned, *is_over, loops));
        }
        // A loop goes round the face's own normal; seen with the surface's it may be the
        // other way round.
        let faces: Vec<(Option<u64>, bool, Vec<Loop>)> = (faces.into_iter())
            .map(|(surface, is_turned, is_over, loops)| {
                let loops = if is_turned {
                    loops.into_iter().map(Loop::reversed).collect()
                } else {
                    loops
                };
                (surface, is_turned != is_over, loops)
            })
            .collect();
        let closed = (faces.iter())
            .filter(|(_, _, loops)| loops.is_empty())
            .filter_map(|(surface, ..)| shapes.surface((*surface)?, DVec3::ZERO, 1.0))
            .flat_map(|surface| surface.all_over())
            .collect();
        Self {
            points,
            closed,
            edges,
            faces,
        }
    }

    /// The box round the corners and the middles of the edges.
    fn bounds(&self) -> (DVec3, DVec3) {
        let middles = (self.edges.values()).flat_map(|edge| {
            let coarse = Fineness {
                deviation: f64::INFINITY,
                angle: 1.0,
            };
            self.along(edge, &coarse)
        });
        (self
            .points
            .iter()
            .chain(&self.closed)
            .copied()
            .chain(middles))
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(low, high), p| {
            (low.min(p), high.max(p))
        })
    }

    /// The points along `edge` between its ends, from the first to the second.
    fn along(&self, edge: &Edge, fineness: &Fineness) -> Vec<DVec3> {
        let Some(curve) = &edge.curve else {
            return Vec::new();
        };
        if matches!(curve, curves::Curve::Line(..)) {
            return Vec::new();
        }
        let ends = if edge.is_along {
            edge.ends
        } else {
            [edge.ends[1], edge.ends[0]]
        };
        let [from, to] = ends.map(|end| self.points[end as usize]);
        let mut range = [curve.nearest(from), curve.nearest(to)];
        let is_round = ends[0] == ends[1] || from == to;
        if let Some([low, high]) = curve.domain() {
            let gap = 1e-9 * (high - low);
            match curve.period() {
                Some(period) => {
                    if (range[0] - high).abs() <= gap {
                        range[0] = low;
                    }
                    if is_round {
                        range[1] = range[0] + period;
                    } else if range[1] <= range[0] + gap {
                        range[1] += period;
                    }
                }
                None if is_round => return Vec::new(),
                None => {}
            }
        } else if is_round {
            return Vec::new();
        }
        let at = |t: f64| match (curve.domain(), curve.period()) {
            (Some([low, high]), Some(period)) if t > high => {
                curve.at(low + (t - low).rem_euclid(period))
            }
            _ => curve.at(t),
        };
        let is_back = range[1] < range[0];
        if is_back {
            range.swap(0, 1);
        }
        let parameters = match curve {
            // Even steps round a circle: the same on both rings of a cylinder.
            curves::Curve::Ellipse(_, a, b) if a == b => {
                let turn = range[1] - range[0];
                let by_distance = 2.0 * (1.0 - (fineness.deviation / a).min(1.0)).acos();
                let step = by_distance.min(fineness.angle);
                let n = (turn / step - 1e-9).ceil().clamp(1.0, 1e4) as u32;
                (0..=n)
                    .map(|i| range[0] + turn * f64::from(i) / f64::from(n))
                    .collect()
            }
            _ => {
                let mut joints = curve.joints();
                if let Some(period) = curve.period() {
                    let next: Vec<f64> = joints.iter().skip(1).map(|t| t + period).collect();
                    joints.extend(next);
                }
                steps(at, &joints, range, fineness)
            }
        };
        let inner = &parameters[1..parameters.len() - 1];
        let mut points: Vec<DVec3> = inner.iter().map(|t| at(*t).0).collect();
        if is_back == edge.is_along {
            points.reverse();
        }
        points
    }
}

impl Loop {
    /// The loop the other way round.
    fn reversed(self) -> Self {
        match self {
            Loop::Edges(edges) => Loop::Edges(
                (edges.into_iter().rev())
                    .map(|(id, along)| (id, !along))
                    .collect(),
            ),
            Loop::Corners(corners) => Loop::Corners(corners.into_iter().rev().collect()),
        }
    }
}

/// The triangles of `body` where it is drawn, and how many of its faces are missing.
fn body_mesh(file: &Part21, body: &Body, fineness: &Fineness) -> (BodyMesh, usize) {
    let shapes = Shapes {
        file,
        length: body.length,
        angle: body.angle,
    };
    let outline = Outline::of(file, body);
    let mut points = outline.points.clone();
    let mut chains: HashMap<u64, Vec<u32>> = HashMap::new();
    let mut ids: Vec<u64> = outline.edges.keys().copied().collect();
    ids.sort_unstable();
    for id in ids {
        let edge = &outline.edges[&id];
        let mut chain = vec![edge.ends[0]];
        for point in outline.along(edge, fineness) {
            chain.push(points.len() as u32);
            points.push(point);
        }
        chain.push(edge.ends[1]);
        chains.insert(id, chain);
    }
    let (low, high) = (points.iter())
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(low, high), p| {
            (low.min(*p), high.max(*p))
        });
    let size = if low.x > high.x {
        1.0
    } else {
        (high - low).length().max(1e-300)
    };
    let face_mesh = |(surface, is_over, loops): &(Option<u64>, bool, Vec<Loop>)| {
        let loops: Vec<Vec<u32>> = (loops.iter())
            .map(|path| match path {
                Loop::Corners(corners) => corners.clone(),
                Loop::Edges(edges) => (edges.iter())
                    .filter_map(|(id, along)| Some((chains.get(id)?, along)))
                    .flat_map(|(chain, along)| {
                        let mut chain = chain.clone();
                        if !along {
                            chain.reverse();
                        }
                        chain.pop();
                        chain
                    })
                    .collect(),
            })
            .collect();
        let corners: Vec<DVec3> = (loops.iter().flatten())
            .map(|i| points[*i as usize])
            .collect();
        let about = corners.iter().sum::<DVec3>() / corners.len().max(1) as f64;
        let surface = match surface {
            Some(id) => shapes.surface(*id, about, size)?,
            None => flat_through(&loops, &points)?,
        };
        let mut mesh = triangulated(&surface, &loops, &points, fineness, 1e-7 * size)?;
        if *is_over {
            mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
        }
        Some(mesh)
    };
    let meshes = in_parallel(&outline.faces, face_mesh);
    let n_shared = points.len() as u32;
    let mut mesh = BodyMesh {
        name: body.name.clone(),
        points,
        triangles: Vec::new(),
    };
    let mut n_missing = 0;
    for face in meshes {
        let Some(face) = face else {
            n_missing += 1;
            continue;
        };
        let shift = mesh.points.len() as u32 - n_shared;
        let moved = |i: u32| if i < n_shared { i } else { i + shift };
        (mesh.triangles).extend(face.triangles.into_iter().map(|t| t.map(moved)));
        mesh.points.extend(face.own);
    }
    without_unused(&mut mesh);
    (mesh, n_missing)
}

/// The plane through the first loop, for a face of corners without a surface.
fn flat_through(loops: &[Vec<u32>], points: &[DVec3]) -> Option<surfaces::Surface> {
    let corners: Vec<DVec3> = (loops.first()?.iter())
        .map(|i| points[*i as usize])
        .collect();
    let n = corners.len();
    let normal: DVec3 = (0..n)
        .map(|i| (corners[i] - corners[0]).cross(corners[(i + 1) % n] - corners[0]))
        .sum();
    let frame = curves::Frame::new(corners[0], Some(normal.try_normalize()?), None);
    Some(surfaces::Surface::new(
        surfaces::Kind::Plane(frame),
        corners[0],
        1.0,
    ))
}

/// The name of the threads that convert faces. A panic in one leaves out a face, not more.
pub const WORKER_NAME: &str = "step face";

/// `work` for each of `items`, on all processor cores; the results in the items' order.
fn in_parallel<T: Sync>(
    items: &[T],
    work: impl Fn(&T) -> Option<FaceMesh> + Sync,
) -> Vec<Option<FaceMesh>> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let n_threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut done: Vec<Option<FaceMesh>> = Vec::new();
    done.resize_with(items.len(), || None);
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..n_threads.min(items.len()))
            .filter_map(|_| {
                std::thread::Builder::new()
                    .name(WORKER_NAME.to_string())
                    .spawn_scoped(scope, || {
                        let mut own = Vec::new();
                        loop {
                            let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(item) = items.get(index) else {
                                return own;
                            };
                            // A face that defeats the triangulation is missing, not the program.
                            let result =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                    work(item)
                                }));
                            own.push((index, result.unwrap_or(None)));
                        }
                    })
                    .ok()
            })
            .collect();
        for worker in workers {
            for (index, result) in worker.join().unwrap_or_default() {
                done[index] = result;
            }
        }
    });
    done
}

/// Drops the points no triangle has.
fn without_unused(mesh: &mut BodyMesh) {
    let mut places = vec![u32::MAX; mesh.points.len()];
    let mut points = Vec::with_capacity(mesh.points.len());
    for corner in mesh.triangles.iter_mut().flatten() {
        let place = &mut places[*corner as usize];
        if *place == u32::MAX {
            *place = points.len() as u32;
            points.push(mesh.points[*corner as usize]);
        }
        *corner = *place;
    }
    mesh.points = points;
}
