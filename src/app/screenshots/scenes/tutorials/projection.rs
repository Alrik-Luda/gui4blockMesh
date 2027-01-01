//! Tutorial 7, "A CAD part": an S-shaped duct from a round to an elliptic section, read from a
//! STEP file, with an O-grid projected onto it.

use glam::DVec3;
use mesh_model::VertexId;

use super::super::super::{Stage, Step};
use super::super::kit::{self, cells};
use super::super::{act, snap_as, view_from, with};
use crate::app::step_tree::Typed;
use crate::editing::step_builds::Build;
use crate::editing::steps::{StepAction, StepValue};
use crate::editing::templates::TemplateKind;
use crate::input::shortcuts::{EdgeShapeChoice, InputAction};
use crate::selection::ElementKind;
use crate::viewport::scene::DisplayMode;

/// The part, from the fixtures' folder.
const PART: &str = "../../../docs/user/examples/s-duct/s-duct.step";
/// Its radius at the inlet, half the width and height of its outlet, how far the outlet is up,
/// and its length (mm).
const RADIUS: f64 = 50.0;
const OUTLET: [f64; 2] = [80.0, 35.0];
const RISE: f64 = 60.0;
const LENGTH: f64 = 300.0;
/// The cuts across the duct.
const CUTS: u32 = 3;

/// The tutorial.
pub(super) fn steps() -> Vec<Step> {
    let parts = [part(), blocks(), project(), finish()];
    parts.into_iter().flatten().collect()
}

/// The view of the whole duct, its outlet in front.
fn overview() -> Vec<Step> {
    view_from(DVec3::new(0.9, 0.35, 0.6))
}

/// The points on the wall: four at each end and at each cut, without those of the core.
fn on_wall(stage: &Stage<'_>) -> Vec<VertexId> {
    let blocks = super::super::model(stage).iter_blocks();
    let mut count = std::collections::BTreeMap::new();
    for (_, block) in blocks {
        for id in block.vertices {
            *count.entry(id).or_insert(0) += 1;
        }
    }
    // At an end a corner of the core belongs to three blocks, one of the wall to two.
    let is_wall = |id: &VertexId, n: usize| {
        let z = kit::place(stage, *id).z;
        let is_end = z.abs() < 1e-3 || (z - LENGTH).abs() < 1e-3;
        n == if is_end { 2 } else { 4 }
    };
    let found = count.iter().filter(|(id, n)| is_wall(id, **n));
    found.map(|(id, _)| *id).collect()
}

/// The edges on the wall that run along the duct, or round it.
fn wall_edges(stage: &Stage<'_>, is_along: bool) -> Vec<Vec<VertexId>> {
    let wall = on_wall(stage);
    let lines = super::super::model(stage).iter_lines();
    let on_wall = lines
        .map(|(_, line)| [line.start, line.end])
        .filter(|ends| ends.iter().all(|id| wall.contains(id)));
    on_wall
        .filter(|[a, b]| {
            let rise = kit::place(stage, *a).z - kit::place(stage, *b).z;
            (rise.abs() > 30.0) == is_along
        })
        .map(Vec::from)
        .collect()
}

/// The part, read and shown.
fn part() -> Vec<Step> {
    let mut steps = vec![
        kit::new_case("s-duct", "mm"),
        with(|stage| {
            let path = stage.fixtures.join(PART);
            stage.app.begin_geometry_import(&path);
            stage.app.finish_reading_import();
        }),
    ];
    steps.extend(overview());
    steps.extend(snap_as("tutorial/projection-01-import"));
    steps.push(with(|stage| {
        stage.app.apply_geometry_import();
        stage.app.geometry.is_window_open = false;
        stage.quiet();
    }));
    steps.extend(overview());
    steps.extend(snap_as("tutorial/projection-02-part"));
    steps
}

/// The O-grid, its far end made square.
fn blocks() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        stage.app.open_template_window();
        let unit = kit::factor(stage);
        let window = stage.app.windows.template.as_mut().expect("the window");
        window.kind = TemplateKind::OGridImproved;
        window.group = TemplateKind::OGridImproved.group();
        window.size.radius = RADIUS * unit;
        window.size.depth = LENGTH * unit;
        window.size.cells = 10;
        stage.app.insert_template();
        stage.app.windows.template = None;
        kit::let_go(stage);
        let end = kit::points_where(stage, |p| (p.z - LENGTH).abs() < 1e-3);
        assert_eq!(end.len(), 17, "the points of the outlet");
        kit::pick_points(stage, &end);
        stage.act(InputAction::ToggleScaleTool);
        let middle = DVec3::new(0.0, 0.0, LENGTH) * kit::factor(stage);
        let picks = stage.app.pick.selection.clone();
        stage.app.transform.set_pivot(middle, &picks);
        for (axis, half) in OUTLET.into_iter().enumerate() {
            stage
                .app
                .commit_dialog_value(axis, &(half / RADIUS).to_string());
        }
        stage.app.leave_transform_tools();
        stage.act(InputAction::ToggleMoveTool);
        stage.app.commit_dialog_value(1, &RISE.to_string());
        stage.quiet();
    })];
    steps.extend(overview());
    steps.push(act(InputAction::SetDisplayMode(DisplayMode::XRay)));
    steps.extend(snap_as("tutorial/projection-03-ends"));
    steps
}

/// The edges along and around the duct, projected onto the part.
fn project() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        kit::let_go(stage);
        let along = wall_edges(stage, true);
        assert_eq!(along.len(), 8, "the edges along the duct");
        kit::pick(stage, ElementKind::Line, &along);
        stage.act(InputAction::SetEdgeShape(EdgeShapeChoice::Project));
    })];
    steps.extend(snap_as("tutorial/projection-04-project"));
    steps.push(with(|stage| {
        stage.app.apply_project_window();
        kit::let_go(stage);
        stage.act(InputAction::ToggleSubdivideTool);
        stage.app.subdivide.cuts = CUTS;
        let along = wall_edges(stage, true);
        kit::pick(stage, ElementKind::Line, &along[..1]);
    }));
    steps.extend(snap_as("tutorial/projection-05-subdivide"));
    steps.push(with(|stage| {
        let edge = stage
            .app
            .pick
            .selection
            .explicit(ElementKind::Line)
            .first()
            .cloned();
        let edge = edge.expect("the edge along");
        stage.app.cut_edge(edge[0], edge[1], 0.5);
        kit::let_go(stage);
        assert_eq!(kit::n_blocks(stage), 12 * (CUTS as usize + 1));
        // Those at the ends stay arcs: the part's flat ends are nearer to them than its wall.
        let mut rings = wall_edges(stage, false);
        rings.retain(|ends| {
            let z = kit::place(stage, ends[0]).z;
            z > 1.0 && z < LENGTH - 1.0
        });
        assert_eq!(rings.len(), 8 * CUTS as usize, "the rings");
        kit::pick(stage, ElementKind::Line, &rings);
        stage.act(InputAction::SetEdgeShape(EdgeShapeChoice::Project));
    }));
    steps.extend(snap_as("tutorial/projection-06-rings"));
    steps.push(with(|stage| {
        stage.app.apply_project_window();
        kit::let_go(stage);
        stage.act(InputAction::SetDisplayMode(DisplayMode::Surface));
    }));
    steps.extend(overview());
    steps.extend(snap_as("tutorial/projection-07-projected"));
    steps
}

/// The cells, the check and the export.
fn finish() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        for i in 0..=CUTS {
            let z = LENGTH * (0.5 + f64::from(i)) / f64::from(CUTS + 1);
            let beside = kit::blocks_where(stage, |p| p.x > 35.0 && (p.z - z).abs() < 5.0);
            kit::set_cells(stage, beside[0], &[cells(DVec3::Z, 15)]);
        }
        kit::let_go(stage);
        stage.act(InputAction::ToggleDivisions);
        stage.app.messages.panel.is_open = true;
    })];
    steps.extend(overview());
    steps.push(with(|stage| stage.app.messages.panel.is_open = true));
    steps.extend(snap_as("tutorial/projection-08-check"));
    steps.push(with(|stage| stage.app.messages.panel.is_open = false));
    steps.extend(kit::export("tutorial/projection-09-export"));
    // More rings, as the text proposes at its end.
    steps.push(with(|stage| {
        let n_off = kit::change_step(stage, |_, action| {
            let StepAction::Build(build) = action else {
                return None;
            };
            let mut build = build.clone();
            let Build::Subdivide { cuts, .. } = &mut *build else {
                return None;
            };
            *cuts = StepValue::number(5.0);
            Some(Typed::Build(build))
        });
        assert_eq!(kit::n_blocks(stage), 72, "six stretches");
        assert_eq!(n_off, 1, "the cells of the stretch that was cut anew");
    }));
    steps
}
