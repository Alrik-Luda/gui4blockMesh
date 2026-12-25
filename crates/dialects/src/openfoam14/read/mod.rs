//! Reads an OpenFOAM 14 `blockMeshDict` into a model.
//!
//! The dictionary is parsed and its macros resolved by `foam_dict`. `items` turns single
//! entries into plain parsed items (coordinates already in metres); this module then builds
//! the model by commands, in the order that keeps every element closed: points, then curved
//! lines, then blocks (which create their missing lines and faces), then face kinds, then
//! patches. Problems never abort the import: the offending entry is skipped and reported.

mod coupled;
mod items;

pub(super) use coupled::read_transform as read_transform_of;
pub(super) use items::entry_text;

use std::collections::{BTreeMap, HashMap};

use foam_dict::{Dict, IncludeResolver, Value};
use mesh_model::compose::{commands_to_add_closed_block, commands_to_add_closed_face};
use mesh_model::{
    Block, BlockMeshModel, DefaultPatch, FaceId, FaceKind, HEX_FACE_CORNERS, History, Line,
    LineShape, ModelCommand, Patch, Scaling, Settings, Vertex, VertexId,
};

use self::items::{
    ParsedBlock, ParsedPatch, PatchFace, Ref, list_items, parse_blocks, parse_boundary,
    parse_edges, parse_faces, parse_geometry, parse_legacy_patches, parse_vertices, patch_type_of,
};
use super::LOOSE_GEOMETRY_MARKER;
use super::format::metres_per_unit;
use crate::{ImportError, ImportIssue, ImportOutput, Severity};
use text_src::{Message, ReportId, StatusId, report, status};

/// Keywords that are understood (or deliberately ignored) at the top level.
const KNOWN_KEYWORDS: [&str; 15] = [
    "FoamFile",
    "units",
    "scale",
    "convertToMeters",
    "verbose",
    "checkBlockFaceOrientation",
    "geometry",
    "vertices",
    "blocks",
    "edges",
    "faces",
    "boundary",
    "patches",
    "defaultPatch",
    "mergePatchPairs",
];

/// Reads the dictionary text into a model.
pub(super) fn read_dictionary(
    text: &str,
    includes: &dyn IncludeResolver,
) -> Result<ImportOutput, ImportError> {
    // Files saved on Windows end lines with CR LF; entries kept as text must not carry
    // the CR into an export.
    let text = &text.replace("\r\n", "\n");
    let resolved = foam_dict::parse_resolved(text, includes).map_err(|e| ImportError::Parse {
        message: e.kind.message(),
        line: e.line,
        column: e.column,
    })?;
    let mut importer = Importer::new();
    for diagnostic in &resolved.diagnostics {
        importer.report(Severity::Warning, diagnostic.message.clone());
    }
    importer.read_all(&resolved.dict, text)?;
    importer.read_non_conformal(includes);
    let Importer {
        mut model, issues, ..
    } = importer;
    model.mark_exported();
    // The comments that keep loose geometry are read, not dropped.
    let n_markers = text
        .lines()
        .filter(|line| line.trim_start().starts_with(LOOSE_GEOMETRY_MARKER))
        .count();
    Ok(ImportOutput {
        model,
        issues,
        n_comments_dropped: resolved.n_comments_dropped.saturating_sub(n_markers),
        has_parametric_expressions: has_parametric_expressions(text),
    })
}

/// Reads a boolean the way OpenFOAM switches do.
fn switch_value(values: &[Value]) -> Option<bool> {
    match values.first()? {
        Value::Word(w) => match w.as_str() {
            "yes" | "true" | "on" | "y" | "t" => Some(true),
            "no" | "false" | "off" | "n" | "f" | "none" => Some(false),
            _ => None,
        },
        Value::Int(i) => Some(*i != 0),
        _ => None,
    }
}

/// Most variable names listed by name in the warning on evaluated macros.
const MAX_VARIABLE_NAMES_LISTED: usize = 8;

/// Names used as macro variables in the text: the first word after each `$`, with the forms
/// `${name}`, `$<type>name`, `$[name]`, `$[(type)name]`, `$:name` and `$!name` reduced to
/// `name`. For a scoped variable
/// such as `$domain/xMin` this is the top-level entry, `domain`.
fn macro_names_used(text: &str) -> std::collections::BTreeSet<&str> {
    let mut names = std::collections::BTreeSet::new();
    for (position, _) in text.match_indices('$') {
        let mut rest = &text[position + 1..];
        rest = rest.strip_prefix('{').unwrap_or(rest);
        if let Some(bracketed) = rest.strip_prefix('[') {
            rest = bracketed.trim_start();
            if let Some(typed) = rest.strip_prefix('(') {
                rest = typed
                    .split_once(')')
                    .map_or("", |(_, tail)| tail.trim_start());
            }
        }
        if let Some(after_type) = rest.strip_prefix('<') {
            rest = after_type.split_once('>').map_or("", |(_, tail)| tail);
            rest = rest.strip_prefix('{').unwrap_or(rest);
        }
        rest = rest.trim_start_matches([':', '!', '.']);
        let length = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        if length > 0 {
            names.insert(&rest[..length]);
        }
    }
    names
}

/// The import warning for a dictionary with macros, naming the first variables left out.
fn parametric_warning(variable_names: &[&str]) -> Message<ReportId> {
    if variable_names.is_empty() {
        return Message::new(report::import::PARAMETRIC_EVALUATED);
    }
    let listed: Vec<String> = variable_names
        .iter()
        .take(MAX_VARIABLE_NAMES_LISTED)
        .map(|n| format!("`{n}`"))
        .collect();
    let more = variable_names
        .len()
        .saturating_sub(MAX_VARIABLE_NAMES_LISTED);
    let message = Message::new(if more > 0 {
        report::import::PARAMETRIC_EVALUATED_LISTED_MORE
    } else {
        report::import::PARAMETRIC_EVALUATED_LISTED
    })
    .with_text(
        "variables",
        Message::new(report::count::VARIABLES).with("n", variable_names.len()),
    )
    .with_text(
        "names",
        text_src::joined_names(&listed, report::common::LIST_COMMA).expect("not empty"),
    );
    if more > 0 {
        message.with("n_more", more)
    } else {
        message
    }
}

/// Directives that make a dictionary parametric (evaluated on import, not written back).
/// The directives whose expressions are evaluated on import and not written back.
const UNKEPT_DIRECTIVES: [&str; 4] = ["#eval", "${{", "#include", "#codeStream"];

const PARAMETRIC_DIRECTIVES: [&str; 7] = [
    "#calc",
    "#eval",
    "${{",
    "#include",
    "#neg",
    "#codeStream",
    "#codeBlock",
];

/// True if the text uses macros: `$` variables or directives such as `#calc` and
/// `#include`. Their results are kept, the expressions are not.
pub(super) fn has_parametric_expressions(text: &str) -> bool {
    !macro_names_used(text).is_empty() || PARAMETRIC_DIRECTIVES.iter().any(|d| text.contains(d))
}

/// Removes repeated corners from a cyclic loop (a collapsed face has fewer than four).
fn loop_of(raw: &[VertexId]) -> Vec<VertexId> {
    let mut loop_ids = raw.to_vec();
    loop_ids.dedup();
    while loop_ids.len() > 1 && loop_ids.first() == loop_ids.last() {
        loop_ids.pop();
    }
    loop_ids
}

/// State while building the model.
struct Importer {
    model: BlockMeshModel,
    history: History,
    issues: Vec<ImportIssue>,
    /// Metres per dictionary unit.
    factor: f64,
    /// Points in file order.
    vertex_ids: Vec<VertexId>,
    /// Named points.
    vertex_names: HashMap<String, VertexId>,
    /// Corners of every block entry in file order (`None` if it was skipped).
    block_corners: Vec<Option<[VertexId; 8]>>,
    /// Block names to their position in the file.
    block_names: HashMap<String, usize>,
    /// Unmodelled patch entries, by patch name.
    patch_passthrough: BTreeMap<String, Vec<String>>,
    /// Patch names in file order.
    patch_order: Vec<String>,
    /// Collapsed patch faces, by patch name.
    patch_degenerate_faces: BTreeMap<String, Vec<Vec<VertexId>>>,
}

impl Importer {
    fn new() -> Self {
        Self {
            model: BlockMeshModel::new(),
            history: History::new(),
            issues: Vec::new(),
            factor: 1.0,
            vertex_ids: Vec::new(),
            vertex_names: HashMap::new(),
            block_corners: Vec::new(),
            block_names: HashMap::new(),
            patch_passthrough: BTreeMap::new(),
            patch_order: Vec::new(),
            patch_degenerate_faces: BTreeMap::new(),
        }
    }

    fn report(&mut self, severity: Severity, message: Message<ReportId>) {
        self.issues.push(ImportIssue { severity, message });
    }

    fn report_all(&mut self, problems: Vec<Message<ReportId>>) {
        for message in problems {
            self.report(Severity::Warning, message);
        }
    }

    /// Applies commands as one undo step; reports and returns false if they fail.
    fn run(&mut self, label: Message<StatusId>, commands: Vec<ModelCommand>) -> bool {
        match self
            .history
            .execute(&mut self.model, label.id().key(), commands)
        {
            Ok(()) => true,
            Err(error) => {
                self.report(
                    Severity::Error,
                    Message::new(report::import::STEP_SKIPPED)
                        .with_text("label", label)
                        .with_text("error", error.error.message()),
                );
                false
            }
        }
    }

    fn vertex(&self, reference: &Ref) -> Option<VertexId> {
        match reference {
            Ref::Index(i) => self.vertex_ids.get(*i).copied(),
            Ref::Name(name) => self.vertex_names.get(name).copied(),
        }
    }

    fn vertices_of(&self, references: &[Ref]) -> Option<Vec<VertexId>> {
        references.iter().map(|r| self.vertex(r)).collect()
    }

    /// Reads every section of the dictionary; `text` is the file as written.
    fn read_all(&mut self, dict: &Dict, text: &str) -> Result<(), ImportError> {
        let mut passthrough_entries = Vec::new();
        let used_names = macro_names_used(text);
        // The raw dictionary, nothing resolved: where the variables and expressions are.
        let raw = foam_dict::parse(text).ok().map(|output| output.dict);
        let marked = super::variables::marked_variables(text);
        let variables = raw
            .as_ref()
            .map(|raw| {
                super::variables::read_variables(
                    raw,
                    &|keyword| KNOWN_KEYWORDS.contains(&keyword),
                    &|keyword| used_names.contains(keyword) || marked.contains(keyword),
                )
            })
            .unwrap_or_default();
        let mut variable_names: Vec<&str> = Vec::new();
        for entry in &dict.entries {
            if let Some(keyword) = entry.keyword() {
                if KNOWN_KEYWORDS.contains(&keyword)
                    || variables.iter().any(|v| v.name == keyword)
                    || keyword.starts_with(super::variables::GENERATED_PREFIX)
                {
                    continue;
                }
                if used_names.contains(keyword) {
                    // Only used by macros, which are evaluated: an export writes plain
                    // numbers, so nothing would refer to the variable any more.
                    variable_names.push(keyword);
                } else {
                    self.report(
                        Severity::Note,
                        Message::new(report::import::ENTRY_KEPT).with("keyword", keyword),
                    );
                    passthrough_entries.push(items::entry_text(entry));
                }
            }
        }
        if !variable_names.is_empty() || UNKEPT_DIRECTIVES.iter().any(|d| text.contains(d)) {
            self.report(Severity::Warning, parametric_warning(&variable_names));
        }
        if text.contains("#eval") || text.contains("${{") {
            self.report(
                Severity::Warning,
                Message::new(report::import::EVAL_EVALUATED),
            );
        }
        let mut settings = Settings {
            scaling: self.read_scaling(dict)?,
            passthrough_entries,
            ..Settings::default()
        };
        if let Some(switch) = dict.find_values("verbose").and_then(switch_value) {
            settings.is_verbose = switch;
        }
        if let Some(switch) = dict
            .find_values("checkBlockFaceOrientation")
            .and_then(switch_value)
        {
            settings.does_check_block_face_orientation = switch;
        }
        let mut problems = Vec::new();
        if let Some(geometry) = dict.find_dict("geometry") {
            settings.geometry = parse_geometry(geometry, self.factor, &mut problems);
        }
        self.report_all(std::mem::take(&mut problems));

        self.read_vertices(dict);
        self.read_edges(dict);
        self.read_blocks(dict);
        self.read_faces(dict);
        self.read_patches(dict);
        self.read_loose_geometry(text);
        let mut findings = Vec::new();
        let kept = super::relation_comments::read(
            text,
            &self.model,
            &|label| self.vertex(&Ref::of_token(label)),
            self.factor,
            &mut findings,
        );
        self.issues.extend(findings);
        if !(kept.relations.is_empty() && kept.locks.is_empty()) {
            self.report(
                Severity::Note,
                Message::new(report::import::RELATIONS_READ)
                    .with_text(
                        "relations",
                        Message::new(report::count::RELATIONS).with("n", kept.relations.len()),
                    )
                    .with_text(
                        "locks",
                        Message::new(report::count::LOCKS).with("n", kept.locks.len()),
                    ),
            );
        }
        settings.relations = kept.relations;
        settings.locks = kept.locks;
        settings.references = kept.references;
        if let Some(raw) = &raw {
            self.read_variables(&mut settings, raw, variables);
        }
        let anchors: Vec<ModelCommand> = kept
            .anchored
            .iter()
            .filter_map(|id| {
                let vertex = self.model.vertex(*id)?.clone();
                Some(ModelCommand::set_vertex(
                    *id,
                    Vertex {
                        is_anchored: true,
                        ..vertex
                    },
                ))
            })
            .collect();
        if !anchors.is_empty() {
            self.run(Message::new(status::step::IMPORT_ANCHORS), anchors);
        }
        settings.default_patch = self.read_default_patch(dict);
        settings.merge_patch_pairs = self.read_merge_pairs(dict);
        settings.patch_passthrough = std::mem::take(&mut self.patch_passthrough);
        settings.patch_order = std::mem::take(&mut self.patch_order);
        settings.patch_degenerate_faces = std::mem::take(&mut self.patch_degenerate_faces);
        self.run(
            Message::new(status::step::IMPORT_SETTINGS),
            vec![ModelCommand::set_settings(settings)],
        );
        Ok(())
    }

    /// Reads `createNonConformalCouplesDict` beside the dictionary, if there is one,
    /// into the settings.
    fn read_non_conformal(&mut self, includes: &dyn IncludeResolver) {
        let name = super::non_conformal::NON_CONFORMAL_DICT;
        let text = match includes.read_include(name) {
            Ok(text) => text,
            Err(foam_dict::IncludeError::NotFound) => return,
            Err(foam_dict::IncludeError::Other(reason)) => {
                self.report(
                    Severity::Warning,
                    Message::new(report::import::BESIDE_UNREADABLE)
                        .with("name", name)
                        .with("reason", reason),
                );
                return;
            }
        };
        let (setup, issues) = super::non_conformal::read_setup(&text);
        self.issues.extend(issues);
        let mut settings = self.model.settings().clone();
        settings.non_conformal = setup;
        self.run(
            Message::new(status::step::IMPORT_NON_CONFORMAL_COUPLES),
            vec![ModelCommand::set_settings(settings)],
        );
    }

    /// The loose edges and faces kept in marked comments (`// gui4blockMesh loose-edge
    /// (3 7)`, `// gui4blockMesh loose-face (3 7 8 9)`): each comes back as a straight line
    /// or a plain face unless the model has it already; a note says how many.
    fn read_loose_geometry(&mut self, text: &str) {
        let (mut n_edges, mut n_faces) = (0usize, 0usize);
        for line in text.lines() {
            let Some(rest) = line.trim().strip_prefix(LOOSE_GEOMETRY_MARKER) else {
                continue;
            };
            let rest = rest.trim_start();
            let (is_face, list) = if let Some(list) = rest.strip_prefix("loose-edge") {
                (false, list)
            } else if let Some(list) = rest.strip_prefix("loose-face") {
                (true, list)
            } else {
                continue;
            };
            let inner = list
                .trim()
                .strip_prefix('(')
                .and_then(|inside| inside.strip_suffix(')'));
            let references: Option<Vec<Ref>> =
                inner.map(|inside| inside.split_whitespace().map(Ref::of_token).collect());
            let Some(ids) = references.and_then(|r| self.vertices_of(&r)) else {
                self.report(
                    Severity::Warning,
                    Message::new(report::import::COMMENT_POINT_MISSING).with("line", line.trim()),
                );
                continue;
            };
            if is_face {
                if !(3..=4).contains(&ids.len()) || self.model.find_face_by_loop(&ids).is_some() {
                    continue;
                }
                let commands = commands_to_add_closed_face(&mut self.model, &ids, FaceKind::Plain);
                if self.run(Message::new(status::step::IMPORT_LOOSE_FACE), commands) {
                    n_faces += 1;
                }
            } else {
                let [start, end] = ids[..] else {
                    continue;
                };
                if start == end || self.model.find_line_between(start, end).is_some() {
                    continue;
                }
                let id = self.model.allocate_line_id();
                let line = Line {
                    start,
                    end,
                    shape: LineShape::Straight,
                };
                if self.run(
                    Message::new(status::step::IMPORT_LOOSE_EDGE),
                    vec![ModelCommand::add_line(id, line)],
                ) {
                    n_edges += 1;
                }
            }
        }
        if n_edges + n_faces > 0 {
            self.report(
                Severity::Note,
                Message::new(report::import::LOOSE_GEOMETRY_READ)
                    .with_text(
                        "loose_edges",
                        Message::new(report::count::LOOSE_EDGES).with("n", n_edges),
                    )
                    .with_text(
                        "loose_faces",
                        Message::new(report::count::LOOSE_FACES).with("n", n_faces),
                    ),
            );
        }
    }

    /// `units`, `scale` or `convertToMeters`; sets the factor to metres per unit.
    fn read_scaling(&mut self, dict: &Dict) -> Result<Scaling, ImportError> {
        let present: Vec<&str> = ["units", "scale", "convertToMeters"]
            .into_iter()
            .filter(|k| dict.find_entry(k).is_some())
            .collect();
        if present.len() > 1 {
            self.report(
                Severity::Warning,
                Message::new(report::import::EXCLUSIVE_KEYWORDS)
                    .with_text(
                        "present",
                        text_src::joined_names(&present, report::common::LIST_COMMA)
                            .expect("not empty"),
                    )
                    .with("used", present[0]),
            );
        }
        let Some(keyword) = present.first() else {
            return Ok(Scaling::None);
        };
        let values = dict.find_values(keyword).unwrap_or(&[]);
        if *keyword == "units" {
            let unit = match values.first() {
                Some(Value::Square(inner)) => inner.first().and_then(Value::as_word),
                Some(Value::Word(w)) => Some(w.as_str()),
                _ => None,
            }
            .unwrap_or("?")
            .to_string();
            self.factor =
                metres_per_unit(&unit).ok_or_else(|| ImportError::UnsupportedUnit(unit.clone()))?;
            return Ok(Scaling::Units(unit));
        }
        let scale = values.first().and_then(Value::as_f64).unwrap_or(f64::NAN);
        if !(scale.is_finite() && scale > 0.0) {
            return Err(ImportError::InvalidScale(format!("{values:?}")));
        }
        self.factor = scale;
        Ok(if *keyword == "scale" {
            Scaling::Scale(scale)
        } else {
            Scaling::ConvertToMeters(scale)
        })
    }

    fn read_vertices(&mut self, dict: &Dict) {
        let Some(values) = dict.find_values("vertices") else {
            self.report(Severity::Warning, Message::new(report::import::NO_VERTICES));
            return;
        };
        let mut problems = Vec::new();
        let items = list_items(values, &mut problems, "vertices");
        self.report_all(problems);
        // A point that cannot be read keeps its place at the origin, so later indices stay
        // right, but the geometry is wrong: an error, not a warning.
        let mut point_problems = Vec::new();
        let parsed = parse_vertices(items, self.factor, &mut point_problems);
        for message in point_problems {
            self.report(Severity::Error, message);
        }
        for vertex in parsed {
            let id = self.model.allocate_vertex_id();
            let command = ModelCommand::add_vertex(
                id,
                Vertex {
                    world_position: vertex.position,
                    name: vertex.name.clone(),
                    projection_geometry: vertex.geometry,
                    is_anchored: false,
                },
            );
            if self.run(Message::new(status::step::IMPORT_POINT), vec![command]) {
                if let Some(name) = vertex.name {
                    self.vertex_names.entry(name).or_insert(id);
                }
            }
            self.vertex_ids.push(id);
        }
    }

    /// Curved lines first, so blocks later reuse them (with the direction the file gives).
    fn read_edges(&mut self, dict: &Dict) {
        let Some(values) = dict.find_values("edges") else {
            return;
        };
        let mut problems = Vec::new();
        let items = list_items(values, &mut problems, "edges");
        let edges = parse_edges(items, self.factor, &mut problems);
        self.report_all(problems);
        // blockMesh allows one edge between two points; a second is reported and left out,
        // the first kept.
        let mut seen = std::collections::BTreeSet::new();
        for edge in edges {
            let ends = self.vertex(&edge.start).zip(self.vertex(&edge.end));
            let Some((start, end)) = ends else {
                self.report(
                    Severity::Error,
                    Message::new(report::import::EDGE_POINT_MISSING),
                );
                continue;
            };
            if !seen.insert((start.min(end), start.max(end))) {
                self.report(
                    Severity::Warning,
                    Message::new(report::import::EDGE_REPEATED)
                        .with("first", &edge.start)
                        .with("second", &edge.end),
                );
                continue;
            }
            let id = self.model.allocate_line_id();
            let line = Line {
                start,
                end,
                shape: edge.shape,
            };
            self.run(
                Message::new(status::step::IMPORT_EDGE),
                vec![ModelCommand::add_line(id, line)],
            );
        }
    }

    /// The `variables` of the raw dictionary `raw` and the expressions
    /// of point coordinates and cell counts, into `settings`; a note says how many.
    fn read_variables(
        &mut self,
        settings: &mut Settings,
        raw: &foam_dict::Dict,
        variables: Vec<mesh_model::Variable>,
    ) {
        let read = super::variables::read_expressions(raw, variables);
        for ((index, axis), expression) in read.points {
            let Some(&id) = self.vertex_ids.get(index) else {
                continue;
            };
            let Some(value) = self.model.vertex(id).map(|v| v.world_position[axis]) else {
                continue;
            };
            settings.point_expressions.entry(id).or_default()[axis] =
                Some(mesh_model::Bound { expression, value });
        }
        for ((index, direction), expression) in read.cells {
            let Some(corners) = self.block_corners.get(index).copied().flatten() else {
                continue;
            };
            let Some((id, block)) = self
                .model
                .iter_blocks()
                .find(|(_, b)| b.vertices == corners)
            else {
                continue;
            };
            let value = f64::from(block.cells[direction]);
            settings.cell_expressions.entry(id).or_default()[direction] =
                Some(mesh_model::Bound { expression, value });
        }
        if !read.variables.is_empty() {
            self.report(
                Severity::Note,
                Message::new(report::import::VARIABLES_READ).with("n", read.variables.len()),
            );
        }
        settings.variables = read.variables;
    }

    fn read_blocks(&mut self, dict: &Dict) {
        let Some(values) = dict.find_values("blocks") else {
            return;
        };
        let mut problems = Vec::new();
        let items = list_items(values, &mut problems, "blocks");
        let parsed = parse_blocks(items, &mut problems);
        self.report_all(problems);
        for (position, block) in parsed.into_iter().enumerate() {
            let corners = block.as_ref().and_then(|b| self.block_corners_of(b));
            let was_parsed = block.is_some();
            if let (Some(block), Some(corners)) = (block, corners) {
                if let Some(name) = &block.name {
                    self.block_names.entry(name.clone()).or_insert(position);
                }
                let model_block = Block {
                    vertices: corners,
                    cells: block.cells,
                    grading: block.grading,
                    zone: block.zone,
                    name: block.name,
                };
                let commands = commands_to_add_closed_block(&mut self.model, model_block);
                if self.run(
                    Message::new(status::step::IMPORT_BLOCK).with("position", position),
                    commands,
                ) {
                    self.block_corners.push(Some(corners));
                    continue;
                }
            } else if was_parsed {
                self.report(
                    Severity::Error,
                    Message::new(report::import::BLOCK_POINT_MISSING).with("position", position),
                );
            }
            self.block_corners.push(None);
        }
    }

    fn block_corners_of(&self, block: &ParsedBlock) -> Option<[VertexId; 8]> {
        self.vertices_of(&block.corners)?.try_into().ok()
    }

    fn read_faces(&mut self, dict: &Dict) {
        let Some(values) = dict.find_values("faces") else {
            return;
        };
        let mut problems = Vec::new();
        let items = list_items(values, &mut problems, "faces");
        let faces = parse_faces(items, &mut problems);
        self.report_all(problems);
        for face in faces {
            let Some(raw) = self.vertices_of(&face.corners) else {
                self.report(
                    Severity::Error,
                    Message::new(report::import::FACE_POINT_MISSING),
                );
                continue;
            };
            let loop_ids = loop_of(&raw);
            if loop_ids.len() < 3 {
                self.report(
                    Severity::Warning,
                    Message::new(report::import::FACE_DEGENERATE),
                );
                continue;
            }
            let loop_ids = if matches!(face.kind, FaceKind::Sweep(_)) {
                // For `sweep` the order is part of the meaning; it is never reordered.
                loop_ids
            } else {
                self.block_face_order(loop_ids, Message::new(report::import::CROSSED_FACES_ENTRY))
            };
            self.set_face_kind(&loop_ids, face.kind);
        }
    }

    /// A loop as an existing face orders it, if the loop lists that face's four corners in a
    /// crossed order (for example `0 1 3 2` for the face `0 1 2 3`).
    ///
    /// blockMesh matches faces by their set of points, so such a loop means the same face; the
    /// model keeps faces as loops, so the face's own order is used and a note is reported.
    /// Loops that already match a face, or match none by their points, are returned unchanged.
    fn block_face_order(
        &mut self,
        loop_ids: Vec<VertexId>,
        note: Message<ReportId>,
    ) -> Vec<VertexId> {
        if loop_ids.len() != 4 || self.model.find_face_by_loop(&loop_ids).is_some() {
            return loop_ids;
        }
        let mut wanted = loop_ids.clone();
        wanted.sort_unstable();
        let found = self.model.iter_faces().find_map(|(_, face)| {
            let mut corners = face.vertices.clone();
            corners.sort_unstable();
            (corners == wanted).then(|| face.vertices.clone())
        });
        match found {
            Some(ordered) => {
                self.report(Severity::Note, note);
                ordered
            }
            None => loop_ids,
        }
    }

    /// Gives the face with this loop its kind, creating the face if no block made it.
    ///
    /// The loop keeps the order the file gives: for a `sweep` face the start point and the
    /// direction decide how the face is interpolated, so the block's own order is not enough.
    fn set_face_kind(&mut self, loop_ids: &[VertexId], kind: FaceKind) {
        match self.model.find_face_by_loop(loop_ids) {
            Some(id) => {
                let Some(mut face) = self.model.face(id).cloned() else {
                    return;
                };
                face.kind = kind;
                if loop_ids.len() == 4 {
                    face.vertices = loop_ids.to_vec();
                }
                self.run(
                    Message::new(status::step::IMPORT_FACE_KIND),
                    vec![ModelCommand::set_face(id, face)],
                );
            }
            None => {
                let commands = commands_to_add_closed_face(&mut self.model, loop_ids, kind);
                self.run(Message::new(status::step::IMPORT_FACE), commands);
            }
        }
    }

    fn read_patches(&mut self, dict: &Dict) {
        let mut problems = Vec::new();
        let mut messages = Vec::new();
        let parsed = if let Some(values) = dict.find_values("boundary") {
            let items = list_items(values, &mut problems, "boundary");
            parse_boundary(items, self.factor, &mut problems, &mut messages)
        } else if let Some(values) = dict.find_values("patches") {
            self.report(
                Severity::Warning,
                Message::new(report::import::PATCHES_CONVERTED),
            );
            let items = list_items(values, &mut problems, "patches");
            parse_legacy_patches(items, &mut problems, &mut messages)
        } else {
            Vec::new()
        };
        self.report_all(problems);
        for (severity, message) in messages {
            self.report(severity, message);
        }
        for patch in parsed {
            self.add_patch(patch);
        }
    }

    /// The loop of a patch face, or `None` if it cannot be resolved.
    /// The four corners of a patch face as written (repeats kept), or `None` if unresolved.
    fn patch_face_corners(&self, face: &PatchFace) -> Option<Vec<VertexId>> {
        match face {
            PatchFace::Corners(references) => self.vertices_of(references),
            PatchFace::BlockFace { block, index } => {
                let position = match block {
                    Ref::Index(i) => *i,
                    Ref::Name(name) => *self.block_names.get(name)?,
                };
                let corners = (*self.block_corners.get(position)?)?;
                Some(HEX_FACE_CORNERS[*index].map(|c| corners[c]).to_vec())
            }
        }
    }

    fn add_patch(&mut self, parsed: ParsedPatch) {
        let mut faces: Vec<FaceId> = Vec::new();
        let mut degenerate_faces: Vec<Vec<VertexId>> = Vec::new();
        for face in &parsed.faces {
            let Some(corners) = self.patch_face_corners(face) else {
                self.report(
                    Severity::Error,
                    Message::new(report::import::PATCH_FACE_MISSING).with("patch", &parsed.name),
                );
                continue;
            };
            let loop_ids = loop_of(&corners);
            if loop_ids.len() < 3 {
                degenerate_faces.push(corners);
                continue;
            }
            let loop_ids = self.block_face_order(
                loop_ids,
                Message::new(report::import::CROSSED_PATCH_FACE).with("patch", &parsed.name),
            );
            match self.model.find_face_by_loop(&loop_ids) {
                Some(id) if !faces.contains(&id) => faces.push(id),
                Some(_) => {}
                None => self.report(
                    Severity::Error,
                    Message::new(report::import::PATCH_FACE_UNMATCHED).with("patch", &parsed.name),
                ),
            }
        }
        if !degenerate_faces.is_empty() {
            self.report(
                Severity::Note,
                Message::new(report::import::PATCH_COLLAPSED_FACES)
                    .with("patch", &parsed.name)
                    .with_text(
                        "faces",
                        Message::new(report::count::FACES).with("n", degenerate_faces.len()),
                    ),
            );
            self.patch_degenerate_faces
                .insert(parsed.name.clone(), degenerate_faces);
        }
        self.patch_order.push(parsed.name.clone());
        if !parsed.extra_entries.is_empty() {
            self.report(
                Severity::Note,
                Message::new(report::import::PATCH_ENTRIES_KEPT).with("patch", &parsed.name),
            );
            self.patch_passthrough
                .insert(parsed.name.clone(), parsed.extra_entries);
        }
        let patch = Patch {
            name: parsed.name,
            patch_type: parsed.patch_type,
            faces,
            groups: parsed.groups,
        };
        self.run(
            Message::new(status::step::IMPORT_PATCH),
            vec![ModelCommand::add_patch(patch)],
        );
    }

    fn read_default_patch(&mut self, dict: &Dict) -> Option<DefaultPatch> {
        let body = dict.find_dict("defaultPatch")?;
        let word = |key: &str| {
            body.find_values(key)
                .and_then(|v| v.first())
                .and_then(Value::as_word)
        };
        // blockMesh's defaults when an entry is missing: name `defaultFaces`, type `empty`.
        let name = word("name").unwrap_or("defaultFaces").to_string();
        Some(DefaultPatch {
            name,
            patch_type: patch_type_of(word("type").unwrap_or("empty")),
        })
    }

    fn read_merge_pairs(&mut self, dict: &Dict) -> Vec<(String, String)> {
        let Some(values) = dict.find_values("mergePatchPairs") else {
            return Vec::new();
        };
        let mut problems = Vec::new();
        let items = list_items(values, &mut problems, "mergePatchPairs");
        let pairs = items
            .iter()
            .filter_map(|pair| {
                let names = pair.as_list()?;
                Some((
                    names.first()?.as_word()?.to_string(),
                    names.get(1)?.as_word()?.to_string(),
                ))
            })
            .collect();
        self.report_all(problems);
        pairs
    }
}
