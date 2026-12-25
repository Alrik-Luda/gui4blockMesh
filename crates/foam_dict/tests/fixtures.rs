//! Parses every blockMeshDict fixture and checks the master file's syntax coverage.

use std::fs;
use std::path::PathBuf;

use foam_dict::{Entry, Value, parse, write};

/// Directory holding the fixtures, relative to this crate.
fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/blockMeshDict")
}

/// All `.blockMeshDict` and `.dict` fixture files.
fn fixture_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(fixture_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e == "blockMeshDict" || e == "dict")
        })
        .collect();
    files.sort();
    files
}

#[test]
fn every_fixture_parses_and_round_trips() {
    let files = fixture_files();
    assert!(
        files.len() >= 9,
        "expected the master and its variants, found {}",
        files.len()
    );
    for path in files {
        let text = fs::read_to_string(&path).unwrap();
        let parsed = parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let again = parse(&write(&parsed.dict))
            .unwrap_or_else(|e| panic!("{} (rewritten): {e}", path.display()));
        assert_eq!(
            parsed.dict,
            again.dict,
            "round trip changed {}",
            path.display()
        );
    }
}

/// Collects every `Word` in a value tree.
fn collect_words(value: &Value, words: &mut Vec<String>) {
    match value {
        Value::Word(w) => words.push(w.clone()),
        Value::List(items) | Value::Square(items) => {
            items.iter().for_each(|i| collect_words(i, words))
        }
        Value::Dict(d) => collect_dict_words(d, words),
        _ => {}
    }
}

fn collect_dict_words(dict: &foam_dict::Dict, words: &mut Vec<String>) {
    for entry in &dict.entries {
        match entry {
            Entry::Values { keyword, values } => {
                words.push(keyword.clone());
                values.iter().for_each(|v| collect_words(v, words));
            }
            Entry::Dict { keyword, dict } => {
                words.push(keyword.clone());
                collect_dict_words(dict, words);
            }
            Entry::Directive { name, args } => {
                words.push(name.clone());
                args.iter().for_each(|v| collect_words(v, words));
            }
        }
    }
}

#[test]
fn master_covers_the_documented_syntax() {
    let text = fs::read_to_string(fixture_dir().join("master.blockMeshDict")).unwrap();
    let dict = parse(&text).unwrap().dict;
    let mut words = Vec::new();
    collect_dict_words(&dict, &mut words);
    let required = [
        "verbose",
        "checkBlockFaceOrientation",
        "geometry",
        "vertices",
        "blocks",
        "edges",
        "faces",
        "defaultPatch",
        "boundary",
        "mergePatchPairs",
        "hex",
        "name",
        "project",
        "simpleGrading",
        "edgeGrading",
        "arc",
        "spline",
        "polyLine",
        "BSpline",
        "line",
        "sweep",
        "cyclic",
        "neighbourPatch",
        "empty",
        "symmetryPlane",
        "symmetry",
        "wall",
        "patch",
        "sphere",
        "searchableCylinder",
        "box",
        "plate",
    ];
    for word in required {
        assert!(
            words.iter().any(|w| w == word),
            "master is missing `{word}`"
        );
    }
}

#[test]
fn variants_cover_the_exclusive_and_external_syntax() {
    let mut seen = String::new();
    for name in [
        "variant_units",
        "variant_scale",
        "variant_convertToMeters",
        "variant_legacy_patches",
        "variant_macros",
        "variant_external_geometry",
        "variant_external_sweep_cone",
    ] {
        let text = fs::read_to_string(fixture_dir().join(format!("{name}.blockMeshDict"))).unwrap();
        let dict = parse(&text).unwrap().dict;
        let mut words = Vec::new();
        collect_dict_words(&dict, &mut words);
        seen.push_str(&words.join(" "));
        seen.push(' ');
    }
    for word in [
        "units",
        "scale",
        "convertToMeters",
        "patches",
        "#include",
        "#calc",
        "$L",
        "${L}",
        "projectCurve",
        "extrudedCircle",
        "triSurface",
        "sweep",
        "$posY",
    ] {
        assert!(
            seen.split(' ').any(|w| w == word),
            "variants are missing `{word}`"
        );
    }
}

/// Reads includes from the fixture directory.
struct FixtureIncludes;

impl foam_dict::IncludeResolver for FixtureIncludes {
    fn read_include(&self, name: &str) -> Result<String, foam_dict::IncludeError> {
        fs::read_to_string(fixture_dir().join(name)).map_err(|_| foam_dict::IncludeError::NotFound)
    }
}

#[test]
fn macro_fixture_resolves_to_plain_numbers() {
    let text = fs::read_to_string(fixture_dir().join("variant_macros.blockMeshDict")).unwrap();
    let resolved = foam_dict::parse_resolved(&text, &FixtureIncludes).unwrap();
    assert!(
        resolved.diagnostics.is_empty(),
        "{:?}",
        resolved.diagnostics
    );
    let mut words = Vec::new();
    collect_dict_words(&resolved.dict, &mut words);
    assert!(
        !words
            .iter()
            .any(|w| w.starts_with('$') || w.starts_with('#')),
        "{words:?}"
    );
    let block = resolved.dict.find_values("blocks").unwrap()[0]
        .as_list()
        .unwrap();
    assert_eq!(
        block[2].as_list().unwrap(),
        [Value::Int(10), Value::Int(10), Value::Int(10)]
    );
    let grading = block[4].as_list().unwrap();
    assert_eq!(
        grading[1].as_list().unwrap().len(),
        2,
        "$posY spliced as a multi-grading list"
    );
    assert_eq!(resolved.dict.find_values("h").unwrap(), [Value::Float(1.0)]);
}

#[test]
fn macro_free_fixtures_are_unchanged_by_resolving() {
    for name in [
        "master",
        "variant_units",
        "variant_scale",
        "variant_legacy_patches",
    ] {
        let text = fs::read_to_string(fixture_dir().join(format!("{name}.blockMeshDict"))).unwrap();
        let parsed = parse(&text).unwrap();
        let resolved = foam_dict::resolve(&parsed.dict, &foam_dict::NoIncludes);
        assert_eq!(resolved.dict, parsed.dict, "{name}");
        assert!(
            resolved.diagnostics.is_empty(),
            "{name}: {:?}",
            resolved.diagnostics
        );
    }
}
