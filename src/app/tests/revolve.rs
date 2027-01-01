//! Mesh > Shape > Revolve: the dialog opens on the picked points, edges and faces, about a picked
//! edge, and Apply sweeps them as one undo step; blocks are refused.

use super::*;
use crate::input::shortcuts::InputAction;
use crate::selection::ElementKind;

#[test]
fn revolving_an_outer_face_about_its_own_edge_makes_wedges_in_one_step() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let model = &app.document().unwrap().model;
    let n_blocks = model.iter_blocks().count();
    let loop_ids = model
        .iter_faces()
        .find(|(id, _)| model.find_blocks_using_face(*id).len() == 1)
        .map(|(_, f)| f.vertices.clone())
        .expect("an outer face");
    app.pick.selection.replace(ElementKind::Face, &loop_ids);
    app.pick
        .selection
        .add(ElementKind::Line, &[loop_ids[0], loop_ids[1]]);
    app.handle_action(InputAction::RevolveFaces, &ctx);
    let window = app.windows.revolve.as_mut().expect("the dialog opens");
    assert!(window.axis_edge.is_some(), "the picked edge gives the axis");
    window.is_full_rotation = false;
    // Away from the block the face belongs to: either sign works for one of them.
    window.angle_deg = 45.0;
    window.segments = 2;
    app.apply_revolve_window();
    if app.windows.revolve.is_some() {
        app.windows.revolve.as_mut().unwrap().angle_deg = -45.0;
        app.apply_revolve_window();
    }
    assert!(app.windows.revolve.is_none(), "Apply closes the dialog");
    let model = &app.document().unwrap().model;
    assert_eq!(model.iter_blocks().count(), n_blocks + 2);

    assert_eq!(
        app.history
            .edits
            .labels()
            .last()
            .map(Message::resolve)
            .as_deref(),
        Some("Revolve")
    );
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 200);
    let model = &app.document().unwrap().model;
    assert_eq!(model.iter_blocks().count(), n_blocks, "one undo step");
}

#[test]
fn a_picked_edge_alone_is_swept_into_faces_and_picking_the_axis_works_as_in_pattern() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let model = &app.document().unwrap().model;
    let n_faces = model.iter_faces().count();
    let (a, b) = model
        .iter_lines()
        .map(|(_, l)| (l.start, l.end))
        .next()
        .unwrap();
    app.pick.selection.replace(ElementKind::Line, &[a, b]);
    app.handle_action(InputAction::RevolveFaces, &ctx);
    let window = app.windows.revolve.as_mut().expect("the dialog opens");
    assert_eq!(
        window.source.edges.len(),
        1,
        "one edge alone is swept, not the axis"
    );
    assert!(window.axis_edge.is_none());
    // The axis is picked as in Pattern: arm "pick", click an edge.
    window.is_picking_axis = true;
    assert!(app.is_picking_pattern_axis());
    let model = &app.document().unwrap().model;
    let (c, d) = model
        .iter_lines()
        .map(|(_, l)| (l.start, l.end))
        .find(|&(c, d)| c != a && c != b && d != a && d != b)
        .unwrap();
    let hovered =
        crate::viewport::scene::Hovered::Line(crate::viewport::scene::HoveredLine { ends: (c, d) });
    app.pick_pattern_axis(Some(&hovered));
    let window = app.windows.revolve.as_mut().unwrap();
    assert!(!window.is_picking_axis);
    assert_eq!(window.axis_edge, Some((c, d)));
    window.is_full_rotation = false;
    window.angle_deg = 45.0;
    window.segments = 2;
    app.apply_revolve_window();
    assert!(app.windows.revolve.is_none(), "Apply closes the dialog");
    let model = &app.document().unwrap().model;
    assert_eq!(model.iter_faces().count(), n_faces + 2);
    assert_eq!(
        app.pick.selection.explicit(ElementKind::Line).len(),
        1,
        "the end edge is picked"
    );
}

#[test]
fn picked_blocks_are_not_revolved() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let model = &app.document().unwrap().model;
    let block = model.iter_blocks().next().unwrap().1.vertices.to_vec();
    app.pick.selection.replace(ElementKind::Block, &block);
    app.handle_action(InputAction::RevolveFaces, &ctx);
    assert!(app.windows.revolve.is_none());
    assert!(
        app.notice_text()
            .unwrap_or_default()
            .to_string()
            .contains("not blocks")
    );
}
