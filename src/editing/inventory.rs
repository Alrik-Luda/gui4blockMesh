//! The model's inventory: every element by kind, and the ones that belong to no block.
//!
//! The side panel's Inventory section lists the whole model from this, either by kind or
//! as a tree (region, block, face, edge, point). Elements that are in no block are what
//! blockMesh never meshes and what is easily lost: a point left over after a delete, an
//! edge or a face drawn but never extruded. They are counted and listed on their own, so
//! nothing goes missing.

use std::collections::{BTreeMap, BTreeSet};

use mesh_model::{
    BlockId, BlockMeshModel, FaceId, HEX_EDGE_CORNERS, LineId, VertexId, hex_face_loops,
};

use super::element_info::Subject;

/// Every element of a model by kind, and those in no block.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inventory {
    /// All points, in id order.
    pub points: Vec<VertexId>,
    /// All edges.
    pub lines: Vec<LineId>,
    /// All faces.
    pub faces: Vec<FaceId>,
    /// All blocks.
    pub blocks: Vec<BlockId>,
    /// Patches by name, each with its faces.
    pub patches: Vec<(String, Vec<FaceId>)>,
    /// Regions (`None`: the default region), each with its blocks, sorted by name.
    pub regions: Vec<(Option<String>, Vec<BlockId>)>,
    /// Points that are a corner of no block.
    pub loose_points: BTreeSet<VertexId>,
    /// Edges that are an edge of no block.
    pub loose_lines: BTreeSet<LineId>,
    /// Faces that are a face of no block.
    pub loose_faces: BTreeSet<FaceId>,
}

impl Inventory {
    /// The inventory of `model`. Looks edges and faces up by their points once, so it stays
    /// fast for large models (the model's own lookups go through every element).
    pub fn of(model: &BlockMeshModel) -> Self {
        let line_by_ends: BTreeMap<(VertexId, VertexId), LineId> = model
            .iter_lines()
            .map(|(id, line)| (ordered(line.start, line.end), id))
            .collect();
        let face_by_corners: BTreeMap<Vec<VertexId>, FaceId> = model
            .iter_faces()
            .map(|(id, face)| (sorted(&face.vertices), id))
            .collect();
        let mut used_points = BTreeSet::new();
        let mut used_lines: BTreeSet<LineId> = BTreeSet::new();
        let mut used_faces: BTreeSet<FaceId> = BTreeSet::new();
        let mut regions: BTreeMap<Option<String>, Vec<BlockId>> = BTreeMap::new();
        for (id, block) in model.iter_blocks() {
            used_points.extend(block.vertices);
            for [a, b] in HEX_EDGE_CORNERS {
                let ends = ordered(block.vertices[a], block.vertices[b]);
                used_lines.extend(line_by_ends.get(&ends).copied());
            }
            for corners in hex_face_loops(&block.vertices) {
                if corners.len() >= 3 {
                    used_faces.extend(face_by_corners.get(&sorted(&corners)).copied());
                }
            }
            regions.entry(block.zone.clone()).or_default().push(id);
        }
        let points: Vec<_> = model.iter_vertices().map(|(id, _)| id).collect();
        let lines: Vec<_> = model.iter_lines().map(|(id, _)| id).collect();
        let faces: Vec<_> = model.iter_faces().map(|(id, _)| id).collect();
        Self {
            loose_points: points
                .iter()
                .copied()
                .filter(|p| !used_points.contains(p))
                .collect(),
            loose_lines: lines
                .iter()
                .copied()
                .filter(|l| !used_lines.contains(l))
                .collect(),
            loose_faces: faces
                .iter()
                .copied()
                .filter(|f| !used_faces.contains(f))
                .collect(),
            points,
            lines,
            faces,
            blocks: model.iter_blocks().map(|(id, _)| id).collect(),
            patches: model
                .iter_patches()
                .map(|patch| (patch.name.clone(), patch.faces.to_vec()))
                .collect(),
            regions: regions.into_iter().collect(),
        }
    }

    /// How many elements are in no block.
    pub fn n_loose(&self) -> usize {
        self.loose_points.len() + self.loose_lines.len() + self.loose_faces.len()
    }
}

/// A node of the inventory tree that can hold others.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    /// A region (`None`: the default region).
    Region(Option<String>),
    /// A block.
    Block(BlockId),
    /// A face.
    Face(FaceId),
    /// An edge.
    Line(LineId),
    /// The branch of elements in no block.
    Loose,
}

/// The nodes to open, from the top, to reach `subject` in the tree: through the first
/// block (in id order) that holds it, or the branch of elements in no block.
pub fn path_to(model: &BlockMeshModel, subject: Subject) -> Vec<Node> {
    let region_of = |block: BlockId| Node::Region(model.block(block).and_then(|b| b.zone.clone()));
    let face_has = |face: FaceId, point: VertexId| {
        model
            .face(face)
            .is_some_and(|f| f.vertices.contains(&point))
    };
    let line_has = |line: LineId, point: VertexId| points_of_line(model, line).contains(&point);
    let first_block = |holds: &dyn Fn(BlockId) -> bool| {
        model.iter_blocks().map(|(id, _)| id).find(|id| holds(*id))
    };
    match subject {
        Subject::Block(block) => vec![region_of(block)],
        Subject::Face(face) => match first_block(&|b| faces_of_block(model, b).contains(&face)) {
            Some(block) => vec![region_of(block), Node::Block(block)],
            None => vec![Node::Loose],
        },
        Subject::Line(line) => {
            let found = model.iter_blocks().find_map(|(block, _)| {
                faces_of_block(model, block)
                    .into_iter()
                    .find(|face| lines_of_face(model, *face).contains(&line))
                    .map(|face| (block, face))
            });
            match found {
                Some((block, face)) => {
                    vec![region_of(block), Node::Block(block), Node::Face(face)]
                }
                None => vec![Node::Loose],
            }
        }
        Subject::Point(point) => {
            let found = model.iter_blocks().find_map(|(block, b)| {
                if !b.vertices.contains(&point) {
                    return None;
                }
                let face = faces_of_block(model, block)
                    .into_iter()
                    .find(|face| face_has(*face, point))?;
                let line = lines_of_face(model, face)
                    .into_iter()
                    .find(|line| line_has(*line, point))?;
                Some(vec![
                    region_of(block),
                    Node::Block(block),
                    Node::Face(face),
                    Node::Line(line),
                ])
            });
            found.unwrap_or_else(|| vec![Node::Loose])
        }
    }
}

/// The two points in id order.
fn ordered(a: VertexId, b: VertexId) -> (VertexId, VertexId) {
    (a.min(b), a.max(b))
}

/// The points sorted, to look a face up whatever its loop starts with.
fn sorted(points: &[VertexId]) -> Vec<VertexId> {
    let mut points = points.to_vec();
    points.sort();
    points
}

/// The faces of `block` that the model holds, in blockMesh's face order.
pub fn faces_of_block(model: &BlockMeshModel, block: BlockId) -> Vec<FaceId> {
    model.block(block).map_or_else(Vec::new, |block| {
        hex_face_loops(&block.vertices)
            .iter()
            .filter(|corners| corners.len() >= 3)
            .filter_map(|corners| model.find_face_by_loop(corners))
            .collect()
    })
}

/// The edges of `face` that the model holds, around its loop.
pub fn lines_of_face(model: &BlockMeshModel, face: FaceId) -> Vec<LineId> {
    model.face(face).map_or_else(Vec::new, |face| {
        let corners = &face.vertices;
        (0..corners.len())
            .filter_map(|i| model.find_line_between(corners[i], corners[(i + 1) % corners.len()]))
            .collect()
    })
}

/// The two ends of `line`.
pub fn points_of_line(model: &BlockMeshModel, line: LineId) -> Vec<VertexId> {
    model
        .line(line)
        .map_or_else(Vec::new, |line| vec![line.start, line.end])
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialects::Dialect;

    /// One box block, a ninth point no block uses, and an inlet patch on one face.
    fn box_and_stray_point() -> BlockMeshModel {
        dialects::openfoam14::OpenFoam14
            .read(
                "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1) \
                 (5 5 5)); \
                 blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1)); \
                 boundary (inlet { type patch; faces ((0 4 7 3)); });",
                &foam_dict::NoIncludes,
            )
            .unwrap()
            .model
    }

    #[test]
    fn a_box_has_every_element_once_and_the_stray_point_is_loose() {
        let model = box_and_stray_point();
        let inventory = Inventory::of(&model);
        assert_eq!(inventory.points.len(), 9);
        assert_eq!(inventory.lines.len(), 12);
        assert_eq!(inventory.faces.len(), 6);
        assert_eq!(inventory.blocks.len(), 1);
        assert_eq!(inventory.regions.len(), 1, "one default region");
        assert_eq!(inventory.patches.len(), 1);
        assert_eq!(inventory.patches[0].1.len(), 1);
        let stray = model.iter_vertices().nth(8).unwrap().0;
        assert_eq!(inventory.loose_points, BTreeSet::from([stray]));
        assert!(inventory.loose_lines.is_empty() && inventory.loose_faces.is_empty());
        assert_eq!(inventory.n_loose(), 1);
    }

    #[test]
    fn the_tree_goes_block_face_edge_point() {
        let model = box_and_stray_point();
        let block = model.iter_blocks().next().unwrap().0;
        let faces = faces_of_block(&model, block);
        assert_eq!(faces.len(), 6);
        let lines = lines_of_face(&model, faces[0]);
        assert_eq!(lines.len(), 4);
        assert_eq!(points_of_line(&model, lines[0]).len(), 2);
    }

    #[test]
    fn the_path_to_a_point_opens_region_block_face_edge_and_a_stray_point_is_loose() {
        let model = box_and_stray_point();
        let corner = model.iter_vertices().next().unwrap().0;
        let path = path_to(&model, Subject::Point(corner));
        assert_eq!(path.len(), 4);
        assert_eq!(path[0], Node::Region(None));
        let Node::Line(line) = path[3] else {
            panic!("the last node is an edge: {path:?}");
        };
        assert!(points_of_line(&model, line).contains(&corner));
        let stray = model.iter_vertices().nth(8).unwrap().0;
        assert_eq!(path_to(&model, Subject::Point(stray)), vec![Node::Loose]);
    }
}
