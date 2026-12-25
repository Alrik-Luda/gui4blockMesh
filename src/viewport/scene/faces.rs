//! The faces of the model as small quads for drawing.
//!
//! A face is bounded by four lines, some curved. Its surface is filled in with a Coons patch
//! ([`CoonsPatch`]), so curved faces (a pipe wall) look curved. A face with three corners is
//! a quad collapsed onto one corner and is filled the same way with one side of zero length.

use std::collections::HashMap;

use glam::DVec3;
use mesh_model::{BlockMeshModel, FaceId, VertexId};

use super::surface::{blocks_by_face, face_key};
use mesh_model::{CoonsPatch, Polyline};

/// Most divisions of a face side; finer curves are resampled to this many.
const MAX_FACE_DIVISIONS: usize = 24;
/// Divisions of each side of a face that is drawn on the geometry it is projected onto, at
/// least: a face with four straight sides still has to bend onto its surface.
const PROJECTED_FACE_DIVISIONS: usize = 12;

/// Puts a face's grid of points onto the geometry the face is projected onto: the points
/// (`n.0` by `n.1`, point `(i, j)` at `i + j * n.0`) go in, the projected ones come out;
/// `None` if there is no surface to project onto.
pub type GridProjection<'a> =
    dyn Fn(&[DVec3], (usize, usize)) -> Option<std::sync::Arc<Vec<DVec3>>> + 'a;

/// What a face is to the mesh, which decides its colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FaceRole {
    /// An external face in the patch at this position of the dictionary's patch order.
    Patch(usize),
    /// An external face in no patch: it goes to the default patch, the dictionary's
    /// `defaultPatch` or, without one, blockMesh's `defaultFaces` (type `empty`). One
    /// catch-all, as in blockMesh.
    DefaultPatch,
    /// A face shared by two blocks, inside the mesh.
    Internal,
    /// A face no block uses (made with Create face, or left over): not a block face, so it
    /// is not written as one.
    Loose,
    /// The faces of every patch in this patch group. Only legend rows stand for a group; a
    /// face itself always has one of the roles above.
    Group(String),
}

/// What the scene needs to know about a face before drawing it.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceInfo {
    /// Its role, which decides its colour.
    pub role: FaceRole,
    /// For a face of exactly one block: the middle of that block. Its normals are turned to
    /// point away from it (outwards), so the surface view can skip faces turned away from the
    /// eye.
    pub owner_centre: Option<DVec3>,
}

/// One small quad of a face's surface.
#[derive(Clone, Copy, Debug)]
pub struct SurfaceCell {
    /// Corners in metres, in order around the quad (the last two may coincide).
    pub corners: [DVec3; 4],
    /// Unit normal, or zero for a degenerate quad. Outwards for a face of one block.
    pub normal: DVec3,
}

/// A face ready to draw.
#[derive(Clone, Debug)]
pub struct SceneFace {
    /// The face in the model.
    pub id: FaceId,
    /// Its corner points as the face lists them (three for a collapsed face).
    pub corners: Vec<VertexId>,
    /// Its role, which decides its colour.
    pub role: FaceRole,
    /// Its surface as small quads.
    pub cells: Vec<SurfaceCell>,
    /// Its boundary as one closed polyline, for the hover outline.
    pub outline: Vec<DVec3>,
    /// True if its normals point outwards, so it is seen only from the front.
    pub is_one_sided: bool,
    /// Its surface in its own coordinates, for patterns that move with it (the hatch of an
    /// implied face).
    pub patch: CoonsPatch,
}

/// A patch as the legend lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchSummary {
    /// Patch name.
    pub name: String,
    /// Type word as in the dictionary, for example `wall`.
    pub type_word: String,
    /// How many faces it has.
    pub n_faces: usize,
    /// The patch groups it is in.
    pub groups: Vec<String>,
    /// The partner a coupled or mapped type names (`region/patch` for another region).
    pub partner: Option<String>,
    /// The other sides of the non-conformal couples it is in.
    pub non_conformal_partners: Vec<String>,
}

/// The patches of `model` in the order they are written: the stored order first, then the
/// rest by name.
pub fn patches_in_order(model: &BlockMeshModel) -> Vec<PatchSummary> {
    let order = &model.settings().patch_order;
    let mut patches: Vec<_> = model.iter_patches().collect();
    patches.sort_by_key(|p| {
        (
            order
                .iter()
                .position(|name| *name == p.name)
                .unwrap_or(usize::MAX),
            p.name.clone(),
        )
    });
    patches
        .into_iter()
        .map(|p| PatchSummary {
            name: p.name.clone(),
            groups: p.groups.clone(),
            type_word: p.patch_type.type_word().to_string(),
            partner: p.patch_type.neighbour_patch().map(|partner| {
                match p.patch_type.neighbour_region() {
                    Some(region) => format!("{region}/{partner}"),
                    None => partner.to_string(),
                }
            }),
            non_conformal_partners: model
                .settings()
                .non_conformal
                .partners_of(&p.name)
                .map(str::to_string)
                .collect(),
            n_faces: p.faces.iter().filter(|f| model.face(**f).is_some()).count(),
        })
        .collect()
}

/// The middle of a block: the mean of its distinct corners.
fn block_centre(model: &BlockMeshModel, corners: &[VertexId; 8]) -> Option<DVec3> {
    let mut distinct = corners.to_vec();
    distinct.sort();
    distinct.dedup();
    let positions: Option<Vec<DVec3>> = distinct
        .iter()
        .map(|v| model.vertex(*v).map(|p| p.world_position))
        .collect();
    let positions = positions?;
    Some(positions.iter().sum::<DVec3>() / positions.len() as f64)
}

/// The role and owning block of every face of `model`, given the patch order from
/// [`patches_in_order`].
pub fn face_infos(model: &BlockMeshModel, patches: &[PatchSummary]) -> HashMap<FaceId, FaceInfo> {
    let users = blocks_by_face(model);
    let mut patch_of: HashMap<FaceId, usize> = HashMap::new();
    for (index, summary) in patches.iter().enumerate() {
        if let Some(patch) = model.patch(&summary.name) {
            for face in &patch.faces {
                patch_of.entry(*face).or_insert(index);
            }
        }
    }
    model
        .iter_faces()
        .map(|(id, face)| {
            let blocks = users
                .get(&face_key(face.vertices.iter().copied()))
                .map_or(&[][..], Vec::as_slice);
            let n_using = blocks.len();
            let centre = blocks
                .first()
                .and_then(|b| model.block(*b))
                .and_then(|b| block_centre(model, &b.vertices));
            let role = match patch_of.get(&id) {
                Some(index) => FaceRole::Patch(*index),
                None if n_using == 0 => FaceRole::Loose,
                None if n_using >= 2 => FaceRole::Internal,
                None => FaceRole::DefaultPatch,
            };
            let owner_centre = if n_using == 1 { centre } else { None };
            (id, FaceInfo { role, owner_centre })
        })
        .collect()
}

/// Divisions of the opposite sides `a` and `b`: as many as the finer one has pieces.
fn divisions_of(a: &Polyline, b: &Polyline) -> usize {
    a.n_pieces().max(b.n_pieces()).clamp(1, MAX_FACE_DIVISIONS)
}

/// [`tessellate_onto`] without a projection.
#[cfg(test)]
fn tessellate(sides: [Vec<DVec3>; 4]) -> Vec<SurfaceCell> {
    tessellate_onto(sides, None)
}

/// Fills the surface bounded by four sides with a Coons patch. `sides[i]` runs from corner
/// `i` to corner `i + 1` (the last from corner 3 back to corner 0). The grid of points is
/// then put onto the geometry by `projection`, if there is one (a finer grid is used for
/// it, so a flat face can bend).
pub fn tessellate_onto(
    sides: [Vec<DVec3>; 4],
    projection: Option<&GridProjection>,
) -> Vec<SurfaceCell> {
    let [bottom, right, top_backwards, left_backwards] = sides.map(Polyline::new);
    let least = if projection.is_some() {
        PROJECTED_FACE_DIVISIONS
    } else {
        1
    };
    let n_u = divisions_of(&bottom, &top_backwards).max(least);
    let n_v = divisions_of(&right, &left_backwards).max(least);
    let Some(patch) = CoonsPatch::new(
        bottom,
        right,
        top_backwards.reversed(),
        left_backwards.reversed(),
    ) else {
        return Vec::new();
    };
    let at = |i: usize, j: usize| i + j * (n_u + 1);
    let mut grid: Vec<DVec3> = Vec::with_capacity((n_u + 1) * (n_v + 1));
    for j in 0..=n_v {
        for i in 0..=n_u {
            grid.push(patch.point(i as f64 / n_u as f64, j as f64 / n_v as f64));
        }
    }
    if let Some(projected) = projection.and_then(|project| project(&grid, (n_u + 1, n_v + 1)))
        && projected.len() == grid.len()
    {
        grid.clone_from(&projected);
    }
    let mut cells = Vec::with_capacity(n_u * n_v);
    for i in 0..n_u {
        for j in 0..n_v {
            let corners = [
                grid[at(i, j)],
                grid[at(i + 1, j)],
                grid[at(i + 1, j + 1)],
                grid[at(i, j + 1)],
            ];
            let normal = (corners[2] - corners[0])
                .cross(corners[3] - corners[1])
                .normalize_or_zero();
            cells.push(SurfaceCell { corners, normal });
        }
    }
    cells
}

/// Builds a [`SceneFace`] from its corner loop and a way to get the sampled side between
/// two corners (from the first to the second). A face projected onto geometry is put onto
/// it by `projection`.
pub fn build_face(
    id: FaceId,
    info: FaceInfo,
    loop_ids: &[VertexId],
    side_between: impl Fn(VertexId, VertexId) -> Vec<DVec3>,
    projection: Option<&GridProjection>,
) -> Option<SceneFace> {
    let corners: [VertexId; 4] = match *loop_ids {
        [a, b, c] => [a, b, c, c],
        [a, b, c, d] => [a, b, c, d],
        _ => return None,
    };
    let sides: [Vec<DVec3>; 4] = std::array::from_fn(|i| {
        let (from, to) = (corners[i], corners[(i + 1) % 4]);
        side_between(from, to)
    });
    if sides.iter().any(Vec::is_empty) {
        return None;
    }
    let mut outline: Vec<DVec3> = Vec::new();
    for side in &sides {
        outline.extend(side.iter().skip(usize::from(!outline.is_empty())));
    }
    let patch = CoonsPatch::new(
        Polyline::new(sides[0].clone()),
        Polyline::new(sides[1].clone()),
        Polyline::new(sides[2].clone()).reversed(),
        Polyline::new(sides[3].clone()).reversed(),
    )?;
    // The face's distinct corners, for which way it faces (below).
    let corner_points: Vec<DVec3> = (0..4)
        .filter(|i| corners[..*i].iter().all(|c| *c != corners[*i]))
        .map(|i| sides[i][0])
        .collect();
    let mut cells = tessellate_onto(sides, projection);
    if let Some(owner_centre) = info.owner_centre {
        // The mean of the face's distinct corners, as the owner's centre is the mean of the
        // block's: the curved sides would pull a mean of the outline off by their bulge,
        // which on a thin block can be more than the block is thick, and turn the face the
        // wrong way.
        let face_centre = corner_points.iter().sum::<DVec3>() / corner_points.len().max(1) as f64;
        let mean_normal: DVec3 = cells.iter().map(|c| c.normal).sum();
        if mean_normal.dot(face_centre - owner_centre) < 0.0 {
            for cell in &mut cells {
                cell.normal = -cell.normal;
            }
        }
    }
    Some(SceneFace {
        id,
        corners: loop_ids.to_vec(),
        role: info.role,
        cells,
        outline,
        is_one_sided: info.owner_centre.is_some(),
        patch,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(a: DVec3, b: DVec3) -> Vec<DVec3> {
        vec![a, b]
    }

    #[test]
    fn a_flat_square_with_straight_sides_is_one_cell() {
        let [a, b, c, d] = [DVec3::ZERO, DVec3::X, DVec3::X + DVec3::Y, DVec3::Y];
        let cells = tessellate([
            straight(a, b),
            straight(b, c),
            straight(c, d),
            straight(d, a),
        ]);
        assert_eq!(cells.len(), 1);
        assert_eq!(cells[0].corners, [a, b, c, d]);
        assert!((cells[0].normal - DVec3::Z).length() < 1e-12);
    }

    #[test]
    fn a_curved_side_bends_the_surface_and_meets_the_straight_sides() {
        let [a, b, c, d] = [DVec3::ZERO, DVec3::X, DVec3::X + DVec3::Y, DVec3::Y];
        let bulge: Vec<DVec3> = (0..=8)
            .map(|k| {
                let t = k as f64 / 8.0;
                DVec3::new(t, 0.0, (std::f64::consts::PI * t).sin() * 0.25)
            })
            .collect();
        let cells = tessellate([bulge, straight(b, c), straight(c, d), straight(d, a)]);
        assert_eq!(cells.len(), 8);
        let middle_of_curved_side = cells[4].corners[0];
        assert!((middle_of_curved_side.z - 0.25).abs() < 1e-9);
        assert_eq!(cells.last().unwrap().corners[2], c);
    }

    #[test]
    fn a_collapsed_face_has_no_cells_outside_its_triangle() {
        let [a, b, c] = [DVec3::ZERO, DVec3::X, DVec3::Y];
        let face = build_face(
            FaceId(0),
            FaceInfo {
                role: FaceRole::Patch(0),
                owner_centre: None,
            },
            &[VertexId(0), VertexId(1), VertexId(2)],
            |from, to| {
                let at = |v: VertexId| [a, b, c][v.0 as usize];
                straight(at(from), at(to))
            },
            None,
        )
        .unwrap();
        for cell in &face.cells {
            for corner in cell.corners {
                assert!(
                    corner.x >= -1e-12 && corner.y >= -1e-12 && corner.x + corner.y <= 1.0 + 1e-12
                );
            }
        }
        assert_eq!(face.outline.first(), face.outline.last());
    }

    #[test]
    fn a_flat_face_is_one_cell_turned_away_from_its_block() {
        let [a, b, c, d] = [DVec3::ZERO, DVec3::X, DVec3::X + DVec3::Y, DVec3::Y];
        let at = |v: VertexId| [a, b, c, d][v.0 as usize];
        let face = build_face(
            FaceId(0),
            FaceInfo {
                role: FaceRole::DefaultPatch,
                owner_centre: Some(DVec3::new(0.5, 0.5, -0.5)),
            },
            &[VertexId(0), VertexId(1), VertexId(2), VertexId(3)],
            |from, to| straight(at(from), at(to)),
            None,
        )
        .unwrap();
        assert_eq!(face.cells.len(), 1);
        assert!(
            face.cells.iter().all(|c| c.normal.z > 0.99),
            "normals point away from the block below"
        );
    }

    #[test]
    fn a_curved_face_of_a_thin_block_is_turned_away_from_it_however_far_its_sides_bulge() {
        // The face lies at z = 0 with sides that bulge up by 0.25; its block is above it,
        // and only 0.2 thick: its centre at z = 0.1 is below the middle of the bulging
        // outline, so only the corners tell the sides apart.
        let [a, b, c, d] = [DVec3::ZERO, DVec3::X, DVec3::X + DVec3::Y, DVec3::Y];
        let at = |v: VertexId| [a, b, c, d][v.0 as usize];
        let bulging = |from: DVec3, to: DVec3| -> Vec<DVec3> {
            (0..=8)
                .map(|k| {
                    let t = k as f64 / 8.0;
                    from.lerp(to, t) + DVec3::Z * (std::f64::consts::PI * t).sin() * 0.25
                })
                .collect()
        };
        let face = build_face(
            FaceId(0),
            FaceInfo {
                role: FaceRole::DefaultPatch,
                owner_centre: Some(DVec3::new(0.5, 0.5, 0.1)),
            },
            &[VertexId(0), VertexId(1), VertexId(2), VertexId(3)],
            |from, to| bulging(at(from), at(to)),
            None,
        )
        .unwrap();
        let mean: DVec3 = face.cells.iter().map(|c| c.normal).sum();
        assert!(
            mean.z < 0.0,
            "normals point down, away from the block above"
        );
    }

    #[test]
    fn a_projected_face_is_cut_finer_and_its_points_go_where_the_projection_puts_them() {
        let [a, b, c, d] = [DVec3::ZERO, DVec3::X, DVec3::X + DVec3::Y, DVec3::Y];
        let sides = || {
            [
                straight(a, b),
                straight(b, c),
                straight(c, d),
                straight(d, a),
            ]
        };
        // A projection that lifts every point onto a dome over the square.
        let dome = |points: &[DVec3], n: (usize, usize)| {
            assert_eq!(points.len(), n.0 * n.1);
            let lifted = points
                .iter()
                .map(|p| DVec3::new(p.x, p.y, p.x * (1.0 - p.x) + p.y * (1.0 - p.y)))
                .collect();
            Some(std::sync::Arc::new(lifted))
        };
        let cells = tessellate_onto(sides(), Some(&dome));
        assert_eq!(
            cells.len(),
            PROJECTED_FACE_DIVISIONS * PROJECTED_FACE_DIVISIONS
        );
        let highest = cells
            .iter()
            .flat_map(|cell| cell.corners)
            .map(|p| p.z)
            .fold(0.0, f64::max);
        assert!((highest - 0.5).abs() < 1e-12, "the middle of the dome");
        // Without a surface to project onto the face stays as it is.
        let none = |_: &[DVec3], _: (usize, usize)| None;
        let flat = tessellate_onto(sides(), Some(&none));
        assert!(
            flat.iter()
                .flat_map(|cell| cell.corners)
                .all(|p| p.z == 0.0)
        );
    }
}
