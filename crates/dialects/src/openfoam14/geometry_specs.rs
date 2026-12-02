//! What an entry of the `geometry` dictionary asks for, by OpenFOAM 14's keywords.
//!
//! Checked against the OpenFOAM 14 sources (`src/meshTools/searchableSurfaces`,
//! `primitiveShapes/plane/plane.C`, `boundBoxI.H`) and the blockMesh tutorials (`sphere`,
//! `pipe`, `sweep`):
//!
//! | `type` (older name still accepted)   | keywords                                         |
//! |---|---|
//! | `box` (`searchableBox`)              | `min` and `max`, or `box ((min) (max))`          |
//! | `sphere` (`searchableSphere`)        | `centre`, `radius`                               |
//! | `cylinder` (`searchableCylinder`)    | `point1`, `point2`, `radius`                     |
//! | `plane` (`searchablePlane`)          | `point` (`basePoint`) and `normal` (`normalVector`); or `point1`, `point2`, `point3`; or `a`, `b`, `c`, `d`; `planeType` optional |
//! | `triSurface` (`triSurfaceMesh`)      | `file` (else the entry's name), `scale` or `units` |
//!
//! This reading is for showing the geometry only. It changes nothing in the model: entries
//! are still written back as they were read.

use geometry::{GeometryEntry, GeometryShape, SpecProblem, Surface, SurfaceSpec};
use glam::DVec3;

use super::format::metres_per_unit;
use text_src::{Message, report};

/// The type words of OpenFOAM 14 that are shown, each with the older name it still accepts.
pub const SHOWN_GEOMETRY_TYPES: [(&str, &str); 5] = [
    ("box", "searchableBox"),
    ("sphere", "searchableSphere"),
    ("cylinder", "searchableCylinder"),
    ("plane", "searchablePlane"),
    ("triSurface", "triSurfaceMesh"),
];

/// What `entry` asks for: a shape in metres, or the file to read with its scale.
///
/// # Errors
/// [`SpecProblem::TypeNotShown`] for a type that is kept as written only (`plate`,
/// `extrudedCircle`, ...), [`SpecProblem::Invalid`] for a shown type whose values are
/// missing or wrong.
pub fn surface_spec(entry: &GeometryEntry) -> Result<SurfaceSpec, SpecProblem> {
    let invalid = SpecProblem::Invalid;
    match &entry.shape {
        GeometryShape::Box { min, max } => Surface::new_box(*min, *max)
            .map(SurfaceSpec::Shape)
            .map_err(invalid),
        GeometryShape::Sphere { centre, radius } => Surface::new_sphere(*centre, *radius)
            .map(SurfaceSpec::Shape)
            .map_err(invalid),
        GeometryShape::Cylinder {
            point1,
            point2,
            radius,
        } => Surface::new_cylinder(*point1, *point2, *radius)
            .map(SurfaceSpec::Shape)
            .map_err(invalid),
        GeometryShape::External {
            type_name,
            entries,
            sub_dicts,
            authored_scale,
        } => {
            let Some((type_word, _)) = SHOWN_GEOMETRY_TYPES
                .iter()
                .find(|(current, older)| type_name == current || type_name == older)
            else {
                return Err(SpecProblem::TypeNotShown(type_name.clone()));
            };
            let values = WrittenValues {
                entries,
                sub_dicts,
                metres_per_unit: *authored_scale,
            };
            match *type_word {
                "box" => values.box_shape().map(SurfaceSpec::Shape),
                "sphere" => Surface::new_sphere(values.point("centre")?, values.length("radius")?)
                    .map(SurfaceSpec::Shape)
                    .map_err(invalid),
                "cylinder" => Surface::new_cylinder(
                    values.point("point1")?,
                    values.point("point2")?,
                    values.length("radius")?,
                )
                .map(SurfaceSpec::Shape)
                .map_err(invalid),
                "plane" => values.plane().map(SurfaceSpec::Shape),
                _ => values.surface_file(&entry.name),
            }
        }
    }
}

/// The written value of `keyword` among `pairs`, trimmed.
fn value_in<'a>(pairs: &'a [(String, String)], keyword: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(key, _)| key == keyword)
        .map(|(_, value)| value.trim())
}

/// The `key value;` pairs of an entry kept as written, in dictionary units.
struct WrittenValues<'a> {
    entries: &'a [(String, String)],
    /// The sub-dictionaries, with their pairs.
    sub_dicts: &'a [(String, Vec<(String, String)>)],
    /// Metres per dictionary unit when the entry was read.
    metres_per_unit: f64,
}

impl WrittenValues<'_> {
    /// The written value of `keyword`, if the entry has it: among its own pairs, else in the
    /// sub-dictionary its `planeType` names (`pointAndNormal` → `pointAndNormalDict`), which
    /// is where OpenFOAM 14's plane looks too (`optionalSubDict`).
    fn find(&self, keyword: &str) -> Option<&str> {
        value_in(self.entries, keyword).or_else(|| {
            let sub_dict = format!("{}Dict", value_in(self.entries, "planeType")?);
            let (_, pairs) = self.sub_dicts.iter().find(|(name, _)| *name == sub_dict)?;
            value_in(pairs, keyword)
        })
    }

    /// The written value of `keyword`, or the problem that it is missing.
    fn required(&self, keyword: &str) -> Result<&str, SpecProblem> {
        self.find(keyword).ok_or_else(|| {
            SpecProblem::Invalid(
                Message::new(report::geometry::KEYWORD_MISSING).with("keyword", keyword),
            )
        })
    }

    /// A plain number.
    fn number(&self, keyword: &str) -> Result<f64, SpecProblem> {
        let written = self.required(keyword)?;
        written
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(|| {
                SpecProblem::Invalid(
                    Message::new(report::geometry::KEYWORD_NOT_NUMBER)
                        .with("keyword", keyword)
                        .with("written", written),
                )
            })
    }

    /// A length, in metres.
    fn length(&self, keyword: &str) -> Result<f64, SpecProblem> {
        Ok(self.number(keyword)? * self.metres_per_unit)
    }

    /// Three numbers in brackets, as written.
    fn vector(&self, keyword: &str) -> Result<DVec3, SpecProblem> {
        let written = self.required(keyword)?;
        vector_of(written).ok_or_else(|| {
            SpecProblem::Invalid(
                Message::new(report::geometry::KEYWORD_NOT_VECTOR)
                    .with("keyword", keyword)
                    .with("written", written),
            )
        })
    }

    /// A position, in metres.
    fn point(&self, keyword: &str) -> Result<DVec3, SpecProblem> {
        Ok(self.vector(keyword)? * self.metres_per_unit)
    }

    /// The first of `keywords` the entry has, for a keyword with an older spelling.
    fn first_of<'k>(&self, keywords: [&'k str; 2]) -> &'k str {
        if self.find(keywords[0]).is_none() && self.find(keywords[1]).is_some() {
            keywords[1]
        } else {
            keywords[0]
        }
    }

    /// A box from `min` and `max`, or from `box ((min) (max))`; OpenFOAM 14 takes exactly
    /// one of the two forms.
    fn box_shape(&self) -> Result<Surface, SpecProblem> {
        let has_min_max = self.find("min").is_some() && self.find("max").is_some();
        let (min, max) = match (self.find("box"), has_min_max) {
            (Some(written), false) => {
                let inner = written
                    .strip_prefix('(')
                    .and_then(|rest| rest.strip_suffix(')'))
                    .unwrap_or_default();
                let split = inner.find(')').map(|at| inner.split_at(at + 1));
                let corners = split.and_then(|(min, max)| Some((vector_of(min)?, vector_of(max)?)));
                let Some((min, max)) = corners else {
                    return Err(SpecProblem::Invalid(
                        Message::new(report::geometry::BOX_NOT_TWO_POINTS).with("written", written),
                    ));
                };
                (min * self.metres_per_unit, max * self.metres_per_unit)
            }
            (None, true) => (self.point("min")?, self.point("max")?),
            (Some(_), true) => {
                return Err(SpecProblem::Invalid(Message::new(
                    report::geometry::BOX_AND_MIN_MAX,
                )));
            }
            (None, false) => {
                return Err(SpecProblem::Invalid(Message::new(
                    report::geometry::BOX_MISSING,
                )));
            }
        };
        Surface::new_box(min, max).map_err(SpecProblem::Invalid)
    }

    /// A plane in one of OpenFOAM 14's three forms. Without `planeType` the keywords present
    /// must belong to exactly one form, as in `Foam::plane::plane(const dictionary&)`.
    fn plane(&self) -> Result<Surface, SpecProblem> {
        let has_any = |keywords: &[&str]| keywords.iter().any(|k| self.find(k).is_some());
        let has_equation = has_any(&["a", "b", "c", "d"]);
        let has_points = has_any(&["point1", "point2", "point3"]);
        let has_point_and_normal = has_any(&["point", "basePoint", "normal", "normalVector"]);
        let form = match self.find("planeType") {
            Some(form @ ("planeEquation" | "embeddedPoints" | "pointAndNormal")) => {
                let is_here = match form {
                    "planeEquation" => has_equation,
                    "embeddedPoints" => has_points,
                    _ => has_point_and_normal,
                };
                if !is_here {
                    return Err(SpecProblem::Invalid(
                        Message::new(report::geometry::PLANE_VALUES_MISSING).with("form", form),
                    ));
                }
                form
            }
            Some(other) => {
                return Err(SpecProblem::Invalid(
                    Message::new(report::geometry::PLANE_TYPE_UNKNOWN).with("other", other),
                ));
            }
            None => match (has_equation, has_points, has_point_and_normal) {
                (true, false, false) => "planeEquation",
                (false, true, false) => "embeddedPoints",
                (false, false, true) => "pointAndNormal",
                _ => {
                    return Err(SpecProblem::Invalid(Message::new(
                        report::geometry::PLANE_FORM_UNCLEAR,
                    )));
                }
            },
        };
        let (point, normal) = match form {
            "planeEquation" => {
                let normal = DVec3::new(self.number("a")?, self.number("b")?, self.number("c")?);
                let offset = self.length("d")?;
                let point = -offset * normal / normal.length_squared().max(f64::MIN_POSITIVE);
                (point, normal)
            }
            "embeddedPoints" => {
                let (p1, p2, p3) = (
                    self.point("point1")?,
                    self.point("point2")?,
                    self.point("point3")?,
                );
                ((p1 + p2 + p3) / 3.0, (p2 - p1).cross(p3 - p2))
            }
            _ => (
                self.point(self.first_of(["point", "basePoint"]))?,
                self.vector(self.first_of(["normal", "normalVector"]))?,
            ),
        };
        Surface::new_plane(point, normal).map_err(SpecProblem::Invalid)
    }

    /// The file of a `triSurface` entry and the scale of its coordinates: `file`, else the
    /// entry's own name; `scale` or `units` (OpenFOAM 14 stops if both are there).
    fn surface_file(&self, entry_name: &str) -> Result<SurfaceSpec, SpecProblem> {
        let file_name = match self.find("file") {
            Some(written) => written.trim_matches('"').to_string(),
            None => entry_name.to_string(),
        };
        if file_name.is_empty() {
            return Err(SpecProblem::Invalid(Message::new(
                report::geometry::FILE_EMPTY,
            )));
        }
        let own_scale = match (self.find("scale"), self.find("units")) {
            (Some(_), Some(_)) => {
                return Err(SpecProblem::Invalid(Message::new(
                    report::geometry::SCALE_AND_UNITS,
                )));
            }
            (Some(_), None) => self.number("scale")?,
            (None, Some(written)) => {
                let unit = written.trim_start_matches('[').trim_end_matches(']').trim();
                metres_per_unit(unit).ok_or_else(|| {
                    SpecProblem::Invalid(
                        Message::new(report::geometry::UNITS_UNKNOWN).with("written", written),
                    )
                })?
            }
            (None, None) => 1.0,
        };
        if own_scale <= 0.0 {
            return Err(SpecProblem::Invalid(
                Message::new(report::geometry::SCALE_NOT_POSITIVE).with("scale", own_scale),
            ));
        }
        Ok(SurfaceSpec::File {
            file_name,
            metres_per_file_unit: own_scale * self.metres_per_unit,
        })
    }
}

/// Three finite numbers written as `(x y z)`.
fn vector_of(written: &str) -> Option<DVec3> {
    let inner = written.trim().strip_prefix('(')?.strip_suffix(')')?;
    let mut numbers = inner.split_ascii_whitespace().map(str::parse::<f64>);
    let vector = DVec3::new(
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
    );
    (numbers.next().is_none() && vector.is_finite()).then_some(vector)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An entry kept as written, read under `scale 0.001` (millimetres).
    fn written(type_name: &str, pairs: &[(&str, &str)]) -> GeometryEntry {
        GeometryEntry {
            name: "part".to_string(),
            shape: GeometryShape::External {
                type_name: type_name.to_string(),
                entries: pairs
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                authored_scale: 0.001,
                sub_dicts: Vec::new(),
            },
        }
    }

    fn shape_of(type_name: &str, pairs: &[(&str, &str)]) -> Surface {
        match surface_spec(&written(type_name, pairs)) {
            Ok(SurfaceSpec::Shape(surface)) => surface,
            other => panic!("expected a shape, got {other:?}"),
        }
    }

    fn problem_of(type_name: &str, pairs: &[(&str, &str)]) -> String {
        match surface_spec(&written(type_name, pairs)) {
            Err(SpecProblem::Invalid(message)) => message.to_string(),
            other => panic!("expected a problem, got {other:?}"),
        }
    }

    #[test]
    fn the_shapes_the_model_holds_as_numbers_are_taken_as_they_are() {
        let entry = GeometryEntry {
            name: "ball".to_string(),
            shape: GeometryShape::Sphere {
                centre: DVec3::X,
                radius: 2.0,
            },
        };
        assert_eq!(
            surface_spec(&entry),
            Ok(SurfaceSpec::Shape(Surface::Sphere {
                centre: DVec3::X,
                radius: 2.0
            }))
        );
    }

    #[test]
    fn the_older_type_names_are_read_in_metres() {
        assert_eq!(
            shape_of(
                "searchableBox",
                &[("min", "(0 0 0)"), ("max", "(1000 2000 3000)")]
            ),
            Surface::Box {
                min: DVec3::ZERO,
                max: DVec3::new(1.0, 2.0, 3.0)
            }
        );
        assert_eq!(
            shape_of(
                "searchableSphere",
                &[("centre", "(1000 0 0)"), ("radius", "500")]
            ),
            Surface::Sphere {
                centre: DVec3::X,
                radius: 0.5
            }
        );
        assert_eq!(
            shape_of("box", &[("box", "((0 0 0) (1000 1000 1000))")]),
            Surface::Box {
                min: DVec3::ZERO,
                max: DVec3::ONE
            }
        );
    }

    #[test]
    fn a_box_needs_exactly_one_of_its_two_forms() {
        assert!(
            problem_of(
                "box",
                &[
                    ("box", "((0 0 0) (1 1 1))"),
                    ("min", "(0 0 0)"),
                    ("max", "(1 1 1)")
                ]
            )
            .contains("both `box` and `min`/`max`")
        );
        assert!(problem_of("box", &[("min", "(0 0 0)")]).contains("neither `box` nor"));
        assert!(problem_of("box", &[("box", "(0 0 0)")]).contains("not two points"));
    }

    #[test]
    fn a_plane_is_read_in_each_of_its_three_forms() {
        let through_x = Surface::Plane {
            point: DVec3::new(0.002, 0.0, 0.0),
            normal: DVec3::X,
        };
        assert_eq!(
            shape_of("plane", &[("point", "(2 0 0)"), ("normal", "(4 0 0)")]),
            through_x
        );
        assert_eq!(
            shape_of(
                "searchablePlane",
                &[
                    ("planeType", "pointAndNormal"),
                    ("basePoint", "(2 0 0)"),
                    ("normalVector", "(1 0 0)")
                ]
            ),
            through_x
        );
        assert_eq!(
            shape_of("plane", &[("a", "2"), ("b", "0"), ("c", "0"), ("d", "-4")]),
            through_x,
            "2x - 4 = 0 in millimetres"
        );
        let Surface::Plane { point, normal } = shape_of(
            "plane",
            &[
                ("point1", "(2 0 0)"),
                ("point2", "(2 1 0)"),
                ("point3", "(2 0 1)"),
            ],
        ) else {
            panic!("not a plane");
        };
        assert!((point.x - 0.002).abs() < 1e-15);
        assert_eq!(normal, DVec3::X);
    }

    #[test]
    fn a_plane_with_mixed_or_missing_keywords_says_what_it_needs() {
        assert!(
            problem_of("plane", &[("point", "(0 0 0)"), ("a", "1")])
                .starts_with("it needs `planeType`")
        );
        assert!(
            problem_of("plane", &[("planeType", "pointAndNormal")])
                .contains("`pointAndNormalDict` sub-dictionary")
        );
        assert!(problem_of("plane", &[("planeType", "tilted")]).contains("is not one of"));
        assert_eq!(
            problem_of("plane", &[("point", "(0 0 0)"), ("normal", "(0 0 0)")]),
            "its normal has zero length"
        );
        assert_eq!(
            problem_of("plane", &[("point", "(0 0 0)")]),
            "its `normal` is missing"
        );
    }

    #[test]
    fn a_surface_file_takes_its_name_and_scale_from_the_entry() {
        let file = |pairs: &[(&str, &str)]| surface_spec(&written("triSurface", pairs));
        assert_eq!(
            file(&[("file", "\"cone.obj\"")]),
            Ok(SurfaceSpec::File {
                file_name: "cone.obj".to_string(),
                metres_per_file_unit: 0.001
            })
        );
        assert_eq!(
            surface_spec(&written("triSurfaceMesh", &[("scale", "2")])),
            Ok(SurfaceSpec::File {
                file_name: "part".to_string(),
                metres_per_file_unit: 0.002
            }),
            "without `file` the entry's name is the file; the entry's scale multiplies"
        );
        let Ok(SurfaceSpec::File {
            metres_per_file_unit,
            ..
        }) = file(&[("file", "\"wing.stl\""), ("units", "[in]")])
        else {
            panic!("not a file");
        };
        assert!((metres_per_file_unit - 0.0254e-3).abs() < 1e-18);
        assert!(
            problem_of("triSurface", &[("scale", "2"), ("units", "[mm]")])
                .contains("both `scale` and `units`")
        );
        assert!(problem_of("triSurface", &[("units", "[furlong]")]).contains("known length"));
    }

    #[test]
    fn other_types_and_bad_values_are_told_apart() {
        assert_eq!(
            surface_spec(&written("extrudedCircle", &[("file", "\"curve2.vtk\"")])),
            Err(SpecProblem::TypeNotShown("extrudedCircle".to_string()))
        );
        assert_eq!(
            problem_of("sphere", &[("centre", "(0 0 0)"), ("radius", "big")]),
            "its `radius` `big` is not a number"
        );
        assert_eq!(
            problem_of("sphere", &[("centre", "(0 0)"), ("radius", "1")]),
            "its `centre` `(0 0)` is not three numbers in brackets"
        );
        assert_eq!(
            problem_of("cylinder", &[("point1", "(0 0 0)"), ("radius", "1")]),
            "its `point2` is missing"
        );
    }
}
