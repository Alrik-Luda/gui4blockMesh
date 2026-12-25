//! Blocks for the create commands: the eight corners in blockMesh's order
//! that the selection makes, shells of faces that close a block, and the cell counts blocks
//! must share.
//!
//! blockMesh's corner order: 0–3 go around the bottom face and 4–7 around the top face above
//! them, so that the local axes x1 (0→1), x2 (0→3) and x3 (0→4) are right-handed at every
//! corner; otherwise the cells come out inside out. A wedge is a hex whose x- side face is
//! collapsed to an edge: corner 3 lies on corner 0 and corner 7 on corner 4, as in
//! `hex (0 1 2 0 3 4 5 3)`.
//!
//! Blocks that share an edge must give it the same number of cells (blockMesh fails with
//! inconsistent point locations otherwise, and the check says so), so a direction of a block
//! is linked to every direction of another block that runs along one of its edges, and
//! through those to further blocks. A new block takes the counts of the directions it is
//! linked to; a changed count carries over to every direction linked to it.

use std::collections::{BTreeMap, BTreeSet};

use glam::DVec3;
use mesh_model::compose::commands_to_add_closed_block;
use mesh_model::{
    Block, BlockId, BlockMeshModel, FaceId, Grading, GradingEntry, HEX_EDGE_CORNERS, ModelCommand,
    VertexId, hex_face_loops, is_same_loop,
};

use super::create::{Corner, CreateFrame};
use super::patches::commands_to_unassign;
use text_src::{Message, ReportId, report};

/// The cell count of a new block in a direction that no neighbouring block decides.
pub const NEW_BLOCK_CELLS: u32 = 10;

/// The worst corner quality (see [`hex_quality`]) a block may have and still count as one:
/// below it the block is flat or inside out.
const QUALITY_FLOOR: f64 = 1e-6;

/// How close two qualities or alignments count as equal when choosing a corner order.
const TIE: f64 = 1e-6;

/// The neighbour of each hex corner along x1, x2 and x3.
const CORNER_NEIGHBOURS: [[usize; 3]; 8] = [
    [1, 3, 4],
    [0, 2, 5],
    [3, 1, 6],
    [2, 0, 7],
    [5, 7, 0],
    [4, 6, 1],
    [7, 5, 2],
    [6, 4, 3],
];

/// Whether each hex corner lies at the far end of x1, x2 and x3.
const CORNER_IS_FAR: [[bool; 3]; 8] = [
    [false, false, false],
    [true, false, false],
    [true, true, false],
    [false, true, false],
    [false, false, true],
    [true, false, true],
    [true, true, true],
    [false, true, true],
];

/// The worst scaled corner Jacobian of a hex with corners at `points` in blockMesh's order: 1
/// at every corner of a box, 0 or less where the hex is flat or inside out. Corners on a
/// collapsed edge are left out (a wedge keeps four). `None` if fewer than four are left.
pub fn hex_quality(points: &[DVec3; 8]) -> Option<f64> {
    let mut worst: Option<f64> = None;
    let mut n_measured = 0;
    for corner in 0..8 {
        let edges: [DVec3; 3] = std::array::from_fn(|axis| {
            let other = points[CORNER_NEIGHBOURS[corner][axis]];
            if CORNER_IS_FAR[corner][axis] {
                points[corner] - other
            } else {
                other - points[corner]
            }
        });
        let scale = edges[0].length() * edges[1].length() * edges[2].length();
        if scale <= 0.0 {
            continue;
        }
        let jacobian = edges[0].cross(edges[1]).dot(edges[2]) / scale;
        n_measured += 1;
        worst = Some(worst.map_or(jacobian, |w: f64| w.min(jacobian)));
    }
    if n_measured >= 4 { worst } else { None }
}

/// Calls `visit` with every order of `items` (Heap's algorithm).
fn for_each_order(items: &mut [usize; 8], visit: &mut impl FnMut(&[usize; 8])) {
    let mut counters = [0usize; 8];
    visit(items);
    let mut i = 1;
    while i < items.len() {
        if counters[i] < i {
            if i % 2 == 0 {
                items.swap(0, i);
            } else {
                items.swap(counters[i], i);
            }
            visit(items);
            counters[i] += 1;
            i = 1;
        } else {
            counters[i] = 0;
            i += 1;
        }
    }
}

/// Eight vertices in blockMesh's corner order: of all orders, the one with the best corners
/// ([`hex_quality`]); of equally good ones, the one whose x1, x2 and x3 run most along the
/// world's x, y and z, so a box comes out the way one would write it by hand. `None` if no
/// order makes a proper block.
pub fn order_eight(points: &[(VertexId, DVec3); 8]) -> Option<[VertexId; 8]> {
    let mut best: Option<(f64, f64, [usize; 8])> = None;
    let mut order = [0, 1, 2, 3, 4, 5, 6, 7];
    for_each_order(&mut order, &mut |order| {
        let positions = order.map(|i| points[i].1);
        let Some(quality) = hex_quality(&positions).filter(|q| *q > QUALITY_FLOOR) else {
            return;
        };
        let along = |corner: usize, axis: DVec3| {
            (positions[corner] - positions[0])
                .normalize_or_zero()
                .dot(axis)
        };
        let alignment = along(1, DVec3::X) + along(3, DVec3::Y) + along(4, DVec3::Z);
        let is_better = best.is_none_or(|(best_quality, best_alignment, _)| {
            quality > best_quality + TIE
                || (quality > best_quality - TIE && alignment > best_alignment + TIE)
        });
        if is_better {
            best = Some((quality, alignment, *order));
        }
    });
    best.map(|(_, _, order)| order.map(|i| points[i].0))
}

/// `b` (a loop of as many points as `a`) turned and maybe reversed so that each point of
/// `a` faces the point of `b` at the same place: the pairing with the least summed distance.
fn paired_loop(a: &[(VertexId, DVec3)], b: &[(VertexId, DVec3)]) -> Vec<(VertexId, DVec3)> {
    let n = b.len();
    let mut best: Option<(f64, Vec<(VertexId, DVec3)>)> = None;
    for shift in 0..n {
        for is_reversed in [false, true] {
            let candidate: Vec<(VertexId, DVec3)> = (0..n)
                .map(|i| {
                    let k = if is_reversed {
                        (shift + n - i) % n
                    } else {
                        (shift + i) % n
                    };
                    b[k]
                })
                .collect();
            let cost: f64 = a
                .iter()
                .zip(&candidate)
                .map(|(p, q)| p.1.distance(q.1))
                .sum();
            if best.as_ref().is_none_or(|(least, _)| cost < *least) {
                best = Some((cost, candidate));
            }
        }
    }
    best.map(|(_, loop_points)| loop_points).unwrap_or_default()
}

/// `hex`, or its mirror (bottom and top swapped), whichever is a proper block with corners at
/// `position`; the note otherwise.
pub(super) fn right_handed(
    hex: [VertexId; 8],
    position: impl Fn(VertexId) -> Option<DVec3>,
) -> Result<[VertexId; 8], Message<ReportId>> {
    let mirrored = [
        hex[4], hex[5], hex[6], hex[7], hex[0], hex[1], hex[2], hex[3],
    ];
    for candidate in [hex, mirrored] {
        let positions: Option<Vec<DVec3>> = candidate.iter().map(|id| position(*id)).collect();
        let is_proper = positions
            .and_then(|p| <[DVec3; 8]>::try_from(p).ok())
            .and_then(|p| hex_quality(&p))
            .is_some_and(|q| q > QUALITY_FLOOR);
        if is_proper {
            return Ok(candidate);
        }
    }
    Err(Message::new(report::blocks::NOT_A_BLOCK))
}

/// `loop_ids` turned (and reversed if needed) to start with `first` followed by `second`;
/// `None` if they are not neighbours in it.
fn starting_with(
    loop_ids: &[VertexId],
    first: VertexId,
    second: VertexId,
) -> Option<Vec<VertexId>> {
    let n = loop_ids.len();
    let at = loop_ids.iter().position(|v| *v == first)?;
    if loop_ids[(at + 1) % n] == second {
        Some((0..n).map(|i| loop_ids[(at + i) % n]).collect())
    } else if loop_ids[(at + n - 1) % n] == second {
        Some((0..n).map(|i| loop_ids[(at + n - i) % n]).collect())
    } else {
        None
    }
}

/// The block between two faces (each as its loop with positions): two quads apart, a box
/// (corners paired nearest); two quads sharing an edge, a wedge with that edge as its spine;
/// two triangles apart, a wedge. Not yet oriented.
fn block_from_two_faces(
    a: &[(VertexId, DVec3)],
    b: &[(VertexId, DVec3)],
) -> Result<[VertexId; 8], Message<ReportId>> {
    let shared: Vec<VertexId> = a
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| b.iter().any(|(other, _)| other == id))
        .collect();
    let ids = |points: &[(VertexId, DVec3)]| -> Vec<VertexId> {
        points.iter().map(|(id, _)| *id).collect()
    };
    match (a.len(), b.len(), shared.as_slice()) {
        (4, 4, []) => {
            let top = ids(&paired_loop(a, b));
            Ok([
                a[0].0, a[1].0, a[2].0, a[3].0, top[0], top[1], top[2], top[3],
            ])
        }
        (3, 3, []) => {
            let top = ids(&paired_loop(a, b));
            Ok([
                a[0].0, a[1].0, a[2].0, a[0].0, top[0], top[1], top[2], top[0],
            ])
        }
        (4, 4, [p, q]) => {
            let (Some(first), Some(second)) = (
                starting_with(&ids(a), *p, *q),
                starting_with(&ids(b), *p, *q),
            ) else {
                return Err(Message::new(report::blocks::QUADS_SHARE_CORNERS));
            };
            Ok([*p, first[3], second[3], *p, *q, first[2], second[2], *q])
        }
        (_, _, [_]) => Err(Message::new(report::blocks::FACES_TOUCH_AT_POINT)),
        _ => Err(Message::new(report::blocks::TWO_FACES_RULE)),
    }
}

/// The block a closed shell of faces bounds (each face as its loop): six quads around eight
/// corners, a box; three quads and two triangles around six corners, a wedge. Not yet
/// oriented.
pub(super) fn block_from_shell(
    loops: &[Vec<VertexId>],
) -> Result<[VertexId; 8], Message<ReportId>> {
    let sides = side_counts(loops);
    if sides.values().any(|n| *n != 2) {
        return Err(Message::new(report::blocks::FACES_NOT_CLOSED));
    }
    let corners: BTreeSet<VertexId> = loops.iter().flatten().copied().collect();
    let neighbour_outside = |corner: VertexId, base: &[VertexId]| -> Option<VertexId> {
        let mut outside = sides.keys().filter_map(|(a, b)| {
            let other = if *a == corner {
                *b
            } else if *b == corner {
                *a
            } else {
                return None;
            };
            (!base.contains(&other)).then_some(other)
        });
        let found = outside.next()?;
        outside.next().is_none().then_some(found)
    };
    let quads: Vec<&Vec<VertexId>> = loops.iter().filter(|l| l.len() == 4).collect();
    let triangles: Vec<&Vec<VertexId>> = loops.iter().filter(|l| l.len() == 3).collect();
    let hex = match (quads.len(), triangles.len(), corners.len()) {
        (6, 0, 8) => {
            let bottom = quads[0];
            let top: Option<Vec<VertexId>> = bottom
                .iter()
                .map(|c| neighbour_outside(*c, bottom))
                .collect();
            let top = top.ok_or_else(|| Message::new(report::blocks::NOT_A_BLOCK))?;
            [
                bottom[0], bottom[1], bottom[2], bottom[3], top[0], top[1], top[2], top[3],
            ]
        }
        (3, 2, 6) if !triangles[0].iter().any(|c| triangles[1].contains(c)) => {
            let first = triangles[0];
            let other: Option<Vec<VertexId>> =
                first.iter().map(|c| neighbour_outside(*c, first)).collect();
            let other = other.ok_or_else(|| Message::new(report::blocks::NOT_A_BLOCK))?;
            [
                first[0], first[1], first[2], first[0], other[0], other[1], other[2], other[0],
            ]
        }
        _ => {
            return Err(Message::new(report::blocks::SHELL_RULE));
        }
    };
    let faces_of_hex: Vec<Vec<VertexId>> = hex_face_loops(&hex)
        .into_iter()
        .filter(|l| l.len() >= 3)
        .collect();
    let is_the_shell = faces_of_hex.len() == loops.len()
        && faces_of_hex
            .iter()
            .all(|face| loops.iter().any(|l| is_same_loop(l, face)));
    if is_the_shell {
        Ok(hex)
    } else {
        Err(Message::new(report::blocks::NOT_A_BLOCK))
    }
}

/// The corners of an axis-aligned box of the default size around the placement point, in
/// blockMesh's order with x1, x2 and x3 along the world's x, y and z.
fn box_corners(frame: &CreateFrame) -> [DVec3; 8] {
    let size = frame.size;
    let origin = frame.point - DVec3::splat(size / 2.0);
    let at = |x: f64, y: f64, z: f64| origin + DVec3::new(x, y, z) * size;
    [
        at(0.0, 0.0, 0.0),
        at(1.0, 0.0, 0.0),
        at(1.0, 1.0, 0.0),
        at(0.0, 1.0, 0.0),
        at(0.0, 0.0, 1.0),
        at(1.0, 0.0, 1.0),
        at(1.0, 1.0, 1.0),
        at(0.0, 1.0, 1.0),
    ]
}

/// The corners of a new block (Create block, `Alt+B`) in blockMesh's order, from the selected
/// `points` (with their positions) and the picked `faces` (each as its loop; their corners
/// are among `points`): nothing selected, an axis-aligned box of the default size around the
/// placement point; eight vertices, ordered by [`order_eight`]; two quads apart, the box
/// between them (corners paired nearest); two quads sharing an edge, a wedge with that edge
/// as its spine; two triangles apart, a wedge; six quads, or three quads and two triangles,
/// closing a shell, the block they bound. Turned right-handed. Otherwise the note to show.
pub fn plan_block(
    points: &[(VertexId, DVec3)],
    faces: &[Vec<VertexId>],
    frame: &CreateFrame,
) -> Result<[Corner; 8], Message<ReportId>> {
    let position = |id: VertexId| points.iter().find(|(p, _)| *p == id).map(|(_, at)| *at);
    if faces.is_empty() {
        return match points.len() {
            0 => Ok(box_corners(frame).map(Corner::New)),
            8 => {
                let eight: [(VertexId, DVec3); 8] = points.try_into().expect("eight points");
                order_eight(&eight)
                    .map(|ids| ids.map(Corner::Existing))
                    .ok_or_else(|| Message::new(report::blocks::NOT_A_BLOCK))
            }
            n => Err(Message::new(report::blocks::NEEDS_EIGHT_POINTS).with_text(
                "points",
                Message::new(report::count::VERTICES_ARE).with("n", n),
            )),
        };
    }
    let with_positions = |loop_ids: &Vec<VertexId>| -> Option<Vec<(VertexId, DVec3)>> {
        loop_ids
            .iter()
            .map(|id| position(*id).map(|at| (*id, at)))
            .collect()
    };
    let Some(loops) = faces.iter().map(with_positions).collect::<Option<Vec<_>>>() else {
        return Err(Message::new(report::blocks::NOT_A_BLOCK));
    };
    let hex = match loops.as_slice() {
        [a, b] => block_from_two_faces(a, b)?,
        _ if (5..=6).contains(&faces.len()) => block_from_shell(faces)?,
        _ => {
            return Err(Message::new(report::blocks::NEEDS_FACING_FACES).with_text(
                "faces",
                Message::new(report::count::FACES_ARE).with("n", faces.len()),
            ));
        }
    };
    right_handed(hex, position).map(|hex| hex.map(Corner::Existing))
}

/// A closed shell of faces that includes `face` and bounds a box (six quads) or a wedge
/// (three quads and two triangles), if the model has one that no block uses yet: what
/// joining automatically turns into a block. Found by adding, for one open edge after the
/// other, a face of the model on it.
pub fn shell_around(model: &BlockMeshModel, face: FaceId) -> Option<Vec<Vec<VertexId>>> {
    let start = model.face(face)?.vertices.clone();
    let loops: Vec<(FaceId, Vec<VertexId>)> = model
        .iter_faces()
        .filter(|(id, f)| *id != face && (3..=4).contains(&f.vertices.len()))
        .map(|(id, f)| (id, f.vertices.clone()))
        .collect();
    let mut chosen = vec![start];
    let found = extend_shell(&loops, &mut chosen, &mut BTreeSet::new());
    let shell = found.then_some(chosen)?;
    let hex = block_from_shell(&shell).ok()?;
    let key: BTreeSet<VertexId> = hex.iter().copied().collect();
    let corners: Vec<VertexId> = key.into_iter().collect();
    let is_taken = model.find_block_by_corners(&corners).is_some();
    (!is_taken).then_some(shell)
}

/// The sides of `loops`, each from the lower to the higher id, with how many of the loops
/// have it.
fn side_counts(loops: &[Vec<VertexId>]) -> BTreeMap<(VertexId, VertexId), usize> {
    let mut counts: BTreeMap<(VertexId, VertexId), usize> = BTreeMap::new();
    for loop_ids in loops {
        let n = loop_ids.len();
        for i in 0..n {
            let (a, b) = (loop_ids[i], loop_ids[(i + 1) % n]);
            *counts.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    counts
}

/// Grows `chosen` into a closed shell of at most six faces from `loops`: picks an edge that
/// one chosen face has alone and tries each face on it. True when the shell closes.
fn extend_shell(
    loops: &[(FaceId, Vec<VertexId>)],
    chosen: &mut Vec<Vec<VertexId>>,
    used: &mut BTreeSet<FaceId>,
) -> bool {
    let counts = side_counts(chosen);
    if counts.values().any(|n| *n > 2) {
        return false;
    }
    let Some((&(a, b), _)) = counts.iter().find(|(_, n)| **n == 1) else {
        return (5..=6).contains(&chosen.len());
    };
    if chosen.len() >= 6 {
        return false;
    }
    for (id, loop_ids) in loops {
        let n = loop_ids.len();
        let has_side = (0..n).any(|i| {
            let (p, q) = (loop_ids[i], loop_ids[(i + 1) % n]);
            (p.min(q), p.max(q)) == (a, b)
        });
        if !has_side || used.contains(id) {
            continue;
        }
        used.insert(*id);
        chosen.push(loop_ids.clone());
        if extend_shell(loops, chosen, used) {
            return true;
        }
        chosen.pop();
        used.remove(id);
    }
    false
}

/// The commands that create the block with `vertices` (in blockMesh's order) together with
/// every edge and face it lacks, with the cell counts and grading of the blocks it shares
/// edges with ([`settings_for_new_block`]). Its faces that another block uses already become
/// internal, so they leave their patches. Allocates ids from `model` but changes none of its
/// elements.
pub fn commands_to_add_block(
    model: &mut BlockMeshModel,
    vertices: [VertexId; 8],
    default_cells: u32,
) -> Vec<ModelCommand> {
    commands_to_add_block_with(model, vertices, default_cells, None)
}

/// [`commands_to_add_block`], with `cells_along_x3` cells along the block's x3 direction
/// when given, whatever its neighbours have there (a revolve's segments).
pub fn commands_to_add_block_with(
    model: &mut BlockMeshModel,
    vertices: [VertexId; 8],
    default_cells: u32,
    cells_along_x3: Option<u32>,
) -> Vec<ModelCommand> {
    let now_internal: Vec<(FaceId, bool)> = hex_face_loops(&vertices)
        .iter()
        .filter(|loop_ids| loop_ids.len() >= 3)
        .filter_map(|loop_ids| model.find_face_by_loop(loop_ids))
        .filter(|face| !model.find_blocks_using_face(*face).is_empty())
        .map(|face| (face, true))
        .collect();
    let unassign = commands_to_unassign(model, &now_internal).commands;
    let (mut cells, grading) = settings_for_new_block(model, &vertices, default_cells);
    if let Some(n) = cells_along_x3 {
        cells[2] = n;
    }
    let block = Block {
        vertices,
        cells,
        grading,
        zone: None,
        name: None,
    };
    let mut commands = commands_to_add_closed_block(model, block);
    commands.extend(unassign);
    commands
}

/// Where a block direction stands among the directions it must agree with: its group, and
/// whether it runs against the group's first direction (its grading is then reversed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DirectionLink {
    /// The group.
    group: usize,
    /// True if the direction runs the other way than the group's first direction.
    is_reversed: bool,
}

/// For every block (its corners, by index in `corner_sets`) and direction, the group of block
/// directions it must share a cell count and grading with: directions running along a
/// common edge, directly or through other blocks, with which way each runs.
fn direction_links(corner_sets: &[[VertexId; 8]]) -> Vec<[DirectionLink; 3]> {
    /// The group of `node` and whether it runs against the group's first node.
    fn find(parent: &mut [usize], flip: &mut [bool], node: usize) -> (usize, bool) {
        if parent[node] == node {
            return (node, false);
        }
        let (root, flip_of_parent) = find(parent, flip, parent[node]);
        flip[node] ^= flip_of_parent;
        parent[node] = root;
        (root, flip[node])
    }
    let n_nodes = corner_sets.len() * 3;
    let mut parent: Vec<usize> = (0..n_nodes).collect();
    let mut flip = vec![false; n_nodes];
    let mut first_user: BTreeMap<(VertexId, VertexId), (usize, bool)> = BTreeMap::new();
    for (block, corners) in corner_sets.iter().enumerate() {
        for (edge, [start, end]) in HEX_EDGE_CORNERS.iter().enumerate() {
            let (a, b) = (corners[*start], corners[*end]);
            if a == b {
                continue;
            }
            let node = block * 3 + edge / 4;
            let is_downward = a > b;
            match first_user.get(&(a.min(b), a.max(b))) {
                Some(&(other, other_is_downward)) => {
                    let (root_a, flip_a) = find(&mut parent, &mut flip, other);
                    let (root_b, flip_b) = find(&mut parent, &mut flip, node);
                    if root_a != root_b {
                        parent[root_b] = root_a;
                        flip[root_b] = flip_a ^ flip_b ^ other_is_downward ^ is_downward;
                    }
                }
                None => {
                    first_user.insert((a.min(b), a.max(b)), (node, is_downward));
                }
            }
        }
    }
    (0..corner_sets.len())
        .map(|block| {
            [0, 1, 2].map(|direction| {
                let (group, is_reversed) = find(&mut parent, &mut flip, block * 3 + direction);
                DirectionLink { group, is_reversed }
            })
        })
        .collect()
}

/// `entry`, reversed if `is_reversed`.
fn turned(entry: &GradingEntry, is_reversed: bool) -> GradingEntry {
    if is_reversed {
        entry.reversed()
    } else {
        entry.clone()
    }
}

/// The blocks of `model` that have to agree with one with `corners` in some direction: those
/// on its edges, those on the edges of theirs in the same direction, and so on; with their
/// ids, in order.
fn blocks_linked_to(model: &BlockMeshModel, corners: &[VertexId; 8]) -> Vec<(BlockId, Block)> {
    let pair = |corners: &[VertexId; 8], [a, b]: [usize; 2]| (corners[a], corners[b]);
    let mut open: Vec<(VertexId, VertexId)> =
        HEX_EDGE_CORNERS.map(|edge| pair(corners, edge)).to_vec();
    let mut seen: BTreeSet<(VertexId, VertexId)> = BTreeSet::new();
    let mut found: BTreeSet<BlockId> = BTreeSet::new();
    while let Some((a, b)) = open.pop() {
        if a == b || !seen.insert((a.min(b), a.max(b))) {
            continue;
        }
        for id in model.blocks_at(a) {
            let Some(block) = model.block(id) else {
                continue;
            };
            for (edge, ends) in HEX_EDGE_CORNERS.iter().enumerate() {
                let (c, d) = pair(&block.vertices, *ends);
                if (c, d) == (a, b) || (c, d) == (b, a) {
                    found.insert(id);
                    let first = edge / 4 * 4;
                    open.extend(
                        (HEX_EDGE_CORNERS[first..first + 4].iter())
                            .map(|edge| pair(&block.vertices, *edge)),
                    );
                }
            }
        }
    }
    (found.into_iter())
        .filter_map(|id| Some((id, model.block(id)?.clone())))
        .collect()
}

/// The cell counts and grading of a new block with `corners`. An edge it shares with an
/// existing block takes that block's grading of it (reversed if it runs the other way); a
/// direction takes the count of an existing block it is linked to, and its edges that share
/// nothing take the grading of a shared edge of the same direction, else of a linked
/// direction. What nothing decides is `default_cells` cells (the preference, by default
/// [`NEW_BLOCK_CELLS`]), uniform.
pub fn settings_for_new_block(
    model: &BlockMeshModel,
    corners: &[VertexId; 8],
    default_cells: u32,
) -> ([u32; 3], Grading) {
    let blocks = blocks_linked_to(model, corners);
    let mut entries: [Option<GradingEntry>; 12] = Default::default();
    for (edge, [start, end]) in HEX_EDGE_CORNERS.iter().enumerate() {
        let (a, b) = (corners[*start], corners[*end]);
        if a == b {
            continue;
        }
        entries[edge] = blocks.iter().find_map(|(_, block)| {
            HEX_EDGE_CORNERS
                .iter()
                .enumerate()
                .find_map(|(other, [s, t])| {
                    let (c, d) = (block.vertices[*s], block.vertices[*t]);
                    let entry = block.grading.entry_for_edge(other);
                    if (c, d) == (a, b) {
                        Some(entry.clone())
                    } else if (c, d) == (b, a) {
                        Some(entry.reversed())
                    } else {
                        None
                    }
                })
        });
    }
    let mut corner_sets: Vec<[VertexId; 8]> = blocks.iter().map(|(_, b)| b.vertices).collect();
    corner_sets.push(*corners);
    let links = direction_links(&corner_sets);
    let new_links = links[blocks.len()];
    let linked = |direction: usize| -> Option<(usize, usize)> {
        let wanted = new_links[direction].group;
        links[..blocks.len()]
            .iter()
            .enumerate()
            .find_map(|(i, block_links)| {
                (0..3)
                    .find(|d| block_links[*d].group == wanted)
                    .map(|d| (i, d))
            })
    };
    let mut cells = [default_cells.max(1); 3];
    for direction in 0..3 {
        let from_link = linked(direction);
        if let Some((i, d)) = from_link {
            cells[direction] = blocks[i].1.cells[d];
        }
        let own = entries[direction * 4..direction * 4 + 4]
            .iter()
            .flatten()
            .next()
            .cloned();
        let fallback = own.or_else(|| {
            from_link.map(|(i, d)| {
                let along_group = turned(
                    blocks[i].1.grading.entry_for_edge(d * 4),
                    links[i][d].is_reversed,
                );
                turned(&along_group, new_links[direction].is_reversed)
            })
        });
        for entry in &mut entries[direction * 4..direction * 4 + 4] {
            if entry.is_none() {
                *entry = Some(fallback.clone().unwrap_or(GradingEntry::Single(1.0)));
            }
        }
    }
    let entries = entries.map(|e| e.unwrap_or(GradingEntry::Single(1.0)));
    (cells, Grading::from_edge_entries(entries))
}

/// The blocks that change when `block` gets the counts `cells` and, in each direction where
/// `gradings` has one, that grading on all four of its edges; with their new form. Every
/// direction linked to one of `block`'s takes its count and grading (reversed where it runs
/// the other way), so shared edges keep agreeing. An error when two of `block`'s own
/// directions are linked but given different values, or the block is gone.
pub fn block_changes(
    model: &BlockMeshModel,
    block: BlockId,
    cells: [u32; 3],
    gradings: &[Option<GradingEntry>; 3],
) -> Result<Vec<(BlockId, Block)>, Message<ReportId>> {
    let Some(own) = model.block(block) else {
        return Err(Message::new(report::blocks::BLOCK_GONE));
    };
    let blocks = blocks_linked_to(model, &own.vertices);
    let Some(target) = blocks.iter().position(|(id, _)| *id == block) else {
        return Err(Message::new(report::blocks::BLOCK_GONE));
    };
    let corner_sets: Vec<[VertexId; 8]> = blocks.iter().map(|(_, b)| b.vertices).collect();
    let links = direction_links(&corner_sets);
    let linked_message = |a: usize, b: usize, id: ReportId| {
        Message::new(id).with("first", a + 1).with("second", b + 1)
    };
    let mut wanted_cells: BTreeMap<usize, (usize, u32)> = BTreeMap::new();
    let mut wanted_grading: BTreeMap<usize, (usize, GradingEntry)> = BTreeMap::new();
    for direction in 0..3 {
        let link = links[target][direction];
        if let Some((other, count)) = wanted_cells.insert(link.group, (direction, cells[direction]))
            && count != cells[direction]
        {
            return Err(linked_message(
                other,
                direction,
                report::blocks::LINKED_NEED_SAME_CELLS,
            ));
        }
        if let Some(entry) = &gradings[direction] {
            let along_group = turned(entry, link.is_reversed);
            if let Some((other, earlier)) =
                wanted_grading.insert(link.group, (direction, along_group.clone()))
                && !earlier.is_close_to(&along_group)
            {
                return Err(linked_message(
                    other,
                    direction,
                    report::blocks::LINKED_NEED_SAME_GRADING,
                ));
            }
        }
    }
    let mut changes = Vec::new();
    for (i, (id, old)) in blocks.iter().enumerate() {
        let mut new = old.clone();
        let mut entries = old.grading.edge_entries();
        for direction in 0..3 {
            let link = links[i][direction];
            if let Some((_, count)) = wanted_cells.get(&link.group) {
                new.cells[direction] = *count;
            }
            if let Some((_, along_group)) = wanted_grading.get(&link.group) {
                let entry = turned(along_group, link.is_reversed);
                for edge in &mut entries[direction * 4..direction * 4 + 4] {
                    *edge = entry.clone();
                }
            }
        }
        new.grading = Grading::from_edge_entries(entries);
        if new != *old {
            changes.push((*id, new));
        }
    }
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mesh_model::Vertex;

    fn v(id: u64) -> VertexId {
        VertexId(id)
    }

    /// The unit cube's corners in blockMesh's order, ids 0–7.
    fn cube() -> [(VertexId, DVec3); 8] {
        let at = [
            (0.0, 0.0, 0.0),
            (1.0, 0.0, 0.0),
            (1.0, 1.0, 0.0),
            (0.0, 1.0, 0.0),
            (0.0, 0.0, 1.0),
            (1.0, 0.0, 1.0),
            (1.0, 1.0, 1.0),
            (0.0, 1.0, 1.0),
        ];
        std::array::from_fn(|i| (v(i as u64), DVec3::new(at[i].0, at[i].1, at[i].2)))
    }

    fn frame() -> CreateFrame {
        CreateFrame {
            right: DVec3::X,
            up: DVec3::Y,
            forward: -DVec3::Z,
            cursor_ray: None,
            point: DVec3::ZERO,
            size: 2.0,
            plane_axes: None,
        }
    }

    fn existing(corners: [Corner; 8]) -> [VertexId; 8] {
        corners.map(|c| match c {
            Corner::Existing(id) => id,
            Corner::New(at) => panic!("expected an existing vertex, got one at {at}"),
        })
    }

    #[test]
    fn a_box_is_good_at_every_corner_and_its_mirror_is_inside_out() {
        let points = cube().map(|(_, at)| at);
        assert!((hex_quality(&points).unwrap() - 1.0).abs() < 1e-12);
        let mirrored = [
            points[4], points[5], points[6], points[7], points[0], points[1], points[2], points[3],
        ];
        assert!(hex_quality(&mirrored).unwrap() < 0.0);
        let wedge = [
            points[0], points[1], points[2], points[0], points[4], points[5], points[6], points[4],
        ];
        assert!(
            hex_quality(&wedge).unwrap() > 0.0,
            "four corners are measured"
        );
    }

    #[test]
    fn eight_vertices_in_any_order_come_out_in_blockmesh_order_along_the_axes() {
        let shuffled = {
            let c = cube();
            [c[6], c[1], c[3], c[4], c[0], c[7], c[2], c[5]]
        };
        assert_eq!(
            order_eight(&shuffled).unwrap(),
            [0, 1, 2, 3, 4, 5, 6, 7].map(v),
            "the hand-written order"
        );
        let flat: [(VertexId, DVec3); 8] =
            std::array::from_fn(|i| (v(i as u64), DVec3::new(i as f64, (i % 3) as f64, 0.0)));
        assert!(order_eight(&flat).is_none());
    }

    #[test]
    fn two_faces_make_a_box_or_a_wedge_and_others_a_note() {
        let c = cube();
        let points: Vec<(VertexId, DVec3)> = c.to_vec();
        let bottom = vec![v(0), v(1), v(2), v(3)];
        let top_turned = vec![v(6), v(7), v(4), v(5)];
        let hex = existing(plan_block(&points, &[bottom.clone(), top_turned], &frame()).unwrap());
        let positions = hex.map(|id| c[id.0 as usize].1);
        assert!(hex_quality(&positions).unwrap() > 0.99, "{hex:?}");
        assert_eq!(&hex[..4], &[v(0), v(1), v(2), v(3)]);

        let front = vec![v(0), v(1), v(5), v(4)];
        let wedge = existing(plan_block(&points, &[bottom.clone(), front], &frame()).unwrap());
        let distinct: BTreeSet<VertexId> = wedge.iter().copied().collect();
        assert_eq!(distinct.len(), 6, "a wedge: {wedge:?}");
        assert_eq!(wedge[0], wedge[3]);
        assert_eq!(wedge[4], wedge[7]);

        let triangles = [vec![v(0), v(1), v(2)], vec![v(4), v(5), v(6)]];
        let prism = existing(plan_block(&points, &triangles, &frame()).unwrap());
        assert_eq!(prism.iter().collect::<BTreeSet<_>>().len(), 6);

        let touching = [
            bottom.clone(),
            vec![v(2), v(6), v(7), v(3)]
                .into_iter()
                .rev()
                .take(4)
                .collect(),
        ];
        assert!(
            plan_block(&points, &touching, &frame()).is_ok(),
            "they share an edge"
        );
        let at_a_point = [bottom, vec![v(2), v(5), v(6), v(7)]];
        assert!(plan_block(&points, &at_a_point, &frame()).is_err());
    }

    #[test]
    fn a_closed_shell_of_six_quads_or_three_quads_and_two_triangles_makes_a_block() {
        let c = cube();
        let points: Vec<(VertexId, DVec3)> = c.to_vec();
        let ids: [VertexId; 8] = c.map(|(id, _)| id);
        let shell: Vec<Vec<VertexId>> = hex_face_loops(&ids).to_vec();
        let hex = existing(plan_block(&points, &shell, &frame()).unwrap());
        assert_eq!(hex.iter().collect::<BTreeSet<_>>().len(), 8);
        assert!(plan_block(&points, &shell[..5], &frame()).is_err(), "open");

        let wedge_ids = [v(0), v(1), v(2), v(0), v(4), v(5), v(6), v(4)];
        let wedge_shell: Vec<Vec<VertexId>> = hex_face_loops(&wedge_ids)
            .into_iter()
            .filter(|l| l.len() >= 3)
            .collect();
        assert_eq!(wedge_shell.len(), 5);
        let wedge = existing(plan_block(&points, &wedge_shell, &frame()).unwrap());
        assert_eq!(wedge.iter().collect::<BTreeSet<_>>().len(), 6);
    }

    #[test]
    fn nothing_selected_gives_an_axis_aligned_box_around_the_placement_point() {
        let corners = plan_block(&[], &[], &frame()).unwrap();
        let positions = corners.map(|c| match c {
            Corner::New(at) => at,
            Corner::Existing(_) => panic!("new corners expected"),
        });
        assert_eq!(positions[0], DVec3::splat(-1.0));
        assert_eq!(positions[6], DVec3::splat(1.0));
        assert!((hex_quality(&positions).unwrap() - 1.0).abs() < 1e-12);
    }

    /// A model with the blocks given by their corner positions; returns it and the block ids.
    fn model_with_blocks(
        blocks: &[[DVec3; 8]],
        cells: &[[u32; 3]],
    ) -> (BlockMeshModel, Vec<BlockId>) {
        let mut model = BlockMeshModel::new();
        let mut ids = Vec::new();
        let mut known: Vec<(DVec3, VertexId)> = Vec::new();
        for (corners, counts) in blocks.iter().zip(cells) {
            let vertices = corners.map(|at| {
                if let Some((_, id)) = known.iter().find(|(p, _)| *p == at) {
                    return *id;
                }
                let id = model.allocate_vertex_id();
                ModelCommand::add_vertex(id, Vertex::at(at))
                    .apply(&mut model)
                    .unwrap();
                known.push((at, id));
                id
            });
            let block = Block {
                vertices,
                cells: *counts,
                grading: Grading::uniform(),
                zone: None,
                name: None,
            };
            for command in commands_to_add_closed_block(&mut model, block) {
                command.apply(&mut model).unwrap();
            }
            ids.push(model.iter_blocks().last().unwrap().0);
        }
        (model, ids)
    }

    fn unit_box_at(x: f64) -> [DVec3; 8] {
        cube().map(|(_, at)| at + DVec3::X * x)
    }

    #[test]
    fn counts_carry_over_shared_edges_block_after_block() {
        let (model, ids) = model_with_blocks(
            &[unit_box_at(0.0), unit_box_at(1.0), unit_box_at(2.0)],
            &[[4, 5, 6], [7, 5, 6], [8, 5, 6]],
        );
        let counts = |changes: Vec<(BlockId, Block)>| -> Vec<(BlockId, [u32; 3])> {
            changes.into_iter().map(|(id, b)| (id, b.cells)).collect()
        };
        let keep = [None, None, None];
        let changes = block_changes(&model, ids[0], [4, 9, 6], &keep).unwrap();
        assert_eq!(
            counts(changes),
            [
                (ids[0], [4, 9, 6]),
                (ids[1], [7, 9, 6]),
                (ids[2], [8, 9, 6])
            ],
            "y runs along the shared faces of the whole row; x is each block's own"
        );
        assert_eq!(
            counts(block_changes(&model, ids[1], [3, 5, 6], &keep).unwrap()),
            [(ids[1], [3, 5, 6])]
        );

        let new_corners = {
            let mut scratch = model.clone();
            unit_box_at(3.0).map(|at| {
                let found = scratch
                    .iter_vertices()
                    .find(|(_, vertex)| vertex.world_position == at)
                    .map(|(id, _)| id);
                found.unwrap_or_else(|| scratch.allocate_vertex_id())
            })
        };
        assert_eq!(
            settings_for_new_block(&model, &new_corners, NEW_BLOCK_CELLS).0,
            [NEW_BLOCK_CELLS, 5, 6]
        );
    }

    #[test]
    fn grading_carries_over_shared_edges_reversed_where_they_run_the_other_way() {
        let (model, ids) = model_with_blocks(
            &[unit_box_at(0.0), unit_box_at(1.0)],
            &[[4, 5, 6], [7, 5, 6]],
        );
        let graded = [None, Some(GradingEntry::Single(3.0)), None];
        let changes = block_changes(&model, ids[0], [4, 5, 6], &graded).unwrap();
        assert_eq!(changes.len(), 2, "the neighbour along y follows");
        for (_, block) in &changes {
            assert_eq!(block.grading.entry_for_edge(4), &GradingEntry::Single(3.0));
        }
        let mut after = model.clone();
        for (id, block) in changes {
            ModelCommand::set_block(id, block)
                .apply(&mut after)
                .unwrap();
        }

        // A block on top of the first, written with its corners turned half way round, sees
        // the y edges the other way.
        let top = unit_box_at(0.0).map(|at| at + DVec3::Z);
        let ids_of = |m: &mut BlockMeshModel, positions: [DVec3; 8]| -> [VertexId; 8] {
            positions.map(|at| {
                let found = m
                    .iter_vertices()
                    .find(|(_, v)| v.world_position == at)
                    .map(|(id, _)| id);
                found.unwrap_or_else(|| {
                    let id = m.allocate_vertex_id();
                    ModelCommand::add_vertex(id, Vertex::at(at))
                        .apply(m)
                        .unwrap();
                    id
                })
            })
        };
        let mut scratch = after.clone();
        let straight = ids_of(&mut scratch, top);
        let (_, grading) = settings_for_new_block(&scratch, &straight, NEW_BLOCK_CELLS);
        assert_eq!(grading.entry_for_edge(4), &GradingEntry::Single(3.0));
        let turned_round = [
            straight[2],
            straight[3],
            straight[0],
            straight[1],
            straight[6],
            straight[7],
            straight[4],
            straight[5],
        ];
        let (_, grading) = settings_for_new_block(&scratch, &turned_round, NEW_BLOCK_CELLS);
        assert!(
            grading
                .entry_for_edge(4)
                .is_close_to(&GradingEntry::Single(1.0 / 3.0))
        );
        assert_eq!(
            grading.entry_for_edge(8),
            &GradingEntry::Single(1.0),
            "z is free"
        );
    }
}
