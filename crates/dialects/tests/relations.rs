//! Relations and locks through a written dictionary and back.

use dialects::openfoam14::OpenFoam14;
use dialects::{Dialect, ExportOptions};
use glam::DVec3;
use mesh_model::*;

/// A 2 × 1 × 1 box in millimetres, its top front edge an arc, as a dictionary would have it.
const BOX: &str = "units [mm];
vertices ((0 0 0) (2 0 0) (2 1 0) (0 1 0) (0 0 1) (2 0 1) (2 1 1) (0 1 1));
blocks (hex (0 1 2 3 4 5 6 7) (4 2 2) simpleGrading (1 1 1));
edges (arc 4 5 (1 -0.3 1) arc 0 1 (1 -0.3 0));";

/// The box read in.
fn box_model() -> BlockMeshModel {
    OpenFoam14.read(BOX, &foam_dict::NoIncludes).unwrap().model
}

/// The point at `index` in file order.
fn point(model: &BlockMeshModel, index: usize) -> VertexId {
    model.iter_vertices().nth(index).unwrap().0
}

/// The line between the points at two file indices.
fn line(model: &BlockMeshModel, a: usize, b: usize) -> LineId {
    model
        .find_line_between(point(model, a), point(model, b))
        .unwrap()
}

/// The box with relations and locks in its settings.
fn related_box() -> BlockMeshModel {
    let mut model = box_model();
    let mut settings = model.settings().clone();
    settings.relations = vec![
        Relation::new(
            RelationKind::AlongAxis(Axis::X),
            vec![line(&model, 3, 2)],
            vec![],
        ),
        Relation::new(
            RelationKind::Parallel,
            vec![line(&model, 0, 3), line(&model, 1, 2)],
            vec![],
        ),
        Relation::new(RelationKind::FixedLength, vec![line(&model, 0, 3)], vec![]).with_value(1e-3),
        Relation::new(
            RelationKind::EqualRadius,
            vec![line(&model, 4, 5), line(&model, 0, 1)],
            vec![],
        ),
    ];
    settings.locks = [
        (
            LockedElement::Point(point(&model, 0)),
            LockAxes::IN_PLACE.fitted_to(LockedElement::Point(point(&model, 0))),
        ),
        (
            LockedElement::Block(model.iter_blocks().next().unwrap().0),
            LockAxes {
                translation: [false, false, true],
                rotation: [false, false, true],
            },
        ),
    ]
    .into_iter()
    .collect();
    History::new()
        .execute(
            &mut model,
            "relate",
            vec![ModelCommand::set_settings(settings)],
        )
        .unwrap();
    model
}

#[test]
fn relations_and_locks_are_written_as_comments_and_read_back() {
    let model = related_box();
    let written = OpenFoam14.write(&model, &ExportOptions::default()).unwrap();
    for expected in [
        // Edges are written from the line's own start, whichever way the block runs.
        "// gui4blockMesh relation along-x (2 3)",
        "// gui4blockMesh relation parallel (3 0) (1 2)",
        "// gui4blockMesh relation fixed-length 1 (3 0)",
        "// gui4blockMesh relation equal-radius (4 5) (0 1)",
        "// gui4blockMesh lock point 0 x y z\n",
        "// gui4blockMesh lock block (0 1 2 3 4 5 6 7) z turns z",
    ] {
        assert!(
            written.text.contains(expected),
            "{expected}\n{}",
            written.text
        );
    }
    let read = OpenFoam14
        .read(&written.text, &foam_dict::NoIncludes)
        .unwrap();
    assert_eq!(
        read.n_comments_dropped, 0,
        "the comments are read, not dropped"
    );
    assert!(
        read.issues.iter().any(|i| i
            .message
            .to_string()
            .contains("4 relations and 2 locks were read")),
        "{:?}",
        read.issues
    );
    let again = read.model.settings();
    assert_eq!(again.relations.len(), 4);
    assert_eq!(
        again.relations[1].edges,
        vec![line(&read.model, 0, 3), line(&read.model, 1, 2)]
    );
    assert!(
        (again.relations[2].value - 1e-3).abs() < 1e-15,
        "a millimetre, in metres again"
    );
    assert_eq!(
        again.locks,
        model.settings().locks,
        "same ids: same file order"
    );
}

#[test]
fn comments_naming_what_is_not_there_are_reported_and_skipped() {
    let text = format!(
        "{BOX}
// gui4blockMesh relation parallel (0 3) (1 7)
// gui4blockMesh relation equal-length (0 3) (4 5)
// gui4blockMesh relation pierce (0 3)
// gui4blockMesh lock point 99 x
// gui4blockMesh lock point 2
// gui4blockMesh relation perpendicular (0 3) (0 1)"
    );
    let read = OpenFoam14.read(&text, &foam_dict::NoIncludes).unwrap();
    let skipped: Vec<String> = read
        .issues
        .iter()
        .filter(|i| i.message.to_string().contains("was skipped"))
        .map(|i| i.message.to_string())
        .collect();
    assert_eq!(skipped.len(), 5, "{skipped:#?}");
    assert!(skipped[0].contains("an edge that does not exist"));
    assert!(skipped[1].contains("straight edges"), "(4 5) is an arc");
    assert!(skipped[2].contains("unknown"));
    assert!(skipped[3].contains("point that does not exist"));
    assert!(skipped[4].contains("locks nothing"));
    assert_eq!(
        read.model.settings().relations,
        vec![Relation::new(
            RelationKind::Perpendicular,
            vec![line(&read.model, 0, 3), line(&read.model, 0, 1)],
            vec![]
        )]
    );
}

#[test]
fn relations_on_loose_edges_left_out_go_with_them() {
    let mut model = related_box();
    let (a, b) = (model.allocate_vertex_id(), model.allocate_vertex_id());
    let loose = model.allocate_line_id();
    let mut commands = vec![
        ModelCommand::add_vertex(a, Vertex::at(DVec3::new(3.0, 0.0, 0.0))),
        ModelCommand::add_vertex(b, Vertex::at(DVec3::new(4.0, 0.0, 0.0))),
        ModelCommand::add_line(
            loose,
            Line {
                start: a,
                end: b,
                shape: LineShape::Straight,
            },
        ),
    ];
    let mut settings = model.settings().clone();
    settings.relations.push(Relation::new(
        RelationKind::AlongAxis(Axis::X),
        vec![loose],
        vec![],
    ));
    commands.push(ModelCommand::set_settings(settings));
    History::new()
        .execute(&mut model, "loose", commands)
        .unwrap();
    let dropped = OpenFoam14.write(&model, &ExportOptions::default()).unwrap();
    assert!(!dropped.text.contains("along-x (8 9)"), "{}", dropped.text);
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
        kept.text
            .contains("// gui4blockMesh relation along-x (8 9)")
    );
}

#[test]
fn package_b_relations_keep_their_points_mirror_and_plane() {
    let mut model = box_model();
    let mut settings = model.settings().clone();
    settings.relations = vec![
        Relation::new(
            RelationKind::SymmetricAboutPlane(Axis::X),
            vec![],
            vec![point(&model, 0), point(&model, 1)],
        )
        .with_value(1e-3),
        Relation::new(
            RelationKind::SymmetricAboutEdge,
            vec![line(&model, 0, 3), line(&model, 1, 2), line(&model, 5, 6)],
            vec![],
        ),
        Relation::new(
            RelationKind::Concentric,
            vec![line(&model, 4, 5), line(&model, 0, 1)],
            vec![],
        ),
    ];
    History::new()
        .execute(
            &mut model,
            "relate",
            vec![ModelCommand::set_settings(settings)],
        )
        .unwrap();
    let written = OpenFoam14.write(&model, &ExportOptions::default()).unwrap();
    assert!(
        written
            .text
            .contains("// gui4blockMesh relation symmetric-about-yz 1 0 1"),
        "{}",
        written.text
    );
    let read = OpenFoam14
        .read(&written.text, &foam_dict::NoIncludes)
        .unwrap();
    assert_eq!(read.model.settings().relations, model.settings().relations);
}

#[test]
fn a_tangent_comes_back_with_its_spline() {
    let mut model = box_model();
    let side = line(&model, 1, 2);
    let mut curved = model.line(side).unwrap().clone();
    // The pin first from whichever end the line starts at; it sits on the X line through
    // point 1, so the tangent holds and is read back.
    let mut points = vec![DVec3::new(2.4, 0.0, 0.0), DVec3::new(2.4, 0.7, 0.0)];
    if curved.start != point(&model, 1) {
        points.reverse();
    }
    curved.shape = LineShape::Spline(points);
    let mut settings = model.settings().clone();
    settings.relations = vec![Relation::new(
        RelationKind::Tangent,
        vec![line(&model, 0, 1), side],
        vec![],
    )];
    History::new()
        .execute(
            &mut model,
            "relate",
            vec![
                ModelCommand::set_line(side, curved),
                ModelCommand::set_settings(settings),
            ],
        )
        .unwrap();
    let written = OpenFoam14.write(&model, &ExportOptions::default()).unwrap();
    assert!(
        written.text.contains("// gui4blockMesh relation tangent"),
        "{}",
        written.text
    );
    let read = OpenFoam14
        .read(&written.text, &foam_dict::NoIncludes)
        .unwrap();
    // The spline edge is made afresh on reading, under a new id: compare by points.
    let in_words = |model: &BlockMeshModel| -> Vec<String> {
        model
            .settings()
            .relations
            .iter()
            .map(|r| format!("{} {}", r.kind.word(), r.elements_text(model)))
            .collect()
    };
    assert_eq!(in_words(&read.model), in_words(&model));
}

#[test]
fn the_reference_is_written_first_and_read_back_first() {
    let mut model = box_model();
    let mut settings = model.settings().clone();
    let (bottom, far) = (line(&model, 0, 1), point(&model, 6));
    settings.relations = vec![
        Relation::new(RelationKind::Midpoint, vec![bottom], vec![far]).with_points_first(true),
        Relation::new(RelationKind::Coincident, vec![bottom], vec![far]),
        Relation::new(
            RelationKind::Parallel,
            vec![line(&model, 3, 2), line(&model, 0, 1)],
            vec![],
        ),
    ];
    History::new()
        .execute(
            &mut model,
            "relate",
            vec![ModelCommand::set_settings(settings)],
        )
        .unwrap();
    let written = OpenFoam14.write(&model, &ExportOptions::default()).unwrap();
    for line in [
        "relation midpoint 6 (0 1)",
        "relation coincident (0 1) 6",
        "relation parallel (2 3) (0 1)",
    ] {
        assert!(written.text.contains(line), "{line}\n{}", written.text);
    }
    let read = OpenFoam14
        .read(&written.text, &foam_dict::NoIncludes)
        .unwrap();
    assert_eq!(read.model.settings().relations, model.settings().relations);
}

#[test]
fn anchored_points_are_written_as_one_comment_and_read_back() {
    let mut model = box_model();
    for index in [0, 5] {
        let id = point(&model, index);
        let vertex = Vertex {
            is_anchored: true,
            ..model.vertex(id).unwrap().clone()
        };
        let mut history = History::new();
        history
            .execute(
                &mut model,
                "anchor",
                vec![ModelCommand::set_vertex(id, vertex)],
            )
            .unwrap();
    }
    let written = OpenFoam14.write(&model, &ExportOptions::default()).unwrap();
    assert!(
        written.text.contains("// gui4blockMesh anchor 0 5\n"),
        "{}",
        written.text
    );
    let read = OpenFoam14
        .read(&written.text, &foam_dict::NoIncludes)
        .unwrap();
    assert_eq!(read.n_comments_dropped, 0);
    for index in 0..8 {
        let id = point(&read.model, index);
        assert_eq!(
            read.model.vertex(id).unwrap().is_anchored,
            index == 0 || index == 5,
            "point {index}"
        );
    }
}

#[test]
fn an_anchor_comment_naming_a_missing_point_is_reported_and_skipped() {
    let text = format!("{BOX}\n// gui4blockMesh anchor 0 99\n");
    let read = OpenFoam14.read(&text, &foam_dict::NoIncludes).unwrap();
    assert!(
        read.issues
            .iter()
            .any(|i| i.message.to_string().contains("anchor 0 99")
                && i.message.to_string().contains("does not exist")),
        "{:?}",
        read.issues
    );
    assert!(
        !read
            .model
            .vertex(point(&read.model, 0))
            .unwrap()
            .is_anchored,
        "nothing is guessed at"
    );
}

#[test]
fn a_flipped_relation_keeps_its_way_through_the_file() {
    let mut model = box_model();
    let mut settings = model.settings().clone();
    settings.relations = vec![
        Relation::new(
            RelationKind::Tangent,
            vec![line(&model, 1, 0), line(&model, 0, 3)],
            vec![],
        )
        .flipped()
        .unwrap(),
    ];
    History::new()
        .execute(
            &mut model,
            "relations",
            vec![ModelCommand::set_settings(settings)],
        )
        .unwrap();
    let written = OpenFoam14.write(&model, &ExportOptions::default()).unwrap();
    assert!(
        written
            .text
            .contains("// gui4blockMesh relation tangent flipped ("),
        "{}",
        written.text
    );
    let read = OpenFoam14
        .read(&written.text, &foam_dict::NoIncludes)
        .unwrap();
    assert!(read.model.settings().relations[0].is_flipped);
}
