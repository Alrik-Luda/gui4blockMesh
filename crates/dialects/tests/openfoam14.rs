//! The OpenFOAM 14 writer and its pre-export checks.

use dialects::openfoam14::OpenFoam14;
use dialects::{Dialect, ExportError, ExportOptions, IssueKind, Severity};
use geometry::{GeometryEntry, GeometryShape};
use glam::DVec3;
use mesh_model::compose::{commands_to_add_closed_block, commands_to_remove_vertex};
use mesh_model::*;

const CUBE: [[f64; 3]; 8] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [1.0, 0.0, 1.0],
    [1.0, 1.0, 1.0],
    [0.0, 1.0, 1.0],
];

fn run(model: &mut BlockMeshModel, commands: Vec<ModelCommand>) {
    History::new().execute(model, "test", commands).unwrap();
}

fn cube_points(model: &mut BlockMeshModel, shift: DVec3) -> [VertexId; 8] {
    let ids: [VertexId; 8] = std::array::from_fn(|_| model.allocate_vertex_id());
    let commands = ids
        .iter()
        .zip(CUBE)
        .map(|(id, p)| ModelCommand::add_vertex(*id, Vertex::at(DVec3::from_array(p) + shift)))
        .collect();
    run(model, commands);
    ids
}

fn add_block(model: &mut BlockMeshModel, corners: [VertexId; 8]) -> BlockId {
    let block = Block {
        vertices: corners,
        cells: [4, 5, 6],
        grading: Grading::uniform(),
        zone: None,
        name: None,
    };
    let commands = commands_to_add_closed_block(model, block);
    run(model, commands);
    model.iter_blocks().last().unwrap().0
}

fn cube_model() -> (BlockMeshModel, [VertexId; 8], BlockId) {
    let mut model = BlockMeshModel::new();
    let v = cube_points(&mut model, DVec3::ZERO);
    let b = add_block(&mut model, v);
    (model, v, b)
}

fn face_of(model: &BlockMeshModel, loop_ids: &[VertexId]) -> FaceId {
    model.find_face_by_loop(loop_ids).unwrap()
}

fn write(model: &BlockMeshModel) -> dialects::ExportOutput {
    OpenFoam14.write(model, &ExportOptions::default()).unwrap()
}

fn kinds(output: &dialects::ExportOutput) -> Vec<IssueKind> {
    output.issues.iter().map(|i| i.kind).collect()
}

#[test]
fn a_single_cube_writes_a_parseable_dictionary() {
    let (model, _, _) = cube_model();
    let output = write(&model);
    let dict = foam_dict::parse(&output.text).unwrap().dict;
    assert!(dict.find_dict("FoamFile").is_some());
    assert_eq!(
        dict.find_values("vertices").unwrap()[0]
            .as_list()
            .unwrap()
            .len(),
        8
    );
    let blocks = dict.find_values("blocks").unwrap()[0].as_list().unwrap();
    assert_eq!(blocks[0].as_word(), Some("hex"));
    assert!(
        output
            .text
            .contains("hex (0 1 2 3 4 5 6 7) (4 5 6) simpleGrading (1 1 1)")
    );
    assert!(dict.find_values("boundary").is_some());
}

#[test]
fn unassigned_outer_faces_are_reported_as_a_warning_without_a_default_patch() {
    let (model, _, _) = cube_model();
    let output = write(&model);
    let issue = output
        .issues
        .iter()
        .find(|i| i.kind == IssueKind::UnassignedFaces)
        .unwrap();
    assert_eq!(issue.severity, Severity::Warning);
    assert!(issue.message.to_string().starts_with("6 outer face"));
}

#[test]
fn a_default_patch_downgrades_the_unassigned_warning_to_a_note() {
    let (mut model, _, _) = cube_model();
    let mut settings = model.settings().clone();
    settings.default_patch = Some(DefaultPatch {
        name: "walls".into(),
        patch_type: PatchType::Wall,
    });
    run(&mut model, vec![ModelCommand::set_settings(settings)]);
    let output = write(&model);
    let issue = output
        .issues
        .iter()
        .find(|i| i.kind == IssueKind::UnassignedFaces)
        .unwrap();
    assert_eq!(issue.severity, Severity::Note);
    assert!(output.text.contains("defaultPatch"));
    let dict = foam_dict::parse(&output.text).unwrap().dict;
    assert_eq!(
        dict.find_dict("defaultPatch")
            .unwrap()
            .find_values("name")
            .unwrap()[0]
            .as_word(),
        Some("walls")
    );
}

#[test]
fn model_metres_are_divided_by_the_chosen_export_unit() {
    let mut model = BlockMeshModel::new();
    let ids: [VertexId; 8] = std::array::from_fn(|_| model.allocate_vertex_id());
    let commands = ids
        .iter()
        .zip(CUBE)
        .map(|(id, p)| ModelCommand::add_vertex(*id, Vertex::at(DVec3::from_array(p) * 0.3)))
        .collect();
    run(&mut model, commands);
    add_block(&mut model, ids);
    let options = ExportOptions {
        scaling: Some(Scaling::Units("mm".into())),
        ..ExportOptions::default()
    };
    let output = OpenFoam14.write(&model, &options).unwrap();
    assert!(output.text.contains("units [mm];"));
    assert!(output.text.contains("(300 300 300)"));
    let other = ExportOptions {
        scaling: Some(Scaling::ConvertToMeters(0.001)),
        ..ExportOptions::default()
    };
    let text = OpenFoam14.write(&model, &other).unwrap().text;
    assert!(text.contains("convertToMeters 0.001;"));
    assert!(!text.contains("units"));
}

#[test]
fn bad_scaling_is_an_error_not_a_file() {
    let (model, _, _) = cube_model();
    for scaling in [Scaling::Units("parsec".into()), Scaling::Scale(0.0)] {
        let options = ExportOptions {
            scaling: Some(scaling),
            ..ExportOptions::default()
        };
        assert!(OpenFoam14.write(&model, &options).is_err());
        assert!(OpenFoam14.check(&model, &options).is_err());
    }
}

#[test]
fn curved_lines_are_written_as_edges_and_straight_ones_are_not() {
    let (mut model, v, _) = cube_model();
    let arc = model.find_line_between(v[0], v[1]).unwrap();
    let spline = model.find_line_between(v[1], v[2]).unwrap();
    let angled = model.find_line_between(v[2], v[3]).unwrap();
    let projected = model.find_line_between(v[4], v[5]).unwrap();
    let make = |model: &BlockMeshModel, id: LineId, shape: LineShape| {
        let mut line = model.line(id).unwrap().clone();
        line.shape = shape;
        ModelCommand::set_line(id, line)
    };
    let commands = vec![
        make(
            &model,
            arc,
            LineShape::ArcThroughPoint(DVec3::new(0.5, -0.1, 0.0)),
        ),
        make(
            &model,
            spline,
            LineShape::Spline(vec![DVec3::new(1.1, 0.3, 0.0), DVec3::new(1.1, 0.6, 0.0)]),
        ),
        make(
            &model,
            angled,
            LineShape::ArcAngleAxis {
                angle_deg: 30.0,
                axis: DVec3::Z,
            },
        ),
        make(&model, projected, LineShape::Project(vec!["ball".into()])),
    ];
    run(&mut model, commands);
    let mut settings = model.settings().clone();
    settings.geometry.push(GeometryEntry {
        name: "ball".into(),
        shape: GeometryShape::Sphere {
            centre: DVec3::new(0.5, 0.5, 3.0),
            radius: 1.0,
        },
    });
    run(&mut model, vec![ModelCommand::set_settings(settings)]);

    let output = write(&model);
    let text = &output.text;
    assert!(text.contains("arc 0 1 (0.5 -0.1 0)"));
    assert!(text.contains("spline 1 2 ((1.1 0.3 0) (1.1 0.6 0))"));
    assert!(text.contains("arc 2 3 30 (0 0 1)"));
    assert!(text.contains("project 5 4 (ball)"), "{text}");
    assert_eq!(
        text.matches("\n    arc ").count()
            + text.matches("\n    spline ").count()
            + text.matches("\n    project ").count(),
        4
    );
    assert!(text.contains("type    sphere;"));
    assert!(!kinds(&output).contains(&IssueKind::UnknownGeometry));
    foam_dict::parse(text).unwrap();
}

#[test]
fn projection_to_an_undefined_geometry_is_an_error_issue_but_still_written() {
    let (mut model, v, _) = cube_model();
    let mut vertex = model.vertex(v[0]).unwrap().clone();
    vertex.projection_geometry = vec!["missing".into()];
    run(&mut model, vec![ModelCommand::set_vertex(v[0], vertex)]);
    let output = write(&model);
    assert!(output.text.contains("project (0 0 0) (missing)"));
    let issue = output
        .issues
        .iter()
        .find(|i| i.kind == IssueKind::UnknownGeometry)
        .unwrap();
    assert_eq!(issue.severity, Severity::Error);
}

#[test]
fn projected_and_swept_faces_are_written_only_when_a_block_uses_them() {
    let (mut model, v, _) = cube_model();
    let top = face_of(&model, &[v[4], v[5], v[6], v[7]]);
    let mut face = model.face(top).unwrap().clone();
    face.kind = FaceKind::Project("ball".into());
    run(&mut model, vec![ModelCommand::set_face(top, face)]);
    let loose = cube_points(&mut model, DVec3::new(5.0, 0.0, 0.0));
    let commands = mesh_model::compose::commands_to_add_closed_face(
        &mut model,
        &[loose[0], loose[1], loose[2], loose[3]],
        FaceKind::Sweep(1.0),
    );
    run(&mut model, commands);

    let output = write(&model);
    assert!(output.text.contains("project (4 5 6 7) ball"));
    assert!(!output.text.contains("sweep"));
    assert!(kinds(&output).contains(&IssueKind::FaceNotUsedByBlock));
}

#[test]
fn patches_are_written_with_types_neighbours_and_vertex_labels() {
    let (mut model, v, _) = cube_model();
    let left = face_of(&model, &[v[0], v[4], v[7], v[3]]);
    let right = face_of(&model, &[v[1], v[2], v[6], v[5]]);
    let patches = vec![
        Patch {
            name: "left".into(),
            patch_type: PatchType::Cyclic {
                neighbour_patch: "right".into(),
                transform: CoupleTransform::Automatic,
            },
            faces: vec![left],
            groups: Vec::new(),
        },
        Patch {
            name: "right".into(),
            patch_type: PatchType::Cyclic {
                neighbour_patch: "left".into(),
                transform: CoupleTransform::Automatic,
            },
            faces: vec![right],
            groups: Vec::new(),
        },
    ];
    run(
        &mut model,
        patches.into_iter().map(ModelCommand::add_patch).collect(),
    );
    let output = write(&model);
    let dict = foam_dict::parse(&output.text).unwrap().dict;
    assert!(output.text.contains("neighbourPatch right;"));
    assert!(output.text.contains("(0 4 7 3)"));
    assert!(dict.find_values("boundary").is_some());
    let unassigned = output
        .issues
        .iter()
        .find(|i| i.kind == IssueKind::UnassignedFaces)
        .unwrap();
    assert!(unassigned.message.to_string().starts_with("4 outer face"));
    assert!(!kinds(&output).contains(&IssueKind::CyclicNeighbourMissing));
}

#[test]
fn a_cyclic_patch_without_neighbour_and_a_bad_merge_pair_are_errors() {
    let (mut model, v, _) = cube_model();
    let left = face_of(&model, &[v[0], v[4], v[7], v[3]]);
    run(
        &mut model,
        vec![ModelCommand::add_patch(Patch {
            name: "left".into(),
            patch_type: PatchType::Cyclic {
                neighbour_patch: "right".into(),
                transform: CoupleTransform::Automatic,
            },
            faces: vec![left],
            groups: Vec::new(),
        })],
    );
    let mut settings = model.settings().clone();
    settings.merge_patch_pairs = vec![("left".into(), "ghost".into())];
    run(&mut model, vec![ModelCommand::set_settings(settings)]);
    let found = kinds(&write(&model));
    assert!(found.contains(&IssueKind::CyclicNeighbourMissing));
    assert!(found.contains(&IssueKind::MergePairUnknownPatch));
}

#[test]
fn internal_faces_and_double_membership_are_warned_about() {
    let mut model = BlockMeshModel::new();
    let a = cube_points(&mut model, DVec3::ZERO);
    let mut b = cube_points(&mut model, DVec3::new(1.0, 0.0, 0.0));
    b[0] = a[1];
    b[3] = a[2];
    b[4] = a[5];
    b[7] = a[6];
    // Remove the duplicate points that were replaced so only shared points remain.
    add_block(&mut model, a);
    add_block(&mut model, b);
    let shared = face_of(&model, &[a[1], a[2], a[6], a[5]]);
    let outer = face_of(&model, &[a[0], a[4], a[7], a[3]]);
    let patches = vec![
        Patch {
            name: "p1".into(),
            patch_type: PatchType::Patch,
            faces: vec![shared, outer],
            groups: Vec::new(),
        },
        Patch {
            name: "p2".into(),
            patch_type: PatchType::Patch,
            faces: vec![outer],
            groups: Vec::new(),
        },
    ];
    run(
        &mut model,
        patches.into_iter().map(ModelCommand::add_patch).collect(),
    );
    let issues = write(&model).issues;
    for kind in [IssueKind::InternalFaceInPatch, IssueKind::FaceInTwoPatches] {
        let issue = issues.iter().find(|i| i.kind == kind);
        // Both make blockMesh stop ("an internal face or already belongs to some other patch").
        assert_eq!(issue.map(|i| i.severity), Some(Severity::Error), "{kind:?}");
    }
}

#[test]
fn a_block_that_lost_a_point_is_left_out_and_with_no_other_block_nothing_is_written() {
    let (mut model, v, _) = cube_model();
    let commands = commands_to_remove_vertex(&model, v[0]);
    run(&mut model, commands);
    let issues = OpenFoam14.check(&model, &ExportOptions::default()).unwrap();
    let found: Vec<_> = issues.iter().map(|i| i.kind).collect();
    assert!(found.contains(&IssueKind::BlockNotWritable));
    assert!(found.contains(&IssueKind::NoBlocks));
    assert!(found.contains(&IssueKind::BrokenFace));
    assert_eq!(
        OpenFoam14
            .write(&model, &ExportOptions::default())
            .unwrap_err(),
        ExportError::NoBlocks
    );
}

#[test]
fn a_block_missing_only_a_line_is_still_written_with_a_warning() {
    let (mut model, v, _) = cube_model();
    let line = model.find_line_between(v[0], v[1]).unwrap();
    run(&mut model, vec![ModelCommand::RemoveLine { id: line }]);
    let output = write(&model);
    assert!(output.text.contains("hex (0 1 2 3 4 5 6 7)"));
    assert!(kinds(&output).contains(&IssueKind::BrokenBlock));
}

#[test]
fn point_names_block_names_and_zones_are_written_and_bad_ones_fall_back() {
    let (mut model, v, b) = cube_model();
    let mut first = model.vertex(v[0]).unwrap().clone();
    first.name = Some("origin".into());
    let mut second = model.vertex(v[1]).unwrap().clone();
    second.name = Some("origin".into());
    let mut third = model.vertex(v[2]).unwrap().clone();
    third.name = Some("12".into());
    let mut block = model.block(b).unwrap().clone();
    block.name = Some("main".into());
    block.zone = Some("fluid".into());
    run(
        &mut model,
        vec![
            ModelCommand::set_vertex(v[0], first),
            ModelCommand::set_vertex(v[1], second),
            ModelCommand::set_vertex(v[2], third),
            ModelCommand::set_block(b, block),
        ],
    );
    let output = write(&model);
    assert!(output.text.contains("name origin (0 0 0)"));
    assert!(
        output
            .text
            .contains("name main hex (origin 1 2 3 4 5 6 7) fluid (4 5 6)")
    );
    let n_invalid = output
        .issues
        .iter()
        .filter(|i| i.kind == IssueKind::InvalidName)
        .count();
    assert_eq!(n_invalid, 2);
    foam_dict::parse(&output.text).unwrap();
}

#[test]
fn grading_variants_are_written_in_blockmesh_syntax() {
    let (mut model, _, b) = cube_model();
    let mut block = model.block(b).unwrap().clone();
    block.grading = Grading::Simple([
        GradingEntry::Single(2.0),
        GradingEntry::Multi(vec![
            GradingSegment {
                fraction: 0.2,
                cells: 0.3,
                expansion: 4.0,
            },
            GradingSegment {
                fraction: 0.8,
                cells: 0.7,
                expansion: 1.0,
            },
        ]),
        GradingEntry::Single(1.0),
    ]);
    run(&mut model, vec![ModelCommand::set_block(b, block.clone())]);
    assert!(
        write(&model)
            .text
            .contains("simpleGrading (2 ((0.2 0.3 4) (0.8 0.7 1)) 1)")
    );
    block.grading = Grading::Edge(Box::new(std::array::from_fn(|_| GradingEntry::Single(3.0))));
    run(&mut model, vec![ModelCommand::set_block(b, block)]);
    assert!(
        write(&model)
            .text
            .contains("edgeGrading (3 3 3 3 3 3 3 3 3 3 3 3)")
    );
}

#[test]
fn external_geometry_in_other_units_is_flagged_and_written_verbatim() {
    let (mut model, _, _) = cube_model();
    let mut settings = model.settings().clone();
    settings.geometry.push(GeometryEntry {
        name: "cone".into(),
        shape: GeometryShape::External {
            type_name: "triSurface".into(),
            entries: vec![("file".into(), "\"cone.stl\"".into())],
            authored_scale: 0.001,
            sub_dicts: Vec::new(),
        },
    });
    run(&mut model, vec![ModelCommand::set_settings(settings)]);
    let output = write(&model);
    assert!(output.text.contains("file    \"cone.stl\";"));
    assert!(kinds(&output).contains(&IssueKind::ExternalGeometryUnits));
    let mm = ExportOptions {
        scaling: Some(Scaling::Units("mm".into())),
        ..ExportOptions::default()
    };
    let output = OpenFoam14.write(&model, &mm).unwrap();
    assert!(!kinds(&output).contains(&IssueKind::ExternalGeometryUnits));
}

#[test]
fn writing_twice_gives_identical_text_and_reparsing_is_stable() {
    let (model, _, _) = cube_model();
    let first = write(&model).text;
    assert_eq!(first, write(&model).text);
    let reparsed = foam_dict::parse(&first).unwrap().dict;
    let rewritten = foam_dict::write(&reparsed);
    assert_eq!(foam_dict::parse(&rewritten).unwrap().dict, reparsed);
}

#[test]
fn collapsed_triangular_faces_keep_the_collapse_the_block_lists() {
    let mut model = BlockMeshModel::new();
    let v = cube_points(&mut model, DVec3::ZERO);
    let prism = [v[0], v[1], v[2], v[3], v[4], v[5], v[5], v[4]];
    add_block(&mut model, prism);
    let triangle = face_of(&model, &[v[0], v[4], v[3]]);
    let mut face = model.face(triangle).unwrap().clone();
    face.kind = FaceKind::Sweep(1.0);
    let patch = Patch {
        name: "ends".into(),
        patch_type: PatchType::Empty,
        faces: vec![triangle],
        groups: Vec::new(),
    };
    run(
        &mut model,
        vec![
            ModelCommand::set_face(triangle, face),
            ModelCommand::add_patch(patch),
        ],
    );
    let output = write(&model);
    // Block face x- lists its corners as 0 4 7 3 and corner 7 equals 4: it is written `0 4 4 3`.
    assert!(output.text.contains("sweep (0 4 4 3) 1"), "{}", output.text);
    assert!(
        output.text.contains("            (0 4 4 3)"),
        "{}",
        output.text
    );
    assert!(!kinds(&output).contains(&IssueKind::DiagonalCollapse));
    foam_dict::parse(&output.text).unwrap();
}

/// Two unit cubes side by side in x, sharing the face at x = 1 (points 1 2 6 5).
const TWO_BLOCKS_VERTICES: &str = "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1) (2 0 0) (2 1 0) (2 0 1) (2 1 1));";

fn shared_edge_issues(blocks: &str) -> Vec<String> {
    let text = format!("{TWO_BLOCKS_VERTICES}\nblocks ({blocks});");
    let imported = OpenFoam14.read(&text, &foam_dict::NoIncludes).unwrap();
    OpenFoam14
        .check(&imported.model, &ExportOptions::default())
        .unwrap()
        .into_iter()
        .filter(|i| i.kind == IssueKind::SharedEdgeMismatch)
        .map(|i| i.message.to_string())
        .collect()
}

#[test]
fn neighbours_must_agree_on_the_cell_counts_of_their_shared_face() {
    let consistent = shared_edge_issues(
        "hex (0 1 2 3 4 5 6 7) (4 5 6) simpleGrading (1 1 1) hex (1 8 9 2 5 10 11 6) (9 5 6) simpleGrading (1 1 1)",
    );
    assert!(
        consistent.is_empty(),
        "the count across the face is free: {consistent:?}"
    );
    let mismatched = shared_edge_issues(
        "hex (0 1 2 3 4 5 6 7) (4 5 6) simpleGrading (1 1 1) hex (1 8 9 2 5 10 11 6) (4 7 6) simpleGrading (1 1 1)",
    );
    assert_eq!(
        mismatched.len(),
        2,
        "both y edges of the shared face: {mismatched:?}"
    );
    assert!(mismatched[0].contains("5 and 7 cells"));
}

#[test]
fn neighbours_must_agree_on_grading_seen_in_the_same_direction() {
    let same = shared_edge_issues(
        "hex (0 1 2 3 4 5 6 7) (4 5 6) simpleGrading (1 3 1) hex (1 8 9 2 5 10 11 6) (4 5 6) simpleGrading (2 3 1)",
    );
    assert!(same.is_empty(), "{same:?}");
    // The second block runs its y direction downwards (from 2 to 1), so ratio 3 becomes 1/3.
    let flipped_ok = shared_edge_issues(
        "hex (0 1 2 3 4 5 6 7) (4 5 6) simpleGrading (1 3 1) hex (2 9 8 1 6 11 10 5) (4 5 6) simpleGrading (1 0.333333333333333333 1)",
    );
    assert!(flipped_ok.is_empty(), "{flipped_ok:?}");
    let flipped_wrong = shared_edge_issues(
        "hex (0 1 2 3 4 5 6 7) (4 5 6) simpleGrading (1 3 1) hex (2 9 8 1 6 11 10 5) (4 5 6) simpleGrading (1 3 1)",
    );
    assert_eq!(flipped_wrong.len(), 2, "{flipped_wrong:?}");
    assert!(flipped_wrong[0].contains("different grading"));
}

#[test]
fn the_master_fixture_has_consistent_shared_edges_and_the_old_bug_is_caught() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/blockMeshDict/master.blockMeshDict"
    );
    let master = std::fs::read_to_string(path).unwrap();
    let imported = OpenFoam14.read(&master, &foam_dict::NoIncludes).unwrap();
    let issues = OpenFoam14
        .check(&imported.model, &ExportOptions::default())
        .unwrap();
    assert!(
        !issues
            .iter()
            .any(|i| i.kind == IssueKind::SharedEdgeMismatch),
        "{issues:?}"
    );

    let old = master.replace(
        "edgeGrading (1 1 2 2  1 1 1 1  1 1 1 1)",
        "edgeGrading (1 1 2 2  1 2 1 2  1 1 1 1)",
    );
    assert_ne!(old, master);
    let imported = OpenFoam14.read(&old, &foam_dict::NoIncludes).unwrap();
    let issues = OpenFoam14
        .check(&imported.model, &ExportOptions::default())
        .unwrap();
    let found: Vec<_> = issues
        .iter()
        .filter(|i| i.kind == IssueKind::SharedEdgeMismatch)
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].message.to_string().contains("points 12 and 13"),
        "{}",
        found[0].message
    );
}

/// Imports a small dictionary and returns its findings of one kind.
fn issues_of(text: &str, kind: IssueKind) -> Vec<dialects::Issue> {
    let imported = OpenFoam14.read(text, &foam_dict::NoIncludes).unwrap();
    OpenFoam14
        .check(&imported.model, &ExportOptions::default())
        .unwrap()
        .into_iter()
        .filter(|i| i.kind == kind)
        .collect()
}

const CUBE_POINTS: &str =
    "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));";

#[test]
fn a_left_handed_block_is_reported_as_inside_out() {
    let text =
        format!("{CUBE_POINTS} blocks (hex (4 5 6 7 0 1 2 3) (2 2 2) simpleGrading (1 1 1));");
    let found = issues_of(&text, IssueKind::InsideOutBlock);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity, Severity::Error);
    let right =
        format!("{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));");
    assert!(issues_of(&right, IssueKind::InsideOutBlock).is_empty());
}

#[test]
fn curves_and_projected_faces_of_no_block_are_kept_as_comments() {
    let text = "geometry { ball { type sphere; centre (0 0 0); radius 3; } }
         vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)
                   (2 0 0) (3 0 0) (3 1 0) (2 1 0));
         blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));
         edges (arc 1 0 (0.5 -0.2 0) arc 1 8 (1.5 0.2 0) spline 9 8 ((2.7 -0.1 0) (2.3 -0.2 0))
                project 2 11 (ball));
         faces (project (8 9 10 11) ball); boundary ();";
    let read = |text: &str| OpenFoam14.read(text, &foam_dict::NoIncludes).unwrap();
    let options = ExportOptions {
        keeps_loose_geometry: true,
        ..ExportOptions::default()
    };
    let model = read(text).model;
    let kept = OpenFoam14.write(&model, &options).unwrap();
    // OpenFOAM 14 stops at "Curved edge #1 (1 8) does not correspond to a block edge".
    let edges = kept.text.split("edges\n(").nth(1).unwrap();
    let edges = edges.split(");\n\n").next().unwrap();
    assert_eq!(edges.trim(), "arc 1 0 (0.5 -0.2 0)");
    for line in [
        "loose-edge arc 1 8 (1.5 0.2 0)",
        "loose-edge spline 9 8 ((2.7 -0.1 0) (2.3 -0.2 0))",
        "loose-edge project 2 11 (ball)",
        "loose-face project (8 9 10 11) ball",
    ] {
        assert!(kept.text.contains(line), "{line}: {}", kept.text);
    }
    assert_eq!((kept.n_loose_edges, kept.n_loose_faces), (3, 1));
    assert!(kept.issues.iter().all(|i| i.severity != Severity::Error));
    let back = read(&kept.text);
    assert_eq!(back.n_comments_dropped, 0);
    let again = OpenFoam14.write(&back.model, &options).unwrap();
    assert_eq!(again.text, kept.text, "a second round trip changes nothing");
    let clean = write(&model).text;
    assert!(!clean.contains("1.5 0.2 0"), "left out without comments");
}

#[test]
fn a_block_blockmesh_stops_at_is_an_error_and_less_twisted_ones_a_warning_or_a_note() {
    let with_last_corner = |at: &str| {
        format!("vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) ({at}));")
    };
    let twisted_points = with_last_corner("0.5 -2 1");
    let blocks = "blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));";
    let found = issues_of(
        &format!("{twisted_points} {blocks}"),
        IssueKind::TwistedBlock,
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].severity, Severity::Error, "a face points inwards");
    let slightly = with_last_corner("0.9 0.1 1");
    let found = issues_of(&format!("{slightly} {blocks}"), IssueKind::TwistedBlock);
    assert_eq!(found[0].severity, Severity::Warning, "{found:?}");
    let relaxed = issues_of(
        &format!("checkBlockFaceOrientation no; {twisted_points} {blocks}"),
        IssueKind::TwistedBlock,
    );
    assert_eq!(relaxed[0].severity, Severity::Note);
}

#[test]
fn duplicate_and_unused_points_are_reported() {
    let text = "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1) (2 0 0) (2 1 0) (2 0 1) (2 1 1) (1 0 0) (9 9 9)); blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1) hex (12 8 9 2 5 10 11 6) (2 2 2) simpleGrading (1 1 1));";
    let duplicates = issues_of(text, IssueKind::DuplicatePoint);
    assert_eq!(duplicates.len(), 1, "{duplicates:?}");
    assert!(
        duplicates[0]
            .message
            .to_string()
            .contains("Points 1 and 12")
    );
    let unused = issues_of(text, IssueKind::UnusedPoint);
    assert_eq!(unused.len(), 1);
    assert!(unused[0].message.to_string().contains("Point 13"));
}

#[test]
fn coincident_points_on_merge_patch_pairs_are_deliberate() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/blockMeshDict/master.blockMeshDict"
    );
    let master = std::fs::read_to_string(path).unwrap();
    assert!(issues_of(&master, IssueKind::DuplicatePoint).is_empty());
    for kind in [
        IssueKind::InsideOutBlock,
        IssueKind::TwistedBlock,
        IssueKind::SweepFraction,
        IssueKind::TwoDimensionalCells,
    ] {
        assert!(issues_of(&master, kind).is_empty(), "{kind:?}");
    }
}

#[test]
fn sweep_fractions_outside_zero_to_one_are_errors() {
    let text = format!(
        "{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1)); faces (sweep (0 1 5 4) 1.5);"
    );
    let found = issues_of(&text, IssueKind::SweepFraction);
    assert_eq!(found.len(), 1);
    assert!(found[0].message.to_string().contains("1.5"));
}

#[test]
fn more_points_than_openfoam_can_number_are_an_error() {
    let with = |cells: &str| {
        format!("{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) ({cells}) simpleGrading (2 2 2));")
    };
    let found = issues_of(&with("5 2147483648 10"), IssueKind::TooManyCells);
    assert_eq!(found.len(), 1);
    assert!(issues_of(&with("1000 1000 1000"), IssueKind::TooManyCells).is_empty());
}

#[test]
fn a_block_between_empty_faces_needs_one_cell_across_them() {
    let boundary = "boundary ( frontAndBack { type empty; faces ((0 3 2 1) (4 5 6 7)); } );";
    let three = format!(
        "{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (2 2 3) simpleGrading (1 1 1)); {boundary}"
    );
    let found = issues_of(&three, IssueKind::TwoDimensionalCells);
    assert_eq!(found.len(), 1);
    assert!(found[0].message.to_string().contains("3 cells"));
    let one = format!(
        "{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (2 2 1) simpleGrading (1 1 1)); {boundary}"
    );
    assert!(issues_of(&one, IssueKind::TwoDimensionalCells).is_empty());
}

#[test]
fn coincident_points_on_patch_faces_are_only_a_note() {
    // Two blocks touching at x = 1 without sharing points, each side in its own patch: the
    // two sides of a non-conformal interface.
    let text = "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1) (1 0 0) (2 0 0) (2 1 0) (1 1 0) (1 0 1) (2 0 1) (2 1 1) (1 1 1)); blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1) hex (8 9 10 11 12 13 14 15) (2 2 2) simpleGrading (1 1 1)); boundary (sideA { type wall; faces ((1 2 6 5)); } sideB { type wall; faces ((8 12 15 11)); });";
    let duplicates = issues_of(text, IssueKind::DuplicatePoint);
    assert_eq!(duplicates.len(), 4, "{duplicates:?}");
    assert!(
        duplicates.iter().all(|d| d.severity == Severity::Note),
        "{duplicates:?}"
    );
}

#[test]
fn loose_edges_and_faces_are_kept_as_marked_comments_and_read_back() {
    let (mut model, corners, _) = cube_model();
    let far = cube_points(&mut model, DVec3::new(5.0, 0.0, 0.0));
    let edge_id = model.allocate_line_id();
    run(
        &mut model,
        vec![ModelCommand::add_line(
            edge_id,
            Line {
                start: corners[0],
                end: corners[6],
                shape: LineShape::Straight,
            },
        )],
    );
    let loose_face = vec![far[0], far[1], far[2], far[3]];
    let commands =
        mesh_model::compose::commands_to_add_closed_face(&mut model, &loose_face, FaceKind::Plain);
    run(&mut model, commands);

    let dropped = write(&model);
    assert_eq!((dropped.n_loose_edges, dropped.n_loose_faces), (1, 1));
    assert!(!dropped.text.contains("loose-edge"));

    let kept = OpenFoam14
        .write(
            &model,
            &ExportOptions {
                keeps_loose_geometry: true,
                ..ExportOptions::default()
            },
        )
        .unwrap();
    assert!(
        kept.text.contains("// gui4blockMesh loose-edge (0 6)"),
        "{}",
        kept.text
    );
    assert!(
        kept.text
            .contains("// gui4blockMesh loose-face (8 9 10 11)")
    );
    assert!(
        !kept.text.contains("loose-edge (8 9)"),
        "the face's sides come back with the face"
    );

    let read = OpenFoam14.read(&kept.text, &foam_dict::NoIncludes).unwrap();
    assert_eq!(
        read.n_comments_dropped, 0,
        "the markers are read, not dropped"
    );
    let model_back = &read.model;
    let id = |i: usize| model_back.iter_vertices().nth(i).unwrap().0;
    assert!(model_back.find_line_between(id(0), id(6)).is_some());
    assert!(
        model_back
            .find_face_by_loop(&[id(8), id(9), id(10), id(11)])
            .is_some()
    );
    assert!(read.issues.iter().any(|i| {
        i.message
            .to_string()
            .starts_with("1 loose edge and 1 loose face")
    }));
    let again = OpenFoam14
        .write(
            model_back,
            &ExportOptions {
                keeps_loose_geometry: true,
                ..ExportOptions::default()
            },
        )
        .unwrap();
    assert_eq!(again.text, kept.text, "a second round trip changes nothing");
}

#[test]
fn a_ratio_that_is_not_positive_is_an_error() {
    let text =
        format!("{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 -2 1));");
    let found = issues_of(&text, IssueKind::InvalidGrading);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].severity, Severity::Error);
    assert!(found[0].message.to_string().contains("-2"));
    let fine =
        format!("{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 0.5 1));");
    assert!(issues_of(&fine, IssueKind::InvalidGrading).is_empty());
}

#[test]
fn cells_growing_by_more_than_one_and_a_half_from_one_to_the_next_get_a_note() {
    // 5 cells with a ratio of 16 grow by 2 per cell; 9 cells by 16^(1/8) ≈ 1.41.
    let steep =
        format!("{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (5 2 2) simpleGrading (16 1 1));");
    let found = issues_of(&steep, IssueKind::SteepGrading);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].severity, Severity::Note);
    assert!(
        found[0].message.to_string().contains("x1")
            && found[0].message.to_string().contains("a factor of 2;")
    );
    let gentle =
        format!("{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (9 2 2) simpleGrading (16 1 1));");
    assert!(issues_of(&gentle, IssueKind::SteepGrading).is_empty());
}

#[test]
fn cells_jumping_in_size_across_a_shared_face_get_a_warning() {
    let jump_of = |blocks: &str| {
        let text = format!("{TWO_BLOCKS_VERTICES}\nblocks ({blocks});");
        issues_of(&text, IssueKind::CellSizeJump)
    };
    let found = jump_of(
        "hex (0 1 2 3 4 5 6 7) (8 2 2) simpleGrading (1 1 1) hex (1 8 9 2 5 10 11 6) (2 2 2) simpleGrading (1 1 1)",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].severity, Severity::Warning);
    assert!(
        found[0].message.to_string().contains("a factor of 4 "),
        "{}",
        found[0].message
    );
    assert!(found[0].message.to_string().contains("from block"));
    // Graded toward the shared face, the second block starts with cells of the first's size.
    let graded = jump_of(
        "hex (0 1 2 3 4 5 6 7) (8 2 2) simpleGrading (1 1 1) hex (1 8 9 2 5 10 11 6) (4 2 2) simpleGrading (4 1 1)",
    );
    assert!(graded.is_empty(), "{graded:?}");
}

#[test]
fn the_master_fixture_has_no_grading_errors() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/blockMeshDict/master.blockMeshDict"
    );
    let master = std::fs::read_to_string(path).unwrap();
    assert!(issues_of(&master, IssueKind::InvalidGrading).is_empty());
}

#[test]
fn a_grading_segment_left_without_cells_is_an_error() {
    let thirds = "((1 1 1) (1 1 1) (1 1 1))";
    let two = format!(
        "{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading ({thirds} 1 1));"
    );
    let found = issues_of(&two, IssueKind::InvalidGrading);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].message.to_string().contains("x1"),
        "{}",
        found[0].message
    );
    let three = format!(
        "{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (3 2 2) simpleGrading ({thirds} 1 1));"
    );
    assert!(issues_of(&three, IssueKind::InvalidGrading).is_empty());
}

#[test]
fn the_export_keeps_as_many_significant_digits_as_asked() {
    let text =
        format!("{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));");
    let mut model = OpenFoam14
        .read(&text, &foam_dict::NoIncludes)
        .unwrap()
        .model;
    let id = model.iter_vertices().nth(1).unwrap().0;
    let mut vertex = model.vertex(id).unwrap().clone();
    vertex.world_position.x = 1.0 + 1.234_567_891_234e-7;
    ModelCommand::set_vertex(id, vertex)
        .apply(&mut model)
        .unwrap();
    let written = |digits| {
        let options = ExportOptions {
            significant_digits: digits,
            ..ExportOptions::default()
        };
        OpenFoam14.write(&model, &options).unwrap().text
    };
    assert!(
        written(None).contains("1.00000012346"),
        "12 digits by default"
    );
    assert!(
        written(Some(6)).contains("(1 0 0)"),
        "6 digits round it away"
    );
    assert!(written(Some(17)).contains("1.0000001234567"));
    assert!(
        written(None).contains("1.00000012346"),
        "and the default is back"
    );
}

#[test]
fn edge_shapes_blockmesh_cannot_build_are_errors_and_doubtful_ones_warnings() {
    let shapes = [
        (
            LineShape::ArcThroughPoint(DVec3::new(0.5, 0.0, 0.0)),
            Severity::Error,
        ),
        (
            LineShape::ArcAngleAxis {
                angle_deg: -90.0,
                axis: DVec3::Z,
            },
            Severity::Error,
        ),
        (
            LineShape::ArcAngleAxis {
                angle_deg: 90.0,
                axis: DVec3::X,
            },
            Severity::Warning,
        ),
        (
            LineShape::Spline(vec![DVec3::new(0.8, 0.0, 0.0), DVec3::new(0.2, 0.01, 0.0)]),
            Severity::Warning,
        ),
    ];
    for (shape, severity) in shapes {
        let (mut model, v, _) = cube_model();
        let id = model.find_line_between(v[0], v[1]).unwrap();
        let mut line = model.line(id).unwrap().clone();
        let reversed = line.start != v[0];
        line.shape = if reversed {
            match shape.clone() {
                LineShape::ArcAngleAxis { angle_deg, axis } => LineShape::ArcAngleAxis {
                    angle_deg,
                    axis: -axis,
                },
                LineShape::Spline(p) => LineShape::Spline(p.into_iter().rev().collect()),
                other => other,
            }
        } else {
            shape.clone()
        };
        run(&mut model, vec![ModelCommand::set_line(id, line)]);
        let output = write(&model);
        assert!(
            output
                .issues
                .iter()
                .any(|i| i.kind == IssueKind::EdgeShape && i.severity == severity),
            "{shape:?}: {:?}",
            output.issues
        );
    }
}

#[test]
fn a_geometry_sub_dictionary_is_kept_written_back_and_used_for_the_plane() {
    let text = "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1));
geometry
{
    floor
    {
        type plane;
        planeType pointAndNormal;
        pointAndNormalDict
        {
            point (0 0 0.5);
            normal (0 0 1);
        }
    }
}";
    let read = OpenFoam14.read(text, &foam_dict::NoIncludes).unwrap();
    let entry = read.model.settings().geometry[0].clone();
    let GeometryShape::External { sub_dicts, .. } = &entry.shape else {
        panic!("a plane is kept as written");
    };
    assert_eq!(sub_dicts[0].0, "pointAndNormalDict");
    match dialects::openfoam14::surface_spec(&entry) {
        Ok(geometry::SurfaceSpec::Shape(geometry::Surface::Plane { point, normal })) => {
            assert!((point.z - 0.5).abs() < 1e-12, "{point}");
            assert_eq!(normal.normalize(), DVec3::Z);
        }
        other => panic!("the plane is shown now: {other:?}"),
    }
    let written = OpenFoam14
        .write(&read.model, &ExportOptions::default())
        .unwrap();
    assert!(
        written
            .text
            .contains("pointAndNormalDict\n        {\n            point    (0 0 0.5);"),
        "{}",
        written.text
    );
    let again = OpenFoam14
        .read(&written.text, &foam_dict::NoIncludes)
        .unwrap();
    assert_eq!(
        again.model.settings().geometry,
        read.model.settings().geometry
    );
}

#[test]
fn rounding_left_over_by_turns_and_mirrors_is_not_written() {
    let mut model = BlockMeshModel::new();
    // A cube whose zeros are tiny leftovers, as a rotation leaves them.
    let ids = cube_points(&mut model, DVec3::new(-2.87e-15, 6.1e-17, -1.0e-16));
    add_block(&mut model, ids);
    let text = write(&model).text;
    let vertices = text
        .split("vertices")
        .nth(1)
        .and_then(|rest| rest.split(");").next())
        .expect("a vertices list");
    assert!(
        !vertices.contains('e') && !vertices.contains("0.0000000"),
        "no rounding dust in:\n{vertices}"
    );
    assert!(vertices.contains("(0 0 0)"), "{vertices}");
}

#[test]
fn a_symmetry_plane_over_two_planes_is_an_error() {
    let with_faces = |faces: &str| {
        let text = format!(
            "{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));
             boundary (sides {{ type symmetryPlane; faces ({faces}); }});"
        );
        issues_of(&text, IssueKind::SymmetryPlaneNotPlanar)
    };
    let found = with_faces("(0 4 7 3) (1 2 6 5)");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].severity, Severity::Error);
    assert!(with_faces("(0 4 7 3)").is_empty());
}

#[test]
fn a_second_curved_edge_between_the_same_points_is_reported_and_left_out() {
    let text = format!(
        "{CUBE_POINTS} edges (arc 0 1 (0.5 -0.2 0) arc 0 1 (0.5 0.2 0));
         blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));"
    );
    let imported = OpenFoam14.read(&text, &foam_dict::NoIncludes).unwrap();
    let repeated: Vec<_> = imported
        .issues
        .iter()
        .filter(|i| i.message.to_string().contains("second curved edge"))
        .collect();
    assert_eq!(repeated.len(), 1, "{:?}", imported.issues);
    let arcs: Vec<_> = imported
        .model
        .iter_lines()
        .filter(|(_, l)| !matches!(l.shape, mesh_model::LineShape::Straight))
        .collect();
    assert_eq!(arcs.len(), 1);
    assert!(matches!(arcs[0].1.shape, mesh_model::LineShape::ArcThroughPoint(p) if p.y < 0.0));
}

#[test]
fn cells_a_thousand_times_longer_than_wide_get_a_warning() {
    let aspect_of = |cells: &str, grading: &str| {
        let text = format!(
            "{CUBE_POINTS} blocks (hex (0 1 2 3 4 5 6 7) ({cells}) simpleGrading ({grading}));"
        );
        issues_of(&text, IssueKind::HighAspectRatio)
    };
    let found = aspect_of("4 4 4", "1 5000 1");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].severity, Severity::Warning);
    assert!(aspect_of("4 4 4", "1 50 1").is_empty());
    // A direction with one cell, the thickness of a 2D mesh, does not count.
    assert!(aspect_of("2000 2000 1", "1 1 1").is_empty());
}
