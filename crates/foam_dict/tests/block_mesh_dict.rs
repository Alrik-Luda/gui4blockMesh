//! Round-trip and structure tests against a realistic OpenFOAM 14 blockMeshDict.

use foam_dict::{Entry, Value, parse, write};

/// A cavity-style blockMeshDict as OpenFOAM 14 tutorials write it.
const CAVITY_BLOCK_MESH_DICT: &str = r#"/*--------------------------------*- C++ -*----------------------------------*\
  =========                 |
  \\      /  F ield         | OpenFOAM: The Open Source CFD Toolbox
\*---------------------------------------------------------------------------*/
FoamFile
{
    format      ascii;
    class       dictionary;
    object      blockMeshDict;
}
// * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * //

convertToMeters 0.1;

vertices
(
    (0 0 0)
    (1 0 0)
    (1 1 0)
    (0 1 0)
    (0 0 0.1)
    (1 0 0.1)
    (1 1 0.1)
    (0 1 0.1)
);

blocks
(
    hex (0 1 2 3 4 5 6 7) (20 20 1) simpleGrading (1 1 1)
);

edges
(
    arc 0 1 (0.5 -0.1 0)
);

boundary
(
    movingWall
    {
        type wall;
        faces
        (
            (3 7 6 2)
        );
    }
    fixedWalls
    {
        type wall;
        faces
        (
            (0 4 7 3)
            (2 6 5 1)
            (1 5 4 0)
        );
    }
    frontAndBack
    {
        type empty;
        faces
        (
            (0 3 2 1)
            (4 5 6 7)
        );
    }
);

mergePatchPairs
(
);
"#;

#[test]
fn cavity_dict_has_the_expected_structure() {
    let out = parse(CAVITY_BLOCK_MESH_DICT).unwrap();
    // Only the OpenFOAM banner and rules: nothing with content is lost.
    assert_eq!(out.n_comments_dropped, 0);
    let d = &out.dict;
    assert_eq!(
        d.find_values("convertToMeters").unwrap()[0].as_f64(),
        Some(0.1)
    );
    assert!(d.find_dict("FoamFile").is_some());
    let vertices = d.find_values("vertices").unwrap()[0].as_list().unwrap();
    assert_eq!(vertices.len(), 8);
    let block = d.find_values("blocks").unwrap()[0].as_list().unwrap();
    assert_eq!(block[0].as_word(), Some("hex"));
    assert_eq!(block[2].as_list().unwrap()[0].as_usize(), Some(20));
    let boundary = d.find_values("boundary").unwrap()[0].as_list().unwrap();
    assert_eq!(
        boundary.len(),
        6,
        "three patches, each a name word plus a dict"
    );
    assert!(matches!(boundary[1], Value::Dict(_)));
    assert!(
        d.find_values("mergePatchPairs").unwrap()[0]
            .as_list()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn write_then_parse_gives_the_same_tree() {
    let first = parse(CAVITY_BLOCK_MESH_DICT).unwrap().dict;
    let text = write(&first);
    let second = parse(&text).unwrap().dict;
    assert_eq!(first, second);
}

#[test]
fn writing_is_idempotent() {
    let first = write(&parse(CAVITY_BLOCK_MESH_DICT).unwrap().dict);
    let second = write(&parse(&first).unwrap().dict);
    assert_eq!(first, second);
}

#[test]
fn floats_survive_a_round_trip_exactly() {
    let dict = parse("a 0.1 1e-7 123456789.123456789 -0.0;").unwrap().dict;
    let again = parse(&write(&dict)).unwrap().dict;
    assert_eq!(dict, again);
}

#[test]
fn strings_keywords_and_directives_round_trip() {
    let source = "#include \"other\"\n\"(a|b)\" { x 1; }\nname \"a \\\" b\";\nd [0 1 0 0 0 0 0];\n";
    let dict = parse(source).unwrap().dict;
    assert!(matches!(dict.entries[0], Entry::Directive { .. }));
    assert_eq!(parse(&write(&dict)).unwrap().dict, dict);
}

#[test]
fn errors_carry_a_position() {
    let err = parse("a 1;\nb (1 2\n").unwrap_err();
    assert!(err.to_string().starts_with("line "));
}
