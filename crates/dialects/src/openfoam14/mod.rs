//! The OpenFOAM 14 (Foundation) `blockMeshDict` dialect.
//!
//! Writing happens in two steps. `ExportPlan` decides what can be written at all (labels,
//! which blocks, which scaling). `check` reports everything noteworthy about the model and
//! the plan, and `write` renders the plan. Neither step ever blocks an export because of a
//! model problem: elements that cannot be expressed are left out and reported.

mod block_checks;
mod check;
pub mod coupled_checks;
mod format;
pub use format::{
    KNOWN_UNITS, SIGNIFICANT_DIGITS_RANGE, exact, is_valid_word, metres_per_unit, unit_display_name,
};
mod geometry_specs;
pub use geometry_specs::{SHOWN_GEOMETRY_TYPES, surface_spec};
mod grading_checks;
pub mod non_conformal;
mod quality_checks;
mod relation_comments;
mod variables;
pub use grading_checks::{CELL_SIZE_JUMP_FACTOR, STEEP_GRADING_FACTOR, steepest_step};
mod read;
mod shared_edges;
mod write;
pub use write::patches_in_write_order;

use std::collections::{BTreeMap, BTreeSet};

use mesh_model::{
    BlockId, BlockMeshModel, FaceId, HEX_EDGE_CORNERS, HEX_FACE_CORNERS, LineId, LineShape,
    Scaling, VertexId, hex_face_loops, is_same_loop,
};

use crate::{
    CompanionFile, Dialect, ExportError, ExportOptions, ExportOutput, ImportError, ImportOutput,
    Issue,
};
pub use non_conformal::NON_CONFORMAL_DICT;

/// The OpenFOAM 14 (Foundation) dialect.
#[derive(Clone, Copy, Debug, Default)]
pub struct OpenFoam14;

/// Metres per dictionary unit for a scaling keyword (`units [mm]` gives 0.001), so values
/// can be shown and typed in the units the file uses; 1 for a scaling that cannot be
/// written (which the check reports).
pub fn metres_per_dictionary_unit(scaling: &Scaling) -> f64 {
    format::scale_factor(scaling).unwrap_or(1.0)
}

/// A block that will be written, with its six face loops (repeated corners removed).
#[derive(Clone, Debug)]
pub(crate) struct WritableBlock {
    /// The block in the model.
    pub(crate) id: BlockId,
    /// Face loops in blockMesh face order.
    pub(crate) face_loops: [Vec<VertexId>; 6],
    /// The four corners of each face exactly as the block lists them, repeats included.
    pub(crate) face_corners: [[VertexId; 4]; 6],
}

/// The start of every comment that keeps loose geometry in a written dictionary: the
/// heading, `// gui4blockMesh loose-edge (3 7)` and `// gui4blockMesh loose-face (3 7 8 9)`,
/// or for a curved edge and a projected face what the lists `edges` and `faces` would say:
/// `loose-edge arc 3 7 (0.5 1 0)`, `loose-face project (3 7 8 9) sphere`.
pub(crate) const LOOSE_GEOMETRY_MARKER: &str = PROGRAM_COMMENT;

/// The start of every comment gui4blockMesh writes for itself; blockMesh ignores them and the
/// reader reads them back.
pub const PROGRAM_COMMENT: &str = "// gui4blockMesh";

/// Edges and faces that no written block uses, which a dictionary can keep only as comments.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LooseGeometry {
    /// Lines that are no edge of a written block; straight sides of loose faces are left out,
    /// as they come with the face.
    pub(crate) edges: Vec<LineId>,
    /// Faces that no written block uses.
    pub(crate) faces: Vec<FaceId>,
}

/// Everything decided before a single character is written.
#[derive(Clone, Debug)]
pub(crate) struct ExportPlan {
    /// The scaling keyword to write.
    pub(crate) scaling: Scaling,
    /// Metres per dictionary unit.
    pub(crate) factor: f64,
    /// Points in file order: the position in this list is the point's index.
    pub(crate) vertex_order: Vec<VertexId>,
    /// Label used for each point in blocks, edges, faces and patches.
    pub(crate) vertex_labels: BTreeMap<VertexId, String>,
    /// Points whose name was unusable (invalid or duplicate) and which fall back to an index.
    pub(crate) vertices_with_unusable_name: Vec<VertexId>,
    /// Blocks that will be written, in file order.
    pub(crate) blocks: Vec<WritableBlock>,
    /// The places in `blocks` of those at each point.
    blocks_at: BTreeMap<VertexId, Vec<usize>>,
    /// True to keep loose geometry as marked comments.
    pub(crate) keeps_loose_geometry: bool,
    /// True to write numbers only, no variables ([`ExportOptions::evaluates_expressions`]).
    pub(crate) evaluates_expressions: bool,
    /// True to leave the program's own comments out ([`ExportOptions::leaves_comments_out`]).
    pub(crate) leaves_comments_out: bool,
}

impl ExportPlan {
    /// The model's largest extent along x, y or z, in dictionary units: the size that sets
    /// which lengths are too small to write (`format::with_digits`).
    pub(crate) fn extent(&self, model: &BlockMeshModel) -> f64 {
        let mut low = glam::DVec3::splat(f64::INFINITY);
        let mut high = glam::DVec3::splat(f64::NEG_INFINITY);
        for (_, vertex) in model.iter_vertices() {
            low = low.min(vertex.world_position);
            high = high.max(vertex.world_position);
        }
        let size = (high - low).max_element();
        if size.is_finite() {
            size / self.factor
        } else {
            0.0
        }
    }

    /// Builds the plan.
    ///
    /// # Errors
    /// [`ExportError`] when the scaling is unsupported or invalid.
    pub(crate) fn build(
        model: &BlockMeshModel,
        options: &ExportOptions,
    ) -> Result<Self, ExportError> {
        let scaling = options
            .scaling
            .clone()
            .unwrap_or_else(|| model.settings().scaling.clone());
        let factor = format::scale_factor(&scaling)?;

        let vertex_order: Vec<VertexId> = model.iter_vertices().map(|(id, _)| id).collect();
        let mut vertex_labels = BTreeMap::new();
        let mut vertices_with_unusable_name = Vec::new();
        let mut taken_names = BTreeSet::new();
        for (index, id) in vertex_order.iter().enumerate() {
            let named = model.vertex(*id).and_then(|v| v.name.clone());
            let label = match named {
                Some(name) if format::is_valid_word(&name) && taken_names.insert(name.clone()) => {
                    name
                }
                Some(_) => {
                    vertices_with_unusable_name.push(*id);
                    index.to_string()
                }
                None => index.to_string(),
            };
            vertex_labels.insert(*id, label);
        }

        let blocks: Vec<WritableBlock> = model
            .iter_blocks()
            .filter(|(_, block)| block.vertices.iter().all(|v| model.vertex(*v).is_some()))
            .map(|(id, block)| WritableBlock {
                id,
                face_loops: hex_face_loops(&block.vertices),
                face_corners: HEX_FACE_CORNERS.map(|corners| corners.map(|i| block.vertices[i])),
            })
            .collect();
        let mut blocks_at: BTreeMap<VertexId, Vec<usize>> = BTreeMap::new();
        for (place, block) in blocks.iter().enumerate() {
            let corners: BTreeSet<VertexId> = block.face_loops.iter().flatten().copied().collect();
            for corner in corners {
                blocks_at.entry(corner).or_default().push(place);
            }
        }

        Ok(Self {
            scaling,
            factor,
            vertex_order,
            vertex_labels,
            vertices_with_unusable_name,
            blocks,
            blocks_at,
            keeps_loose_geometry: options.keeps_loose_geometry,
            evaluates_expressions: options.evaluates_expressions,
            leaves_comments_out: options.leaves_comments_out,
        })
    }

    /// The edges of the written blocks by their points, the lower id first.
    pub(crate) fn block_edges(&self, model: &BlockMeshModel) -> BTreeSet<(VertexId, VertexId)> {
        let blocks = self.blocks.iter().filter_map(|b| model.block(b.id));
        let edges =
            blocks.flat_map(|b| HEX_EDGE_CORNERS.map(|corners| corners.map(|c| b.vertices[c])));
        edges.map(|[a, b]| (a.min(b), a.max(b))).collect()
    }

    /// The loose geometry of `model` under this plan: faces of three or four labelled points
    /// that no written block uses, and lines between labelled points that are no edge of a
    /// written block; not the straight sides of those faces. In the order of their points, not
    /// of their ids, which change when the file is read again.
    pub(crate) fn loose_geometry(&self, model: &BlockMeshModel) -> LooseGeometry {
        let mut faces: Vec<(FaceId, &Vec<VertexId>)> = (model.iter_faces())
            .map(|(id, face)| (id, &face.vertices))
            .filter(|(_, points)| {
                (3..=4).contains(&points.len())
                    && self.is_loop_writable(points)
                    && self.count_blocks_using_loop(points) == 0
            })
            .collect();
        faces.sort_by_cached_key(|(_, points)| {
            let mut key = (*points).clone();
            key.sort();
            key
        });
        let pair = |a: VertexId, b: VertexId| (a.min(b), a.max(b));
        let of_blocks = self.block_edges(model);
        let sides: BTreeSet<(VertexId, VertexId)> = (faces.iter())
            .flat_map(|(_, points)| {
                (0..points.len()).map(|i| pair(points[i], points[(i + 1) % points.len()]))
            })
            .collect();
        let mut edges: Vec<(LineId, (VertexId, VertexId))> = (model.iter_lines())
            .filter(|(_, line)| {
                let ends = pair(line.start, line.end);
                self.vertex_labels.contains_key(&line.start)
                    && self.vertex_labels.contains_key(&line.end)
                    && !of_blocks.contains(&ends)
                    && !(line.shape == LineShape::Straight && sides.contains(&ends))
            })
            .map(|(id, line)| (id, pair(line.start, line.end)))
            .collect();
        edges.sort_by_key(|(_, ends)| *ends);
        LooseGeometry {
            edges: edges.into_iter().map(|(id, _)| id).collect(),
            faces: faces.into_iter().map(|(id, _)| id).collect(),
        }
    }

    /// Label of a point.
    pub(crate) fn label(&self, id: VertexId) -> &str {
        self.vertex_labels.get(&id).map_or("?", String::as_str)
    }

    /// The four labels of a face, space separated, ready to be wrapped in parentheses.
    ///
    /// OpenFOAM faces always have four points. A collapsed (triangular) face keeps the
    /// collapse exactly as the block that uses it lists it: corner `3` collapsed onto `0`
    /// gives `0 1 2 0`, corner `0` collapsed onto `1` gives `1 1 2 3`, and so on. If no
    /// written block uses the triangle, its first point is repeated at the end.
    pub(crate) fn loop_labels(&self, loop_ids: &[VertexId]) -> String {
        let mut labels: Vec<&str> = loop_ids.iter().map(|v| self.label(*v)).collect();
        if loop_ids.len() == 3 {
            let from_block = self.blocks_at(loop_ids).find_map(|block| {
                block
                    .face_loops
                    .iter()
                    .zip(&block.face_corners)
                    .find(|(face_loop, _)| is_same_loop(face_loop, loop_ids))
                    .map(|(_, corners)| corners)
            });
            labels = match from_block {
                Some(corners) => corners.iter().map(|v| self.label(*v)).collect(),
                None => {
                    labels.push(labels[0]);
                    labels
                }
            };
        }
        labels.join(" ")
    }

    /// True if every point of the loop exists in the model and so has a label.
    pub(crate) fn is_loop_writable(&self, loop_ids: &[VertexId]) -> bool {
        loop_ids.iter().all(|v| self.vertex_labels.contains_key(v))
    }

    /// The written blocks at the first point of `loop_ids`.
    fn blocks_at(&self, loop_ids: &[VertexId]) -> impl Iterator<Item = &WritableBlock> {
        let places = loop_ids.first().and_then(|id| self.blocks_at.get(id));
        (places.into_iter().flatten()).map(|place| &self.blocks[*place])
    }

    /// How many written blocks have the given loop as one of their sides.
    pub(crate) fn count_blocks_using_loop(&self, loop_ids: &[VertexId]) -> usize {
        self.blocks_at(loop_ids)
            .filter(|b| b.face_loops.iter().any(|l| is_same_loop(l, loop_ids)))
            .count()
    }
}

impl OpenFoam14 {
    /// The entries of `model` as dictionary text, without the banner and unchecked: also for
    /// a model without a block, which [`Dialect::write`] refuses. For text kept inside
    /// comments; [`Dialect::read`] reads it back.
    ///
    /// # Errors
    /// [`ExportError`] when the scaling is unsupported or invalid.
    pub fn entries_text(
        &self,
        model: &BlockMeshModel,
        options: &ExportOptions,
    ) -> Result<String, ExportError> {
        let plan = ExportPlan::build(model, options)?;
        Ok(format::with_digits(
            options.significant_digits,
            plan.extent(model),
            || write::render_entries(model, &plan),
        ))
    }

    /// The label a written dictionary has for each point of `model`: its index, or its name.
    pub fn point_labels(&self, model: &BlockMeshModel) -> BTreeMap<VertexId, String> {
        ExportPlan::build(model, &ExportOptions::default())
            .map(|plan| plan.vertex_labels)
            .unwrap_or_default()
    }

    /// `text`, a written dictionary, with `lines` (comments) before its closing line.
    pub fn with_comment_lines(&self, text: &str, lines: &str) -> String {
        let body = text.strip_suffix(format::FOOTER).unwrap_or(text);
        format!("{body}{lines}\n{}", format::FOOTER)
    }
}

impl Dialect for OpenFoam14 {
    fn name(&self) -> &'static str {
        "OpenFOAM 14 (Foundation)"
    }

    fn check(
        &self,
        model: &BlockMeshModel,
        options: &ExportOptions,
    ) -> Result<Vec<Issue>, ExportError> {
        let plan = ExportPlan::build(model, options)?;
        Ok(check::collect_issues(model, &plan))
    }

    fn write(
        &self,
        model: &BlockMeshModel,
        options: &ExportOptions,
    ) -> Result<ExportOutput, ExportError> {
        let plan = ExportPlan::build(model, options)?;
        if plan.blocks.is_empty() {
            return Err(ExportError::NoBlocks);
        }
        let issues = check::collect_issues(model, &plan);
        let text = format::with_digits(options.significant_digits, plan.extent(model), || {
            write::render(model, &plan)
        });
        let loose = plan.loose_geometry(model);
        let companion_files = non_conformal::render(&model.settings().non_conformal)
            .map(|text| CompanionFile {
                file_name: NON_CONFORMAL_DICT.to_string(),
                text,
            })
            .into_iter()
            .collect();
        Ok(ExportOutput {
            text,
            issues,
            n_loose_edges: loose.edges.len(),
            n_loose_faces: loose.faces.len(),
            companion_files,
        })
    }

    fn read(
        &self,
        text: &str,
        includes: &dyn foam_dict::IncludeResolver,
    ) -> Result<ImportOutput, ImportError> {
        read::read_dictionary(text, includes)
    }
}
