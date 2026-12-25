//! Patches, regions, references, geometry, templates and the order of corners as steps: each
//! tool, names that change, what follows what, and the file.

use super::step_builds::assert_travels;
use super::step_moves::{pick_block, type_in_tool};
use super::step_tree::{
    active, app_with_tree, assert_steps_give_the_model, corners_of, draw_box, exported, extrude,
    reopened, says, type_coordinate,
};
use super::*;
use crate::app::step_tree::Typed;
use crate::editing::patches::PatchTarget;
use crate::editing::references::{AxisMethod, PlaneMethod};
use crate::editing::step_builds::Build;
use crate::editing::step_marks::{Mark, ReferenceWay};
use crate::editing::steps::{Origin, StepAction, StepOutcome, StepValue};
use crate::selection::element_key;
use mesh_model::{PatchType, VertexId};

fn mark(app: &ViewportApp, index: usize) -> Mark {
    match &app.history.steps().steps()[index].action {
        StepAction::Mark(mark) => mark.as_ref().clone(),
        other => panic!("{other:?}"),
    }
}

/// Changes the mark of step `index` as its dialog does.
fn change(app: &mut ViewportApp, index: usize, change: impl FnOnce(&mut Mark)) {
    let mut own = mark(app, index);
    change(&mut own);
    app.take_typed(index, Typed::Mark(Box::new(own)));
}

fn n_steps(app: &ViewportApp) -> usize {
    app.history.steps().steps().len()
}

fn new_patch(name: &str) -> PatchTarget {
    PatchTarget::New {
        name: name.to_string(),
        patch_type: PatchType::Wall,
        groups: Vec::new(),
    }
}

/// How many faces each patch has.
fn patches(app: &ViewportApp) -> Vec<(String, usize)> {
    let model = &app.document().unwrap().model;
    (model.iter_patches())
        .map(|patch| (patch.name.clone(), patch.faces.len()))
        .collect()
}

fn named(patches: &[(&str, usize)]) -> Vec<(String, usize)> {
    (patches.iter())
        .map(|(name, n)| (name.to_string(), *n))
        .collect()
}

fn reference(app: &ViewportApp, name: &str) -> mesh_model::Reference {
    let model = &app.document().unwrap().model;
    crate::editing::references::reference_named(model, name)
        .expect("it is there")
        .clone()
}

/// Lets the dialogs of the steps draw.
fn draw_dialogs(ctx: &egui::Context, app: &mut ViewportApp, steps: std::ops::Range<usize>) {
    for index in steps {
        app.open_step(index);
        run_frames_from(ctx, app, 40 + 4 * index, 2);
    }
}

#[test]
fn faces_go_into_patches_and_a_new_name_goes_on_through_the_steps() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "patch_steps");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    let side = |i: [usize; 4]| i.map(|i| b[i]).to_vec();
    app.assign_faces_to(&[side([0, 1, 5, 4])], new_patch("walls"));
    app.assign_faces_to(
        &[side([3, 2, 6, 7])],
        PatchTarget::Existing("walls".to_string()),
    );
    assert_eq!(n_steps(&app), 11, "{:?}", app.notice_text());
    assert_eq!(patches(&app), named(&[("walls", 2)]));
    app.assign_faces_to(&[side([4, 5, 6, 7])], new_patch("lid"));
    app.assign_faces_to(
        &[side([1, 2, 6, 5])],
        PatchTarget::Existing("walls".to_string()),
    );
    assert_eq!(n_steps(&app), 13, "another patch was in between");
    let origins = app.history.steps().origins();
    assert_eq!(origins[12], [Origin::Step(10)].into());
    assert_steps_give_the_model(&app);

    // The patch gets another name where it is made; the later step goes on with it.
    change(&mut app, 10, |own| match own {
        Mark::Faces {
            to: Some(PatchTarget::New { name, .. }),
            ..
        } => *name = "sides".to_string(),
        _ => unreachable!(),
    });
    assert_eq!(patches(&app), named(&[("lid", 1), ("sides", 3)]));
    assert_eq!(active(&app).len(), 13);

    // Without the step that makes it, faces cannot go into it.
    app.suppress_step(10, true);
    let StepOutcome::Refused(reason) = &app.history.steps().steps()[12].outcome else {
        panic!("refused");
    };
    assert!(reason.resolve().contains("no patch named sides"));
    app.suppress_step(10, false);

    // An extrusion takes the lid between two blocks; then the assignment does nothing.
    let mut back = assert_travels(&ctx, &mut app, "patch_steps_back");
    draw_dialogs(&ctx, &mut back, 10..13);
}

#[test]
fn a_patch_is_edited_grouped_deleted_and_the_default_patch_named() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "patch_edits");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    let side = |i: [usize; 4]| i.map(|i| b[i]).to_vec();
    app.assign_faces_to(&[side([0, 1, 5, 4])], new_patch("front"));
    app.assign_faces_to(&[side([3, 2, 6, 7])], new_patch("back"));
    run_frames_from(&ctx, &mut app, 20, 2);
    let edit = |app: &mut ViewportApp, name: &str, new: &str, patch_type: PatchType| {
        let index = (0..app.scene.patch_names().len())
            .find(|i| app.scene.patch_name(*i) == Some(name))
            .unwrap();
        let role = crate::viewport::scene::FaceRole::Patch(index);
        app.handle_legend_event(
            crate::viewport::scene::legend::LegendEvent::Edit(role),
            false,
        );
        let factor = app.metres_per_unit();
        let editor = app.patching.editor.as_mut().unwrap();
        editor.name = new.to_string();
        editor.patch_type = crate::app::patch_types::TypeFields::of(&patch_type, factor);
        app.apply_patch_editor();
        run_frames_from(&ctx, app, 30, 2);
    };
    let cyclic = PatchType::Cyclic {
        neighbour_patch: "back".to_string(),
        transform: Default::default(),
    };
    edit(&mut app, "front", "front", cyclic);
    edit(&mut app, "front", "near", {
        PatchType::Cyclic {
            neighbour_patch: "back".to_string(),
            transform: Default::default(),
        }
    });
    assert_eq!(n_steps(&app), 13, "one edit: {:?}", app.notice_text());
    let partner = |app: &ViewportApp| {
        let model = &app.document().unwrap().model;
        let back = model.patch("back").unwrap();
        back.patch_type.neighbour_patch().map(str::to_string)
    };
    assert_eq!(partner(&app).as_deref(), Some("near"), "coupled back");
    assert_steps_give_the_model(&app);

    // The first name changes: the edit still is of that patch.
    change(&mut app, 10, |own| match own {
        Mark::Faces {
            to: Some(PatchTarget::New { name, .. }),
            ..
        } => *name = "south".to_string(),
        _ => unreachable!(),
    });
    assert_eq!(patches(&app), named(&[("back", 1), ("near", 1)]));
    app.suppress_step(12, true);
    assert_eq!(patches(&app), named(&[("back", 1), ("south", 1)]));
    assert_eq!(partner(&app), None);
    app.suppress_step(12, false);

    assert!(app.take_mark(
        Message::new(text_src::status::step::DELETE_PATCH).with("name", "back"),
        Mark::DeletePatch("back".to_string()),
    ));
    assert!(app.take_mark(
        Message::new(text_src::status::step::EDIT_DEFAULT_PATCH),
        Mark::EditPatch {
            patch: None,
            name: "rest".to_string(),
            patch_type: PatchType::Patch,
            groups: Vec::new(),
            couples_partner: false,
        },
    ));
    assert!(app.take_mark(
        Message::new(text_src::status::step::ASSIGN_GROUP).with("group", "ends"),
        Mark::Group {
            patches: vec!["near".to_string()],
            group: "ends".to_string(),
        },
    ));
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "patch_edits_back");
    draw_dialogs(&ctx, &mut back, 10..16);
}

#[test]
fn blocks_go_into_a_region_and_the_pieces_of_a_cut_one_too() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "region_steps");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    app.cut_edge(b[0], b[1], 0.5);
    app.suppress_step(10, true);
    pick_block(&mut app, 9);
    let blocks = app.picked_block_ids();
    assert!(app.set_region_of(&blocks, Some("solid")));
    app.suppress_step(10, false);
    let zones = |app: &ViewportApp| -> Vec<Option<String>> {
        let model = &app.document().unwrap().model;
        model.iter_blocks().map(|(_, b)| b.zone.clone()).collect()
    };
    let solid = Some("solid".to_string());
    assert_eq!(zones(&app), [solid.clone(), solid]);
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "region_back");
    draw_dialogs(&ctx, &mut back, 10..12);
}

#[test]
fn a_reference_follows_what_it_was_made_from_and_what_uses_it_follows_it() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "reference_steps");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    // A plane above the top face, by a variable.
    let top = element_key(&[b[4], b[5], b[6], b[7]]);
    app.select_explicitly(ElementKind::Face, &[top]);
    app.open_reference_window();
    let window = app.reference_window.as_mut().unwrap();
    window.plane_method = Some(PlaneMethod::Offset(0.0));
    window.offset = 0.5;
    app.take_reference_window();
    assert_eq!(n_steps(&app), 11, "{:?}", app.notice_text());
    assert!(app.selection.references().contains("Plane1"));
    assert_eq!(reference(&app, "Plane1").origin().z, 1.5);
    change(&mut app, 10, |own| match own {
        Mark::Reference(reference) => {
            reference.value = StepValue {
                value: 0.0,
                expression: Some("L".to_string()),
            };
        }
        _ => unreachable!(),
    });
    assert_eq!(reference(&app, "Plane1").origin().z, 3.0);
    // Points onto the plane; the box is made higher, and all goes along.
    app.select_explicitly(ElementKind::Point, &[vec![b[0]], vec![b[1]]]);
    app.selection.toggle_reference("Plane1");
    app.snap_to_plane(false);
    assert_eq!(n_steps(&app), 12, "{:?}", app.notice_text());
    let z = |app: &ViewportApp, id: VertexId| {
        let model = &app.document().unwrap().model;
        model.vertex(id).unwrap().world_position.z
    };
    assert_eq!(z(&app, b[0]), 3.0);
    assert!(app.history.steps().origins()[11].contains(&Origin::Step(10)));
    for corner in 4..8 {
        type_coordinate(&mut app, 9, corner, 2, "4");
    }
    assert_eq!((z(&app, b[0]), z(&app, b[1])), (6.0, 6.0));

    // The plane itself is moved, twice, and goes on from where the step made it.
    app.selection.replace_reference("Plane1");
    app.move_selection_by(
        DVec3::Z,
        crate::app::transform::Placement::Dragged,
        crate::editing::relations::ConflictPolicy::Refuse,
    );
    type_in_tool(&mut app, MouseTool::Move, 2, "2.5");
    app.mouse_tool = MouseTool::Select;
    assert_eq!(n_steps(&app), 13, "{:?}", app.notice_text());
    assert_eq!(reference(&app, "Plane1").origin().z, 8.5);

    // A new name goes on through the steps.
    change(&mut app, 10, |own| match own {
        Mark::Reference(reference) => reference.name = "roof".to_string(),
        _ => unreachable!(),
    });
    assert_eq!(active(&app).len(), 13);
    assert_eq!(reference(&app, "roof").origin().z, 8.5);
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "reference_back");
    draw_dialogs(&ctx, &mut back, 10..13);
    back.click_step(12);
    assert!(back.selection.references().contains("roof"));

    app.selection.replace_reference("roof");
    app.handle_action(InputAction::DeleteSelection, &ctx);
    assert_eq!(n_steps(&app), 14, "{:?}", app.notice_text());
    assert!(
        app.document()
            .unwrap()
            .model
            .settings()
            .references
            .is_empty()
    );
    assert_travels(&ctx, &mut app, "reference_deleted");
    app.suppress_step(10, true);
    assert_eq!(active(&app).len(), 10, "all that uses it goes with it");
}

#[test]
fn a_ring_about_a_reference_axis_follows_the_axis() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "axis_steps");
    draw_box(&mut app);
    let axis_at = super::step_tree::vertex(&mut app, DVec3::new(3.0, 0.0, 0.0));
    app.select_explicitly(ElementKind::Point, &[vec![axis_at]]);
    app.open_reference_window();
    let window = app.reference_window.as_mut().unwrap();
    window.is_plane = false;
    window.name = "Axis1".to_string();
    window.axis_method = Some(AxisMethod::World(2));
    app.take_reference_window();
    let Mark::Reference(step) = mark(&app, 11) else {
        panic!("a reference");
    };
    assert_eq!(step.way, ReferenceWay::Axis(AxisMethod::World(2)));
    pick_block(&mut app, 9);
    app.open_replicate_window(crate::app::replicate_window::ReplicateMode::Polar);
    app.hovered_reference = Some("Axis1".to_string());
    app.pick_pattern_axis(None);
    app.replicate_window.as_mut().unwrap().copies = 1;
    app.apply_replicate_window();
    assert_eq!(n_steps(&app), 13, "{:?}", app.notice_text());
    let furthest = |app: &ViewportApp| {
        let model = &app.document().unwrap().model;
        (model.iter_vertices()).fold(f64::MIN, |most, (_, v)| most.max(v.world_position.x))
    };
    assert!((furthest(&app) - 6.0).abs() < 1e-12);
    type_coordinate(&mut app, 10, 0, 0, "4");
    assert!((furthest(&app) - 8.0).abs() < 1e-12);
    let mut back = assert_travels(&ctx, &mut app, "axis_back");
    draw_dialogs(&ctx, &mut back, 11..13);
}

#[test]
fn a_template_gets_other_sizes_and_what_stands_on_it_stays() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "template_steps");
    app.open_template_window();
    let window = app.template_window.as_mut().unwrap();
    window.kind = crate::editing::templates::TemplateKind::Channel;
    window.at = DVec3::new(1.0, 0.0, 0.0);
    app.insert_template();
    assert_eq!((n_steps(&app), n_blocks(&app)), (1, 3));
    assert!(!patches(&app).is_empty());
    let model = &app.document().unwrap().model;
    let end = model.iter_blocks().last().unwrap().1.vertices;
    let loops = mesh_model::hex_face_loops(&end);
    let outer = (loops.iter())
        .find(|l| {
            let id = model.find_face_by_loop(&l[..]).unwrap();
            model.find_blocks_using_face(id).len() == 1
        })
        .unwrap()
        .to_vec();
    extrude(&mut app, &[outer]);
    assert_eq!((n_steps(&app), n_blocks(&app)), (2, 4));
    let mut build = match &app.history.steps().steps()[0].action {
        StepAction::Build(build) => build.as_ref().clone(),
        other => panic!("{other:?}"),
    };
    let Build::Template { sizes, at, .. } = &mut build else {
        panic!("a template");
    };
    sizes[2] = StepValue {
        value: 0.0,
        expression: Some("n/2.0".to_string()),
    };
    at.position.x = 0.0;
    app.take_typed(0, Typed::Build(Box::new(build)));
    assert_eq!((active(&app).len(), n_blocks(&app)), (2, 4));
    let model = &app.document().unwrap().model;
    let n_at_end = (model.iter_vertices())
        .filter(|(_, v)| (v.world_position.x - 3.5).abs() < 1e-12)
        .count();
    assert!(n_at_end >= 4);
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "template_back");
    draw_dialogs(&ctx, &mut back, 0..2);
}

#[test]
fn corners_are_ordered_again_where_the_block_is_by_then() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "reorder_steps");
    draw_box(&mut app);
    pick_block(&mut app, 9);
    app.open_reorder_window();
    let window = app.reorder_window.as_mut().unwrap();
    (window.x1, window.x2) = (4, 0);
    app.apply_reorder(false);
    assert_eq!(n_steps(&app), 11, "{:?}", app.notice_text());
    let first_axis = |app: &ViewportApp| {
        let model = &app.document().unwrap().model;
        let block = model.iter_blocks().next().unwrap().1;
        crate::editing::reorder::block_axes(model, block)[0].normalize()
    };
    assert!(first_axis(&app).distance(DVec3::Z) < 1e-12);
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "reorder_back");
    draw_dialogs(&ctx, &mut back, 10..11);
    back.suppress_step(10, true);
    assert!(first_axis(&back).distance(DVec3::X) < 1e-12);
}

#[test]
fn patches_and_regions_changed_in_the_file_become_steps() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "outside_marks");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    app.assign_faces_to(
        &[vec![b[0], b[1], b[5], b[4]], vec![b[3], b[2], b[6], b[7]]],
        new_patch("walls"),
    );
    let text = exported(&mut app);
    let boundary = text.find("\nboundary").unwrap();
    let (before, own) = text.split_at(boundary);
    let end = own.find("\n);").unwrap();
    let faces = "faces ((4 5 6 7));";
    for (name, patches) in [
        ("added", format!("lid {{ type patch; {faces} }}")),
        (
            "typed",
            "walls { type patch; faces ((0 1 5 4)); }".to_string(),
        ),
    ] {
        let kept = if name == "added" {
            &own[..end]
        } else {
            "\nboundary\n("
        };
        let edited = format!("{before}{kept}\n{patches}{}", &own[end..]);
        let edited = edited.replacen(
            "hex (0 1 2 3 4 5 6 7) (",
            "hex (0 1 2 3 4 5 6 7) solid (",
            1,
        );
        let mut back = reopened(&ctx, &format!("outside_marks_{name}"), &edited);
        assert!(
            says(&back, "other values"),
            "{name}: {:?}",
            back.reports()
                .iter()
                .map(|r| r.message.resolve())
                .collect::<Vec<_>>()
        );
        let expected = match name {
            "added" => named(&[("lid", 1), ("walls", 2)]),
            _ => named(&[("walls", 1)]),
        };
        assert_eq!(super::step_marks::patches(&back), expected);
        let model = &back.document().unwrap().model;
        let block = model.iter_blocks().next().unwrap().1;
        assert_eq!(block.zone.as_deref(), Some("solid"));
        assert_steps_give_the_model(&back);
        assert_travels(&ctx, &mut back, &format!("outside_marks_{name}_again"));
    }
}

#[test]
fn geometry_is_added_projected_onto_and_kept_in_the_file() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "geometry_steps");
    draw_box(&mut app);
    let entry = ::geometry::GeometryEntry {
        name: "ball".to_string(),
        shape: ::geometry::GeometryShape::Sphere {
            centre: DVec3::new(0.5, 0.5, 0.5),
            radius: 0.8660254,
        },
    };
    let label = Message::new(text_src::status::step::ADD_GEOMETRY);
    assert!(app.take_mark(label, Mark::Geometry(entry)));
    let b = corners_of(&app, 9);
    app.select_explicitly(ElementKind::Line, &[element_key(&[b[4], b[5]])]);
    let project = crate::input::shortcuts::EdgeShapeChoice::Project;
    app.handle_action(InputAction::SetEdgeShape(project), &ctx);
    app.apply_project_window();
    assert_eq!(n_steps(&app), 12, "{:?}", app.notice_text());
    assert!(app.history.steps().origins()[11].contains(&Origin::Step(10)));
    assert_steps_give_the_model(&app);
    let mut back = assert_travels(&ctx, &mut app, "geometry_back");
    draw_dialogs(&ctx, &mut back, 10..12);
    // A point moved in the file as well: the geometry is still the step's.
    let text = exported(&mut back).replacen("(1 1 1)", "(1 1 1.5)", 1);
    let back = reopened(&ctx, "geometry_changed", &text);
    assert!(says(&back, "1 point moved"));
    assert_eq!(n_steps(&back), 13);
}

#[test]
fn edit_face_sets_patch_and_cells_and_a_plane_alone_has_no_size() {
    let ctx = egui::Context::default();
    let mut app = app_with_tree(&ctx, "edit_face_steps");
    draw_box(&mut app);
    let b = corners_of(&app, 9);
    app.assign_faces_to(&[vec![b[0], b[1], b[5], b[4]]], new_patch("walls"));
    let top = element_key(&[b[4], b[5], b[6], b[7]]);
    app.select_explicitly(ElementKind::Face, std::slice::from_ref(&top));
    app.open_face_window();
    let window = app.face_window.as_mut().unwrap();
    window.patch = Some("walls".to_string());
    window.counts[0] = 17;
    app.apply_face_window();
    assert_eq!(n_steps(&app), 12, "the patch went on with the step before");
    assert_eq!(patches(&app), named(&[("walls", 2)]));
    let model = &app.document().unwrap().model;
    assert!(model.iter_blocks().next().unwrap().1.cells.contains(&17));
    app.handle_action(InputAction::Undo, &ctx);
    let _ = wait_until_idle(&ctx, &mut app, 200);
    assert_eq!((n_steps(&app), patches(&app)), (11, named(&[("walls", 1)])));

    app.select_explicitly(ElementKind::Face, &[top]);
    app.open_reference_window();
    app.take_reference_window();
    app.transform_selection(
        crate::editing::PointMap::Scale {
            pivot: DVec3::ZERO,
            factors: DVec3::splat(2.0),
        },
        crate::app::transform::Placement::Dragged,
        crate::editing::relations::ConflictPolicy::Refuse,
    );
    assert_eq!(n_steps(&app), 12);
    assert!(app.notice_text().unwrap().contains("no size"));
}
