//! The side panel's Inventory section: both views draw, and a picked element is revealed.

use super::*;
use crate::selection::ElementKind;

#[test]
fn the_inventory_draws_both_views_and_reveals_a_picked_point() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    assert!(!app.inventory.is_open, "the inventory starts collapsed");
    app.inventory.is_open = true;
    let point = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .next()
        .unwrap()
        .0;
    app.pick.selection.replace(ElementKind::Point, &[point]);
    run_frames_from(&ctx, &mut app, 6, 2);
    assert!(app.inventory.reveal.is_none(), "the reveal was used");
    assert!(app.section.last_subject.is_some());

    app.inventory.is_by_hierarchy = true;
    let other = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .nth(3)
        .unwrap()
        .0;
    app.pick.selection.replace(ElementKind::Point, &[other]);
    run_frames_from(&ctx, &mut app, 8, 3);
    assert!(app.inventory.reveal.is_none());
    assert!(app.inventory.is_by_hierarchy);
}

#[test]
fn a_pick_made_while_collapsed_is_revealed_when_the_inventory_opens() {
    let ctx = egui::Context::default();
    let mut app = app_with_open_fixture(&ctx);
    let point = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .nth(2)
        .unwrap()
        .0;
    app.pick.selection.replace(ElementKind::Point, &[point]);
    run_frames_from(&ctx, &mut app, 6, 2);
    assert!(!app.inventory.is_open);
    assert!(
        app.section.last_subject.is_some(),
        "the pick is known while collapsed"
    );
    // What a click on the heading does.
    app.inventory.is_open = true;
    app.inventory.reveal = app.section.last_subject;
    run_frames_from(&ctx, &mut app, 6, 2);
    assert!(app.inventory.reveal.is_none(), "the reveal was used");
}
