//! The Create menu: vertices, edges, faces and blocks, the block editor, joining
//! automatically and extruding; and deleting.

use super::*;
use crate::app::block_window::DirectionGrading;
use text_src::{Message, status};

#[test]
fn alt_v_puts_a_vertex_under_the_cursor_on_the_edit_plane_and_one_undo_takes_it_back() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (n_points, n_lines, n_faces) = element_counts(&app);
    let at = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 10, at, egui::Key::V, egui::Modifiers::ALT);
    assert_eq!(element_counts(&app), (n_points + 1, n_lines, n_faces));
    let (id, position) = newest_point(&app);
    assert_eq!(
        app.selection
            .explicit(ElementKind::Point)
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
        [vec![id]],
        "the new vertex is selected"
    );
    assert!(
        (screen_of(&app, position) - at).length() < 0.5,
        "under the cursor"
    );
    let camera = app.panes.main();
    let depth = |p: DVec3| camera.world_to_view(p).z;
    assert!(
        (depth(position) - depth(camera.world_target)).abs() < 1e-9 * camera.distance,
        "on the plane facing the camera through its focus point"
    );
    assert_eq!(
        app.history.labels().last().map(Message::resolve).as_deref(),
        Some("Create vertex")
    );
    assert!(app.is_modified());
    tap_and_wait(&ctx, &mut app, 20, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(element_counts(&app), (n_points, n_lines, n_faces));
    assert!(
        app.selection.is_empty(),
        "the selection from before comes back"
    );
}

#[test]
fn new_geometry_goes_to_the_selection_and_an_edge_from_one_vertex_follows_the_cursor() {
    let ctx = egui::Context::default();
    let (mut app, first, start) = app_moving_first_point(&ctx);
    let (n_points, n_lines, _) = element_counts(&app);
    let away = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 20, away, egui::Key::V, egui::Modifiers::ALT);
    let (stacked, position) = newest_point(&app);
    assert_ne!(stacked, first);
    assert_eq!(position, start, "on the selected vertex, stacked");
    assert_eq!(app.mouse_tool, MouseTool::Move, "the tool stays");
    assert!(app.selection.contains(stacked) && !app.selection.contains(first));

    app.select_explicitly(ElementKind::Point, &[vec![first]]);
    press_with_cursor_at(&ctx, &mut app, 30, away, egui::Key::E, egui::Modifiers::ALT);
    let (end, end_position) = newest_point(&app);
    assert_eq!(element_counts(&app).0, n_points + 2);
    assert_eq!(element_counts(&app).1, n_lines + 1);
    let model = &app.document().unwrap().model;
    assert!(model.find_line_between(first, end).is_some());
    assert!((screen_of(&app, end_position) - away).length() < 0.5);
    let camera = app.panes.main();
    assert!(
        (camera.world_to_view(end_position).z - camera.world_to_view(start).z).abs()
            < 1e-9 * camera.distance,
        "on the plane through the vertex"
    );
    assert_eq!(app.selection.explicit(ElementKind::Line).len(), 1);
    assert_eq!(app.active_kind, ElementKind::Line, "auto mode follows");

    press_with_cursor_at(&ctx, &mut app, 40, away, egui::Key::E, egui::Modifiers::ALT);
    assert_eq!(element_counts(&app).1, n_lines + 1, "joined already");
    assert!(app.notice_text().unwrap().contains("joined"));
}

#[test]
fn alt_f_without_a_selection_makes_a_loose_axis_aligned_square_under_the_cursor() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (n_points, n_lines, n_faces) = element_counts(&app);
    let at = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 10, at, egui::Key::F, egui::Modifiers::ALT);
    assert_eq!(
        element_counts(&app),
        (n_points + 4, n_lines + 4, n_faces + 1)
    );
    let picked: Vec<Vec<mesh_model::VertexId>> = app
        .selection
        .explicit(ElementKind::Face)
        .iter()
        .cloned()
        .collect();
    assert_eq!(picked.len(), 1, "the new face is selected");
    let loose = app.scene.faces_with_role(&FaceRole::Loose);
    assert_eq!(loose, picked, "no block uses it");
    let rows = app.scene.legend_rows(&app.view_options);
    assert!(rows.iter().any(|r| r.label == "Loose"));
    assert!(rows.iter().all(|r| r.label != "No patch"));
    let corners: Vec<DVec3> = picked[0].iter().map(|id| position_of(&app, *id)).collect();
    let centre = corners.iter().sum::<DVec3>() / 4.0;
    assert!(
        (screen_of(&app, centre) - at).length() < 0.5,
        "centred under the cursor"
    );
    let is_flat_along = |k: usize| corners.iter().all(|c| c[k] == corners[0][k]);
    assert!((0..3).any(is_flat_along), "in a world plane: {corners:?}");

    press_with_cursor_at(&ctx, &mut app, 20, at, egui::Key::F, egui::Modifiers::ALT);
    assert_eq!(element_counts(&app).2, n_faces + 1);
    assert!(
        app.notice_text()
            .unwrap()
            .contains("builds on vertices or edges")
    );

    let block_face = app.scene.elements_of(ElementKind::Face)[0].clone();
    let corners: Vec<Vec<mesh_model::VertexId>> = block_face.iter().map(|p| vec![*p]).collect();
    app.select_explicitly(ElementKind::Point, &corners);
    press_with_cursor_at(&ctx, &mut app, 30, at, egui::Key::F, egui::Modifiers::ALT);
    assert_eq!(
        element_counts(&app).2,
        n_faces + 1,
        "four corners of a face"
    );
    assert!(app.notice_text().unwrap().contains("exists already"));
    assert!(
        app.selection
            .explicit(ElementKind::Face)
            .contains(&crate::selection::element_key(&block_face)),
        "it is selected instead"
    );
}

#[test]
fn without_the_cursor_in_the_viewport_new_geometry_goes_to_the_focus_point() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    run_frame_with(&ctx, &mut app, 10, vec![egui::Event::PointerGone]);
    assert!(app.pointer_in_pane.is_none());
    app.handle_action(InputAction::CreateVertex, &ctx);
    let (_, position) = newest_point(&app);
    let focus = app.panes.main().world_target;
    assert!(position.distance(focus) < 1e-12 * (1.0 + focus.length()));
}

#[test]
fn alt_b_without_a_selection_makes_a_box_in_the_default_patch_and_opens_its_cells() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (n_points, n_lines, n_faces) = element_counts(&app);
    let at = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 10, at, egui::Key::B, egui::Modifiers::ALT);
    assert_eq!(n_blocks(&app), 2);
    assert_eq!(
        element_counts(&app),
        (n_points + 8, n_lines + 12, n_faces + 6)
    );
    let (id, block) = {
        let (id, block) = app.document().unwrap().model.iter_blocks().last().unwrap();
        (id, block.clone())
    };
    assert_eq!(block.cells, [10, 10, 10]);
    assert_eq!(
        app.block_window.as_ref().map(|w| w.block),
        Some(id),
        "the block editor opens on it"
    );
    assert_eq!(app.selection.explicit(ElementKind::Block).len(), 1);
    assert_eq!(app.mouse_tool, MouseTool::Select, "B alone is box select");
    let default_faces = app.scene.faces_with_role(&FaceRole::DefaultPatch);
    assert_eq!(default_faces.len(), 6, "its faces go to the default patch");
    let corners: Vec<DVec3> = block
        .vertices
        .iter()
        .map(|v| position_of(&app, *v))
        .collect();
    assert!(
        corners[1].x > corners[0].x && corners[3].y > corners[0].y && corners[4].z > corners[0].z
    );

    tap_and_wait(&ctx, &mut app, 20, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(n_blocks(&app), 1);
    assert_eq!(element_counts(&app), (n_points, n_lines, n_faces));
    run_frame_with(&ctx, &mut app, 30, Vec::new());
    assert!(
        app.block_window.is_none(),
        "it closes when its block is gone"
    );
}

#[test]
fn a_box_on_a_face_inherits_its_counts_and_takes_the_shared_face_out_of_its_patch() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (old_id, mut old) = {
        let (id, block) = app.document().unwrap().model.iter_blocks().next().unwrap();
        (id, block.clone())
    };
    old.cells = [4, 5, 6];
    assert!(app.apply_edit(
        Message::new(status::step::EDIT_BLOCK),
        vec![mesh_model::ModelCommand::set_block(old_id, old.clone())]
    ));
    let mm = 1e-3;
    let top_corners = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    let top = points_at(
        &app,
        &top_corners.map(|(x, y)| DVec3::new(x * mm, y * mm, 10.0 * mm)),
    );
    let mut commands = Vec::new();
    let raised: Vec<mesh_model::VertexId> = top_corners
        .iter()
        .map(|(x, y)| {
            let document = app.document.as_mut().unwrap();
            let id = document.model.allocate_vertex_id();
            commands.push(mesh_model::ModelCommand::add_vertex(
                id,
                mesh_model::Vertex::at(DVec3::new(x * mm, y * mm, 25.0 * mm)),
            ));
            id
        })
        .collect();
    let document = app.document.as_mut().unwrap();
    commands.extend(mesh_model::compose::commands_to_add_closed_face(
        &mut document.model,
        &raised,
        mesh_model::FaceKind::Plain,
    ));
    assert!(app.apply_edit(Message::new(status::step::CREATE_FACE), commands));
    app.select_explicitly(ElementKind::Face, &[top.clone(), raised.clone()]);
    app.handle_action(InputAction::CreateBlock, &ctx);
    assert_eq!(n_blocks(&app), 2);
    let model = &app.document().unwrap().model;
    let (new_id, new_block) = model.iter_blocks().find(|(id, _)| *id != old_id).unwrap();
    let mut counts = new_block.cells;
    counts.sort();
    assert_eq!(
        counts,
        [4, 5, 10],
        "the face's two directions come from below"
    );
    assert_eq!(
        model.patch("all").unwrap().faces.len(),
        5,
        "the shared face is internal now"
    );
    assert_eq!(app.block_window.as_ref().unwrap().block, new_id);

    let along_x = (0..3)
        .find(|d| new_block.cells[*d] == 4)
        .expect("one direction runs along x");
    let mut wanted = new_block.cells;
    wanted[along_x] = 7;
    app.block_window.as_mut().unwrap().counts = wanted;
    app.apply_block_window();
    assert!(app.block_window.is_none());
    let model = &app.document().unwrap().model;
    assert_eq!(
        model.block(old_id).unwrap().cells,
        [7, 5, 6],
        "the block below follows"
    );
    assert_eq!(model.block(new_id).unwrap().cells[along_x], 7);
    assert!(app.notice_text().unwrap().contains("1 block sharing edges"));
    assert_eq!(
        app.history.labels().last().map(Message::resolve).as_deref(),
        Some("Edit block")
    );
}

#[test]
fn eight_corners_of_an_existing_block_select_it_and_a_lone_face_gives_a_note() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let points: Vec<Vec<mesh_model::VertexId>> = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .map(|(id, _)| vec![id])
        .collect();
    app.select_explicitly(ElementKind::Point, &points);
    app.handle_action(InputAction::CreateBlock, &ctx);
    assert_eq!(n_blocks(&app), 1);
    assert!(app.notice_text().unwrap().contains("exists already"));
    assert_eq!(app.selection.explicit(ElementKind::Block).len(), 1);

    let face = app.scene.elements_of(ElementKind::Face)[0].clone();
    app.select_explicitly(ElementKind::Face, &[face]);
    app.handle_action(InputAction::CreateBlock, &ctx);
    assert_eq!(n_blocks(&app), 1);
    assert!(app.notice_text().unwrap().contains("Create block needs"));
}

#[test]
fn joining_automatically_turns_a_closed_loop_into_a_face_and_a_closed_shell_into_a_block() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    assert!(
        !app.is_action_selected(InputAction::ToggleAutoJoin),
        "off by default"
    );
    app.handle_action(InputAction::ToggleAutoJoin, &ctx);
    assert!(app.is_action_selected(InputAction::ToggleAutoJoin));

    let spots = [
        free_spot(&app),
        free_spot(&app) + egui::vec2(80.0, 0.0),
        free_spot(&app) + egui::vec2(40.0, -60.0),
    ];
    press_with_cursor_at(
        &ctx,
        &mut app,
        10,
        spots[0],
        egui::Key::V,
        egui::Modifiers::ALT,
    );
    let (a, _) = newest_point(&app);
    press_with_cursor_at(
        &ctx,
        &mut app,
        20,
        spots[1],
        egui::Key::E,
        egui::Modifiers::ALT,
    );
    let (b, _) = newest_point(&app);
    app.select_explicitly(ElementKind::Point, &[vec![b]]);
    press_with_cursor_at(
        &ctx,
        &mut app,
        30,
        spots[2],
        egui::Key::E,
        egui::Modifiers::ALT,
    );
    let (c, _) = newest_point(&app);
    let n_faces = element_counts(&app).2;
    app.select_explicitly(ElementKind::Point, &[vec![a], vec![c]]);
    press_with_cursor_at(
        &ctx,
        &mut app,
        40,
        spots[2],
        egui::Key::E,
        egui::Modifiers::ALT,
    );
    assert_eq!(
        element_counts(&app).2,
        n_faces + 1,
        "the triangle is joined"
    );
    assert_eq!(app.selection.explicit(ElementKind::Face).len(), 1);
    assert!(
        app.notice_text()
            .unwrap()
            .starts_with("Closed automatically: 1 face")
    );

    let mm = 1e-3;
    let corners: Vec<DVec3> = [
        (30.0, 0.0, 0.0),
        (40.0, 0.0, 0.0),
        (40.0, 10.0, 0.0),
        (30.0, 10.0, 0.0),
        (30.0, 0.0, 10.0),
        (40.0, 0.0, 10.0),
        (40.0, 10.0, 10.0),
        (30.0, 10.0, 10.0),
    ]
    .iter()
    .map(|(x, y, z)| DVec3::new(x * mm, y * mm, z * mm))
    .collect();
    let document = app.document.as_mut().unwrap();
    let mut commands = Vec::new();
    let ids: Vec<mesh_model::VertexId> = corners
        .iter()
        .map(|at| {
            let id = document.model.allocate_vertex_id();
            commands.push(mesh_model::ModelCommand::add_vertex(
                id,
                mesh_model::Vertex::at(*at),
            ));
            id
        })
        .collect();
    let hex: [mesh_model::VertexId; 8] = std::array::from_fn(|i| ids[i]);
    let loops = mesh_model::hex_face_loops(&hex);
    let mut scratch = document.model.clone();
    for command in &commands {
        command.apply(&mut scratch).unwrap();
    }
    for loop_ids in &loops[..5] {
        let face_commands = mesh_model::compose::commands_to_add_closed_face(
            &mut scratch,
            loop_ids,
            mesh_model::FaceKind::Plain,
        );
        for command in &face_commands {
            command.apply(&mut scratch).unwrap();
        }
        commands.extend(face_commands);
    }
    assert!(app.apply_edit(crate::editing::test_step("Five faces"), commands));
    assert_eq!(n_blocks(&app), 1);
    let last: Vec<Vec<mesh_model::VertexId>> = loops[5].iter().map(|v| vec![*v]).collect();
    app.select_explicitly(ElementKind::Point, &last);
    app.handle_action(InputAction::CreateFace, &ctx);
    assert_eq!(n_blocks(&app), 2, "the sixth face closes the shell");
    assert!(app.block_window.is_some());
    assert_eq!(app.selection.explicit(ElementKind::Block).len(), 1);
    tap_and_wait(&ctx, &mut app, 60, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(n_blocks(&app), 1, "one undo takes the face and the block");
}

#[test]
fn e_extrudes_the_picked_face_into_a_block_whose_outer_face_takes_its_patch() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let mm = 1e-3;
    let top = points_at(
        &app,
        &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
            .map(|(x, y)| DVec3::new(x * mm, y * mm, 10.0 * mm)),
    );
    app.select_explicitly(ElementKind::Face, std::slice::from_ref(&top));
    let at = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 10, at, egui::Key::E, egui::Modifiers::NONE);
    assert_eq!(n_blocks(&app), 2);
    let outer: Vec<Vec<mesh_model::VertexId>> = app
        .selection
        .explicit(ElementKind::Face)
        .iter()
        .cloned()
        .collect();
    assert_eq!(outer.len(), 1, "the new outer face is selected");
    assert!(outer[0].iter().all(|v| !top.contains(v)));
    let model = &app.document().unwrap().model;
    let outer_face = crate::editing::patches::faces_of_keys(model, &outer)[0].0;
    let all = model.patch("all").unwrap();
    assert!(all.faces.contains(&outer_face), "the patch moves out");
    assert_eq!(all.faces.len(), 6);
    let heights: Vec<f64> = outer[0].iter().map(|v| position_of(&app, *v).z).collect();
    assert!(heights.iter().all(|z| *z > 10.0 * mm && *z == heights[0]));
    assert!(app.extrude_window.is_some(), "the Extrude dialog opens");
    assert_eq!(
        app.history.labels().last().map(Message::resolve).as_deref(),
        Some("Extrude faces")
    );
    tap_and_wait(&ctx, &mut app, 20, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(n_blocks(&app), 1);
    assert!(
        app.selection
            .explicit(ElementKind::Face)
            .contains(&crate::selection::element_key(&top)),
        "the picked face is selected again"
    );
}

/// The shared-edge problems the OpenFOAM 14 checks find in the app's model.
fn shared_edge_problems(app: &ViewportApp) -> Vec<String> {
    use dialects::Dialect;
    dialects::openfoam14::OpenFoam14
        .check(
            &app.document().unwrap().model,
            &dialects::ExportOptions::default(),
        )
        .unwrap()
        .into_iter()
        .filter(|issue| issue.kind == dialects::IssueKind::SharedEdgeMismatch)
        .map(|issue| issue.message.to_string())
        .collect()
}

#[test]
fn a_block_extruded_from_a_graded_one_takes_its_grading_and_a_new_ratio_carries_back() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (old_id, mut old) = {
        let (id, block) = app.document().unwrap().model.iter_blocks().next().unwrap();
        (id, block.clone())
    };
    old.cells = [4, 5, 6];
    old.grading = mesh_model::Grading::Simple([
        mesh_model::GradingEntry::Single(2.0),
        mesh_model::GradingEntry::Single(3.0),
        mesh_model::GradingEntry::Single(0.5),
    ]);
    assert!(app.apply_edit(
        Message::new(status::step::EDIT_BLOCK),
        vec![mesh_model::ModelCommand::set_block(old_id, old.clone())]
    ));
    let mm = 1e-3;
    let top = points_at(
        &app,
        &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
            .map(|(x, y)| DVec3::new(x * mm, y * mm, 10.0 * mm)),
    );
    app.select_explicitly(ElementKind::Face, std::slice::from_ref(&top));
    let at = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 10, at, egui::Key::E, egui::Modifiers::NONE);
    assert_eq!(n_blocks(&app), 2);
    assert_eq!(
        shared_edge_problems(&app),
        Vec::<String>::new(),
        "the new block takes the grading of the shared edges"
    );

    let first = app
        .extrude_window
        .as_ref()
        .expect("the Extrude dialog")
        .blocks[0];
    app.open_block_window_on(first);
    let window = app
        .block_window
        .clone()
        .expect("the window opens on the new block");
    let new_block = app
        .document()
        .unwrap()
        .model
        .block(window.block)
        .unwrap()
        .clone();
    let along_x = (0..3)
        .find(|d| {
            let [a, b] = mesh_model::HEX_EDGE_CORNERS[d * 4];
            let (p, q) = (
                position_of(&app, new_block.vertices[a]),
                position_of(&app, new_block.vertices[b]),
            );
            (p.x - q.x).abs() > 1e-9
        })
        .expect("one direction runs along x");
    let DirectionGrading::Ratio(ratio) = window.gradings[along_x] else {
        panic!(
            "graded alike on all four edges: {:?}",
            window.gradings[along_x]
        );
    };
    assert!(
        (ratio - 2.0).abs() < 1e-9 || (ratio - 0.5).abs() < 1e-9,
        "the ratio along x is the old block's, turned if it runs the other way: {ratio}"
    );
    app.block_window.as_mut().unwrap().gradings[along_x] = DirectionGrading::Ratio(ratio * 2.0);
    app.apply_block_window();
    assert!(app.block_window.is_none());
    assert_eq!(shared_edge_problems(&app), Vec::<String>::new());
    let model = &app.document().unwrap().model;
    let old_x = &model.block(old_id).unwrap().grading.edge_entries()[0];
    assert!(
        old_x.is_close_to(&mesh_model::GradingEntry::Single(4.0)),
        "the block below follows: {old_x:?}"
    );
    assert!(app.notice_text().unwrap().contains("1 block sharing edges"));
    tap_and_wait(&ctx, &mut app, 20, egui::Key::Z, egui::Modifiers::COMMAND);
    let model = &app.document().unwrap().model;
    assert!(
        model.block(old_id).unwrap().grading.edge_entries()[0]
            .is_close_to(&mesh_model::GradingEntry::Single(2.0)),
        "one undo takes the whole edit back"
    );
}

#[test]
fn a_direction_graded_edge_by_edge_opens_edge_by_edge_and_is_kept_until_given_one_ratio() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, mut block) = {
        let (id, block) = app.document().unwrap().model.iter_blocks().next().unwrap();
        (id, block.clone())
    };
    let mut entries = block.grading.edge_entries();
    entries[1] = mesh_model::GradingEntry::Single(3.0);
    block.grading = mesh_model::Grading::from_edge_entries(entries);
    assert!(app.apply_edit(
        Message::new(status::step::EDIT_BLOCK),
        vec![mesh_model::ModelCommand::set_block(id, block.clone())]
    ));
    app.select_explicitly(
        ElementKind::Block,
        &[crate::selection::element_key(&block.vertices)],
    );
    app.handle_action(InputAction::EditBlock, &ctx);
    let window = app.block_window.clone().expect("one block selected");
    assert_eq!(
        window.gradings[0],
        DirectionGrading::EdgeByEdge,
        "x1 differs edge by edge"
    );
    assert_eq!(window.gradings[1], DirectionGrading::Ratio(1.0));

    app.block_window.as_mut().unwrap().counts[1] += 1;
    app.apply_block_window();
    let kept = app
        .document()
        .unwrap()
        .model
        .block(id)
        .unwrap()
        .grading
        .edge_entries();
    assert!(
        kept[1].is_close_to(&mesh_model::GradingEntry::Single(3.0)),
        "a count change keeps the edge grading"
    );

    app.handle_action(InputAction::EditBlock, &ctx);
    let window = app.block_window.as_mut().unwrap();
    assert!(window.is_edge_grading, "it opens edge by edge");
    window.set_edge_grading(false);
    assert_eq!(window.gradings[0], DirectionGrading::EdgeByEdge);
    window.gradings[0] = DirectionGrading::Ratio(1.0);
    app.apply_block_window();
    let block = app.document().unwrap().model.block(id).unwrap().clone();
    assert!(
        matches!(block.grading, mesh_model::Grading::Simple(_)),
        "made uniform, it is simple grading again: {:?}",
        block.grading
    );
}

#[test]
fn segments_refining_one_wall_carry_over_reversed_where_a_neighbour_runs_the_other_way() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let old_id = app
        .document()
        .unwrap()
        .model
        .iter_blocks()
        .next()
        .unwrap()
        .0;
    let mm = 1e-3;
    let top = points_at(
        &app,
        &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
            .map(|(x, y)| DVec3::new(x * mm, y * mm, 10.0 * mm)),
    );
    app.select_explicitly(ElementKind::Face, std::slice::from_ref(&top));
    let at = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 10, at, egui::Key::E, egui::Modifiers::NONE);
    assert_eq!(n_blocks(&app), 2);
    let first = app
        .extrude_window
        .as_ref()
        .expect("the Extrude dialog")
        .blocks[0];
    app.open_block_window_on(first);
    let new_id = app.block_window.as_ref().unwrap().block;

    let old = app.document().unwrap().model.block(old_id).unwrap().clone();
    app.select_explicitly(
        ElementKind::Block,
        &[crate::selection::element_key(&old.vertices)],
    );
    app.handle_action(InputAction::EditBlock, &ctx);
    let walls =
        crate::editing::grading::wall_layout(10.0, 20, 0.05, crate::editing::grading::Walls::Start)
            .unwrap();
    let mesh_model::GradingEntry::Multi(segments) = walls.clone() else {
        unreachable!("a wall layout is in segments");
    };
    let window = app.block_window.as_mut().unwrap();
    assert_eq!(window.block, old_id);
    window.counts[0] = 20;
    window.gradings[0] = DirectionGrading::Segments(segments);
    app.apply_block_window();
    assert!(app.block_window.is_none(), "applied");
    assert_eq!(shared_edge_problems(&app), Vec::<String>::new());
    assert!(app.notice_text().unwrap().contains("x1 2 segments"));

    let model = &app.document().unwrap().model;
    let x_of = |block: &mesh_model::Block| {
        (0..3)
            .find(|d| {
                let [a, b] = mesh_model::HEX_EDGE_CORNERS[d * 4];
                let p = model.vertex(block.vertices[a]).unwrap().world_position;
                let q = model.vertex(block.vertices[b]).unwrap().world_position;
                (p.x - q.x).abs() > 1e-9
            })
            .unwrap()
    };
    let new_block = model.block(new_id).unwrap();
    let along_x = x_of(new_block);
    assert_eq!(new_block.cells[along_x], 20);
    let [a, b] = mesh_model::HEX_EDGE_CORNERS[along_x * 4];
    let runs_forward = model
        .vertex(new_block.vertices[b])
        .unwrap()
        .world_position
        .x
        > model
            .vertex(new_block.vertices[a])
            .unwrap()
            .world_position
            .x;
    let expected = if runs_forward {
        walls.clone()
    } else {
        walls.reversed()
    };
    assert!(
        new_block.grading.edge_entries()[along_x * 4].is_close_to(&expected),
        "{:?}",
        new_block.grading
    );
}

#[test]
fn the_extrude_dialog_types_the_depth_and_the_cells_along_the_extrusion() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let mm = 1e-3;
    let top = points_at(
        &app,
        &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]
            .map(|(x, y)| DVec3::new(x * mm, y * mm, 10.0 * mm)),
    );
    app.select_explicitly(ElementKind::Face, std::slice::from_ref(&top));
    let at = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 10, at, egui::Key::E, egui::Modifiers::NONE);
    let extrusion = app
        .extrude_window
        .clone()
        .expect("the Extrude dialog opens");
    assert_eq!(extrusion.copies.len(), 4);
    let first_depth =
        crate::editing::extrude::current_depth(&app.document().unwrap().model, &extrusion.copies)
            .unwrap();
    assert!(
        (extrusion.typed * mm - first_depth).abs() < 1e-15,
        "shown in mm"
    );
    let heights = |app: &ViewportApp| -> Vec<f64> {
        extrusion
            .copies
            .iter()
            .map(|c| position_of(app, c.copy).z / mm)
            .collect()
    };
    let all_at = |heights: Vec<f64>, z: f64| heights.iter().all(|h| (h - z).abs() < 1e-9);

    app.set_extrusion_depth(25.0 * mm);
    assert!(all_at(heights(&app), 35.0));
    assert_eq!(
        app.history.labels().last().map(Message::resolve).as_deref(),
        Some("Extrude depth")
    );
    app.set_extrusion_depth(5.0 * mm);
    assert!(all_at(heights(&app), 15.0));
    tap_and_wait(&ctx, &mut app, 300, egui::Key::Z, egui::Modifiers::COMMAND);
    assert!(all_at(heights(&app), 35.0), "one step back");
    run_frames_from(&ctx, &mut app, 400, 2);
    let shown = app.extrude_window.as_ref().unwrap().typed;
    assert!(
        (shown - 25.0).abs() < 1e-9,
        "the field follows the undo: {shown}"
    );
    // The cells along the extrusion.
    app.set_extrusion_cells(7);
    let model = &app.document().unwrap().model;
    let block = model
        .iter_blocks()
        .find(|(_, b)| b.vertices == extrusion.blocks[0])
        .unwrap()
        .1;
    assert!(block.cells.contains(&7), "{:?}", block.cells);
    // Another pick closes the dialog.
    app.selection.clear();
    run_frames_from(&ctx, &mut app, 500, 2);
    assert!(app.extrude_window.is_none());
}

#[test]
fn delete_removes_a_picked_block_completely_and_one_undo_brings_it_back() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let counts = element_counts(&app);
    let blocks = app.scene.elements_of(ElementKind::Block);
    app.select_explicitly(ElementKind::Block, &blocks);
    run_frame_with(
        &ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::Delete, egui::Modifiers::NONE)],
    );
    assert_eq!(n_blocks(&app), 0);
    assert_eq!(element_counts(&app), (0, 0, 0));
    assert!(app.selection.is_empty());
    assert!(
        app.document()
            .unwrap()
            .model
            .patch("all")
            .unwrap()
            .faces
            .is_empty()
    );
    assert_eq!(
        app.notice_text().as_deref(),
        Some("Deleted 1 block, 6 faces, 12 edges, 8 points.")
    );
    tap_and_wait(&ctx, &mut app, 20, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(element_counts(&app), counts);
    assert_eq!(app.selection.explicit(ElementKind::Block).len(), 1);
}

#[test]
fn deleting_a_loose_vertex_or_nothing_selected() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (n_points, _, _) = element_counts(&app);
    let at = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 10, at, egui::Key::V, egui::Modifiers::ALT);
    assert_eq!(element_counts(&app).0, n_points + 1);
    run_frame_with(
        &ctx,
        &mut app,
        20,
        vec![key_press(egui::Key::Backspace, egui::Modifiers::NONE)],
    );
    assert_eq!(element_counts(&app).0, n_points);
    assert_eq!(n_blocks(&app), 1, "the block is untouched");
    assert!(!app.is_action_enabled(InputAction::DeleteSelection));
}

#[test]
fn a_pointer_lost_inside_the_view_still_places_where_it_was_but_not_once_it_is_elsewhere() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let at = free_spot(&app);
    run_frame_with(&ctx, &mut app, 10, vec![egui::Event::PointerMoved(at)]);
    assert!(app.pointer_in_pane.is_some());
    // egui loses the pointer (as seen on Windows): the place in the view is kept.
    run_frame_with(&ctx, &mut app, 11, vec![egui::Event::PointerGone]);
    assert!(app.pointer_in_pane.is_none());
    app.handle_action(InputAction::CreateVertex, &ctx);
    let (_, position) = newest_point(&app);
    assert!(
        (screen_of(&app, position) - at).length() < 0.5,
        "under where the cursor was"
    );
    // Over the menu bar the pointer is known to be elsewhere: the focus point again.
    app.selection.clear();
    run_frame_with(
        &ctx,
        &mut app,
        12,
        vec![egui::Event::PointerMoved(egui::pos2(5.0, 5.0))],
    );
    run_frame_with(&ctx, &mut app, 13, vec![]);
    app.handle_action(InputAction::CreateVertex, &ctx);
    let (_, position) = newest_point(&app);
    let focus = app.panes.main().world_target;
    assert!(position.distance(focus) < 1e-12 * (1.0 + focus.length()));
}
