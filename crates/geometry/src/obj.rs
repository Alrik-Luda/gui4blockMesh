//! The Wavefront OBJ reader, reading what OpenFOAM 14's `triSurface::readOBJ` reads: `v`
//! points, `g` groups and `f` faces. A face with more than three corners is cut into a fan
//! of triangles around its first corner, as OpenFOAM cuts it. Everything else in the file
//! (normals, texture coordinates, materials, lines) is skipped.

use glam::DVec3;

use crate::surface_file::{SurfaceFile, SurfaceFileError, SurfaceFormat, parse_coordinate};
use crate::tri_surface::TriSurface;
use text_src::{Message, ReportId, report};

/// Reads the content of an OBJ file.
///
/// # Errors
/// [`SurfaceFileError::Malformed`] for a point without three finite coordinates, a face
/// corner that is not a point of the file, or a file without faces.
pub fn read_obj(bytes: &[u8]) -> Result<SurfaceFile, SurfaceFileError> {
    let malformed = |line: usize, message: Message<ReportId>| SurfaceFileError::Malformed {
        line: Some(line),
        message,
    };
    let mut points: Vec<DVec3> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let mut region_names: Vec<String> = Vec::new();
    let mut has_relative_corners = false;
    let mut has_lines = false;
    let mut farthest_corner: Option<(usize, usize)> = None;
    let mut n_lines = 0;
    for (index, raw) in bytes.split(|b| *b == b'\n').enumerate() {
        let line_number = index + 1;
        n_lines = line_number;
        let text = String::from_utf8_lossy(raw);
        let content = text.split('#').next().unwrap_or_default();
        let mut tokens = content.split_ascii_whitespace();
        match tokens.next() {
            Some("v") => {
                let mut coordinate = || match tokens.next() {
                    Some(token) => parse_coordinate(token, line_number),
                    None => Err(malformed(
                        line_number,
                        Message::new(report::geometry::OBJ_POINT_COORDINATES),
                    )),
                };
                points.push(DVec3::new(coordinate()?, coordinate()?, coordinate()?));
            }
            Some("g") => {
                let name = tokens.next().unwrap_or_default().to_string();
                if !region_names.contains(&name) {
                    region_names.push(name);
                }
            }
            Some("f") => {
                let mut corners: Vec<u32> = Vec::with_capacity(4);
                for token in tokens {
                    let label = token.split('/').next().unwrap_or_default();
                    let number: i64 = label.parse().map_err(|_| {
                        malformed(
                            line_number,
                            Message::new(report::geometry::OBJ_NOT_FACE_CORNER)
                                .with("token", token),
                        )
                    })?;
                    let corner = if number < 0 {
                        has_relative_corners = true;
                        points.len() as i64 + number
                    } else {
                        number - 1
                    };
                    let corner = usize::try_from(corner)
                        .ok()
                        .filter(|c| *c <= u32::MAX as usize)
                        .ok_or_else(|| {
                            malformed(
                                line_number,
                                Message::new(report::geometry::OBJ_NO_POINT).with("number", number),
                            )
                        })?;
                    if farthest_corner.is_none_or(|(_, farthest)| corner > farthest) {
                        farthest_corner = Some((line_number, corner));
                    }
                    corners.push(corner as u32);
                }
                for k in 1..corners.len().saturating_sub(1) {
                    triangles.push([corners[0], corners[k], corners[k + 1]]);
                }
            }
            Some("l") => has_lines = true,
            _ => {}
        }
    }
    if let Some((line, corner)) = farthest_corner.filter(|(_, c)| *c >= points.len()) {
        return Err(malformed(
            line,
            Message::new(report::geometry::OBJ_NO_POINT_OF)
                .with("corner", corner + 1)
                .with("n_points", points.len()),
        ));
    }
    if triangles.is_empty() {
        let message = Message::new(if has_lines {
            report::geometry::OBJ_ONLY_LINES
        } else {
            report::geometry::OBJ_NO_FACES
        });
        return Err(malformed(n_lines, message));
    }
    let mut notes = Vec::new();
    if has_relative_corners {
        notes.push(Message::new(report::geometry::OBJ_RELATIVE_CORNERS));
    }
    Ok(SurfaceFile {
        surface: TriSurface::new(points, triangles).unwrap_or_default(),
        format: SurfaceFormat::Obj,
        region_names,
        notes,
    })
}

/// A part of an OBJ file: its name, its points and its triangles.
pub type ObjPart<'a> = (String, &'a [DVec3], &'a [[u32; 3]]);

/// The OBJ text of `parts`, each a name (one word), its points and its triangles, with
/// `comments` at the top. Every part is a group, which OpenFOAM reads as a region.
pub fn obj_text(comments: &[String], parts: &[ObjPart<'_>]) -> String {
    use std::fmt::Write;
    let mut text = String::new();
    for comment in comments {
        let _ = writeln!(text, "# {}", comment.replace(['\n', '\r'], " "));
    }
    let mut n_before = 1;
    for (name, points, triangles) in parts {
        let _ = writeln!(text, "g {name}");
        for p in *points {
            let _ = writeln!(text, "v {} {} {}", p.x, p.y, p.z);
        }
        for t in *triangles {
            let [a, b, c] = t.map(|i| i as usize + n_before);
            let _ = writeln!(text, "f {a} {b} {c}");
        }
        n_before += points.len();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_groups_and_faces_are_read_and_the_rest_is_skipped() {
        let text = "# a square and a triangle\n\
                    mtllib scene.mtl\n\
                    v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0 1.0\nv 0 0 1\n\
                    vn 0 0 1\nvt 0.5 0.5\n\
                    g floor\nf 1/1/1 2/1/1 3/1/1 4/1/1\n\
                    g wall\nusemtl brick\nf 1//1 2//1 5//1  # trailing comment\n";
        let read = read_obj(text.as_bytes()).unwrap();
        assert_eq!(read.format, SurfaceFormat::Obj);
        assert_eq!(read.region_names, ["floor", "wall"]);
        assert_eq!(read.surface.points().len(), 5);
        assert_eq!(
            read.surface.triangles(),
            [[0, 1, 2], [0, 2, 3], [0, 1, 4]],
            "the square is a fan around its first corner"
        );
        assert!(read.notes.is_empty());
    }

    #[test]
    fn corners_counted_back_from_the_last_point_are_read_with_a_note() {
        let text = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3 -2 -1\n";
        let read = read_obj(text.as_bytes()).unwrap();
        assert_eq!(read.surface.triangles(), [[0, 1, 2]]);
        assert!(
            read.notes[0]
                .to_string()
                .contains("OpenFOAM 14 does not read")
        );
    }

    #[test]
    fn a_face_may_come_before_its_points_but_must_name_points_of_the_file() {
        let early = "f 1 2 3\nv 0 0 0\nv 1 0 0\nv 0 1 0\n";
        assert_eq!(read_obj(early.as_bytes()).unwrap().surface.n_triangles(), 1);
        let missing = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\nf 2 3 7\n";
        assert_eq!(
            read_obj(missing.as_bytes()).unwrap_err().to_string(),
            "line 5: there is no point 7: the file has 3"
        );
        let zero = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 0 1 2\n";
        assert_eq!(
            read_obj(zero.as_bytes()).unwrap_err().to_string(),
            "line 4: there is no point 0"
        );
    }

    #[test]
    fn a_curve_file_and_an_empty_file_say_what_is_missing() {
        let curve = "v 0 0 0\nv 1 0 0\nl 1 2\n";
        assert!(
            read_obj(curve.as_bytes())
                .unwrap_err()
                .to_string()
                .contains("a curve, not a surface")
        );
        assert!(
            read_obj(b"# nothing\n")
                .unwrap_err()
                .to_string()
                .contains("no faces")
        );
        let short = "v 0 0\n";
        assert!(
            read_obj(short.as_bytes())
                .unwrap_err()
                .to_string()
                .contains("three coordinates")
        );
    }

    #[test]
    fn what_is_written_is_read_back() {
        let points = [DVec3::ZERO, DVec3::X * 0.1, DVec3::Y / 3.0];
        let part = |name: &str| (name.to_string(), &points[..], &[[0, 1, 2]][..]);
        let text = obj_text(&["two\nlines".to_string()], &[part("a"), part("b")]);
        let read = read_obj(text.as_bytes()).expect("an OBJ file");
        assert_eq!(read.region_names, ["a", "b"]);
        assert_eq!(read.surface.triangles(), [[0, 1, 2], [3, 4, 5]]);
        assert_eq!(read.surface.points()[5], points[2], "to the last digit");
    }
}
