//! What the side panel's Element section shows about one element: the elements it is made
//! of (down), the ones it is part of (up), its measures, and the edits typed into it.
//!
//! The whole family is listed both ways: a point is part of edges, faces, blocks, patches and
//! regions; a block is made of faces, edges and points and is part of a region and patches.
//! Lengths along a block direction are the mean of its four edges' corner-to-corner lengths
//! (a curved edge's bulge does not count), and a typed length moves the far corners of
//! those edges along them, each edge keeping its near end.

use std::collections::BTreeSet;

use glam::DVec3;
use mesh_model::{
    BlockId, BlockMeshModel, FaceId, GradingEntry, HEX_EDGE_CORNERS, LineId, ModelCommand,
    VertexId, hex_face_loops,
};

use super::transform::commands_to_move;

/// The element the section is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    /// A point.
    Point(VertexId),
    /// An edge.
    Line(LineId),
    /// A face.
    Face(FaceId),
    /// A block.
    Block(BlockId),
}

/// Elements related to a subject, by kind; each list sorted and without repeats.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Related {
    /// Points.
    pub points: Vec<VertexId>,
    /// Edges.
    pub lines: Vec<LineId>,
    /// Faces.
    pub faces: Vec<FaceId>,
    /// Blocks.
    pub blocks: Vec<BlockId>,
    /// Patches, by name.
    pub patches: Vec<String>,
    /// Regions; `None` is the default region.
    pub regions: Vec<Option<String>>,
}

/// A subject's family: what it is made of and what it is part of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Family {
    /// Made of (down).
    pub down: Related,
    /// Part of (up), and for a block its neighbours (blocks sharing a face).
    pub up: Related,
}

/// The cells along an edge, as the first block that has the edge holds them.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeMesh {
    /// The block.
    pub block: BlockId,
    /// Its direction the edge runs in (0 to 2: x1 to x3).
    pub direction: usize,
    /// Cells along the edge.
    pub cells: u32,
    /// The edge's grading, seen from the block's direction.
    pub grading: GradingEntry,
}

/// The block edges `(a, b)` (corner indices) of `corners` that join points `p` and `q`.
fn block_edges_joining(corners: &[VertexId; 8], p: VertexId, q: VertexId) -> Vec<usize> {
    HEX_EDGE_CORNERS
        .iter()
        .enumerate()
        .filter(|(_, [a, b])| {
            let (a, b) = (corners[*a], corners[*b]);
            (a == p && b == q) || (a == q && b == p)
        })
        .map(|(index, _)| index)
        .collect()
}

/// The patch that holds `face`, if any.
fn patch_of(model: &BlockMeshModel, face: FaceId) -> Option<String> {
    model
        .iter_patches()
        .find(|patch| patch.faces.contains(&face))
        .map(|patch| patch.name.clone())
}

/// Sorts and drops repeats in every list of `related`.
fn tidy(mut related: Related) -> Related {
    related.points.sort();
    related.points.dedup();
    related.lines.sort();
    related.lines.dedup();
    related.faces.sort();
    related.faces.dedup();
    related.blocks.sort();
    related.blocks.dedup();
    related.patches.sort();
    related.patches.dedup();
    related.regions.sort();
    related.regions.dedup();
    related
}

/// Adds the patches of `faces` and the regions of `blocks` to `related`.
fn add_patches_and_regions(model: &BlockMeshModel, related: &mut Related) {
    for face in related.faces.clone() {
        related.patches.extend(patch_of(model, face));
    }
    for block in related.blocks.clone() {
        if let Some(block) = model.block(block) {
            related.regions.push(block.zone.clone());
        }
    }
}

/// The family of `subject` in `model`.
pub fn family_of(model: &BlockMeshModel, subject: Subject) -> Family {
    let lines_of_loop = |corners: &[VertexId]| -> Vec<LineId> {
        (0..corners.len())
            .filter_map(|i| model.find_line_between(corners[i], corners[(i + 1) % corners.len()]))
            .collect()
    };
    let faces_of_block = |id: BlockId| -> Vec<FaceId> {
        model.block(id).map_or_else(Vec::new, |block| {
            hex_face_loops(&block.vertices)
                .iter()
                .filter(|face| face.len() >= 3)
                .filter_map(|face| model.find_face_by_loop(face))
                .collect()
        })
    };
    let mut down = Related::default();
    let mut up = Related::default();
    match subject {
        Subject::Point(p) => {
            up.lines = model
                .iter_lines()
                .filter(|(_, line)| line.start == p || line.end == p)
                .map(|(id, _)| id)
                .collect();
            up.faces = model
                .iter_faces()
                .filter(|(_, face)| face.vertices.contains(&p))
                .map(|(id, _)| id)
                .collect();
            up.blocks = model
                .iter_blocks()
                .filter(|(_, block)| block.vertices.contains(&p))
                .map(|(id, _)| id)
                .collect();
        }
        Subject::Line(id) => {
            let Some(line) = model.line(id) else {
                return Family::default();
            };
            let (a, b) = (line.start, line.end);
            down.points = vec![a, b];
            up.faces = model
                .iter_faces()
                .filter(|(_, face)| {
                    let n = face.vertices.len();
                    (0..n).any(|i| {
                        let (p, q) = (face.vertices[i], face.vertices[(i + 1) % n]);
                        (p == a && q == b) || (p == b && q == a)
                    })
                })
                .map(|(id, _)| id)
                .collect();
            up.blocks = model
                .iter_blocks()
                .filter(|(_, block)| !block_edges_joining(&block.vertices, a, b).is_empty())
                .map(|(id, _)| id)
                .collect();
        }
        Subject::Face(id) => {
            let Some(face) = model.face(id) else {
                return Family::default();
            };
            down.points = face.vertices.clone();
            down.lines = lines_of_loop(&face.vertices);
            up.blocks = model.find_blocks_using_face(id);
            up.patches.extend(patch_of(model, id));
        }
        Subject::Block(id) => {
            let Some(block) = model.block(id) else {
                return Family::default();
            };
            down.points = block.vertices.to_vec();
            down.lines = HEX_EDGE_CORNERS
                .iter()
                .filter_map(|[a, b]| {
                    model.find_line_between(block.vertices[*a], block.vertices[*b])
                })
                .collect();
            down.faces = faces_of_block(id);
            // Its patches through its faces; its neighbours share a face with it.
            for face in &down.faces {
                up.patches.extend(patch_of(model, *face));
                up.blocks.extend(
                    model
                        .find_blocks_using_face(*face)
                        .into_iter()
                        .filter(|other| *other != id),
                );
            }
            up.regions.push(block.zone.clone());
        }
    }
    if !matches!(subject, Subject::Block(_)) {
        add_patches_and_regions(model, &mut up);
    }
    Family {
        down: tidy(down),
        up: tidy(up),
    }
}

/// The cells and grading along edge `id`, from the first block that has it.
pub fn edge_mesh(model: &BlockMeshModel, id: LineId) -> Option<EdgeMesh> {
    let line = model.line(id)?;
    model.iter_blocks().find_map(|(block_id, block)| {
        let edge = *block_edges_joining(&block.vertices, line.start, line.end).first()?;
        let direction = edge / 4;
        Some(EdgeMesh {
            block: block_id,
            direction,
            cells: block.cells[direction],
            grading: block.grading.edge_entries()[edge].clone(),
        })
    })
}

/// The position of point `id`.
fn position(model: &BlockMeshModel, id: VertexId) -> Option<DVec3> {
    model.vertex(id).map(|v| v.world_position)
}

/// A block's length along each direction (x1, x2, x3), in metres: the mean of its four
/// edges' corner-to-corner lengths.
pub fn block_lengths(model: &BlockMeshModel, id: BlockId) -> Option<[f64; 3]> {
    let block = model.block(id)?;
    let mut lengths = [0.0; 3];
    for (direction, length) in lengths.iter_mut().enumerate() {
        let mut sum = 0.0;
        for [a, b] in &HEX_EDGE_CORNERS[direction * 4..direction * 4 + 4] {
            sum +=
                position(model, block.vertices[*a])?.distance(position(model, block.vertices[*b])?);
        }
        *length = sum / 4.0;
    }
    Some(lengths)
}

/// The commands that move point `id` to `to` (metres).
pub fn commands_to_place_point(
    model: &BlockMeshModel,
    id: VertexId,
    to: DVec3,
) -> Vec<ModelCommand> {
    let Some(at) = position(model, id) else {
        return Vec::new();
    };
    commands_to_move(model, &BTreeSet::from([id]), to - at)
}

/// The commands that move block `id` as a whole so that its point 0 lands on `to`.
pub fn commands_to_place_block(
    model: &BlockMeshModel,
    id: BlockId,
    to: DVec3,
) -> Vec<ModelCommand> {
    let Some(block) = model.block(id) else {
        return Vec::new();
    };
    let Some(at) = position(model, block.vertices[0]) else {
        return Vec::new();
    };
    let corners: BTreeSet<VertexId> = block.vertices.iter().copied().collect();
    commands_to_move(model, &corners, to - at)
}

/// The commands that make block `id` `length` metres long along `direction`: each of the
/// four edges along it keeps its near corner and moves its far one along the edge. Edges of
/// no length (a collapsed block) are left alone.
pub fn commands_to_set_block_length(
    model: &BlockMeshModel,
    id: BlockId,
    direction: usize,
    length: f64,
) -> Vec<ModelCommand> {
    let Some(block) = model.block(id) else {
        return Vec::new();
    };
    if direction > 2 || !(length > 0.0 && length.is_finite()) {
        return Vec::new();
    }
    let mut moved = BTreeSet::new();
    let mut commands = Vec::new();
    for [a, b] in &HEX_EDGE_CORNERS[direction * 4..direction * 4 + 4] {
        let (near, far) = (block.vertices[*a], block.vertices[*b]);
        let (Some(p), Some(q)) = (position(model, near), position(model, far)) else {
            continue;
        };
        let now = p.distance(q);
        if now <= 0.0 || near == far || !moved.insert(far) {
            continue;
        }
        let target = p + (q - p) * (length / now);
        commands.extend(commands_to_move(model, &BTreeSet::from([far]), target - q));
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;

    /// Two blocks side by side, x 0..1 and 1..2, y 0..1, z 0..1.
    fn two_blocks() -> BlockMeshModel {
        dialects::openfoam14::OpenFoam14
            .read(
                "vertices ((0 0 0) (1 0 0) (2 0 0) (0 1 0) (1 1 0) (2 1 0) \
                 (0 0 1) (1 0 1) (2 0 1) (0 1 1) (1 1 1) (2 1 1)); \
                 blocks (hex (0 1 4 3 6 7 10 9) (2 3 4) simpleGrading (1 1 1) \
                 hex (1 2 5 4 7 8 11 10) (5 3 4) simpleGrading (2 1 1)); \
                 boundary (inlet { type patch; faces ((0 6 9 3)); });",
                &foam_dict::NoIncludes,
            )
            .unwrap()
            .model
    }

    fn point(model: &BlockMeshModel, index: usize) -> VertexId {
        model.iter_vertices().nth(index).unwrap().0
    }

    fn run(model: &mut BlockMeshModel, commands: Vec<ModelCommand>) {
        mesh_model::History::new()
            .execute(model, "test", commands)
            .unwrap();
    }

    #[test]
    fn a_shared_point_is_part_of_both_blocks_and_their_patches() {
        let model = two_blocks();
        // (1 0 0): on the face between the blocks.
        let family = family_of(&model, Subject::Point(point(&model, 1)));
        assert_eq!(family.up.blocks.len(), 2);
        assert!(family.up.lines.len() >= 4);
        assert!(family.down.points.is_empty());
        assert_eq!(family.up.regions, vec![None], "the default region");
        // (0 0 0) is a corner of the inlet face.
        let family = family_of(&model, Subject::Point(point(&model, 0)));
        assert_eq!(family.up.patches, vec!["inlet".to_string()]);
    }

    #[test]
    fn a_block_is_made_of_eight_points_twelve_edges_six_faces_and_has_a_neighbour() {
        let model = two_blocks();
        let (first, _) = model.iter_blocks().next().unwrap();
        let family = family_of(&model, Subject::Block(first));
        assert_eq!(family.down.points.len(), 8);
        assert_eq!(family.down.lines.len(), 12);
        assert_eq!(family.down.faces.len(), 6);
        assert_eq!(family.up.blocks.len(), 1, "the block beside it");
        assert_eq!(family.up.patches, vec!["inlet".to_string()]);
    }

    #[test]
    fn an_edge_knows_its_cells_and_grading() {
        let model = two_blocks();
        let line = model
            .find_line_between(point(&model, 1), point(&model, 2))
            .unwrap();
        let mesh = edge_mesh(&model, line).unwrap();
        assert_eq!((mesh.direction, mesh.cells), (0, 5));
        assert_eq!(mesh.grading, GradingEntry::Single(2.0));
        let family = family_of(&model, Subject::Line(line));
        assert_eq!(family.down.points.len(), 2);
        assert_eq!(family.up.blocks.len(), 1);
        assert_eq!(family.up.faces.len(), 2);
    }

    #[test]
    fn a_typed_length_and_position_size_and_place_a_block() {
        let mut model = two_blocks();
        let (first, _) = model.iter_blocks().next().unwrap();
        assert_eq!(block_lengths(&model, first), Some([1.0, 1.0, 1.0]));
        let commands = commands_to_set_block_length(&model, first, 1, 2.5);
        run(&mut model, commands);
        let lengths = block_lengths(&model, first).unwrap();
        assert!((lengths[1] - 2.5).abs() < 1e-12, "{lengths:?}");
        assert!(
            (lengths[0] - 1.0).abs() < 1e-12,
            "x1 untouched: {lengths:?}"
        );
        let commands = commands_to_place_block(&model, first, DVec3::new(0.0, 0.0, -1.0));
        run(&mut model, commands);
        let p0 = model.block(first).unwrap().vertices[0];
        assert_eq!(
            model.vertex(p0).unwrap().world_position,
            DVec3::new(0.0, 0.0, -1.0)
        );
    }
}
