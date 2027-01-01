//! Assign region, the block menu, the region row of Edit block, Edit edge, the edge grading
//! toggle and Edit element.

use super::*;
use crate::app::block_window::DirectionGrading;
use crate::app::regions::RegionChoice;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use crate::selection::SelectionFilter;
use crate::viewport::panes::PaneId;
use text_src::Message;

/// The fixture's one block: its id and corners.
fn the_block(app: &ViewportApp) -> (mesh_model::BlockId, [mesh_model::VertexId; 8]) {
    let (id, block) = app.document().unwrap().model.iter_blocks().next().unwrap();
    (id, block.vertices)
}

/// The zone of block `id`.
fn zone_of(app: &ViewportApp, id: mesh_model::BlockId) -> Option<String> {
    app.document()
        .unwrap()
        .model
        .block(id)
        .unwrap()
        .zone
        .clone()
}

#[test]
fn shift_p_assigns_the_picked_blocks_to_a_new_region_and_u_takes_them_out() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, corners) = the_block(&app);
    run_frame_with(
        &ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::P, egui::Modifiers::SHIFT)],
    );
    assert!(app.is_assign_window_open() && !app.is_assign_patch_open());
    assert_eq!(app.pick.filter, SelectionFilter::Only(ElementKind::Block));
    app.select_explicitly(
        ElementKind::Block,
        &[crate::selection::element_key(&corners)],
    );
    app.region_state.dialog.target = RegionChoice::New;
    app.region_state.dialog.new_name = "fluid".to_string();
    run_frames_from(&ctx, &mut app, 11, 1);
    run_frame_with(
        &ctx,
        &mut app,
        12,
        vec![key_press(egui::Key::Enter, egui::Modifiers::NONE)],
    );
    assert_eq!(zone_of(&app, id).as_deref(), Some("fluid"));
    assert_eq!(
        app.region_state.dialog.target,
        RegionChoice::Existing("fluid".to_string()),
        "the window goes on with the new region"
    );
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Assign blocks to fluid")
    );
    run_frame_with(
        &ctx,
        &mut app,
        13,
        vec![key_press(egui::Key::U, egui::Modifiers::NONE)],
    );
    assert_eq!(zone_of(&app, id), None);
    run_frame_with(
        &ctx,
        &mut app,
        14,
        vec![key_press(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert!(!app.is_assign_window_open());
}

#[test]
fn the_block_menu_belongs_to_assign_region_and_picks_the_clicked_block() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, _) = the_block(&app);
    run_frame_with(
        &ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::P, egui::Modifiers::SHIFT)],
    );
    run_frames_from(&ctx, &mut app, 11, 2);
    let rect = app.view.rect;
    let spot = (0..40)
        .flat_map(|i| (0..30).map(move |j| (i, j)))
        .map(|(i, j)| rect.min + egui::vec2(i as f32 * 30.0 + 15.0, j as f32 * 20.0 + 15.0))
        .find(|p| app.scene.model_point_at(PaneId::Main.index(), *p).is_some())
        .expect("the block on screen");
    let button = |pressed| egui::Event::PointerButton {
        pos: spot,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    run_frame_with(
        &ctx,
        &mut app,
        20,
        vec![egui::Event::PointerMoved(spot), button(true)],
    );
    run_frame_with(&ctx, &mut app, 21, vec![button(false)]);
    assert_eq!(
        app.region_state.menu_blocks,
        Some(vec![id]),
        "the menu is open on the clicked block"
    );
    assert_eq!(app.picked_block_ids(), vec![id], "and it is picked");
    let blocks = app.region_state.menu_blocks.clone().unwrap();
    assert!(app.set_region_of(&blocks, Some("solid")));
    assert_eq!(zone_of(&app, id).as_deref(), Some("solid"));
    assert!(
        !app.set_region_of(&blocks, Some("two words")),
        "not one word"
    );
}

#[test]
fn f2_on_an_edge_grades_it_in_its_block_and_flip_turns_it_round() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, corners) = the_block(&app);
    let (start, end) = (corners[0], corners[1]);
    app.select_explicitly(
        ElementKind::Line,
        &[crate::selection::element_key(&[start, end])],
    );
    app.handle_action(InputAction::EditElement, &ctx);
    let window = app
        .windows
        .edge
        .as_mut()
        .expect("F2 on an edge opens Edit edge");
    assert_eq!(
        (window.start, window.end),
        (start, end),
        "as the block runs it"
    );
    window.grading = Some(DirectionGrading::Ratio(4.0));
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_edge_window();
    let entries = app
        .document()
        .unwrap()
        .model
        .block(id)
        .unwrap()
        .grading
        .edge_entries();
    assert!(entries[0].is_close_to(&mesh_model::GradingEntry::Single(4.0)));
    assert!(
        entries[1].is_close_to(&mesh_model::GradingEntry::Single(1.0)),
        "only that edge"
    );
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Edit edge")
    );

    app.handle_action(InputAction::EditEdge, &ctx);
    let window = app.windows.edge.as_mut().unwrap();
    assert_eq!(window.grading, Some(DirectionGrading::Ratio(4.0)));
    window.grading = window.grading.as_ref().map(DirectionGrading::reversed);
    app.apply_edge_window();
    let entries = app
        .document()
        .unwrap()
        .model
        .block(id)
        .unwrap()
        .grading
        .edge_entries();
    assert!(
        entries[0].is_close_to(&mesh_model::GradingEntry::Single(0.25)),
        "flipped"
    );
}

#[test]
fn an_edge_in_no_block_has_a_shape_but_no_grading_and_f2_with_nothing_says_so() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::EditElement, &ctx);
    assert!(
        app.notice_text()
            .unwrap()
            .contains("Select a block, a face or an edge")
    );
    let at = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 10, at, egui::Key::E, egui::Modifiers::ALT);
    let (newest, _) = newest_point(&app);
    let line = app
        .document()
        .unwrap()
        .model
        .iter_lines()
        .find(|(_, l)| l.start == newest || l.end == newest)
        .map(|(_, l)| (l.start, l.end))
        .expect("a free edge");
    app.select_explicitly(
        ElementKind::Line,
        &[crate::selection::element_key(&[line.0, line.1])],
    );
    app.handle_action(InputAction::EditElement, &ctx);
    let window = app.windows.edge.as_ref().expect("the shape can be edited");
    assert!(window.grading.is_none(), "no grading without a block");
}

#[test]
fn edge_grading_in_edit_block_sets_single_edges() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, corners) = the_block(&app);
    app.select_explicitly(
        ElementKind::Block,
        &[crate::selection::element_key(&corners)],
    );
    app.handle_action(InputAction::EditBlock, &ctx);
    let window = app.windows.block.as_mut().unwrap();
    assert!(!window.is_edge_grading);
    window.gradings[1] = DirectionGrading::Ratio(2.0);
    window.set_edge_grading(true);
    assert_eq!(
        window.edge_gradings[4],
        DirectionGrading::Ratio(2.0),
        "a changed direction carries over to its edges"
    );
    window.edge_gradings[5] = DirectionGrading::Ratio(3.0);
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_block_window();
    let block = app.document().unwrap().model.block(id).unwrap().clone();
    assert!(matches!(block.grading, mesh_model::Grading::Edge(_)));
    let entries = block.grading.edge_entries();
    for (edge, ratio) in [(4, 2.0), (5, 3.0), (6, 2.0), (7, 2.0), (0, 1.0)] {
        assert!(
            entries[edge].is_close_to(&mesh_model::GradingEntry::Single(ratio)),
            "edge {edge}: {:?}",
            entries[edge]
        );
    }
}

#[test]
fn f2_on_a_face_edits_its_patch_and_the_counts_of_its_two_directions_in_one_step() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, corners) = the_block(&app);
    let top = [corners[4], corners[5], corners[6], corners[7]];
    app.select_explicitly(ElementKind::Face, &[crate::selection::element_key(&top)]);
    app.handle_action(InputAction::EditElement, &ctx);
    let window = app
        .windows
        .face
        .as_mut()
        .expect("F2 on a face opens Edit face");
    assert!(!window.is_internal);
    assert_eq!(window.patch.as_deref(), Some("all"));
    let side = window.side.clone().expect("the face belongs to the block");
    assert_eq!(side.directions, [0, 1], "the top face lies in x1 and x2");
    window.counts = [6, 7];
    window.gradings[1] = DirectionGrading::Ratio(2.0);
    window.patch = None;
    run_frames_from(&ctx, &mut app, 10, 2);
    app.apply_face_window();
    let model = &app.document().unwrap().model;
    let block = model.block(id).unwrap();
    assert_eq!(block.cells, [6, 7, 10]);
    assert!(block.grading.edge_entries()[4].is_close_to(&mesh_model::GradingEntry::Single(2.0)));
    assert_eq!(
        model.patch("all").unwrap().faces.len(),
        5,
        "the face left its patch"
    );
    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Edit face")
    );
    tap_and_wait(&ctx, &mut app, 300, egui::Key::Z, egui::Modifiers::COMMAND);
    let model = &app.document().unwrap().model;
    assert_eq!(model.block(id).unwrap().cells, [10, 10, 10]);
    assert_eq!(
        model.patch("all").unwrap().faces.len(),
        6,
        "one undo for all of it"
    );
}

#[test]
fn a_shared_face_is_internal_and_the_regions_list_selects_a_regions_blocks() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, corners) = the_block(&app);
    let top = [corners[4], corners[5], corners[6], corners[7]];
    app.select_explicitly(ElementKind::Face, &[crate::selection::element_key(&top)]);
    let at = free_spot(&app);
    press_with_cursor_at(&ctx, &mut app, 10, at, egui::Key::E, egui::Modifiers::NONE);
    app.windows.block = None;
    app.select_explicitly(ElementKind::Face, &[crate::selection::element_key(&top)]);
    app.handle_action(InputAction::EditFace, &ctx);
    let window = app.windows.face.as_ref().unwrap();
    assert!(window.is_internal, "between the two blocks now");
    app.windows.face = None;

    assert!(app.set_region_of(&[id], Some("lower")));
    app.handle_action(InputAction::SelectNone, &ctx);
    app.select_region(Some("lower"), false);
    assert_eq!(app.picked_block_ids(), vec![id]);
    app.select_region(None, true);
    assert_eq!(
        app.picked_block_ids().len(),
        2,
        "Shift adds the blocks in no region"
    );
    let rows = app.scene.region_rows(&app.view.options);
    let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["lower", "default region"], "the region legend");
    assert_eq!(rows[0].detail, "1 block");
    app.handle_legend_event(
        crate::viewport::scene::legend::LegendEvent::SelectRegion(Some("lower".to_string())),
        false,
    );
    assert_eq!(app.picked_block_ids(), vec![id]);
    app.handle_action(InputAction::ToggleRegionColours, &ctx);
    assert!(app.view.options.colours_by_region);
    run_frames_from(&ctx, &mut app, 40, 2);
}

#[test]
fn a_right_click_on_a_face_offers_its_block_and_a_block_command_acts_on_the_block() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let model = &app.document().unwrap().model;
    let (face_id, face) = model
        .iter_faces()
        .find(|(id, _)| model.find_blocks_using_face(*id).len() == 1)
        .map(|(id, face)| (id, face.vertices.clone()))
        .expect("a boundary face");
    let block_id = model.find_blocks_using_face(face_id)[0];
    let hovered = crate::viewport::scene::Hovered::Face(crate::viewport::scene::HoveredFace {
        id: face_id,
        corners: face.clone(),
        owner: String::new(),
    });
    let menu = app
        .element_menu_for(Some(&hovered))
        .expect("a menu on a face");
    assert_eq!(menu.face, Some(face_id));
    assert_eq!(menu.blocks, vec![block_id]);
    assert!(
        app.pick
            .selection
            .explicit(ElementKind::Face)
            .contains(&crate::selection::element_key(&face)),
        "the face clicked is picked, so the face commands act on it"
    );
    // A block command from the menu picks the block first.
    app.pick_blocks(&menu.blocks);
    app.handle_action(InputAction::EditBlock, &ctx);
    assert_eq!(app.windows.block.as_ref().map(|w| w.block), Some(block_id));
}

#[test]
fn the_grading_preview_shows_the_edit_without_applying_it_and_goes_with_its_box() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, corners) = the_block(&app);
    let counts_before = app.document().unwrap().model.block(id).unwrap().cells;
    app.select_explicitly(
        ElementKind::Block,
        &[crate::selection::element_key(&corners)],
    );
    app.handle_action(InputAction::EditElement, &ctx);
    app.sync_grading_preview(&ctx);
    assert!(app.preview.commands.is_none(), "nothing edited yet");
    app.windows.block.as_mut().unwrap().counts[0] += 3;
    app.sync_grading_preview(&ctx);
    assert!(app.preview.commands.is_some(), "the edit is previewed");
    assert_eq!(
        app.document().unwrap().model.block(id).unwrap().cells,
        counts_before,
        "the model itself is untouched"
    );
    app.preview.is_wanted = false;
    app.sync_grading_preview(&ctx);
    assert!(app.preview.commands.is_none(), "the box cleared ends it");
    app.preview.is_wanted = true;
    app.sync_grading_preview(&ctx);
    app.windows.block = None;
    app.sync_grading_preview(&ctx);
    assert!(app.preview.commands.is_none(), "closing the window ends it");
}

#[test]
fn the_side_panel_holds_one_dialog_at_a_time() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, corners) = the_block(&app);
    let model = &app.document().unwrap().model;
    let face = model
        .iter_faces()
        .find(|(f, _)| model.find_blocks_using_face(*f).contains(&id))
        .map(|(_, face)| face.vertices.clone())
        .expect("a face of the block");
    // Edit face itself closes Edit block, so Edit block opens second: the panel closes
    // the face window that was there.
    let open_both = |app: &mut ViewportApp| {
        app.select_explicitly(
            ElementKind::Block,
            &[crate::selection::element_key(&corners)],
        );
        app.select_explicitly(ElementKind::Face, &[crate::selection::element_key(&face)]);
        app.handle_action(InputAction::EditFace, &ctx);
        run_frames_from(&ctx, app, 20, 1);
        app.select_explicitly(
            ElementKind::Block,
            &[crate::selection::element_key(&corners)],
        );
        app.handle_action(InputAction::EditElement, &ctx);
        run_frames_from(&ctx, app, 21, 1);
    };
    open_both(&mut app);
    assert!(app.windows.block.is_some(), "the newest stays");
    assert!(app.windows.face.is_none(), "the one before it is closed");
}

#[test]
fn the_variables_dialog_stays_beside_the_others() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::Variables, &ctx);
    run_frames_from(&ctx, &mut app, 20, 1);
    assert!(app.variables.is_window_open);
    let id = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .next()
        .unwrap()
        .0;
    let up = app
        .document()
        .unwrap()
        .model
        .vertex(id)
        .unwrap()
        .world_position
        + DVec3::Y * 1e-3;
    app.apply_element_edit(crate::app::element_section::Edit::PointTo(id, up));
    run_frames_from(&ctx, &mut app, 21, 1);
    assert!(app.step_tree.open.is_some(), "the step's dialog opened");
    assert!(app.variables.is_window_open, "and Variables is still there");
    app.handle_action(InputAction::ReferenceGeometry, &ctx);
    run_frames_from(&ctx, &mut app, 22, 2);
    assert!(app.windows.reference.is_some() && app.variables.is_window_open);
    assert!(app.step_tree.open.is_none(), "the others take turns");
}

#[test]
fn the_element_section_shows_the_picked_block_and_its_typed_length_and_cells_apply() {
    use crate::app::element_section::Edit;
    use crate::editing::element_info::{Subject, block_lengths};
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (id, corners) = the_block(&app);
    assert_eq!(app.element_subject(), Err(0), "nothing picked");
    app.select_explicitly(
        ElementKind::Block,
        &[crate::selection::element_key(&corners)],
    );
    run_frames_from(&ctx, &mut app, 30, 2);
    assert_eq!(app.element_subject(), Ok(Subject::Block(id)));
    let before = block_lengths(&app.document().unwrap().model, id).unwrap();
    app.apply_element_edit(Edit::BlockLength(
        id,
        0,
        crate::editing::steps::StepValue::number(before[0] * 2.0),
    ));
    let after = block_lengths(&app.document().unwrap().model, id).unwrap();
    assert!((after[0] - 2.0 * before[0]).abs() < 1e-12, "{after:?}");
    // Cells go through the block editor: pending until Apply.
    run_frames_from(&ctx, &mut app, 40, 2);
    let cells = app.document().unwrap().model.block(id).unwrap().cells;
    assert_eq!(app.windows.block.as_ref().map(|w| w.block), Some(id));
    app.windows.block.as_mut().unwrap().counts[1] = cells[1] + 2;
    app.section.is_pending = true;
    run_frames_from(&ctx, &mut app, 50, 2);
    assert_eq!(
        app.document().unwrap().model.block(id).unwrap().cells[1],
        cells[1],
        "nothing changes before Apply"
    );
    assert!(app.section.is_pending, "the edit stays pending");
    app.apply_block_window();
    run_frames_from(&ctx, &mut app, 60, 2);
    assert_eq!(
        app.document().unwrap().model.block(id).unwrap().cells[1],
        cells[1] + 2
    );
    assert!(!app.section.is_pending, "applied");
    // One undo per typed value.
    tap_and_wait(&ctx, &mut app, 70, egui::Key::Z, egui::Modifiers::COMMAND);
    tap_and_wait(&ctx, &mut app, 90, egui::Key::Z, egui::Modifiers::COMMAND);
    let undone = block_lengths(&app.document().unwrap().model, id).unwrap();
    assert!((undone[0] - before[0]).abs() < 1e-12);
}

#[test]
fn move_to_origin_puts_the_edited_pivot_at_the_origin_and_moves_nothing_else() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (_, corners) = the_block(&app);
    app.select_explicitly(
        ElementKind::Block,
        &[crate::selection::element_key(&corners)],
    );
    let before = app.document().unwrap().model.clone();
    app.transform
        .set_pivot(glam::DVec3::new(1.0, 2.0, 3.0), &app.pick.selection.clone());
    app.transform.is_pivot_editing = true;
    // What the button does.
    app.transform
        .set_pivot(glam::DVec3::ZERO, &app.pick.selection.clone());
    run_frames_from(&ctx, &mut app, 20, 2);
    assert_eq!(app.resting_pivot(), Some(glam::DVec3::ZERO));
    assert_eq!(
        app.document().unwrap().model,
        before,
        "only the pivot moves"
    );
}
