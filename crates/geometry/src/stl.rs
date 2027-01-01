//! The STL reader: ASCII and binary.
//!
//! OpenFOAM 14 (`triSurface::readSTL`) takes a file for ASCII when its first word starts
//! with `solid`, in any letter case, and for binary otherwise. This reader does the same,
//! except that a file starting with `solid` whose size is exactly that of a binary file with
//! the triangle count its header gives is read as binary, with a note that OpenFOAM would
//! not. Corners at the same position become one point, as OpenFOAM stitches them.

use glam::DVec3;

use crate::surface_file::{SurfaceFile, SurfaceFileError, SurfaceFormat, parse_coordinate};
use crate::tri_surface::{PointMerger, TriSurface};
use text_src::{Message, ReportId, report};

/// Bytes of the comment at the start of a binary STL.
const BINARY_HEADER_BYTES: usize = 80;
/// Bytes of one binary triangle: a normal and three corners of three 32-bit floats each, and
/// a 16-bit attribute.
const BINARY_TRIANGLE_BYTES: usize = 50;
/// Bytes before the first binary triangle: the header and the 32-bit triangle count.
const BINARY_PREFIX_BYTES: usize = BINARY_HEADER_BYTES + 4;

/// Reads the content of an STL file in either encoding.
///
/// # Errors
/// [`SurfaceFileError::Malformed`] if the content is cut short, has a facet without three
/// vertices, a coordinate that is not a finite number, or no triangle at all.
pub fn read_stl(bytes: &[u8]) -> Result<SurfaceFile, SurfaceFileError> {
    let starts_with_solid = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .and_then(|start| bytes.get(start..start + 5))
        .is_some_and(|word| word.eq_ignore_ascii_case(b"solid"));
    if !starts_with_solid {
        return read_binary(bytes, Vec::new());
    }
    if binary_triangle_count(bytes)
        .is_some_and(|n| bytes.len() == BINARY_PREFIX_BYTES + n * BINARY_TRIANGLE_BYTES)
    {
        let note = Message::new(report::geometry::STL_BINARY_SOLID_HEADER);
        return read_binary(bytes, vec![note]);
    }
    read_ascii(bytes)
}

/// The triangle count a binary STL's prefix gives, if the content is long enough to have
/// one.
fn binary_triangle_count(bytes: &[u8]) -> Option<usize> {
    let count = bytes.get(BINARY_HEADER_BYTES..BINARY_PREFIX_BYTES)?;
    Some(u32::from_le_bytes([count[0], count[1], count[2], count[3]]) as usize)
}

/// Reads binary STL content.
fn read_binary(
    bytes: &[u8],
    mut notes: Vec<Message<ReportId>>,
) -> Result<SurfaceFile, SurfaceFileError> {
    let malformed = |message: Message<ReportId>| SurfaceFileError::Malformed {
        line: None,
        message,
    };
    let n_triangles = binary_triangle_count(bytes).ok_or_else(|| {
        malformed(
            Message::new(report::geometry::STL_TOO_SHORT)
                .with("n_prefix_bytes", BINARY_PREFIX_BYTES)
                .with("n_bytes", bytes.len()),
        )
    })?;
    let body = &bytes[BINARY_PREFIX_BYTES..];
    let n_held = body.len() / BINARY_TRIANGLE_BYTES;
    if n_held < n_triangles {
        return Err(malformed(
            Message::new(report::geometry::STL_COUNT_MISMATCH)
                .with("n_triangles", n_triangles)
                .with("n_held", n_held),
        ));
    }
    if n_triangles == 0 {
        return Err(malformed(Message::new(report::geometry::STL_NO_TRIANGLES)));
    }
    let n_extra = body.len() - n_triangles * BINARY_TRIANGLE_BYTES;
    if n_extra > 0 {
        notes.push(
            Message::new(report::geometry::STL_EXTRA_BYTES)
                .with("n_extra", n_extra)
                .with("n_triangles", n_triangles),
        );
    }
    let mut merger = PointMerger::with_capacity(n_triangles * 3);
    let mut triangles = Vec::with_capacity(n_triangles);
    for (index, record) in body
        .chunks_exact(BINARY_TRIANGLE_BYTES)
        .take(n_triangles)
        .enumerate()
    {
        let mut corners = [0u32; 3];
        for (corner, slot) in corners.iter_mut().enumerate() {
            let at = 12 + corner * 12;
            let coordinate = |axis: usize| {
                let b = &record[at + axis * 4..at + axis * 4 + 4];
                f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            };
            let point = DVec3::new(coordinate(0), coordinate(1), coordinate(2));
            if !point.is_finite() {
                return Err(malformed(
                    Message::new(report::geometry::STL_CORNER_NOT_FINITE)
                        .with("triangle", index + 1),
                ));
            }
            *slot = merger.index_of(point);
        }
        triangles.push(corners);
    }
    Ok(SurfaceFile {
        surface: surface_of(merger, triangles),
        format: SurfaceFormat::StlBinary,
        region_names: Vec::new(),
        notes,
    })
}

/// Reads ASCII STL content: `vertex x y z` lines, three to a facet; each `solid name` starts
/// a part. Keywords are read in any letter case, as OpenFOAM's reader does.
fn read_ascii(bytes: &[u8]) -> Result<SurfaceFile, SurfaceFileError> {
    let malformed = |line: usize, message: Message<ReportId>| SurfaceFileError::Malformed {
        line: Some(line),
        message,
    };
    let mut merger = PointMerger::with_capacity(bytes.len() / 60);
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let mut region_names = Vec::new();
    let mut facet: Vec<u32> = Vec::with_capacity(3);
    let mut n_lines = 0;
    for (index, raw) in bytes.split(|b| *b == b'\n').enumerate() {
        let line_number = index + 1;
        n_lines = line_number;
        let text = String::from_utf8_lossy(raw);
        let mut tokens = text.split_ascii_whitespace();
        let Some(keyword) = tokens.next() else {
            continue;
        };
        if keyword.eq_ignore_ascii_case("vertex") {
            let mut coordinate = || match tokens.next() {
                // OpenFOAM keeps the numbers of an ascii file in single precision too.
                Some(token) => parse_coordinate(token, line_number).map(|c| f64::from(c as f32)),
                None => Err(malformed(
                    line_number,
                    Message::new(report::geometry::STL_VERTEX_COORDINATES),
                )),
            };
            let point = DVec3::new(coordinate()?, coordinate()?, coordinate()?);
            if facet.len() == 3 {
                return Err(malformed(
                    line_number,
                    Message::new(report::geometry::STL_FACET_TOO_MANY),
                ));
            }
            facet.push(merger.index_of(point));
        } else if keyword.eq_ignore_ascii_case("endloop")
            || keyword.eq_ignore_ascii_case("endfacet")
        {
            match facet.len() {
                0 => {}
                3 => triangles.push([facet[0], facet[1], facet[2]]),
                n => {
                    return Err(malformed(
                        line_number,
                        Message::new(report::geometry::STL_FACET_VERTICES).with("n", n),
                    ));
                }
            }
            facet.clear();
        } else if keyword.eq_ignore_ascii_case("solid") {
            region_names.push(tokens.collect::<Vec<_>>().join(" "));
        }
    }
    if !facet.is_empty() {
        return Err(malformed(
            n_lines,
            Message::new(report::geometry::STL_ENDS_IN_FACET),
        ));
    }
    if triangles.is_empty() {
        return Err(malformed(
            n_lines,
            Message::new(report::geometry::STL_NO_FACETS),
        ));
    }
    Ok(SurfaceFile {
        surface: surface_of(merger, triangles),
        format: SurfaceFormat::StlAscii,
        region_names,
        notes: Vec::new(),
    })
}

/// The surface of stitched corners; every index comes from the merger, so it exists.
fn surface_of(merger: PointMerger, triangles: Vec<[u32; 3]>) -> TriSurface {
    TriSurface::new(merger.into_points(), triangles).unwrap_or_default()
}

/// Binary STL content of `triangles` (three corners each) under `header`, for tests and
/// generated fixtures.
pub fn binary_stl_bytes(header: &str, triangles: &[[DVec3; 3]]) -> Vec<u8> {
    let mut bytes = vec![0u8; BINARY_HEADER_BYTES];
    let n_header = header.len().min(BINARY_HEADER_BYTES);
    bytes[..n_header].copy_from_slice(&header.as_bytes()[..n_header]);
    bytes.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for [a, b, c] in triangles {
        let normal = (*b - *a).cross(*c - *a).normalize_or_zero();
        for vector in [normal, *a, *b, *c] {
            for value in vector.to_array() {
                bytes.extend_from_slice(&(value as f32).to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two triangles of the unit square in the plane z = 0.
    const SQUARE_ASCII: &str = "solid square\n\
        facet normal 0 0 1\n outer loop\n\
        vertex 0 0 0\n vertex 1 0 0\n vertex 1 1 0\n\
        endloop\n endfacet\n\
        FACET NORMAL 0 0 1\n OUTER LOOP\n\
        VERTEX 0 0 0\n VERTEX 1 1 0\n VERTEX 0 1.0e0 0\n\
        ENDLOOP\n ENDFACET\n\
        endsolid square\n";

    fn square_triangles() -> Vec<[DVec3; 3]> {
        let p = |x: f64, y: f64| DVec3::new(x, y, 0.0);
        vec![
            [p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0)],
            [p(0.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)],
        ]
    }

    #[test]
    fn an_ascii_stl_is_read_in_any_letter_case_with_shared_points() {
        let read = read_stl(SQUARE_ASCII.as_bytes()).unwrap();
        assert_eq!(read.format, SurfaceFormat::StlAscii);
        assert_eq!(read.region_names, ["square"]);
        assert_eq!(read.surface.n_triangles(), 2);
        assert_eq!(
            read.surface.points().len(),
            4,
            "six corners, four positions"
        );
        assert_eq!(read.surface.triangles()[1], [0, 2, 3]);
        assert!(read.notes.is_empty());
    }

    #[test]
    fn a_binary_stl_gives_the_same_surface_as_its_ascii_form() {
        let binary = read_stl(&binary_stl_bytes("made by a test", &square_triangles())).unwrap();
        let ascii = read_stl(SQUARE_ASCII.as_bytes()).unwrap();
        assert_eq!(binary.format, SurfaceFormat::StlBinary);
        assert_eq!(binary.surface, ascii.surface);
        assert!(binary.notes.is_empty());
    }

    #[test]
    fn several_solids_are_parts_of_one_surface() {
        let two = format!(
            "{SQUARE_ASCII}{}",
            SQUARE_ASCII.replace("square", "second part")
        );
        let read = read_stl(two.as_bytes()).unwrap();
        assert_eq!(read.region_names, ["square", "second part"]);
        assert_eq!(read.surface.n_triangles(), 4);
        assert_eq!(read.surface.points().len(), 4);
    }

    #[test]
    fn a_binary_stl_whose_header_says_solid_is_read_with_a_note() {
        let bytes = binary_stl_bytes("solid exported by some CAD program", &square_triangles());
        let read = read_stl(&bytes).unwrap();
        assert_eq!(read.format, SurfaceFormat::StlBinary);
        assert_eq!(read.surface.n_triangles(), 2);
        assert!(
            read.notes[0]
                .to_string()
                .contains("OpenFOAM 14 takes such a file for ASCII")
        );
    }

    #[test]
    fn a_cut_short_binary_stl_says_how_many_triangles_are_missing() {
        let mut bytes = binary_stl_bytes("cut", &square_triangles());
        bytes.truncate(bytes.len() - 10);
        let error = read_stl(&bytes).unwrap_err();
        assert_eq!(
            error.to_string(),
            "the header gives 2 triangles, the file holds 1"
        );
        let tiny = read_stl(&[1, 2, 3]).unwrap_err();
        assert!(tiny.to_string().contains("the file has 3"));
    }

    #[test]
    fn bytes_after_the_last_binary_triangle_are_noted() {
        let mut bytes = binary_stl_bytes("padded", &square_triangles());
        bytes.extend_from_slice(&[0; 7]);
        let read = read_stl(&bytes).unwrap();
        assert_eq!(read.surface.n_triangles(), 2);
        assert!(
            read.notes[0]
                .to_string()
                .starts_with("7 bytes after the last")
        );
    }

    #[test]
    fn ascii_problems_name_their_line() {
        let two_vertices = "solid s\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\n\
                            vertex 1 0 0\nendloop\nendfacet\nendsolid\n";
        assert_eq!(
            read_stl(two_vertices.as_bytes()).unwrap_err().to_string(),
            "line 6: a facet has 2 vertices instead of three"
        );
        let bad_number = "solid s\nfacet normal 0 0 1\nouter loop\nvertex 0 zero 0\n";
        assert_eq!(
            read_stl(bad_number.as_bytes()).unwrap_err().to_string(),
            "line 4: `zero` is not a coordinate"
        );
        let short_vertex = "solid s\nvertex 0 0\n";
        assert!(
            read_stl(short_vertex.as_bytes())
                .unwrap_err()
                .to_string()
                .contains("three coordinates")
        );
        let empty = "solid nothing\nendsolid nothing\n";
        assert!(
            read_stl(empty.as_bytes())
                .unwrap_err()
                .to_string()
                .contains("no facets")
        );
    }

    #[test]
    fn a_coordinate_that_is_not_finite_is_refused() {
        let mut bytes = binary_stl_bytes("nan", &square_triangles());
        let first_corner = BINARY_PREFIX_BYTES + 12;
        bytes[first_corner..first_corner + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(
            read_stl(&bytes)
                .unwrap_err()
                .to_string()
                .contains("triangle 1 has a corner that is not a finite number")
        );
    }
}
