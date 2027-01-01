//! The values of a few small meshes against those OpenFOAM 14 gives them: the points blockMesh
//! wrote and the numbers checkMesh printed, both with 17 digits. More meshes can be compared
//! with the example `compare`, where OpenFOAM is installed.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use dialects::Dialect;
use dialects::openfoam14::OpenFoam14;
use foam_dict::NoIncludes;
use glam::DVec3;
use mesh_model::BlockMeshModel;
use mesh_quality::{
    Limits, Measure, MeshQuality, QualityError, Surfaces, block_points, mesh_quality,
};

mod common;

/// What OpenFOAM says about a mesh.
struct Expected {
    /// The dictionary in `tests/cases`.
    name: &'static str,
    n_cells: u64,
    n_inner_faces: u64,
    /// The largest non-orthogonality and the average.
    angles: [f64; 2],
    /// Severely non-orthogonal faces and errors.
    n_steep: [u64; 2],
    max_skewness: f64,
    max_aspect_ratio: f64,
    min_volume: f64,
    n_negative_volumes: u64,
    max_face_area: f64,
    n_wrongly_oriented: u64,
    /// Three of the points.
    points: [[f64; 3]; 3],
}

const EXPECTED: [Expected; 6] = [
    Expected {
        name: "sphere",
        n_cells: 504,
        n_inner_faces: 1321,
        angles: [51.72115435687903, 24.490017772665666],
        n_steep: [0, 0],
        max_skewness: 1.7037317121299775,
        max_aspect_ratio: 4.836931441540194,
        min_volume: 1.6408340083488692e-09,
        n_negative_volumes: 0,
        max_face_area: 3.4462687657441884e-05,
        n_wrongly_oriented: 0,
        points: [
            [
                0.006602549686639992,
                0.0021275047919152267,
                -0.007202781476334534,
            ],
            [
                -0.006985933374379475,
                0.004272822977437685,
                -0.007528313810021504,
            ],
            [
                -0.01505870458549141,
                -0.0014242048359636348,
                -0.020235546816022208,
            ],
        ],
    },
    Expected {
        name: "wedge",
        n_cells: 270,
        n_inner_faces: 501,
        angles: [51.6291500159825, 16.192248594895023],
        n_steep: [0, 0],
        max_skewness: 0.470104306859001,
        max_aspect_ratio: 10.470952667989406,
        min_volume: 3.404556999647092e-10,
        n_negative_volumes: 0,
        max_face_area: 1.5536045453887858e-05,
        n_wrongly_oriented: 0,
        points: [
            [
                0.015576860031055817,
                0.006133877873563925,
                -0.0002678108916450436,
            ],
            [
                0.1274895920340254,
                0.011883586096852937,
                -0.0005188485741238053,
            ],
            [0.0033333333333333335, 0.0, 0.0],
        ],
    },
    Expected {
        name: "sector",
        n_cells: 462,
        n_inner_faces: 1201,
        angles: [8.92331155340583, 5.58680256131046],
        n_steep: [0, 0],
        max_skewness: 0.3925269292033503,
        max_aspect_ratio: 6.507689776213265,
        min_volume: 0.0008546927536348523,
        n_negative_volumes: 0,
        max_face_area: 0.14048223061943652,
        n_wrongly_oriented: 0,
        points: [
            [1.1389996500636896, 1.0844172916887922, 0.5625000000000001],
            [0.7112418260391341, 0.8062059985552357, 0.75],
            [0.9369497250000114, 0.3494641795992588, 0.0],
        ],
    },
    Expected {
        name: "flat",
        n_cells: 520,
        n_inner_faces: 987,
        angles: [21.032975961381656, 6.204412890581099],
        n_steep: [0, 0],
        max_skewness: 1.2499830023912504,
        max_aspect_ratio: 14338.560806330182,
        min_volume: 8.264815996748313e-11,
        n_negative_volumes: 0,
        max_face_area: 0.001927845635735003,
        n_wrongly_oriented: 0,
        points: [
            [0.4353173093218442, 0.0069108033759729265, 0.0],
            [0.0, 0.0002423496717556575, 0.0],
            [0.4336745763346265, 0.0011886551546087284, 0.001],
        ],
    },
    Expected {
        name: "folded",
        n_cells: 300,
        n_inner_faces: 760,
        angles: [172.57129627692774, 38.547292332215235],
        n_steep: [29, 56],
        max_skewness: 75.38987724177811,
        max_aspect_ratio: 1.7493752751450374e+101,
        min_volume: -0.004120370370370365,
        n_negative_volumes: 23,
        max_face_area: 0.05639020250248803,
        n_wrongly_oriented: 151,
        points: [
            [0.25, 1.0, 0.0],
            [0.75, 0.4000000000000001, 0.0],
            [1.616666666666667, 0.3, 0.4666666666666666],
        ],
    },
    Expected {
        name: "collapsed",
        n_cells: 56,
        n_inner_faces: 90,
        angles: [2.5221123840441306, 0.7323629273715477],
        n_steep: [0, 0],
        max_skewness: 0.2820512820512823,
        max_aspect_ratio: 53.06122448979595,
        min_volume: 1.0416666666666661e-05,
        n_negative_volumes: 0,
        max_face_area: 0.01891248526147297,
        n_wrongly_oriented: 0,
        points: [
            [
                -0.16666666666666666,
                0.025000000000000005,
                -0.005000000000000001,
            ],
            [2.0, 0.075, 0.015],
            [0.0, 0.07500000000000001, -0.015],
        ],
    },
];

/// The model of a dictionary in `tests/cases`.
fn model(name: &str) -> BlockMeshModel {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let text = std::fs::read_to_string(folder.join(format!("{name}.blockMeshDict"))).unwrap();
    OpenFoam14.read(&text, &NoIncludes).unwrap().model
}

fn quality(model: &BlockMeshModel, limits: &Limits) -> Result<MeshQuality, QualityError> {
    let surfaces = common::surfaces_of(model, Path::new("."));
    mesh_quality(model, &surfaces, limits, &AtomicBool::new(false))
}

#[test]
fn small_meshes_have_the_values_openfoam_gives_them() {
    for expected in &EXPECTED {
        let name = expected.name;
        let found = quality(&model(name), &Limits::default()).unwrap().summary;
        let is_near = |what: &str, own: f64, theirs: f64| {
            let apart = (own - theirs).abs() / theirs.abs().max(f64::MIN_POSITIVE);
            assert!(apart < 1e-9, "{name}: {what} is {own}, not {theirs}");
        };
        assert_eq!(found.n_cells, expected.n_cells, "{name}");
        assert_eq!(found.n_inner_faces, expected.n_inner_faces, "{name}");
        let [max, average] = expected.angles;
        is_near("the largest angle", found.max_non_orthogonality, max);
        is_near("the average", found.average_non_orthogonality, average);
        let steep = [
            found.n_severely_non_orthogonal,
            found.n_non_orthogonality_errors,
        ];
        assert_eq!(steep, expected.n_steep, "{name}");
        is_near("the skewness", found.max_skewness, expected.max_skewness);
        let ratio = expected.max_aspect_ratio;
        is_near("the aspect ratio", found.max_aspect_ratio, ratio);
        is_near("the smallest volume", found.min_volume, expected.min_volume);
        let n_negative = expected.n_negative_volumes;
        assert_eq!(found.n_negative_volumes, n_negative, "{name}");
        is_near(
            "the largest face",
            found.max_face_area,
            expected.max_face_area,
        );
        let n_wrong = expected.n_wrongly_oriented;
        assert_eq!(found.n_wrongly_oriented, n_wrong, "{name}");
    }
}

#[test]
fn small_meshes_have_the_points_blockmesh_gives_them() {
    for expected in &EXPECTED {
        let model = model(expected.name);
        let surfaces = common::surfaces_of(&model, Path::new("."));
        let go = AtomicBool::new(false);
        let blocks = block_points(&model, &surfaces, &Limits::default(), &go).unwrap();
        for point in expected.points.map(DVec3::from_array) {
            let nearest = (blocks.iter())
                .flat_map(|block| &block.points)
                .map(|own| own.distance(point))
                .fold(f64::INFINITY, f64::min);
            assert!(
                nearest < 1e-13,
                "{}: {point} is {nearest} off",
                expected.name
            );
        }
    }
}

#[test]
fn the_worst_cells_come_first_and_only_as_many_as_asked_for() {
    let limits = Limits {
        max_worst: 5,
        ..Limits::default()
    };
    let model = model("folded");
    let found = quality(&model, &limits).unwrap();
    for measure in [
        Measure::NonOrthogonality,
        Measure::Skewness,
        Measure::Volume,
    ] {
        let worst: Vec<_> = (found.worst.iter())
            .filter(|cell| cell.measure == measure)
            .collect();
        assert_eq!(worst.len(), 5, "{measure:?}");
        let values: Vec<f64> = worst.iter().map(|cell| cell.value).collect();
        let is_volume = measure == Measure::Volume;
        assert!(
            values.windows(2).all(|pair| if is_volume {
                pair[0] <= pair[1]
            } else {
                pair[0] >= pair[1]
            }),
            "{measure:?}: {values:?}"
        );
        let expected = match measure {
            Measure::NonOrthogonality => found.summary.max_non_orthogonality,
            Measure::Skewness => found.summary.max_skewness,
            _ => found.summary.min_volume,
        };
        assert_eq!(values[0], expected, "{measure:?}");
    }
    // They are in the second block, the one that folds over.
    let (folded, _) = model.iter_blocks().nth(1).unwrap();
    let worst = found.worst.iter().find(|c| c.measure == Measure::Volume);
    assert_eq!(worst.unwrap().block, folded);
    let blocks: Vec<f64> = found.blocks.iter().map(|b| b.min_volume).collect();
    assert!(blocks[0] > 0.0 && blocks[1] == found.summary.min_volume);
}

#[test]
fn a_mesh_that_is_too_large_or_cannot_be_made_or_is_not_wanted_any_more_gives_none() {
    let model = model("flat");
    let few = Limits {
        max_cells: 519,
        ..Limits::default()
    };
    assert_eq!(quality(&model, &few), Err(QualityError::TooManyCells(520)));
    let stopped = AtomicBool::new(true);
    let found = mesh_quality(&model, &Surfaces::new(), &Limits::default(), &stopped);
    assert_eq!(found, Err(QualityError::Cancelled));
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let text = std::fs::read_to_string(folder.join("flat.blockMeshDict")).unwrap();
    let text = text.replace("(3 40 1)", "(3 41 1)");
    let other = OpenFoam14.read(&text, &NoIncludes).unwrap().model;
    let found = quality(&other, &Limits::default());
    assert!(matches!(found, Err(QualityError::CellsDisagree(_))));
}

#[test]
fn surfaces_that_are_not_known_are_named() {
    let go = AtomicBool::new(false);
    let found = mesh_quality(&model("sphere"), &Surfaces::new(), &Limits::default(), &go);
    assert_eq!(found.unwrap().unknown_surfaces, ["ball"]);
}
