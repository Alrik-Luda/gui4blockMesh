//! The shots of the user documentation: one or two per tool in use, named after the section
//! of `docs/user/en/tools.md` they illustrate (`view-…`, `select-…`, `transform-…`, …).

use glam::DVec3;
use mesh_model::{BlockMeshModel, VertexId};

use super::super::preferences::PreferencesTab;
use super::{Shot, Stage, Step};
use crate::input::shortcuts::{EdgeShapeChoice, InputAction, ReplicateKind};
use crate::selection::{ElementKind, SelectionFilter};
use crate::viewport::camera::StandardView;
use crate::viewport::scene::DisplayMode;
use crate::viewport::scene::FaceRole;
use crate::viewport::scene::legend::LegendEvent;

mod step_tree;
mod turbine;
use turbine::turbine;

/// The main scene: a sector of a mixer, with arcs and cyclic sides.
const MIXER: &str = "tutorials/mixerSRF.blockMeshDict";
/// A graded 2D channel with a backward-facing step.
const PITZ: &str = "tutorials/pitzDailyLESDevelopedInlet.blockMeshDict";
/// An impeller with regions.
const IMPELLER: &str = "tutorials/impeller.blockMeshDict";
/// A cube in a sphere, with geometry and projections.
const CUBE: &str = "tutorials/rotatingCube.blockMeshDict";

/// Opens `fixture`.
fn open(fixture: &'static str) -> Step {
    Step::Do(Box::new(move |stage| stage.open(fixture)))
}

/// Does `action`, then clears the notices it posted.
fn act(action: InputAction) -> Step {
    Step::Do(Box::new(move |stage| {
        stage.act(action);
        stage.quiet();
    }))
}

/// Does `action` and keeps its notice in the picture.
fn act_loud(action: InputAction) -> Step {
    Step::Do(Box::new(move |stage| stage.act(action)))
}

/// Opens `fixture` looking straight at its front, orthographic and fitted: for 2D meshes.
fn open_flat(fixture: &'static str) -> Vec<Step> {
    vec![
        open(fixture),
        act(InputAction::SetStandardView(StandardView::Front)),
        act(InputAction::ToggleProjection),
        act(InputAction::FitAll),
        Step::Wait(0.4),
    ]
}

/// Scrolls the side panel to its end, where the Inventory is.
fn scroll_side_panel_to_end() -> Step {
    with(|stage| {
        if let Some(id) = stage.app.side_panel_scroll_id {
            let mut state = egui::scroll_area::State::load(stage.ctx, id).unwrap_or_default();
            // egui clamps it to the content.
            state.offset.y = 1.0e5;
            state.store(stage.ctx, id);
        }
    })
}

/// The `n`th longest straight edge.
fn long_edge(stage: &Stage<'_>, n: usize) -> Vec<VertexId> {
    let model = model(stage);
    let mut edges: Vec<(f64, Vec<VertexId>)> = model
        .iter_lines()
        .filter(|(_, line)| matches!(line.shape, mesh_model::LineShape::Straight))
        .map(|(_, line)| {
            let length = position(model, line.start).distance(position(model, line.end));
            (length, vec![line.start, line.end])
        })
        .collect();
    edges.sort_by(|a, b| b.0.total_cmp(&a.0));
    edges.swap_remove(n).1
}

/// Runs `f` on the stage.
fn with(f: impl Fn(&mut Stage<'_>) + 'static) -> Step {
    Step::Do(Box::new(f))
}

/// Waits for tooltips and settles, then captures.
fn snap() -> [Step; 2] {
    [Step::Wait(0.8), Step::Snap]
}

/// Moves the pointer to where `at` says.
fn pointer(at: impl Fn(&mut Stage<'_>) -> egui::Pos2 + 'static) -> Step {
    Step::Events(Box::new(move |stage| {
        vec![egui::Event::PointerMoved(at(stage))]
    }))
}

/// A press of the primary button where `at` says.
fn press(at: impl Fn(&mut Stage<'_>) -> egui::Pos2 + 'static) -> Step {
    Step::Events(Box::new(move |stage| {
        let pos = at(stage);
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    }))
}

/// The model of the open dictionary.
fn model<'s>(stage: &'s Stage<'_>) -> &'s BlockMeshModel {
    &stage.app.document().expect("a dictionary is open").model
}

/// The position of point `id`.
fn position(model: &BlockMeshModel, id: VertexId) -> DVec3 {
    model
        .vertex(id)
        .map(|v| v.world_position)
        .unwrap_or_default()
}

/// The middle of `points`.
fn middle(model: &BlockMeshModel, points: &[VertexId]) -> DVec3 {
    points.iter().map(|p| position(model, *p)).sum::<DVec3>() / points.len().max(1) as f64
}

/// The corners of block number `n`.
fn block_corners(stage: &Stage<'_>, n: usize) -> Vec<VertexId> {
    let (_, block) = model(stage).iter_blocks().nth(n).expect("the block");
    block.vertices.to_vec()
}

/// The points of the faces of the patch named `name`.
fn patch_faces(stage: &Stage<'_>, name: &str) -> Vec<Vec<VertexId>> {
    let model = model(stage);
    let patch = model
        .iter_patches()
        .find(|p| p.name == name)
        .expect("the patch");
    patch
        .faces
        .iter()
        .filter_map(|id| model.face(*id).map(|f| f.vertices.clone()))
        .collect()
}

/// The ends of the `n`th edge of the model that `keep` accepts.
fn edge_where(
    stage: &Stage<'_>,
    n: usize,
    keep: impl Fn(&mesh_model::Line) -> bool,
) -> Vec<VertexId> {
    let (_, line) = model(stage)
        .iter_lines()
        .filter(|(_, line)| keep(line))
        .nth(n)
        .expect("the edge");
    vec![line.start, line.end]
}

/// The ends of the `n`th arc.
fn arc_edge(stage: &Stage<'_>, n: usize) -> Vec<VertexId> {
    edge_where(stage, n, |line| {
        matches!(
            line.shape,
            mesh_model::LineShape::ArcThroughPoint(_) | mesh_model::LineShape::ArcAngleAxis { .. }
        )
    })
}

/// Picks block number `n`.
fn pick_block(n: usize) -> Step {
    with(move |stage| {
        let corners = block_corners(stage, n);
        stage.app.selection.add(ElementKind::Block, &corners);
    })
}

/// Picks the faces of the patch named `name`.
fn pick_patch(name: &'static str) -> Step {
    with(move |stage| {
        for face in patch_faces(stage, name) {
            stage.app.selection.add(ElementKind::Face, &face);
        }
    })
}

/// Where the middle of `points` is on screen.
fn screen_middle(stage: &Stage<'_>, points: &[VertexId]) -> egui::Pos2 {
    stage.screen_of(middle(model(stage), points))
}

/// Every shot, in the order they are taken.
pub fn all() -> Vec<Shot> {
    let mut shots = Vec::new();
    let mut shot = |name: &'static str, steps: Vec<Step>| shots.push(Shot { name, steps });

    // The view.
    shot("files-start-screen", steps(Vec::new()));
    shot(
        "view-opened",
        steps(
            std::iter::once(open(MIXER))
                .chain(hover_top_point())
                .collect(),
        ),
    );
    shot(
        "view-quad",
        steps(vec![open(MIXER), act(InputAction::ToggleQuadView)]),
    );
    shot(
        "view-quad-plane",
        steps(vec![
            open(MIXER),
            act(InputAction::ToggleQuadView),
            with(|stage| {
                // The Top pane looks straight onto a plane turned 30° about x instead.
                let normal = DVec3::new(0.0, 30f64.to_radians().sin(), 30f64.to_radians().cos());
                let plane = mesh_model::Reference::plane("Plane1", DVec3::ZERO, normal).unwrap();
                put_in(stage, plane);
                stage.app.selection.clear();
                let view = stage
                    .app
                    .plane_side_view(Some("Plane1"), DVec3::Z)
                    .expect("the plane");
                stage
                    .app
                    .show_side_view(crate::viewport::panes::PaneId::Top, view);
            }),
            Step::Wait(0.6),
        ]),
    );
    shot(
        "view-skeleton",
        steps(vec![
            open(MIXER),
            act(InputAction::SetDisplayMode(DisplayMode::Skeleton)),
        ]),
    );
    shot(
        "view-xray",
        steps(vec![
            open(MIXER),
            act(InputAction::SetDisplayMode(DisplayMode::XRay)),
            act(InputAction::ToggleInternalFaces),
        ]),
    );
    shot(
        "view-divisions",
        steps(
            [open_flat(PITZ), vec![act(InputAction::ToggleDivisions)]]
                .into_iter()
                .flatten()
                .collect(),
        ),
    );
    shot(
        "view-colour-by-region",
        steps(vec![open(IMPELLER), act(InputAction::ToggleRegionColours)]),
    );
    shot(
        "view-ball",
        steps(vec![
            open(MIXER),
            act(InputAction::SetOrientationGizmo(
                crate::viewport::gizmos::OrientationGizmo::ViewBall,
            )),
        ]),
    );

    // Selecting.
    shot(
        "select-faces",
        steps(vec![
            open(MIXER),
            act(InputAction::SetSelectionFilter(SelectionFilter::Only(
                ElementKind::Face,
            ))),
            pick_patch("inlet"),
            pointer(|stage| {
                let face = patch_faces(stage, "outerWall")[0].clone();
                screen_middle(stage, &face)
            }),
        ]),
    );
    shot(
        "select-implied",
        steps(vec![
            open(MIXER),
            with(|stage| {
                for corner in block_corners(stage, 2) {
                    stage.app.selection.add(ElementKind::Point, &[corner]);
                }
            }),
        ]),
    );
    shot(
        "select-box",
        vec![
            open(MIXER),
            act(InputAction::ToggleBoxTool(
                crate::selection::BoxMode::Replace,
            )),
            Step::Wait(0.3),
            press(|stage| stage.app.viewport_rect.center() + egui::vec2(-260.0, -160.0)),
            pointer(|stage| stage.app.viewport_rect.center() + egui::vec2(-60.0, -20.0)),
            pointer(|stage| stage.app.viewport_rect.center() + egui::vec2(40.0, 60.0)),
            Step::Wait(0.4),
            Step::Snap,
        ],
    );

    // Moving, rotating, scaling.
    shot(
        "transform-move",
        steps(vec![
            open(MIXER),
            pick_block(2),
            act(InputAction::ToggleMoveTool),
        ]),
    );
    shot(
        "transform-move-apply",
        steps(vec![
            open(MIXER),
            with(|stage| {
                // Only for this case, not saved: typed values wait for Apply.
                stage.app.project_overrides.applies_typed_at_once = Some(false);
            }),
            pick_block(2),
            act(InputAction::ToggleMoveTool),
            with(|stage| {
                stage.app.transform.dialog.pending =
                    [Some("0.02".into()), Some("0.01".into()), None];
                stage.app.transform.dialog.pending_for =
                    Some(crate::viewport::gizmos::transform::GizmoKind::Move);
            }),
        ]),
    );
    shot(
        "transform-pivot",
        steps(vec![
            open(MIXER),
            pick_block(2),
            act(InputAction::ToggleMoveTool),
            act(InputAction::TogglePivotEditing),
        ]),
    );
    shot(
        "transform-rotate-locked",
        steps(vec![
            open(MIXER),
            pick_block(2),
            act(InputAction::ToggleRotateTool),
            act(InputAction::LockAxis(crate::editing::Axis::Z)),
        ]),
    );
    shot(
        "transform-scale",
        steps(vec![
            open(MIXER),
            pick_block(2),
            act(InputAction::ToggleScaleTool),
        ]),
    );
    shot(
        "transform-tool-dialog",
        steps(vec![
            open(MIXER),
            pick_block(2),
            act(InputAction::ToggleMoveTool),
            act(InputAction::FocusToolDialog),
            Step::Wait(0.3),
            Step::Events(Box::new(|_| {
                let backspace = egui::Event::Key {
                    key: egui::Key::Backspace,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                };
                vec![backspace, egui::Event::Text("0.05".to_string())]
            })),
        ]),
    );

    // Creating.
    shot(
        "create-extrude",
        steps(vec![
            open(MIXER),
            act(InputAction::SetSelectionFilter(SelectionFilter::Only(
                ElementKind::Face,
            ))),
            pick_patch("outlet"),
            act(InputAction::ExtrudeFaces),
        ]),
    );
    shot(
        "create-revolve",
        steps(vec![
            open(PITZ),
            act(InputAction::SetSelectionFilter(SelectionFilter::Only(
                ElementKind::Face,
            ))),
            pick_patch("outlet"),
            act(InputAction::RevolveFaces),
            with(|stage| {
                // About z through the outlet's bottom edge (it runs along z): that edge is
                // on the axis, so the blocks are wedges.
                let faces = patch_faces(stage, "outlet");
                let model = model(stage);
                let at: Vec<DVec3> = faces
                    .iter()
                    .flatten()
                    .map(|id| position(model, *id))
                    .collect();
                let x = at.iter().map(|p| p.x).sum::<f64>() / at.len() as f64;
                let y = at.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
                if let Some(window) = &mut stage.app.revolve_window {
                    window.point = DVec3::new(x, y, 0.0);
                    window.direction = super::super::replicate_window::DirectionChoice::Axis(2);
                    window.is_full_rotation = false;
                    // Toward the channel: the whole preview stays in the fitted view.
                    window.angle_deg = 30.0;
                    window.segments = 3;
                }
            }),
            act(InputAction::FitAll),
            Step::Wait(0.4),
        ]),
    );
    shot(
        "reference-geometry",
        steps(vec![
            open(PITZ),
            with(|stage| {
                // An axis already there, and one outlet face picked: the dialog offers an
                // offset plane from it, previewed.
                let axis = mesh_model::Reference::axis("Axis1", DVec3::ZERO, DVec3::X).unwrap();
                put_in(stage, axis);
                let face = patch_faces(stage, "outlet")[0].clone();
                stage.app.selection.replace(ElementKind::Face, &face);
            }),
            act(InputAction::ReferenceGeometry),
            with(|stage| {
                // Back into the channel, so the whole plane is in view.
                if let Some(window) = &mut stage.app.reference_window {
                    window.offset = -0.15;
                }
            }),
            act(InputAction::FitAll),
            Step::Wait(0.4),
        ]),
    );
    shot(
        "variables",
        steps(vec![
            open(PITZ),
            with(|stage| {
                // Three variables, one point's x given by one of them, then the dialog open.
                use crate::app::variables_window::VariableEdit;
                let rows = [("H", "25.4"), ("L", "290"), ("nInlet", "round(H/2)")];
                for (index, (name, expression)) in rows.into_iter().enumerate() {
                    for edit in [
                        VariableEdit::Add,
                        VariableEdit::Name(index, name.to_string()),
                        VariableEdit::Expression(index, expression.to_string()),
                    ] {
                        stage.app.apply_variable_edit(edit);
                    }
                }
                let outlet = patch_faces(stage, "outlet")[0][0];
                stage
                    .app
                    .apply_element_edit(crate::app::element_section::Edit::BindCoordinate(
                        outlet,
                        0,
                        "L".into(),
                    ));
                stage.app.selection.replace(ElementKind::Point, &[outlet]);
            }),
            act(InputAction::Variables),
            act(InputAction::FitAll),
            Step::Wait(0.4),
        ]),
    );
    shot(
        "work-plane",
        steps(vec![
            open(PITZ),
            with(|stage| {
                // A plane through the step, turned 30° about x: the work plane, its grid on it.
                let normal = DVec3::new(0.0, 30f64.to_radians().sin(), 30f64.to_radians().cos());
                let plane = mesh_model::Reference::plane("Plane1", DVec3::ZERO, normal).unwrap();
                put_in(stage, plane);
            }),
            act(InputAction::SetWorkPlane(
                crate::input::shortcuts::WorkPlaneChoice::PickedPlane,
            )),
            with(|stage| stage.app.selection.clear()),
            act(InputAction::FitAll),
            Step::Wait(0.4),
        ]),
    );
    shot(
        "work-plane-view",
        steps(vec![
            open(PITZ),
            with(|stage| {
                // A plane through the step, turned 30° about x: the work plane, its grid on it.
                let normal = DVec3::new(0.0, 30f64.to_radians().sin(), 30f64.to_radians().cos());
                let plane = mesh_model::Reference::plane("Plane1", DVec3::ZERO, normal).unwrap();
                put_in(stage, plane);
            }),
            act(InputAction::SetWorkPlane(
                crate::input::shortcuts::WorkPlaneChoice::PickedPlane,
            )),
            with(|stage| stage.app.selection.clear()),
            act(InputAction::LookAtWorkPlane),
            Step::Wait(0.4),
        ]),
    );
    shot(
        "transform-local",
        steps(vec![
            open(MIXER),
            with(|stage| {
                // A face of a cyclic patch, at an angle: the gizmo along its own axes.
                let face = patch_faces(stage, "cyclic_half0")[0].clone();
                stage.app.selection.replace(ElementKind::Face, &face);
            }),
            act(InputAction::ToggleMoveTool),
            act(InputAction::ToggleLocalFrame),
            Step::Wait(0.4),
        ]),
    );
    shot(
        "dimensions",
        steps(
            [
                open_flat(PITZ),
                vec![
                    with(|stage| {
                        // Across the step, along x over the first block, and the angle at
                        // the taper's corner.
                        let first = block_corners(stage, 0);
                        let last = block_corners(stage, 4);
                        stage.app.relations.shows_marks = true;
                        stage.app.select_explicitly(
                            ElementKind::Point,
                            &[vec![first[0]], vec![first[2]]],
                        );
                        stage.app.add_relation(mesh_model::RelationKind::Distance);
                        stage.app.select_explicitly(
                            ElementKind::Point,
                            &[vec![first[0]], vec![first[1]]],
                        );
                        stage
                            .app
                            .add_relation(mesh_model::RelationKind::DistanceAlong(
                                mesh_model::Axis::X,
                            ));
                        stage.app.select_explicitly(
                            ElementKind::Line,
                            &[
                                crate::selection::element_key(&[last[1], last[0]]),
                                crate::selection::element_key(&[last[1], last[2]]),
                            ],
                        );
                        stage.app.add_relation(mesh_model::RelationKind::Angle);
                        stage.app.selection.clear();
                        stage.quiet();
                    }),
                    Step::Wait(0.4),
                ],
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
    );
    shot(
        "create-block",
        steps(
            [open_flat(PITZ), vec![act(InputAction::CreateBlock)]]
                .into_iter()
                .flatten()
                .collect(),
        ),
    );

    // Editing elements.
    shot(
        "edit-block",
        steps(
            [
                open_flat(PITZ),
                vec![pick_block(0), act(InputAction::EditBlock)],
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
    );
    shot(
        "edit-block-pending",
        steps(
            [
                open_flat(PITZ),
                vec![
                    pick_block(0),
                    act(InputAction::EditBlock),
                    with(|stage| {
                        // A count typed but not applied: the preview and Apply, Cancel.
                        if let Some(window) = &mut stage.app.block_window {
                            window.counts[0] = 35;
                        }
                    }),
                ],
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
    );
    shot(
        "element-point",
        steps(
            [
                open_flat(PITZ),
                vec![with(|stage| {
                    // The first block's point 1 is shared with the block after it.
                    let corner = block_corners(stage, 0)[1];
                    stage.app.selection.add(ElementKind::Point, &[corner]);
                })],
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
    );
    for (name, is_tree) in [("inventory-by-type", false), ("inventory-tree", true)] {
        shot(
            name,
            steps(
                [
                    open_flat(CUBE),
                    vec![
                        with(move |stage| {
                            stage.app.is_inventory_by_hierarchy = is_tree;
                            stage.app.is_inventory_open = true;
                            // A corner of the first block: the reveal opens its way.
                            let corner = block_corners(stage, 0)[6];
                            stage.app.selection.add(ElementKind::Point, &[corner]);
                        }),
                        Step::Wait(0.4),
                        scroll_side_panel_to_end(),
                        Step::Wait(0.4),
                    ],
                ]
                .into_iter()
                .flatten()
                .collect(),
            ),
        );
    }
    shot(
        "edit-face",
        steps(vec![
            open(MIXER),
            with(|stage| {
                let face = patch_faces(stage, "inlet")[0].clone();
                stage.app.selection.add(ElementKind::Face, &face);
            }),
            act(InputAction::EditFace),
        ]),
    );
    shot(
        "edit-edge-arc",
        steps(vec![
            open(MIXER),
            with(|stage| {
                let edge = arc_edge(stage, 0);
                stage.app.selection.add(ElementKind::Line, &edge);
            }),
            act(InputAction::EditEdge),
        ]),
    );

    // Edge shapes.
    shot(
        "edge-spline",
        steps(
            [
                open_flat(PITZ),
                vec![
                    with(|stage| {
                        let edge = long_edge(stage, 0);
                        stage.app.selection.add(ElementKind::Line, &edge);
                    }),
                    act_loud(InputAction::SetEdgeShape(EdgeShapeChoice::Spline)),
                ],
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
    );

    // Relations, locks and anchors.
    shot(
        "relations-window",
        also(
            "workflow/relations-01-window",
            steps(
                [
                    open_flat(PITZ),
                    vec![
                        with(|stage| {
                            let first = long_edge(stage, 0);
                            let second = long_edge(stage, 2);
                            stage.app.selection.add(ElementKind::Line, &first);
                            stage.app.selection.add(ElementKind::Line, &second);
                            stage.app.add_relation(mesh_model::RelationKind::Parallel);
                            stage.quiet();
                        }),
                        act(InputAction::ShowRelations),
                    ],
                ]
                .into_iter()
                .flatten()
                .collect(),
            ),
        ),
    );

    // Patches and regions.
    shot(
        "patches-assign",
        steps(vec![
            open(MIXER),
            act(InputAction::ToggleAssignPatch),
            pick_patch("outerWall"),
        ]),
    );
    shot(
        "patches-assign-region",
        steps(vec![
            open(IMPELLER),
            act(InputAction::ToggleAssignRegion),
            pick_block(0),
        ]),
    );
    shot(
        "patches-couples",
        also(
            "workflow/periodic-05-couples",
            steps(vec![open(MIXER), act(InputAction::EditNonConformalCouples)]),
        ),
    );

    // Mesh tools.
    shot(
        "tools-replicate-polar",
        steps(vec![
            open(MIXER),
            act(InputAction::SelectAll),
            act(InputAction::Replicate(ReplicateKind::Polar)),
            with(|stage| {
                // The mixer's rotationCentre (0 1 0), times its scale 0.1.
                if let Some(window) = stage.app.replicate_window.as_mut() {
                    window.point = DVec3::new(0.0, 0.1, 0.0);
                }
            }),
            act(InputAction::SetStandardView(StandardView::Front)),
            act(InputAction::FitAll),
            act(InputAction::ZoomOut),
            act(InputAction::ZoomOut),
            act(InputAction::ZoomOut),
        ]),
    );
    shot(
        "tools-pattern-cells-differ",
        steps(vec![
            open("variant_core_and_outer.blockMeshDict"),
            with(|stage| {
                let outer = block_corners(stage, 1);
                stage.app.select_explicitly(
                    ElementKind::Block,
                    &[crate::selection::element_key(&outer)],
                );
            }),
            act(InputAction::Replicate(ReplicateKind::Mirror)),
            with(|stage| {
                if let Some(window) = stage.app.replicate_window.as_mut() {
                    window.point = DVec3::ZERO;
                    window.direction = super::super::replicate_window::DirectionChoice::Typed(
                        DVec3::new(1.0, -1.0, 0.0),
                    );
                }
            }),
            with(|stage| stage.app.apply_replicate_window()),
            act(InputAction::SetStandardView(StandardView::Front)),
            act(InputAction::FitAll),
        ]),
    );
    shot(
        "tools-merge-points",
        steps(vec![
            open(MIXER),
            with(|stage| {
                for corner in block_corners(stage, 0).into_iter().take(2) {
                    stage.app.selection.add(ElementKind::Point, &[corner]);
                }
            }),
            act(InputAction::MergePoints),
        ]),
    );
    shot(
        "tools-subdivide",
        steps(vec![
            open(MIXER),
            act(InputAction::ToggleSubdivideTool),
            Step::Wait(0.3),
            pointer(|stage| {
                let edge = long_edge(stage, 0);
                screen_middle(stage, &edge) + egui::vec2(4.0, 0.0)
            }),
            Step::Wait(0.3),
            pointer(|stage| {
                let edge = long_edge(stage, 0);
                screen_middle(stage, &edge)
            }),
        ]),
    );
    shot(
        "tools-split",
        steps(
            [open_flat(PITZ), vec![act(InputAction::SplitPlane)]]
                .into_iter()
                .flatten()
                .collect(),
        ),
    );
    shot(
        "tools-reorder",
        steps(vec![
            open(MIXER),
            pick_block(1),
            act(InputAction::ReorderVerticesAdvanced),
        ]),
    );

    // Geometry.

    // Checks and reports.

    // Preferences, files and help.
    shot(
        "preferences",
        steps(vec![open(MIXER), act(InputAction::ShowPreferences)]),
    );
    shot(
        "files-export",
        steps(vec![open(MIXER), act(InputAction::ExportDictionary)]),
    );
    shot(
        "files-history",
        steps(vec![
            open(MIXER),
            act(InputAction::SetSelectionFilter(SelectionFilter::Only(
                ElementKind::Face,
            ))),
            pick_patch("outlet"),
            act(InputAction::ExtrudeFaces),
            with(|stage| stage.app.block_window = None),
            act(InputAction::SelectNone),
            act(InputAction::CreateVertex),
            act(InputAction::ShowHistory),
        ]),
    );
    shot(
        "files-recovery",
        steps(vec![
            open(MIXER),
            act(InputAction::CreateVertex),
            with(|stage| {
                stage.app.close_document();
                stage.open(MIXER);
            }),
        ]),
    );
    shot(
        "help-window",
        steps(vec![
            open(MIXER),
            with(|stage| {
                stage
                    .app
                    .help_window
                    .open_on(Some(text_src::HelpMessage::new(
                        text_src::help::glossary::GRADING,
                    )));
            }),
        ]),
    );
    shot(
        "help-report-explanation",
        steps(vec![
            open(MIXER),
            with(|stage| {
                stage
                    .app
                    .help_window
                    .open_on(Some(text_src::HelpMessage::new(
                        text_src::help::report::check::SHARED_EDGE_CELLS,
                    )));
            }),
        ]),
    );
    // Pictures of the workflows' steps.
    shot(
        "files-case-choice",
        also(
            "workflow/check-01-choose-dictionary",
            steps(vec![with(|stage| {
                let case = stage.scratch.join("cases/heatExchanger");
                let _ = std::fs::remove_dir_all(&case);
                for region in ["system", "system/air", "system/porous"] {
                    let target = case.join(region).join("blockMeshDict");
                    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
                    std::fs::copy(stage.fixtures.join(CUBE), &target).unwrap();
                }
                stage.app.open_case(&case);
            })]),
        ),
    );
    for (name, tab) in [
        ("preferences-navigation", PreferencesTab::Navigation),
        ("preferences-editing", PreferencesTab::Editing),
        ("preferences-keys", PreferencesTab::Keys),
    ] {
        shot(
            name,
            steps(vec![
                open(MIXER),
                act(InputAction::ShowPreferences),
                with(move |stage| {
                    if let Some(window) = stage.app.preferences_window.as_mut() {
                        window.tab = tab;
                    }
                }),
            ]),
        );
    }
    shot(
        "patches-legend-menu",
        steps(vec![
            open(MIXER),
            Step::Wait(0.3),
            click(egui::PointerButton::Secondary, |_| {
                egui::pos2(1100.0, 108.0)
            }),
        ]),
    );
    shot(
        "transform-snap",
        steps(vec![
            open(MIXER),
            with(|stage| {
                let (id, _) = top_point(stage);
                stage.app.selection.add(ElementKind::Point, &[id]);
            }),
            act(InputAction::ToggleMoveTool),
            Step::Wait(0.3),
            Step::Hold(egui::Modifiers::CTRL),
            press(|stage| {
                let (_, at) = top_point(stage);
                at
            }),
            pointer(|stage| {
                let (_, at) = top_point(stage);
                at + egui::vec2(-30.0, 30.0)
            }),
            pointer(|stage| {
                let (_, from) = top_point(stage);
                nearest_other_point(stage, from) + egui::vec2(3.0, 2.0)
            }),
            Step::Wait(0.4),
        ]),
    );
    shot(
        "edge-projected",
        steps(vec![
            open(CUBE),
            with(|stage| {
                let edge = edge_nearest_origin(stage);
                stage.app.selection.add(ElementKind::Line, &edge);
            }),
            act(InputAction::SetEdgeShape(EdgeShapeChoice::Project)),
            with(|stage| {
                stage.app.apply_project_window();
                stage.quiet();
            }),
            act(InputAction::SetDisplayMode(DisplayMode::XRay)),
        ]),
    );
    shot(
        "relations-refused",
        also(
            "workflow/relations-02-refused",
            steps(
                [
                    open_flat(PITZ),
                    vec![
                        with(|stage| {
                            let (id, _) = top_point(stage);
                            stage.app.selection.add(ElementKind::Point, &[id]);
                            stage.app.lock_picked_in_place();
                            stage.quiet();
                        }),
                        act(InputAction::ToggleMoveTool),
                        with(|stage| stage.app.commit_dialog_value(1, "5")),
                    ],
                ]
                .into_iter()
                .flatten()
                .collect(),
            ),
        ),
    );

    // The workflows: each section is one model that grows from step to step.
    shot("check-and-fix", check_and_fix());
    shot("template", template());
    shot("curved-edges", curved_edges());
    shot("projection", projection());
    shot("periodic", periodic());
    shot(
        "relations-preferences",
        workflow_only(
            "workflow/relations-03-preferences",
            steps(
                [
                    open_flat(PITZ),
                    vec![
                        act(InputAction::ShowPreferences),
                        with(|stage| {
                            if let Some(window) = stage.app.preferences_window.as_mut() {
                                window.tab = PreferencesTab::Editing;
                            }
                        }),
                    ],
                ]
                .into_iter()
                .flatten()
                .collect(),
            ),
        ),
    );

    // The turbine tutorial: inlet, blade ring and outlet, from one point to the export.
    // Without the step tree: the tutorial still describes the tools as they were before it.
    shot("turbine", {
        let mut steps = turbine();
        steps.insert(0, with(|stage| stage.app.has_step_tree = false));
        steps
    });

    // Create a basic mesh: one duct that grows from step to step, a picture at each.
    shot("basic-mesh", basic_mesh());

    // The step tree, while it is built up.
    shot("step-tree", step_tree::step_tree());

    shots
}

/// `steps` followed by a pause and the capture.
fn steps(mut steps: Vec<Step>) -> Vec<Step> {
    steps.extend(snap());
    steps
}

/// Points at the point highest on screen, so that it is highlighted with its tooltip.
fn hover_top_point() -> Vec<Step> {
    vec![
        Step::Wait(0.3),
        pointer(|stage| {
            let model = model(stage);
            model
                .iter_vertices()
                .map(|(_, v)| stage.screen_of(v.world_position))
                .min_by(|a, b| a.y.total_cmp(&b.y))
                .expect("a point")
        }),
    ]
}

/// The corner numbers of the six faces of a block, in blockMesh's order.
const HEX_FACES: [[usize; 4]; 6] = [
    [0, 3, 2, 1],
    [4, 5, 6, 7],
    [0, 1, 5, 4],
    [1, 2, 6, 5],
    [2, 3, 7, 6],
    [3, 0, 4, 7],
];

/// The block faces (each once) whose points all pass `keep`.
fn faces_where(stage: &Stage<'_>, keep: impl Fn(DVec3) -> bool) -> Vec<Vec<VertexId>> {
    let model = model(stage);
    let mut faces: Vec<Vec<VertexId>> = Vec::new();
    for (_, block) in model.iter_blocks() {
        for corners in HEX_FACES {
            let face: Vec<VertexId> = corners.iter().map(|&c| block.vertices[c]).collect();
            if !face.iter().all(|&id| keep(position(model, id))) {
                continue;
            }
            let mut key = face.clone();
            key.sort();
            if !faces.iter().any(|f| {
                let mut other = f.clone();
                other.sort();
                other == key
            }) {
                faces.push(face);
            }
        }
    }
    faces
}

/// The smallest and largest corner of the model.
fn bounds(stage: &Stage<'_>) -> (DVec3, DVec3) {
    model(stage).iter_vertices().fold(
        (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
        |(low, high), (_, v)| (low.min(v.world_position), high.max(v.world_position)),
    )
}

/// True if `a` and `b` are the same to a part in a million of the model.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 1.0e-6
}

/// Turns the view to look at the model from `eye`, and fits it.
fn view_from(eye: DVec3) -> Vec<Step> {
    vec![
        with(move |stage| stage.app.panes.main_mut().set_view_from(eye)),
        act(InputAction::FitAll),
        Step::Wait(0.6),
    ]
}

/// A pause, then the same moment as a picture of a tool and as a picture of a workflow step.
fn snap_both(tool: &'static str, workflow: &'static str) -> [Step; 3] {
    [Step::Wait(0.8), Step::SnapAs(tool), Step::SnapAs(workflow)]
}

/// `steps` of a shot, with the moment of its picture also saved as the workflow step
/// picture `workflow`.
fn also(workflow: &'static str, mut steps: Vec<Step>) -> Vec<Step> {
    let snap = steps.pop().expect("the shot's picture");
    steps.push(Step::SnapAs(workflow));
    steps.push(snap);
    steps
}

/// `steps` of a shot whose only picture is the workflow step picture `workflow`.
fn workflow_only(workflow: &'static str, mut steps: Vec<Step>) -> Vec<Step> {
    steps.pop().expect("the shot's picture");
    steps.push(Step::SnapAs(workflow));
    steps
}

/// A pause, then a picture named `name` (with its folder), and on.
fn snap_as(name: &'static str) -> [Step; 2] {
    [Step::Wait(0.8), Step::SnapAs(name)]
}

/// The "Create a basic mesh" workflow, one picture per step.
fn basic_mesh() -> Vec<Step> {
    let mut steps = vec![
        with(|stage| {
            let cases = stage.scratch.join("cases");
            let _ = std::fs::create_dir_all(&cases);
            stage.app.browse_folder = cases;
        }),
        act(InputAction::NewDictionary),
    ];
    steps.extend(snap_as("workflow/basic-01-new"));
    steps.push(with(|stage| {
        stage.app.file_dialog = None;
        let case = stage.scratch.join("cases/duct");
        let _ = std::fs::remove_dir_all(&case);
        assert!(
            stage
                .app
                .create_empty_dictionary(&case.join("system/blockMeshDict")),
            "the new dictionary is written"
        );
        stage.app.notices.clear();
        stage.app.reports_panel.is_open = true;
    }));
    steps.extend(snap_as("workflow/basic-02-empty"));

    // The first block, under the cursor, looking at the front.
    steps.extend([
        with(|stage| stage.app.reports_panel.is_open = false),
        act(InputAction::SetStandardView(StandardView::Front)),
        pointer(|stage| stage.app.viewport_rect.center()),
        Step::Wait(0.3),
        act(InputAction::CreateBlock),
    ]);
    steps.extend(snap_as("workflow/basic-03-box"));

    // A second block extruded from the right face, twice as long.
    steps.push(with(|stage| {
        stage.app.block_window = None;
        stage.app.selection.clear();
    }));
    steps.extend(view_from(DVec3::new(1.0, 0.7, 1.6)));
    steps.extend([
        act(InputAction::SetSelectionFilter(SelectionFilter::Only(
            ElementKind::Face,
        ))),
        with(|stage| {
            let (_, high) = bounds(stage);
            for face in faces_where(stage, |p| same(p.x, high.x)) {
                stage.app.selection.add(ElementKind::Face, &face);
            }
        }),
        act(InputAction::ExtrudeFaces),
        with(|stage| {
            let (low, high) = bounds(stage);
            stage.app.set_extrusion_depth(2.0 * (high.x - low.x));
            stage.quiet();
        }),
        act(InputAction::FitAll),
    ]);
    steps.extend(snap_as("workflow/basic-04-extrude"));

    // The outlet end made narrower: its points scaled in y.
    steps.extend([
        with(|stage| {
            stage.app.block_window = None;
            stage.app.selection.clear();
        }),
        act(InputAction::SetSelectionFilter(SelectionFilter::Auto)),
        with(|stage| {
            let (_, high) = bounds(stage);
            let ends: Vec<VertexId> = model(stage)
                .iter_vertices()
                .filter(|(_, v)| same(v.world_position.x, high.x))
                .map(|(id, _)| id)
                .collect();
            for id in ends {
                stage.app.selection.add(ElementKind::Point, &[id]);
            }
        }),
        act(InputAction::ToggleScaleTool),
        with(|stage| {
            stage.app.commit_dialog_value(1, "0.6");
            stage.quiet();
        }),
    ]);
    steps.extend(snap_as("workflow/basic-05-taper"));

    // A cut across the first block: the ring where the pointer is.
    steps.extend([
        with(|stage| {
            stage.app.leave_transform_tools();
            stage.app.selection.clear();
        }),
        act(InputAction::ToggleSubdivideTool),
        Step::Wait(0.3),
        pointer(|stage| {
            let edge = first_block_x_edge(stage);
            screen_middle(stage, &edge)
        }),
    ]);
    steps.extend(snap_as("workflow/basic-06-subdivide"));
    steps.extend([
        with(|stage| {
            let edge = first_block_x_edge(stage);
            stage.app.cut_edge(edge[0], edge[1], 0.5);
            stage.quiet();
        }),
        act(InputAction::ToggleSubdivideTool),
        act(InputAction::ToggleDivisions),
        Step::Events(Box::new(|_| vec![egui::Event::PointerGone])),
    ]);
    steps.extend(snap_as("workflow/basic-07-cut"));

    // Cells refined toward the walls: segments across the duct, carried to every block.
    steps.extend([
        pick_block(0),
        act(InputAction::EditBlock),
        with(|stage| {
            let wall = |expansion: f64, fraction: f64, cells: f64| mesh_model::GradingSegment {
                fraction,
                cells,
                expansion,
            };
            if let Some(window) = stage.app.block_window.as_mut() {
                window.counts[1] = 20;
                window.gradings[1] = super::super::block_window::DirectionGrading::Segments(vec![
                    wall(4.0, 0.2, 0.3),
                    wall(1.0, 0.6, 0.4),
                    wall(0.25, 0.2, 0.3),
                ]);
            }
        }),
    ]);
    steps.extend(snap_as("workflow/basic-08-grade"));

    // Patches: the inlet picked and the Assign patch window open.
    steps.extend([
        with(|stage| {
            stage.app.apply_block_window();
            stage.app.block_window = None;
            stage.app.selection.clear();
            stage.quiet();
        }),
        act(InputAction::ToggleDivisions),
        act(InputAction::SetSelectionFilter(SelectionFilter::Only(
            ElementKind::Face,
        ))),
        act(InputAction::ToggleAssignPatch),
        with(|stage| {
            let (low, _) = bounds(stage);
            for face in faces_where(stage, |p| same(p.x, low.x)) {
                stage.app.selection.add(ElementKind::Face, &face);
            }
            stage.app.patching.dialog.new_name = "inlet".to_string();
        }),
    ]);
    steps.extend(snap_as("workflow/basic-09-assign"));
    steps.push(with(|stage| {
        use crate::editing::patches::PatchTarget;
        use mesh_model::PatchType;
        let (low, high) = bounds(stage);
        let new = |name: &str, patch_type| PatchTarget::New {
            name: name.to_string(),
            patch_type,
            groups: Vec::new(),
        };
        let inlet = faces_where(stage, |p| same(p.x, low.x));
        let outlet = faces_where(stage, |p| same(p.x, high.x));
        stage
            .app
            .assign_faces_to(&inlet, new("inlet", PatchType::Patch));
        stage
            .app
            .assign_faces_to(&outlet, new("outlet", PatchType::Patch));
        let walls: Vec<Vec<VertexId>> = faces_where(stage, |_| true)
            .into_iter()
            .filter(|face| !inlet.contains(face) && !outlet.contains(face))
            .filter(|face| is_outside(stage, face))
            .collect();
        stage
            .app
            .assign_faces_to(&walls, new("walls", PatchType::Wall));
        stage.app.close_assign_window();
        stage.app.selection.clear();
        stage.quiet();
    }));
    steps.extend(snap_as("workflow/basic-10-patches"));

    // The check: cells jump in size from the cut block to the long one.
    steps.push(with(|stage| stage.app.reports_panel.is_open = true));
    steps.extend(snap_as("workflow/basic-11-check"));

    // The fix: the long block gets as many cells along the duct as makes them match.
    steps.extend([
        with(|stage| {
            stage.quiet();
            let model = model(stage);
            let (_, block) = model
                .iter_blocks()
                .max_by(|(_, a), (_, b)| {
                    let length = |block: &mesh_model::Block| {
                        crate::editing::reorder::block_axes(model, block)
                            .iter()
                            .map(|axis| axis.x.abs())
                            .fold(0.0, f64::max)
                    };
                    length(a).total_cmp(&length(b))
                })
                .expect("a block");
            let corners = block.vertices.to_vec();
            stage.app.selection.add(ElementKind::Block, &corners);
        }),
        act(InputAction::EditBlock),
        with(|stage| {
            let document = stage.app.document().expect("open");
            let Some(window) = stage.app.block_window.as_ref() else {
                return;
            };
            let block = document.model.block(window.block).expect("the block");
            let axes = crate::editing::reorder::block_axes(&document.model, block);
            let along = (0..3)
                .max_by(|&a, &b| axes[a].x.abs().total_cmp(&axes[b].x.abs()))
                .expect("a direction");
            if let Some(window) = stage.app.block_window.as_mut() {
                window.counts[along] = 40;
            }
        }),
    ]);
    steps.extend(snap_as("workflow/basic-12-fix"));

    // Export, with the check's summary.
    steps.extend([
        with(|stage| {
            stage.app.apply_block_window();
            stage.app.block_window = None;
            stage.app.selection.clear();
            stage.quiet();
            stage.app.begin_export(None);
        }),
        act(InputAction::ToggleDivisions),
    ]);
    steps.extend(snap_as("workflow/basic-13-export"));
    steps
}

/// An edge along x of the first block, on its top front side.
fn first_block_x_edge(stage: &Stage<'_>) -> Vec<VertexId> {
    let model = model(stage);
    let (_, block) = model.iter_blocks().next().expect("a block");
    let corners = block.vertices;
    let edges = [[0, 1], [3, 2], [7, 6], [4, 5]];
    edges
        .iter()
        .map(|[a, b]| vec![corners[*a], corners[*b]])
        .max_by(|a, b| {
            let score = |edge: &Vec<VertexId>| {
                let m = middle(model, edge);
                m.y + m.z
            };
            score(a).total_cmp(&score(b))
        })
        .expect("an edge")
}

/// True if `face` belongs to one block only: it lies on the outside of the mesh.
fn is_outside(stage: &Stage<'_>, face: &[VertexId]) -> bool {
    let mut key = face.to_vec();
    key.sort();
    model(stage)
        .iter_blocks()
        .filter(|(_, block)| {
            HEX_FACES.iter().any(|corners| {
                let mut other: Vec<VertexId> = corners.iter().map(|&c| block.vertices[c]).collect();
                other.sort();
                other == key
            })
        })
        .count()
        == 1
}

/// Puts `reference` into the opened model, as if the file had it, and picks it.
fn put_in(stage: &mut Stage<'_>, reference: mesh_model::Reference) {
    let name = reference.name.clone();
    let document = stage.app.document.as_mut().expect("open");
    crate::editing::references::command_to_add_reference(&document.model, reference)
        .apply(&mut document.model)
        .expect("applied");
    stage.app.selection.replace_reference(&name);
    stage.app.refresh_after_model_change();
}

/// Gives one of the mixer's blocks four cells more than its neighbours along x1: an error.
fn break_mixer_cells(stage: &mut Stage<'_>) {
    let document = stage.app.document.as_mut().expect("open");
    let (id, block) = document.model.iter_blocks().nth(2).expect("a block");
    let mut block = block.clone();
    block.cells[0] += 4;
    mesh_model::ModelCommand::set_block(id, block)
        .apply(&mut document.model)
        .expect("applied");
    stage.app.refresh_after_model_change();
}

/// A press and release of `button` where `at` says: a click.
fn click(button: egui::PointerButton, at: impl Fn(&mut Stage<'_>) -> egui::Pos2 + 'static) -> Step {
    Step::Events(Box::new(move |stage| {
        let pos = at(stage);
        let event = |pressed| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        vec![egui::Event::PointerMoved(pos), event(true), event(false)]
    }))
}

/// The point highest on screen, and where it is.
fn top_point(stage: &Stage<'_>) -> (VertexId, egui::Pos2) {
    model(stage)
        .iter_vertices()
        .map(|(id, v)| (id, stage.screen_of(v.world_position)))
        .min_by(|a, b| a.1.y.total_cmp(&b.1.y))
        .expect("a point")
}

/// Where the point nearest to `from` on screen is, other than the one at `from`.
fn nearest_other_point(stage: &Stage<'_>, from: egui::Pos2) -> egui::Pos2 {
    model(stage)
        .iter_vertices()
        .map(|(_, v)| stage.screen_of(v.world_position))
        .filter(|at| at.distance(from) > 4.0)
        .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
        .expect("another point")
}

/// The straight edge whose middle is nearest the origin: one of the inner block's.
fn edge_nearest_origin(stage: &Stage<'_>) -> Vec<VertexId> {
    let model = model(stage);
    model
        .iter_lines()
        .filter(|(_, line)| matches!(line.shape, mesh_model::LineShape::Straight))
        .map(|(_, line)| vec![line.start, line.end])
        .min_by(|a, b| {
            middle(model, a)
                .length()
                .total_cmp(&middle(model, b).length())
        })
        .expect("an edge")
}

/// Where row `index` of the legend's patches is on screen (0 is the first patch), for a
/// legend with one region row, as every dictionary of the workflows has.
fn legend_row(index: usize) -> egui::Pos2 {
    egui::pos2(1100.0, 108.0 + 20.0 * index as f32)
}

/// Writes an empty dictionary for the case `name` in the scratch cases and opens it.
fn new_dictionary(stage: &mut Stage<'_>, name: &str) {
    let case = stage.scratch.join("cases").join(name);
    let _ = std::fs::remove_dir_all(&case);
    assert!(
        stage
            .app
            .create_empty_dictionary(&case.join("system/blockMeshDict")),
        "the new dictionary is written"
    );
    stage.quiet();
}

/// A new dictionary holding the box template, seen from above one corner.
fn box_from_template() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        new_dictionary(stage, "box");
        stage.app.open_template_window();
        stage.app.insert_template();
        stage.app.template_window = None;
        stage.app.selection.clear();
        stage.quiet();
    })];
    steps.extend(view_from(DVec3::new(1.0, 0.7, 1.6)));
    steps
}

/// The edge of the model whose two ends pass `keep`.
fn edge_with_ends(stage: &Stage<'_>, keep: impl Fn(DVec3) -> bool) -> Vec<VertexId> {
    let model = model(stage);
    model
        .iter_lines()
        .map(|(_, line)| vec![line.start, line.end])
        .find(|edge| keep(position(model, edge[0])) && keep(position(model, edge[1])))
        .expect("the edge")
}

/// The top front edge of the box, along x.
fn box_top_front_edge(stage: &Stage<'_>) -> Vec<VertexId> {
    let (_, high) = bounds(stage);
    edge_with_ends(stage, |p| same(p.y, high.y) && same(p.z, high.z))
}

/// The front left edge of the box, upright, at its inlet end.
fn box_front_left_edge(stage: &Stage<'_>) -> Vec<VertexId> {
    let (low, high) = bounds(stage);
    edge_with_ends(stage, |p| same(p.x, low.x) && same(p.z, high.z))
}

/// "Check and fix an existing dictionary": a cell count that does not match, found in the
/// reports, fixed in Edit block, seen in the cell divisions and exported.
fn check_and_fix() -> Vec<Step> {
    let mut steps = vec![
        open(MIXER),
        with(|stage| {
            break_mixer_cells(stage);
            stage.app.reports_panel.is_open = true;
        }),
    ];
    steps.extend(snap_both("reports-panel", "workflow/check-02-reports"));
    steps.push(with(|stage| stage.app.focus_report(0, false)));
    steps.extend(snap_both(
        "reports-focused",
        "workflow/check-03-report-selected",
    ));
    steps.extend([
        // Edit block on the block the report selected: its direction along the shared edge
        // gets the 14 cells of the block with the changed count, so the two agree.
        act_loud(InputAction::EditBlock),
        with(|stage| {
            let model = model(stage);
            let (_, changed) = model.iter_blocks().nth(2).expect("a block");
            let changed_edges = direction_edges(changed.vertices, 0);
            let Some(window) = stage.app.block_window.as_ref() else {
                return;
            };
            let block = model.block(window.block).expect("the block");
            let along = (0..3)
                .find(|&d| {
                    direction_edges(block.vertices, d)
                        .iter()
                        .any(|edge| changed_edges.contains(edge))
                })
                .expect("a direction along the shared edge");
            let cells = changed.cells[0];
            if let Some(window) = stage.app.block_window.as_mut() {
                window.counts[along] = cells;
            }
        }),
    ]);
    steps.extend(snap_as("workflow/check-04-fix-cells"));
    steps.extend([
        with(|stage| {
            stage.app.apply_block_window();
            stage.app.block_window = None;
            stage.app.selection.clear();
            stage.app.notices.clear();
        }),
        act_loud(InputAction::ToggleDivisions),
    ]);
    steps.extend(snap_as("workflow/check-05-divisions"));
    steps.push(with(|stage| {
        stage.app.reports_panel.is_open = false;
        stage.app.begin_export(None);
    }));
    steps.extend(snap_as("workflow/check-06-export"));
    steps
}

/// "Start from a template": the Templates window on a new dictionary, the box it makes,
/// its cells in Edit block, and the menu of one of its patches.
fn template() -> Vec<Step> {
    let mut steps = vec![with(|stage| {
        new_dictionary(stage, "box");
        stage.app.open_template_window();
    })];
    steps.extend(snap_both("tools-templates", "workflow/template-01-window"));
    steps.extend([
        with(|stage| {
            stage.app.insert_template();
            stage.app.template_window = None;
            stage.app.selection.clear();
            stage.quiet();
        }),
        act(InputAction::FitAll),
    ]);
    steps.extend(view_from(DVec3::new(1.0, 0.7, 1.6)));
    steps.extend(snap_both(
        "templates-inserted",
        "workflow/template-02-inserted",
    ));
    steps.extend([
        pick_block(0),
        act(InputAction::EditBlock),
        with(|stage| {
            if let Some(window) = stage.app.block_window.as_mut() {
                window.counts[0] = 25;
            }
        }),
    ]);
    steps.extend(snap_as("workflow/template-03-edit-block"));
    steps.extend([
        with(|stage| {
            stage.app.apply_block_window();
            stage.app.block_window = None;
            stage.app.selection.clear();
            stage.quiet();
        }),
        Step::Wait(0.3),
        click(egui::PointerButton::Secondary, |_| legend_row(2)),
    ]);
    steps.extend(snap_as("workflow/template-04-patch-menu"));
    steps
}

/// "Curved edges and geometry", first part, on the box: the menu of an edge, a spline
/// shaped by moving its middle point, and an arc given to the matching edges.
fn curved_edges() -> Vec<Step> {
    let mut steps = box_from_template();
    steps.extend([
        pointer(|stage| {
            let edge = box_top_front_edge(stage);
            screen_middle(stage, &edge)
        }),
        Step::Wait(0.3),
        click(egui::PointerButton::Secondary, |stage| {
            let edge = box_top_front_edge(stage);
            screen_middle(stage, &edge)
        }),
    ]);
    steps.extend(snap_both("edge-menu", "workflow/edges-01-menu"));
    steps.extend([
        Step::Events(Box::new(|_| {
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]
        })),
        with(|stage| {
            stage.app.selection.clear();
            let edge = box_front_left_edge(stage);
            stage.app.selection.add(ElementKind::Line, &edge);
        }),
        act(InputAction::SetEdgeShape(EdgeShapeChoice::Spline)),
        Step::Wait(0.3),
        pointer(|stage| {
            let edge = box_front_left_edge(stage);
            screen_middle(stage, &edge)
        }),
        Step::Wait(0.3),
        click(egui::PointerButton::Primary, |stage| {
            let edge = box_front_left_edge(stage);
            screen_middle(stage, &edge)
        }),
        Step::Wait(0.3),
        act(InputAction::ToggleMoveTool),
        with(|stage| {
            stage.app.commit_dialog_value(0, "-0.05");
            stage.quiet();
        }),
    ]);
    steps.extend(snap_both("edge-spline-shaped", "workflow/edges-02-spline"));
    steps.extend([
        with(|stage| {
            stage.app.leave_transform_tools();
            stage.app.selection.clear();
            let edge = box_top_front_edge(stage);
            stage.app.selection.add(ElementKind::Line, &edge);
        }),
        act(InputAction::SetEdgeShape(EdgeShapeChoice::Arc)),
        with(|stage| {
            // A gentle arc, through a point 6 cm above the middle of the edge.
            let edge = box_top_front_edge(stage);
            let document = stage.app.document.as_mut().expect("open");
            let (id, line) = document
                .model
                .iter_lines()
                .find(|(_, line)| {
                    (line.start == edge[0] && line.end == edge[1])
                        || (line.start == edge[1] && line.end == edge[0])
                })
                .expect("the edge");
            let mut line = line.clone();
            let middle =
                (position(&document.model, edge[0]) + position(&document.model, edge[1])) / 2.0;
            line.shape =
                mesh_model::LineShape::ArcThroughPoint(middle + DVec3::new(0.0, 0.06, 0.0));
            mesh_model::ModelCommand::set_line(id, line)
                .apply(&mut document.model)
                .expect("applied");
            stage.app.refresh_after_model_change();
            stage.quiet();
        }),
        act(InputAction::EditEdge),
        with(|stage| {
            if let Some(window) = stage.app.edge_window.as_mut() {
                window.copies_to_matching = true;
            }
        }),
    ]);
    steps.extend(snap_both(
        "edge-arc-copy",
        "workflow/edges-03-arc-to-matching",
    ));
    steps.extend([
        with(|stage| {
            stage.app.apply_edge_window();
            stage.app.selection.clear();
            stage.quiet();
        }),
        act(InputAction::FitAll),
    ]);
    steps.extend(snap_both(
        "edge-arcs-copied",
        "workflow/edges-04-arcs-matched",
    ));
    steps
}

/// "Curved edges and geometry", second part, in X-ray on a case with geometry: the Geometry
/// window, an edge picked for projecting, and the edge projected onto the sphere.
fn projection() -> Vec<Step> {
    let mut steps = vec![
        open(CUBE),
        act(InputAction::SetDisplayMode(DisplayMode::XRay)),
        act(InputAction::ShowGeometry),
        Step::Wait(1.5),
    ];
    steps.extend(snap_both("geometry-window", "workflow/edges-05-geometry"));
    steps.extend([
        with(|stage| {
            stage.app.is_geometry_window_open = false;
            let edge = edge_nearest_origin(stage);
            stage.app.selection.add(ElementKind::Line, &edge);
        }),
        act(InputAction::SetEdgeShape(EdgeShapeChoice::Project)),
    ]);
    steps.extend(snap_both("edge-project", "workflow/edges-06-project"));
    steps.push(with(|stage| {
        stage.app.apply_project_window();
        stage.quiet();
    }));
    steps.extend(snap_both("edge-projected", "workflow/edges-07-projected"));
    steps
}

/// "Periodic and coupled patches", the steps before the patch editor: the faces of one
/// side picked for their patch, and the menu of that patch in the legend.
fn periodic() -> Vec<Step> {
    let mut steps = vec![open(MIXER)];
    // From below, where the side of the first cyclic patch faces the view.
    steps.extend(view_from(DVec3::new(0.6, -0.9, 1.2)));
    steps.extend([
        act(InputAction::SetSelectionFilter(SelectionFilter::Only(
            ElementKind::Face,
        ))),
        act(InputAction::ToggleAssignPatch),
        with(|stage| {
            for face in patch_faces(stage, "cyclic_half0") {
                stage.app.selection.add(ElementKind::Face, &face);
            }
            stage.app.patching.dialog.target =
                super::super::patches::TargetChoice::Existing("cyclic_half0".to_string());
        }),
    ]);
    steps.extend(snap_as("workflow/periodic-01-assign"));
    steps.extend([
        with(|stage| {
            stage.app.close_assign_window();
            stage.app.selection.clear();
            stage.quiet();
        }),
        act(InputAction::SetSelectionFilter(SelectionFilter::Auto)),
        Step::Wait(0.3),
        click(egui::PointerButton::Secondary, |_| legend_row(4)),
    ]);
    steps.extend(snap_as("workflow/periodic-02-patch-menu"));
    steps.extend([
        // A click on empty space closes the menu.
        click(egui::PointerButton::Primary, |_| egui::pos2(300.0, 700.0)),
        Step::Wait(0.3),
        with(|stage| {
            let index = stage
                .app
                .scene
                .patch_names()
                .iter()
                .position(|name| name == "cyclic_half0")
                .expect("the cyclic patch");
            stage
                .app
                .handle_legend_event(LegendEvent::Edit(FaceRole::Patch(index)), false);
        }),
    ]);
    steps.extend(snap_both(
        "patches-editor-cyclic",
        "workflow/periodic-03-cyclic",
    ));
    steps.extend([
        with(|stage| {
            stage.app.patching.editor = None;
            let half0: Vec<VertexId> = patch_faces(stage, "cyclic_half0")
                .into_iter()
                .flatten()
                .collect();
            let only_half1 = patch_faces(stage, "cyclic_half1")
                .into_iter()
                .flatten()
                .find(|id| !half0.contains(id))
                .expect("a point of one side only");
            stage.app.selection.add(ElementKind::Point, &[only_half1]);
        }),
        act(InputAction::ToggleMoveTool),
        with(|stage| {
            stage.app.commit_dialog_value(2, "0.3");
            stage.app.leave_transform_tools();
            stage.app.selection.clear();
            stage.quiet();
            stage.app.reports_panel.is_open = true;
        }),
    ]);
    steps.extend(snap_both(
        "patches-cyclic-mismatch",
        "workflow/periodic-04-mismatch",
    ));
    steps
}

/// The four edges of a block along direction `d` (0, 1, 2 for x1, x2, x3), each as its two
/// points in ascending order.
fn direction_edges(corners: [VertexId; 8], d: usize) -> Vec<[VertexId; 2]> {
    const EDGES: [[[usize; 2]; 4]; 3] = [
        [[0, 1], [3, 2], [7, 6], [4, 5]],
        [[0, 3], [1, 2], [5, 6], [4, 7]],
        [[0, 4], [1, 5], [2, 6], [3, 7]],
    ];
    EDGES[d]
        .iter()
        .map(|[a, b]| {
            let (a, b) = (corners[*a], corners[*b]);
            if a < b { [a, b] } else { [b, a] }
        })
        .collect()
}
