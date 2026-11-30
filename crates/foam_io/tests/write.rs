//! Writing dictionary files: backup and replacement.

use std::fs;
use std::path::PathBuf;

use foam_io::{BACKUP_SUFFIX, write_dictionary_file};

/// A fresh, empty folder for one test.
fn scratch_folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("foam_io_write")
        .join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_new_file_is_written_without_a_backup() {
    let folder = scratch_folder("new_file");
    let path = folder.join("blockMeshDict");
    let written = write_dictionary_file(&path, "vertices ();\n").unwrap();
    assert_eq!(written.backup, None);
    assert_eq!(fs::read_to_string(&path).unwrap(), "vertices ();\n");
    assert_eq!(
        fs::read_dir(&folder).unwrap().count(),
        1,
        "no temporary file is left"
    );
}

#[test]
fn replacing_a_file_keeps_the_previous_version_as_a_backup() {
    let folder = scratch_folder("replace");
    let path = folder.join("blockMeshDict");
    fs::write(&path, "// original with comments\n").unwrap();
    let written = write_dictionary_file(&path, "new\n").unwrap();
    let backup = written.backup.expect("the old file is kept");
    assert!(
        backup
            .to_string_lossy()
            .ends_with(&format!("blockMeshDict{BACKUP_SUFFIX}"))
    );
    assert_eq!(
        fs::read_to_string(&backup).unwrap(),
        "// original with comments\n"
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");

    // A second export replaces the backup with the version it overwrites.
    write_dictionary_file(&path, "newer\n").unwrap();
    assert_eq!(fs::read_to_string(&backup).unwrap(), "new\n");
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
}

#[test]
fn a_failed_write_leaves_nothing_behind() {
    let folder = scratch_folder("missing_folder");
    let path = folder.join("does_not_exist").join("blockMeshDict");
    assert!(write_dictionary_file(&path, "x").is_err());
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
}
