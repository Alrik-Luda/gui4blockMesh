//! Frames of the whole app drawn without a window, by theme: `files` (opening, dialogs,
//! export), `views`, `selection`, `history`, `transform` (the move tool), `rotate_scale`
//! (rotate, scale and the gizmo), `patches` (Assign patch), `assign_edit` (Assign region,
//! Edit edge, Edit element), `create`, `preferences`, `replicate`, `subdivide` and `help` (the help key and window). This file holds what they share: drawing frames, pressing keys, clicking and
//! dragging, and the fixtures.

use super::*;
use crate::selection::BoxMode;
use crate::selection::ElementKind;
use crate::ui::welcome::WelcomeChoice;
use crate::viewport::camera::{DEFAULT_FOCAL_LENGTH_PX, StandardView};
use crate::viewport::gizmos::ball::VIEW_BALL_SIZE_PX;
use crate::viewport::gizmos::cube::{VIEW_CUBE_ARROW_ROW_PX, VIEW_CUBE_SIZE_PX};
use crate::viewport::panes::PaneLayout;
use crate::viewport::scene::FaceRole;
use glam::DVec3;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/blockMeshDict");

mod assign_edit;
mod autosave;
mod create;
mod edges;
mod files;
mod geometry;
mod help;
mod history;
mod inventory;
mod local_frame;
mod patches;
mod perf;
mod preferences;
mod quality;
mod references;
mod relations;
mod replicate;
mod reports;
mod revolve;
mod robot;
mod rotate_scale;
mod selection;
mod split;
mod step_adjustments;
mod step_builds;
mod step_marks;
mod step_moves;
mod step_opened;
mod step_relations;
mod step_tree;
mod step_variables;
mod subdivide;
mod templates;
mod transform;
mod vandal;
mod variables;
mod views;
mod work_plane;

/// Draws one 1280 × 720 frame with these input events, without any window or GPU. With no
/// renderer to upload the font textures to, egui is told that they were dropped.
fn run_frame_with(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    frame: usize,
    events: Vec<egui::Event>,
) {
    run_frame_held(ctx, app, frame, events, egui::Modifiers::NONE);
}

/// One frame with `modifiers` held.
fn run_frame_held(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    frame: usize,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
) {
    let mut events = events;
    events.insert(0, egui::Event::ModifiersChanged(modifiers));
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 720.0),
        )),
        time: Some(frame as f64 * 0.05),
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| app.show(ui));
    output.textures_delta.clear();
}

/// Draws `n` frames of a 1280 × 720 window without any window or GPU.
fn run_frames(ctx: &egui::Context, app: &mut ViewportApp, n: usize) {
    run_frames_from(ctx, app, 0, n);
}

/// An empty scratch folder for one test.
fn scratch_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir()
        .join("gui4blockmesh_app_tests")
        .join(format!("{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Copies the rotatingCube fixture to `folder/relative`.
fn place_dictionary(folder: &Path, relative: &str) -> PathBuf {
    let target = folder.join(relative);
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::copy(
        Path::new(FIXTURES).join("tutorials/rotatingCube.blockMeshDict"),
        &target,
    )
    .unwrap();
    target
}

/// Presses `button` at `from`, drags to `to` in steps and releases it, one frame each.
fn drag(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    button: egui::PointerButton,
    from: egui::Pos2,
    to: egui::Pos2,
    mut on_the_way: impl FnMut(&ViewportApp),
) {
    let press = |pressed| egui::Event::PointerButton {
        pos: from,
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut frame = 100;
    run_frame_with(
        ctx,
        app,
        frame,
        vec![egui::Event::PointerMoved(from), press(true)],
    );
    for k in 1..=5 {
        frame += 1;
        let at = from + (to - from) * (k as f32 / 5.0);
        run_frame_with(ctx, app, frame, vec![egui::Event::PointerMoved(at)]);
        on_the_way(app);
    }
    run_frame_with(
        ctx,
        app,
        frame + 1,
        vec![egui::Event::PointerButton {
            pos: to,
            button,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
}

/// A wheel turn of `amount` points over `at`, with `modifiers` held, then a few frames for
/// egui's smoothing to pass it on.
fn wheel(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    frame: usize,
    at: egui::Pos2,
    amount: f32,
    modifiers: egui::Modifiers,
) {
    run_frame_held(
        ctx,
        app,
        frame,
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, amount),
                phase: egui::TouchPhase::Move,
                modifiers,
            },
        ],
        modifiers,
    );
    for k in 1..=20 {
        run_frame_held(ctx, app, frame + k, Vec::new(), modifiers);
    }
}

/// Draws `n` frames from frame number `first` on (time goes on at 0.05 s a frame).
fn run_frames_from(ctx: &egui::Context, app: &mut ViewportApp, first: usize, n: usize) {
    for frame in first..first + n {
        run_frame_with(ctx, app, frame, Vec::new());
    }
}

/// A key press with `modifiers`, as egui reports it.
fn key_press(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// A left click at `at`, from frame number `frame` on.
fn click(ctx: &egui::Context, app: &mut ViewportApp, frame: usize, at: egui::Pos2) {
    click_held(ctx, app, frame, at, egui::Modifiers::NONE);
}

/// The app with the variant_units fixture open, fitted, the reports panel closed.
fn app_with_open_fixture(ctx: &egui::Context) -> ViewportApp {
    let mut app = ViewportApp::default();
    assert!(app.open_path(&Path::new(FIXTURES).join("variant_units.blockMeshDict")));
    app.messages.panel.is_open = false;
    run_frames(ctx, &mut app, 6);
    app
}

/// Where a world point is on screen in the 3D pane.
fn screen_of(app: &ViewportApp, world: DVec3) -> egui::Pos2 {
    let centre = app.view.rect.center();
    let s = app
        .view
        .panes
        .main()
        .project_world_to_screen(
            world,
            DVec2::new(centre.x as f64, centre.y as f64),
            DEFAULT_FOCAL_LENGTH_PX,
        )
        .unwrap();
    egui::pos2(s.x as f32, s.y as f32)
}

/// A left click at `at` with `modifiers` held, over two frames from `frame` on.
fn click_held(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    frame: usize,
    at: egui::Pos2,
    modifiers: egui::Modifiers,
) {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    run_frame_held(
        ctx,
        app,
        frame,
        vec![egui::Event::PointerMoved(at), button(true)],
        modifiers,
    );
    run_frame_held(ctx, app, frame + 1, vec![button(false)], modifiers);
    run_frame_held(ctx, app, frame + 2, Vec::new(), modifiers);
}

/// Two visible points of the open model, apart on screen and not covered by the legend, a
/// notice or a window, and where they are, for clicking.
fn two_points(ctx: &egui::Context, app: &ViewportApp) -> [(mesh_model::VertexId, egui::Pos2); 2] {
    let model = &app.document.as_ref().unwrap().model;
    let visible: Vec<(mesh_model::VertexId, egui::Pos2)> = model
        .iter_vertices()
        .map(|(id, v)| (id, screen_of(app, v.world_position)))
        // Not under the legend, a notice or a window.
        .filter(|(_, at)| {
            ctx.layer_id_at(*at)
                .is_none_or(|layer| layer.order == egui::Order::Background)
        })
        .filter(|(id, at)| {
            app.scene
                .elements_in_rect(
                    PaneId::Main.index(),
                    egui::Rect::from_center_size(*at, egui::Vec2::splat(2.0)),
                    ElementKind::Point,
                    false,
                )
                .contains(&vec![*id])
        })
        .collect();
    let first = visible[0];
    let second = *visible
        .iter()
        .find(|(_, at)| at.distance(first.1) > 30.0)
        .expect("two visible points apart");
    [first, second]
}

/// A key let go, as egui reports it.
fn key_release(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: false,
        repeat: false,
        modifiers,
    }
}

/// Draws frames from `frame` on until no undo or redo runs any more; returns the next frame.
fn wait_until_idle(ctx: &egui::Context, app: &mut ViewportApp, frame: usize) -> usize {
    let mut frame = frame;
    for _ in 0..500 {
        run_frame_with(ctx, app, frame, Vec::new());
        frame += 1;
        if !app.is_busy() {
            return frame;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the undo or redo did not finish");
}

/// Presses and lets go of `key` with `modifiers` in two frames from `frame` on, then waits
/// for the undo or redo it started; returns the next frame.
fn tap_and_wait(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    frame: usize,
    key: egui::Key,
    modifiers: egui::Modifiers,
) -> usize {
    run_frame_held(ctx, app, frame, vec![key_press(key, modifiers)], modifiers);
    run_frame_held(
        ctx,
        app,
        frame + 1,
        vec![key_release(key, modifiers)],
        modifiers,
    );
    wait_until_idle(ctx, app, frame + 2)
}

/// Puts point `id` at `at` as a step of its own, called `label`; true if it is done.
fn place(app: &mut ViewportApp, label: &str, id: mesh_model::VertexId, at: DVec3) -> bool {
    use crate::editing::steps::{StepAction, StepCorner};
    let points = vec![StepCorner::new(id, at)];
    app.take_actions(
        crate::editing::test_step(label),
        vec![StepAction::Outside { points }],
    )
}

/// The app as if the file it opened had held what `commands` make of it.
fn change_file(app: &mut ViewportApp, commands: Vec<mesh_model::ModelCommand>) {
    let model = &mut app.document.as_mut().expect("open").model;
    for command in commands {
        command.apply(model).expect("the command runs");
    }
    let model = model.clone();
    app.history.edits = crate::editing::history::EditHistory::new(&app.pick.selection);
    app.start_with_steps(crate::editing::steps::StepTree::default(), &model);
    app.refresh_after_model_change();
}

/// Adds `plane` to the open file, and picks it.
fn add_plane(app: &mut ViewportApp, plane: mesh_model::Reference) {
    let mut settings = app.document().unwrap().model.settings().clone();
    let name = plane.name.clone();
    settings.references.push(plane);
    change_file(app, vec![mesh_model::ModelCommand::set_settings(settings)]);
    app.pick.selection.replace_reference(&name);
}

/// The app with the fixture open and its first point moved 100 m along each axis by
/// `n_moves` edits (one metre more each); the first point's id and start position.
fn app_with_moves(
    ctx: &egui::Context,
    n_moves: usize,
) -> (ViewportApp, mesh_model::VertexId, glam::DVec3) {
    let mut app = app_with_open_fixture(ctx);
    let (id, start) = {
        let (id, vertex) = app
            .document()
            .unwrap()
            .model
            .iter_vertices()
            .next()
            .unwrap();
        (id, vertex.world_position)
    };
    for k in 1..=n_moves {
        let at = start + glam::DVec3::splat(k as f64);
        assert!(place(&mut app, &format!("Move {k}"), id, at));
    }
    (app, id, start)
}

/// The app with the fixture open, its first point selected and the move tool on (`M`);
/// the point's id and position.
fn app_moving_first_point(ctx: &egui::Context) -> (ViewportApp, mesh_model::VertexId, DVec3) {
    let mut app = app_with_open_fixture(ctx);
    let (id, start) = {
        let (id, vertex) = app
            .document()
            .unwrap()
            .model
            .iter_vertices()
            .next()
            .unwrap();
        (id, vertex.world_position)
    };
    app.select_explicitly(ElementKind::Point, &[vec![id]]);
    run_frame_with(
        ctx,
        &mut app,
        10,
        vec![key_press(egui::Key::M, egui::Modifiers::NONE)],
    );
    assert_eq!(app.pick.mouse_tool, MouseTool::Move);
    (app, id, start)
}

/// Where point `id` is now.
fn position_of(app: &ViewportApp, id: mesh_model::VertexId) -> DVec3 {
    app.document()
        .unwrap()
        .model
        .vertex(id)
        .unwrap()
        .world_position
}

/// A spot in the 3D pane clear of the overlays.
fn free_spot(app: &ViewportApp) -> egui::Pos2 {
    app.view.rect.center() + egui::vec2(-120.0, 80.0)
}

/// A left drag from `from` to `to` with `modifiers` held, from frame `frame` on; returns
/// the next frame.
fn drag_held(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    frame: usize,
    from: egui::Pos2,
    to: egui::Pos2,
    modifiers: egui::Modifiers,
) -> usize {
    let button = |at, pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    run_frame_held(
        ctx,
        app,
        frame,
        vec![egui::Event::PointerMoved(from), button(from, true)],
        modifiers,
    );
    for k in 1..=6 {
        let at = from + (to - from) * (k as f32 / 6.0);
        run_frame_held(
            ctx,
            app,
            frame + k,
            vec![egui::Event::PointerMoved(at)],
            modifiers,
        );
    }
    run_frame_held(ctx, app, frame + 7, vec![button(to, false)], modifiers);
    frame + 8
}

/// The newest point of the open model (ids only grow) and its position.
fn newest_point(app: &ViewportApp) -> (mesh_model::VertexId, DVec3) {
    let (id, vertex) = app
        .document()
        .unwrap()
        .model
        .iter_vertices()
        .last()
        .unwrap();
    (id, vertex.world_position)
}

/// How many points, lines and faces the open model has.
fn element_counts(app: &ViewportApp) -> (usize, usize, usize) {
    let model = &app.document().unwrap().model;
    (
        model.iter_vertices().count(),
        model.iter_lines().count(),
        model.iter_faces().count(),
    )
}

/// Moves the cursor to `at` in one frame, then presses `key` with `modifiers` in the next.
fn press_with_cursor_at(
    ctx: &egui::Context,
    app: &mut ViewportApp,
    frame: usize,
    at: egui::Pos2,
    key: egui::Key,
    modifiers: egui::Modifiers,
) {
    run_frame_with(ctx, app, frame, vec![egui::Event::PointerMoved(at)]);
    run_frame_held(
        ctx,
        app,
        frame + 1,
        vec![key_press(key, modifiers)],
        modifiers,
    );
}

/// How many blocks the open model has.
fn n_blocks(app: &ViewportApp) -> usize {
    app.document().unwrap().model.iter_blocks().count()
}

/// The ids of the open model's points at these positions, in order.
fn points_at(app: &ViewportApp, positions: &[DVec3]) -> Vec<mesh_model::VertexId> {
    let model = &app.document().unwrap().model;
    positions
        .iter()
        .map(|at| {
            model
                .iter_vertices()
                .find(|(_, v)| v.world_position == *at)
                .map(|(id, _)| id)
                .unwrap()
        })
        .collect()
}
