//! Join blocks: two blocks that share a face as one.

use super::{
    commands_to_grow_patches, commands_to_shrink_patches, edge_samples, pair, patch_name_of,
};
use crate::editing::apply_to_scratch;
use glam::DVec3;
use mesh_model::compose::commands_to_add_closed_block;
use mesh_model::{
    Block, BlockId, BlockMeshModel, FaceId, Grading, GradingEntry, GradingSegment,
    HEX_EDGE_CORNERS, HEX_FACE_CORNERS, ModelCommand, VertexId,
};
use std::collections::{BTreeMap, BTreeSet};
use text_src::{Message, ReportId, report};

/// A side of a joined block, by its corners, and its patch.
type SidePatch = (Vec<VertexId>, Option<String>);

/// Two blocks sharing a face as one block: the block, the patches of its side faces (by
/// their corners), and the points of the shared face, which go.
pub(super) struct JoinedPair {
    /// The joined block.
    pub(super) block: Block,
    /// Each side face of it with the patch of its two halves.
    pub(super) side_patches: Vec<SidePatch>,
    /// The corners of the shared face.
    pub(super) shared: BTreeSet<VertexId>,
}

/// Blocks `first` and `second`, which share a face, as one (see [`commands_to_join_blocks`]).
///
/// # Errors
/// Blocks that share no face, in different regions, whose side faces lie in different
/// patches, or that would not make a sound hex.
pub(super) fn joined_pair(
    model: &BlockMeshModel,
    first: BlockId,
    second: BlockId,
) -> Result<JoinedPair, Message<ReportId>> {
    let gone = || Message::new(report::subdivide::BLOCK_GONE);
    let a = model.block(first).ok_or_else(gone)?;
    let b = model.block(second).ok_or_else(gone)?;
    if a.zone != b.zone {
        return Err(Message::new(report::subdivide::JOIN_DIFFERENT_REGIONS));
    }
    let shared = shared_points(a, b);
    let (Some(face_a), Some(face_b)) = (face_with(a, &shared), face_with(b, &shared)) else {
        return Err(Message::new(report::subdivide::JOIN_NO_SHARED_FACE));
    };
    if shared.len() != 4 {
        return Err(Message::new(report::subdivide::JOIN_FACE_NOT_QUAD));
    }
    let seam = Seam {
        model,
        a,
        b,
        face_a,
        across_b: std::array::from_fn(|corner| {
            let is_shared = HEX_FACE_CORNERS[face_a].contains(&corner);
            let same = |v: &VertexId| is_shared && *v == a.vertices[corner];
            let near = b.vertices.iter().position(same)?;
            Some((near, partner(face_b / 2, near)))
        }),
    };
    let mut block = a.clone();
    block.vertices = std::array::from_fn(|corner| {
        seam.across_b[corner].map_or(a.vertices[corner], |(_, far)| b.vertices[far])
    });
    let mut positions = [DVec3::ZERO; 8];
    for (at, id) in positions.iter_mut().zip(&block.vertices) {
        let vertex = (model.vertex(*id)).ok_or(Message::new(report::subdivide::CORNER_GONE))?;
        *at = vertex.world_position;
    }
    let quality = crate::editing::blocks::hex_quality(&positions);
    if !quality.is_some_and(|q| q > 0.0) {
        return Err(Message::new(report::subdivide::JOIN_NOT_SOUND));
    }
    // Along the joined edges the two counts add up; the other directions keep a's.
    let d_a = face_a / 2;
    block.cells[d_a] = a.cells[d_a].saturating_add(b.cells[face_b / 2]);
    block.grading = seam.grading(face_b / 2);
    let side_patches = seam.side_patches(face_b / 2, &block, &shared)?;
    Ok(JoinedPair {
        block,
        side_patches,
        shared,
    })
}

/// The points two blocks have in common.
pub(super) fn shared_points(a: &Block, b: &Block) -> BTreeSet<VertexId> {
    let of_a: BTreeSet<VertexId> = a.vertices.iter().copied().collect();
    (b.vertices.iter().copied())
        .filter(|v| of_a.contains(v))
        .collect()
}

/// The points of side `f` of a block, in the order of its corners.
pub(super) fn side_loop(block: &Block, f: usize) -> Vec<VertexId> {
    HEX_FACE_CORNERS[f]
        .iter()
        .map(|c| block.vertices[*c])
        .collect()
}

/// The side of `block` with exactly these points.
pub(super) fn face_with(block: &Block, points: &BTreeSet<VertexId>) -> Option<usize> {
    (0..6).find(|f| side_loop(block, *f).into_iter().collect::<BTreeSet<_>>() == *points)
}

/// The corner of a hex across direction `d` from `corner`.
pub(super) fn partner(d: usize, corner: usize) -> usize {
    HEX_EDGE_CORNERS[d * 4..d * 4 + 4]
        .iter()
        .find_map(|[x, y]| match corner {
            c if c == *x => Some(*y),
            c if c == *y => Some(*x),
            _ => None,
        })
        .expect("every corner has a partner in each direction")
}

/// The grading of the edge of a hex from corner `from` to corner `to`, in that direction.
pub(super) fn entry_between(
    entries: &[GradingEntry; 12],
    from: usize,
    to: usize,
) -> Option<GradingEntry> {
    (HEX_EDGE_CORNERS.iter().zip(entries)).find_map(|([x, y], entry)| {
        if (*x, *y) == (from, to) {
            Some(entry.clone())
        } else if (*x, *y) == (to, from) {
            Some(entry.reversed())
        } else {
            None
        }
    })
}

/// Where two blocks are joined.
pub(super) struct Seam<'a> {
    pub(super) model: &'a BlockMeshModel,
    pub(super) a: &'a Block,
    pub(super) b: &'a Block,
    /// The side of `a` that is shared.
    pub(super) face_a: usize,
    /// For each corner of `a` on the shared side, the corner of `b` with the same point and
    /// the one across `b` from it, which takes its place in the joined block.
    pub(super) across_b: [Option<(usize, usize)>; 8],
}

impl Seam<'_> {
    /// The grading of the joined block: along the joined edges a's part and b's part one
    /// after the other, on the side of `b` that of `b`, else that of `a`.
    fn grading(&self, d_b: usize) -> Grading {
        let (a_entries, b_entries) = (self.a.grading.edge_entries(), self.b.grading.edge_entries());
        let cells = [self.a.cells[self.face_a / 2], self.b.cells[d_b]];
        Grading::from_edge_entries(std::array::from_fn(|e| {
            let [p, q] = HEX_EDGE_CORNERS[e];
            let own = &a_entries[e];
            let joined = match (self.across_b[p], self.across_b[q]) {
                (None, None) => None,
                (Some((_, from)), Some((_, to))) => entry_between(&b_entries, from, to),
                (None, Some((near, far))) => entry_between(&b_entries, near, far).map(|other| {
                    let lengths = self.lengths(p, q, far);
                    one_after_the_other([own, &other], lengths, cells)
                }),
                (Some((near, far)), None) => entry_between(&b_entries, far, near).map(|other| {
                    let [of_a, of_b] = self.lengths(q, p, far);
                    one_after_the_other([&other, own], [of_b, of_a], [cells[1], cells[0]])
                }),
            };
            joined.unwrap_or_else(|| own.clone())
        }))
    }

    /// The lengths of the two parts of a joined edge: in `a` from corner `near` to `shared`,
    /// and in `b` on to corner `far`.
    fn lengths(&self, near: usize, shared: usize, far: usize) -> [f64; 2] {
        let length = |u: VertexId, v: VertexId| {
            edge_samples(self.model, u, v).map_or(0.0, |s| {
                s.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>()
            })
        };
        let middle = self.a.vertices[shared];
        [
            length(self.a.vertices[near], middle),
            length(middle, self.b.vertices[far]),
        ]
    }

    /// The side faces of the joined block with their patches.
    ///
    /// # Errors
    /// A side whose two halves are in different patches, or only one of them in one.
    fn side_patches(
        &self,
        d_b: usize,
        joined: &Block,
        shared: &BTreeSet<VertexId>,
    ) -> Result<Vec<SidePatch>, Message<ReportId>> {
        let patch_of = |points: &[VertexId]| {
            let face = self.model.find_face_by_loop(points)?;
            patch_name_of(self.model, face)
        };
        let mut side_patches = Vec::new();
        for f in (0..6).filter(|f| f / 2 != self.face_a / 2) {
            let of_a = side_loop(self.a, f);
            let seam: BTreeSet<&VertexId> = of_a.iter().filter(|v| shared.contains(v)).collect();
            let goes_on =
                |side: &Vec<VertexId>| seam.len() == 2 && seam.iter().all(|v| side.contains(*v));
            let of_b = (0..6)
                .filter(|f| f / 2 != d_b)
                .map(|f| side_loop(self.b, f))
                .find(goes_on)
                .unwrap_or_default();
            let (first, second) = (patch_of(&of_a), patch_of(&of_b));
            if first != second {
                let text = |patch: &Option<String>| match patch {
                    Some(name) => Message::new(report::common::AS_GIVEN).with("text", name),
                    None => Message::new(report::common::DEFAULT_PATCH),
                };
                return Err(Message::new(report::subdivide::JOIN_SIDE_SPLIT)
                    .with_text("first_patch", text(&first))
                    .with_text("second_patch", text(&second)));
            }
            side_patches.push((side_loop(joined, f), first));
        }
        Ok(side_patches)
    }
}

/// The grading of an edge made of two parts, in order, from their gradings, lengths and cell
/// counts; uniform if all cells come out alike.
pub(super) fn one_after_the_other(
    parts: [&GradingEntry; 2],
    lengths: [f64; 2],
    cells: [u32; 2],
) -> GradingEntry {
    let total_length = (lengths[0] + lengths[1]).max(f64::MIN_POSITIVE);
    let total_cells = f64::from(cells[0]) + f64::from(cells[1]);
    let mut segments: Vec<GradingSegment> = Vec::new();
    for ((part, length), n) in parts.into_iter().zip(lengths).zip(cells) {
        segments.extend(
            part.normalised_segments()
                .into_iter()
                .map(|s| GradingSegment {
                    fraction: s.fraction * length / total_length,
                    cells: s.cells * f64::from(n) / total_cells,
                    expansion: s.expansion,
                }),
        );
    }
    let is_uniform = segments.iter().all(|s| (s.expansion - 1.0).abs() < 1e-9)
        && (segments.windows(2))
            .all(|w| (w[0].fraction / w[0].cells - w[1].fraction / w[1].cells).abs() < 1e-6);
    if is_uniform {
        GradingEntry::Single(1.0)
    } else {
        GradingEntry::Multi(segments)
    }
}

/// The blocks joined in pairs across one cut (see [`commands_to_join_blocks`]): the picked
/// pair first, then every pair the cut runs on through.
///
/// # Errors
/// A block along the cut with nothing across it to join with, or one the cut cannot be
/// followed through.
pub fn join_ring(
    model: &BlockMeshModel,
    first: BlockId,
    second: BlockId,
) -> Result<Vec<(BlockId, BlockId)>, Message<ReportId>> {
    let face_corners = |block: &Block, f: usize| -> BTreeSet<VertexId> {
        side_loop(block, f).into_iter().collect()
    };
    let direction_edges = |block: &Block, d: usize| -> Vec<(VertexId, VertexId)> {
        HEX_EDGE_CORNERS[d * 4..d * 4 + 4]
            .iter()
            .map(|[x, y]| pair(block.vertices[*x], block.vertices[*y]))
            .collect()
    };
    let gone = || Message::new(report::subdivide::BLOCK_GONE);
    let a = model.block(first).ok_or_else(gone)?;
    let b = model.block(second).ok_or_else(gone)?;
    let shared = shared_points(a, b);
    let (Some(face_a), Some(face_b)) = (face_with(a, &shared), face_with(b, &shared)) else {
        return Err(Message::new(report::subdivide::JOIN_NO_SHARED_FACE));
    };
    let mut pairs = vec![(first, second)];
    let mut paired: BTreeSet<BlockId> = [first, second].into_iter().collect();
    let mut layer = shared;
    let mut across: BTreeSet<(VertexId, VertexId)> = direction_edges(a, face_a / 2)
        .into_iter()
        .chain(direction_edges(b, face_b / 2))
        .collect();
    loop {
        let mut found = None;
        for (id, block) in model.iter_blocks() {
            if paired.contains(&id) || !block.vertices.iter().any(|v| layer.contains(v)) {
                continue;
            }
            let Some(d) = (0..3).find(|d| {
                direction_edges(block, *d)
                    .iter()
                    .any(|e| across.contains(e) && (layer.contains(&e.0) || layer.contains(&e.1)))
            }) else {
                continue;
            };
            let faces: Vec<usize> = [2 * d, 2 * d + 1]
                .into_iter()
                .filter(|f| face_corners(block, *f).iter().any(|v| layer.contains(v)))
                .collect();
            let [f] = faces.as_slice() else {
                return Err(Message::new(report::subdivide::CUT_NOT_FOLLOWED));
            };
            let corners = face_corners(block, *f);
            let partner = model.iter_blocks().find(|(other, blk)| {
                *other != id && !paired.contains(other) && face_with(blk, &corners).is_some()
            });
            let Some((other, other_block)) = partner else {
                return Err(Message::new(report::subdivide::CUT_NOTHING_ACROSS));
            };
            let other_face = face_with(other_block, &corners).expect("found above");
            found = Some((
                id,
                other,
                corners,
                direction_edges(block, d)
                    .into_iter()
                    .chain(direction_edges(other_block, other_face / 2))
                    .collect::<Vec<_>>(),
            ));
            break;
        }
        let Some((c, d, corners, edges)) = found else {
            break;
        };
        pairs.push((c, d));
        paired.insert(c);
        paired.insert(d);
        layer.extend(corners);
        across.extend(edges);
    }
    let stray = model
        .iter_blocks()
        .any(|(id, blk)| !paired.contains(&id) && blk.vertices.iter().any(|v| layer.contains(v)));
    if stray {
        return Err(Message::new(report::subdivide::CUT_NOT_FOLLOWED_EVERY));
    }
    Ok(pairs)
}

/// What joining does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Joining {
    /// The commands, as one undo step.
    pub commands: Vec<ModelCommand>,
    /// The joined blocks, by their corners.
    pub blocks: Vec<[VertexId; 8]>,
}

/// The commands that join blocks `first` and `second`, which share a face, into one, and with
/// them every other pair of blocks the same cut runs through (the reverse of Subdivide): the
/// cut's points go, so no block is left with a point in the middle of its side. Cells add
/// up across the cut, the joined edges get a two-part multi-grading (uniform when the cells
/// are even), the long edges are straight.
///
/// # Errors
/// Blocks that share no face, a cut that cannot be followed or ends on one side only,
/// blocks in different regions, side faces half in one patch and half in another, a pair
/// that would not make a sound hex, or a face across the cut that belongs to no pair.
pub fn commands_to_join_blocks(
    model: &BlockMeshModel,
    first: BlockId,
    second: BlockId,
) -> Result<Joining, Message<ReportId>> {
    let pairs = join_ring(model, first, second)?;
    let joined: Vec<JoinedPair> = pairs
        .iter()
        .map(|(a, b)| joined_pair(model, *a, *b))
        .collect::<Result<_, _>>()?;
    let layer: BTreeSet<VertexId> = joined
        .iter()
        .flat_map(|j| j.shared.iter().copied())
        .collect();
    let corners_of_pairs: BTreeSet<VertexId> = pairs
        .iter()
        .flat_map(|(a, b)| [*a, *b])
        .filter_map(|id| model.block(id))
        .flat_map(|blk| blk.vertices)
        .collect();
    let stray_face = model.iter_faces().any(|(_, f)| {
        f.vertices.iter().any(|v| layer.contains(v))
            && !f.vertices.iter().all(|v| corners_of_pairs.contains(v))
    });
    if stray_face {
        return Err(Message::new(report::subdivide::JOIN_FACE_OUTSIDE));
    }
    let mut scratch = model.clone();
    let mut commands = Vec::new();
    let mut batch: Vec<ModelCommand> = pairs
        .iter()
        .flat_map(|(a, b)| [*a, *b])
        .map(|id| ModelCommand::RemoveBlock { id })
        .collect();
    let going: BTreeSet<FaceId> = model
        .iter_faces()
        .filter(|(_, f)| f.vertices.iter().any(|v| layer.contains(v)))
        .map(|(id, _)| id)
        .collect();
    batch.extend(commands_to_shrink_patches(model, &going));
    batch.extend(going.iter().map(|id| ModelCommand::RemoveFace { id: *id }));
    batch.extend(
        model
            .iter_lines()
            .filter(|(_, l)| layer.contains(&l.start) || layer.contains(&l.end))
            .map(|(id, _)| ModelCommand::RemoveLine { id }),
    );
    batch.extend(layer.iter().map(|v| ModelCommand::RemoveVertex { id: *v }));
    apply_to_scratch(&mut scratch, &batch)?;
    commands.extend(batch);
    for pair_joined in &joined {
        let added = commands_to_add_closed_block(&mut scratch, pair_joined.block.clone());
        apply_to_scratch(&mut scratch, &added)?;
        commands.extend(added);
    }
    let mut patch_faces: BTreeMap<String, Vec<FaceId>> = BTreeMap::new();
    for (loop_ids, patch) in joined.iter().flat_map(|j| j.side_patches.iter()) {
        if let (Some(name), Some(face)) = (patch, scratch.find_face_by_loop(loop_ids))
            && !scratch.is_face_internal(face)
        {
            let faces = patch_faces.entry(name.clone()).or_default();
            if !faces.contains(&face) {
                faces.push(face);
            }
        }
    }
    let batch = commands_to_grow_patches(&scratch, patch_faces);
    apply_to_scratch(&mut scratch, &batch)?;
    commands.extend(batch);
    Ok(Joining {
        commands,
        blocks: joined.iter().map(|j| j.block.vertices).collect(),
    })
}
