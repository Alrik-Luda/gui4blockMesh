//! Reads the coupled and mapped patch types of OpenFOAM 14 (Foundation): `cyclic`,
//! `cyclicSlip`, `mapped`, `mappedWall`, `mappedInternal` and `mappedExtrudedWall`, with the
//! keywords their OpenFOAM 14 classes read.
//!
//! The older spellings OpenFOAM 14 still accepts are read and reported, as the writer uses
//! the current ones: `transform` (now `transformType`), `separationVector` (now
//! `separation`), `sampleRegion` and `samplePatch` (now `neighbourRegion` and
//! `neighbourPatch`). ESI OpenFOAM syntax that OpenFOAM 14 does not accept (`transform
//! coincidentFullMatch`, the type `mappedPatch`, `cyclicAMI` and its relatives) is reported
//! and never turned into something else silently.
//!
//! Lengths (`rotationCentre`, `separation`, `offset`, `distance`) are in dictionary units,
//! scaled like the vertices: blockMesh sets OpenFOAM's length unit to its scale before the
//! patches are read. A unit written after the value (`[mm]`) takes precedence.

use foam_dict::{Dict, Value};
use glam::DVec3;
use mesh_model::{CoupleTransform, MappedCoupling, MappedOffset, PatchType};

use super::super::format::metres_per_unit;
use crate::Severity;

/// The keywords of OpenFOAM 14's `cyclicTransform` (and their older spellings).
const TRANSFORM_KEYWORDS: [&str; 7] = [
    "transformType",
    "transform",
    "rotationAxis",
    "rotationCentre",
    "rotationAngle",
    "separation",
    "separationVector",
];

/// The `transform` values of ESI OpenFOAM that OpenFOAM 14 does not know.
const ESI_TRANSFORM_WORDS: [&str; 3] = ["unknown", "coincidentFullMatch", "noOrdering"];

/// Patch types of ESI OpenFOAM (or of older Foundation releases) that OpenFOAM 14 has not
/// got, with what OpenFOAM 14 offers instead.
const TYPES_NOT_IN_OPENFOAM_14: [(&str, &str); 6] = [
    (
        "cyclicAMI",
        "non-conformal coupling replaces it: give both sides type patch (or wall) and couple them with createNonConformalCouples after blockMesh",
    ),
    (
        "cyclicACMI",
        "non-conformal coupling replaces it: give both sides type patch (or wall) and couple them with createNonConformalCouples after blockMesh",
    ),
    (
        "cyclicPeriodicAMI",
        "non-conformal coupling replaces it: give both sides type patch (or wall) and couple them with createNonConformalCouples after blockMesh",
    ),
    (
        "cyclicRepeatAMI",
        "non-conformal coupling replaces it: give both sides type patch (or wall) and couple them with createNonConformalCouples after blockMesh",
    ),
    (
        "mappedPatch",
        "it is ESI OpenFOAM's name; OpenFOAM 14 has mapped (from another patch) and mappedInternal (from the cells at an offset)",
    ),
    (
        "mappedMixed",
        "it is a boundary condition, not a patch type; use mapped or mappedWall as the patch type",
    ),
];

/// Types OpenFOAM utilities create, which blockMesh cannot construct from a blockMeshDict.
const TYPES_MADE_BY_UTILITIES: [(&str, &str); 5] = [
    ("nonConformalCyclic", "createNonConformalCouples"),
    ("nonConformalError", "createNonConformalCouples"),
    ("nonConformalMappedWall", "createNonConformalCouples"),
    ("processor", "decomposePar"),
    ("processorCyclic", "decomposePar"),
];

/// A coupled patch type read from a `boundary` entry.
pub(super) struct CoupledType {
    /// The type.
    pub(super) patch_type: PatchType,
    /// The keywords the type took; the rest of the entry is kept as written.
    pub(super) consumed: Vec<&'static str>,
}

/// What reading a patch's type found worth telling.
pub(super) type TypeMessages = Vec<(Severity, String)>;

/// The first value of `key`, if any.
fn first<'a>(body: &'a Dict, key: &str) -> Option<&'a Value> {
    body.find_values(key).and_then(|v| v.first())
}

/// The word of `key`, if it is one.
fn word<'a>(body: &'a Dict, key: &str) -> Option<&'a str> {
    first(body, key).and_then(Value::as_word)
}

/// The metres per unit of a `[unit]` written after the value, if any, else `factor`.
fn length_factor(values: &[Value], factor: f64) -> f64 {
    match values.get(1) {
        Some(Value::Square(items)) => match items.as_slice() {
            [Value::Word(unit)] => metres_per_unit(unit).unwrap_or(factor),
            _ => factor,
        },
        _ => factor,
    }
}

/// A vector `(x y z)` of `key` with a length unit, in metres.
fn length_vector(body: &Dict, key: &str, factor: f64) -> Option<DVec3> {
    let values = body.find_values(key)?;
    let scale = length_factor(values, factor);
    plain_vector(values.first()?).map(|v| v * scale)
}

/// A length scalar of `key`, in metres.
fn length_scalar(body: &Dict, key: &str, factor: f64) -> Option<f64> {
    let values = body.find_values(key)?;
    let scale = length_factor(values, factor);
    values.first()?.as_f64().map(|v| v * scale)
}

/// `(x y z)` without scaling.
fn plain_vector(value: &Value) -> Option<DVec3> {
    match value.as_list()? {
        [x, y, z] => Some(DVec3::new(x.as_f64()?, y.as_f64()?, z.as_f64()?)),
        _ => None,
    }
}

/// An angle of `key` in degrees: OpenFOAM 14 reads `rotationAngle` in degrees unless a
/// unit says otherwise (`[rad]`).
fn angle_degrees(body: &Dict, key: &str) -> Option<f64> {
    let values = body.find_values(key)?;
    let angle = values.first()?.as_f64()?;
    match values.get(1) {
        Some(Value::Square(items)) if matches!(items.as_slice(), [Value::Word(u)] if u == "rad") => {
            Some(angle.to_degrees())
        }
        _ => Some(angle),
    }
}

/// Reads the `cyclicTransform` keywords of `body`; `patch` names the patch in messages.
pub(in crate::openfoam14) fn read_transform(
    body: &Dict,
    patch: &str,
    factor: f64,
    messages: &mut TypeMessages,
) -> CoupleTransform {
    let (type_word, keyword) = match (word(body, "transformType"), word(body, "transform")) {
        (Some(w), _) => (Some(w), "transformType"),
        (None, Some(w)) => (Some(w), "transform"),
        (None, None) => (None, "transformType"),
    };
    if keyword == "transform" {
        messages.push((
            Severity::Note,
            format!(
                "Patch `{patch}` uses the older keyword `transform`; OpenFOAM 14 reads it and the export writes `transformType`."
            ),
        ));
    }
    match type_word {
        None | Some("unspecified") => CoupleTransform::Automatic,
        Some("none") => CoupleTransform::None,
        Some("rotational") => {
            let axis = first(body, "rotationAxis").and_then(plain_vector);
            let centre = length_vector(body, "rotationCentre", factor);
            match (axis, centre) {
                (Some(axis), Some(centre)) => CoupleTransform::Rotational {
                    axis,
                    centre,
                    angle_degrees: angle_degrees(body, "rotationAngle"),
                },
                _ => {
                    messages.push((
                        Severity::Error,
                        format!(
                            "Patch `{patch}` is rotational but lacks a readable `rotationAxis` or `rotationCentre`; OpenFOAM 14 needs both. It was read as automatic."
                        ),
                    ));
                    CoupleTransform::Automatic
                }
            }
        }
        Some("translational") => {
            let separation = match length_vector(body, "separation", factor) {
                Some(s) => Some(s),
                None => {
                    let old = length_vector(body, "separationVector", factor);
                    if old.is_some() {
                        messages.push((
                            Severity::Note,
                            format!(
                                "Patch `{patch}` uses the older keyword `separationVector`; OpenFOAM 14 reads it and the export writes `separation`."
                            ),
                        ));
                    }
                    old
                }
            };
            CoupleTransform::Translational { separation }
        }
        Some(esi) if ESI_TRANSFORM_WORDS.contains(&esi) => {
            let (read_as, transform) = if esi == "coincidentFullMatch" {
                ("none", CoupleTransform::None)
            } else {
                ("automatic", CoupleTransform::Automatic)
            };
            messages.push((
                Severity::Warning,
                format!(
                    "Patch `{patch}` has `{keyword} {esi}`, which is ESI OpenFOAM syntax; OpenFOAM 14 (Foundation) knows none, rotational and translational. It was read as {read_as}."
                ),
            ));
            transform
        }
        Some(other) => {
            messages.push((
                Severity::Error,
                format!(
                    "Patch `{patch}` has the unknown transform `{other}`; OpenFOAM 14 knows none, rotational and translational. It was read as automatic."
                ),
            ));
            CoupleTransform::Automatic
        }
    }
}

/// The partner region and patch of a mapped type, with the older keywords; `None` for the
/// patch if it has none (`coupleGroup` or `samePatch` instead, kept as written).
fn read_partner(
    body: &Dict,
    patch: &str,
    messages: &mut TypeMessages,
) -> (Option<String>, Option<String>) {
    let mut older = Vec::new();
    let mut pick = |current: &'static str, old: &'static str| -> Option<String> {
        match (word(body, current), word(body, old)) {
            (Some(w), _) => Some(w.to_string()),
            (None, Some(w)) => {
                older.push(format!("`{old}` (now `{current}`)"));
                Some(w.to_string())
            }
            (None, None) => None,
        }
    };
    let region = pick("neighbourRegion", "sampleRegion");
    let partner = pick("neighbourPatch", "samplePatch");
    if !older.is_empty() {
        messages.push((
            Severity::Note,
            format!(
                "Patch `{patch}` uses the older {}; OpenFOAM 14 reads them and the export writes the current keywords.",
                older.join(" and ")
            ),
        ));
    }
    (region, partner)
}

/// Reports the ESI keywords of a mapped patch that OpenFOAM 14 ignores or reads otherwise.
fn report_esi_mapping_keywords(body: &Dict, patch: &str, messages: &mut TypeMessages) {
    if let Some(mode) = word(body, "sampleMode") {
        messages.push((
            Severity::Warning,
            format!(
                "Patch `{patch}` has `sampleMode {mode}` (ESI OpenFOAM); OpenFOAM 14 reads it as `method`, which takes matching, nearest, intersection or inverseDistance. It is kept as written."
            ),
        ));
    }
    if let Some(mode) = word(body, "offsetMode")
        && (mode == "uniform" || mode == "nonuniform")
    {
        messages.push((
            Severity::Warning,
            format!(
                "Patch `{patch}` has `offsetMode {mode}` (ESI OpenFOAM); OpenFOAM 14 offsets only mappedInternal patches, with normal or direction. It is kept as written."
            ),
        ));
    }
}

/// The coupled type for `type_word`, or `None` if it is not one this reader models (the
/// caller then keeps the word and the entries as written). Reports the types OpenFOAM 14
/// has not got and those utilities create.
pub(super) fn read_coupled_type(
    type_word: &str,
    body: &Dict,
    patch: &str,
    factor: f64,
    messages: &mut TypeMessages,
) -> Option<CoupledType> {
    let mut consumed: Vec<&'static str> = Vec::new();
    let patch_type = match type_word {
        "cyclic" | "cyclicSlip" => {
            let neighbour_patch = word(body, "neighbourPatch")?.to_string();
            consumed.push("neighbourPatch");
            consumed.extend(TRANSFORM_KEYWORDS);
            let transform = read_transform(body, patch, factor, messages);
            if type_word == "cyclic" {
                PatchType::Cyclic {
                    neighbour_patch,
                    transform,
                }
            } else {
                PatchType::CyclicSlip {
                    neighbour_patch,
                    transform,
                }
            }
        }
        "mapped" | "mappedWall" => {
            report_esi_mapping_keywords(body, patch, messages);
            let (neighbour_region, partner) = read_partner(body, patch, messages);
            let neighbour_patch = partner?;
            consumed.extend([
                "neighbourRegion",
                "sampleRegion",
                "neighbourPatch",
                "samplePatch",
            ]);
            consumed.extend(TRANSFORM_KEYWORDS);
            let coupling = MappedCoupling {
                neighbour_region,
                neighbour_patch,
                transform: read_transform(body, patch, factor, messages),
            };
            if type_word == "mapped" {
                PatchType::Mapped(coupling)
            } else {
                PatchType::MappedWall(coupling)
            }
        }
        "mappedInternal" => {
            report_esi_mapping_keywords(body, patch, messages);
            let mode = word(body, "offsetMode");
            let distance = length_scalar(body, "distance", factor);
            let offset = length_vector(body, "offset", factor);
            let offset = match (mode, distance, offset) {
                (Some("normal") | None, Some(distance), None)
                | (Some("normal"), Some(distance), _) => MappedOffset::Normal { distance },
                (Some("direction") | None, None, Some(offset))
                | (Some("direction"), _, Some(offset)) => MappedOffset::Direction { offset },
                _ => {
                    messages.push((
                        Severity::Error,
                        format!(
                            "Patch `{patch}` (mappedInternal) needs either `distance` or `offset` (or `offsetMode` to say which); it is kept as written."
                        ),
                    ));
                    return None;
                }
            };
            let (neighbour_region, _) = read_partner(body, patch, messages);
            consumed.extend([
                "neighbourRegion",
                "sampleRegion",
                "offsetMode",
                "distance",
                "offset",
            ]);
            PatchType::MappedInternal {
                neighbour_region,
                offset,
            }
        }
        "mappedExtrudedWall" => {
            let (neighbour_region, partner) = read_partner(body, patch, messages);
            let neighbour_patch = partner?;
            let is_extruded_region = match word(body, "isExtrudedRegion") {
                Some("yes" | "true" | "on" | "y" | "t") => true,
                Some("no" | "false" | "off" | "n" | "f") => false,
                _ => {
                    messages.push((
                        Severity::Error,
                        format!(
                            "Patch `{patch}` (mappedExtrudedWall) needs `isExtrudedRegion yes` or `no`; it is kept as written."
                        ),
                    ));
                    return None;
                }
            };
            consumed.extend([
                "neighbourRegion",
                "sampleRegion",
                "neighbourPatch",
                "samplePatch",
                "isExtrudedRegion",
            ]);
            PatchType::MappedExtrudedWall {
                neighbour_region,
                neighbour_patch,
                is_extruded_region,
            }
        }
        other => {
            report_foreign_type(other, patch, messages);
            return None;
        }
    };
    Some(CoupledType {
        patch_type,
        consumed,
    })
}

/// Reports a type OpenFOAM 14 has not got, or one a utility creates; others pass silently.
pub(super) fn report_foreign_type(type_word: &str, patch: &str, messages: &mut TypeMessages) {
    if let Some((_, instead)) = TYPES_NOT_IN_OPENFOAM_14
        .iter()
        .find(|(name, _)| *name == type_word)
    {
        messages.push((
            Severity::Warning,
            format!(
                "Patch `{patch}` has type `{type_word}`, which OpenFOAM 14 (Foundation) does not have: {instead}. It is kept as written."
            ),
        ));
    }
    if let Some((_, utility)) = TYPES_MADE_BY_UTILITIES
        .iter()
        .find(|(name, _)| *name == type_word)
    {
        messages.push((
            Severity::Warning,
            format!(
                "Patch `{patch}` has type `{type_word}`, which {utility} creates after blockMesh; blockMesh cannot build it from a blockMeshDict. It is kept as written."
            ),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(text: &str) -> Dict {
        foam_dict::parse(text).expect("parses").dict
    }

    fn read(type_word: &str, text: &str, factor: f64) -> (Option<PatchType>, TypeMessages) {
        let mut messages = Vec::new();
        let read = read_coupled_type(type_word, &body(text), "p", factor, &mut messages);
        (read.map(|r| r.patch_type), messages)
    }

    #[test]
    fn a_rotational_cyclic_scales_its_centre_and_keeps_the_axis() {
        let (patch_type, messages) = read(
            "cyclic",
            "neighbourPatch q; transformType rotational; rotationAxis (0 0 2); rotationCentre (0 1 0); rotationAngle 90;",
            0.1,
        );
        assert!(messages.is_empty(), "{messages:?}");
        assert_eq!(
            patch_type,
            Some(PatchType::Cyclic {
                neighbour_patch: "q".into(),
                transform: CoupleTransform::Rotational {
                    axis: DVec3::new(0.0, 0.0, 2.0),
                    centre: DVec3::new(0.0, 0.1, 0.0),
                    angle_degrees: Some(90.0),
                },
            })
        );
    }

    #[test]
    fn older_keywords_are_read_and_reported_and_esi_words_are_flagged() {
        let (patch_type, messages) = read(
            "cyclicSlip",
            "neighbourPatch q; transform translational; separationVector (1 0 0) [mm];",
            1.0,
        );
        assert_eq!(
            patch_type,
            Some(PatchType::CyclicSlip {
                neighbour_patch: "q".into(),
                transform: CoupleTransform::Translational {
                    separation: Some(DVec3::new(0.001, 0.0, 0.0)),
                },
            })
        );
        assert_eq!(messages.len(), 2, "{messages:?}");
        assert!(messages.iter().all(|(s, _)| *s == Severity::Note));

        let (patch_type, messages) = read("cyclic", "neighbourPatch q; transform noOrdering;", 1.0);
        assert!(matches!(
            patch_type,
            Some(PatchType::Cyclic {
                transform: CoupleTransform::Automatic,
                ..
            })
        ));
        assert!(
            messages
                .iter()
                .any(|(s, m)| *s == Severity::Warning && m.contains("ESI"))
        );
    }

    #[test]
    fn mapped_types_read_their_partner_offset_and_extrusion_side() {
        let (patch_type, _) = read(
            "mappedWall",
            "neighbourRegion heatsink; neighbourPatch topSurface;",
            1.0,
        );
        assert_eq!(
            patch_type,
            Some(PatchType::MappedWall(MappedCoupling {
                neighbour_region: Some("heatsink".into()),
                neighbour_patch: "topSurface".into(),
                transform: CoupleTransform::Automatic,
            }))
        );
        let (patch_type, _) = read("mappedInternal", "offset (49.5 0 0);", 0.001);
        let Some(PatchType::MappedInternal {
            offset: MappedOffset::Direction { offset },
            neighbour_region: None,
        }) = patch_type
        else {
            panic!("{patch_type:?}");
        };
        assert!((offset.x - 0.0495).abs() < 1e-15);
        let (patch_type, _) = read("mappedInternal", "distance -2;", 1.0);
        assert_eq!(
            patch_type,
            Some(PatchType::MappedInternal {
                neighbour_region: None,
                offset: MappedOffset::Normal { distance: -2.0 },
            })
        );
        let (patch_type, _) = read(
            "mappedExtrudedWall",
            "neighbourRegion film; neighbourPatch surface; isExtrudedRegion no;",
            1.0,
        );
        assert!(matches!(
            patch_type,
            Some(PatchType::MappedExtrudedWall {
                is_extruded_region: false,
                ..
            })
        ));
    }

    #[test]
    fn a_partner_given_by_couple_group_and_esi_types_stay_as_written() {
        let (patch_type, messages) = read("mapped", "coupleGroup baffles;", 1.0);
        assert!(patch_type.is_none() && messages.is_empty());
        for (esi, needle) in [
            ("cyclicAMI", "createNonConformalCouples"),
            ("mappedPatch", "mappedInternal"),
            ("nonConformalCyclic", "after blockMesh"),
        ] {
            let (patch_type, messages) = read(esi, "", 1.0);
            assert!(patch_type.is_none());
            assert!(messages[0].1.contains(needle), "{messages:?}");
        }
    }
}
