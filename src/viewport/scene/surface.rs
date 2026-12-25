//! The order-free key that names a block face, and which blocks use each face. The surface
//! between a face's sides (the Coons patch) is `mesh_model`'s ([`mesh_model::CoonsPatch`]).

use std::collections::HashMap;

use mesh_model::{BlockId, BlockMeshModel, HEX_FACE_CORNERS, VertexId};

/// A face's distinct corner points, sorted: the same for every block that uses the face,
/// whatever order or collapsed corners each block lists.
pub fn face_key(corners: impl IntoIterator<Item = VertexId>) -> Vec<VertexId> {
    let mut key: Vec<VertexId> = corners.into_iter().collect();
    key.sort();
    key.dedup();
    key
}

/// The blocks that use each block face, by [`face_key`], in model order. Faces collapsed to
/// a line or a point are left out. A face with two blocks lies inside the mesh.
pub fn blocks_by_face(model: &BlockMeshModel) -> HashMap<Vec<VertexId>, Vec<BlockId>> {
    let mut users: HashMap<Vec<VertexId>, Vec<BlockId>> = HashMap::new();
    for (id, block) in model.iter_blocks() {
        for corners in HEX_FACE_CORNERS {
            let key = face_key(corners.iter().map(|c| block.vertices[*c]));
            if key.len() >= 3 {
                users.entry(key).or_default().push(id);
            }
        }
    }
    users
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_has_the_same_key_whatever_order_its_corners_come_in() {
        let ids = |v: [u64; 4]| v.map(VertexId);
        assert_eq!(face_key(ids([4, 1, 2, 3])), face_key(ids([1, 2, 3, 4])));
        assert_eq!(
            face_key(ids([1, 1, 2, 3])).len(),
            3,
            "a collapsed corner counts once"
        );
    }
}
