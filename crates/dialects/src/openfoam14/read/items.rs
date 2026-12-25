//! Turns the values of single dictionary entries into plain parsed items.
//!
//! Nothing here touches the model: every function takes values and returns items plus a list
//! of problems (text for the import report). Coordinates are converted to metres here.

use geometry::{GeometryEntry, GeometryShape};

use crate::openfoam14::geometry_specs::SHOWN_GEOMETRY_TYPES;
use glam::DVec3;
use mesh_model::{FaceKind, Grading, GradingEntry, GradingSegment, LineShape, PatchType};

use foam_dict::{Dict, Entry, Value};

use super::coupled::{TypeMessages, read_coupled_type, report_foreign_type};
use crate::Severity;
use text_src::{Message, ReportId, report};

/// A reference to a point or block: by position in its list, or by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ref {
    Index(usize),
    Name(String),
}

impl std::fmt::Display for Ref {
    /// The point as the file names it: its number or its name.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Ref::Index(i) => write!(f, "{i}"),
            Ref::Name(name) => write!(f, "{name}"),
        }
    }
}

impl Ref {
    /// Reads an integer index or a name word.
    pub(super) fn of(value: &Value) -> Option<Self> {
        match value {
            Value::Int(i) => usize::try_from(*i).ok().map(Ref::Index),
            Value::Word(w) => Some(Ref::Name(w.clone())),
            _ => None,
        }
    }

    /// Reads a label written in a comment: an index if it is a whole number, else a name.
    pub(super) fn of_token(token: &str) -> Self {
        token
            .parse::<usize>()
            .map_or_else(|_| Ref::Name(token.to_string()), Ref::Index)
    }
}

/// One entry of `vertices`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ParsedVertex {
    pub(super) name: Option<String>,
    pub(super) position: DVec3,
    pub(super) geometry: Vec<String>,
}

/// One entry of `blocks`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ParsedBlock {
    pub(super) name: Option<String>,
    pub(super) zone: Option<String>,
    pub(super) corners: Vec<Ref>,
    pub(super) cells: [u32; 3],
    pub(super) grading: Grading,
}

/// One entry of `edges`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ParsedEdge {
    pub(super) start: Ref,
    pub(super) end: Ref,
    pub(super) shape: LineShape,
}

/// One entry of `faces`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ParsedFace {
    pub(super) corners: Vec<Ref>,
    pub(super) kind: FaceKind,
}

/// A face of a patch: its corners, or "face `index` of a block".
#[derive(Clone, Debug, PartialEq)]
pub(super) enum PatchFace {
    Corners(Vec<Ref>),
    BlockFace { block: Ref, index: usize },
}

/// One patch of `boundary` or the legacy `patches`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ParsedPatch {
    pub(super) name: String,
    pub(super) patch_type: PatchType,
    pub(super) faces: Vec<PatchFace>,
    /// The groups of `inGroups`.
    pub(super) groups: Vec<String>,
    /// Entries this importer does not model, as dictionary text.
    pub(super) extra_entries: Vec<String>,
}

/// The items of the first value of an entry, which must be a `( ... )` list.
pub(super) fn list_items<'a>(
    values: &'a [Value],
    problems: &mut Vec<Message<ReportId>>,
    entry: &str,
) -> &'a [Value] {
    match values.first().and_then(Value::as_list) {
        Some(items) => items,
        None => {
            problems.push(Message::new(report::import::NOT_A_LIST).with("entry", entry));
            &[]
        }
    }
}

/// `(x y z)` in dictionary units, returned in metres.
fn point_of(value: &Value, factor: f64) -> Option<DVec3> {
    let items = value.as_list()?;
    if items.len() != 3 {
        return None;
    }
    Some(DVec3::new(
        items[0].as_f64()? * factor,
        items[1].as_f64()? * factor,
        items[2].as_f64()? * factor,
    ))
}

/// `((x y z) (x y z) ...)` in metres.
fn points_of(value: &Value, factor: f64) -> Option<Vec<DVec3>> {
    value
        .as_list()?
        .iter()
        .map(|p| point_of(p, factor))
        .collect()
}

/// `(a b c)` of words.
fn words_of(value: &Value) -> Option<Vec<String>> {
    value
        .as_list()?
        .iter()
        .map(|w| w.as_word().map(str::to_string))
        .collect()
}

/// `(a b c d)` of point references.
fn refs_of(value: &Value) -> Option<Vec<Ref>> {
    value.as_list()?.iter().map(Ref::of).collect()
}

/// The optional `name <word>` in front of a point or a block: its word, with `i` moved past
/// it; `None` (and `i` unchanged) without one.
fn take_name(items: &[Value], i: &mut usize) -> Option<String> {
    if items.get(*i).and_then(Value::as_word) != Some("name") {
        return None;
    }
    let name = items
        .get(*i + 1)
        .and_then(Value::as_word)
        .map(str::to_string);
    *i += 2;
    name
}

/// Reads the `vertices` list. A broken entry becomes a point at the origin so the indices of
/// all later points stay right.
pub(super) fn parse_vertices(
    items: &[Value],
    factor: f64,
    problems: &mut Vec<Message<ReportId>>,
) -> Vec<ParsedVertex> {
    let mut vertices = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let name = take_name(items, &mut i);
        let mut geometry = Vec::new();
        let position;
        if items.get(i).and_then(Value::as_word) == Some("project") {
            position = items.get(i + 1).and_then(|v| point_of(v, factor));
            geometry = items.get(i + 2).and_then(words_of).unwrap_or_default();
            i += 3;
        } else {
            position = items.get(i).and_then(|v| point_of(v, factor));
            i += 1;
        }
        let position = position.unwrap_or_else(|| {
            problems
                .push(Message::new(report::import::POINT_UNREADABLE).with("point", vertices.len()));
            DVec3::ZERO
        });
        vertices.push(ParsedVertex {
            name,
            position,
            geometry,
        });
    }
    vertices
}

/// One grading value: a ratio or a list of `(fraction cells expansion)` segments.
fn grading_entry_of(value: &Value) -> Option<GradingEntry> {
    if let Some(ratio) = value.as_f64() {
        return Some(GradingEntry::Single(ratio));
    }
    let segments = value
        .as_list()?
        .iter()
        .map(|segment| {
            let parts = segment.as_list()?;
            if parts.len() != 3 {
                return None;
            }
            Some(GradingSegment {
                fraction: parts[0].as_f64()?,
                cells: parts[1].as_f64()?,
                expansion: parts[2].as_f64()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(GradingEntry::Multi(segments))
}

/// `simpleGrading (...)` or `edgeGrading (...)`.
fn grading_of(keyword: &str, value: Option<&Value>) -> Option<Grading> {
    let entries = value?
        .as_list()?
        .iter()
        .map(grading_entry_of)
        .collect::<Option<Vec<_>>>()?;
    match (keyword, entries.len()) {
        ("simpleGrading", 3) => Some(Grading::Simple(entries.try_into().ok()?)),
        ("edgeGrading", 12) => Some(Grading::Edge(Box::new(entries.try_into().ok()?))),
        _ => None,
    }
}

/// Reads the `blocks` list. Block shapes other than `hex` are reported and skipped.
pub(super) fn parse_blocks(
    items: &[Value],
    problems: &mut Vec<Message<ReportId>>,
) -> Vec<Option<ParsedBlock>> {
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let name = take_name(items, &mut i);
        let shape = items.get(i).and_then(Value::as_word).unwrap_or("?");
        if shape != "hex" {
            problems
                .push(Message::new(report::import::BLOCK_SHAPE_UNSUPPORTED).with("shape", shape));
            // Skip to the next hex-looking entry so one odd block does not ruin the rest.
            i += 1;
            while i < items.len()
                && items[i].as_word() != Some("hex")
                && items[i].as_word() != Some("name")
            {
                i += 1;
            }
            blocks.push(None);
            continue;
        }
        i += 1;
        let corners = items.get(i).and_then(refs_of).filter(|c| c.len() == 8);
        i += 1;
        let zone = match items.get(i).and_then(Value::as_word) {
            Some(word) => {
                i += 1;
                Some(word.to_string())
            }
            None => None,
        };
        let cells = match (items.get(i), items.get(i + 1), items.get(i + 2)) {
            (Some(Value::List(c)), _, _) if c.len() == 3 => {
                i += 1;
                if c.iter().any(|v| matches!(v, Value::Float(_))) {
                    problems.push(
                        Message::new(report::import::COUNT_DECIMAL).with("block", blocks.len()),
                    );
                }
                // blockMesh refuses a decimal count; the nearest whole one is what it means.
                let n = |v: &Value| match v {
                    Value::Float(f) if *f >= 0.5 => u32::try_from(f.round() as i64).ok(),
                    _ => v.as_usize().and_then(|n| u32::try_from(n).ok()),
                };
                n(&c[0])
                    .zip(n(&c[1]))
                    .zip(n(&c[2]))
                    .map(|((x, y), z)| [x, y, z])
            }
            (Some(Value::Int(_)), Some(Value::Int(_)), Some(Value::Int(_))) => {
                let n = |v: &Value| v.as_usize().and_then(|n| u32::try_from(n).ok());
                let cells = n(&items[i]).zip(n(&items[i + 1])).zip(n(&items[i + 2]));
                i += 3;
                problems.push(Message::new(report::import::PLAIN_DENSITY));
                cells.map(|((x, y), z)| [x, y, z])
            }
            _ => None,
        };
        let grading_keyword = items
            .get(i)
            .and_then(Value::as_word)
            .unwrap_or("")
            .to_string();
        let grading = grading_of(&grading_keyword, items.get(i + 1));
        i += 2;
        match (corners, cells, grading) {
            (Some(corners), Some(cells), Some(grading)) => blocks.push(Some(ParsedBlock {
                name,
                zone,
                corners,
                cells,
                grading,
            })),
            _ => {
                problems.push(
                    Message::new(report::import::BLOCK_UNREADABLE).with("block", blocks.len()),
                );
                blocks.push(None);
            }
        }
    }
    blocks
}

/// Reads the `edges` list.
pub(super) fn parse_edges(
    items: &[Value],
    factor: f64,
    problems: &mut Vec<Message<ReportId>>,
) -> Vec<ParsedEdge> {
    let mut edges = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let keyword = items[i].as_word().unwrap_or("?").to_string();
        let ends = items
            .get(i + 1)
            .and_then(Ref::of)
            .zip(items.get(i + 2).and_then(Ref::of));
        i += 3;
        let Some((start, end)) = ends else {
            problems.push(Message::new(report::import::EDGE_ENDS_INVALID).with("keyword", keyword));
            i = skip_to_next_edge(items, i);
            continue;
        };
        let shape = match keyword.as_str() {
            "line" => Some(LineShape::Straight),
            "arc" => match items.get(i) {
                Some(Value::List(_)) => {
                    let through = items.get(i).and_then(|v| point_of(v, factor));
                    i += 1;
                    through.map(LineShape::ArcThroughPoint)
                }
                Some(angle) => {
                    let angle_deg = angle.as_f64();
                    let axis = items.get(i + 1).and_then(|v| point_of(v, 1.0));
                    i += 2;
                    angle_deg
                        .zip(axis)
                        .map(|(angle_deg, axis)| LineShape::ArcAngleAxis { angle_deg, axis })
                }
                None => None,
            },
            "spline" | "polyLine" | "BSpline" => {
                let points = items.get(i).and_then(|v| points_of(v, factor));
                i += 1;
                points.map(|p| match keyword.as_str() {
                    "spline" => LineShape::Spline(p),
                    "polyLine" => LineShape::PolyLine(p),
                    _ => LineShape::BSpline(p),
                })
            }
            "project" | "projectCurve" => {
                let names = items.get(i).and_then(words_of);
                i += 1;
                names.map(|n| {
                    if keyword == "project" {
                        LineShape::Project(n)
                    } else {
                        LineShape::ProjectCurve(n)
                    }
                })
            }
            _ => {
                problems.push(
                    Message::new(report::import::EDGE_TYPE_UNSUPPORTED).with("keyword", keyword),
                );
                i = skip_to_next_edge(items, i);
                continue;
            }
        };
        match shape {
            Some(shape) => edges.push(ParsedEdge { start, end, shape }),
            None => {
                problems.push(Message::new(report::import::EDGE_MALFORMED).with("keyword", keyword))
            }
        }
    }
    edges
}

/// Moves past the arguments of an edge that cannot be read.
fn skip_to_next_edge(items: &[Value], mut i: usize) -> usize {
    while i < items.len() && items[i].as_word().is_none() {
        i += 1;
    }
    i
}

/// Reads the `faces` list (`project` and `sweep`).
pub(super) fn parse_faces(
    items: &[Value],
    problems: &mut Vec<Message<ReportId>>,
) -> Vec<ParsedFace> {
    let mut faces = Vec::new();
    let mut i = 0;
    while i + 3 <= items.len() {
        let keyword = items[i].as_word().unwrap_or("?");
        let corners = items.get(i + 1).and_then(refs_of);
        let argument = &items[i + 2];
        let kind = match keyword {
            "project" => argument.as_word().map(|g| FaceKind::Project(g.to_string())),
            "sweep" => argument.as_f64().map(FaceKind::Sweep),
            _ => None,
        };
        match (corners, kind) {
            (Some(corners), Some(kind)) => faces.push(ParsedFace { corners, kind }),
            _ => problems
                .push(Message::new(report::import::FACE_ENTRY_MALFORMED).with("keyword", keyword)),
        }
        i += 3;
    }
    if i < items.len() {
        problems.push(Message::new(report::import::FACES_INCOMPLETE));
    }
    faces
}

/// The patch type for a type word without coupling entries (the coupled types are read by
/// [`super::coupled::read_coupled_type`]); any other word is kept as [`PatchType::Other`].
pub(super) fn patch_type_of(word: &str) -> PatchType {
    match word {
        "patch" => PatchType::Patch,
        "wall" => PatchType::Wall,
        "empty" => PatchType::Empty,
        "symmetryPlane" => PatchType::SymmetryPlane,
        "symmetry" => PatchType::Symmetry,
        "wedge" => PatchType::Wedge,
        other => PatchType::Other(other.to_string()),
    }
}

/// `(a b c d)` or `(blockRef faceIndex)`.
fn patch_face_of(value: &Value) -> Option<PatchFace> {
    let items = value.as_list()?;
    if items.len() == 2 {
        let block = Ref::of(&items[0])?;
        let index = items[1].as_usize().filter(|i| *i < 6)?;
        return Some(PatchFace::BlockFace { block, index });
    }
    refs_of(value).map(PatchFace::Corners)
}

/// The face list of a patch.
fn patch_faces_of(
    values: &[Value],
    patch: &str,
    problems: &mut Vec<Message<ReportId>>,
) -> Vec<PatchFace> {
    let Some(items) = values.first().and_then(Value::as_list) else {
        problems.push(Message::new(report::import::PATCH_FACES_UNREADABLE).with("patch", patch));
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let face = patch_face_of(item);
            if face.is_none() {
                problems
                    .push(Message::new(report::import::PATCH_FACE_MALFORMED).with("patch", patch));
            }
            face
        })
        .collect()
}

/// Reads the `boundary` list: a name followed by a dictionary, repeated. `factor` is metres
/// per dictionary unit (for the lengths of coupled types); `messages` gathers what reading
/// the types found, with its severity.
pub(super) fn parse_boundary(
    items: &[Value],
    factor: f64,
    problems: &mut Vec<Message<ReportId>>,
    messages: &mut TypeMessages,
) -> Vec<ParsedPatch> {
    let mut patches = Vec::new();
    for pair in items.chunks(2) {
        let (Some(name), Some(Value::Dict(body))) = (pair[0].as_word(), pair.get(1)) else {
            problems.push(Message::new(report::import::BOUNDARY_ENTRY_MALFORMED));
            continue;
        };
        let type_word = body
            .find_values("type")
            .and_then(|v| v.first())
            .and_then(Value::as_word)
            .unwrap_or("patch");
        let faces = body
            .find_values("faces")
            .map(|v| patch_faces_of(v, name, problems))
            .unwrap_or_default();
        let groups = body.find_values("inGroups").and_then(groups_of);
        // The coupled types model their keywords; anything else in the entry (and every
        // entry of a type not modelled, such as `nonConformalCyclic`) is kept as written.
        let (patch_type, consumed) =
            match read_coupled_type(type_word, body, name, factor, messages) {
                Some(coupled) => (coupled.patch_type, coupled.consumed),
                None => (patch_type_of(type_word), Vec::new()),
            };
        let extra_entries: Vec<String> = body
            .entries
            .iter()
            .filter(|entry| {
                entry.keyword().is_some_and(|k| {
                    k != "type"
                        && k != "faces"
                        && !consumed.contains(&k)
                        && !(k == "inGroups" && groups.is_some())
                })
            })
            .map(entry_text)
            .collect();
        patches.push(ParsedPatch {
            name: name.to_string(),
            patch_type,
            faces,
            groups: groups.unwrap_or_default(),
            extra_entries,
        });
    }
    patches
}

/// The group names of an `inGroups` value in any of its spellings: `(a b)`, `2(a b)` or
/// `List<word> 2(a b)`; `None` if it holds no list of words (it is then kept as written).
fn groups_of(values: &[Value]) -> Option<Vec<String>> {
    let items = values.iter().rev().find_map(Value::as_list)?;
    items
        .iter()
        .map(|item| item.as_word().map(str::to_string))
        .collect()
}

/// Reads the deprecated `patches` list: type, name, faces, repeated.
///
/// OpenFOAM 14's blockMesh refuses a `cyclic` there ("Old-style cyclic definition"); it is
/// split as older releases did: the first half of its faces becomes `<name>_half0`, the
/// second half `<name>_half1`, each the other's neighbour, with an automatic transform.
pub(super) fn parse_legacy_patches(
    items: &[Value],
    problems: &mut Vec<Message<ReportId>>,
    messages: &mut TypeMessages,
) -> Vec<ParsedPatch> {
    let mut patches = Vec::new();
    for triple in items.chunks(3) {
        let (Some(type_word), Some(name), Some(faces)) = (
            triple[0].as_word(),
            triple.get(1).and_then(Value::as_word),
            triple.get(2),
        ) else {
            problems.push(Message::new(report::import::LEGACY_PATCH_MALFORMED));
            continue;
        };
        let faces = patch_faces_of(std::slice::from_ref(faces), name, problems);
        if type_word == "cyclic" {
            if faces.len() % 2 != 0 {
                messages.push((
                    Severity::Error,
                    Message::new(report::import::OLD_CYCLIC_ODD).with("name", name),
                ));
                patches.push(ParsedPatch {
                    name: name.to_string(),
                    patch_type: PatchType::Patch,
                    faces,
                    groups: Vec::new(),
                    extra_entries: Vec::new(),
                });
                continue;
            }
            let halves = [format!("{name}_half0"), format!("{name}_half1")];
            messages.push((
                Severity::Warning,
                Message::new(report::import::OLD_CYCLIC_SPLIT)
                    .with("name", name)
                    .with("first_half", &halves[0])
                    .with("second_half", &halves[1]),
            ));
            let (first, second) = faces.split_at(faces.len() / 2);
            for (index, half) in [first, second].into_iter().enumerate() {
                patches.push(ParsedPatch {
                    name: halves[index].clone(),
                    patch_type: PatchType::Cyclic {
                        neighbour_patch: halves[1 - index].clone(),
                        transform: mesh_model::CoupleTransform::Automatic,
                    },
                    faces: half.to_vec(),
                    groups: Vec::new(),
                    extra_entries: Vec::new(),
                });
            }
            continue;
        }
        report_foreign_type(type_word, name, messages);
        patches.push(ParsedPatch {
            name: name.to_string(),
            patch_type: patch_type_of(type_word),
            faces,
            groups: Vec::new(),
            extra_entries: Vec::new(),
        });
    }
    patches
}

/// One dictionary entry as text, exactly as `foam_dict` writes it (without the final newline).
pub(in crate::openfoam14) fn entry_text(entry: &Entry) -> String {
    let dict = Dict {
        entries: vec![entry.clone()],
    };
    foam_dict::write(&dict).trim_end().to_string()
}

/// Renders a value back to dictionary text (for geometry entries that are kept verbatim).
pub(super) fn render_value(value: &Value) -> String {
    let join = |items: &[Value]| items.iter().map(render_value).collect::<Vec<_>>().join(" ");
    match value {
        Value::Int(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Word(w) => w.clone(),
        Value::Str(s) => format!("\"{s}\""),
        Value::List(items) => format!("({})", join(items)),
        Value::Square(items) => format!("[{}]", join(items)),
        Value::Verbatim(code) => format!("#{{{code}#}}"),
        Value::Dict(dict) => {
            let inner: Vec<String> = dict
                .entries
                .iter()
                .filter_map(|e| match e {
                    Entry::Values { keyword, values } => {
                        Some(format!("{keyword} {};", join(values)))
                    }
                    _ => None,
                })
                .collect();
            format!("{{ {} }}", inner.join(" "))
        }
    }
}

/// A number from the first value of `keyword`.
fn number_entry(dict: &Dict, keyword: &str) -> Option<f64> {
    dict.find_values(keyword)?.first()?.as_f64()
}

/// A point from the first value of `keyword`, in metres.
fn point_entry(dict: &Dict, keyword: &str, factor: f64) -> Option<DVec3> {
    point_of(dict.find_values(keyword)?.first()?, factor)
}

/// One `name { type ...; }` entry of the `geometry` dictionary.
fn geometry_shape_of(dict: &Dict, factor: f64) -> Option<GeometryShape> {
    let type_word = dict.find_values("type")?.first()?.as_word()?;
    match type_word {
        "box" => Some(GeometryShape::Box {
            min: point_entry(dict, "min", factor)?,
            max: point_entry(dict, "max", factor)?,
        }),
        "sphere" => Some(GeometryShape::Sphere {
            centre: point_entry(dict, "centre", factor)?,
            radius: number_entry(dict, "radius")? * factor,
        }),
        "cylinder" | "searchableCylinder" => Some(GeometryShape::Cylinder {
            point1: point_entry(dict, "point1", factor)?,
            point2: point_entry(dict, "point2", factor)?,
            radius: number_entry(dict, "radius")? * factor,
        }),
        _ => None,
    }
}

/// The entry kept verbatim for geometry that is not understood natively.
fn external_shape_of(
    dict: &Dict,
    factor: f64,
    problems: &mut Vec<Message<ReportId>>,
) -> GeometryShape {
    let type_name = dict
        .find_values("type")
        .and_then(|v| v.first())
        .and_then(Value::as_word)
        .unwrap_or("unknown")
        .to_string();
    let entries = written_pairs(dict, "type");
    let sub_dicts = dict
        .entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Dict { keyword, dict } => {
                if dict.entries.iter().any(|e| matches!(e, Entry::Dict { .. })) {
                    problems.push(
                        Message::new(report::import::GEOMETRY_NESTED).with("keyword", keyword),
                    );
                }
                Some((keyword.clone(), written_pairs(dict, "")))
            }
            _ => None,
        })
        .collect();
    GeometryShape::External {
        type_name,
        entries,
        sub_dicts,
        authored_scale: factor,
    }
}

/// The `key value;` entries of `dict` as written, all but `skipped`.
fn written_pairs(dict: &Dict, skipped: &str) -> Vec<(String, String)> {
    dict.entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Values { keyword, values } if keyword != skipped => Some((
                keyword.clone(),
                values
                    .iter()
                    .map(render_value)
                    .collect::<Vec<_>>()
                    .join(" "),
            )),
            _ => None,
        })
        .collect()
}

/// Reads the `geometry` dictionary.
pub(super) fn parse_geometry(
    geometry: &Dict,
    factor: f64,
    problems: &mut Vec<Message<ReportId>>,
) -> Vec<GeometryEntry> {
    let mut entries = Vec::new();
    for entry in &geometry.entries {
        let Entry::Dict { keyword, dict } = entry else {
            continue;
        };
        let shape = geometry_shape_of(dict, factor).unwrap_or_else(|| {
            let shape = external_shape_of(dict, factor, problems);
            if let GeometryShape::External { type_name, .. } = &shape {
                let is_shown = SHOWN_GEOMETRY_TYPES
                    .iter()
                    .any(|(current, older)| type_name == current || type_name == older);
                problems.push(if is_shown {
                    Message::new(report::import::GEOMETRY_KEPT)
                        .with("keyword", keyword)
                        .with("type_name", type_name)
                } else {
                    Message::new(report::import::GEOMETRY_KEPT_UNSHOWN)
                        .with("keyword", keyword)
                        .with("type_name", type_name)
                });
            }
            shape
        });
        entries.push(GeometryEntry {
            name: keyword.clone(),
            shape,
        });
    }
    entries
}
