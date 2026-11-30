//! Behaviour of the model, commands and history.

use glam::DVec3;
use mesh_model::compose::{
    commands_to_add_closed_block, commands_to_add_closed_face, commands_to_remove_vertex,
    commands_to_replace_vertex,
};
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

fn plain_block(vertices: [VertexId; 8]) -> Block {
    Block {
        vertices,
        cells: [4, 4, 4],
        grading: Grading::uniform(),
        zone: None,
        name: None,
    }
}

/// Adds the eight corners of a cube shifted by `shift` and returns their ids.
fn add_cube_points(
    model: &mut BlockMeshModel,
    history: &mut History,
    shift: DVec3,
) -> [VertexId; 8] {
    let ids: [VertexId; 8] = std::array::from_fn(|_| model.allocate_vertex_id());
    let commands = ids
        .iter()
        .zip(CUBE)
        .map(|(id, p)| ModelCommand::add_vertex(*id, Vertex::at(DVec3::from_array(p) + shift)))
        .collect();
    history.execute(model, "Add points", commands).unwrap();
    ids
}

fn add_block(model: &mut BlockMeshModel, history: &mut History, corners: [VertexId; 8]) -> BlockId {
    let commands = commands_to_add_closed_block(model, plain_block(corners));
    history.execute(model, "Add block", commands).unwrap();
    model.iter_blocks().last().unwrap().0
}

#[test]
fn faces_cannot_be_created_before_their_sides_exist() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    let face_id = model.allocate_face_id();
    let face = Face {
        vertices: vec![v[0], v[1], v[2], v[3]],
        kind: FaceKind::Plain,
    };
    let err = history
        .execute(
            &mut model,
            "Face",
            vec![ModelCommand::add_face(face_id, face)],
        )
        .unwrap_err();
    assert!(matches!(err.error, CommandError::FaceSideHasNoLine { .. }));
    assert_eq!(model.iter_faces().count(), 0);
}

#[test]
fn closing_a_loop_creates_lines_and_a_closed_face_in_one_step() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    let commands = commands_to_add_closed_face(&mut model, &[v[0], v[1], v[2]], FaceKind::Plain);
    history
        .execute(&mut model, "Draw triangle", commands)
        .unwrap();
    assert_eq!(model.iter_lines().count(), 3);
    let (face, _) = model.iter_faces().next().unwrap();
    assert_eq!(
        model.face_state(face),
        Some(ElementState::Closed),
        "a collapsed quad is allowed"
    );
    history.undo(&mut model);
    assert_eq!(
        model.iter_lines().count(),
        0,
        "one undo removes lines and face together"
    );
}

#[test]
fn removing_a_line_breaks_the_face_and_redrawing_it_heals_it() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    let commands =
        commands_to_add_closed_face(&mut model, &[v[0], v[1], v[2], v[3]], FaceKind::Plain);
    history.execute(&mut model, "Draw face", commands).unwrap();
    let face = model.iter_faces().next().unwrap().0;
    let line = model.find_line_between(v[1], v[2]).unwrap();

    history
        .execute(
            &mut model,
            "Delete line",
            vec![ModelCommand::RemoveLine { id: line }],
        )
        .unwrap();
    assert_eq!(model.face_state(face), Some(ElementState::Broken));
    assert!(model.face(face).is_some(), "the face stays, shown red");

    let new_line = model.allocate_line_id();
    let redraw = ModelCommand::add_line(
        new_line,
        Line {
            start: v[2],
            end: v[1],
            shape: LineShape::Straight,
        },
    );
    history
        .execute(&mut model, "Redraw line", vec![redraw])
        .unwrap();
    assert_eq!(model.face_state(face), Some(ElementState::Closed));
}

#[test]
fn a_block_is_created_closed_and_breaks_when_a_point_goes() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    let block = add_block(&mut model, &mut history, v);
    assert_eq!(model.iter_lines().count(), 12);
    assert_eq!(model.iter_faces().count(), 6);
    assert_eq!(model.block_state(block), Some(ElementState::Closed));

    let delete = commands_to_remove_vertex(&model, v[6]);
    history.execute(&mut model, "Delete point", delete).unwrap();
    assert_eq!(model.block_state(block), Some(ElementState::Broken));
    let broken_faces = model
        .iter_faces()
        .filter(|(id, _)| model.face_state(*id) == Some(ElementState::Broken))
        .count();
    assert_eq!(broken_faces, 3, "the three faces at the removed corner");

    history.undo(&mut model);
    assert_eq!(model.block_state(block), Some(ElementState::Closed));
}

#[test]
fn replacing_a_point_and_redrawing_lines_heals_the_block() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    let block = add_block(&mut model, &mut history, v);

    let new_corner = model.allocate_vertex_id();
    let mut step = vec![ModelCommand::add_vertex(
        new_corner,
        Vertex::at(DVec3::new(1.2, 1.2, 1.2)),
    )];
    step.extend(commands_to_replace_vertex(&model, v[6], new_corner));
    history.execute(&mut model, "Replace point", step).unwrap();
    let delete_old = commands_to_remove_vertex(&model, v[6]);
    history
        .execute(&mut model, "Delete old point", delete_old)
        .unwrap();

    assert!(model.block(block).unwrap().vertices.contains(&new_corner));
    assert_eq!(
        model.block_state(block),
        Some(ElementState::Closed),
        "lines were rewired too"
    );
}

#[test]
fn a_shared_face_is_internal_and_others_are_external() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let a = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    let block_a = add_block(&mut model, &mut history, a);
    // Second cube shares the +x face of the first: reuse a[1], a[2], a[5], a[6].
    let far: Vec<VertexId> = (0..4).map(|_| model.allocate_vertex_id()).collect();
    let add_far = far
        .iter()
        .zip([
            [2.0, 0.0, 0.0],
            [2.0, 1.0, 0.0],
            [2.0, 0.0, 1.0],
            [2.0, 1.0, 1.0],
        ])
        .map(|(id, p)| ModelCommand::add_vertex(*id, Vertex::at(DVec3::from_array(p))))
        .collect();
    history
        .execute(&mut model, "Add far points", add_far)
        .unwrap();
    let b = [a[1], far[0], far[1], a[2], a[5], far[2], far[3], a[6]];
    let block_b = add_block(&mut model, &mut history, b);

    let shared = model.find_face_by_loop(&[a[1], a[2], a[6], a[5]]).unwrap();
    assert!(model.is_face_internal(shared));
    assert_eq!(model.find_blocks_using_face(shared).len(), 2);
    let outer = model.find_face_by_loop(&[a[0], a[1], a[2], a[3]]).unwrap();
    assert!(!model.is_face_internal(outer));
    assert_eq!(model.block_state(block_a), Some(ElementState::Closed));
    assert_eq!(model.block_state(block_b), Some(ElementState::Closed));
}

#[test]
fn a_collapsed_prism_block_is_supported() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    let prism = [v[0], v[1], v[2], v[3], v[4], v[5], v[5], v[4]];
    let block = add_block(&mut model, &mut history, prism);
    assert_eq!(model.block_state(block), Some(ElementState::Closed));
    assert_eq!(
        model.iter_faces().count(),
        5,
        "2 triangles + 3 quads; the ridge side is just a line"
    );
}

#[test]
fn a_block_cannot_be_added_without_closed_sides() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    let id = model.allocate_block_id();
    let err = history
        .execute(
            &mut model,
            "Block",
            vec![ModelCommand::add_block(id, plain_block(v))],
        )
        .unwrap_err();
    assert!(matches!(err.error, CommandError::BlockSideNotClosed { .. }));
}

#[test]
fn a_failing_step_is_rolled_back_completely() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let before = model.clone();
    let a = model.allocate_vertex_id();
    let step = vec![
        ModelCommand::add_vertex(a, Vertex::at(DVec3::ZERO)),
        ModelCommand::add_vertex(a, Vertex::at(DVec3::X)),
    ];
    let err = history.execute(&mut model, "Twice", step).unwrap_err();
    assert_eq!(err.command_index, 1);
    assert_eq!(model.iter_vertices().count(), 0);
    assert_eq!(history.n_undo_steps(), 0);
    let _ = before; // counters moved on purpose: ids are never reused
}

#[test]
fn a_point_with_lines_cannot_be_removed_directly() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    let line = model.allocate_line_id();
    let add = ModelCommand::add_line(
        line,
        Line {
            start: v[0],
            end: v[1],
            shape: LineShape::Straight,
        },
    );
    history.execute(&mut model, "Line", vec![add]).unwrap();
    let err = history
        .execute(
            &mut model,
            "Remove",
            vec![ModelCommand::RemoveVertex { id: v[0] }],
        )
        .unwrap_err();
    assert!(matches!(err.error, CommandError::VertexStillUsed { .. }));
}

#[test]
fn undo_and_redo_restore_the_exact_model() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let initial = model.clone();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    add_block(&mut model, &mut history, v);
    let patch = Patch {
        name: "walls".into(),
        patch_type: PatchType::Wall,
        faces: vec![model.iter_faces().next().unwrap().0],
        groups: Vec::new(),
    };
    history
        .execute(&mut model, "Patch", vec![ModelCommand::add_patch(patch)])
        .unwrap();
    let mut settings = model.settings().clone();
    settings.scaling = Scaling::Scale(0.001);
    history
        .execute(
            &mut model,
            "Scale",
            vec![ModelCommand::set_settings(settings)],
        )
        .unwrap();
    let built = model.clone();

    while history.undo(&mut model).is_some() {}
    assert_eq!(model.iter_vertices().count(), 0);
    assert_eq!(model.settings(), initial.settings());
    assert!(!model.has_unexported_changes(), "flags are restored too");

    while history.redo(&mut model).is_some() {}
    assert_eq!(model, built);
}

#[test]
fn replaying_the_log_on_a_fresh_model_gives_the_same_model() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    add_block(&mut model, &mut history, v);

    let mut replayed = BlockMeshModel::new();
    for step in history.iter_log() {
        for command in &step.forward {
            command.apply(&mut replayed).unwrap();
        }
    }
    assert_eq!(replayed, model);
    let next = replayed.allocate_vertex_id();
    assert!(
        model.iter_vertices().all(|(id, _)| id != next),
        "ids are not reused after replay"
    );
}

#[test]
fn change_flags_follow_added_edited_removed_and_export() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    let key = ElementKey::Vertex(v[0]);
    assert_eq!(model.change_state(&key), Some(ChangeState::Added));

    model.mark_exported();
    assert_eq!(model.change_state(&key), Some(ChangeState::Unchanged));
    assert!(!model.has_unexported_changes());

    history.clear();
    let moved = Vertex::at(DVec3::new(0.0, 0.0, 0.5));
    history
        .execute(
            &mut model,
            "Move",
            vec![ModelCommand::set_vertex(v[0], moved)],
        )
        .unwrap();
    assert_eq!(model.change_state(&key), Some(ChangeState::Edited));
    history.undo(&mut model);
    assert_eq!(model.change_state(&key), Some(ChangeState::Unchanged));
    assert!(!model.has_unexported_changes());

    history
        .execute(
            &mut model,
            "Delete",
            vec![ModelCommand::RemoveVertex { id: v[0] }],
        )
        .unwrap();
    assert_eq!(model.change_state(&key), None);
    assert_eq!(
        model.iter_removed_baseline().count(),
        1,
        "deleted baseline element is remembered"
    );
    history.undo(&mut model);
    assert_eq!(model.iter_removed_baseline().count(), 0);
    assert_eq!(model.change_state(&key), Some(ChangeState::Unchanged));
}

#[test]
fn editing_an_added_element_keeps_it_added_and_removing_it_leaves_no_trace() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    model.mark_exported();
    let a = model.allocate_vertex_id();
    history
        .execute(
            &mut model,
            "Add",
            vec![ModelCommand::add_vertex(a, Vertex::at(DVec3::ZERO))],
        )
        .unwrap();
    history
        .execute(
            &mut model,
            "Move",
            vec![ModelCommand::set_vertex(a, Vertex::at(DVec3::X))],
        )
        .unwrap();
    assert_eq!(
        model.change_state(&ElementKey::Vertex(a)),
        Some(ChangeState::Added)
    );
    history
        .execute(
            &mut model,
            "Remove",
            vec![ModelCommand::RemoveVertex { id: a }],
        )
        .unwrap();
    assert!(
        !model.has_unexported_changes(),
        "it never existed in the exported file"
    );
}

#[test]
fn model_and_history_survive_a_ron_round_trip() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    add_block(&mut model, &mut history, v);
    let text = ron::to_string(&(&model, &history)).unwrap();
    let (loaded_model, loaded_history): (BlockMeshModel, History) = ron::from_str(&text).unwrap();
    assert_eq!(loaded_model, model);
    assert_eq!(loaded_history, history);
}

#[test]
fn duplicate_lines_and_faces_are_rejected() {
    let mut model = BlockMeshModel::new();
    let mut history = History::new();
    let v = add_cube_points(&mut model, &mut history, DVec3::ZERO);
    let commands =
        commands_to_add_closed_face(&mut model, &[v[0], v[1], v[2], v[3]], FaceKind::Plain);
    history.execute(&mut model, "Face", commands).unwrap();
    let again = commands_to_add_closed_face(&mut model, &[v[3], v[2], v[1], v[0]], FaceKind::Plain);
    assert!(again.is_empty(), "the builder reuses what exists");
    let line = model.allocate_line_id();
    let dup = ModelCommand::add_line(
        line,
        Line {
            start: v[1],
            end: v[0],
            shape: LineShape::Straight,
        },
    );
    assert!(matches!(
        history
            .execute(&mut model, "Dup", vec![dup])
            .unwrap_err()
            .error,
        CommandError::DuplicateLine(_)
    ));
}

#[test]
fn edges_gradings_and_patch_types_have_one_shared_definition() {
    use mesh_model::{
        Grading, GradingEntry, GradingSegment, HEX_EDGE_CORNERS, HEX_FACE_CORNERS, PatchType,
    };
    let mut faces_per_edge = [0; 12];
    for face in HEX_FACE_CORNERS {
        for k in 0..4 {
            let (a, b) = (face[k], face[(k + 1) % 4]);
            let edge = HEX_EDGE_CORNERS
                .iter()
                .position(|e| *e == [a, b] || *e == [b, a])
                .expect("every face side is a block edge");
            faces_per_edge[edge] += 1;
        }
    }
    assert_eq!(faces_per_edge, [2; 12], "every edge borders two faces");
    let simple = Grading::Simple([
        GradingEntry::Single(2.0),
        GradingEntry::Single(3.0),
        GradingEntry::Single(4.0),
    ]);
    assert_eq!(simple.entry_for_edge(5), &GradingEntry::Single(3.0));
    let multi = GradingEntry::Multi(vec![
        GradingSegment {
            fraction: 1.0,
            cells: 3.0,
            expansion: 2.0,
        },
        GradingSegment {
            fraction: 3.0,
            cells: 1.0,
            expansion: 1.0,
        },
    ]);
    let segments = multi.normalised_segments();
    assert_eq!((segments[0].fraction, segments[0].cells), (0.25, 0.75));
    let empty = GradingEntry::Multi(Vec::new()).normalised_segments();
    assert_eq!(empty.len(), 1, "no shares at all counts as uniform");
    assert_eq!(PatchType::SymmetryPlane.type_word(), "symmetryPlane");
    assert_eq!(
        PatchType::Other("mappedWall".into()).type_word(),
        "mappedWall"
    );
}
