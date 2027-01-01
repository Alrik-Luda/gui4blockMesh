//! Checks of the coupled and mapped patches, predicting what OpenFOAM 14 does
//! when blockMesh builds the mesh.
//!
//! A `cyclic` (or `cyclicSlip`) pair must name each other, be of cyclic types and have the
//! same number of mesh faces. OpenFOAM 14 then settles each side's transform in boundary
//! order (`cyclicTransform`): a side without a complete transform takes the inverse of its
//! neighbour's, which must agree with what it says itself; a transform still incomplete is
//! worked out from the geometry; finally the neighbour's area-weighted centre, carried over
//! by the transform, must land on this side's centre within the patch length scale times the
//! match tolerance. This module follows that code step by step, with the block faces as the
//! patch geometry (their cells tile them exactly when the faces are flat; curved faces are
//! taken with straight edges, which is equally true of both sides of a transformed pair).
//!
//! A mapped patch in this mesh must find its partner; `mappedInternal` must sample away
//! from its own faces.

use crate::openfoam14::BTreeMap;
use glam::{DQuat, DVec3};
use mesh_model::{
    BlockMeshModel, CoupleTransform, ElementKey, MappedOffset, Patch, PatchType, is_same_loop,
};

mod cells;

use super::ExportPlan;
use crate::{Issue, IssueKind, Severity};
use text_src::{Message, ReportId, report};

/// OpenFOAM's default `matchTolerance` of coupled and mapped patches.
pub const DEFAULT_MATCH_TOLERANCE: f64 = 1e-4;

/// OpenFOAM's `rootSmall` for double precision (the square root of `small`, 1e-15).
const ROOT_SMALL: f64 = 3.162_277_660_168_379e-8;

/// The geometry of a patch as OpenFOAM 14 sums it for a cyclic transform.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PatchGeometry {
    /// The sum of the face area vectors (pointing out of the mesh).
    pub area: DVec3,
    /// The sum of the face area magnitudes.
    pub magnitude: f64,
    /// The area-weighted centre of the faces.
    pub centre: DVec3,
    /// The number of mesh faces (cells on the block faces).
    pub n_faces: usize,
}

/// A transform with OpenFOAM's bookkeeping: the type, its parameters (axis normalised,
/// angles in radians) and whether it is complete (an angle or a separation known).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Settled {
    Unspecified,
    None,
    Rotational {
        axis: DVec3,
        centre: DVec3,
        angle: Option<f64>,
    },
    Translational {
        separation: Option<DVec3>,
    },
}

impl Settled {
    fn of(transform: &CoupleTransform) -> Self {
        match transform {
            CoupleTransform::Automatic => Settled::Unspecified,
            CoupleTransform::None => Settled::None,
            CoupleTransform::Rotational {
                axis,
                centre,
                angle_degrees,
            } => Settled::Rotational {
                axis: axis.normalize_or_zero(),
                centre: *centre,
                angle: angle_degrees.map(f64::to_radians),
            },
            CoupleTransform::Translational { separation } => Settled::Translational {
                separation: *separation,
            },
        }
    }

    fn is_complete(&self) -> bool {
        match self {
            Settled::Unspecified => false,
            Settled::None => true,
            Settled::Rotational { angle, .. } => angle.is_some(),
            Settled::Translational { separation } => separation.is_some(),
        }
    }

    /// OpenFOAM's `inv`: a complete transform turned around.
    fn inverse(self) -> Self {
        match self {
            Settled::Rotational {
                axis,
                centre,
                angle: Some(angle),
            } => Settled::Rotational {
                axis,
                centre,
                angle: Some(-angle),
            },
            Settled::Translational {
                separation: Some(separation),
            } => Settled::Translational {
                separation: Some(-separation),
            },
            other => other,
        }
    }

    /// OpenFOAM's `cyclicTransform::set`: takes `other` where this one is less complete;
    /// false if the two disagree.
    fn set(&mut self, other: Settled, length_scale: f64, tolerance: f64) -> bool {
        if other == Settled::Unspecified {
            return true;
        }
        if *self != Settled::Unspecified {
            let length_tolerance = length_scale * tolerance;
            match (*self, other) {
                (
                    Settled::Rotational {
                        axis,
                        centre,
                        angle,
                    },
                    Settled::Rotational {
                        axis: other_axis,
                        centre: other_centre,
                        angle: other_angle,
                    },
                ) => {
                    let dot = axis.dot(other_axis);
                    if dot.abs() < 1.0 - tolerance {
                        return false;
                    }
                    if axis.dot(centre - other_centre) > length_tolerance {
                        return false;
                    }
                    if let (Some(a), Some(b)) = (angle, other_angle)
                        && (a - dot.signum() * b).abs() > tolerance
                    {
                        return false;
                    }
                }
                (
                    Settled::Translational {
                        separation: Some(a),
                    },
                    Settled::Translational {
                        separation: Some(b),
                    },
                ) => {
                    if (a - b).length() > length_tolerance {
                        return false;
                    }
                }
                (Settled::Translational { .. }, Settled::Translational { .. })
                | (Settled::None, Settled::None) => {}
                _ => return false,
            }
        }
        if !self.is_complete() && other.is_complete() {
            *self = other;
        }
        true
    }

    /// Carries `point` over (from the neighbour's side to this one).
    fn carry(&self, point: DVec3) -> DVec3 {
        match *self {
            Settled::Rotational {
                axis,
                centre,
                angle: Some(angle),
            } if angle != 0.0 => centre + DQuat::from_axis_angle(axis, angle) * (point - centre),
            Settled::Translational {
                separation: Some(separation),
            } => point + separation,
            _ => point,
        }
    }

    /// Works the missing parts out from the geometry of the two sides, as OpenFOAM 14 does.
    fn complete_from(&mut self, own: &PatchGeometry, neighbour: &PatchGeometry) {
        if self.is_complete() {
            return;
        }
        let length_scale = own.magnitude.sqrt();
        let was_unspecified = *self == Settled::Unspecified;
        let normal = own.area.normalize_or_zero();
        let opposite_neighbour_normal = -neighbour.area.normalize_or_zero();
        let dot = normal.dot(opposite_neighbour_normal);
        let delta = own.centre - neighbour.centre;
        if was_unspecified {
            *self = if dot < 1.0 - ROOT_SMALL {
                Settled::Rotational {
                    axis: DVec3::ZERO,
                    centre: DVec3::ZERO,
                    angle: None,
                }
            } else if delta.length() > length_scale * ROOT_SMALL {
                Settled::Translational { separation: None }
            } else {
                Settled::None
            };
        }
        match self {
            Settled::Rotational {
                axis,
                centre,
                angle,
            } => {
                if was_unspecified {
                    let mid_normal = (normal + opposite_neighbour_normal).normalize_or_zero();
                    let found = delta.cross(
                        normal * opposite_neighbour_normal.dot(mid_normal)
                            - opposite_neighbour_normal * normal.dot(mid_normal),
                    );
                    let found_180 = delta.cross(normal - opposite_neighbour_normal);
                    *axis = if found.length() > length_scale * ROOT_SMALL {
                        found.normalize_or_zero()
                    } else {
                        found_180.normalize_or_zero()
                    };
                }
                let across = |v: DVec3| (v - *axis * axis.dot(v)).normalize_or_zero();
                let normal_across = across(normal);
                let neighbour_across = across(opposite_neighbour_normal);
                let theta = normal_across.dot(neighbour_across).clamp(-1.0, 1.0).acos();
                let turn = normal_across.cross(neighbour_across).dot(*axis);
                *angle = Some(-sign(turn) * theta);
                if was_unspecified {
                    *centre = rotation_centre(*axis, theta, own.centre, neighbour.centre);
                }
            }
            Settled::Translational { separation } => *separation = Some(delta),
            _ => {}
        }
    }
}

/// OpenFOAM's `sign`: +1 for zero.
fn sign(value: f64) -> f64 {
    if value >= 0.0 { 1.0 } else { -1.0 }
}

/// The centre of the rotation by `theta` about `axis` that carries `neighbour` onto `own`,
/// fixed to zero along the axis's largest component (OpenFOAM's linear solve).
fn rotation_centre(axis: DVec3, theta: f64, own: DVec3, neighbour: DVec3) -> DVec3 {
    let rotation = glam::DMat3::from_quat(DQuat::from_axis_angle(axis, theta));
    let identity = glam::DMat3::IDENTITY;
    let mut rows = [0usize, 1, 2].map(|i| (identity - rotation).row(i));
    let mut rhs = own - rotation * neighbour;
    let largest = (0..3)
        .max_by(|a, b| axis[*a].abs().total_cmp(&axis[*b].abs()))
        .unwrap_or(0);
    rows[largest] = DVec3::ZERO;
    rows[largest][largest] = 1.0;
    rhs[largest] = 0.0;
    let matrix = glam::DMat3::from_cols(rows[0], rows[1], rows[2]).transpose();
    if matrix.determinant().abs() < 1e-300 {
        return DVec3::ZERO;
    }
    matrix.inverse() * rhs
}

/// The area vector and centre of a polygon, as OpenFOAM's `face` computes them (triangles
/// about the average of the points).
fn polygon_area_and_centre(points: &[DVec3]) -> (DVec3, DVec3) {
    let n = points.len();
    if n == 3 {
        let area = 0.5 * (points[1] - points[0]).cross(points[2] - points[0]);
        return (area, (points[0] + points[1] + points[2]) / 3.0);
    }
    let middle = points.iter().copied().sum::<DVec3>() / n as f64;
    let mut sum_area = DVec3::ZERO;
    let mut sum_weighted = DVec3::ZERO;
    let mut sum_magnitude = 0.0;
    for i in 0..n {
        let a = points[i];
        let b = points[(i + 1) % n];
        let area = 0.5 * (b - a).cross(middle - a);
        let centre = (a + b + middle) / 3.0;
        sum_area += area;
        sum_weighted += area.length() * centre;
        sum_magnitude += area.length();
    }
    let centre = if sum_magnitude > 0.0 {
        sum_weighted / sum_magnitude
    } else {
        middle
    };
    (sum_area, centre)
}

/// The geometry of `patch`: its block faces, oriented out of the blocks they close, with the
/// cells on them. Faces of no written block are left out (the patch check reports them).
pub fn patch_geometry(model: &BlockMeshModel, patch: &Patch) -> PatchGeometry {
    let mut geometry = PatchGeometry::default();
    let mut weighted = DVec3::ZERO;
    for face_id in &patch.faces {
        let Some(face) = model.face(*face_id) else {
            continue;
        };
        let Some(side) = block_side_of(model, &face.vertices) else {
            continue;
        };
        let Some(block) = model.block(side.block) else {
            continue;
        };
        let points: Option<Vec<DVec3>> = (side.corners.iter())
            .map(|c| model.vertex(block.vertices[*c]).map(|p| p.world_position))
            .collect();
        let Some(points) = points else {
            continue;
        };
        let (area, centre) = polygon_area_and_centre(&points);
        geometry.area += area;
        geometry.magnitude += area.length();
        weighted += area.length() * centre;
        geometry.n_faces += side.n_cells;
    }
    if geometry.magnitude > 0.0 {
        geometry.centre = weighted / geometry.magnitude;
    }
    geometry
}

/// A side of a block.
struct BlockSide {
    block: mesh_model::BlockId,
    /// Its corners among the block's eight, ordered out of the block.
    corners: [usize; 4],
    /// The number of cells on it.
    n_cells: usize,
}

/// The side of a block with the points `loop_ids`.
fn block_side_of(model: &BlockMeshModel, loop_ids: &[mesh_model::VertexId]) -> Option<BlockSide> {
    let at_first = model.blocks_at(*loop_ids.first()?).into_iter();
    at_first
        .filter_map(|id| Some((id, model.block(id)?)))
        .find_map(|(id, block)| {
            let loops = mesh_model::hex_face_loops(&block.vertices);
            let index = loops.iter().position(|l| is_same_loop(l, loop_ids))?;
            let [nx, ny, nz] = block.cells.map(|n| n as usize);
            let n_cells = match index {
                0 | 1 => ny * nz,
                2 | 3 => nx * nz,
                _ => nx * ny,
            };
            Some(BlockSide {
                block: id,
                corners: mesh_model::HEX_FACE_CORNERS[index],
                n_cells,
            })
        })
}

/// The `matchTolerance` kept for `patch` (entries gui4blockMesh keeps as written), or the
/// default.
fn match_tolerance(model: &BlockMeshModel, patch: &str) -> f64 {
    model
        .settings()
        .patch_passthrough
        .get(patch)
        .into_iter()
        .flatten()
        .find_map(|text| {
            let rest = text.trim().strip_prefix("matchTolerance")?;
            rest.trim().trim_end_matches(';').trim().parse::<f64>().ok()
        })
        .unwrap_or(DEFAULT_MATCH_TOLERANCE)
}

/// Describes a transform for a message, lengths in dictionary units.
fn describe(transform: &Settled, factor: f64) -> String {
    let vector = |v: DVec3| {
        let v = v / factor;
        format!("({:.6} {:.6} {:.6})", v.x, v.y, v.z)
    };
    match transform {
        Settled::Unspecified => "automatic".to_string(),
        Settled::None => "none".to_string(),
        Settled::Rotational {
            axis,
            centre,
            angle,
        } => format!(
            "rotational, axis ({:.6} {:.6} {:.6}), centre {}, angle {}",
            axis.x,
            axis.y,
            axis.z,
            vector(*centre),
            angle.map_or("worked out".to_string(), |a| format!(
                "{:.6}°",
                a.to_degrees()
            ))
        ),
        Settled::Translational { separation } => format!(
            "translational, separation {}",
            separation.map_or("worked out".to_string(), vector)
        ),
    }
}

/// One side of a cyclic pair, as the settling sees it.
#[derive(Clone, Copy, Debug)]
struct Side<'a> {
    name: &'a str,
    geometry: &'a PatchGeometry,
    transform: Settled,
}

/// The transform OpenFOAM 14 settles for one side, or the message of its failure.
fn settle_side(
    own: Side,
    neighbour: Side,
    tolerance: f64,
    factor: f64,
) -> Result<Settled, (IssueKind, Message<ReportId>)> {
    let (own_name, own_transform, neighbour_name, neighbour_transform) =
        (own.name, own.transform, neighbour.name, neighbour.transform);
    let (own, neighbour) = (own.geometry, neighbour.geometry);
    let mut settled = own_transform;
    if !settled.is_complete() && neighbour_transform != Settled::Unspecified {
        let length_scale = own.area.length().sqrt();
        if !settled.set(neighbour_transform.inverse(), length_scale, tolerance) {
            return Err((
                IssueKind::IncompatibleTransforms,
                Message::new(report::check::INCOMPATIBLE_TRANSFORMS)
                    .with("own_name", own_name)
                    .with("neighbour_name", neighbour_name)
                    .with("own_transform", describe(&own_transform, factor))
                    .with(
                        "neighbour_transform",
                        describe(&neighbour_transform, factor),
                    ),
            ));
        }
    }
    if own.magnitude == 0.0 || neighbour.magnitude == 0.0 {
        return Ok(settled);
    }
    settled.complete_from(own, neighbour);
    let length_scale = own.magnitude.sqrt();
    let distance = (own.centre - settled.carry(neighbour.centre)).length();
    if distance.is_nan() || distance > length_scale * tolerance {
        return Err((
            IssueKind::CyclicGeometryMismatch,
            Message::new(report::check::CYCLIC_GEOMETRY_MISMATCH)
                .with("own_name", own_name)
                .with("neighbour_name", neighbour_name)
                .with("transform", describe(&settled, factor))
                .with("distance", format!("{:.3e}", distance / factor))
                .with("length_scale", format!("{:.3e}", length_scale / factor))
                .with("tolerance", tolerance),
        ));
    }
    Ok(settled)
}

/// Adds the findings for the coupled and mapped patches. `order` are the patches in the
/// order they are written (OpenFOAM settles the transforms in that order).
pub(crate) fn check_couplings(
    model: &BlockMeshModel,
    plan: &ExportPlan,
    order: &[&Patch],
    issues: &mut Vec<Issue>,
) {
    let mut settled = BTreeMap::new();
    for patch in order {
        check_transform_values(patch, issues);
        let mut checked = CheckedPatch {
            model,
            patch,
            issues,
        };
        checked.check_offset();
        if let Some(partner) = checked.partner() {
            checked.check_against(partner, plan.factor, &mut settled);
        }
    }
}

/// A patch whose coupling is being checked, and where the findings go.
struct CheckedPatch<'a, 'm> {
    model: &'m BlockMeshModel,
    patch: &'m Patch,
    issues: &'a mut Vec<Issue>,
}

impl<'m> CheckedPatch<'_, 'm> {
    /// Adds a finding on the patch; its message gets the patch's name.
    fn push(&mut self, severity: Severity, kind: IssueKind, message: Message<ReportId>) {
        self.issues.push(Issue {
            severity,
            kind,
            subject: Some(ElementKey::Patch(self.patch.name.clone())),
            message: message.with("name", &self.patch.name),
        });
    }

    /// A patch mapped from inside the mesh needs an offset.
    fn check_offset(&mut self) {
        let PatchType::MappedInternal { offset, .. } = &self.patch.patch_type else {
            return;
        };
        let is_zero = match offset {
            MappedOffset::Normal { distance } => *distance == 0.0,
            MappedOffset::Direction { offset } => *offset == DVec3::ZERO,
        };
        if is_zero {
            self.push(
                Severity::Warning,
                IssueKind::CouplingMismatch,
                Message::new(report::check::MAPPED_INTERNAL_NO_OFFSET),
            );
        }
    }

    /// The patch of this mesh it is coupled with; a finding if it names none that can be.
    fn partner(&mut self) -> Option<&'m Patch> {
        let patch_type = &self.patch.patch_type;
        if patch_type.neighbour_region().is_some() {
            return None;
        }
        let name = patch_type.neighbour_patch()?;
        if name == self.patch.name {
            self.push(
                Severity::Error,
                IssueKind::CouplingMismatch,
                Message::new(report::check::NEIGHBOUR_IS_ITSELF),
            );
            return None;
        }
        let partner = self.model.patch(name);
        if partner.is_none() {
            self.push(
                Severity::Error,
                IssueKind::CyclicNeighbourMissing,
                Message::new(report::check::NEIGHBOUR_MISSING)
                    .with("patch_type", patch_type.type_word())
                    .with("partner_name", name),
            );
        }
        partner
    }

    /// Compares the patch with its partner; for a cyclic pair also settles the transform
    /// (`settled` has those of the patches before it).
    fn check_against(
        &mut self,
        partner: &'m Patch,
        factor: f64,
        settled: &mut BTreeMap<&'m str, Settled>,
    ) {
        let own_geometry = patch_geometry(self.model, self.patch);
        let partner_geometry = patch_geometry(self.model, partner);
        let n_faces = [own_geometry.n_faces, partner_geometry.n_faces];
        let patch_type = &self.patch.patch_type;
        if !patch_type.is_cyclic() {
            let is_mapped = matches!(patch_type, PatchType::Mapped(_) | PatchType::MappedWall(_));
            if is_mapped && n_faces[0] != n_faces[1] {
                self.push(
                    Severity::Note,
                    IssueKind::CouplingMismatch,
                    Message::new(report::check::MAPPED_FACE_COUNT_MISMATCH)
                        .with("partner_name", &partner.name)
                        .with("n_partner_faces", n_faces[1])
                        .with("n_own_faces", n_faces[0]),
                );
            }
            return;
        }
        if !self.is_paired_with(partner) {
            return;
        }
        if n_faces[0] != n_faces[1] {
            self.push(
                Severity::Error,
                IssueKind::CyclicFaceCountMismatch,
                Message::new(report::check::CYCLIC_FACE_COUNT_MISMATCH)
                    .with("partner_name", &partner.name)
                    .with("n_own_faces", n_faces[0])
                    .with("n_partner_faces", n_faces[1]),
            );
            return;
        }
        let transform_of = |patch: &Patch| {
            (patch.patch_type.transform()).map_or(Settled::Unspecified, Settled::of)
        };
        let own = Side {
            name: &self.patch.name,
            geometry: &own_geometry,
            transform: transform_of(self.patch),
        };
        let neighbour = Side {
            name: &partner.name,
            geometry: &partner_geometry,
            transform: (settled.get(partner.name.as_str()).copied())
                .unwrap_or_else(|| transform_of(partner)),
        };
        let tolerance = match_tolerance(self.model, &self.patch.name);
        match settle_side(own, neighbour, tolerance, factor) {
            Ok(result) => {
                // Each pair is compared once, from its second side.
                let is_second = settled.insert(&self.patch.name, result).is_none()
                    && settled.contains_key(partner.name.as_str());
                if is_second {
                    self.check_cells(partner, &|point| result.carry(point));
                }
            }
            Err((kind, message)) => {
                self.push(Severity::Error, kind, message);
                // The pair is reported once.
                settled.insert(&self.patch.name, own.transform);
                (settled.entry(&partner.name)).or_insert(Settled::Unspecified);
            }
        }
    }

    /// The cells of a cyclic pair have to meet: `carry` puts a point of the partner where it
    /// is on this side. blockMesh does not look, but checkMesh fails such a mesh, and a solver
    /// couples cells that do not lie opposite each other.
    fn check_cells(&mut self, partner: &Patch, carry: &dyn Fn(DVec3) -> DVec3) {
        let own = cells::edge_points(self.model, self.patch);
        let other = cells::edge_points(self.model, partner);
        let n = cells::count_unmatched(&own, &other, carry);
        if n > 0 {
            self.push(
                Severity::Warning,
                IssueKind::CyclicCellMismatch,
                Message::new(report::check::CYCLIC_CELLS_DO_NOT_MEET)
                    .with("partner_name", &partner.name)
                    .with("n", n),
            );
        }
    }

    /// True if the partner is cyclic too and names this patch back; findings if not, or if its
    /// type word differs.
    fn is_paired_with(&mut self, partner: &Patch) -> bool {
        let words = [&self.patch.patch_type, &partner.patch_type].map(PatchType::type_word);
        let types_differ = |id: ReportId| {
            Message::new(id)
                .with("patch_type", words[0])
                .with("partner_name", &partner.name)
                .with("partner_type", words[1])
        };
        if !partner.patch_type.is_cyclic() {
            self.push(
                Severity::Error,
                IssueKind::CouplingMismatch,
                types_differ(report::check::NEIGHBOUR_TYPE_DIFFERS),
            );
            return false;
        }
        if words[0] != words[1] {
            self.push(
                Severity::Warning,
                IssueKind::CouplingMismatch,
                types_differ(report::check::NEIGHBOUR_TYPE_UNCOUPLED),
            );
        }
        let named = partner.patch_type.neighbour_patch();
        if named != Some(&self.patch.name) {
            self.push(
                Severity::Warning,
                IssueKind::CouplingMismatch,
                Message::new(report::check::NEIGHBOUR_NAMES_OTHER)
                    .with("partner_name", &partner.name)
                    .with("partner_neighbour", named.unwrap_or("?")),
            );
            return false;
        }
        true
    }
}

/// The transform OpenFOAM 14 would work out for `own` against `partner` from their
/// geometry, starting from `start` (axis and centre kept when rotational): what the patch
/// editor fills in. `None` if either patch has no faces in a written block.
pub fn worked_out_transform(
    model: &BlockMeshModel,
    own: &Patch,
    partner: &Patch,
    start: &CoupleTransform,
) -> Option<CoupleTransform> {
    let own_geometry = patch_geometry(model, own);
    let partner_geometry = patch_geometry(model, partner);
    if own_geometry.magnitude == 0.0 || partner_geometry.magnitude == 0.0 {
        return None;
    }
    let mut settled = match Settled::of(start) {
        Settled::Rotational { axis, centre, .. } => Settled::Rotational {
            axis,
            centre,
            angle: None,
        },
        Settled::Translational { .. } => Settled::Translational { separation: None },
        Settled::None | Settled::Unspecified => Settled::Unspecified,
    };
    settled.complete_from(&own_geometry, &partner_geometry);
    // Rounding noise is taken off, so the dictionary reads `30` rather than
    // `30.0000000004`: lengths to a billionth of the patch size (a power of ten), angles to
    // 1e-8 degrees.
    let length_step = 10f64.powf(own_geometry.magnitude.sqrt().log10().floor() - 9.0);
    let tidy_length = |v: DVec3| v.map(|c| tidy(c, length_step));
    Some(match settled {
        Settled::Unspecified | Settled::None => CoupleTransform::None,
        Settled::Rotational {
            axis,
            centre,
            angle,
        } => CoupleTransform::Rotational {
            axis: axis.map(|c| tidy(c, 1e-12)).normalize_or_zero(),
            centre: tidy_length(centre),
            angle_degrees: angle.map(|a| tidy(a.to_degrees(), 1e-8)),
        },
        Settled::Translational { separation } => CoupleTransform::Translational {
            separation: separation.map(tidy_length),
        },
    })
}

/// `value` rounded to a multiple of `step`, as the shortest decimal text gives it.
fn tidy(value: f64, step: f64) -> f64 {
    if step.is_nan() || step <= 0.0 || !value.is_finite() {
        return value;
    }
    let rounded = (value / step).round() * step;
    let digits = (-step.log10()).ceil().max(0.0) as usize;
    let text = format!("{rounded:.digits$}");
    let tidied: f64 = text.parse().unwrap_or(rounded);
    if tidied == 0.0 { 0.0 } else { tidied }
}

/// Transform values OpenFOAM 14 cannot use: a zero rotation axis.
fn check_transform_values(patch: &Patch, issues: &mut Vec<Issue>) {
    if let Some(CoupleTransform::Rotational { axis, .. }) = patch.patch_type.transform()
        && axis.length() == 0.0
    {
        issues.push(Issue {
            severity: Severity::Error,
            kind: IssueKind::IncompatibleTransforms,
            subject: Some(ElementKey::Patch(patch.name.clone())),
            message: Message::new(report::check::ZERO_ROTATION_AXIS)
                .with("patch_name", &patch.name),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(centre: DVec3, normal_axis: usize, outward: f64) -> PatchGeometry {
        let mut area = DVec3::ZERO;
        area[normal_axis] = outward;
        PatchGeometry {
            area,
            magnitude: 1.0,
            centre,
            n_faces: 4,
        }
    }

    #[test]
    fn an_automatic_pair_across_a_box_settles_as_the_translation_between_them() {
        let left = square(DVec3::new(0.0, 0.5, 0.5), 0, -1.0);
        let right = square(DVec3::new(2.0, 0.5, 0.5), 0, 1.0);
        let settled = settle_side(
            Side {
                name: "left",
                geometry: &left,
                transform: Settled::Unspecified,
            },
            Side {
                name: "right",
                geometry: &right,
                transform: Settled::Unspecified,
            },
            1e-4,
            1.0,
        )
        .expect("couples");
        assert_eq!(
            settled,
            Settled::Translational {
                separation: Some(DVec3::new(-2.0, 0.0, 0.0))
            }
        );
    }

    #[test]
    fn a_wrong_separation_or_inconsistent_sides_are_found() {
        let left = square(DVec3::new(0.0, 0.5, 0.5), 0, -1.0);
        let right = square(DVec3::new(2.0, 0.5, 0.5), 0, 1.0);
        let wrong = Settled::Translational {
            separation: Some(DVec3::new(-1.0, 0.0, 0.0)),
        };
        let (kind, _) = settle_side(
            Side {
                name: "left",
                geometry: &left,
                transform: wrong,
            },
            Side {
                name: "right",
                geometry: &right,
                transform: Settled::Unspecified,
            },
            1e-4,
            1.0,
        )
        .expect_err("1 is not 2");
        assert_eq!(kind, IssueKind::CyclicGeometryMismatch);
        let (kind, _) = settle_side(
            Side {
                name: "left",
                geometry: &left,
                transform: Settled::Translational { separation: None },
            },
            Side {
                name: "right",
                geometry: &right,
                transform: Settled::None,
            },
            1e-4,
            1.0,
        )
        .expect_err("translational against none");
        assert_eq!(kind, IssueKind::IncompatibleTransforms);
    }

    #[test]
    fn a_quarter_turn_about_z_is_found_with_its_axis_and_centre() {
        // A wedge of 90 degrees about the z axis through (1, 1, 0): one side faces -y at
        // y = 1, the other faces -x at x = 1.
        let low = square(DVec3::new(1.5, 1.0, 0.5), 1, -1.0);
        let high = square(DVec3::new(1.0, 1.5, 0.5), 0, -1.0);
        let settled = settle_side(
            Side {
                name: "low",
                geometry: &low,
                transform: Settled::Unspecified,
            },
            Side {
                name: "high",
                geometry: &high,
                transform: Settled::Unspecified,
            },
            1e-4,
            1.0,
        )
        .expect("couples");
        let Settled::Rotational {
            axis,
            centre,
            angle: Some(angle),
        } = settled
        else {
            panic!("{settled:?}");
        };
        assert!((axis.z.abs() - 1.0).abs() < 1e-9, "{axis}");
        assert!((angle.abs() - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        assert!(
            (centre.x - 1.0).abs() < 1e-9 && (centre.y - 1.0).abs() < 1e-9,
            "{centre}"
        );
        // The same with the axis and centre given, as the mixerSRF tutorial writes it.
        let given = Settled::Rotational {
            axis: DVec3::Z,
            centre: DVec3::new(1.0, 1.0, 0.0),
            angle: None,
        };
        assert!(
            settle_side(
                Side {
                    name: "low",
                    geometry: &low,
                    transform: given
                },
                Side {
                    name: "high",
                    geometry: &high,
                    transform: given
                },
                1e-4,
                1.0
            )
            .is_ok()
        );
        let off_centre = Settled::Rotational {
            axis: DVec3::Z,
            centre: DVec3::new(0.0, 0.0, 0.0),
            angle: None,
        };
        let (kind, _) = settle_side(
            Side {
                name: "low",
                geometry: &low,
                transform: off_centre,
            },
            Side {
                name: "high",
                geometry: &high,
                transform: off_centre,
            },
            1e-4,
            1.0,
        )
        .expect_err("wrong centre");
        assert_eq!(kind, IssueKind::CyclicGeometryMismatch);
    }

    #[test]
    fn the_quad_area_and_centre_follow_openfoam() {
        let (area, centre) = polygon_area_and_centre(&[
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(2.0, 0.0, 0.0),
            DVec3::new(2.0, 1.0, 0.0),
            DVec3::new(0.0, 1.0, 0.0),
        ]);
        assert!((area - DVec3::new(0.0, 0.0, 2.0)).length() < 1e-12);
        assert!((centre - DVec3::new(1.0, 0.5, 0.0)).length() < 1e-12);
    }
}
