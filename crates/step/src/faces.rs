//! Turns a face, a piece of a surface inside loops of edges, into triangles.
//!
//! The loops are laid flat in the surface's two parameters. Where the surface closes on
//! itself (a cylinder round its axis, a sphere at its poles) they are first cut open into
//! outlines with an inside. The outlines are triangulated as they are, so neighbouring faces,
//! which share the points of their edges, meet without gaps; then points are added inside
//! until every triangle is as near to the surface as asked.

use std::collections::HashMap;

use glam::{DVec2, DVec3};
use spade::handles::FixedVertexHandle;
use spade::{
    ConstrainedDelaunayTriangulation, HasPosition, Point2, PositionInTriangulation, Triangulation,
};

use crate::Fineness;
use crate::curves::steps;
use crate::surfaces::Surface;

/// Most times all triangles of a face are looked at again.
const MOST_ROUNDS: usize = 24;
/// Most points of one face.
const MOST_POINTS: usize = 200_000;
/// Most grid lines through a face along one parameter.
const MOST_LINES: f64 = 400.0;

/// The triangles of one face.
#[derive(Clone, Debug, Default)]
pub struct FaceMesh {
    /// Points inside the face. Their numbers go on after those of the shared points.
    pub own: Vec<DVec3>,
    /// The triangles, round their normals.
    pub triangles: Vec<[u32; 3]>,
}

/// A place on an outline: its parameters, and which point it is.
#[derive(Clone, Copy, Debug)]
struct Corner {
    uv: DVec2,
    point: u32,
}

/// A loop laid flat.
#[derive(Clone, Debug)]
struct Track {
    corners: Vec<Corner>,
    /// How often it goes round, along each parameter.
    winding: [i32; 2],
}

impl Track {
    /// The mean of parameter `axis`.
    fn mean(&self, axis: usize) -> f64 {
        let sum: f64 = self.corners.iter().map(|c| c.uv[axis]).sum();
        sum / self.corners.len() as f64
    }
}

/// A vertex of the flat triangulation.
struct Spot {
    at: Point2<f64>,
    uv: DVec2,
    point: u32,
}

impl HasPosition for Spot {
    type Scalar = f64;
    fn position(&self) -> Point2<f64> {
        self.at
    }
}

/// What a face is made from while it is worked on.
struct Work<'a> {
    surface: &'a Surface,
    shared: &'a [DVec3],
    own: Vec<DVec3>,
    fineness: &'a Fineness,
    /// Distances below this are none.
    nothing: f64,
}

/// The triangles of the face of `surface` inside `loops`, which name points of `shared` and
/// have the face on their left, seen from where the surface's normal points to. `None` if the
/// loops make no sense on the surface.
pub fn triangulated(
    surface: &Surface,
    loops: &[Vec<u32>],
    shared: &[DVec3],
    fineness: &Fineness,
    nothing: f64,
) -> Option<FaceMesh> {
    let mut work = Work {
        surface,
        shared,
        own: Vec::new(),
        fineness,
        nothing,
    };
    let tracks: Vec<Track> = loops.iter().filter_map(|l| work.laid_flat(l)).collect();
    let is_nothing = |t: &Track| t.winding == [0, 0] && is_slit(t);
    if !loops.is_empty() && !work.is_closed() && tracks.iter().all(is_nothing) {
        // Nothing between its edges: some programs leave such faces behind.
        return Some(FaceMesh::default());
    }
    let outlines = work.outlines(tracks)?;
    let triangles = work.filled(&outlines)?;
    Some(FaceMesh {
        own: work.own,
        triangles,
    })
}

impl Work<'_> {
    /// Point `index`.
    fn position(&self, index: u32) -> DVec3 {
        let index = index as usize;
        (self.shared.get(index)).map_or_else(|| self.own[index - self.shared.len()], |p| *p)
    }

    /// Adds a point of the face's own.
    fn add(&mut self, point: DVec3) -> u32 {
        self.own.push(point);
        (self.shared.len() + self.own.len() - 1) as u32
    }

    /// The pole that point `index` is, if it is one.
    fn pole_at(&self, index: u32) -> Option<f64> {
        let point = self.position(index);
        (self.surface.poles.iter().copied()).find(|v| {
            let pole = self.surface.point(DVec2::new(0.0, *v));
            pole.distance(point) <= 10.0 * self.nothing
        })
    }

    /// `points` in the surface's parameters, going on past the ends of a surface that closes.
    /// `None` if they are all the same pole.
    fn laid_flat(&self, points: &[u32]) -> Option<Track> {
        let mut points = points.to_vec();
        points.dedup();
        while points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        let start = points.iter().position(|p| self.pole_at(*p).is_none())?;
        points.rotate_left(start);
        let first = self
            .surface
            .parameters(self.position(points[0]), None, self.near_enough());
        let mut corners = vec![Corner {
            uv: first,
            point: points[0],
        }];
        let mut end = first;
        let mut passed: Option<(f64, u32)> = None;
        for (i, point) in points.iter().skip(1).chain(&points[..1]).enumerate() {
            if let Some(pole) = self.pole_at(*point) {
                passed.get_or_insert((pole, *point));
                continue;
            }
            let position = self.position(*point);
            let mut uv = self
                .surface
                .parameters(position, Some(end), self.near_enough());
            for axis in 0..2 {
                if let Some(period) = self.surface.periods[axis] {
                    uv[axis] -= ((uv[axis] - end[axis]) / period).round() * period;
                }
            }
            if let Some((pole, pole_point)) = passed.take() {
                if let Some(period) = self.surface.periods[0] {
                    // The face is on the left: over a pole above, the way is to the left.
                    let side = if pole > end.y { -1.0 } else { 1.0 };
                    let mut way = ((uv.x - end.x) * side).rem_euclid(period);
                    if way < 1e-6 * period {
                        way += period;
                    }
                    uv.x = end.x + side * way;
                }
                for u in [end.x, uv.x] {
                    corners.push(Corner {
                        uv: DVec2::new(u, pole),
                        point: pole_point,
                    });
                }
            }
            if i + 1 < points.len() {
                corners.push(Corner { uv, point: *point });
            }
            end = uv;
        }
        let winding = [0, 1].map(|axis| {
            (self.surface.periods[axis]).map_or(0, |period| {
                ((end[axis] - first[axis]) / period).round() as i32
            })
        });
        (corners.len() > 2).then_some(Track { corners, winding })
    }

    /// How far a point may be from the surface it is on.
    fn near_enough(&self) -> f64 {
        (self.fineness.deviation * 0.2).max(10.0 * self.nothing)
    }

    /// The outlines of the face: loops that go nowhere round, the holes moved to where the
    /// rest is.
    fn outlines(&mut self, tracks: Vec<Track>) -> Option<Vec<Vec<Corner>>> {
        let (mut round, mut plain): (Vec<_>, Vec<_>) = tracks
            .into_iter()
            .partition(|track| track.winding != [0, 0]);
        let mut outlines = Vec::new();
        if round.is_empty() {
            plain.sort_by(|a, b| extent(&b.corners).total_cmp(&extent(&a.corners)));
            // A slit, there and back again, has no inside.
            let has_outside =
                (plain.first()).is_some_and(|t| area(&t.corners) > 0.0 && !is_slit(t));
            if !has_outside && self.is_closed() {
                outlines.push(self.whole(&plain)?);
            } else if plain.is_empty() {
                return None;
            } else {
                outlines.push(plain.remove(0).corners);
            }
        } else {
            let axis = usize::from(round[0].winding[0] == 0);
            if round
                .iter()
                .any(|t| t.winding[axis].abs() != 1 || t.winding[1 - axis] != 0)
            {
                return None;
            }
            while let Some(track) = round.pop() {
                let partner = self.partner_of(&track, &round, axis);
                let other = partner.map(|(index, shift)| {
                    let mut other = round.remove(index);
                    for corner in &mut other.corners {
                        corner.uv[1 - axis] += shift;
                    }
                    other
                });
                outlines.push(self.opened(track, other, axis, &plain)?);
            }
        }
        for hole in plain {
            outlines.push(self.moved_into(hole.corners, &outlines));
        }
        Some(outlines)
    }

    /// True for a sphere, a torus, and whatever else has no edge of its own.
    fn is_closed(&self) -> bool {
        self.surface.periods[0].is_some()
            && (self.surface.periods[1].is_some() || self.surface.poles.len() == 2)
    }

    /// The nearest loop on the inner side of `track` that goes round the other way, and how
    /// far it has to be shifted to be there.
    fn partner_of(&self, track: &Track, round: &[Track], axis: usize) -> Option<(usize, f64)> {
        let direction = track.winding[axis];
        // Going along u, the left is where v grows; going along v, where u falls.
        let inward = f64::from(direction) * if axis == 0 { 1.0 } else { -1.0 };
        let from = track.mean(1 - axis);
        (round.iter().enumerate())
            .filter(|(_, other)| other.winding[axis] == -direction)
            .filter_map(|(index, other)| {
                let mut way = (other.mean(1 - axis) - from) * inward;
                let mut shift = 0.0;
                if let Some(period) = self.surface.periods[1 - axis] {
                    let turns = (way / period).floor();
                    way -= turns * period;
                    shift = -turns * period * inward;
                }
                (way >= 0.0).then_some((index, shift, way))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(index, shift, _)| (index, shift))
    }

    /// The outline of the face between `track`, which goes round, and `other`, or the pole on
    /// its inner side: cut open where the cut meets neither them nor `holes`.
    fn opened(
        &mut self,
        track: Track,
        other: Option<Track>,
        axis: usize,
        holes: &[Track],
    ) -> Option<Vec<Corner>> {
        let period = self.surface.periods[axis]?;
        let turn = |n: f64| {
            if axis == 0 {
                DVec2::X * n * period
            } else {
                DVec2::Y * n * period
            }
        };
        let direction = f64::from(track.winding[axis]);
        let Some(other) = other else {
            // Up to the pole on the left.
            let from = track.mean(1);
            let pole = (self.surface.poles.iter().copied())
                .filter(|v| axis == 0 && (v - from) * direction > 0.0)
                .min_by(|a, b| (a - from).abs().total_cmp(&(b - from).abs()))?;
            let top = self.surface.point(DVec2::new(0.0, pole));
            let point = self.add(top);
            let n = track.corners.len();
            let clear = (0..n).step_by((n / 24).max(1)).find(|i| {
                let from = track.corners[*i].uv;
                let to = DVec2::new(from.x, pole);
                self.is_clear(from, to, &[&track], holes, turn(1.0))
            });
            let mut outline = track.corners;
            outline.rotate_left(clear.unwrap_or(0));
            let start = outline[0];
            let end = Corner {
                uv: start.uv + turn(direction),
                point: start.point,
            };
            let up = |from: Corner| {
                [
                    from,
                    Corner {
                        uv: DVec2::new(from.uv.x, pole),
                        point,
                    },
                ]
            };
            let cut = self.stepped(up(start));
            outline.push(end);
            outline.extend(cut.iter().map(|c| Corner {
                uv: c.uv + turn(direction),
                ..*c
            }));
            outline.push(up(end)[1]);
            outline.push(up(start)[1]);
            outline.extend(cut.into_iter().rev());
            return Some(outline);
        };
        let n = track.corners.len();
        let mut found = None;
        for i in (0..n).step_by((n / 24).max(1)) {
            let from = track.corners[i].uv;
            let near = |c: &Corner| ((c.uv[axis] - from[axis]) / period).round();
            let miss = |c: &Corner| (c.uv[axis] - from[axis] - near(c) * period).abs();
            let j = (0..other.corners.len())
                .min_by(|a, b| miss(&other.corners[*a]).total_cmp(&miss(&other.corners[*b])))?;
            let to = other.corners[j].uv - turn(near(&other.corners[j]));
            let is_clear = self.is_clear(from, to, &[&track, &other], holes, turn(1.0));
            if is_clear || found.is_none() {
                found = Some((i, j));
            }
            if is_clear {
                break;
            }
        }
        let (i, j) = found?;
        let (mut outline, mut back) = (track.corners, other.corners);
        outline.rotate_left(i);
        rotated_track(&mut outline, i, turn(direction));
        back.rotate_left(j);
        rotated_track(&mut back, j, turn(-direction));
        let start = outline[0];
        let turns = ((back[0].uv[axis] - start.uv[axis]) / period).round();
        let far = Corner {
            uv: back[0].uv - turn(turns),
            point: back[0].point,
        };
        let cut = self.stepped([start, far]);
        let shifted = |c: &Corner, by: DVec2| Corner {
            uv: c.uv + by,
            ..*c
        };
        outline.push(shifted(&start, turn(direction)));
        outline.extend(cut.iter().map(|c| shifted(c, turn(direction))));
        // Back again along the other loop, from one turn on to where it began.
        outline.extend((back.iter()).map(|c| shifted(c, turn(direction - turns))));
        outline.push(far);
        outline.extend(cut.into_iter().rev());
        Some(outline)
    }

    /// The outline of the whole of a closed surface, cut open where `holes` are not.
    fn whole(&mut self, holes: &[Track]) -> Option<Vec<Corner>> {
        const TRIES: u32 = 36;
        let period = self.surface.periods[0]?;
        let spread = |axis: usize, period: f64, low: f64| {
            (0..TRIES)
                .map(|i| low + period * (f64::from(i) + 0.37) / f64::from(TRIES))
                .find(|t| {
                    !holes.iter().any(|hole| {
                        let near = |c: &Corner| (c.uv[axis] - t).rem_euclid(period);
                        let passes = |a: f64, b: f64| (a - b).abs() > period / 2.0;
                        let n = hole.corners.len();
                        (0..n).any(|i| {
                            passes(near(&hole.corners[i]), near(&hole.corners[(i + 1) % n]))
                        })
                    })
                })
        };
        let u = spread(0, period, 0.0)?;
        let (v, is_ring) = match self.surface.periods[1] {
            Some(period) => {
                let v = spread(1, period, 0.0)?;
                ([v, v + period], true)
            }
            None => ([self.surface.poles[0], self.surface.poles[1]], false),
        };
        let [bottom, top] = v.map(|v| DVec2::new(u, v));
        let first = self.surface.point(bottom);
        let first = self.add(first);
        let last = if is_ring {
            first
        } else {
            let last = self.surface.point(top);
            self.add(last)
        };
        let ends = [
            Corner {
                uv: bottom,
                point: first,
            },
            Corner {
                uv: top,
                point: last,
            },
        ];
        let turn = DVec2::X * period;
        let up = self.stepped(ends);
        let along = if is_ring {
            let far = Corner {
                uv: bottom + turn,
                point: first,
            };
            self.stepped([ends[0], far])
        } else {
            Vec::new()
        };
        let lift = DVec2::Y * (v[1] - v[0]);
        let shifted = |c: &Corner, by: DVec2| Corner {
            uv: c.uv + by,
            ..*c
        };
        let mut outline = vec![ends[0]];
        outline.extend(along.iter().copied());
        outline.push(shifted(&ends[0], turn));
        outline.extend(up.iter().map(|c| shifted(c, turn)));
        outline.push(shifted(&ends[1], turn));
        outline.extend(along.iter().rev().map(|c| shifted(c, lift)));
        outline.push(ends[1]);
        outline.extend(up.into_iter().rev());
        Some(outline)
    }

    /// True if the way from `from` to `to` meets none of `tracks` and `holes`, at any turn.
    fn is_clear(
        &self,
        from: DVec2,
        to: DVec2,
        tracks: &[&Track],
        holes: &[Track],
        turn: DVec2,
    ) -> bool {
        // A little short of both ends, which are on the loops.
        let (a, b) = (from.lerp(to, 1e-6), to.lerp(from, 1e-6));
        !(tracks.iter().copied().chain(holes)).any(|track| {
            let n = track.corners.len();
            (0..n).any(|i| {
                let c = track.corners[i].uv;
                let mut d = track.corners[(i + 1) % n].uv;
                if i + 1 == n {
                    d += turn * f64::from(track.winding[0] + track.winding[1]);
                }
                [-2.0, -1.0, 0.0, 1.0, 2.0]
                    .iter()
                    .any(|k| do_cross(a, b, c + turn * *k, d + turn * *k))
            })
        })
    }

    /// New corners along the way between two, without them.
    fn stepped(&mut self, [from, to]: [Corner; 2]) -> Vec<Corner> {
        let way = to.uv - from.uv;
        let at = |t: f64| {
            let (point, du, dv) = self.surface.at(from.uv + way * t);
            (point, du * way.x + dv * way.y)
        };
        let joints: Vec<f64> = (1..8).map(|i| f64::from(i) / 8.0).collect();
        let joints = if self.surface.is_plane() {
            Vec::new()
        } else {
            joints
        };
        let parameters = steps(at, &joints, [0.0, 1.0], self.fineness);
        let n = parameters.len();
        let inner: Vec<DVec2> = (parameters[1..n - 1].iter())
            .map(|t| from.uv + way * *t)
            .collect();
        (inner.into_iter())
            .map(|uv| Corner {
                uv,
                point: self.add(self.surface.point(uv)),
            })
            .collect()
    }

    /// `hole` moved by whole turns to where it is inside the outlines there are.
    fn moved_into(&self, hole: Vec<Corner>, outlines: &[Vec<Corner>]) -> Vec<Corner> {
        let turns = |axis: usize| -> Vec<f64> {
            match self.surface.periods[axis] {
                Some(period) => [0.0, -1.0, 1.0, -2.0, 2.0].map(|n| n * period).to_vec(),
                None => vec![0.0],
            }
        };
        let shift = (turns(0).into_iter())
            .flat_map(|u| turns(1).into_iter().map(move |v| DVec2::new(u, v)))
            .find(|by| {
                let n_inside = (hole.iter())
                    .filter(|c| is_inside(outlines, c.uv + *by))
                    .count();
                2 * n_inside > hole.len()
            });
        let by = shift.unwrap_or(DVec2::ZERO);
        (hole.into_iter())
            .map(|c| Corner { uv: c.uv + by, ..c })
            .collect()
    }

    /// The triangles inside `outlines`.
    fn filled(&mut self, outlines: &[Vec<Corner>]) -> Option<Vec<[u32; 3]>> {
        let scale = self.scale(outlines);
        let flat = |uv: DVec2| flat_point(uv * scale);
        let mut net = ConstrainedDelaunayTriangulation::<Spot>::new();
        let mut n_passed: HashMap<[usize; 2], u32> = HashMap::new();
        for outline in outlines {
            let mut handles = Vec::with_capacity(outline.len());
            for corner in outline {
                let spot = Spot {
                    at: flat(corner.uv),
                    uv: corner.uv,
                    point: corner.point,
                };
                handles.push(net.insert(spot).ok()?);
            }
            for (i, from) in handles.iter().enumerate() {
                let to = handles[(i + 1) % handles.len()];
                if *from == to {
                    continue;
                }
                let split = |at: Point2<f64>| Spot {
                    at,
                    uv: DVec2::new(at.x / scale.x, at.y / scale.y),
                    point: u32::MAX,
                };
                let edges = net.add_constraint_and_split(*from, to, split);
                for edge in edges {
                    let ends = net.directed_edge(edge).vertices().map(|v| v.fix().index());
                    *n_passed.entry(sorted(ends)).or_default() += 1;
                }
            }
        }
        // Where outlines cross, which they should not, there are new points.
        let crossings: Vec<FixedVertexHandle> = (net.vertices())
            .filter(|v| v.data().point == u32::MAX)
            .map(|v| v.fix())
            .collect();
        for handle in crossings {
            let uv = net.vertex(handle).data().uv;
            let point = self.add(self.surface.point(uv));
            net.vertex_data_mut(handle).point = point;
        }
        // An edge passed there and back again, like a slit, is no border.
        let slits: Vec<[usize; 2]> = (n_passed.into_iter())
            .filter(|(_, n)| n % 2 == 0)
            .map(|(ends, _)| ends)
            .collect();
        if !self.surface.is_plane() {
            for (uv, room) in self.grid(outlines, scale) {
                let at = flat(uv);
                let has_room = room_at(&net, at) > room;
                if has_room {
                    let point = self.add(self.surface.point(uv));
                    net.insert(Spot { at, uv, point }).ok()?;
                }
            }
            self.refine(&mut net, &slits, scale)?;
        }
        let is_in = inside(&net, &slits);
        let triangles: Vec<[u32; 3]> = (net.inner_faces())
            .filter(|face| is_in[face.fix().index()])
            .map(|face| face.vertices().map(|v| v.data().point))
            .filter(|[a, b, c]| a != b && b != c && c != a)
            .collect();
        (!triangles.is_empty()).then_some(triangles)
    }

    /// What to multiply the parameters by before triangulating, so that a step the surface
    /// allows is as long in both: triangles come out long where the surface is straight.
    fn scale(&self, outlines: &[Vec<Corner>]) -> DVec2 {
        /// How much longer than wide triangles may be.
        const LONGEST: f64 = 500.0;
        if self.surface.is_plane() {
            return DVec2::ONE;
        }
        let corners: Vec<&Corner> = outlines.iter().flatten().collect();
        let middle = corners.iter().map(|c| c.uv).sum::<DVec2>() / corners.len() as f64;
        let (mut lengths, mut steps) = (DVec2::ZERO, Vec::new());
        for corner in corners.iter().step_by((corners.len() / 40).max(1)) {
            for uv in [corner.uv.lerp(middle, 0.1), corner.uv.lerp(middle, 0.5)] {
                let (_, du, dv) = self.surface.at(uv);
                lengths += DVec2::new(du.length(), dv.length());
                let fineness = self.fineness;
                steps.push(self.surface.step(uv, fineness.deviation, fineness.angle));
            }
        }
        lengths /= steps.len() as f64;
        lengths = lengths.max(DVec2::splat(lengths.max_element().max(1e-300) * 1e-9));
        let usual = [0, 1].map(|axis| {
            let mut all: Vec<f64> = steps.iter().map(|s| s[axis] * lengths[axis]).collect();
            all.sort_by(f64::total_cmp);
            all[all.len() / 2]
        });
        let shorter = usual[0].min(usual[1]);
        if !shorter.is_finite() {
            return lengths;
        }
        DVec2::new(
            lengths.x * shorter / usual[0].min(LONGEST * shorter),
            lengths.y * shorter / usual[1].min(LONGEST * shorter),
        )
    }

    /// Places inside `outlines` for points to start with, each with the room it needs: rows
    /// of points as far apart as the surface allows, fewer near a pole. Only for surfaces
    /// that bend along both parameters; along a straight one the points of the edges do.
    fn grid(&self, outlines: &[Vec<Corner>], scale: DVec2) -> Vec<(DVec2, f64)> {
        let (low, high) = bounds(outlines);
        let size = high - low;
        // Sides across the rows are longer than a step, and the middle of a triangle is
        // farther from the surface than those of its sides.
        let step_at = |uv: DVec2| {
            let fineness = self.fineness;
            (self.surface).step(uv, 0.5 * fineness.deviation, fineness.angle)
        };
        // The smallest step at a few places, for the distance of the rows.
        let probes = (0..25).map(|i| {
            let part = DVec2::new(f64::from(i % 5) + 0.5, f64::from(i / 5) + 0.5) / 5.0;
            step_at(low + size * part)
        });
        let mut steps: Vec<DVec2> = probes.collect();
        steps.retain(|s| s.is_finite());
        if steps.len() < 5 {
            return Vec::new();
        }
        steps.sort_by(|a, b| a.y.total_cmp(&b.y));
        let step_v = steps[steps.len() / 3].y;
        let n_v = (size.y / step_v).ceil().clamp(1.0, MOST_LINES);
        let mut places = Vec::new();
        for row in 1..n_v as u32 {
            let v = low.y + size.y * f64::from(row) / n_v;
            let step_u = (0..5)
                .map(|i| step_at(DVec2::new(low.x + size.x * (f64::from(i) + 0.5) / 5.0, v)).x)
                .fold(f64::INFINITY, f64::min);
            let n_u = (size.x / step_u).ceil().clamp(1.0, MOST_LINES);
            let start = if row % 2 == 0 { 0.0 } else { 0.5 };
            for column in 0..=n_u as u32 {
                let u = low.x + size.x * (f64::from(column) + start) / n_u;
                let room = (size.x / n_u * scale.x).min(size.y / n_v * scale.y);
                places.push((DVec2::new(u, v), 0.4 * room));
            }
        }
        places.retain(|(uv, _)| is_inside(outlines, *uv));
        places
    }

    /// Adds points until all triangles inside are near enough to the surface.
    fn refine(
        &mut self,
        net: &mut ConstrainedDelaunayTriangulation<Spot>,
        slits: &[[usize; 2]],
        scale: DVec2,
    ) -> Option<()> {
        for _ in 0..MOST_ROUNDS {
            let is_in = inside(net, slits);
            let mut wanted: Vec<DVec2> = Vec::new();
            for edge in net.undirected_edges() {
                let directed = edge.as_directed();
                let is_inner = [directed.face(), directed.rev().face()]
                    .iter()
                    .any(|f| is_in[f.fix().index()]);
                if !is_inner || edge.is_constraint_edge() {
                    continue;
                }
                let [a, b] = edge.vertices().map(|v| (v.data().uv, v.data().point));
                if self.is_coarse([a, b]) {
                    wanted.push((a.0 + b.0) / 2.0);
                }
            }
            for face in net.inner_faces().filter(|f| is_in[f.fix().index()]) {
                let corners = face.vertices().map(|v| v.data().uv);
                let [a, b, c] = face.vertices().map(|v| self.position(v.data().point));
                let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
                let normal = (b - a).cross(c - a).normalize_or_zero();
                let miss = (self.surface.point(middle) - a).dot(normal).abs();
                if miss > self.fineness.deviation {
                    wanted.push(middle);
                }
            }
            if wanted.is_empty() || net.num_vertices() + wanted.len() > MOST_POINTS {
                break;
            }
            for uv in wanted {
                let at = flat_point(uv * scale);
                // Two triangles may have asked for nearly the same point.
                let has_room = room_at(net, at) > self.nothing;
                if has_room {
                    let point = self.add(self.surface.point(uv));
                    net.insert(Spot { at, uv, point }).ok()?;
                }
            }
        }
        Some(())
    }

    /// True if the straight line between two places is too far from the surface or cuts too
    /// large a turn short.
    fn is_coarse(&self, [(a, from), (b, to)]: [(DVec2, u32); 2]) -> bool {
        let (from, to) = (self.position(from), self.position(to));
        let is_far = [0.25, 0.5, 0.75]
            .iter()
            .any(|t| !(self.fineness).is_near(self.surface.point(a.lerp(b, *t)), from, to));
        if is_far {
            return true;
        }
        if from.distance(to) <= self.fineness.smallest() {
            return false;
        }
        let (n, m) = (self.surface.normal(a), self.surface.normal(b));
        n != DVec3::ZERO && m != DVec3::ZERO && n.angle_between(m) > 1.5 * self.fineness.angle
    }
}

/// After `corners` were rotated by `n`, those that came first are one turn on.
fn rotated_track(corners: &mut [Corner], n: usize, turn: DVec2) {
    let from = corners.len() - n;
    for corner in &mut corners[from..] {
        corner.uv += turn;
    }
}

/// `at` for the triangulation, which does not take numbers next to nothing.
fn flat_point(at: DVec2) -> Point2<f64> {
    let kept = |x: f64| if x.abs() < 1e-30 { 0.0 } else { x };
    Point2::new(kept(at.x), kept(at.y))
}

/// The two in order.
fn sorted([a, b]: [usize; 2]) -> [usize; 2] {
    [a.min(b), a.max(b)]
}

/// The area inside a loop, negative if it goes clockwise.
fn area(corners: &[Corner]) -> f64 {
    let n = corners.len();
    let sum: f64 = (0..n)
        .map(|i| corners[i].uv.perp_dot(corners[(i + 1) % n].uv))
        .sum();
    sum / 2.0
}

/// The smallest and the largest parameters of `outlines`.
fn bounds(outlines: &[Vec<Corner>]) -> (DVec2, DVec2) {
    (outlines.iter().flatten()).fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(low, high), c| {
        (low.min(c.uv), high.max(c.uv))
    })
}

/// True for a loop that has no inside, as one that goes there and back again.
fn is_slit(track: &Track) -> bool {
    let (low, high) = bounds(std::slice::from_ref(&track.corners));
    area(&track.corners).abs() <= 1e-9 * (high - low).max_element().powi(2)
}

/// How large a loop is.
fn extent(corners: &[Corner]) -> f64 {
    let (low, high) = (corners.iter())
        .fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(low, high), c| {
            (low.min(c.uv), high.max(c.uv))
        });
    (high - low).element_product()
}

/// True if two ways cross.
fn do_cross(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let side = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    side(a, b, c) * side(a, b, d) <= 0.0 && side(c, d, a) * side(c, d, b) <= 0.0
}

/// True if `uv` is inside an odd number of `outlines`.
fn is_inside(outlines: &[Vec<Corner>], uv: DVec2) -> bool {
    let mut is_in = false;
    for outline in outlines {
        let n = outline.len();
        for i in 0..n {
            let (a, b) = (outline[i].uv, outline[(i + 1) % n].uv);
            if (a.y > uv.y) != (b.y > uv.y) {
                let x = a.x + (uv.y - a.y) / (b.y - a.y) * (b.x - a.x);
                is_in ^= uv.x < x;
            }
        }
    }
    is_in
}

/// How far `at` is from the corners of the triangle it is in.
fn room_at(net: &ConstrainedDelaunayTriangulation<Spot>, at: Point2<f64>) -> f64 {
    let far = |v: FixedVertexHandle| net.vertex(v).position().distance_2(at);
    let nearest = match net.locate(at) {
        PositionInTriangulation::OnFace(face) => (net.face(face).vertices())
            .map(|v| far(v.fix()))
            .into_iter()
            .fold(f64::INFINITY, f64::min),
        // On a border, whose points the face beside it shares: none may be added.
        PositionInTriangulation::OnEdge(edge) if net.directed_edge(edge).is_constraint_edge() => {
            0.0
        }
        PositionInTriangulation::OnEdge(edge) => (net.directed_edge(edge).vertices())
            .map(|v| far(v.fix()))
            .into_iter()
            .fold(f64::INFINITY, f64::min),
        PositionInTriangulation::OnVertex(_) => 0.0,
        _ => f64::INFINITY,
    };
    nearest.sqrt()
}

/// For each face of `net`, by its number, whether it is inside: an odd number of borders away
/// from the outside.
fn inside(net: &ConstrainedDelaunayTriangulation<Spot>, slits: &[[usize; 2]]) -> Vec<bool> {
    let mut found: Vec<Option<bool>> = vec![None; net.num_all_faces()];
    let outer = net.outer_face().fix().index();
    found[outer] = Some(false);
    let step = |edge: spade::handles::DirectedEdgeHandle<'_, Spot, (), _, _>, is_in: bool| {
        let ends = sorted(edge.vertices().map(|v| v.fix().index()));
        let is_border = edge.is_constraint_edge() && !slits.contains(&ends);
        (edge.rev().face().fix(), is_in ^ is_border)
    };
    let mut open: Vec<_> = (net.directed_edges())
        .filter(|edge| edge.face().is_outer())
        .map(|edge| step(edge, false))
        .collect();
    while let Some((face, is_in)) = open.pop() {
        let slot = &mut found[face.index()];
        if slot.is_some() {
            continue;
        }
        *slot = Some(is_in);
        if let Some(face) = net.face(face).as_inner() {
            open.extend((face.adjacent_edges()).map(|edge| step(edge, is_in)));
        }
    }
    found.into_iter().map(|is_in| is_in == Some(true)).collect()
}
