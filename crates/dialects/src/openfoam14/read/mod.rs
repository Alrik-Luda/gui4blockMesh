//! Reads an OpenFOAM 14 `blockMeshDict` into a model.
//!
//! The dictionary is parsed and its macros resolved by `foam_dict`. `items` turns single
//! entries into plain parsed items (coordinates already in metres); this module then builds
//! the model by commands, in the order that keeps every element closed: points, then curved
//! lines, then blocks (which create their missing lines and faces), then face kinds, then
//! patches. Problems never abort the import: the offending entry is skipped and reported.

mod boundary;
mod coupled;
mod items;

use crate::openfoam14::read::items::parse_faces;
pub(super) use coupled::read_transform as read_transform_of;
pub(super) use items::entry_text;

use std::collections::{BTreeMap, HashMap};

use foam_dict::{Dict, IncludeResolver, Value};
use mesh_model::compose::{commands_to_add_closed_block, commands_to_add_closed_face};
use mesh_model::{
    Block, BlockMeshModel, FaceKind, History, Line, LineShape, ModelCommand, Scaling, Settings,
    Vertex, VertexId,
};

use self::items::{
    ParsedBlock, Ref, list_items, parse_blocks, parse_edges, parse_geometry, parse_vertices,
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
    let Importer { model, issues, .. } = importer;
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

/// The points listed in `(3 7 8 9)`.
fn points_in_brackets(text: &str) -> Option<Vec<Ref>> {
    let inner = text.strip_prefix('(')?.strip_suffix(')')?;
    Some(inner.split_whitespace().map(Ref::of_token).collect())
}

/// An entry of `edges` or `faces` as the values it is made of; none if it cannot be read.
fn items_of(entry: &str) -> Vec<Value> {
    let parsed = foam_dict::parse(&format!("entry ({entry});"));
    let values = parsed.ok().and_then(|output| {
        let list = output.dict.find_values("entry")?.first()?.as_list()?;
        Some(list.to_vec())
    });
    values.unwrap_or_default()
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
        // The raw dictionary, nothing resolved: where the variables and expressions are.
        let raw = foam_dict::parse(text).ok().map(|output| output.dict);
        let (variables, passthrough_entries) = self.read_unknown_entries(dict, raw.as_ref(), text);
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
        self.read_relations(&mut settings, text);
        if let Some(raw) = &raw {
            self.read_variables(&mut settings, raw, variables);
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

    /// The entries blockMesh does not know: variables, which are kept as such, and others,
    /// which are kept as written. Reports what an export cannot write back.
    fn read_unknown_entries(
        &mut self,
        dict: &Dict,
        raw: Option<&Dict>,
        text: &str,
    ) -> (Vec<mesh_model::Variable>, Vec<String>) {
        let used_names = macro_names_used(text);
        let marked = super::variables::marked_variables(text);
        let variables = raw.map_or_else(Vec::new, |raw| {
            super::variables::read_variables(
                raw,
                &|keyword| KNOWN_KEYWORDS.contains(&keyword),
                &|keyword| used_names.contains(keyword) || marked.contains(keyword),
            )
        });
        let is_known = |keyword: &str| {
            KNOWN_KEYWORDS.contains(&keyword)
                || variables.iter().any(|v| v.name == keyword)
                || keyword.starts_with(super::variables::GENERATED_PREFIX)
        };
        let (mut unkept_names, mut kept) = (Vec::new(), Vec::new());
        for entry in &dict.entries {
            let Some(keyword) = entry.keyword().filter(|keyword| !is_known(keyword)) else {
                continue;
            };
            if used_names.contains(keyword) {
                // Only used by macros, which are evaluated: an export writes plain
                // numbers, so nothing would refer to the variable any more.
                unkept_names.push(keyword);
            } else {
                let note = Message::new(report::import::ENTRY_KEPT).with("keyword", keyword);
                self.report(Severity::Note, note);
                kept.push(items::entry_text(entry));
            }
        }
        if !unkept_names.is_empty() || UNKEPT_DIRECTIVES.iter().any(|d| text.contains(d)) {
            self.report(Severity::Warning, parametric_warning(&unkept_names));
        }
        if text.contains("#eval") || text.contains("${{") {
            let evaluated = Message::new(report::import::EVAL_EVALUATED);
            self.report(Severity::Warning, evaluated);
        }
        (variables, kept)
    }

    /// Reads the relations, locks and reference geometry kept in the comments into the
    /// settings, and marks the anchored points.
    fn read_relations(&mut self, settings: &mut Settings, text: &str) {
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
            let relations = Message::new(report::count::RELATIONS).with("n", kept.relations.len());
            let locks = Message::new(report::count::LOCKS).with("n", kept.locks.len());
            self.report(
                Severity::Note,
                Message::new(report::import::RELATIONS_READ)
                    .with_text("relations", relations)
                    .with_text("locks", locks),
            );
        }
        settings.relations = kept.relations;
        settings.locks = kept.locks;
        settings.references = kept.references;
        let anchors: Vec<ModelCommand> = (kept.anchored.iter())
            .filter_map(|id| {
                let anchored = Vertex {
                    is_anchored: true,
                    ..self.model.vertex(*id)?.clone()
                };
                Some(ModelCommand::set_vertex(*id, anchored))
            })
            .collect();
        if !anchors.is_empty() {
            self.run(Message::new(status::step::IMPORT_ANCHORS), anchors);
        }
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
    /// (3 7)`, `// gui4blockMesh loose-face (3 7 8 9)`, or with an entry as `edges` and
    /// `faces` have them): each comes back unless the model has it already; a note says how
    /// many.
    fn read_loose_geometry(&mut self, text: &str) {
        let count =
            |model: &BlockMeshModel| (model.iter_lines().count(), model.iter_faces().count());
        let before = count(&self.model);
        let (mut n_edges, mut n_faces) = (0usize, 0usize);
        for line in text.lines() {
            let Some(rest) = line.trim().strip_prefix(LOOSE_GEOMETRY_MARKER) else {
                continue;
            };
            let rest = rest.trim_start();
            if let Some(entry) = rest.strip_prefix("loose-edge") {
                n_edges += usize::from(self.read_loose_edge(entry.trim(), line.trim()));
            } else if let Some(entry) = rest.strip_prefix("loose-face") {
                n_faces += usize::from(self.read_loose_face(entry.trim(), line.trim()));
            }
        }
        if count(&self.model) != before {
            let edges = Message::new(report::count::LOOSE_EDGES).with("n", n_edges);
            let faces = Message::new(report::count::LOOSE_FACES).with("n", n_faces);
            self.report(
                Severity::Note,
                Message::new(report::import::LOOSE_GEOMETRY_READ)
                    .with_text("loose_edges", edges)
                    .with_text("loose_faces", faces),
            );
        }
    }

    /// The points of a loose edge or face; a warning about its comment `line` if one is gone.
    fn loose_points(&mut self, points: Option<Vec<Ref>>, line: &str) -> Option<Vec<VertexId>> {
        let ids = points.and_then(|points| self.vertices_of(&points));
        if ids.is_none() {
            let missing = Message::new(report::import::COMMENT_POINT_MISSING).with("line", line);
            self.report(Severity::Warning, missing);
        }
        ids
    }

    /// Reads the loose edge `entry` of the comment `line`; true if the model has it only now.
    fn read_loose_edge(&mut self, entry: &str, line: &str) -> bool {
        let (points, shape) = if entry.starts_with('(') {
            (points_in_brackets(entry), LineShape::Straight)
        } else {
            let items = items_of(entry);
            let parsed = parse_edges(&items, self.factor, &mut Vec::new());
            match parsed.into_iter().next() {
                Some(edge) => (Some(vec![edge.start, edge.end]), edge.shape),
                None => (None, LineShape::Straight),
            }
        };
        let points = self.loose_points(points, line).unwrap_or_default();
        let [start, end] = points[..] else {
            return false;
        };
        if start == end || self.model.find_line_between(start, end).is_some() {
            return false;
        }
        let id = self.model.allocate_line_id();
        let added = ModelCommand::add_line(id, Line { start, end, shape });
        self.run(Message::new(status::step::IMPORT_LOOSE_EDGE), vec![added])
    }

    /// Reads the loose face `entry` of the comment `line`; true if the model has it only now.
    fn read_loose_face(&mut self, entry: &str, line: &str) -> bool {
        let (points, kind) = if entry.starts_with('(') {
            (points_in_brackets(entry), FaceKind::Plain)
        } else {
            let parsed = parse_faces(&items_of(entry), &mut Vec::new());
            match parsed.into_iter().next() {
                Some(face) => (Some(face.corners), face.kind),
                None => (None, FaceKind::Plain),
            }
        };
        let Some(ids) = self.loose_points(points, line) else {
            return false;
        };
        let ids = loop_of(&ids);
        if !(3..=4).contains(&ids.len()) || self.model.find_face_by_loop(&ids).is_some() {
            return false;
        }
        let commands = commands_to_add_closed_face(&mut self.model, &ids, kind);
        self.run(Message::new(status::step::IMPORT_LOOSE_FACE), commands)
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
}
