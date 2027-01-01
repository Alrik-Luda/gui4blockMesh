//! The steps of the step tree in the dictionary, as comments blockMesh skips.
//!
//! ```text
//! // gui4blockMesh steps 1 digits 12 loose yes body 0c5e…
//! // gui4blockMesh opened| vertices
//! // gui4blockMesh opened| (
//! // gui4blockMesh opened| );
//! // gui4blockMesh opened-points 0 1 -
//! // gui4blockMesh opened-couples …
//! // gui4blockMesh step vertex new 2 (0 0 0)
//! // gui4blockMesh step off edge o1 1.1
//! // gui4blockMesh step auto face 1.1 2.1 3.1 edges 4 (1.1 2.1) 5 (2.1 3.1) 6 (1.1 3.1)
//! // gui4blockMesh step block 1.1 … new 7 (4=L*2 1 0) cells 10 typed (10 7=n 10)
//! // gui4blockMesh + faces 9 (1.1 2.1 3.1 4.1) 0 (o1 o2 o3 o4)
//! // gui4blockMesh step extrude depth 2=L toward (0 0 1) cells 10 typed 5=n faces 9 (1.1 2.1 3.1 4.1)
//! // gui4blockMesh + copies 1.1 8 2.1 9 3.1 10 4.1 11
//! // gui4blockMesh step move x by 0.5=L/4 y to 1 z onto 2.1 0 pivot middle anchored blocks 10 (1.1 …)
//! // gui4blockMesh step rotate 30 axis (0 0 1) pivot 1.1 points 2.1 edges 4 (1.1 2.1)
//! // gui4blockMesh step scale (2 1 1) axes (1 0 0 0 1 0 0 0 1) pivot at (0 0 0) faces 9 (…)
//! // gui4blockMesh step delete faces 9 (…)
//! // gui4blockMesh step outside at 1.1 (0.5 0 0)
//! // gui4blockMesh ids faces 1 (1.1 1.2 1.3 1.4) …
//! ```
//!
//! The lines of Revolve, Pattern, Subdivide, Split, Join and Merge are described in `builds`,
//! those of edge shapes, cells, grading and block lengths in `adjustments`, those of patches,
//! regions, references and non-conformal couples in `marks`, those of relations and locks in
//! `relations`. `references A B` after what was picked are the picked
//! reference planes and axes.
//!
//! The lines `ids`, the order of what the steps made, are only in files that need them (`ids`).
//!
//! The first line holds the format's version, how the file was written, and the fingerprint
//! of everything else in it; after `gone`, the points of steps that are not in the file, each
//! with the label of the point that comes next by id (`-`: none), since relations settle ties
//! by the ids. `opened|` holds the model before the first step as a dictionary
//! of its own; `opened-points` the label each of its points has in the file (`-`: none);
//! `opened-couples` its non-conformal couples, which a dictionary does not hold. Its elements
//! are steps too, made again from it when it is read (`editing::step_opened`); `opened-off`
//! has the places of those switched off by hand (from 0).
//! Then a line per step, in order; `+` goes on with the line before. `off` is a step
//! switched off by hand, `auto` one a preference made.
//!
//! A point is `o4`, the fourth of the opened model (from 0), or `3.1`, the first corner of
//! step 3. `copies` lists the points a step copied, each with its copy's label in the file; the
//! second copy of step 11 is `11.2`. `new` makes a point: its label in the file and its position (dictionary units; `4=L*2`
//! is an expression with what it gave, `~` for a space and square brackets for round ones),
//! `anchored` if it was typed. A
//! picked edge, face or block is the number of the step that made it (0: the opened model) and
//! its points. A move goes `by` a distance, `to` a place, or `onto` a point (with where that
//! was along the axis); `axes` holds the directions of a move in local coordinates.
//!
//! # Reading
//!
//! The file is the truth. If its fingerprint is still that of the text the steps were
//! written with, carrying them out gives the model. If it was changed outside the program,
//! `follow` makes the steps follow it: what a step made and the file lacks suppresses the
//! step, moved points become a step of their own at the end, what was added becomes steps
//! that create it, and other cells, gradings, edge shapes, patches and regions steps that set
//! them. If the model still differs, the steps are left out and the file is opened
//! as it is.

mod adjustments;
mod builds;
mod compare;
mod follow;
mod ids;
mod marks;
mod reader;
mod relations;
mod writer;

use std::collections::{BTreeMap, BTreeSet};

use diagnostics::Severity;
use dialects::openfoam14::{PROGRAM_COMMENT, exact};
use foam_dict::IncludeResolver;
use mesh_model::{
    BlockId, BlockMeshModel, FaceId, FaceKind, LineId, LineShape, VertexId, model_scale,
};
use text_src::{Message, ReportId, report};

use self::compare::{
    Curve, expressions, is_same, loops_and_sides, mapped, match_points, tolerance,
};
use self::follow::follow;
use self::reader::{Reader, Token, Written, logical_lines, read_written, step_value, value_of};
use self::writer::Writer;
pub use self::writer::write;
use crate::editing::steps::{OtherIds, Part, StepTree};
use crate::selection::element_key;

/// The version of the format written.
const VERSION: u32 = 1;
/// The significant digits to expect of a file written without a limit, since the steps are
/// worked out again.
const EXACT_DIGITS: u32 = 12;
/// The longest line written, in characters; a longer step goes on in the next line.
const LINE_WIDTH: usize = 110;
/// How far two unit directions may differ and count as the same.
const SAME_DIRECTION: f64 = 1e-5;

/// The words after [`PROGRAM_COMMENT`] that start the lines of the steps.
const STEPS_WORD: &str = "steps ";
const OPENED_WORD: &str = "opened|";
const OPENED_POINTS_WORD: &str = "opened-points";
const OPENED_COUPLES_WORD: &str = "opened-couples";
const OPENED_OFF_WORD: &str = "opened-off";
const STEP_WORD: &str = "step ";
const IDS_WORD: &str = "ids ";
const MORE_WORD: &str = "+ ";

/// What a line of the steps holds after the marker; `None` for any other line.
fn step_line(line: &str) -> Option<&str> {
    let rest = line
        .trim_start()
        .strip_prefix(PROGRAM_COMMENT)?
        .strip_prefix(' ')?;
    [
        STEPS_WORD,
        OPENED_WORD,
        OPENED_POINTS_WORD,
        OPENED_COUPLES_WORD,
        OPENED_OFF_WORD,
        STEP_WORD,
        IDS_WORD,
        MORE_WORD,
    ]
    .iter()
    .any(|word| rest.starts_with(word))
    .then_some(rest)
}

/// The fingerprint of everything in `text` but the lines of the steps, spaces at line ends
/// and empty lines.
fn body_fingerprint(text: &str) -> String {
    let mut body = String::new();
    for line in text.lines().map(str::trim_end) {
        if !line.is_empty() && step_line(line).is_none() {
            body.push_str(line);
            body.push('\n');
        }
    }
    project_storage::fingerprint_bytes(body.as_bytes())
}

/// An expression as one word: `~` for a space, square brackets for round ones.
fn expression_word(expression: &str) -> String {
    (expression.trim().chars())
        .map(|c| match c {
            '(' => '[',
            ')' => ']',
            c if c.is_whitespace() => '~',
            other => other,
        })
        .collect()
}

/// The steps read with a dictionary.
#[derive(Clone, Debug)]
pub struct ReadSteps {
    /// The steps, carried out; none if they had to be left out.
    pub tree: StepTree,
    /// The model they give, or the file's if they had to be left out.
    pub model: BlockMeshModel,
    /// What to say about it.
    pub note: (Severity, Message<ReportId>),
}

/// Reads the steps in `text`, the dictionary (or, from an autosave, the lines of the steps
/// alone) that gave `file`. `None` if it holds none.
pub fn read(
    text: &str,
    file: &BlockMeshModel,
    includes: &dyn IncludeResolver,
) -> Option<ReadSteps> {
    let lines = logical_lines(text);
    let header = lines
        .iter()
        .find_map(|line| line.strip_prefix(STEPS_WORD))?;
    let left_out = |id: ReportId, reason: Option<Message<ReportId>>, n: usize| ReadSteps {
        tree: StepTree::default(),
        model: file.clone(),
        note: (
            Severity::Warning,
            match reason {
                Some(reason) => Message::new(id).with_text("reason", reason),
                None => Message::new(id).with("n", n),
            },
        ),
    };
    let written = match read_written(header, &lines, file, includes) {
        Ok(written) => written,
        Err(reason) => return Some(left_out(report::steps::READ_UNREADABLE, Some(reason), 0)),
    };
    let n = written.tree.steps().len();
    let written = Written {
        tree: (written.tree).with_file_as_steps(&written.suppressed),
        ..written
    };
    let (tree, model) = written.tree.redone(&written.ids);
    let is_alone = text
        .lines()
        .all(|line| line.is_empty() || step_line(line).is_some());
    let is_body_same = is_alone || written.body == body_fingerprint(text);
    let tolerance = tolerance(file, written.digits);
    if is_body_same {
        // The file is as it was written, so all that can differ are the last digits, more of
        // them where a step works on what others made.
        let tolerance = tolerance.max(1e-7 * model_scale(file));
        let points = match_points(&model, file, &written.labels, tolerance);
        // The blocks and the curved edges get their ids in the file's order, so that they are
        // written in that order again.
        let in_order = match written.has_ids {
            true => None,
            false => in_order_of(&tree, &model, file, &points),
        };
        let (tree, model) = match in_order {
            Some(tree) => tree.redone(&model),
            None => (tree.clone(), model),
        };
        if is_same(&model, file, &points, tolerance, written.has_loose, true) {
            return Some(ReadSteps {
                tree,
                model,
                note: (
                    Severity::Note,
                    Message::new(report::steps::READ).with("n", n),
                ),
            });
        }
    }
    let followed = follow(&tree, file, &written, tolerance);
    Some(match followed {
        Some((tree, model, changes)) => ReadSteps {
            tree,
            model,
            note: (
                Severity::Warning,
                Message::new(report::steps::READ_CHANGED).with_text("changes", changes),
            ),
        },
        None => left_out(report::steps::READ_NOT_FOLLOWED, None, n),
    })
}

/// The ids of `in_file`, elements in the order a file has them, with those that give them that
/// order; none if they have it already.
fn ids_in_order<Id: Copy + Ord>(in_file: Vec<Id>) -> BTreeMap<Id, Id> {
    let mut in_order = in_file.clone();
    in_order.sort();
    if in_order == in_file {
        return BTreeMap::new();
    }
    in_file.into_iter().zip(in_order).collect()
}

/// `tree` with the blocks, curved edges and patch faces its steps made (`model`) numbered in the order
/// `file` has them, its points being those of `file` by `points`; `None` if they are already,
/// or do not match.
fn in_order_of(
    tree: &StepTree,
    model: &BlockMeshModel,
    file: &BlockMeshModel,
    points: &BTreeMap<VertexId, VertexId>,
) -> Option<StepTree> {
    let base = tree.base()?;
    // What was opened keeps its ids, and with them the order it was opened in.
    let opened: BTreeSet<Part> = (tree.steps().iter())
        .filter(|step| step.from_file.is_some())
        .flat_map(|step| {
            let made = &step.made;
            (made.lines.values().copied().map(Part::Line))
                .chain(made.faces.values().copied().map(Part::Face))
                .chain(made.blocks.values().copied().map(Part::Block))
        })
        .collect();
    let own: BTreeMap<Vec<VertexId>, BlockId> = (model.iter_blocks())
        .filter_map(|(id, block)| Some((mapped(&block.vertices, points)?, id)))
        .collect();
    let in_file: Option<Vec<BlockId>> = (file.iter_blocks())
        .map(|(_, block)| own.get(&element_key(&block.vertices)).copied())
        .collect();
    let blocks = (in_file?.into_iter())
        .filter(|id| base.block(*id).is_none() && !opened.contains(&Part::Block(*id)));
    let own: BTreeMap<Vec<VertexId>, LineId> = (model.iter_lines())
        .filter_map(|(id, line)| Some((mapped(&[line.start, line.end], points)?, id)))
        .collect();
    let lines = (file.iter_lines())
        .filter(|(_, line)| line.shape != LineShape::Straight)
        .filter_map(|(_, line)| own.get(&element_key(&[line.start, line.end])).copied())
        .filter(|id| base.line(*id).is_none() && !opened.contains(&Part::Line(*id)));
    let own: BTreeMap<Vec<VertexId>, FaceId> = (model.iter_faces())
        .filter_map(|(id, face)| Some((mapped(&face.vertices, points)?, id)))
        .collect();
    let mut seen = BTreeSet::new();
    // The faces of the list `faces` first: it is written in the order of the ids.
    let shaped = (file.iter_faces()).filter(|(_, face)| face.kind != FaceKind::Plain);
    let in_patches = (file.iter_patches()).flat_map(|patch| patch.faces.iter());
    let faces = (shaped.map(|(_, face)| face))
        .chain(in_patches.filter_map(|id| file.face(*id)))
        .filter_map(|face| own.get(&element_key(&face.vertices)).copied())
        .filter(|id| {
            let is_opened = base.face(*id).is_some() || opened.contains(&Part::Face(*id));
            !is_opened && seen.insert(*id)
        });
    let ids = OtherIds {
        blocks: ids_in_order(blocks.collect()),
        lines: ids_in_order(lines.collect()),
        faces: ids_in_order(faces.collect()),
    };
    (ids != OtherIds::default()).then(|| tree.with_ids(&ids))
}
