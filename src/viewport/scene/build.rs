//! Building the scene from the model: points, lines, faces and blocks, in the order each needs
//! the ones before.

use super::{ModelScene, SceneBlock, SceneLine, ScenePoint};
use crate::selection::ElementKind;
use crate::viewport::bounds_of;
use crate::viewport::scene::divisions::Divisions;
use crate::viewport::scene::faces;
use crate::viewport::scene::faces::FaceRole;
use crate::viewport::scene::faces::{FaceInfo, build_face, face_infos, patches_in_order};
use crate::viewport::scene::projection::ProjectionPreview;
use crate::viewport::scene::stacks::SceneStack;
use crate::viewport::scene::stacks::{StackCandidate, find_stacks};
use crate::viewport::scene::surface::{blocks_by_face, face_key};
use glam::DVec3;
use mesh_model::{
    BlockId, BlockMeshModel, FaceKind, HEX_EDGE_CORNERS, LineShape, VertexId, sample_line_shape,
};
use std::collections::{HashMap, HashSet};

/// Points per quarter circle or spline segment when sampling curves.
pub(super) const CURVE_SAMPLES_PER_SPAN: usize = 12;

/// Two point ids with the smaller first, as a key for the line between them.
pub(super) fn ordered_pair(a: VertexId, b: VertexId) -> (VertexId, VertexId) {
    (a.min(b), a.max(b))
}

impl ModelScene {
    /// Samples every line, fills in every face and collects every point of `model`. What is
    /// projected onto geometry is drawn where it is written, lines as dashed stand-ins.
    pub fn from_model(model: &BlockMeshModel) -> Self {
        Self::from_model_previewing(model, None)
    }

    /// [`Self::from_model`], with what is projected onto geometry put where blockMesh will
    /// put it, as far as `preview` has the surfaces: projected points sit on their geometry
    /// (and everything that ends at them starts there), projected edges run along it, and
    /// projected faces and their cell divisions lie on it.
    pub fn from_model_previewing(
        model: &BlockMeshModel,
        preview: Option<&ProjectionPreview>,
    ) -> Self {
        let metres_per_unit =
            dialects::openfoam14::metres_per_dictionary_unit(&model.settings().scaling);
        let mut scene = Self::default();
        scene.add_points(model, preview);
        scene.add_lines(model, preview, metres_per_unit);
        scene.add_faces(model, preview, metres_per_unit);
        scene.add_blocks(model);
        let projected_faces: HashMap<Vec<VertexId>, &str> = model
            .iter_faces()
            .filter_map(|(_, face)| match &face.kind {
                FaceKind::Project(name) => {
                    Some((face_key(face.vertices.iter().copied()), name.as_str()))
                }
                _ => None,
            })
            .collect();
        scene.divisions = Divisions::of(
            model,
            |from, to| scene.side_between(from, to),
            &|face, points, n| {
                let name = projected_faces.get(face)?;
                preview?.face(name, &points(), n, metres_per_unit)
            },
        );
        scene.stacks = scene.find_all_stacks();
        let points = scene.points.iter().map(|p| p.position);
        let on_lines = scene.lines.iter().flat_map(|l| l.points.iter().copied());
        scene.bounds = bounds_of(points.chain(on_lines));
        scene
    }

    /// The points, projected ones where `preview` puts them.
    pub(super) fn add_points(
        &mut self,
        model: &BlockMeshModel,
        preview: Option<&ProjectionPreview>,
    ) {
        for (id, vertex) in model.iter_vertices() {
            let written = vertex.world_position;
            let projected = preview
                .and_then(|p| p.point(written, &vertex.projection_geometry))
                .filter(|on_geometry| on_geometry.is_finite());
            self.point_index.insert(id, self.points.len());
            self.points.push(ScenePoint {
                id,
                position: projected.unwrap_or(written),
                name: vertex.name.clone(),
                is_projected: !vertex.projection_geometry.is_empty(),
                written: projected
                    .filter(|on_geometry| *on_geometry != written)
                    .map(|_| written),
            });
        }
    }

    /// The lines, sampled; a line on no face and no block is free.
    pub(super) fn add_lines(
        &mut self,
        model: &BlockMeshModel,
        preview: Option<&ProjectionPreview>,
        metres_per_unit: f64,
    ) {
        let mut face_sides: HashSet<(VertexId, VertexId)> = HashSet::new();
        for (_, face) in model.iter_faces() {
            let corners = &face.vertices;
            let next = corners.iter().cycle().skip(1);
            face_sides.extend(corners.iter().zip(next).map(|(a, b)| ordered_pair(*a, *b)));
        }
        for (_, block) in model.iter_blocks() {
            let ends = HEX_EDGE_CORNERS.map(|ends| ends.map(|corner| block.vertices[corner]));
            face_sides.extend(ends.map(|[a, b]| ordered_pair(a, b)));
        }
        for (id, line) in model.iter_lines() {
            let (Some(start), Some(end)) = (
                self.point_position(line.start),
                self.point_position(line.end),
            ) else {
                continue;
            };
            let on_geometry = match (&line.shape, preview) {
                (LineShape::Project(names), Some(preview)) => preview
                    .drawn_edge(start, end, names, metres_per_unit)
                    .filter(|points| points.iter().all(|p| p.is_finite())),
                _ => None,
            };
            let is_projected = matches!(
                line.shape,
                LineShape::Project(_) | LineShape::ProjectCurve(_)
            );
            let is_stand_in = on_geometry.is_none() && is_projected;
            let points = match on_geometry {
                Some(points) => points.as_ref().clone(),
                None => sample_line_shape(start, end, &line.shape, CURVE_SAMPLES_PER_SPAN),
            };
            let ends = ordered_pair(line.start, line.end);
            self.line_index.insert(id, self.lines.len());
            self.line_by_ends.insert(ends, self.lines.len());
            self.lines.push(SceneLine {
                points,
                ends: (line.start, line.end),
                is_stand_in,
                is_free: !face_sides.contains(&ends),
            });
        }
    }

    /// The faces, filled in from the lines between their corners, and the patches they show.
    pub(super) fn add_faces(
        &mut self,
        model: &BlockMeshModel,
        preview: Option<&ProjectionPreview>,
        metres_per_unit: f64,
    ) {
        self.patches = patches_in_order(model);
        let default_patch = model.settings().default_patch.as_ref();
        self.default_patch =
            default_patch.map(|p| (p.name.clone(), p.patch_type.type_word().to_string()));
        let infos = face_infos(model, &self.patches);
        for (id, face) in model.iter_faces() {
            let info = infos.get(&id).cloned().unwrap_or(FaceInfo {
                role: FaceRole::Loose,
                owner_centre: None,
            });
            let side_between = |from: VertexId, to: VertexId| self.side_between(from, to);
            let onto_geometry = |points: &[DVec3], n: (usize, usize)| match (&face.kind, preview) {
                (FaceKind::Project(name), Some(preview)) => {
                    preview.face(name, points, n, metres_per_unit)
                }
                _ => None,
            };
            let projection: Option<&faces::GridProjection> =
                matches!(face.kind, FaceKind::Project(_)).then_some(&onto_geometry);
            if let Some(built) = build_face(id, info, &face.vertices, side_between, projection) {
                self.face_index.insert(id, self.faces.len());
                self.faces.push(built);
            }
        }
    }

    /// The blocks with their regions, and which faces belong to which.
    pub(super) fn add_blocks(&mut self, model: &BlockMeshModel) {
        let users = blocks_by_face(model);
        self.regions = crate::editing::regions::region_names(model);
        let mut block_index: HashMap<BlockId, usize> = HashMap::new();
        for (id, block) in model.iter_blocks() {
            block_index.insert(id, self.blocks.len());
            let zone = block.zone.as_ref();
            self.blocks.push(SceneBlock {
                id,
                corners: face_key(block.vertices.iter().copied()),
                faces: Vec::new(),
                region: zone.and_then(|zone| self.regions.iter().position(|r| r == zone)),
            });
        }
        self.blocks_of_face = vec![Vec::new(); self.faces.len()];
        for (face_index, face) in self.faces.iter().enumerate() {
            let key = face_key(face.corners.iter().copied());
            for block_id in users.get(&key).into_iter().flatten() {
                if let Some(block) = block_index.get(block_id) {
                    self.blocks[*block].faces.push(face_index);
                    self.blocks_of_face[face_index].push(*block);
                }
            }
        }
    }

    /// The stacks of points, lines and faces: points by their position, lines by the
    /// positions of their ends, faces by those of their corners.
    pub(super) fn find_all_stacks(&self) -> Vec<SceneStack> {
        let position_of =
            |id: &VertexId| self.point_index.get(id).map(|i| self.points[*i].position);
        let mut stacks = find_stacks(
            ElementKind::Point,
            self.points
                .iter()
                .filter(|p| !self.hidden.points.contains(&p.id))
                .map(|p| StackCandidate {
                    key: vec![p.id],
                    positions: vec![p.position],
                    anchor: p.position,
                }),
        );
        stacks.extend(find_stacks(
            ElementKind::Line,
            self.lines
                .iter()
                .enumerate()
                .filter(|(i, _)| !self.is_line_hidden(*i))
                .filter_map(|(_, line)| {
                    let ends = [line.ends.0, line.ends.1];
                    Some(StackCandidate {
                        key: face_key(ends),
                        positions: ends.iter().map(position_of).collect::<Option<Vec<_>>>()?,
                        anchor: line.points[line.points.len() / 2],
                    })
                }),
        ));
        stacks.extend(find_stacks(
            ElementKind::Face,
            self.faces
                .iter()
                .enumerate()
                .filter(|(i, _)| !self.is_face_hidden(*i))
                .filter_map(|(_, face)| {
                    let key = face_key(face.corners.iter().copied());
                    let positions = key.iter().map(position_of).collect::<Option<Vec<_>>>()?;
                    let anchor = positions.iter().sum::<DVec3>() / positions.len().max(1) as f64;
                    Some(StackCandidate {
                        key,
                        positions,
                        anchor,
                    })
                }),
        ));
        stacks
    }
}
