//! Reading dictionaries: the fixtures, round trips and error cases.

use dialects::openfoam14::OpenFoam14;
use dialects::{Dialect, ExportOptions, ImportError, ImportOutput, Severity};
use foam_dict::{MemoryIncludes, NoIncludes};
use glam::DVec3;
use mesh_model::*;

const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/blockMeshDict"
);

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{FIXTURES}/{name}")).unwrap()
}

fn import(text: &str) -> ImportOutput {
    OpenFoam14.read(text, &NoIncludes).unwrap()
}

fn export(model: &BlockMeshModel) -> String {
    OpenFoam14
        .write(model, &ExportOptions::default())
        .unwrap()
        .text
}

fn errors(output: &ImportOutput) -> Vec<String> {
    output
        .issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.message.to_string())
        .collect()
}

/// Asserts that two models are canonically equal, naming the first differences if not.
fn assert_same_model(a: &BlockMeshModel, b: &BlockMeshModel) {
    let (a, b) = (canonical(a), canonical(b));
    let only_a: Vec<_> = a.iter().filter(|x| !b.contains(x)).take(5).collect();
    let only_b: Vec<_> = b.iter().filter(|x| !a.contains(x)).take(5).collect();
    assert!(
        only_a.is_empty() && only_b.is_empty() && a.len() == b.len(),
        "only in first: {only_a:#?}\nonly in second: {only_b:#?}"
    );
}

/// Everything that matters about a model, without ids and without the direction of straight
/// lines (the writer leaves straight lines out, so their direction is not preserved).
fn canonical(model: &BlockMeshModel) -> Vec<String> {
    let mut out = Vec::new();
    for (id, v) in model.iter_vertices() {
        out.push(format!("0 vertex {} {:?}", id.raw(), v));
    }
    for (_, l) in model.iter_lines() {
        if l.shape == LineShape::Straight {
            let (a, b) = (l.start.min(l.end), l.start.max(l.end));
            out.push(format!("1 line {a:?} {b:?} straight"));
        } else {
            out.push(format!("1 line {l:?}"));
        }
    }
    for (_, f) in model.iter_faces() {
        out.push(format!("2 face {f:?}"));
    }
    for (_, b) in model.iter_blocks() {
        out.push(format!("3 block {b:?}"));
    }
    for p in model.iter_patches() {
        let faces: Vec<_> = p
            .faces
            .iter()
            .map(|id| format!("{:?}", model.face(*id).unwrap().vertices))
            .collect();
        out.push(format!("4 patch {} {:?} {faces:?}", p.name, p.patch_type));
    }
    out.push(format!("5 settings {:?}", model.settings()));
    out.sort();
    out
}

#[test]
fn the_master_fixture_imports_without_errors() {
    let out = import(&fixture("master.blockMeshDict"));
    assert!(errors(&out).is_empty(), "{:?}", out.issues);
    assert_eq!(out.model.iter_vertices().count(), 98);
    assert_eq!(out.model.iter_blocks().count(), 13);
    assert_eq!(out.model.iter_patches().count(), 12);
    assert!(!out.model.has_unexported_changes());
    for (id, _) in out.model.iter_blocks() {
        assert_eq!(out.model.block_state(id), Some(ElementState::Closed));
    }
    let settings = out.model.settings();
    assert!(settings.is_verbose);
    assert_eq!(settings.geometry.len(), 4);
    assert_eq!(
        settings.default_patch.as_ref().unwrap().name,
        "defaultWalls"
    );
    assert_eq!(
        settings.merge_patch_pairs,
        vec![("mergeMaster".to_string(), "mergeSlave".to_string())]
    );
}

#[test]
fn master_blocks_grading_names_and_zones_are_read() {
    let out = import(&fixture("master.blockMeshDict"));
    let blocks: Vec<_> = out.model.iter_blocks().map(|(_, b)| b).collect();
    assert_eq!(blocks[0].name.as_deref(), Some("blkA"));
    assert_eq!(blocks[0].zone.as_deref(), Some("zoneA"));
    assert_eq!(blocks[0].cells, [12, 8, 6]);
    assert!(matches!(blocks[1].grading, Grading::Edge(_)));
    let Grading::Simple(entries) = &blocks[2].grading else {
        panic!("simple grading expected");
    };
    assert!(matches!(&entries[0], GradingEntry::Multi(s) if s.len() == 3));
    assert_eq!(blocks[9].zone.as_deref(), Some("torus"));
}

#[test]
fn master_curves_faces_and_projection_are_read() {
    let out = import(&fixture("master.blockMeshDict"));
    let model = &out.model;
    let n_curved = model
        .iter_lines()
        .filter(|(_, l)| l.shape != LineShape::Straight)
        .count();
    assert_eq!(n_curved, 50, "every edge entry except `line`");
    let n_project = model
        .iter_faces()
        .filter(|(_, f)| matches!(f.kind, FaceKind::Project(_)))
        .count();
    let n_sweep = model
        .iter_faces()
        .filter(|(_, f)| matches!(f.kind, FaceKind::Sweep(_)))
        .count();
    assert_eq!((n_project, n_sweep), (10, 10));
    let projected = model
        .iter_vertices()
        .filter(|(_, v)| !v.projection_geometry.is_empty())
        .count();
    assert_eq!(
        projected,
        8 + 8 + 8 + 4,
        "sphere, cylinder, box and plate points"
    );
}

#[test]
fn the_collapsed_prism_has_triangles_and_keeps_its_collapse_on_export() {
    let out = import(&fixture("master.blockMeshDict"));
    let prism = out.model.iter_blocks().nth(4).unwrap().1.clone();
    assert_eq!(prism.vertices[4], prism.vertices[7]);
    let text = export(&out.model);
    assert!(text.contains("hex (28 29 30 31 32 33 33 32)"));
}

#[test]
fn patch_faces_by_block_name_and_index_are_resolved() {
    let out = import(&fixture("master.blockMeshDict"));
    let side = out.model.patch("sideWalls").unwrap();
    assert_eq!(side.faces.len(), 2);
    let face = out.model.face(side.faces[0]).unwrap();
    // Face 2 of block blkA (corners 0 1 5 4), as the patch lists it by name.
    let ids: Vec<u64> = face.vertices.iter().map(|v| v.raw()).collect();
    let expected = [0u64, 1, 5, 4];
    assert!(expected.iter().all(|e| ids.contains(e)), "{ids:?}");
}

#[test]
fn master_survives_a_round_trip() {
    let first = import(&fixture("master.blockMeshDict"));
    let text = export(&first.model);
    let second = import(&text);
    assert!(errors(&second).is_empty(), "{:?}", second.issues);
    assert_same_model(&first.model, &second.model);
    assert_eq!(
        text,
        export(&second.model),
        "the second export is identical"
    );
}

#[test]
fn units_scale_and_convert_to_meters_give_metres_and_keep_their_keyword() {
    for (file, scaling) in [
        ("variant_units.blockMeshDict", Scaling::Units("mm".into())),
        ("variant_scale.blockMeshDict", Scaling::Scale(0.001)),
        (
            "variant_convertToMeters.blockMeshDict",
            Scaling::ConvertToMeters(0.001),
        ),
    ] {
        let out = import(&fixture(file));
        assert_eq!(out.model.settings().scaling, scaling, "{file}");
        let far = out
            .model
            .iter_vertices()
            .map(|(_, v)| v.world_position.x)
            .fold(0.0, f64::max);
        assert!((far - 0.01).abs() < 1e-12, "{file}: {far}");
        let rewritten = export(&out.model);
        assert!(
            rewritten.contains("(10 10 10)") || rewritten.contains("(10 0 0)"),
            "{file}"
        );
    }
}

#[test]
fn the_legacy_patches_list_and_plain_density_are_converted_with_warnings() {
    let out = import(&fixture("variant_legacy_patches.blockMeshDict"));
    assert!(errors(&out).is_empty(), "{:?}", out.issues);
    assert_eq!(out.model.iter_patches().count(), 3);
    assert_eq!(out.model.patch("walls").unwrap().faces.len(), 4);
    let messages: String = out.issues.iter().map(|i| i.message.to_string()).collect();
    assert!(messages.contains("patches"));
    assert!(messages.contains("nx ny nz"));
    assert_eq!(
        out.model.iter_blocks().next().unwrap().1.cells,
        [10, 10, 10]
    );
    let text = export(&out.model);
    assert!(text.contains("(10 10 10)"));
    assert!(text.contains("boundary"));
    assert!(!text.contains("patches"));
}

#[test]
fn macros_and_includes_are_resolved_before_reading() {
    let includes =
        MemoryIncludes::new().with_file("macros_include.dict", &fixture("macros_include.dict"));
    let out = OpenFoam14
        .read(&fixture("variant_macros.blockMeshDict"), &includes)
        .unwrap();
    assert!(errors(&out).is_empty(), "{:?}", out.issues);
    assert!(out.model.iter_vertices().count() >= 8);
    assert!(out.model.iter_blocks().count() >= 1);
}

#[test]
fn external_geometry_and_named_vertices_come_through() {
    let out = import(&fixture("variant_external_geometry.blockMeshDict"));
    assert!(errors(&out).is_empty(), "{:?}", out.issues);
    let geometry = &out.model.settings().geometry;
    assert!(
        geometry
            .iter()
            .any(|g| g.name == "cylinder" && g.shape.is_native())
    );
    assert!(
        geometry
            .iter()
            .any(|g| g.name == "cylinder2" && !g.shape.is_native())
    );
    let named = out
        .model
        .iter_vertices()
        .filter(|(_, v)| v.name.is_some())
        .count();
    assert_eq!(named, 12);
    let project_curve = out
        .model
        .iter_lines()
        .filter(|(_, l)| matches!(l.shape, LineShape::ProjectCurve(_)))
        .count();
    assert_eq!(project_curve, 4);
    let text = export(&out.model);
    assert!(text.contains("file    \"curve2.vtk\";"));
    let again = import(&text);
    assert_same_model(&out.model, &again.model);
}

#[test]
fn sweep_cone_variant_round_trips() {
    let out = import(&fixture("variant_external_sweep_cone.blockMeshDict"));
    assert!(errors(&out).is_empty(), "{:?}", out.issues);
    let again = import(&export(&out.model));
    assert_same_model(&out.model, &again.model);
}

const PRISM: &str = r#"
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 5 4) (2 2 2) simpleGrading (1 1 1));
boundary
(
    ends { type empty; faces ((0 4 4 3) (1 2 5 5)); }
);
"#;

#[test]
fn triangular_patch_faces_are_matched_whatever_way_the_file_collapses_them() {
    let out = import(PRISM);
    assert!(errors(&out).is_empty(), "{:?}", out.issues);
    assert_eq!(out.model.patch("ends").unwrap().faces.len(), 2);
    let text = export(&out.model);
    assert!(text.contains("(0 4 4 3)"), "{text}");
    assert!(text.contains("(1 2 5 5)"), "{text}");
}

#[test]
fn bad_entries_are_skipped_and_reported_not_fatal() {
    let text = r#"
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
blocks
(
    hex (0 1 2 3 4 5 6 99) (2 2 2) simpleGrading (1 1 1)
    prism (0 1 2 3 4 5) (2 2 2) simpleGrading (1 1 1)
    hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1)
);
boundary ( top { type patch; faces ((4 5 6 7) (4 5 6 0)); } );
"#;
    let out = import(text);
    assert_eq!(out.model.iter_blocks().count(), 1);
    assert_eq!(out.model.patch("top").unwrap().faces.len(), 1);
    assert!(errors(&out).len() >= 2, "{:?}", out.issues);
    assert!(
        out.issues
            .iter()
            .any(|i| i.message.to_string().contains("prism"))
    );
}

#[test]
fn unknown_top_level_entries_are_noted() {
    let out = import("fvSchemes { x 1; }\nvertices ();\n");
    assert!(
        out.issues
            .iter()
            .any(|i| i.severity == Severity::Note && i.message.to_string().contains("fvSchemes"))
    );
}

#[test]
fn unusable_input_is_a_hard_error() {
    assert!(matches!(
        OpenFoam14.read("vertices (", &NoIncludes),
        Err(ImportError::Parse { .. })
    ));
    assert_eq!(
        OpenFoam14
            .read("units [parsec]; vertices ();", &NoIncludes)
            .unwrap_err(),
        ImportError::UnsupportedUnit("parsec".into())
    );
    assert!(matches!(
        OpenFoam14.read("scale 0; vertices ();", &NoIncludes),
        Err(ImportError::InvalidScale(_))
    ));
}

#[test]
fn a_model_written_by_this_tool_reads_back_the_same() {
    let text = r#"
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (3 4 5) simpleGrading (1 2 3));
"#;
    let first = import(text);
    let second = import(&export(&first.model));
    assert_same_model(&first.model, &second.model);
    let corner = second
        .model
        .vertex(second.model.iter_vertices().nth(6).unwrap().0)
        .unwrap();
    assert_eq!(corner.world_position, DVec3::ONE);
}

#[test]
fn projected_and_swept_faces_keep_the_vertex_order_of_the_file() {
    let text = export(&import(&fixture("master.blockMeshDict")).model);
    for written in [
        "sweep (68 69 73 72) 1",
        "sweep (69 66 70 73) 1",
        "sweep (74 75 76 77) 1",
        "project (34 38 41 37) projSphere",
        "project (cv0 cv4 cv7 cv3) projCylinder",
    ] {
        assert!(text.contains(written), "missing `{written}`");
    }
}

#[test]
fn unknown_entries_are_kept_and_written_back_unchanged() {
    let text = r#"
mergeTolerance 1e-6;
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));
boundary
(
    walls
    {
        type wall;
        inGroups List<word> 1(wall);
        faces ((0 4 7 3));
    }
);
customSettings { level 3; names (a b); }
"#;
    let first = import(text);
    assert_eq!(first.model.settings().passthrough_entries.len(), 2);
    assert!(
        !first
            .model
            .settings()
            .patch_passthrough
            .contains_key("walls"),
        "inGroups is modelled now"
    );
    assert_eq!(first.model.patch("walls").unwrap().groups, ["wall"]);
    let written = export(&first.model);
    assert!(
        written.contains("mergeTolerance 1e-06;") || written.contains("mergeTolerance 1e-6;"),
        "{written}"
    );
    assert!(written.contains("inGroups List<word> 1"), "{written}");
    assert!(written.contains("customSettings"), "{written}");

    let second = import(&written);
    assert_same_model(&first.model, &second.model);
    assert_eq!(
        written,
        export(&second.model),
        "stable after a second round trip"
    );
}

#[test]
fn collapsed_axis_faces_of_a_wedge_are_kept() {
    let text = r#"
vertices ((0 0 0) (1 0 0) (1 0.1 -0.1) (0 0.1 -0.1) (0 0.1 0.1) (1 0.1 0.1));
blocks (hex (0 1 2 3 0 1 5 4) (4 4 1) simpleGrading (1 1 1));
boundary
(
    front { type wedge; faces ((0 1 5 4)); }
    axis  { type empty; faces ((0 1 1 0)); }
);
"#;
    let out = import(text);
    assert!(errors(&out).is_empty(), "{:?}", out.issues);
    let written = export(&out.model);
    assert!(written.contains("(0 1 1 0)"), "{written}");
}

#[test]
fn patches_keep_the_file_order_and_the_default_patch_name_comes_last() {
    let text = r#"
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));
boundary
(
    zeta { type wall; faces ((0 4 7 3)); }
    defaultFaces { type wall; faces (); }
    alpha { type patch; faces ((1 2 6 5)); }
);
"#;
    let written = export(&import(text).model);
    let at = |name: &str| written.find(&format!("    {name}\n")).unwrap();
    assert!(at("zeta") < at("alpha"), "file order kept");
    assert!(at("alpha") < at("defaultFaces"), "default patch name last");
}

#[test]
fn default_patch_entries_fall_back_to_blockmesh_defaults() {
    let text = format!(
        "{}\ndefaultPatch {{ type patch; }}\n",
        "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)); blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));"
    );
    let model = import(&text).model;
    let default = model.settings().default_patch.clone().unwrap();
    assert_eq!(default.name, "defaultFaces");
    assert_eq!(default.patch_type, PatchType::Patch);
    let empty = import("vertices (); defaultPatch { name walls; }").model;
    assert_eq!(
        empty.settings().default_patch.clone().unwrap().patch_type,
        PatchType::Empty
    );
}

#[test]
fn tutorials_with_slash_scoped_variables_import_completely() {
    for (file, n_points, n_blocks) in [
        ("tutorials/aerofoilNACA0012.blockMeshDict", 24, 6),
        ("tutorials/windAroundBuildings.blockMeshDict", 8, 1),
    ] {
        let out = import(&fixture(file));
        assert!(errors(&out).is_empty(), "{file}: {:?}", out.issues);
        assert_eq!(out.model.iter_vertices().count(), n_points, "{file}");
        assert_eq!(out.model.iter_blocks().count(), n_blocks, "{file}");
        let again = import(&export(&out.model));
        assert_same_model(&out.model, &again.model);
    }
}

#[test]
fn neighbour_patch_of_a_non_cyclic_patch_is_written_back() {
    let text = r#"
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));
boundary
(
    inlet
    {
        type mappedPatch;
        neighbourRegion region0;
        neighbourPatch outlet;
        faces ((0 4 7 3));
    }
    outlet { type patch; faces ((1 2 6 5)); }
    left { type cyclic; neighbourPatch right; faces ((0 1 5 4)); }
    right { type cyclic; neighbourPatch left; faces ((3 7 6 2)); }
);
"#;
    let first = import(text);
    assert!(errors(&first).is_empty(), "{:?}", first.issues);
    let written = export(&first.model);
    assert!(written.contains("neighbourPatch outlet;"), "{written}");
    assert!(written.contains("neighbourRegion region0;"), "{written}");
    assert_eq!(
        written.matches("neighbourPatch right;").count(),
        1,
        "{written}"
    );
    let second = import(&written);
    assert_same_model(&first.model, &second.model);
}

#[test]
fn a_block_face_listed_in_crossed_order_is_matched_by_its_points() {
    // As in the rotatingCube tutorial: `(4 5 7 6)` is the top face `4 5 6 7` with its last two
    // corners swapped. blockMesh accepts it, so the projection and the patch must survive.
    let text = r#"
geometry { ball { type sphere; centre (0.5 0.5 0.5); radius 1; } }
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));
faces (project (4 5 7 6) ball);
boundary (top { type wall; faces ((4 5 7 6)); });
"#;
    let first = import(text);
    assert!(errors(&first).is_empty(), "{:?}", first.issues);
    let notes = first
        .issues
        .iter()
        .filter(|i| i.message.to_string().contains("crossed order"))
        .count();
    assert_eq!(notes, 2, "{:?}", first.issues);
    let output = OpenFoam14
        .write(&first.model, &ExportOptions::default())
        .unwrap();
    assert!(
        output.issues.iter().all(|i| i.severity != Severity::Error),
        "{:?}",
        output.issues
    );
    assert!(
        output.text.contains("project (4 5 6 7) ball"),
        "{}",
        output.text
    );
    assert!(!output.text.contains("defaultFaces"), "{}", output.text);
    let second = import(&output.text);
    assert_same_model(&first.model, &second.model);
}

#[test]
fn macro_variables_are_evaluated_left_out_of_the_export_and_warned_about() {
    let text = r#"
size 2; cells 4; mergeTolerance 1e-6;
vertices ((0 0 0) ($size 0 0) ($size $size 0) (0 $size 0)
          (0 0 $size) ($size 0 $size) ($size $size $size) (0 $size $size));
blocks (hex (0 1 2 3 4 5 6 7) ($cells $cells $cells) simpleGrading (1 1 1));
"#;
    let output = import(text);
    assert!(output.has_parametric_expressions);
    let warnings: Vec<String> = output
        .issues
        .iter()
        .filter(|i| i.severity == Severity::Warning)
        .map(|i| i.message.to_string())
        .collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("plain numbers"), "{warnings:?}");
    assert!(
        warnings[0].contains("Not written back: 2 variables (`size`, `cells`)"),
        "{warnings:?}"
    );

    let written = export(&output.model);
    assert!(!written.contains("size"), "{written}");
    assert!(!written.contains("cells 4"), "{written}");
    assert!(written.contains("(4 4 4)"), "{written}");
    assert!(
        written.contains("mergeTolerance"),
        "a key blockMesh reads stays: {written}"
    );

    let plain = import(&written);
    assert!(!plain.has_parametric_expressions);
    assert!(plain.issues.iter().all(|i| i.severity != Severity::Warning));
}

#[test]
fn an_openfoam_com_eval_dictionary_imports_and_exports_as_plain_numbers() {
    let text = r#"
length 2;
angle 90;
vertices
(
    (0 0 0) ($length 0 0) (#eval{ $length*sin(degToRad($angle)) } $length 0) (0 $length 0)
    (0 0 1) ($length 0 1) ($length $length 1) (0 $length #eval "$[(scalar)length]/2")
);
blocks (hex (0 1 2 3 4 5 6 7) (#eval{ 4*$length } 8 1) simpleGrading (1 1 1));
"#;
    let output = import(text);
    assert!(output.has_parametric_expressions);
    let warnings: Vec<String> = output
        .issues
        .iter()
        .filter(|i| i.severity == Severity::Warning)
        .map(|i| i.message.to_string())
        .collect();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        warnings[0].contains("Not written back: 2 variables (`length`, `angle`)"),
        "{warnings:?}"
    );
    assert!(
        warnings[1].contains("Unknown functionEntry 'eval'"),
        "{warnings:?}"
    );

    let written = export(&output.model);
    assert!(!written.contains("#eval"), "{written}");
    assert!(written.contains("(8 8 1)"), "{written}");
    let plain = import(&written);
    assert!(plain.issues.iter().all(|i| i.severity != Severity::Warning));
    assert_same_model(&output.model, &plain.model);
}

#[test]
fn the_rotating_cube_tutorial_round_trips_with_its_crossed_face() {
    let first = import(&fixture("tutorials/rotatingCube.blockMeshDict"));
    assert!(errors(&first).is_empty(), "{:?}", first.issues);
    let output = OpenFoam14
        .write(&first.model, &ExportOptions::default())
        .unwrap();
    let problems: Vec<_> = output
        .issues
        .iter()
        .filter(|i| i.severity != Severity::Note)
        .collect();
    assert!(problems.is_empty(), "{problems:?}");
    // `#calc` results such as sqrt(3) are written with 12 significant digits, so the first
    // export rounds them; from then on the round trip is exact.
    let second = import(&output.text);
    let third = import(&export(&second.model));
    assert_same_model(&second.model, &third.model);
}

#[test]
fn angles_with_a_unit_place_the_points_of_pipe_cyclic_and_diffuser_intake() {
    // pipeCyclic: y = 0.5 sin(45 deg), z = 0.5 cos(45 deg) for points 4 to 7.
    let pipe = import(&fixture("tutorials/pipeCyclic.blockMeshDict"));
    assert!(errors(&pipe).is_empty(), "{:?}", pipe.issues);
    let half = 0.5 * std::f64::consts::FRAC_1_SQRT_2;
    let has_point = |model: &BlockMeshModel, p: DVec3| {
        model
            .iter_vertices()
            .any(|(_, v)| v.world_position.distance(p) < 1e-12)
    };
    assert!(has_point(&pipe.model, DVec3::new(10.0, half, half)));
    assert!(has_point(&pipe.model, DVec3::new(0.0, -half, half)));

    // diffuserIntake: the top plate ends 0.3 cos(10 deg) after it starts.
    let diffuser = import(&fixture("tutorials/diffuserIntake.blockMeshDict"));
    assert!(errors(&diffuser).is_empty(), "{:?}", diffuser.issues);
    let angle = 10.0_f64.to_radians();
    let end = DVec3::new(0.023 + 0.3 * angle.cos(), -0.005, 0.115 - 0.3 * angle.sin());
    assert!(has_point(&diffuser.model, end));
    let second = import(&export(&diffuser.model));
    let third = import(&export(&second.model));
    assert_same_model(&second.model, &third.model);
}

#[test]
fn both_variants_of_helmholtz_resonance_import_and_the_shipped_case_reports_the_missing_file() {
    let folder = "tutorials/helmholtzResonance";
    let text = fixture(&format!("{folder}/blockMeshDict"));
    let shipped = import(&text);
    assert!(
        shipped.issues.iter().any(|i| i
            .message
            .to_string()
            .contains("`blockMeshDict.caseBlocks` was not found")),
        "{:?}",
        shipped.issues
    );
    for (variant, n_blocks) in [("resolved", 47), ("modelled", 24)] {
        let includes = MemoryIncludes::new()
            .with_file(
                "blockMeshDict.caseBlocks",
                &fixture(&format!("{folder}/blockMeshDict.{variant}Blocks")),
            )
            .with_file(
                "blockMeshDict.caseBoundary",
                &fixture(&format!("{folder}/blockMeshDict.{variant}Boundary")),
            );
        let output = OpenFoam14.read(&text, &includes).unwrap();
        let problems: Vec<_> = output
            .issues
            .iter()
            .filter(|i| {
                i.severity != Severity::Note && !i.message.to_string().contains("plain numbers")
            })
            .collect();
        assert!(problems.is_empty(), "{variant}: {problems:?}");
        assert_eq!(output.model.iter_blocks().count(), n_blocks, "{variant}");
    }
}

#[test]
fn a_point_that_cannot_be_read_is_an_error() {
    let output = import("vertices ((0 0 0) (1 0) (1 1 0));");
    let found = errors(&output);
    assert_eq!(found.len(), 1, "{:?}", output.issues);
    assert!(found[0].contains("Point 1 is not `(x y z)`"));
}

#[test]
fn patch_groups_are_read_in_every_spelling_and_written_as_a_list() {
    let text = r#"
vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1));
boundary
(
    a { type wall; inGroups (walls heated); faces ((0 4 7 3)); }
    b { type wall; inGroups 1(walls); faces ((1 2 6 5)); }
    c { type patch; inGroups List<word> 0(); faces ((0 1 5 4)); }
);
"#;
    let first = import(text);
    let groups = |name: &str| first.model.patch(name).unwrap().groups.clone();
    assert_eq!(groups("a"), ["walls", "heated"]);
    assert_eq!(groups("b"), ["walls"]);
    assert!(groups("c").is_empty());
    let written = export(&first.model);
    assert!(
        written.contains("inGroups List<word> 2(walls heated);"),
        "{written}"
    );
    assert!(
        !written.contains("List<word> 0"),
        "an empty group list is not written"
    );
    let second = import(&written);
    assert_same_model(&first.model, &second.model);
}

#[test]
fn windows_line_endings_read_like_unix_ones_and_are_not_written_back() {
    let unix = fixture("master.blockMeshDict").replace("\r\n", "\n");
    let windows = unix.replace('\n', "\r\n");
    let (from_unix, from_windows) = (import(&unix), import(&windows));
    assert_same_model(&from_unix.model, &from_windows.model);
    assert_eq!(
        from_unix.n_comments_dropped,
        from_windows.n_comments_dropped
    );
    assert!(!export(&from_windows.model).contains('\r'));
}

#[test]
fn a_parse_error_names_its_position_once() {
    let error = match OpenFoam14.read("vertices (\n  (0 0 0)\n", &NoIncludes) {
        Err(error) => error,
        Ok(_) => panic!("an unclosed list must not import"),
    };
    let text = error.to_string();
    assert_eq!(text.matches("line ").count(), 1, "{text}");
}
