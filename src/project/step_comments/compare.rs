//! Whether the mesh the steps make is the one in the file.

use super::SAME_DIRECTION;
use crate::project::step_comments::marks;
use crate::project::step_comments::relations;
use crate::selection::element_key;
use dialects::openfoam14::{OpenFoam14, patches_in_write_order};
use glam::DVec3;
use mesh_model::{
    BlockId, BlockMeshModel, FaceKind, Grading, LineShape, NonConformalSetup, Reference, Settings,
    VertexId, handle_points,
};
use std::collections::{BTreeMap, BTreeSet};

/// The point of `file` each point of `made` is: the one with its label, if it is where it
/// should be; else the only one left in its place; else the one with its label, moved.
pub(super) fn match_points(
    made: &BlockMeshModel,
    file: &BlockMeshModel,
    labels: &BTreeMap<VertexId, String>,
    tolerance: f64,
) -> BTreeMap<VertexId, VertexId> {
    let by_label: BTreeMap<String, VertexId> = (OpenFoam14.point_labels(file).into_iter())
        .map(|(id, label)| (label, id))
        .collect();
    let labelled = |id: &VertexId| by_label.get(labels.get(id)?).copied();
    let at = |model: &BlockMeshModel, id: VertexId| model.vertex(id).map(|v| v.world_position);
    let is_near = |id: VertexId, other: VertexId| matches!((at(made, id), at(file, other)), (Some(a), Some(b)) if a.distance(b) <= tolerance);
    let mut found = BTreeMap::new();
    let mut taken = BTreeSet::new();
    let ids: Vec<VertexId> = made.iter_vertices().map(|(id, _)| id).collect();
    for id in &ids {
        if let Some(other) = labelled(id).filter(|other| is_near(*id, *other)) {
            found.insert(*id, other);
            taken.insert(other);
        }
    }
    for id in &ids {
        if found.contains_key(id) {
            continue;
        }
        let mut near = (file.iter_vertices())
            .map(|(other, _)| other)
            .filter(|other| !taken.contains(other) && is_near(*id, *other));
        if let (Some(only), None) = (near.next(), near.next()) {
            found.insert(*id, only);
            taken.insert(only);
        }
    }
    for id in &ids {
        if let Some(other) = labelled(id).filter(|other| !taken.contains(other))
            && !found.contains_key(id)
        {
            found.insert(*id, other);
            taken.insert(other);
        }
    }
    found
}

/// `points` through `map`, sorted; `None` if one is not in it.
pub(super) fn mapped(
    points: &[VertexId],
    map: &BTreeMap<VertexId, VertexId>,
) -> Option<Vec<VertexId>> {
    let points: Option<Vec<VertexId>> = points.iter().map(|id| map.get(id).copied()).collect();
    points.map(|points| element_key(&points))
}

/// The expressions of a point's coordinates or a block's cells, without their spaces.
pub(super) fn expressions(bounds: Option<&[Option<mesh_model::Bound>; 3]>) -> [Option<String>; 3] {
    std::array::from_fn(|i| {
        let expression = &bounds?[i].as_ref()?.expression;
        Some(expression.split_whitespace().collect())
    })
}

/// True if both grade every edge the same, up to the digits of a file.
pub(super) fn is_same_grading(a: &Grading, b: &Grading) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
        && (a.edge_entries().iter().zip(&b.edge_entries())).all(|(a, b)| a.is_close_to(b))
}

/// The faces and the edges of the blocks of `model`, by their points.
pub(super) fn loops_and_sides(
    model: &BlockMeshModel,
) -> (BTreeSet<Vec<VertexId>>, BTreeSet<Vec<VertexId>>) {
    let (mut loops, mut sides) = (BTreeSet::new(), BTreeSet::new());
    for (_, block) in model.iter_blocks() {
        for points in mesh_model::hex_face_loops(&block.vertices) {
            let n = points.len();
            sides.extend((0..n).map(|i| element_key(&[points[i], points[(i + 1) % n]])));
            loops.insert(element_key(&points));
        }
    }
    (loops, sides)
}

/// True if `made`, its points being those of `file` by `points`, is the same mesh: points,
/// curves, faces, blocks, patches and settings. Loose edges and faces count only if the file
/// has them, and the order of the patches only with `has_order`.
pub(super) fn is_same(
    made: &BlockMeshModel,
    file: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
    tolerance: f64,
    has_loose: bool,
    has_order: bool,
) -> bool {
    let (block_loops, block_sides) = loops_and_sides(file);
    let compared = Comparison {
        points,
        tolerance,
        has_loose,
        block_loops,
        block_sides,
    };
    let (made_settings, file_settings) = (made.settings(), file.settings());
    are_points_same(made, file, points, tolerance)
        && are_blocks_same(made, file, points)
        && compared.are_faces_same(made, file)
        && compared.are_curves_same(made, file).unwrap_or(false)
        && compared.patches(made, true) == compared.patches(file, false)
        && (!has_order || patch_order(made) == patch_order(file))
        && plain_settings(made_settings) == plain_settings(file_settings)
        && relations::differences(made, file, points, tolerance, has_loose).is_empty()
        && marks::couples_in_file(made, file, tolerance).is_empty()
        && are_references_same(made_settings, file_settings, tolerance)
}

/// True if `points` match every point of `made` with one of `file` that is in the same place
/// (within `tolerance`), has the same name and expressions and is projected alike.
pub(super) fn are_points_same(
    made: &BlockMeshModel,
    file: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
    tolerance: f64,
) -> bool {
    let n_points = file.iter_vertices().count();
    if made.iter_vertices().count() != n_points || points.len() != n_points {
        return false;
    }
    let bounds = |model: &BlockMeshModel, id: &VertexId| {
        expressions(model.settings().point_expressions.get(id))
    };
    points.iter().all(|(id, other)| {
        let (Some(a), Some(b)) = (made.vertex(*id), file.vertex(*other)) else {
            return false;
        };
        a.world_position.distance(b.world_position) <= tolerance
            && a.name == b.name
            && a.projection_geometry == b.projection_geometry
            && bounds(made, id) == bounds(file, other)
    })
}

/// True if both have the same blocks, by their corners in order, with the same cells, grading,
/// zone, name and expressions.
pub(super) fn are_blocks_same(
    made: &BlockMeshModel,
    file: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
) -> bool {
    let mut own: BTreeMap<Vec<VertexId>, (BlockId, &mesh_model::Block)> = BTreeMap::new();
    for (id, block) in made.iter_blocks() {
        let corners = (block.vertices.iter()).map(|v| points.get(v).copied());
        let Some(corners) = corners.collect::<Option<Vec<_>>>() else {
            return false;
        };
        own.insert(corners, (id, block));
    }
    let bounds = |model: &BlockMeshModel, id: &BlockId| {
        expressions(model.settings().cell_expressions.get(id))
    };
    own.len() == file.iter_blocks().count()
        && file.iter_blocks().all(|(id, block)| {
            let Some((own_id, other)) = own.get(&block.vertices[..]) else {
                return false;
            };
            (block.cells, &block.zone, &block.name) == (other.cells, &other.zone, &other.name)
                && is_same_grading(&block.grading, &other.grading)
                && bounds(made, own_id) == bounds(file, &id)
        })
}

/// A patch as it is compared: its name, type, groups and the keys of its faces.
pub(super) type PatchFacts = (
    String,
    mesh_model::PatchType,
    Vec<String>,
    BTreeSet<Vec<VertexId>>,
);

/// What elements without an order of their own are compared by.
pub(super) struct Comparison<'a> {
    /// The points of the steps' model, each as the file has it.
    pub(super) points: &'a BTreeMap<VertexId, VertexId>,
    pub(super) tolerance: f64,
    /// Whether the file has loose edges and faces.
    pub(super) has_loose: bool,
    /// The keys of the faces and edges of the file's blocks.
    pub(super) block_loops: BTreeSet<Vec<VertexId>>,
    pub(super) block_sides: BTreeSet<Vec<VertexId>>,
}

impl Comparison<'_> {
    /// The key of `points` in the file; those of the steps' model (`is_made`) are translated.
    fn key(&self, points: &[VertexId], is_made: bool) -> Option<Vec<VertexId>> {
        if is_made {
            mapped(points, self.points)
        } else {
            Some(element_key(points))
        }
    }

    /// The faces that count, by their keys, with their kinds.
    fn faces(
        &self,
        model: &BlockMeshModel,
        is_made: bool,
    ) -> Option<BTreeMap<Vec<VertexId>, FaceKind>> {
        let mut found: BTreeMap<Vec<VertexId>, FaceKind> = BTreeMap::new();
        for (_, face) in model.iter_faces() {
            let key = self.key(&face.vertices, is_made)?;
            if self.has_loose || self.block_loops.contains(&key) {
                found.insert(key, face.kind.clone());
            }
        }
        Some(found)
    }

    /// True if both have the same faces of the same kinds.
    fn are_faces_same(&self, made: &BlockMeshModel, file: &BlockMeshModel) -> bool {
        let (made, file) = (self.faces(made, true), self.faces(file, false));
        made.is_some() && made == file
    }

    /// The edges that count, by their keys, with their shapes.
    fn curves(
        &self,
        model: &BlockMeshModel,
        is_made: bool,
    ) -> Option<BTreeMap<Vec<VertexId>, Curve>> {
        let mut found: BTreeMap<Vec<VertexId>, Curve> = BTreeMap::new();
        for (_, line) in model.iter_lines() {
            let ends = if is_made {
                [*self.points.get(&line.start)?, *self.points.get(&line.end)?]
            } else {
                [line.start, line.end]
            };
            let key = element_key(&ends);
            let start = model.vertex(line.start)?.world_position;
            let end = model.vertex(line.end)?.world_position;
            let curve = Curve::of(start, end, &line.shape, ends[0] > ends[1]);
            if self.has_loose || self.block_sides.contains(&key) {
                found.insert(key, curve);
            }
        }
        Some(found)
    }

    /// True if both have the same edges with the same shapes, within the tolerance; `None` if
    /// they cannot be compared.
    fn are_curves_same(&self, made: &BlockMeshModel, file: &BlockMeshModel) -> Option<bool> {
        let (made, file) = (self.curves(made, true)?, self.curves(file, false)?);
        let are_same = made.len() == file.len()
            && (made.iter().zip(&file))
                .all(|((a, x), (b, y))| a == b && x.is_close_to(y, self.tolerance));
        Some(are_same)
    }

    /// The patches with their faces. A face of no block is in its patch here, but not in a
    /// file, so it does not count.
    fn patches(&self, model: &BlockMeshModel, is_made: bool) -> Option<Vec<PatchFacts>> {
        (model.iter_patches())
            .map(|patch| {
                let mut keys = BTreeSet::new();
                for face in patch.faces.iter().filter_map(|id| model.face(*id)) {
                    let key = self.key(&face.vertices, is_made)?;
                    if self.block_loops.contains(&key) {
                        keys.insert(key);
                    }
                }
                let (name, groups) = (patch.name.clone(), patch.groups.clone());
                Some((name, patch.patch_type.clone(), groups, keys))
            })
            .collect()
    }
}

/// True if both have the same planes and axes, up to `tolerance` and the digits of a file.
pub(super) fn are_references_same(made: &Settings, file: &Settings, tolerance: f64) -> bool {
    let is_same = |(a, b): (&Reference, &Reference)| {
        a.name == b.name
            && a.is_plane() == b.is_plane()
            && a.origin().distance(b.origin()) <= 100.0 * tolerance
            && a.direction().distance(b.direction()) <= SAME_DIRECTION
    };
    made.references.len() == file.references.len()
        && made.references.iter().zip(&file.references).all(is_same)
}

/// The patches of `model` in the order they are written.
pub(super) fn patch_order(model: &BlockMeshModel) -> Vec<String> {
    (patches_in_write_order(model).into_iter())
        .map(|patch| patch.name.clone())
        .collect()
}

/// `settings` without what names elements by id, the order of the patches ([`patch_order`])
/// and the references ([`are_references_same`]) and the couples ([`marks::couples_in_file`]).
pub(super) fn plain_settings(settings: &Settings) -> Settings {
    Settings {
        patch_order: Vec::new(),
        references: Vec::new(),
        relations: Vec::new(),
        locks: BTreeMap::new(),
        point_expressions: BTreeMap::new(),
        cell_expressions: BTreeMap::new(),
        patch_degenerate_faces: BTreeMap::new(),
        non_conformal: NonConformalSetup {
            couples: Vec::new(),
            ..settings.non_conformal.clone()
        },
        ..settings.clone()
    }
}

/// An edge's curve, from its lower to its higher end.
pub(super) struct Curve {
    /// Its kind, with the names of a projection.
    pub(super) kind: String,
    /// The points that shape it.
    pub(super) points: Vec<DVec3>,
}

impl Curve {
    pub(super) fn of(start: DVec3, end: DVec3, shape: &LineShape, is_reversed: bool) -> Self {
        let kind = match shape {
            // Written as nothing, and straight.
            LineShape::Spline(points)
            | LineShape::PolyLine(points)
            | LineShape::BSpline(points)
                if points.is_empty() =>
            {
                "straight".to_string()
            }
            LineShape::Straight => "straight".to_string(),
            LineShape::ArcThroughPoint(_) => "arc".to_string(),
            LineShape::ArcAngleAxis { .. } => "angle".to_string(),
            LineShape::Spline(_) => "spline".to_string(),
            LineShape::PolyLine(_) => "polyLine".to_string(),
            LineShape::BSpline(_) => "BSpline".to_string(),
            LineShape::Project(names) => format!("project {}", names.join(" ")),
            LineShape::ProjectCurve(names) => format!("projectCurve {}", names.join(" ")),
        };
        let mut points = handle_points(start, end, shape);
        if is_reversed {
            points.reverse();
        }
        Self { kind, points }
    }

    pub(super) fn is_close_to(&self, other: &Self, tolerance: f64) -> bool {
        self.kind == other.kind
            && self.points.len() == other.points.len()
            && (self.points.iter().zip(&other.points))
                .all(|(a, b)| a.distance(*b) <= 100.0 * tolerance)
    }
}

/// How far apart two positions may be and count as the same in a file of `digits`
/// significant digits.
pub(super) fn tolerance(file: &BlockMeshModel, digits: u32) -> f64 {
    let furthest = (file.iter_vertices())
        .map(|(_, v)| v.world_position.abs().max_element())
        .fold(0.0, f64::max);
    furthest.max(f64::MIN_POSITIVE) * 10_f64.powi(1 - digits.min(15) as i32)
}
