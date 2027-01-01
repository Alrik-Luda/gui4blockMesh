//! The order of the ids of what the steps made, for files whose steps need it.
//!
//! ```text
//! // gui4blockMesh ids edges 1 (1.1 1.2) 3 (o4 3.1) …
//! // gui4blockMesh ids faces 1 (1.1 1.2 1.3 1.4) …
//! // gui4blockMesh ids blocks 1 (1.1 … 1.8) …
//! ```
//!
//! Each element is the number of the step that made it and its points, in the order of the ids
//! in the program that wrote the file. A reader gives ids out as it meets the elements, which is
//! mostly the same order. Where it is not, a step that goes by the ids, such as one that turns
//! the corners of a block round or passes a count on, can end otherwise. So whoever writes the
//! steps reads them back ([`comes_back`]) and adds these lines if that gives something else.

use super::reader::{Reader, made_parts, tokens};
use super::writer::{Names, wrapped};
use super::{IDS_WORD, read};
use crate::editing::steps::StepTree;
use diagnostics::Severity;
use dialects::Dialect;
use dialects::openfoam14::{OpenFoam14, patches_in_write_order};
use foam_dict::NoIncludes;
use mesh_model::{BlockId, BlockMeshModel, FaceId, LineId, LineShape, VertexId};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// An element of a step in a file: the number of the step and the names of its points.
type Name = (usize, String);

/// The ids a file gives the elements of its steps.
#[derive(Default)]
pub(super) struct GivenIds {
    lines: BTreeMap<Name, LineId>,
    faces: BTreeMap<Name, FaceId>,
    blocks: BTreeMap<Name, BlockId>,
}

/// What names the element of step `maker` with `points`.
fn name_of(maker: usize, points: &[&str]) -> Name {
    (maker, points.join(" "))
}

impl GivenIds {
    /// True if the file gives none.
    pub(super) fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.faces.is_empty() && self.blocks.is_empty()
    }

    /// Takes `line`, the edges, faces or blocks in the order of their ids; `ids` gives those
    /// out. `None` if it cannot be read.
    pub(super) fn take(&mut self, line: &str, ids: &mut BlockMeshModel) -> Option<()> {
        let tokens = tokens(line)?;
        let kind = line.split_whitespace().next()?;
        for (maker, points) in made_parts(&tokens, kind)? {
            let name = name_of(maker, points);
            match kind {
                "edges" => drop(self.lines.insert(name, ids.allocate_line_id())),
                "faces" => drop(self.faces.insert(name, ids.allocate_face_id())),
                "blocks" => drop(self.blocks.insert(name, ids.allocate_block_id())),
                _ => return None,
            }
        }
        Some(())
    }

    /// The id of the edge of step `maker` with `points`.
    pub(super) fn line(&self, maker: usize, points: &[&str]) -> Option<LineId> {
        self.lines.get(&name_of(maker, points)).copied()
    }

    /// The id of the face of step `maker` with `points`.
    pub(super) fn face(&self, maker: usize, points: &[&str]) -> Option<FaceId> {
        self.faces.get(&name_of(maker, points)).copied()
    }

    /// The id of the block of step `maker` with `points`.
    pub(super) fn block(&self, maker: usize, points: &[&str]) -> Option<BlockId> {
        self.blocks.get(&name_of(maker, points)).copied()
    }
}

impl Reader {
    /// Gives the steps read the ids of all they made, also of what no other step picked.
    pub(super) fn give_ids(&mut self) {
        let given = std::mem::take(&mut self.given);
        for ((maker, points), id) in given.lines {
            if let Some((key, index)) = self.element(maker, &points) {
                self.steps[index].made.lines.entry(key).or_insert(id);
            }
        }
        for ((maker, points), id) in given.faces {
            if let Some((key, index)) = self.element(maker, &points) {
                self.steps[index].made.faces.entry(key).or_insert(id);
            }
        }
        for ((maker, points), id) in given.blocks {
            if let Some((key, index)) = self.element(maker, &points) {
                self.steps[index].made.blocks.entry(key).or_insert(id);
            }
        }
    }

    /// The key of the element of step `maker` with `points`, and the place of that step.
    fn element(&self, maker: usize, points: &str) -> Option<(Vec<VertexId>, usize)> {
        let points: Vec<&str> = points.split(' ').collect();
        let index = maker.checked_sub(1).filter(|i| *i < self.steps.len())?;
        Some((self.key(&points)?, index))
    }
}

/// The lines with the order of the ids of what the steps of `tree` made, the points by `names`.
pub(super) fn id_lines(tree: &StepTree, names: &Names) -> Vec<String> {
    let (mut lines, mut faces, mut blocks) = (Vec::new(), Vec::new(), Vec::new());
    for (number, step) in (1..).zip(tree.steps()) {
        let made = &step.made;
        lines.extend(made.lines.iter().map(|(key, id)| (*id, number, key)));
        faces.extend(made.faces.iter().map(|(key, id)| (*id, number, key)));
        blocks.extend(made.blocks.iter().map(|(key, id)| (*id, number, key)));
    }
    let mut found = Vec::new();
    found.extend(id_line("edges", lines, names));
    found.extend(id_line("faces", faces, names));
    found.extend(id_line("blocks", blocks, names));
    found
}

/// The lines for the elements `made` of one kind: each by its id, the number of its step and
/// its points.
fn id_line<Id: Ord>(
    word: &str,
    mut made: Vec<(Id, usize, &Vec<VertexId>)>,
    names: &Names,
) -> Vec<String> {
    made.sort();
    let mut line = format!("{IDS_WORD}{word}");
    let mut is_empty = true;
    for (_, number, key) in made {
        let mut points = key.clone();
        points.sort_by_key(|id| names.rank(*id));
        let points: Option<Vec<&str>> = (points.iter())
            .map(|id| names.names.get(id).map(String::as_str))
            .collect();
        // One through a point that is not made any more cannot come again.
        if let Some(points) = points {
            let _ = write!(line, " {number} ({})", points.join(" "));
            is_empty = false;
        }
    }
    match is_empty {
        true => Vec::new(),
        false => wrapped(&line),
    }
}

/// True if whoever opens the dictionary `text` with the lines `steps` gets the steps back, and
/// the mesh of `model` with everything in its order.
pub(super) fn comes_back(text: &str, steps: &str, model: &BlockMeshModel) -> bool {
    let Ok(file) = OpenFoam14.read(text, &NoIncludes) else {
        return false;
    };
    let whole = format!("{text}\n{steps}");
    read(&whole, &file.model, &NoIncludes).is_some_and(|read| {
        read.note.0 == Severity::Note && Order::of(&read.model) == Order::of(model)
    })
}

/// What is written of a model in the order it is written, by the places of the points.
#[derive(PartialEq)]
struct Order {
    /// The corners of the blocks.
    blocks: Vec<Vec<usize>>,
    /// The ends of the curved edges.
    curves: Vec<Vec<usize>>,
    /// The faces of each patch: blockMesh numbers the faces of the mesh in this order.
    patches: Vec<(String, Vec<Vec<usize>>)>,
}

impl Order {
    fn of(model: &BlockMeshModel) -> Self {
        let places: BTreeMap<VertexId, usize> = (model.iter_vertices().enumerate())
            .map(|(place, (id, _))| (id, place))
            .collect();
        let places = |points: &[VertexId]| -> Vec<usize> {
            (points.iter().filter_map(|id| places.get(id).copied())).collect()
        };
        Self {
            blocks: (model
                .iter_blocks()
                .map(|(_, block)| places(&block.vertices)))
            .collect(),
            curves: (model.iter_lines())
                .filter(|(_, line)| line.shape != LineShape::Straight)
                .map(|(_, line)| places(&[line.start, line.end]))
                .collect(),
            patches: (patches_in_write_order(model).into_iter())
                .map(|patch| {
                    let faces = patch.faces.iter().filter_map(|id| model.face(*id));
                    let faces = faces.map(|face| places(&face.vertices)).collect();
                    (patch.name.clone(), faces)
                })
                .collect(),
        }
    }
}
