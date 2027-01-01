//! Coupled and mapped patches: the OpenFOAM 14 tutorials that use them read,
//! check clean and write back the same; the checks find what OpenFOAM 14 would stop on.

use dialects::openfoam14::OpenFoam14;
use dialects::{Dialect, ExportOptions, ImportOutput, Issue, IssueKind, Severity};
use foam_dict::NoIncludes;
use glam::DVec3;
use mesh_model::*;

const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/blockMeshDict/tutorials"
);

fn tutorial(name: &str) -> ImportOutput {
    let text = std::fs::read_to_string(format!("{FIXTURES}/{name}.blockMeshDict")).unwrap();
    OpenFoam14.read(&text, &NoIncludes).unwrap()
}

fn import(text: &str) -> ImportOutput {
    OpenFoam14.read(text, &NoIncludes).unwrap()
}

fn export(model: &BlockMeshModel) -> String {
    OpenFoam14
        .write(model, &ExportOptions::default())
        .unwrap()
        .text
}

fn check(model: &BlockMeshModel) -> Vec<Issue> {
    OpenFoam14.check(model, &ExportOptions::default()).unwrap()
}

fn errors(issues: &[Issue]) -> Vec<&Issue> {
    issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .collect()
}

fn patch_type(model: &BlockMeshModel, name: &str) -> PatchType {
    model.patch(name).unwrap().patch_type.clone()
}

#[test]
fn the_coupled_tutorials_read_their_types_check_clean_and_write_back_the_same() {
    for name in [
        "mixerSRF",
        "planarCouette",
        "pitzDailyLESDevelopedInlet",
        "thermalBendingPlate",
        "filmCylinderFluid",
        "impeller",
    ] {
        let read = tutorial(name);
        let import_errors: Vec<_> = read
            .issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .collect();
        assert!(import_errors.is_empty(), "{name}: {import_errors:?}");
        let found = check(&read.model);
        assert!(errors(&found).is_empty(), "{name}: {:?}", errors(&found));
        assert!(
            read.model.settings().patch_passthrough.is_empty(),
            "{name} keeps nothing as written: {:?}",
            read.model.settings().patch_passthrough
        );
        let again = import(&export(&read.model));
        for patch in read.model.iter_patches() {
            assert_eq!(
                patch_type(&again.model, &patch.name),
                patch.patch_type,
                "{name}: {}",
                patch.name
            );
        }
    }
}

#[test]
fn mixer_srf_scales_its_rotation_centre_like_the_vertices() {
    let read = tutorial("mixerSRF");
    let PatchType::Cyclic {
        neighbour_patch,
        transform:
            CoupleTransform::Rotational {
                axis,
                centre,
                angle_degrees,
            },
    } = patch_type(&read.model, "cyclic_half0")
    else {
        panic!("rotational cyclic expected");
    };
    assert_eq!(neighbour_patch, "cyclic_half1");
    assert_eq!(axis, DVec3::Z);
    assert!(
        (centre - DVec3::new(0.0, 0.1, 0.0)).length() < 1e-15,
        "scale 0.1"
    );
    assert_eq!(angle_degrees, None);
    let text = export(&read.model);
    assert!(text.contains("transformType rotational;"));
    assert!(text.contains("rotationCentre (0 1 0);"), "{text}");
}

#[test]
fn mapped_tutorials_keep_regions_offsets_and_the_extrusion_side() {
    let plate = tutorial("thermalBendingPlate");
    assert_eq!(
        patch_type(&plate.model, "bottomSurface"),
        PatchType::MappedWall(MappedCoupling {
            neighbour_region: Some("heatsink".into()),
            neighbour_patch: "topSurface".into(),
            transform: CoupleTransform::Automatic,
        })
    );
    let inlet = tutorial("pitzDailyLESDevelopedInlet");
    let PatchType::MappedInternal {
        offset: MappedOffset::Direction { offset },
        ..
    } = patch_type(&inlet.model, "inlet")
    else {
        panic!("mappedInternal expected");
    };
    assert!(
        (offset - DVec3::new(0.0495, 0.0, 0.0)).length() < 1e-15,
        "units [mm]"
    );
    assert!(export(&inlet.model).contains("offset (49.5 0 0);"));
    let film = tutorial("filmCylinderFluid");
    assert!(matches!(
        patch_type(&film.model, "film"),
        PatchType::MappedExtrudedWall {
            is_extruded_region: false,
            ..
        }
    ));
}

/// A box of two blocks along x, 2 by 1 by 1, with cyclic patches on its x ends.
fn box_with_cyclic_ends(left: PatchType, right: PatchType, right_cells: u32) -> String {
    format!(
        "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)
                   (2 0 0) (2 1 0) (2 0 1) (2 1 1));
         blocks (hex (0 1 2 3 4 5 6 7) (2 3 4) simpleGrading (1 1 1)
                 hex (1 8 9 2 5 10 11 6) (2 {right_cells} 4) simpleGrading (1 1 1));
         boundary (
            left {{ type {}; faces ((0 4 7 3)); }}
            right {{ type {}; faces ((8 9 11 10)); }}
         );",
        type_entries(&left),
        type_entries(&right)
    )
}

fn type_entries(patch_type: &PatchType) -> String {
    let mut text = patch_type.type_word().to_string();
    if let Some(partner) = patch_type.neighbour_patch() {
        text += &format!("; neighbourPatch {partner}");
    }
    match patch_type.transform() {
        Some(CoupleTransform::Translational {
            separation: Some(s),
        }) => {
            text += &format!(
                "; transformType translational; separation ({} {} {})",
                s.x, s.y, s.z
            )
        }
        Some(CoupleTransform::None) => text += "; transformType none",
        _ => {}
    }
    text
}

fn cyclic(partner: &str, transform: CoupleTransform) -> PatchType {
    PatchType::Cyclic {
        neighbour_patch: partner.into(),
        transform,
    }
}

fn kinds(issues: &[Issue]) -> Vec<IssueKind> {
    issues.iter().map(|i| i.kind).collect()
}

#[test]
fn a_cyclic_pair_across_a_box_couples_by_translation_and_wrong_settings_are_errors() {
    let automatic = import(&box_with_cyclic_ends(
        cyclic("right", CoupleTransform::Automatic),
        cyclic("left", CoupleTransform::Automatic),
        3,
    ));
    assert!(errors(&check(&automatic.model)).is_empty());

    let given = import(&box_with_cyclic_ends(
        cyclic(
            "right",
            CoupleTransform::Translational {
                separation: Some(DVec3::new(-2.0, 0.0, 0.0)),
            },
        ),
        cyclic("left", CoupleTransform::Automatic),
        3,
    ));
    assert!(errors(&check(&given.model)).is_empty());

    let wrong = import(&box_with_cyclic_ends(
        cyclic(
            "right",
            CoupleTransform::Translational {
                separation: Some(DVec3::new(-1.5, 0.0, 0.0)),
            },
        ),
        cyclic("left", CoupleTransform::Automatic),
        3,
    ));
    let found = kinds(&check(&wrong.model));
    assert!(
        found.contains(&IssueKind::CyclicGeometryMismatch),
        "{found:?}"
    );

    let disagreeing = import(&box_with_cyclic_ends(
        cyclic("right", CoupleTransform::None),
        cyclic(
            "left",
            CoupleTransform::Translational {
                separation: Some(DVec3::new(2.0, 0.0, 0.0)),
            },
        ),
        3,
    ));
    let found = kinds(&check(&disagreeing.model));
    assert!(
        found.contains(&IssueKind::IncompatibleTransforms)
            || found.contains(&IssueKind::CyclicGeometryMismatch),
        "{found:?}"
    );

    let uneven = import(&box_with_cyclic_ends(
        cyclic("right", CoupleTransform::Automatic),
        cyclic("left", CoupleTransform::Automatic),
        5,
    ));
    assert!(kinds(&check(&uneven.model)).contains(&IssueKind::CyclicFaceCountMismatch));

    let against_wall = import(&box_with_cyclic_ends(
        cyclic("right", CoupleTransform::Automatic),
        PatchType::Wall,
        3,
    ));
    assert!(kinds(&check(&against_wall.model)).contains(&IssueKind::CouplingMismatch));
}

#[test]
fn an_old_style_cyclic_is_split_into_two_halves() {
    let read = import(
        "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
         blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));
         patches ( cyclic ends ((0 4 7 3) (1 2 6 5)) );",
    );
    assert_eq!(
        patch_type(&read.model, "ends_half0"),
        cyclic("ends_half1", CoupleTransform::Automatic)
    );
    assert_eq!(read.model.patch("ends_half1").unwrap().faces.len(), 1);
    assert!(errors(&check(&read.model)).is_empty());
}

#[test]
fn esi_syntax_is_reported_and_never_converted_silently() {
    let read = import(
        "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
         blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));
         boundary (
            a { type cyclicAMI; neighbourPatch b; faces ((0 4 7 3)); }
            b { type mappedPatch; sampleMode nearestPatchFace; samplePatch a; faces ((1 2 6 5)); }
         );",
    );
    assert_eq!(
        patch_type(&read.model, "a"),
        PatchType::Other("cyclicAMI".into())
    );
    assert_eq!(
        patch_type(&read.model, "b"),
        PatchType::Other("mappedPatch".into())
    );
    let warnings: Vec<String> = read
        .issues
        .iter()
        .filter(|i| i.severity == Severity::Warning)
        .map(|i| i.message.to_string())
        .collect();
    assert!(
        warnings.iter().any(|m| m.contains("cyclicAMI")),
        "{warnings:?}"
    );
    assert!(
        warnings.iter().any(|m| m.contains("mappedPatch")),
        "{warnings:?}"
    );
    let text = export(&read.model);
    assert!(
        text.contains("sampleMode nearestPatchFace;"),
        "kept as written"
    );
}

#[test]
fn the_transforms_worked_out_match_the_tutorial_geometry() {
    use dialects::openfoam14::coupled_checks::worked_out_transform;
    let worked_out = |name: &str, own: &str, partner: &str| {
        let read = tutorial(name);
        let own = read.model.patch(own).unwrap();
        let partner = read.model.patch(partner).unwrap();
        worked_out_transform(
            &read.model,
            own,
            partner,
            own.patch_type.transform().unwrap(),
        )
        .unwrap()
    };
    // The impeller is a 30 degree sector about the x axis through the origin.
    let CoupleTransform::Rotational {
        axis,
        centre,
        angle_degrees: Some(angle),
    } = worked_out("impeller", "cyclicIn1", "cyclicIn2")
    else {
        panic!("rotational expected");
    };
    assert_eq!(axis.x.abs(), 1.0);
    assert_eq!(centre, DVec3::ZERO);
    assert_eq!(angle.abs(), 30.0);
    // mixerSRF: a quarter turn about its given axis and centre (scaled to metres).
    assert_eq!(
        worked_out("mixerSRF", "cyclic_half0", "cyclic_half1"),
        CoupleTransform::Rotational {
            axis: DVec3::Z,
            centre: DVec3::new(0.0, 0.1, 0.0),
            angle_degrees: Some(-90.0),
        }
    );
    // planarCouette: the channel is 0.1 m long.
    assert_eq!(
        worked_out("planarCouette", "cyc_half0", "cyc_half1"),
        CoupleTransform::Translational {
            separation: Some(DVec3::new(-0.1, 0.0, 0.0)),
        }
    );
}

#[test]
fn non_conformal_couples_come_from_the_dictionary_beside_and_go_back_with_the_export() {
    let impeller = std::fs::read_to_string(format!("{FIXTURES}/impeller.blockMeshDict")).unwrap();
    let couples = "nonConformalCouples { nonCouple { patches (nonCoupleIn1 nonCoupleIn2); \
                   transform rotational; rotationAxis (1 0 0); rotationCentre (0 0 0); \
                   rotationAngle 30; } }";
    let includes =
        foam_dict::MemoryIncludes::new().with_file("createNonConformalCouplesDict", couples);
    let read = OpenFoam14.read(&impeller, &includes).unwrap();
    let setup = &read.model.settings().non_conformal;
    assert_eq!(setup.couples.len(), 1);
    assert_eq!(setup.couples[0].owner_patch, "nonCoupleIn1");
    let found = check(&read.model);
    assert!(errors(&found).is_empty(), "{:?}", errors(&found));
    assert!(found.iter().any(|i| {
        i.message
            .to_string()
            .contains("run createNonConformalCouples after blockMesh")
    }));
    let output = OpenFoam14
        .write(&read.model, &ExportOptions::default())
        .unwrap();
    let [companion] = &output.companion_files[..] else {
        panic!("one companion: {:?}", output.companion_files);
    };
    assert_eq!(companion.file_name, "createNonConformalCouplesDict");
    assert!(
        companion
            .text
            .contains("patches         (nonCoupleIn1 nonCoupleIn2);")
    );
    assert!(companion.text.contains("rotationAngle   30;"));

    let mut model = read.model.clone();
    let mut settings = model.settings().clone();
    settings.non_conformal.couples[0].neighbour_patch = "ghost".into();
    History::new()
        .execute(
            &mut model,
            "test",
            vec![ModelCommand::set_settings(settings)],
        )
        .unwrap();
    assert!(kinds(&check(&model)).contains(&IssueKind::CyclicNeighbourMissing));
    assert!(
        OpenFoam14
            .write(&tutorial("planarCouette").model, &ExportOptions::default())
            .unwrap()
            .companion_files
            .is_empty(),
        "no couples, no file"
    );
}

/// A box 2 long in x with `block` as its only block, coupled from left to right.
fn cyclic_box(block: &str) -> BlockMeshModel {
    import(&format!(
        "vertices ((0 0 0) (2 0 0) (2 1 0) (0 1 0) (0 0 1) (2 0 1) (2 1 1) (0 1 1));
         blocks ({block});
         boundary (l {{ type cyclic; neighbourPatch r; faces ((0 4 7 3)); }}
                   r {{ type cyclic; neighbourPatch l; faces ((1 2 6 5)); }});"
    ))
    .model
}

fn issues_of_kind(model: &BlockMeshModel, kind: IssueKind) -> Vec<Issue> {
    let mut found = check(model);
    found.retain(|issue| issue.kind == kind);
    found
}

#[test]
fn cells_of_a_cyclic_pair_that_do_not_lie_opposite_each_other_are_a_warning() {
    let even = cyclic_box("hex (0 1 2 3 4 5 6 7) (4 4 4) simpleGrading (1 3 1)");
    assert!(issues_of_kind(&even, IssueKind::CyclicCellMismatch).is_empty());
    // checkMesh of OpenFOAM 14: "Error in coupled point location: 14 faces have their 0th or
    // consecutive vertex not opposite their coupled equivalent".
    let uneven = cyclic_box(
        "hex (0 1 2 3 4 5 6 7) (4 4 4) edgeGrading (1 1 1 1
         ((0.5 0.5 4)(0.5 0.5 0.25)) ((0.5 0.5 0.25)(0.5 0.5 4))
         ((0.5 0.5 0.25)(0.5 0.5 4)) ((0.5 0.5 4)(0.5 0.5 0.25)) 1 1 1 1)",
    );
    let found = issues_of_kind(&uneven, IssueKind::CyclicCellMismatch);
    assert_eq!(found.len(), 1, "once for the pair: {found:?}");
    assert_eq!(found[0].severity, Severity::Warning);
}

#[test]
fn wedges_have_to_lie_at_a_small_angle_to_a_coordinate_plane() {
    let wedge = |low: f64, high: f64| {
        let at = |angle: f64, r: f64| {
            let (sin, cos) = angle.to_radians().sin_cos();
            format!("{} {}", r * cos, r * sin)
        };
        let (a, b) = (at(low, 1.0), at(high, 1.0));
        import(&format!(
            "vertices ((0 0 0) (1 0 0) (1 {b}) (0 {b}) (1 {a}) (0 {a}));
             blocks (hex (0 1 2 3 0 1 4 5) (4 4 1) simpleGrading (1 1 1));
             boundary (front {{ type wedge; faces ((0 1 2 3)); }}
                       back {{ type wedge; faces ((0 1 4 5)); }});"
        ))
        .model
    };
    let errors = |low, high| {
        let mut found = issues_of_kind(&wedge(low, high), IssueKind::WedgePatch);
        found.retain(|issue| issue.severity == Severity::Error);
        found.len()
    };
    assert_eq!(errors(-2.5, 2.5), 0);
    assert_eq!(errors(0.0, 5.0), 1, "one side lies in the plane");
    assert_eq!(errors(42.0, 47.0), 2, "close to none");
}

#[test]
fn pairs_to_merge_have_to_lie_on_each_other() {
    let pair = |dx: f64, dy: f64| {
        let mut points = String::new();
        for (dx, dy) in [(0.0, 0.0), (1.0 + dx, dy)] {
            for z in [0, 1] {
                for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    points += &format!("({} {} {z}) ", x + dx, y + dy);
                }
            }
        }
        let model = import(&format!(
            "vertices ({points});
             blocks (hex (0 1 2 3 4 5 6 7) (4 4 4) simpleGrading (1 1 1)
                     hex (8 9 10 11 12 13 14 15) (3 3 3) simpleGrading (1 1 1));
             boundary (m {{ type patch; faces ((1 2 6 5)); }}
                       s {{ type patch; faces ((8 12 15 11)); }});
             mergePatchPairs ((m s));"
        ))
        .model;
        issues_of_kind(&model, IssueKind::MergePairApart).len()
    };
    // As blockMesh of OpenFOAM 14 merges them, or not.
    assert_eq!([pair(0.0, 0.0), pair(0.1, 0.0), pair(0.0, 0.5)], [0, 0, 0]);
    assert_eq!([pair(0.5, 0.0), pair(0.0, 1.0), pair(0.0, 1.5)], [1, 1, 1]);
}

#[test]
fn a_face_of_three_blocks_is_an_error() {
    let dictionary = |third: &str| {
        format!(
            "vertices ((0 0 0) (1 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1)
                       (2 0 0) (2 1 0) (2 0 1) (2 1 1) (2 0 -1) (2 1 -1));
             blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1)
                     hex (1 8 9 2 5 10 11 6) (2 2 2) simpleGrading (1 1 1) {third});"
        )
    };
    let n_found = |third: &str| {
        issues_of_kind(
            &import(&dictionary(third)).model,
            IssueKind::FaceOfManyBlocks,
        )
        .len()
    };
    assert_eq!(n_found(""), 0);
    // As tried with blockMesh, which finds that the face "points inwards".
    let third = "hex (1 12 13 2 5 8 9 6) (2 2 2) simpleGrading (1 1 1)";
    assert_eq!(n_found(third), 1);
}

#[test]
fn a_curve_whose_points_are_all_in_one_place_is_an_error() {
    let n_errors = |curve: &str| {
        let model = import(&format!(
            "vertices ((0 0 0) (0 0 0) (1 1 0) (0 1 0) (0 0 1) (1 0 1) (1 1 1) (0 1 1));
             blocks (hex (0 1 2 3 4 5 6 7) (2 2 2) simpleGrading (1 1 1));
             edges ({curve});"
        ))
        .model;
        let found = OpenFoam14.check(&model, &ExportOptions::default()).unwrap();
        let on_curve = |i: &&dialects::Issue| i.message.to_string().contains("curved edge");
        let is_error = |i: &&dialects::Issue| i.severity == Severity::Error;
        found.iter().filter(on_curve).filter(is_error).count()
    };
    assert_eq!(n_errors("polyLine 0 1 ((0 0 0))"), 1);
    assert_eq!(n_errors("polyLine 0 1 ((0 0 0) (0.5 -0.5 0))"), 0);
}
