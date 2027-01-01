//! What the patches say about the faces at the boundary: which directions the case is solved
//! in, and which faces of cyclic patches lie opposite each other.

use std::collections::BTreeMap;

use dialects::openfoam14::coupled_checks::worked_out_transform;
use glam::{DQuat, DVec3};
use mesh_model::{BlockMeshModel, CoupleTransform, FaceId, Patch, PatchType, VertexId};

use crate::block::Grid;
use crate::face::FaceShape;
use crate::mesh::{Mesh, Side};

/// How far a face may lie from its counterpart, as a share of its size.
const FACE_SHARE: f64 = 0.25;

/// A component of a direction below this counts as none (`polyMesh::calcDirections`).
const NO_COMPONENT: f64 = 1.0e-6;

/// What blockMesh calls the patch of the faces that are in none.
const DEFAULT_NAME: &str = "defaultFaces";

/// One face at the boundary: the side of a block, and its place there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OuterFace {
    pub(crate) side: Side,
    pub(crate) place: [usize; 2],
}

/// Two cyclic patches.
#[derive(Clone, Debug)]
pub(crate) struct Couple {
    /// The faces that are one, that of the patch that comes first before its counterpart.
    pub(crate) faces: Vec<[OuterFace; 2]>,
    /// Carries the second side onto the first.
    pub(crate) transform: CoupleTransform,
}

/// The boundary of the mesh.
#[derive(Clone, Debug)]
pub(crate) struct Boundary {
    /// The sides of blocks at the boundary whose faces are not coupled.
    pub(crate) plain: Vec<Side>,
    /// The coupled ones.
    pub(crate) couples: Vec<Couple>,
    /// Whether the case has extent in each direction: false across `empty` and `wedge` patches.
    pub(crate) is_solved: [bool; 3],
}

/// `point` carried by `transform`, as OpenFOAM carries the neighbour's side over.
pub(crate) fn carry(transform: &CoupleTransform, point: DVec3) -> DVec3 {
    match *transform {
        CoupleTransform::Rotational {
            axis,
            centre,
            angle_degrees: Some(angle),
        } => {
            let turn = DQuat::from_axis_angle(axis.normalize_or_zero(), angle.to_radians());
            centre + turn * (point - centre)
        }
        CoupleTransform::Translational {
            separation: Some(separation),
        } => point + separation,
        _ => point,
    }
}

/// True if nothing about `transform` is left to be worked out.
fn is_complete(transform: &CoupleTransform) -> bool {
    match transform {
        CoupleTransform::Automatic => false,
        CoupleTransform::None => true,
        CoupleTransform::Rotational { angle_degrees, .. } => angle_degrees.is_some(),
        CoupleTransform::Translational { separation } => separation.is_some(),
    }
}

/// The transform of a cyclic patch and the name of its partner.
fn coupling(patch: &Patch) -> Option<(&CoupleTransform, &str)> {
    match &patch.patch_type {
        PatchType::Cyclic {
            neighbour_patch,
            transform,
        }
        | PatchType::CyclicSlip {
            neighbour_patch,
            transform,
        } => Some((transform, neighbour_patch)),
        _ => None,
    }
}

impl Boundary {
    /// The boundary of `mesh`, the mesh of `model`.
    pub(crate) fn of(model: &BlockMeshModel, mesh: &Mesh) -> Self {
        let mut patch_of: BTreeMap<FaceId, &Patch> = BTreeMap::new();
        for patch in model.iter_patches() {
            patch_of.extend(patch.faces.iter().map(|id| (*id, patch)));
        }
        let patch_at = |corners: &[VertexId; 4]| {
            let mut points = corners.to_vec();
            points.dedup();
            if points.len() > 1 && points.first() == points.last() {
                points.pop();
            }
            patch_of.get(&model.find_face_by_loop(&points)?).copied()
        };
        // Faces in no patch go to the default one, which can be among the patches too.
        let default = model.settings().default_patch.as_ref();
        let default_patch = model.patch(default.map_or(DEFAULT_NAME, |patch| &patch.name));
        let mut by_patch: BTreeMap<Option<&str>, Vec<Side>> = BTreeMap::new();
        for (side, corners) in &mesh.outer {
            let patch = patch_at(corners).or(default_patch);
            let name = patch.map(|patch| patch.name.as_str());
            by_patch.entry(name).or_default().push(*side);
        }
        let mut couples = Vec::new();
        let mut coupled: Vec<&str> = Vec::new();
        for patch in model.iter_patches() {
            let Some((_, partner)) = coupling(patch) else {
                continue;
            };
            let partner = model.patch(partner).filter(|other| {
                other.name > patch.name
                    && coupling(other).is_some_and(|(_, back)| back == patch.name)
            });
            let Some(partner) = partner else {
                continue;
            };
            let Some(transform) = settled(model, patch, partner) else {
                continue;
            };
            let sides = [patch, partner].map(|p| {
                let sides = by_patch.get(&Some(p.name.as_str()));
                sides.map_or(&[][..], Vec::as_slice)
            });
            let faces = opposite_faces(mesh, sides, &transform);
            if !faces.is_empty() {
                coupled.extend([patch.name.as_str(), partner.name.as_str()]);
                couples.push(Couple { faces, transform });
            }
        }
        let type_of = |name: Option<&str>| match name.and_then(|name| model.patch(name)) {
            Some(patch) => &patch.patch_type,
            None => default.map_or(&PatchType::Empty, |patch| &patch.patch_type),
        };
        let is_solved = solved_directions(
            mesh,
            (by_patch.iter()).map(|(name, sides)| (type_of(*name), sides.as_slice())),
        );
        let plain = (by_patch.iter())
            .filter(|(name, _)| !name.is_some_and(|name| coupled.contains(&name)))
            .flat_map(|(_, sides)| sides.iter().copied())
            .collect();
        Self {
            plain,
            couples,
            is_solved,
        }
    }
}

/// The transform that carries `partner` onto `own`, as OpenFOAM settles it: what either side
/// says, and what neither does from the geometry.
fn settled(model: &BlockMeshModel, own: &Patch, partner: &Patch) -> Option<CoupleTransform> {
    let (own_transform, _) = coupling(own)?;
    let (partner_transform, _) = coupling(partner)?;
    if is_complete(own_transform) {
        return Some(own_transform.clone());
    }
    let inverse = partner_transform.inverse();
    if is_complete(&inverse) {
        return Some(inverse);
    }
    let start = match own_transform {
        CoupleTransform::Automatic => &inverse,
        other => other,
    };
    worked_out_transform(model, own, partner, start)
}

/// Every face of `sides`, with its shape seen from its cell.
fn faces_of<'a>(
    mesh: &'a Mesh,
    sides: &'a [Side],
) -> impl Iterator<Item = (OuterFace, FaceShape)> + 'a {
    sides.iter().flat_map(move |side| {
        let grid = mesh.blocks[side.0].grid;
        let [na, nb] = Grid::along(side.1).map(|d| grid.n[d]);
        (0..na * nb).filter_map(move |at| {
            let place = [at % na, at / na];
            let (shape, _) = mesh.side_face(*side, place);
            shape
                .exists
                .then_some((OuterFace { side: *side, place }, shape))
        })
    })
}

/// The faces of the first of `sides` with those of the second that `transform` carries onto
/// them.
fn opposite_faces(
    mesh: &Mesh,
    sides: [&[Side]; 2],
    transform: &CoupleTransform,
) -> Vec<[OuterFace; 2]> {
    let own: Vec<(OuterFace, FaceShape)> = faces_of(mesh, sides[0]).collect();
    let mut carried: Vec<(OuterFace, DVec3)> = faces_of(mesh, sides[1])
        .map(|(face, shape)| (face, carry(transform, shape.centre)))
        .collect();
    let (low, high) = own.iter().fold(
        (DVec3::INFINITY, DVec3::NEG_INFINITY),
        |(low, high), (_, shape)| (low.min(shape.centre), high.max(shape.centre)),
    );
    // Sorted along the direction in which they are spread most.
    let along = (0..3).fold(0, |best, d| {
        if (high - low)[d] > (high - low)[best] {
            d
        } else {
            best
        }
    });
    carried.sort_by(|a, b| a.1[along].total_cmp(&b.1[along]));
    (own.into_iter())
        .filter_map(|(face, shape)| {
            let reach = FACE_SHARE * shape.area.length().sqrt();
            let centre = shape.centre;
            let first = carried.partition_point(|(_, at)| at[along] < centre[along] - reach);
            let near = (carried[first..].iter())
                .take_while(|(_, at)| at[along] <= centre[along] + reach)
                .min_by(|a, b| a.1.distance(centre).total_cmp(&b.1.distance(centre)))?;
            Some([face, near.0])
        })
        .collect()
}

/// The directions that are solved (`polyMesh::calcDirections`, `geometricD`): those without
/// `empty` patches across them, or, if there are `wedge` patches, those without these.
fn solved_directions<'a>(
    mesh: &Mesh,
    patches: impl Iterator<Item = (&'a PatchType, &'a [Side])>,
) -> [bool; 3] {
    let (mut empty, mut wedge) = (DVec3::ZERO, DVec3::ZERO);
    for (patch_type, sides) in patches {
        match patch_type {
            PatchType::Empty => {
                for (_, shape) in faces_of(mesh, sides) {
                    empty += shape.area.abs();
                }
            }
            PatchType::Wedge => {
                let mut sum = DVec3::ZERO;
                for (_, shape) in faces_of(mesh, sides) {
                    sum += shape.area.normalize_or_zero();
                }
                // The coordinate plane the wedge lies about.
                let middle = (sum.normalize_or_zero().abs() - 0.5).max(DVec3::ZERO);
                wedge += middle.normalize_or_zero();
            }
            _ => {}
        }
    }
    let across = if wedge == DVec3::ZERO { empty } else { wedge };
    let across = across.normalize_or_zero();
    [0, 1, 2].map(|d| across[d] <= NO_COMPONENT)
}
