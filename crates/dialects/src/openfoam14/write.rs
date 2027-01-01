//! Renders an [`ExportPlan`] as blockMeshDict text.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use geometry::GeometryShape;
use mesh_model::{
    BlockMeshModel, CoupleTransform, Face, FaceKind, Grading, GradingEntry, Line, LineShape,
    MappedOffset, PatchType, Scaling, VertexId,
};

use super::format::{BANNER, FOOTER, direction, exact, is_valid_word, number, point};
use super::{ExportPlan, LOOSE_GEOMETRY_MARKER, LooseGeometry};

/// Renders the whole dictionary.
pub(crate) fn render(model: &BlockMeshModel, plan: &ExportPlan) -> String {
    format!("{BANNER}\n{}\n{FOOTER}", render_entries(model, plan))
}

/// Renders the entries, without the banner and the closing line.
pub(crate) fn render_entries(model: &BlockMeshModel, plan: &ExportPlan) -> String {
    let mut out = String::new();
    let written = if plan.evaluates_expressions {
        None
    } else {
        super::variables::written_expressions(model, plan)
    };
    if let Some(written) = &written {
        out.push_str(&written.header);
    }
    write_header_entries(&mut out, model, plan);
    write_geometry(&mut out, model, plan);
    write_vertices(&mut out, model, plan, written.as_ref());
    write_blocks(&mut out, model, plan, written.as_ref());
    write_edges(&mut out, model, plan);
    write_faces(&mut out, model, plan);
    write_default_patch(&mut out, model);
    write_boundary(&mut out, model, plan);
    write_merge_pairs(&mut out, model);
    write_passthrough(&mut out, model);
    if plan.leaves_comments_out {
        return out;
    }
    let loose = plan
        .keeps_loose_geometry
        .then(|| plan.loose_geometry(model));
    if let Some(loose) = &loose {
        write_loose_geometry(&mut out, model, loose, plan);
    }
    super::relation_comments::write(&mut out, model, plan, loose.as_ref());
    out
}

/// Loose edges and faces as comments that blockMesh ignores and the reader reads back: a
/// heading, then a line each. A straight edge or a plain face is written as its points,
/// `// gui4blockMesh loose-edge (3 7)`, any other as its entry in `edges` or `faces` would be.
/// Every line starts with the marker, so none counts as a comment that a later import drops.
fn write_loose_geometry(
    out: &mut String,
    model: &BlockMeshModel,
    loose: &LooseGeometry,
    plan: &ExportPlan,
) {
    if loose.edges.is_empty() && loose.faces.is_empty() {
        return;
    }
    let _ = writeln!(
        out,
        "{LOOSE_GEOMETRY_MARKER}: edges and faces no block uses, kept for the GUI"
    );
    let labels = |points: &[VertexId]| {
        let labels: Vec<&str> = points.iter().map(|v| plan.label(*v)).collect();
        labels.join(" ")
    };
    for line in loose.edges.iter().filter_map(|id| model.line(*id)) {
        let text = edge_text(line, plan)
            .unwrap_or_else(|| format!("({})", labels(&[line.start, line.end])));
        let _ = writeln!(out, "{LOOSE_GEOMETRY_MARKER} loose-edge {text}");
    }
    for face in loose.faces.iter().filter_map(|id| model.face(*id)) {
        let text = face_text(face, &plan.loop_labels(&face.vertices))
            .unwrap_or_else(|| format!("({})", labels(&face.vertices)));
        let _ = writeln!(out, "{LOOSE_GEOMETRY_MARKER} loose-face {text}");
    }
    out.push('\n');
}

/// `units`/`scale`/`convertToMeters`, `verbose` and `checkBlockFaceOrientation`.
fn write_header_entries(out: &mut String, model: &BlockMeshModel, plan: &ExportPlan) {
    match &plan.scaling {
        Scaling::None => {}
        Scaling::Units(unit) => {
            let _ = writeln!(out, "units [{unit}];\n");
        }
        Scaling::Scale(s) => {
            let _ = writeln!(out, "scale {};\n", exact(*s));
        }
        Scaling::ConvertToMeters(s) => {
            let _ = writeln!(out, "convertToMeters {};\n", exact(*s));
        }
    }
    let settings = model.settings();
    if settings.is_verbose {
        out.push_str("verbose yes;\n\n");
    }
    if !settings.does_check_block_face_orientation {
        out.push_str("checkBlockFaceOrientation no;\n\n");
    }
}

/// The `geometry` dictionary; coordinates are converted to dictionary units.
fn write_geometry(out: &mut String, model: &BlockMeshModel, plan: &ExportPlan) {
    let entries = &model.settings().geometry;
    if entries.is_empty() {
        return;
    }
    let f = plan.factor;
    out.push_str("geometry\n{\n");
    for entry in entries {
        let _ = writeln!(out, "    {}\n    {{", entry.name);
        match &entry.shape {
            GeometryShape::Box { min, max } => {
                let _ = writeln!(out, "        type    box;");
                let _ = writeln!(out, "        min     {};", point(*min, f));
                let _ = writeln!(out, "        max     {};", point(*max, f));
            }
            GeometryShape::Sphere { centre, radius } => {
                let _ = writeln!(out, "        type    sphere;");
                let _ = writeln!(out, "        centre  {};", point(*centre, f));
                let _ = writeln!(out, "        radius  {};", number(radius / f));
            }
            GeometryShape::Cylinder {
                point1,
                point2,
                radius,
            } => {
                let _ = writeln!(out, "        type    cylinder;");
                let _ = writeln!(out, "        point1  {};", point(*point1, f));
                let _ = writeln!(out, "        point2  {};", point(*point2, f));
                let _ = writeln!(out, "        radius  {};", number(radius / f));
            }
            GeometryShape::External {
                type_name,
                entries,
                sub_dicts,
                ..
            } => {
                let _ = writeln!(out, "        type    {type_name};");
                for (key, value) in entries {
                    let _ = writeln!(out, "        {key}    {value};");
                }
                for (name, pairs) in sub_dicts {
                    let _ = writeln!(out, "        {name}\n        {{");
                    for (key, value) in pairs {
                        let _ = writeln!(out, "            {key}    {value};");
                    }
                    out.push_str("        }\n");
                }
            }
        }
        out.push_str("    }\n");
    }
    out.push_str("}\n\n");
}

/// The `vertices` list, in file order; projected points use `project`.
fn write_vertices(
    out: &mut String,
    model: &BlockMeshModel,
    plan: &ExportPlan,
    written: Option<&super::variables::WrittenExpressions>,
) {
    out.push_str("vertices\n(\n");
    for id in &plan.vertex_order {
        let Some(vertex) = model.vertex(*id) else {
            continue;
        };
        out.push_str("    ");
        if vertex.name.is_some() && !plan.vertices_with_unusable_name.contains(id) {
            let _ = write!(out, "name {} ", plan.label(*id));
        }
        let position =
            super::variables::point_text(vertex.world_position, plan.factor, *id, written);
        if vertex.projection_geometry.is_empty() {
            let _ = writeln!(out, "{position}");
        } else {
            let _ = writeln!(
                out,
                "project {position} ({})",
                vertex.projection_geometry.join(" ")
            );
        }
    }
    out.push_str(");\n\n");
}

/// One grading entry: a number, or a multi-grading list.
fn grading_entry_text(entry: &GradingEntry) -> String {
    match entry {
        GradingEntry::Single(ratio) => exact(*ratio),
        GradingEntry::Multi(segments) => {
            let parts: Vec<String> = segments
                .iter()
                .map(|s| {
                    format!(
                        "({} {} {})",
                        exact(s.fraction),
                        exact(s.cells),
                        exact(s.expansion)
                    )
                })
                .collect();
            format!("({})", parts.join(" "))
        }
    }
}

/// The `blocks` list.
fn write_blocks(
    out: &mut String,
    model: &BlockMeshModel,
    plan: &ExportPlan,
    expressions: Option<&super::variables::WrittenExpressions>,
) {
    out.push_str("blocks\n(\n");
    let mut used_names = BTreeSet::new();
    for written in &plan.blocks {
        let Some(block) = model.block(written.id) else {
            continue;
        };
        out.push_str("    ");
        if let Some(name) = &block.name {
            if is_valid_word(name) && used_names.insert(name.clone()) {
                let _ = write!(out, "name {name} ");
            }
        }
        let corners: Vec<&str> = block.vertices.iter().map(|v| plan.label(*v)).collect();
        let _ = write!(out, "hex ({})", corners.join(" "));
        if let Some(zone) = block.zone.as_ref().filter(|z| is_valid_word(z)) {
            let _ = write!(out, " {zone}");
        }
        let counts: Vec<String> = (0..3)
            .map(|direction| {
                expressions
                    .and_then(|w| w.cells.get(&(written.id, direction)))
                    .cloned()
                    .unwrap_or_else(|| block.cells[direction].to_string())
            })
            .collect();
        let _ = write!(out, " ({})", counts.join(" "));
        match &block.grading {
            Grading::Simple(entries) => {
                let parts: Vec<String> = entries.iter().map(grading_entry_text).collect();
                let _ = writeln!(out, " simpleGrading ({})", parts.join(" "));
            }
            Grading::Edge(entries) => {
                let parts: Vec<String> = entries.iter().map(grading_entry_text).collect();
                let _ = writeln!(out, " edgeGrading ({})", parts.join(" "));
            }
        }
    }
    out.push_str(");\n\n");
}

/// A list of model-space points as `((x y z) (x y z))`.
fn points_text(points: &[glam::DVec3], factor: f64) -> String {
    let parts: Vec<String> = points.iter().map(|p| point(*p, factor)).collect();
    format!("({})", parts.join(" "))
}

/// The `edges` list: every edge of a written block that is not straight. blockMesh stops at a
/// curve that is on no block; those are kept as comments ([`write_loose_geometry`]).
fn write_edges(out: &mut String, model: &BlockMeshModel, plan: &ExportPlan) {
    let block_edges = plan.block_edges(model);
    let entries = (model.iter_lines())
        .filter(|(_, line)| {
            block_edges.contains(&(line.start.min(line.end), line.start.max(line.end)))
        })
        .filter_map(|(_, line)| edge_text(line, plan));
    write_list(out, "edges", entries.collect());
}

/// A line as its entry in `edges`; `None` if it is straight.
fn edge_text(line: &Line, plan: &ExportPlan) -> Option<String> {
    let (a, b, f) = (plan.label(line.start), plan.label(line.end), plan.factor);
    Some(match &line.shape {
        LineShape::Straight => return None,
        LineShape::ArcThroughPoint(through) => format!("arc {a} {b} {}", point(*through, f)),
        LineShape::ArcAngleAxis { angle_deg, axis } => {
            format!("arc {a} {b} {} {}", exact(*angle_deg), direction(*axis))
        }
        LineShape::Spline(points) if !points.is_empty() => {
            format!("spline {a} {b} {}", points_text(points, f))
        }
        LineShape::PolyLine(points) if !points.is_empty() => {
            format!("polyLine {a} {b} {}", points_text(points, f))
        }
        LineShape::BSpline(points) if !points.is_empty() => {
            format!("BSpline {a} {b} {}", points_text(points, f))
        }
        LineShape::Spline(_) | LineShape::PolyLine(_) | LineShape::BSpline(_) => return None,
        LineShape::Project(names) => format!("project {a} {b} ({})", names.join(" ")),
        LineShape::ProjectCurve(names) => format!("projectCurve {a} {b} ({})", names.join(" ")),
    })
}

/// The `faces` list: projected and swept faces that a written block uses.
fn write_faces(out: &mut String, model: &BlockMeshModel, plan: &ExportPlan) {
    let entries = (model.iter_faces())
        .filter(|(_, face)| {
            face.vertices.len() >= 3
                && plan.is_loop_writable(&face.vertices)
                && plan.count_blocks_using_loop(&face.vertices) > 0
        })
        .filter_map(|(_, face)| face_text(face, &plan.loop_labels(&face.vertices)));
    write_list(out, "faces", entries.collect());
}

/// A face as its entry in `faces`; `None` if it is plain.
fn face_text(face: &Face, labels: &str) -> Option<String> {
    match &face.kind {
        FaceKind::Plain => None,
        FaceKind::Project(geometry) => Some(format!("project ({labels}) {geometry}")),
        FaceKind::Sweep(fraction) => Some(format!("sweep ({labels}) {}", exact(*fraction))),
    }
}

/// The list `name` with one entry per line; nothing without entries.
fn write_list(out: &mut String, name: &str, entries: Vec<String>) {
    if entries.is_empty() {
        return;
    }
    let _ = writeln!(out, "{name}\n(");
    for text in entries {
        let _ = writeln!(out, "    {text}");
    }
    out.push_str(");\n\n");
}

/// The `defaultPatch` dictionary, if set.
fn write_default_patch(out: &mut String, model: &BlockMeshModel) {
    if let Some(default) = &model.settings().default_patch {
        let _ = writeln!(
            out,
            "defaultPatch\n{{\n    name    {};\n    type    {};\n}}\n",
            default.name,
            default.patch_type.type_word()
        );
    }
}

/// The `boundary` list; faces are written as point labels in the stored loop order.
fn write_boundary(out: &mut String, model: &BlockMeshModel, plan: &ExportPlan) {
    out.push_str("boundary\n(\n");
    for patch in patches_in_write_order(model) {
        let _ = writeln!(out, "    {}\n    {{", patch.name);
        let _ = writeln!(out, "        type {};", patch.patch_type.type_word());
        write_coupling_entries(out, &patch.patch_type, plan.factor);
        if !patch.groups.is_empty() {
            let _ = writeln!(
                out,
                "        inGroups List<word> {}({});",
                patch.groups.len(),
                patch.groups.join(" ")
            );
        }
        let mut faces: Vec<String> = patch
            .faces
            .iter()
            .filter_map(|id| model.face(*id))
            .filter(|f| {
                f.vertices.len() >= 3
                    && plan.is_loop_writable(&f.vertices)
                    && plan.count_blocks_using_loop(&f.vertices) > 0
            })
            .map(|f| format!("({})", plan.loop_labels(&f.vertices)))
            .collect();
        let degenerate = model.settings().patch_degenerate_faces.get(&patch.name);
        faces.extend(
            degenerate
                .into_iter()
                .flatten()
                .filter(|corners| plan.is_loop_writable(corners))
                .map(|corners| {
                    let labels: Vec<&str> = corners.iter().map(|v| plan.label(*v)).collect();
                    format!("({})", labels.join(" "))
                }),
        );
        if faces.is_empty() {
            out.push_str("        faces ();\n");
        } else {
            out.push_str("        faces\n        (\n");
            for text in faces {
                let _ = writeln!(out, "            {text}");
            }
            out.push_str("        );\n");
        }
        for text in model
            .settings()
            .patch_passthrough
            .get(&patch.name)
            .into_iter()
            .flatten()
        {
            for line in text.lines() {
                let _ = writeln!(out, "        {line}");
            }
        }
        out.push_str("    }\n");
    }
    out.push_str(");\n\n");
}

/// The entries of a coupled or mapped type, in the order and spelling OpenFOAM 14 writes
/// them: `neighbourRegion`, `neighbourPatch`, the `cyclicTransform` keywords,
/// then the offset of `mappedInternal` or the side of `mappedExtrudedWall`. Lengths are
/// written in dictionary units, like the vertices.
fn write_coupling_entries(out: &mut String, patch_type: &PatchType, factor: f64) {
    const INDENT: &str = "        ";
    if let Some(region) = patch_type.neighbour_region() {
        let _ = writeln!(out, "{INDENT}neighbourRegion {region};");
    }
    if let Some(partner) = patch_type.neighbour_patch() {
        let _ = writeln!(out, "{INDENT}neighbourPatch {partner};");
    }
    if let Some(transform) = patch_type.transform() {
        if let Some(word) = transform.type_word() {
            let _ = writeln!(out, "{INDENT}transformType {word};");
        }
        match transform {
            CoupleTransform::Rotational {
                axis,
                centre,
                angle_degrees,
            } => {
                let _ = writeln!(out, "{INDENT}rotationAxis {};", direction(*axis));
                let _ = writeln!(out, "{INDENT}rotationCentre {};", point(*centre, factor));
                if let Some(angle) = angle_degrees {
                    let _ = writeln!(out, "{INDENT}rotationAngle {};", exact(*angle));
                }
            }
            CoupleTransform::Translational {
                separation: Some(separation),
            } => {
                let _ = writeln!(out, "{INDENT}separation {};", point(*separation, factor));
            }
            _ => {}
        }
    }
    match patch_type {
        PatchType::MappedInternal {
            offset: MappedOffset::Normal { distance },
            ..
        } => {
            let _ = writeln!(out, "{INDENT}distance {};", number(distance / factor));
        }
        PatchType::MappedInternal {
            offset: MappedOffset::Direction { offset },
            ..
        } => {
            let _ = writeln!(out, "{INDENT}offset {};", point(*offset, factor));
        }
        PatchType::MappedExtrudedWall {
            is_extruded_region, ..
        } => {
            let side = if *is_extruded_region { "yes" } else { "no" };
            let _ = writeln!(out, "{INDENT}isExtrudedRegion {side};");
        }
        _ => {}
    }
}

/// Patches in the order of the imported file, new ones after them alphabetically, and the
/// patch named like the default patch last: blockMesh requires that.
pub fn patches_in_write_order(model: &BlockMeshModel) -> Vec<&mesh_model::Patch> {
    let settings = model.settings();
    let default_name = settings
        .default_patch
        .as_ref()
        .map_or("defaultFaces", |d| d.name.as_str());
    let position = |name: &str| {
        settings
            .patch_order
            .iter()
            .position(|n| n == name)
            .unwrap_or(usize::MAX)
    };
    let mut patches: Vec<&mesh_model::Patch> = model.iter_patches().collect();
    patches.sort_by_key(|p| (p.name == default_name, position(&p.name)));
    patches
}

/// The `mergePatchPairs` list, if any.
fn write_merge_pairs(out: &mut String, model: &BlockMeshModel) {
    let pairs = &model.settings().merge_patch_pairs;
    if pairs.is_empty() {
        return;
    }
    out.push_str("mergePatchPairs\n(\n");
    for (master, slave) in pairs {
        let _ = writeln!(out, "    ({master} {slave})");
    }
    out.push_str(");\n");
}

/// Entries kept unchanged from an imported file, at the end of the dictionary.
fn write_passthrough(out: &mut String, model: &BlockMeshModel) {
    let entries = &model.settings().passthrough_entries;
    if entries.is_empty() {
        return;
    }
    out.push_str("\n// Kept unchanged from the imported file\n");
    for text in entries {
        let _ = writeln!(out, "{text}\n");
    }
}
