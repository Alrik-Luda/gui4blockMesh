//! Assign patch, the face menu and the legend menus.

use super::*;
use crate::selection::ElementKind;
use crate::selection::SelectionFilter;
use text_src::Message;

#[test]
fn p_opens_assign_patch_on_faces_and_in_the_move_tool_edits_the_pivot_only_with_a_selection() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let press = |key| vec![key_press(key, egui::Modifiers::NONE)];
    run_frame_with(&ctx, &mut app, 10, press(egui::Key::P));
    assert!(app.is_assign_patch_open());
    assert_eq!(
        app.pick.mouse_tool,
        MouseTool::Select,
        "selecting works as always"
    );
    assert_eq!(
        app.pick.filter,
        SelectionFilter::Only(ElementKind::Face),
        "Assign patch works on faces"
    );
    run_frame_with(&ctx, &mut app, 11, press(egui::Key::Escape));
    assert!(!app.is_assign_window_open());
    assert_eq!(
        app.pick.filter,
        SelectionFilter::Only(ElementKind::Face),
        "the filter stays"
    );

    run_frame_with(&ctx, &mut app, 12, press(egui::Key::M));
    assert!(app.pick.selection.is_empty());
    run_frame_with(&ctx, &mut app, 13, press(egui::Key::P));
    assert!(
        app.is_assign_patch_open(),
        "with nothing selected P opens Assign patch"
    );
    assert_eq!(
        app.pick.mouse_tool,
        MouseTool::Select,
        "and leaves the move tool"
    );

    let faces = app.scene.elements_of(ElementKind::Face);
    app.select_explicitly(ElementKind::Face, &faces[..1]);
    run_frame_with(&ctx, &mut app, 14, press(egui::Key::M));
    run_frame_with(&ctx, &mut app, 15, press(egui::Key::P));
    assert_eq!(app.pick.mouse_tool, MouseTool::Move);
    assert!(
        app.transform.is_pivot_editing,
        "with a selection P is the pivot"
    );
}

#[test]
fn the_patch_tool_assigns_picked_faces_to_a_new_patch_and_unassigns_them_again() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let faces = app.scene.elements_of(ElementKind::Face);
    let press = |key| vec![key_press(key, egui::Modifiers::NONE)];
    run_frame_with(&ctx, &mut app, 10, press(egui::Key::P));
    app.select_explicitly(ElementKind::Face, &faces[..2]);
    app.patching.dialog.target = crate::app::patches::TargetChoice::New;
    app.patching.dialog.new_name = "floor".to_string();
    run_frames_from(&ctx, &mut app, 11, 1);
    run_frame_with(&ctx, &mut app, 12, press(egui::Key::Enter));
    let model = &app.document().unwrap().model;
    let floor = model.patch("floor").expect("the new patch");
    assert_eq!(floor.faces.len(), 2);
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Assign faces to floor")
    );
    assert!(
        app.notice_text()
            .unwrap()
            .starts_with("2 faces assigned to floor")
    );
    assert_eq!(
        app.patching.dialog.target,
        crate::app::patches::TargetChoice::Existing("floor".to_string()),
        "the dialog goes on with the new patch"
    );

    run_frame_with(&ctx, &mut app, 13, press(egui::Key::U));
    assert!(
        app.document()
            .unwrap()
            .model
            .patch("floor")
            .unwrap()
            .faces
            .is_empty()
    );
    assert!(app.notice_text().unwrap().starts_with("2 faces unassigned"));
    run_frame_with(&ctx, &mut app, 14, press(egui::Key::U));
    assert!(
        app.notice_text().unwrap().contains("unassigned already"),
        "{:?}",
        app.notice_text()
    );
}

#[test]
fn the_legend_deletes_a_patch_and_its_faces_fall_back_to_the_default_patch() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    assert!(app.open_path(&Path::new(FIXTURES).join("master.blockMeshDict")));
    run_frames(&ctx, &mut app, 2);
    let index = app
        .scene
        .patch_names()
        .iter()
        .position(|n| n == "inlet")
        .unwrap();
    app.handle_legend_event(
        crate::viewport::scene::legend::LegendEvent::Delete(FaceRole::Patch(index)),
        false,
    );
    assert!(app.document().unwrap().model.patch("inlet").is_none());
    assert!(
        app.notice_text()
            .unwrap()
            .starts_with("Patch inlet deleted")
    );
    app.handle_legend_event(
        crate::viewport::scene::legend::LegendEvent::Edit(FaceRole::Patch(0)),
        false,
    );
    assert!(
        app.patching.editor.is_some(),
        "Edit patch… opens the editor"
    );
}

#[test]
fn the_face_menu_belongs_to_the_patch_tool_and_its_pick_undoes_with_the_edit() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let rect = app.view.rect;
    // A spot over a face, away from its edges (a right-click on an edge opens the edge
    // menu).
    let candidates: Vec<egui::Pos2> = (0..40)
        .flat_map(|i| (0..30).map(move |j| (i, j)))
        .map(|(i, j)| rect.min + egui::vec2(i as f32 * 30.0 + 15.0, j as f32 * 20.0 + 15.0))
        .filter(|p| app.scene.model_point_at(PaneId::Main.index(), *p).is_some())
        .collect();
    let mut spots = Vec::new();
    for (k, spot) in candidates.into_iter().enumerate() {
        // Twice, as what is under the pointer is known a frame later.
        for frame in [2 + 2 * k, 3 + 2 * k] {
            run_frame_with(&ctx, &mut app, frame, vec![egui::Event::PointerMoved(spot)]);
        }
        if matches!(
            app.pick.hovered,
            Some(crate::viewport::scene::Hovered::Face(_))
        ) {
            spots.push(spot);
        }
    }
    let face_spot = spots[spots.len() / 2];
    let right_click = |app: &mut ViewportApp, frame: usize| {
        let button = |pressed| egui::Event::PointerButton {
            pos: face_spot,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        run_frame_with(
            &ctx,
            app,
            frame,
            vec![egui::Event::PointerMoved(face_spot), button(true)],
        );
        run_frame_with(&ctx, app, frame + 1, vec![button(false)]);
    };
    right_click(&mut app, 3000);
    assert!(
        app.patching.menu_faces.is_none(),
        "no patch menu outside the patch tool"
    );
    assert!(
        app.windows.element_menu.is_some(),
        "the block and face menu instead"
    );
    app.windows.element_menu = None;
    app.pick.selection.clear();

    run_frame_with(
        &ctx,
        &mut app,
        3002,
        vec![key_press(egui::Key::P, egui::Modifiers::NONE)],
    );
    right_click(&mut app, 3003);
    let picked: Vec<Vec<mesh_model::VertexId>> = app
        .pick
        .selection
        .explicit(ElementKind::Face)
        .iter()
        .cloned()
        .collect();
    assert_eq!(picked.len(), 1, "the right-clicked face is picked");
    assert!(app.patching.menu_faces.is_some(), "its menu is open");
    app.assign_faces_to(
        &picked,
        crate::editing::patches::PatchTarget::New {
            name: "picked".to_string(),
            patch_type: mesh_model::PatchType::Wall,
            groups: Vec::new(),
        },
    );
    assert!(app.document().unwrap().model.patch("picked").is_some());
    tap_and_wait(&ctx, &mut app, 3006, egui::Key::Z, egui::Modifiers::COMMAND);
    assert!(
        app.pick.selection.is_empty(),
        "one undo takes back the assignment and the pick together"
    );
    assert!(app.document().unwrap().model.patch("picked").is_none());

    let index = 0;
    let name = app.scene.patch_name(index).unwrap().to_string();
    app.handle_legend_event(
        crate::viewport::scene::legend::LegendEvent::AssignGroup(
            FaceRole::Patch(index),
            "walls".to_string(),
        ),
        false,
    );
    assert_eq!(
        app.document().unwrap().model.patch(&name).unwrap().groups,
        ["walls"]
    );
    assert_eq!(app.scene.group_names(), ["walls"]);
}
