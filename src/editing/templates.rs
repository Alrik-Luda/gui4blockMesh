//! Templates: small valid examples of the kinds of geometry blockMesh
//! makes, as a reference to start from (Mesh > Templates…).
//!
//! Each template is written as an OpenFOAM 14 dictionary in metres around the origin from a
//! few sizes, read like any dictionary, and inserted into the open model moved to the point
//! the user picks ([`commands_to_insert`]): its points, edges with their curves, faces,
//! blocks and patches come along, a patch joining the open model's patch of the same name.
//! Where the template lands exactly on points already there it shares them, like a
//! replicated copy. The templates not built yet are listed by name ([`LATER_TEMPLATES`]).

use std::fmt::Write as _;

use glam::DVec3;
use mesh_model::{BlockMeshModel, ModelCommand, Patch};

use super::apply_to_scratch;
use super::replicate::{PointMapping, Replica, ReplicaSource, commands_to_copy_from};
use dialects::Dialect;
use text_src::{LabelId, Message, ReportId, labels, report};

/// The templates there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateKind {
    /// One block.
    Box,
    /// Three blocks in a row with an inlet and an outlet.
    Channel,
    /// A disc slab: a core block and four around it with arc edges.
    OGrid,
    /// A disc slab: four core blocks around the middle in a diamond and eight around them.
    OGridImproved,
    /// The standard O-grid run along its axis: inlet, outlet and wall.
    Pipe,
    /// A 5° slice of a cylinder about the x axis for axisymmetric flow, collapsed on the axis.
    Wedge,
}

/// The templates planned but not built yet, shown greyed with "Add later".
pub const LATER_TEMPLATES: [LabelId; 12] = [
    labels::templates::ANNULUS_PIPE_WITH_INNER_WALL,
    labels::templates::SPHERE_PROJECTED_ONTO_SPHERE,
    labels::templates::CYLINDER_IN_CHANNEL,
    labels::templates::BACKWARD_FACING_STEP,
    labels::templates::PIPE_BEND_ARC_EDGES,
    labels::templates::T_JUNCTION,
    labels::templates::AIRFOIL_C_GRID_PROJECTED,
    labels::templates::PLATE_WITH_HOLE,
    labels::templates::N_2D_CAVITY_EMPTY_PATCHES,
    labels::templates::NOZZLE_GRADED_THROAT,
    labels::templates::CURVED_DUCT_SPLINE_POLYLINE,
    labels::templates::CYCLIC_PERIODIC_CHANNEL,
];

/// The sizes a template is made from (metres; not every template uses every one).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TemplateSize {
    /// Length along x (box, channel, wedge) or z (pipe).
    pub length: f64,
    /// Height along y (box, channel).
    pub height: f64,
    /// Depth along z (box, channel, the O-grid slabs).
    pub depth: f64,
    /// Radius (O-grids, pipe, wedge).
    pub radius: f64,
    /// Cells per block direction.
    pub cells: u32,
}

impl Default for TemplateSize {
    fn default() -> Self {
        Self {
            length: 1.0,
            height: 0.2,
            depth: 0.2,
            radius: 0.1,
            cells: 10,
        }
    }
}

/// Which sizes a template uses, for the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsedSizes {
    /// [`TemplateSize::length`].
    pub length: bool,
    /// [`TemplateSize::height`].
    pub height: bool,
    /// [`TemplateSize::depth`].
    pub depth: bool,
    /// [`TemplateSize::radius`].
    pub radius: bool,
}

impl TemplateKind {
    /// Every template, in menu order.
    pub const ALL: [TemplateKind; 6] = [
        TemplateKind::Box,
        TemplateKind::Channel,
        TemplateKind::OGrid,
        TemplateKind::OGridImproved,
        TemplateKind::Pipe,
        TemplateKind::Wedge,
    ];

    /// Its name.
    pub fn label(self) -> &'static str {
        match self {
            TemplateKind::Box => text_src::label(labels::templates::BOX),
            TemplateKind::Channel => text_src::label(labels::templates::CHANNEL),
            TemplateKind::OGrid => text_src::label(labels::templates::O_GRID_1_4),
            TemplateKind::OGridImproved => text_src::label(labels::templates::O_GRID_IMPROVED_4_8),
            TemplateKind::Pipe => text_src::label(labels::templates::PIPE),
            TemplateKind::Wedge => text_src::label(labels::templates::AXISYMMETRIC_WEDGE),
        }
    }

    /// What it shows of blockMesh, in one line.
    pub fn description(self) -> &'static str {
        match self {
            TemplateKind::Box => text_src::label(labels::templates::ONE_BLOCK_INLET_OUTLET_AND),
            TemplateKind::Channel => {
                text_src::label(labels::templates::THREE_BLOCKS_IN_ROW_SHARING)
            }
            TemplateKind::OGrid => text_src::label(labels::templates::SQUARE_CORE_AND_FOUR_BLOCKS),
            TemplateKind::OGridImproved => {
                text_src::label(labels::templates::FOUR_CORE_BLOCKS_AROUND_MIDDLE)
            }
            TemplateKind::Pipe => text_src::label(labels::templates::STANDARD_O_GRID_RUN_ALONG),
            TemplateKind::Wedge => text_src::label(labels::templates::N_5_SLICE_ABOUT_X_AXIS),
        }
    }

    /// The sizes it uses.
    pub fn used_sizes(self) -> UsedSizes {
        let (length, height, depth, radius) = match self {
            TemplateKind::Box | TemplateKind::Channel => (true, true, true, false),
            TemplateKind::OGrid | TemplateKind::OGridImproved => (false, false, true, true),
            TemplateKind::Pipe | TemplateKind::Wedge => (true, false, false, true),
        };
        UsedSizes {
            length,
            height,
            depth,
            radius,
        }
    }

    /// Its dictionary (the body: `vertices`, `edges`, `blocks`, `boundary`), in metres
    /// around the origin.
    pub fn dictionary(self, size: &TemplateSize) -> String {
        let n = size.cells.max(1);
        match self {
            TemplateKind::Box => box_dictionary(size, n),
            TemplateKind::Channel => channel_dictionary(size, n),
            TemplateKind::OGrid => o_grid_dictionary(size.radius, size.depth, n, n.max(1), false),
            TemplateKind::OGridImproved => improved_o_grid_dictionary(size, n),
            TemplateKind::Pipe => o_grid_dictionary(size.radius, size.length, n, n * 4, true),
            TemplateKind::Wedge => wedge_dictionary(size, n),
        }
    }
}

/// A point as the dictionary writes it.
fn point(p: [f64; 3]) -> String {
    format!("({} {} {})", p[0], p[1], p[2])
}

/// The box: one block from the origin.
fn box_dictionary(size: &TemplateSize, n: u32) -> String {
    let (l, h, d) = (size.length, size.height, size.depth);
    format!(
        "vertices ((0 0 0) ({l} 0 0) ({l} {h} 0) (0 {h} 0) (0 0 {d}) ({l} 0 {d}) ({l} {h} {d}) \
         (0 {h} {d}));
blocks (hex (0 1 2 3 4 5 6 7) ({n} {n} {n}) simpleGrading (1 1 1));
boundary (
    inlet {{ type patch; faces ((0 4 7 3)); }}
    outlet {{ type patch; faces ((1 2 6 5)); }}
    walls {{ type wall; faces ((0 1 5 4) (3 7 6 2) (0 3 2 1) (4 5 6 7)); }}
);"
    )
}

/// The channel: three blocks along x.
fn channel_dictionary(size: &TemplateSize, n: u32) -> String {
    let (h, d) = (size.height, size.depth);
    let step = size.length / 3.0;
    let mut text = String::from("vertices (");
    for k in 0..4 {
        let x = step * f64::from(k);
        for (y, z) in [(0.0, 0.0), (h, 0.0), (0.0, d), (h, d)] {
            text.push_str(&point([x, y, z]));
            text.push(' ');
        }
    }
    text.push_str(");\nblocks (");
    // Points of slice k: 4k (y0 z0), 4k+1 (y1 z0), 4k+2 (y0 z1), 4k+3 (y1 z1).
    for k in 0..3 {
        let (a, b) = (4 * k, 4 * (k + 1));
        let _ = write!(
            text,
            "hex ({a} {b} {} {} {} {} {} {}) ({n} {n} {n}) simpleGrading (1 1 1) ",
            b + 1,
            a + 1,
            a + 2,
            b + 2,
            b + 3,
            a + 3
        );
    }
    text.push_str(");\nboundary (\n    inlet { type patch; faces ((0 2 3 1)); }\n");
    text.push_str(
        "    outlet { type patch; faces ((12 13 15 14)); }\n    walls { type wall; faces (",
    );
    for k in 0..3 {
        let (a, b) = (4 * k, 4 * (k + 1));
        let _ = write!(text, "({a} {b} {} {}) ", b + 2, a + 2);
        let _ = write!(text, "({} {} {} {}) ", a + 1, a + 3, b + 3, b + 1);
    }
    text.push_str("); }\n    sides { type patch; faces (");
    for k in 0..3 {
        let (a, b) = (4 * k, 4 * (k + 1));
        let _ = write!(text, "({a} {} {} {b}) ", a + 1, b + 1);
        let _ = write!(text, "({} {} {} {}) ", a + 2, b + 2, b + 3, a + 3);
    }
    text.push_str("); }\n);");
    text
}

/// The standard O-grid as a slab of `depth` along z with `n_depth` cells: a square core of
/// half side 0.4 R and four blocks reaching the circle with arc edges. `is_pipe` names the
/// ends inlet and outlet (else both `ends`) and the circle `wall`.
fn o_grid_dictionary(radius: f64, depth: f64, n: u32, n_depth: u32, is_pipe: bool) -> String {
    let s = 0.4 * radius;
    let c = radius * std::f64::consts::FRAC_1_SQRT_2;
    // Ring points in turn: core corner k, circle point k (k = 0..4, counter-clockwise from
    // the lower right).
    let core = [[s, -s], [s, s], [-s, s], [-s, -s]];
    let circle = [[c, -c], [c, c], [-c, c], [-c, -c]];
    let mut text = String::from("vertices (");
    for z in [0.0, depth] {
        for [x, y] in core.iter().chain(&circle) {
            text.push_str(&point([*x, *y, z]));
            text.push(' ');
        }
    }
    // Index of core corner k at level j: 8j + k; circle point k: 8j + 4 + k.
    let core_at = |j: usize, k: usize| 8 * j + (k % 4);
    let ring_at = |j: usize, k: usize| 8 * j + 4 + (k % 4);
    text.push_str(");\nedges (");
    let mids = [[radius, 0.0], [0.0, radius], [-radius, 0.0], [0.0, -radius]];
    for j in 0..2 {
        let z = if j == 0 { 0.0 } else { depth };
        for (k, [x, y]) in mids.iter().enumerate() {
            let _ = write!(
                text,
                "arc {} {} {} ",
                ring_at(j, k),
                ring_at(j, k + 1),
                point([*x, *y, z])
            );
        }
    }
    text.push_str(");\nblocks (");
    let _ = write!(
        text,
        "hex ({} {} {} {} {} {} {} {}) ({n} {n} {n_depth}) simpleGrading (1 1 1) ",
        core_at(0, 3),
        core_at(0, 0),
        core_at(0, 1),
        core_at(0, 2),
        core_at(1, 3),
        core_at(1, 0),
        core_at(1, 1),
        core_at(1, 2)
    );
    for k in 0..4 {
        let _ = write!(
            text,
            "hex ({} {} {} {} {} {} {} {}) ({n} {n} {n_depth}) simpleGrading (1 1 1) ",
            core_at(0, k),
            ring_at(0, k),
            ring_at(0, k + 1),
            core_at(0, k + 1),
            core_at(1, k),
            ring_at(1, k),
            ring_at(1, k + 1),
            core_at(1, k + 1)
        );
    }
    text.push_str(");\nboundary (\n");
    let end_faces = |j: usize| {
        let mut faces = format!(
            "({} {} {} {}) ",
            core_at(j, 0),
            core_at(j, 1),
            core_at(j, 2),
            core_at(j, 3)
        );
        for k in 0..4 {
            let _ = write!(
                faces,
                "({} {} {} {}) ",
                core_at(j, k),
                ring_at(j, k),
                ring_at(j, k + 1),
                core_at(j, k + 1)
            );
        }
        faces
    };
    let mut wall = String::new();
    for k in 0..4 {
        let _ = write!(
            wall,
            "({} {} {} {}) ",
            ring_at(0, k),
            ring_at(0, k + 1),
            ring_at(1, k + 1),
            ring_at(1, k)
        );
    }
    let wall_name = if is_pipe { "wall" } else { "walls" };
    if is_pipe {
        let _ = write!(
            text,
            "    inlet {{ type patch; faces ({}); }}\n    outlet {{ type patch; faces ({}); }}\n",
            end_faces(0),
            end_faces(1)
        );
    } else {
        let _ = writeln!(
            text,
            "    ends {{ type patch; faces ({}{}); }}",
            end_faces(0),
            end_faces(1)
        );
    }
    let _ = write!(text, "    {wall_name} {{ type wall; faces ({wall}); }}\n);");
    text
}

/// The improved O-grid: four core blocks around the middle (a diamond of half diagonal
/// 0.5 R inside core corners at 0.4 R) and eight blocks to the circle.
fn improved_o_grid_dictionary(size: &TemplateSize, n: u32) -> String {
    let (radius, depth) = (size.radius, size.depth);
    let (a, b) = (0.5 * radius, 0.4 * radius);
    // The core's outline, counter-clockwise from +x: diamond tips and core corners in turn.
    let outline = [
        [a, 0.0],
        [b, b],
        [0.0, a],
        [-b, b],
        [-a, 0.0],
        [-b, -b],
        [0.0, -a],
        [b, -b],
    ];
    let circle: Vec<[f64; 2]> = (0..8)
        .map(|k| {
            let angle = std::f64::consts::FRAC_PI_4 * f64::from(k);
            [radius * angle.cos(), radius * angle.sin()]
        })
        .collect();
    // Level j: middle 17j, outline k: 17j + 1 + k, circle k: 17j + 9 + k.
    let middle_at = |j: usize| 17 * j;
    let outline_at = |j: usize, k: usize| 17 * j + 1 + (k % 8);
    let circle_at = |j: usize, k: usize| 17 * j + 9 + (k % 8);
    let mut text = String::from("vertices (");
    for z in [0.0, depth] {
        text.push_str(&point([0.0, 0.0, z]));
        for p in &outline {
            text.push(' ');
            text.push_str(&point([p[0], p[1], z]));
        }
        for p in &circle {
            text.push(' ');
            text.push_str(&point([p[0], p[1], z]));
        }
        text.push(' ');
    }
    text.push_str(");\nedges (");
    for j in 0..2 {
        let z = if j == 0 { 0.0 } else { depth };
        for k in 0..8 {
            let angle = std::f64::consts::FRAC_PI_4 * (k as f64 + 0.5);
            let _ = write!(
                text,
                "arc {} {} {} ",
                circle_at(j, k),
                circle_at(j, k + 1),
                point([radius * angle.cos(), radius * angle.sin(), z])
            );
        }
    }
    text.push_str(");\nblocks (");
    for q in 0..4 {
        let k = 2 * q;
        let _ = write!(
            text,
            "hex ({} {} {} {} {} {} {} {}) ({n} {n} {n}) simpleGrading (1 1 1) ",
            middle_at(0),
            outline_at(0, k),
            outline_at(0, k + 1),
            outline_at(0, k + 2),
            middle_at(1),
            outline_at(1, k),
            outline_at(1, k + 1),
            outline_at(1, k + 2)
        );
    }
    for k in 0..8 {
        let _ = write!(
            text,
            "hex ({} {} {} {} {} {} {} {}) ({n} {n} {n}) simpleGrading (1 1 1) ",
            outline_at(0, k),
            circle_at(0, k),
            circle_at(0, k + 1),
            outline_at(0, k + 1),
            outline_at(1, k),
            circle_at(1, k),
            circle_at(1, k + 1),
            outline_at(1, k + 1)
        );
    }
    text.push_str(");\nboundary (\n    ends { type patch; faces (");
    for j in 0..2 {
        for q in 0..4 {
            let k = 2 * q;
            let _ = write!(
                text,
                "({} {} {} {}) ",
                middle_at(j),
                outline_at(j, k),
                outline_at(j, k + 1),
                outline_at(j, k + 2)
            );
        }
        for k in 0..8 {
            let _ = write!(
                text,
                "({} {} {} {}) ",
                outline_at(j, k),
                circle_at(j, k),
                circle_at(j, k + 1),
                outline_at(j, k + 1)
            );
        }
    }
    text.push_str("); }\n    walls { type wall; faces (");
    for k in 0..8 {
        let _ = write!(
            text,
            "({} {} {} {}) ",
            circle_at(0, k),
            circle_at(0, k + 1),
            circle_at(1, k + 1),
            circle_at(1, k)
        );
    }
    text.push_str("); }\n);");
    text
}

/// The axisymmetric wedge: a 5° slice about the x axis, one cell thick, collapsed on the
/// axis.
fn wedge_dictionary(size: &TemplateSize, n: u32) -> String {
    let (l, r) = (size.length, size.radius);
    let half = 2.5_f64.to_radians();
    let (y, z) = (r * half.cos(), r * half.sin());
    format!(
        "vertices ((0 0 0) ({l} 0 0) ({l} {y} -{z}) (0 {y} -{z}) ({l} {y} {z}) (0 {y} {z}));
blocks (hex (0 1 2 3 0 1 4 5) ({n} {n} 1) simpleGrading (1 1 1));
boundary (
    front {{ type wedge; faces ((0 1 2 3)); }}
    back {{ type wedge; faces ((0 5 4 1)); }}
    inlet {{ type patch; faces ((0 3 5 0)); }}
    outlet {{ type patch; faces ((1 4 2 1)); }}
    wall {{ type wall; faces ((3 2 4 5)); }}
);"
    )
}

/// The model of template `kind` at `size`, around the origin.
///
/// # Errors
/// The dictionary cannot be read (a bug in the template), in words.
pub fn template_model(
    kind: TemplateKind,
    size: &TemplateSize,
) -> Result<BlockMeshModel, Message<ReportId>> {
    let text = kind.dictionary(size);
    dialects::openfoam14::OpenFoam14
        .read(&text, &foam_dict::NoIncludes)
        .map(|imported| imported.model)
        .map_err(|error| {
            Message::new(report::templates::TEMPLATE_UNREADABLE)
                .with("template", kind.label())
                .with_text("error", error.message())
        })
}

/// The commands that insert `template` into `model` moved by `offset`: its patches first
/// (one of the same name joins), then everything else, sharing points within `tolerance`
/// (metres) with what is there.
///
/// # Errors
/// A command that cannot run, in words.
pub fn commands_to_insert(
    model: &BlockMeshModel,
    template: &BlockMeshModel,
    offset: DVec3,
    tolerance: f64,
) -> Result<Replica, Message<ReportId>> {
    let mut patches = Vec::new();
    for patch in template.iter_patches() {
        if model.patch(&patch.name).is_none() {
            patches.push(ModelCommand::add_patch(Patch {
                name: patch.name.clone(),
                patch_type: patch.patch_type.clone(),
                faces: Vec::new(),
                groups: patch.groups.clone(),
            }));
        }
    }
    let mut with_patches = model.clone();
    apply_to_scratch(&mut with_patches, &patches)?;
    let points = template.iter_vertices().map(|(id, _)| id).collect();
    let source = ReplicaSource::of(template, &points);
    let mut replica = commands_to_copy_from(
        &with_patches,
        template,
        &source,
        &[PointMapping::translation(offset)],
        tolerance,
    )?;
    patches.extend(replica.commands);
    replica.commands = patches;
    Ok(replica)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_reads_and_passes_the_check() {
        for kind in TemplateKind::ALL {
            let model = template_model(kind, &TemplateSize::default()).unwrap();
            let errors: Vec<String> = crate::project::check_reports(&model)
                .into_iter()
                .filter(|r| r.severity == diagnostics::Severity::Error)
                .map(|r| r.message.to_string())
                .collect();
            assert!(errors.is_empty(), "{}: {errors:#?}", kind.label());
            let written = dialects::openfoam14::OpenFoam14
                .write(&model, &dialects::ExportOptions::default())
                .unwrap();
            let again = dialects::openfoam14::OpenFoam14
                .read(&written.text, &foam_dict::NoIncludes)
                .unwrap()
                .model;
            assert_eq!(
                again.iter_blocks().count(),
                model.iter_blocks().count(),
                "{}: round trip",
                kind.label()
            );
            let n_blocks = model.iter_blocks().count();
            let expected = match kind {
                TemplateKind::Box | TemplateKind::Wedge => 1,
                TemplateKind::Channel => 3,
                TemplateKind::OGrid | TemplateKind::Pipe => 5,
                TemplateKind::OGridImproved => 12,
            };
            assert_eq!(n_blocks, expected, "{}", kind.label());
            let faces_in_no_patch = model
                .iter_faces()
                .filter(|(id, _)| !model.is_face_internal(*id))
                .filter(|(id, _)| !model.iter_patches().any(|p| p.faces.contains(id)))
                .count();
            assert_eq!(
                faces_in_no_patch,
                0,
                "{}: every outer face named",
                kind.label()
            );
            for (_, block) in model.iter_blocks() {
                let p = |i: usize| model.vertex(block.vertices[i]).unwrap().world_position;
                let x1 = p(1) - p(0) + p(2) - p(3);
                let x2 = p(3) - p(0) + p(2) - p(1);
                let x3 = p(4) - p(0) + p(6) - p(2);
                assert!(x1.cross(x2).dot(x3) > 0.0, "{}: right-handed", kind.label());
            }
        }
    }

    #[test]
    fn a_template_inserts_at_a_point_and_joins_patches_of_its_name() {
        let model = template_model(TemplateKind::Box, &TemplateSize::default()).unwrap();
        let channel = template_model(TemplateKind::Channel, &TemplateSize::default()).unwrap();
        let replica =
            commands_to_insert(&model, &channel, DVec3::new(1.0, 0.0, 0.0), 1e-9).unwrap();
        let mut joined = model.clone();
        apply_to_scratch(&mut joined, &replica.commands).unwrap();
        assert_eq!(joined.iter_blocks().count(), 4);
        assert_eq!(
            replica.n_shared, 4,
            "the channel starts on the box's outlet"
        );
        assert!(joined.patch("sides").is_some());
        let inlet = joined.patch("inlet").unwrap();
        assert_eq!(inlet.faces.len(), 1, "the channel's inlet became internal");
    }
}
