//! Behaviour of the store on a real folder.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use dialects::Dialect;
use dialects::openfoam14::OpenFoam14;
use foam_dict::NoIncludes;
use mesh_model::{BlockMeshModel, Scaling};
use project_storage::*;

/// A fresh folder under the system temp dir, removed when dropped.
struct TempFolder(PathBuf);

impl TempFolder {
    fn new() -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "gui4blockmesh-store-test-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn store(&self) -> ProjectStore {
        ProjectStore::new(StoreRoot::at(self.0.join("store")))
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn master_model() -> BlockMeshModel {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/blockMeshDict/master.blockMeshDict"
    ))
    .unwrap();
    OpenFoam14.read(&text, &NoIncludes).unwrap().model
}

fn files_below(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                found.push(
                    path.strip_prefix(folder)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    found.sort();
    found
}

#[test]
fn fingerprints_are_stable_and_notice_any_change() {
    let a = fingerprint_bytes(b"vertices ();");
    assert_eq!(a, fingerprint_bytes(b"vertices ();"));
    assert_ne!(a, fingerprint_bytes(b"vertices ( );"));
    assert_ne!(a, fingerprint_bytes(b"vertices ();\n"));
    assert_eq!(a.len(), 40);
    assert_eq!(
        fingerprint_bytes(b""),
        concat!("cbf29ce484222325", "84222325cbf29ce4", "00000000")
    );
}

#[test]
fn a_missing_file_has_no_fingerprint() {
    let temp = TempFolder::new();
    assert_eq!(fingerprint_file(&temp.0.join("nope")).unwrap(), None);
    std::fs::write(temp.0.join("d"), b"x").unwrap();
    assert_eq!(
        fingerprint_file(&temp.0.join("d")).unwrap(),
        Some(fingerprint_bytes(b"x"))
    );
}

#[test]
fn project_ids_follow_the_file_not_the_spelling_of_its_path() {
    let temp = TempFolder::new();
    let dict = temp.0.join("blockMeshDict");
    std::fs::write(&dict, "x").unwrap();
    let direct = ProjectId::for_path(&dict);
    let roundabout = ProjectId::for_path(&temp.0.join(".").join("blockMeshDict"));
    assert_eq!(direct, roundabout);
    assert_ne!(direct, ProjectId::for_path(&temp.0.join("other")));
    assert_ne!(ProjectId::untitled("a"), ProjectId::untitled("b"));
    assert_ne!(ProjectId::untitled("a"), direct);
}

#[test]
fn the_default_root_is_the_dot_folder_in_home() {
    let root = StoreRoot::in_home(Path::new("/home/someone"));
    assert_eq!(root.folder(), Path::new("/home/someone/.gui4blockMesh"));
}

#[test]
fn settings_default_then_round_trip() {
    let temp = TempFolder::new();
    let store = temp.store();
    assert_eq!(store.load_settings().unwrap(), UserSettings::default());
    assert_eq!(UserSettings::default().autosave_interval_seconds, 300);
    let settings = UserSettings {
        default_scaling: Scaling::Units("mm".into()),
        language: "de".into(),
        ..UserSettings::default()
    };
    store.save_settings(&settings).unwrap();
    assert_eq!(store.load_settings().unwrap(), settings);
}

#[test]
fn the_sidecar_round_trips_with_view_and_export_choices() {
    let temp = TempFolder::new();
    let store = temp.store();
    let id = ProjectId::for_path(&temp.0.join("blockMeshDict"));
    assert_eq!(store.load_record(&id).unwrap(), None);
    let mut record = ProjectRecord::new("/cases/a/system/blockMeshDict");
    record.baseline_fingerprint = Some(fingerprint_bytes(b"abc"));
    record.export_scaling = Some(Scaling::Units("mm".into()));
    record.view.yaw_rad = 0.5;
    record.view.world_target = [1.0, 2.0, 3.0];
    store.save_record(&id, &record).unwrap();
    assert_eq!(store.load_record(&id).unwrap(), Some(record));
}

#[test]
fn a_saved_project_keeps_its_unexported_edits_and_can_still_undo_them_after_reload() {
    let temp = TempFolder::new();
    let store = temp.store();
    let id = ProjectId::untitled("t");
    let mut model = master_model();
    let mut history = mesh_model::History::new();
    let (vertex, _) = model.iter_vertices().next().unwrap();
    let original = model.vertex(vertex).unwrap().clone();
    let mut moved = original.clone();
    moved.world_position.y -= 1.0;
    history
        .execute(
            &mut model,
            "Move point",
            vec![mesh_model::ModelCommand::set_vertex(vertex, moved)],
        )
        .unwrap();

    let mut record = ProjectRecord::new("/c/system/blockMeshDict");
    record.working_model = Some(model.clone());
    record.undo_history = Some(history);
    store.save_record(&id, &record).unwrap();

    let back = store.load_record(&id).unwrap().unwrap();
    let mut model = back.working_model.unwrap();
    let mut history = back.undo_history.unwrap();
    assert_eq!(history.undo(&mut model).as_deref(), Some("Move point"));
    assert_eq!(model.vertex(vertex), Some(&original));
}

#[test]
fn fields_from_newer_versions_that_this_build_does_not_know_are_tolerated_if_the_version_matches() {
    let temp = TempFolder::new();
    let store = temp.store();
    let id = ProjectId::untitled("t");
    store.save_record(&id, &ProjectRecord::new("x")).unwrap();
    let path = temp
        .0
        .join("store/projects")
        .join(id.as_str())
        .join("sidecar.ron");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        text.replacen("view:", "future_field: 7,\n    view:", 1),
    )
    .unwrap();
    assert!(store.load_record(&id).unwrap().is_some());
}

#[test]
fn a_damaged_sidecar_is_moved_aside_and_reported() {
    let temp = TempFolder::new();
    let store = temp.store();
    let id = ProjectId::untitled("t");
    store.save_record(&id, &ProjectRecord::new("x")).unwrap();
    let path = temp
        .0
        .join("store/projects")
        .join(id.as_str())
        .join("sidecar.ron");
    std::fs::write(&path, "(format_version: 1, dict_path: ").unwrap();
    let error = store.load_record(&id).unwrap_err();
    let StoreError::Corrupt { moved_to, .. } = error else {
        panic!("expected Corrupt");
    };
    assert!(moved_to.unwrap().exists());
    assert!(!path.exists());
    assert_eq!(
        store.load_record(&id).unwrap(),
        None,
        "the next start is clean"
    );
}

#[test]
fn a_file_from_a_newer_version_is_refused_and_left_untouched() {
    let temp = TempFolder::new();
    let store = temp.store();
    let id = ProjectId::untitled("t");
    let path = temp
        .0
        .join("store/projects")
        .join(id.as_str())
        .join("sidecar.ron");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "(format_version: 99, something_new: true)").unwrap();
    assert_eq!(
        store.load_record(&id).unwrap_err(),
        StoreError::UnsupportedVersion {
            path: path.clone(),
            found: 99,
            supported: 1
        }
    );
    assert!(path.exists());
}

#[test]
fn recent_projects_keep_newest_first_without_duplicates_and_at_most_ten() {
    let mut recent = RecentProjects::default();
    for n in 0..12 {
        recent.record_opened(&format!("/p/{n}"), n);
    }
    assert_eq!(recent.projects.len(), 10);
    assert_eq!(recent.projects[0].dict_path, "/p/11");
    recent.record_opened("/p/5", 100);
    assert_eq!(recent.projects[0].dict_path, "/p/5");
    assert_eq!(
        recent
            .projects
            .iter()
            .filter(|p| p.dict_path == "/p/5")
            .count(),
        1
    );
    recent.forget("/p/5");
    assert!(recent.projects.iter().all(|p| p.dict_path != "/p/5"));

    let temp = TempFolder::new();
    let store = temp.store();
    assert!(store.load_recent().unwrap().projects.is_empty());
    store.save_recent(&recent).unwrap();
    assert_eq!(store.load_recent().unwrap(), recent);
}

#[test]
fn an_autosaved_master_model_comes_back_identical_with_its_change_flags() {
    let temp = TempFolder::new();
    let store = temp.store();
    let id = ProjectId::untitled("t");
    let mut model = master_model();
    let (vertex, _) = model.iter_vertices().next().unwrap();
    let mut moved = model.vertex(vertex).unwrap().clone();
    moved.world_position.x += 0.25;
    mesh_model::History::new()
        .execute(
            &mut model,
            "move",
            vec![mesh_model::ModelCommand::set_vertex(vertex, moved)],
        )
        .unwrap();

    let autosave = AutosaveFile::new(model.clone(), Some("/c/blockMeshDict".into()), None, 1000);
    store.write_autosave(&id, &autosave).unwrap();
    let back = store.read_autosave(&id).unwrap().unwrap();
    assert_eq!(back.model, model);
    assert_eq!(back.saved_unix_seconds, 1000);
}

#[test]
fn writing_an_autosave_leaves_no_temporary_file_and_replaces_the_old_one() {
    let temp = TempFolder::new();
    let store = temp.store();
    let id = ProjectId::untitled("t");
    for seconds in [1, 2, 3] {
        let autosave = AutosaveFile::new(BlockMeshModel::new(), None, None, seconds);
        store.write_autosave(&id, &autosave).unwrap();
    }
    assert_eq!(
        store
            .read_autosave(&id)
            .unwrap()
            .unwrap()
            .saved_unix_seconds,
        3
    );
    let files = files_below(&temp.0.join("store"));
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].ends_with("guiDict.save"), "{files:?}");
    assert!(files[0].starts_with("autosaves"), "{files:?}");
}

#[test]
fn recovery_is_offered_only_when_an_autosave_exists_and_flags_a_changed_dictionary() {
    let temp = TempFolder::new();
    let store = temp.store();
    let id = ProjectId::untitled("t");
    assert_eq!(store.read_autosave(&id).unwrap(), None);

    let base = fingerprint_bytes(b"v1");
    let autosave = AutosaveFile::new(BlockMeshModel::new(), None, Some(base.clone()), 42);
    store.write_autosave(&id, &autosave).unwrap();
    let found = store.read_autosave(&id).unwrap().expect("offered");
    assert_eq!(found.saved_unix_seconds, 42);
    assert!(!found.is_dict_changed_since(Some(&base)));
    assert!(found.is_dict_changed_since(Some(&fingerprint_bytes(b"v2"))));
    assert!(found.is_dict_changed_since(None), "the file is gone");
    store.discard_autosave(&id).unwrap();
    store.discard_autosave(&id).unwrap();
    assert_eq!(store.read_autosave(&id).unwrap(), None);
}

#[test]
fn a_damaged_autosave_is_moved_aside_and_recovery_then_offers_nothing() {
    let temp = TempFolder::new();
    let store = temp.store();
    let id = ProjectId::untitled("t");
    store
        .write_autosave(
            &id,
            &AutosaveFile::new(BlockMeshModel::new(), None, None, 1),
        )
        .unwrap();
    let path = temp
        .0
        .join("store/autosaves")
        .join(id.as_str())
        .join("guiDict.save");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, &text[..text.len() / 2]).unwrap();
    assert!(matches!(
        store.read_autosave(&id),
        Err(StoreError::Corrupt { .. })
    ));
    assert_eq!(store.read_autosave(&id).unwrap(), None);
}

#[test]
fn an_autosave_whose_mesh_names_missing_points_is_moved_aside() {
    let temp = TempFolder::new();
    let store = temp.store();
    let id = ProjectId::untitled("t");
    let text = "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)); \
                blocks (hex (0 1 2 3 4 5 6 7) (1 1 1) simpleGrading (1 1 1)); boundary ();";
    let model = OpenFoam14.read(text, &NoIncludes).unwrap().model;
    let point = model.iter_vertices().next().unwrap().0;
    let autosave = AutosaveFile::new(model.clone(), None, None, 1);
    store.write_autosave(&id, &autosave).unwrap();
    let found = store.read_autosave(&id).unwrap().expect("offered");
    assert_eq!(found.model.lines_at(point), model.lines_at(point));

    let path = (temp.0.join("store/autosaves").join(id.as_str())).join("guiDict.save");
    let text = std::fs::read_to_string(&path).unwrap();
    let damaged = text.replacen(&format!("start:({})", point.0), "start:(999)", 1);
    assert_ne!(damaged, text);
    std::fs::write(&path, damaged).unwrap();
    let error = store.read_autosave(&id).unwrap_err();
    assert!(matches!(error, StoreError::Corrupt { .. }), "{error:?}");
}

#[test]
fn dictionary_status_covers_every_combination() {
    let mut record = ProjectRecord::new("x");
    let now = fingerprint_bytes(b"now");
    assert_eq!(dict_status(&record, None), DictStatus::Missing);
    assert_eq!(dict_status(&record, Some(&now)), DictStatus::NoBaseline);
    record.baseline_fingerprint = Some(now.clone());
    assert_eq!(dict_status(&record, Some(&now)), DictStatus::Unchanged);
    assert_eq!(
        dict_status(&record, Some(&fingerprint_bytes(b"later"))),
        DictStatus::ChangedOutside
    );
    assert_eq!(dict_status(&record, None), DictStatus::Missing);
}

#[test]
fn views_and_settings_from_before_the_new_fields_still_load() {
    let old_view = "(world_target: (1.0, 2.0, 3.0), distance: 4.0, yaw_rad: 0.5, pitch_rad: 0.25)";
    let view: ViewState = ron::from_str(old_view).unwrap();
    assert_eq!(view.orientation, None, "the angles are used instead");
    assert!(!view.is_orthographic && view.display.is_none());
    let old_settings = "(format_version: 1, default_scaling: None, input_preset: \"paraview\", locale: \"en\", autosave_interval_seconds: 300)";
    let settings: UserSettings = ron::from_str(old_settings).unwrap();
    assert_eq!(settings.viewport, ViewportPreferences::default());
    assert!(
        settings.viewport.orientation_gizmo == project_storage::OrientationGizmoSetting::Axes
            && !settings.viewport.has_controls_on_right
    );
}

#[test]
fn a_model_saved_by_version_0_4_0_still_reads() {
    // It kept which elements had changed since the export, in the model and in the commands.
    let model = "(vertices: {(3): (world_position: (1.0, 2.0, 3.0), projection_geometry: [], \
                 name: None, is_anchored: false)}, lines: {}, faces: {}, blocks: {}, patches: {}, \
                 settings: SETTINGS, next_raw_id: 4, changes: {Vertex((3)): Added}, \
                 removed_baseline: [Line((1))])";
    let settings = ron::to_string(BlockMeshModel::new().settings()).unwrap();
    let model: BlockMeshModel = ron::from_str(&model.replace("SETTINGS", &settings)).unwrap();
    assert_eq!(model.iter_vertices().count(), 1);
    let command = "RemoveLine(id: (1))";
    assert!(ron::from_str::<mesh_model::ModelCommand>(command).is_ok());
    let vertex = "(world_position: (1.0, 2.0, 3.0), projection_geometry: [], name: None, \
                  is_anchored: false)";
    let command = format!("AddVertex(id: (3), vertex: {vertex}, flag: Exact(Edited))");
    let read: mesh_model::ModelCommand = ron::from_str(&command).unwrap();
    let (id, vertex) = model.iter_vertices().next().unwrap();
    assert_eq!(
        read,
        mesh_model::ModelCommand::add_vertex(id, vertex.clone())
    );
}
