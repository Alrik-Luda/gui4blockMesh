//! Clicks, boxes, filters, the implied selection and selecting from reports and the legend.

use super::*;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;
use crate::selection::SelectionFilter;
use crate::viewport::scene::DisplayMode;

#[test]
fn a_click_selects_shift_click_toggles_and_a_click_on_empty_space_clears() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Point)),
        &ctx,
    );
    let [(first, at_first), (second, at_second)] = two_points(&ctx, &app);
    click_held(&ctx, &mut app, 20, at_first, egui::Modifiers::NONE);
    assert_eq!(
        app.pick
            .selection
            .points()
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [first]
    );
    click_held(&ctx, &mut app, 30, at_second, egui::Modifiers::SHIFT);
    assert!(app.pick.selection.contains(first) && app.pick.selection.contains(second));
    click_held(&ctx, &mut app, 40, at_first, egui::Modifiers::SHIFT);
    assert!(!app.pick.selection.contains(first) && app.pick.selection.contains(second));
    assert_eq!(
        app.selection_status_text(false),
        "Tool: Select: Click: Points; selected 1 point"
    );
    assert_eq!(
        app.selection_status_text(true),
        "Tool: Select: Click (toggle): Points; selected 1 point"
    );
    let empty = app.view.rect.min + egui::vec2(5.0, 400.0);
    click_held(&ctx, &mut app, 50, empty, egui::Modifiers::NONE);
    assert!(app.pick.selection.is_empty(), "empty space clears");
}

#[test]
fn the_block_filter_picks_whole_blocks_and_the_face_filter_ignores_points() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let [(_, at_point), _] = two_points(&ctx, &app);
    app.handle_action(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Face)),
        &ctx,
    );
    click_held(&ctx, &mut app, 20, at_point, egui::Modifiers::NONE);
    assert!(
        app.pick.selection.is_empty() || app.pick.selection.points().len() >= 3,
        "a click on a point finds only the face around it, if any"
    );
    app.handle_action(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Block)),
        &ctx,
    );
    let middle = app.view.rect.center();
    click_held(&ctx, &mut app, 30, middle, egui::Modifiers::NONE);
    assert_eq!(app.pick.selection.points().len(), 8, "one hexahedral block");
    assert_eq!(
        app.scene
            .count_selected(ElementKind::Block, &app.pick.selection),
        (1, 0)
    );
    assert_eq!(
        app.scene
            .count_selected(ElementKind::Face, &app.pick.selection),
        (6, 0)
    );
    assert_eq!(
        app.scene
            .count_selected(ElementKind::Line, &app.pick.selection),
        (12, 0)
    );
}

#[test]
fn in_auto_mode_a_click_switches_the_kind_and_shift_click_never_does() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let [(point, at_point), _] = two_points(&ctx, &app);
    click_held(&ctx, &mut app, 20, at_point, egui::Modifiers::NONE);
    assert_eq!(app.pick.active_kind, ElementKind::Point);
    let middle = app.view.rect.center();
    click_held(&ctx, &mut app, 30, middle, egui::Modifiers::SHIFT);
    assert_eq!(
        app.pick.active_kind,
        ElementKind::Point,
        "Shift keeps the kind"
    );
    assert!(
        app.pick.selection.contains(point),
        "and a miss changes nothing"
    );
    assert_eq!(app.pick.selection.points().len(), 1);
    click_held(&ctx, &mut app, 40, middle, egui::Modifiers::NONE);
    assert_eq!(
        app.pick.active_kind,
        ElementKind::Face,
        "a plain click follows the face"
    );
    assert!(!app.pick.selection.contains(point) || app.pick.selection.points().len() > 1);
}

#[test]
fn the_box_tool_selects_what_it_encloses_of_the_current_kind() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (_, n_points, _) = app.scene.counts();
    app.handle_action(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Point)),
        &ctx,
    );
    run_frame_with(
        &ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::B, egui::Modifiers::NONE)],
    );
    assert_eq!(app.pick.mouse_tool, MouseTool::Box(BoxMode::Replace));
    let rect = app.view.rect;
    let (from, to) = (
        rect.min + egui::vec2(2.0, 2.0),
        rect.max - egui::vec2(2.0, 2.0),
    );
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        to,
        |_| {},
    );
    let n_seen = app.pick.selection.points().len();
    assert!(
        n_seen > 0 && n_seen < n_points,
        "only the visible points: {n_seen}"
    );

    app.handle_action(InputAction::SetDisplayMode(DisplayMode::XRay), &ctx);
    run_frames_from(&ctx, &mut app, 300, 2);
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        to,
        |_| {},
    );
    assert_eq!(
        app.pick.selection.points().len(),
        n_points,
        "X-ray takes them all"
    );

    app.handle_action(InputAction::ToggleBoxTool(BoxMode::Toggle), &ctx);
    assert_eq!(app.pick.mouse_tool, MouseTool::Box(BoxMode::Toggle));
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        to,
        |_| {},
    );
    assert!(app.pick.selection.is_empty(), "every point flipped");
    run_frame_with(
        &ctx,
        &mut app,
        400,
        vec![key_press(egui::Key::Escape, egui::Modifiers::NONE)],
    );
    assert_eq!(app.pick.mouse_tool, MouseTool::Select);
}

#[test]
fn a_selects_all_shift_a_none_and_i_inverts_and_f_fits_the_selection() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (_, n_points, _) = app.scene.counts();
    run_frame_with(
        &ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::A, egui::Modifiers::NONE)],
    );
    assert_eq!(app.pick.selection.points().len(), n_points);
    run_frame_with(
        &ctx,
        &mut app,
        11,
        vec![key_press(egui::Key::A, egui::Modifiers::SHIFT)],
    );
    assert!(app.pick.selection.is_empty());
    let [(point, _), _] = two_points(&ctx, &app);
    app.pick.selection.replace(ElementKind::Point, &[point]);
    run_frame_with(
        &ctx,
        &mut app,
        12,
        vec![key_press(egui::Key::I, egui::Modifiers::NONE)],
    );
    assert_eq!(app.pick.selection.points().len(), n_points - 1);
    assert!(!app.pick.selection.contains(point));

    app.pick.selection.replace(ElementKind::Point, &[point]);
    let whole = app.view.panes.end_camera(PaneId::Main);
    app.handle_action(InputAction::FitView, &ctx);
    let fitted = app.view.panes.end_camera(PaneId::Main);
    assert!(fitted.distance < whole.distance, "F fits the selection");
}

#[test]
fn a_report_click_selects_its_element_and_a_legend_click_the_faces_of_a_patch() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    let path = Path::new(FIXTURES).join("tutorials/rotatingCube.blockMeshDict");
    assert!(app.open_path(&path));
    run_frames(&ctx, &mut app, 2);
    let with_subject = (0..app.reports().len())
        .find(|i| app.reports().get(*i).is_some_and(|r| r.subject.is_some()))
        .unwrap();
    app.focus_report(with_subject, false);
    assert!(
        !app.pick.selection.is_empty(),
        "the reported element is selected"
    );
    let picked: usize = [
        ElementKind::Point,
        ElementKind::Line,
        ElementKind::Face,
        ElementKind::Block,
    ]
    .iter()
    .map(|k| app.pick.selection.explicit(*k).len())
    .sum();
    assert!(picked > 0, "and picked, not implied");

    let rows = app.scene.legend_rows(&app.view.options);
    let row = rows.iter().find(|r| r.is_patch).expect("a patch row");
    app.select_explicitly(ElementKind::Face, &app.scene.faces_with_role(&row.role));
    let n_faces = row
        .detail
        .split(", ")
        .last()
        .unwrap()
        .split(' ')
        .next()
        .unwrap();
    assert_eq!(
        app.pick
            .selection
            .explicit(ElementKind::Face)
            .len()
            .to_string(),
        n_faces,
        "{}",
        row.detail
    );
}

#[test]
fn opposite_faces_imply_the_rest_and_shift_i_picks_it() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let faces = app.scene.elements_of(ElementKind::Face);
    let top_and_bottom: Vec<Vec<mesh_model::VertexId>> = faces
        .iter()
        .filter(|f| !f.iter().any(|p| faces[0].contains(p)) || **f == faces[0])
        .cloned()
        .collect();
    assert_eq!(top_and_bottom.len(), 2, "a face and the one opposite it");
    app.select_explicitly(ElementKind::Face, &top_and_bottom);
    app.handle_action(
        InputAction::SetSelectionFilter(SelectionFilter::Only(ElementKind::Face)),
        &ctx,
    );
    assert_eq!(
        app.scene
            .count_selected(ElementKind::Face, &app.pick.selection),
        (2, 4)
    );
    assert_eq!(
        app.selection_status_text(false),
        "Tool: Select: Click: Faces; selected 2 faces, 4 implied, 8 points"
    );
    run_frames_from(&ctx, &mut app, 10, 2);
    run_frame_with(
        &ctx,
        &mut app,
        12,
        vec![key_press(egui::Key::I, egui::Modifiers::SHIFT)],
    );
    assert_eq!(
        app.scene
            .count_selected(ElementKind::Face, &app.pick.selection),
        (6, 0)
    );
    assert_eq!(app.pick.selection.explicit(ElementKind::Face).len(), 6);
}

#[test]
fn shift_on_a_legend_row_or_report_adds_its_faces_or_takes_them_out() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    // The legend over the view, where the check below looks for it.
    let _ = app
        .settings
        .session
        .update_viewport_preferences(|p| p.shows_side_panel = false);
    let path = Path::new(FIXTURES).join("master.blockMeshDict");
    assert!(app.open_path(&path));
    app.messages.panel.is_open = false;
    // Without regions, so the legend starts with the patches.
    let no_regions: Vec<mesh_model::ModelCommand> = app
        .document()
        .unwrap()
        .model
        .iter_blocks()
        .map(|(id, block)| {
            let mut block = block.clone();
            block.zone = None;
            mesh_model::ModelCommand::set_block(id, block)
        })
        .collect();
    change_file(&mut app, no_regions);
    run_frames(&ctx, &mut app, 6);
    let regions = app.scene.region_rows(&app.view.options);
    assert_eq!(regions.len(), 1, "only the default region");
    let rows = app.scene.legend_rows(&app.view.options);
    let patches: Vec<&crate::viewport::scene::legend::LegendRow> =
        rows.iter().filter(|r| r.is_patch).collect();
    let first = app.scene.faces_with_role(&patches[0].role);
    let second = app.scene.faces_with_role(&patches[1].role);
    app.select_explicitly(ElementKind::Face, &first);

    assert!(
        ctx.memory(|m| m.area_rect(egui::Id::new("patch_legend")))
            .is_some(),
        "the legend is drawn"
    );
    // The row's click as the legend reports it (where rows lie depends on the region part).
    let second_row =
        || crate::viewport::scene::legend::LegendEvent::Select(patches[1].role.clone());
    app.handle_legend_event(second_row(), true);
    assert_eq!(
        app.pick.selection.explicit(ElementKind::Face).len(),
        first.len() + second.len(),
        "Shift + click adds the second patch's faces"
    );
    app.handle_legend_event(second_row(), true);
    assert_eq!(
        app.pick.selection.explicit(ElementKind::Face).len(),
        first.len(),
        "again takes them out"
    );

    assert!(app.open_path(&Path::new(FIXTURES).join("tutorials/rotatingCube.blockMeshDict")));
    run_frames_from(&ctx, &mut app, 40, 2);
    let with_subject = (0..app.reports().len())
        .find(|i| app.reports().get(*i).is_some_and(|r| r.subject.is_some()))
        .unwrap();
    let faces = app.scene.elements_of(ElementKind::Face);
    app.select_explicitly(ElementKind::Face, &faces[..1]);
    let before = app.pick.selection.clone();
    app.focus_report(with_subject, true);
    assert!(
        app.pick.selection.points().is_superset(before.points()),
        "a report adds"
    );
    app.focus_report(with_subject, true);
    assert_eq!(app.pick.selection, before, "and takes out again");
}

#[test]
fn a_box_over_the_view_catches_every_block_in_it_whatever_hides_their_back_corners() {
    let ctx = egui::Context::default();
    let app = app_with_open_fixture(&ctx);
    assert_eq!(app.view.options.mode, DisplayMode::Surface);
    let n_blocks = app.scene.elements_of(ElementKind::Block).len();
    assert!(n_blocks > 0);
    let whole_view = app.view.rect;
    let caught =
        app.scene
            .elements_in_rect(PaneId::Main.index(), whole_view, ElementKind::Block, false);
    assert_eq!(
        caught.len(),
        n_blocks,
        "a block's back corners are hidden behind its own faces, but the block is seen"
    );
    // A box around only part of the view leaves the blocks it does not wholly enclose.
    let corner = egui::Rect::from_min_size(whole_view.min, egui::vec2(40.0, 40.0));
    assert!(
        app.scene
            .elements_in_rect(PaneId::Main.index(), corner, ElementKind::Block, false)
            .is_empty()
    );
}

#[test]
fn which_blocks_a_box_catches_does_not_depend_on_where_the_camera_looks_from() {
    let ctx = egui::Context::default();
    let mut app = ViewportApp::default();
    assert!(app.open_path(&Path::new(FIXTURES).join("master.blockMeshDict")));
    app.messages.panel.is_open = false;
    run_frames(&ctx, &mut app, 6);
    let n_blocks = app.scene.elements_of(ElementKind::Block).len();
    assert!(n_blocks > 1, "a model of several blocks");
    for (k, eye) in [
        DVec3::new(1.0, 0.8, 0.6),
        DVec3::new(-0.7, 0.5, 1.0),
        DVec3::new(0.2, -1.0, 0.4),
        DVec3::new(0.0, 0.0, 1.0),
    ]
    .into_iter()
    .enumerate()
    {
        app.view.panes.camera_mut(PaneId::Main).set_view_from(eye);
        app.handle_action(InputAction::FitAll, &ctx);
        run_frames_from(&ctx, &mut app, 100 + 10 * k, 8);
        let caught = app.scene.elements_in_rect(
            PaneId::Main.index(),
            app.view.rect,
            ElementKind::Block,
            false,
        );
        assert_eq!(caught.len(), n_blocks, "looking from {eye}");
    }
}
