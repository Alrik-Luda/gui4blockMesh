//! The Subdivide tool and Join blocks.

use super::*;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;

/// The fixture's visible edge from (0,0,0.01) to (0.01,0,0.01) and where its middle is on
/// screen.
fn front_top_edge(app: &ViewportApp) -> ([mesh_model::VertexId; 2], egui::Pos2, egui::Pos2) {
    let ends = points_at(
        app,
        &[DVec3::new(0.0, 0.01, 0.01), DVec3::new(0.01, 0.01, 0.01)],
    );
    let a = screen_of(app, DVec3::new(0.0, 0.01, 0.01));
    let b = screen_of(app, DVec3::new(0.01, 0.01, 0.01));
    ([ends[0], ends[1]], a, b)
}

#[test]
fn a_click_on_an_edge_cuts_the_block_and_join_puts_it_back() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    run_frame_with(
        &ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::R, egui::Modifiers::COMMAND)],
    );
    assert_eq!(app.pick.mouse_tool, MouseTool::Subdivide);
    let (_, a, b) = front_top_edge(&app);
    let at = a + (b - a) * 0.3;
    run_frame_with(&ctx, &mut app, 11, vec![egui::Event::PointerMoved(at)]);
    run_frames_from(&ctx, &mut app, 12, 1);
    let target = app.subdivide.target.expect("the edge is found");
    assert!(
        (target.1 - 0.3).abs() < 0.05 || (target.1 - 0.7).abs() < 0.05,
        "{target:?}"
    );
    click(&ctx, &mut app, 13, at);
    assert_eq!(n_blocks(&app), 2, "cut in two");
    assert_eq!(
        app.pick.selection.points().len(),
        4,
        "the ring's new points are selected"
    );
    let xs: Vec<f64> = app
        .pick
        .selection
        .points()
        .iter()
        .map(|p| position_of(&app, *p).x)
        .collect();
    assert!(xs.iter().all(|x| (x - 0.003).abs() < 0.0006), "{xs:?}");

    app.handle_action(InputAction::LeaveTool, &ctx);
    let keys = app.scene.elements_of(ElementKind::Block);
    app.select_explicitly(ElementKind::Block, &keys);
    app.handle_action(InputAction::JoinBlocks, &ctx);
    assert_eq!(n_blocks(&app), 1, "joined again");
    assert_eq!(app.document().unwrap().model.iter_vertices().count(), 8);
    assert_eq!(app.pick.selection.explicit(ElementKind::Block).len(), 1);
}

#[test]
fn the_window_cuts_a_picked_edge_evenly() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let (ends, _, _) = front_top_edge(&app);
    app.handle_action(InputAction::ToggleSubdivideTool, &ctx);
    app.subdivide.cuts = 3;
    app.select_explicitly(ElementKind::Line, &[crate::selection::element_key(&ends)]);
    run_frames_from(&ctx, &mut app, 10, 2);
    app.cut_edge(ends[0], ends[1], 0.5);
    assert_eq!(n_blocks(&app), 4, "three cuts, four blocks");
    let cells: u32 = app
        .document()
        .unwrap()
        .model
        .iter_blocks()
        .map(|(_, b)| b.cells[0])
        .sum();
    assert!(cells >= 4, "{cells}");
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 20);
    assert_eq!(n_blocks(&app), 1, "one undo step");
}

#[test]
fn a_drag_along_the_edge_moves_the_ring_and_letting_go_cuts() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    app.handle_action(InputAction::ToggleSubdivideTool, &ctx);
    let (_, a, b) = front_top_edge(&app);
    let (from, to) = (a + (b - a) * 0.3, a + (b - a) * 0.8);
    run_frame_with(&ctx, &mut app, 50, vec![egui::Event::PointerMoved(from)]);
    let mut seen = Vec::new();
    drag(
        &ctx,
        &mut app,
        egui::PointerButton::Primary,
        from,
        to,
        |app| {
            seen.push(app.subdivide.target.map(|(_, t)| t));
        },
    );
    assert!(
        seen.iter().any(|t| t.is_some()),
        "the ring follows the drag"
    );
    assert_eq!(n_blocks(&app), 2);
    let xs: Vec<f64> = app
        .pick
        .selection
        .points()
        .iter()
        .map(|p| position_of(&app, *p).x)
        .collect();
    assert!(
        xs.iter().all(|x| (x - 0.008).abs() < 0.0008),
        "cut where let go: {xs:?}"
    );
}
