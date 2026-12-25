//! Templates: small valid examples of the kinds of geometry blockMesh
//! makes, as a reference to start from (Mesh > Templates…).
//!
//! Each template is written as an OpenFOAM 14 dictionary in metres around the origin from a
//! few sizes, read like any dictionary, and inserted into the open model moved to the point
//! the user picks ([`commands_to_insert`]): its points, edges with their curves, faces,
//! blocks and patches come along, a patch joining the open model's patch of the same name.
//! Where the template lands exactly on points already there it shares them, like a
//! replicated copy. The templates are sorted into groups ([`TemplateGroup`]); those not
//! built yet are listed by name in theirs ([`PLANNED_TEMPLATES`]).
//!
//! The newer templates are written by positions with `builder::DictBuilder`: the building
//! blocks in `shapes`, the benchmark cases with published reference data in
//! `benchmarks` and, for NASA's compressor rotors, `turbomachinery`, the applications in
//! `applications` and the blockMesh techniques in `techniques`.

mod applications;
mod benchmarks;
mod builder;
mod shapes;
mod techniques;
mod turbomachinery;

use std::fmt::Write as _;

use glam::DVec3;
use mesh_model::{BlockMeshModel, ModelCommand, Patch};

use super::apply_to_scratch;
use super::replicate::{PointMapping, Replica, ReplicaSource, commands_to_copy_from};
use dialects::Dialect;
use text_src::{LabelId, Message, ReportId, labels, report};

/// The groups of the Templates window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TemplateGroup {
    /// Basic shapes to copy and adapt.
    BuildingBlocks,
    /// Cases with published reference data, at the proportions of their publication.
    Benchmarks,
    /// Starting points for common engineering tasks.
    Applications,
    /// One blockMesh feature each.
    Techniques,
}

impl TemplateGroup {
    /// Every group, in the window's order.
    pub const ALL: [TemplateGroup; 4] = [
        TemplateGroup::BuildingBlocks,
        TemplateGroup::Benchmarks,
        TemplateGroup::Applications,
        TemplateGroup::Techniques,
    ];

    /// Its name.
    pub fn label(self) -> &'static str {
        text_src::label(match self {
            TemplateGroup::BuildingBlocks => labels::templates::GROUP_BUILDING_BLOCKS,
            TemplateGroup::Benchmarks => labels::templates::GROUP_BENCHMARKS,
            TemplateGroup::Applications => labels::templates::GROUP_APPLICATIONS,
            TemplateGroup::Techniques => labels::templates::GROUP_TECHNIQUES,
        })
    }
}

/// The templates there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TemplateKind {
    /// One block.
    Box,
    /// Three blocks in a row with an inlet and an outlet.
    Channel,
    /// A disc slab: a core block and four around it with arc edges.
    OGrid,
    /// A disc slab: four core blocks around the middle in a diamond and eight around them.
    OGridImproved,
    /// A 5° slice of a cylinder about the x axis for axisymmetric flow, collapsed on the axis.
    Wedge,
    /// The O-grid pipe swept along an arc.
    PipeBend,
    /// Three square ducts meeting at a junction cube.
    TJunction,
    /// The lid-driven cavity (Ghia, Ghia & Shin 1982).
    Cavity,
    /// The backward-facing step (Driver & Seegmiller 1985).
    BackwardStep,
    /// The zero-pressure-gradient flat plate (NASA Turbulence Modeling Resource).
    FlatPlate,
    /// The 2D cylinder in a channel (DFG benchmark, Schäfer & Turek 1996).
    CylinderInChannel,
    /// The NACA 0012 in a C-grid (Ladson 1988).
    Naca0012,
    /// Square cylinder (Lyn et al. (1995)).
    SquareCylinder,
    /// Wall-mounted cube (Martinuzzi & Tropea (1993)).
    WallMountedCube,
    /// Bump in channel (NASA Turbulence Modeling Resource, 2D bump in channel).
    BumpInChannel,
    /// Asymmetric planar diffuser (Buice & Eaton (1997)).
    PlanarDiffuser,
    /// Conical diffuser (Azad (1996)).
    ConicalDiffuser,
    /// FDA benchmark nozzle (FDA computational round robin (2011), gradual cone).
    FdaNozzle,
    /// Dam break (Martin & Moyce (1952)).
    DamBreak,
    /// Sod shock tube (Sod (1978), exact solution).
    SodShockTube,
    /// Forward-facing step at Mach 3 (Woodward & Colella (1984), numerical reference).
    ForwardStep,
    /// Annulus.
    Annulus,
    /// Reducer.
    Reducer,
    /// Duct with rounded corners.
    RoundedDuct,
    /// Sphere.
    Sphere,
    /// Torus.
    Torus,
    /// Boundary-layer channel.
    BoundaryLayerChannel,
    /// Curved edges.
    CurvedEdges,
    /// Periodic channel.
    CyclicChannel,
    /// Venturi tube.
    Venturi,
    /// Orifice plate.
    OrificePlate,
    /// Convergent-divergent nozzle.
    LavalNozzle,
    /// Labyrinth seal.
    LabyrinthSeal,
    /// Rib-roughened channel.
    FinnedChannel,
    /// Wind tunnel with a model.
    WindTunnel,
    /// NASA Rotor 37.
    Rotor37,
    /// NASA Rotor 67.
    Rotor67,
}

/// The templates planned but not built yet, by group, shown greyed in theirs.
pub const PLANNED_TEMPLATES: [(TemplateGroup, LabelId); 7] = [
    (
        TemplateGroup::BuildingBlocks,
        labels::templates::PLANNED_T_JUNCTION_PIPES,
    ),
    (
        TemplateGroup::BuildingBlocks,
        labels::templates::PLANNED_Y_JUNCTION,
    ),
    (
        TemplateGroup::Benchmarks,
        labels::templates::PLANNED_PERIODIC_HILL,
    ),
    (
        TemplateGroup::Benchmarks,
        labels::templates::PLANNED_PITZ_DAILY,
    ),
    (
        TemplateGroup::Benchmarks,
        labels::templates::PLANNED_AHMED_BODY,
    ),
    (
        TemplateGroup::Benchmarks,
        labels::templates::PLANNED_TURBINE_CASCADE,
    ),
    (
        TemplateGroup::Applications,
        labels::templates::PLANNED_PIPE_WITH_WALL,
    ),
];

/// The sizes a template is made from (metres; not every template uses every one).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TemplateSize {
    /// Length along x (box, channel, wedge) or z (annulus, reducer).
    pub length: f64,
    /// Height along y (box, channel).
    pub height: f64,
    /// Depth along z (box, channel, the O-grid slabs).
    pub depth: f64,
    /// Radius (O-grids, wedge).
    pub radius: f64,
    /// Cells per block direction, or across the reference length of a benchmark.
    pub cells: u32,
    /// The reference length of a benchmark (step height, chord, …); the bend radius of the
    /// pipe bend; the arm length of the T-junction.
    pub scale: f64,
    /// The bend angle of the pipe bend (degrees).
    pub angle_deg: f64,
}

impl Default for TemplateSize {
    fn default() -> Self {
        Self {
            length: 1.0,
            height: 0.2,
            depth: 0.2,
            radius: 0.1,
            cells: 10,
            scale: 0.1,
            angle_deg: 90.0,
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
    /// [`TemplateSize::scale`], with its name.
    pub scale: Option<LabelId>,
    /// [`TemplateSize::angle_deg`].
    pub angle: bool,
}

impl TemplateKind {
    /// Every template, in menu order.
    pub const ALL: [TemplateKind; 37] = [
        TemplateKind::Box,
        TemplateKind::Channel,
        TemplateKind::OGrid,
        TemplateKind::OGridImproved,
        TemplateKind::PipeBend,
        TemplateKind::TJunction,
        TemplateKind::Wedge,
        TemplateKind::Cavity,
        TemplateKind::BackwardStep,
        TemplateKind::FlatPlate,
        TemplateKind::CylinderInChannel,
        TemplateKind::Naca0012,
        TemplateKind::SquareCylinder,
        TemplateKind::WallMountedCube,
        TemplateKind::BumpInChannel,
        TemplateKind::PlanarDiffuser,
        TemplateKind::ConicalDiffuser,
        TemplateKind::FdaNozzle,
        TemplateKind::DamBreak,
        TemplateKind::SodShockTube,
        TemplateKind::ForwardStep,
        TemplateKind::Annulus,
        TemplateKind::Reducer,
        TemplateKind::RoundedDuct,
        TemplateKind::Sphere,
        TemplateKind::Torus,
        TemplateKind::BoundaryLayerChannel,
        TemplateKind::CurvedEdges,
        TemplateKind::CyclicChannel,
        TemplateKind::Venturi,
        TemplateKind::OrificePlate,
        TemplateKind::LavalNozzle,
        TemplateKind::LabyrinthSeal,
        TemplateKind::FinnedChannel,
        TemplateKind::WindTunnel,
        TemplateKind::Rotor37,
        TemplateKind::Rotor67,
    ];

    /// Its group in the window.
    pub fn group(self) -> TemplateGroup {
        match self {
            TemplateKind::Box
            | TemplateKind::Channel
            | TemplateKind::OGrid
            | TemplateKind::OGridImproved
            | TemplateKind::PipeBend
            | TemplateKind::TJunction => TemplateGroup::BuildingBlocks,
            TemplateKind::Wedge => TemplateGroup::Techniques,
            TemplateKind::Cavity
            | TemplateKind::BackwardStep
            | TemplateKind::FlatPlate
            | TemplateKind::CylinderInChannel
            | TemplateKind::Naca0012
            | TemplateKind::SquareCylinder
            | TemplateKind::WallMountedCube
            | TemplateKind::BumpInChannel
            | TemplateKind::PlanarDiffuser
            | TemplateKind::ConicalDiffuser
            | TemplateKind::FdaNozzle
            | TemplateKind::DamBreak
            | TemplateKind::SodShockTube
            | TemplateKind::ForwardStep => TemplateGroup::Benchmarks,
            TemplateKind::Annulus => TemplateGroup::BuildingBlocks,
            TemplateKind::Reducer => TemplateGroup::BuildingBlocks,
            TemplateKind::RoundedDuct => TemplateGroup::BuildingBlocks,
            TemplateKind::Sphere => TemplateGroup::BuildingBlocks,
            TemplateKind::Torus => TemplateGroup::BuildingBlocks,
            TemplateKind::BoundaryLayerChannel => TemplateGroup::Techniques,
            TemplateKind::CurvedEdges => TemplateGroup::Techniques,
            TemplateKind::CyclicChannel => TemplateGroup::Techniques,
            TemplateKind::Venturi => TemplateGroup::Applications,
            TemplateKind::OrificePlate => TemplateGroup::Applications,
            TemplateKind::LavalNozzle => TemplateGroup::Applications,
            TemplateKind::LabyrinthSeal => TemplateGroup::Applications,
            TemplateKind::FinnedChannel => TemplateGroup::Applications,
            TemplateKind::WindTunnel => TemplateGroup::Applications,
            TemplateKind::Rotor37 => TemplateGroup::Benchmarks,
            TemplateKind::Rotor67 => TemplateGroup::Benchmarks,
        }
    }

    /// The publication a benchmark follows, if it is one.
    pub fn reference(self) -> Option<&'static str> {
        let id = match self {
            TemplateKind::Cavity => labels::templates::REFERENCE_CAVITY,
            TemplateKind::BackwardStep => labels::templates::REFERENCE_BACKWARD_STEP,
            TemplateKind::FlatPlate => labels::templates::REFERENCE_FLAT_PLATE,
            TemplateKind::CylinderInChannel => labels::templates::REFERENCE_CYLINDER_IN_CHANNEL,
            TemplateKind::Naca0012 => labels::templates::REFERENCE_NACA_0012,
            TemplateKind::SquareCylinder => labels::templates::REFERENCE_SQUARE_CYLINDER,
            TemplateKind::WallMountedCube => labels::templates::REFERENCE_WALL_MOUNTED_CUBE,
            TemplateKind::BumpInChannel => labels::templates::REFERENCE_BUMP_IN_CHANNEL,
            TemplateKind::PlanarDiffuser => labels::templates::REFERENCE_PLANAR_DIFFUSER,
            TemplateKind::ConicalDiffuser => labels::templates::REFERENCE_CONICAL_DIFFUSER,
            TemplateKind::FdaNozzle => labels::templates::REFERENCE_FDA_NOZZLE,
            TemplateKind::DamBreak => labels::templates::REFERENCE_DAM_BREAK,
            TemplateKind::SodShockTube => labels::templates::REFERENCE_SOD_SHOCK_TUBE,
            TemplateKind::ForwardStep => labels::templates::REFERENCE_FORWARD_STEP,
            TemplateKind::Venturi => labels::templates::REFERENCE_VENTURI,
            TemplateKind::OrificePlate => labels::templates::REFERENCE_ORIFICE_PLATE,
            TemplateKind::Rotor37 => labels::templates::REFERENCE_ROTOR_37,
            TemplateKind::Rotor67 => labels::templates::REFERENCE_ROTOR_67,
            _ => return None,
        };
        Some(text_src::label(id))
    }

    /// The reference length it starts with (metres): the published one for a benchmark.
    pub fn default_scale(self) -> f64 {
        match self {
            TemplateKind::Cavity => 0.1,
            TemplateKind::BackwardStep => 0.0127,
            TemplateKind::FlatPlate => 2.0,
            TemplateKind::CylinderInChannel => 0.1,
            TemplateKind::Naca0012 => 1.0,
            TemplateKind::SquareCylinder => 0.04,
            TemplateKind::WallMountedCube => 0.025,
            TemplateKind::BumpInChannel => 1.5,
            TemplateKind::PlanarDiffuser => 0.015,
            TemplateKind::ConicalDiffuser => 0.1,
            TemplateKind::FdaNozzle => 0.012,
            TemplateKind::DamBreak => 0.05715,
            TemplateKind::SodShockTube => 1.0,
            TemplateKind::ForwardStep => 1.0,
            TemplateKind::PipeBend => 0.3,
            TemplateKind::TJunction => 0.4,
            TemplateKind::Annulus => 0.05,
            TemplateKind::Reducer => 0.05,
            TemplateKind::RoundedDuct => 0.04,
            TemplateKind::Sphere => 0.1,
            TemplateKind::Torus => 0.3,
            TemplateKind::BoundaryLayerChannel => 0.1,
            TemplateKind::CurvedEdges => 0.1,
            TemplateKind::CyclicChannel => 0.1,
            TemplateKind::Venturi => 0.1,
            TemplateKind::OrificePlate => 0.1,
            TemplateKind::LavalNozzle => 0.05,
            TemplateKind::LabyrinthSeal => 0.0005,
            TemplateKind::FinnedChannel => 0.01,
            TemplateKind::WindTunnel => 0.5,
            TemplateKind::Rotor37 => 0.252333,
            TemplateKind::Rotor67 => 0.2555368,
            _ => 0.1,
        }
    }

    /// Its name.
    pub fn label(self) -> &'static str {
        match self {
            TemplateKind::Rotor37 => text_src::label(labels::templates::ROTOR_37),
            TemplateKind::Rotor67 => text_src::label(labels::templates::ROTOR_67),
            TemplateKind::Venturi => text_src::label(labels::templates::VENTURI),
            TemplateKind::OrificePlate => text_src::label(labels::templates::ORIFICE_PLATE),
            TemplateKind::LavalNozzle => text_src::label(labels::templates::LAVAL_NOZZLE),
            TemplateKind::LabyrinthSeal => text_src::label(labels::templates::LABYRINTH_SEAL),
            TemplateKind::FinnedChannel => text_src::label(labels::templates::FINNED_CHANNEL),
            TemplateKind::WindTunnel => text_src::label(labels::templates::WIND_TUNNEL),
            TemplateKind::BoundaryLayerChannel => {
                text_src::label(labels::templates::BOUNDARY_LAYER_CHANNEL)
            }
            TemplateKind::CurvedEdges => text_src::label(labels::templates::CURVED_EDGES),
            TemplateKind::CyclicChannel => text_src::label(labels::templates::CYCLIC_CHANNEL),
            TemplateKind::Annulus => text_src::label(labels::templates::ANNULUS),
            TemplateKind::Reducer => text_src::label(labels::templates::REDUCER),
            TemplateKind::RoundedDuct => text_src::label(labels::templates::ROUNDED_DUCT),
            TemplateKind::Sphere => text_src::label(labels::templates::SPHERE),
            TemplateKind::Torus => text_src::label(labels::templates::TORUS),
            TemplateKind::PipeBend => text_src::label(labels::templates::PIPE_BEND),
            TemplateKind::TJunction => text_src::label(labels::templates::T_JUNCTION_SQUARE_DUCTS),
            TemplateKind::Cavity => text_src::label(labels::templates::LID_DRIVEN_CAVITY),
            TemplateKind::BackwardStep => text_src::label(labels::templates::BACKWARD_FACING_STEP),
            TemplateKind::FlatPlate => text_src::label(labels::templates::FLAT_PLATE),
            TemplateKind::CylinderInChannel => {
                text_src::label(labels::templates::CYLINDER_IN_CHANNEL_DFG)
            }
            TemplateKind::Naca0012 => text_src::label(labels::templates::NACA_0012_C_GRID),
            TemplateKind::SquareCylinder => text_src::label(labels::templates::SQUARE_CYLINDER),
            TemplateKind::WallMountedCube => text_src::label(labels::templates::WALL_MOUNTED_CUBE),
            TemplateKind::BumpInChannel => text_src::label(labels::templates::BUMP_IN_CHANNEL),
            TemplateKind::PlanarDiffuser => text_src::label(labels::templates::PLANAR_DIFFUSER),
            TemplateKind::ConicalDiffuser => text_src::label(labels::templates::CONICAL_DIFFUSER),
            TemplateKind::FdaNozzle => text_src::label(labels::templates::FDA_NOZZLE),
            TemplateKind::DamBreak => text_src::label(labels::templates::DAM_BREAK),
            TemplateKind::SodShockTube => text_src::label(labels::templates::SOD_SHOCK_TUBE),
            TemplateKind::ForwardStep => text_src::label(labels::templates::FORWARD_STEP),
            TemplateKind::Box => text_src::label(labels::templates::BOX),
            TemplateKind::Channel => text_src::label(labels::templates::CHANNEL),
            TemplateKind::OGrid => text_src::label(labels::templates::O_GRID_1_4),
            TemplateKind::OGridImproved => text_src::label(labels::templates::O_GRID_IMPROVED_4_8),
            TemplateKind::Wedge => text_src::label(labels::templates::AXISYMMETRIC_WEDGE),
        }
    }

    /// What it shows of blockMesh, in one line.
    pub fn description(self) -> &'static str {
        match self {
            TemplateKind::Rotor37 => text_src::label(labels::templates::ABOUT_ROTOR_37),
            TemplateKind::Rotor67 => text_src::label(labels::templates::ABOUT_ROTOR_67),
            TemplateKind::Venturi => text_src::label(labels::templates::ABOUT_VENTURI),
            TemplateKind::OrificePlate => text_src::label(labels::templates::ABOUT_ORIFICE_PLATE),
            TemplateKind::LavalNozzle => text_src::label(labels::templates::ABOUT_LAVAL_NOZZLE),
            TemplateKind::LabyrinthSeal => text_src::label(labels::templates::ABOUT_LABYRINTH_SEAL),
            TemplateKind::FinnedChannel => text_src::label(labels::templates::ABOUT_FINNED_CHANNEL),
            TemplateKind::WindTunnel => text_src::label(labels::templates::ABOUT_WIND_TUNNEL),
            TemplateKind::BoundaryLayerChannel => {
                text_src::label(labels::templates::ABOUT_BOUNDARY_LAYER_CHANNEL)
            }
            TemplateKind::CurvedEdges => text_src::label(labels::templates::ABOUT_CURVED_EDGES),
            TemplateKind::CyclicChannel => text_src::label(labels::templates::ABOUT_CYCLIC_CHANNEL),
            TemplateKind::Annulus => text_src::label(labels::templates::ABOUT_ANNULUS),
            TemplateKind::Reducer => text_src::label(labels::templates::ABOUT_REDUCER),
            TemplateKind::RoundedDuct => text_src::label(labels::templates::ABOUT_ROUNDED_DUCT),
            TemplateKind::Sphere => text_src::label(labels::templates::ABOUT_SPHERE),
            TemplateKind::Torus => text_src::label(labels::templates::ABOUT_TORUS),
            TemplateKind::PipeBend => text_src::label(labels::templates::ABOUT_PIPE_BEND),
            TemplateKind::TJunction => text_src::label(labels::templates::ABOUT_T_JUNCTION),
            TemplateKind::Cavity => text_src::label(labels::templates::ABOUT_CAVITY),
            TemplateKind::BackwardStep => text_src::label(labels::templates::ABOUT_BACKWARD_STEP),
            TemplateKind::FlatPlate => text_src::label(labels::templates::ABOUT_FLAT_PLATE),
            TemplateKind::CylinderInChannel => {
                text_src::label(labels::templates::ABOUT_CYLINDER_IN_CHANNEL)
            }
            TemplateKind::Naca0012 => text_src::label(labels::templates::ABOUT_NACA_0012),
            TemplateKind::SquareCylinder => {
                text_src::label(labels::templates::ABOUT_SQUARE_CYLINDER)
            }
            TemplateKind::WallMountedCube => {
                text_src::label(labels::templates::ABOUT_WALL_MOUNTED_CUBE)
            }
            TemplateKind::BumpInChannel => {
                text_src::label(labels::templates::ABOUT_BUMP_IN_CHANNEL)
            }
            TemplateKind::PlanarDiffuser => {
                text_src::label(labels::templates::ABOUT_PLANAR_DIFFUSER)
            }
            TemplateKind::ConicalDiffuser => {
                text_src::label(labels::templates::ABOUT_CONICAL_DIFFUSER)
            }
            TemplateKind::FdaNozzle => text_src::label(labels::templates::ABOUT_FDA_NOZZLE),
            TemplateKind::DamBreak => text_src::label(labels::templates::ABOUT_DAM_BREAK),
            TemplateKind::SodShockTube => text_src::label(labels::templates::ABOUT_SOD_SHOCK_TUBE),
            TemplateKind::ForwardStep => text_src::label(labels::templates::ABOUT_FORWARD_STEP),
            TemplateKind::Box => text_src::label(labels::templates::ONE_BLOCK_INLET_OUTLET_AND),
            TemplateKind::Channel => {
                text_src::label(labels::templates::THREE_BLOCKS_IN_ROW_SHARING)
            }
            TemplateKind::OGrid => text_src::label(labels::templates::SQUARE_CORE_AND_FOUR_BLOCKS),
            TemplateKind::OGridImproved => {
                text_src::label(labels::templates::FOUR_CORE_BLOCKS_AROUND_MIDDLE)
            }
            TemplateKind::Wedge => text_src::label(labels::templates::N_5_SLICE_ABOUT_X_AXIS),
        }
    }

    /// The sizes it uses.
    pub fn used_sizes(self) -> UsedSizes {
        let (length, height, depth, radius) = match self {
            TemplateKind::Box | TemplateKind::Channel => (true, true, true, false),
            TemplateKind::OGrid | TemplateKind::OGridImproved => (false, false, true, true),
            TemplateKind::Wedge => (true, false, false, true),
            TemplateKind::PipeBend => (false, false, false, true),
            TemplateKind::TJunction => (false, true, false, false),
            TemplateKind::Annulus => (true, false, false, true),
            TemplateKind::Reducer => (true, false, false, true),
            TemplateKind::RoundedDuct => (true, true, true, false),
            TemplateKind::Sphere => (false, false, false, true),
            TemplateKind::Torus => (false, false, false, true),
            TemplateKind::BoundaryLayerChannel => (true, true, false, false),
            TemplateKind::CurvedEdges => (false, false, false, false),
            TemplateKind::CyclicChannel => (true, true, false, false),
            TemplateKind::Venturi => (false, false, false, false),
            TemplateKind::OrificePlate => (false, false, false, false),
            TemplateKind::LavalNozzle => (false, false, false, false),
            TemplateKind::LabyrinthSeal => (false, false, false, false),
            TemplateKind::FinnedChannel => (false, false, false, false),
            TemplateKind::WindTunnel => (false, false, false, false),
            TemplateKind::Rotor37 => (false, false, false, false),
            TemplateKind::Rotor67 => (false, false, false, false),
            _ => (false, false, false, false),
        };
        let scale = match self {
            TemplateKind::PipeBend => Some(labels::templates::BEND_RADIUS),
            TemplateKind::TJunction => Some(labels::templates::ARM_LENGTH),
            TemplateKind::Cavity => Some(labels::templates::CAVITY_SIDE),
            TemplateKind::BackwardStep => Some(labels::templates::STEP_HEIGHT_H),
            TemplateKind::FlatPlate => Some(labels::templates::PLATE_LENGTH),
            TemplateKind::CylinderInChannel => Some(labels::templates::CYLINDER_DIAMETER_D),
            TemplateKind::Naca0012 => Some(labels::templates::CHORD_C),
            TemplateKind::SquareCylinder => Some(labels::templates::SIDE_D),
            TemplateKind::WallMountedCube => Some(labels::templates::CUBE_SIDE_H),
            TemplateKind::BumpInChannel => Some(labels::templates::PLATE_LENGTH),
            TemplateKind::PlanarDiffuser => Some(labels::templates::INLET_HEIGHT_H),
            TemplateKind::ConicalDiffuser => Some(labels::templates::INLET_DIAMETER_D),
            TemplateKind::FdaNozzle => Some(labels::templates::PIPE_DIAMETER_D),
            TemplateKind::DamBreak => Some(labels::templates::COLUMN_WIDTH_A),
            TemplateKind::SodShockTube => Some(labels::templates::TUBE_LENGTH),
            TemplateKind::ForwardStep => Some(labels::templates::TUNNEL_HEIGHT),
            TemplateKind::Annulus => Some(labels::templates::INNER_RADIUS),
            TemplateKind::Reducer => Some(labels::templates::OUTLET_RADIUS),
            TemplateKind::RoundedDuct => Some(labels::templates::CORNER_RADIUS),
            TemplateKind::Torus => Some(labels::templates::RING_RADIUS),
            TemplateKind::CurvedEdges => Some(labels::templates::SIZE),
            TemplateKind::Venturi => Some(labels::templates::PIPE_DIAMETER_D),
            TemplateKind::OrificePlate => Some(labels::templates::PIPE_DIAMETER_D),
            TemplateKind::LavalNozzle => Some(labels::templates::THROAT_DIAMETER),
            TemplateKind::LabyrinthSeal => Some(labels::templates::CLEARANCE_C),
            TemplateKind::FinnedChannel => Some(labels::templates::RIB_HEIGHT_E),
            TemplateKind::WindTunnel => Some(labels::templates::TEST_SECTION_HEIGHT),
            TemplateKind::Rotor37 => Some(labels::templates::TIP_RADIUS),
            TemplateKind::Rotor67 => Some(labels::templates::TIP_RADIUS),
            _ => None,
        };
        UsedSizes {
            length,
            height,
            depth,
            radius,
            scale,
            angle: self == TemplateKind::PipeBend,
        }
    }

    /// Its dictionary (the body: `vertices`, `edges`, `blocks`, `boundary`), in metres
    /// around the origin.
    pub fn dictionary(self, size: &TemplateSize) -> String {
        let n = size.cells.max(1);
        match self {
            TemplateKind::Box => box_dictionary(size, n),
            TemplateKind::Channel => channel_dictionary(size, n),
            TemplateKind::OGrid => o_grid_dictionary(size.radius, size.depth, n),
            TemplateKind::OGridImproved => improved_o_grid_dictionary(size, n),
            TemplateKind::Wedge => wedge_dictionary(size, n),
            TemplateKind::PipeBend => shapes::pipe_bend(size.radius, size.scale, size.angle_deg, n),
            TemplateKind::TJunction => shapes::t_junction(size.height, size.scale, n),
            TemplateKind::Cavity => benchmarks::lid_driven_cavity(size.scale, n),
            TemplateKind::BackwardStep => benchmarks::backward_facing_step(size.scale, n),
            TemplateKind::FlatPlate => benchmarks::flat_plate(size.scale, n),
            TemplateKind::CylinderInChannel => benchmarks::cylinder_in_channel(size.scale, n),
            TemplateKind::Naca0012 => benchmarks::naca0012(size.scale, n),
            TemplateKind::SquareCylinder => benchmarks::square_cylinder(size.scale, n),
            TemplateKind::WallMountedCube => benchmarks::wall_mounted_cube(size.scale, n),
            TemplateKind::BumpInChannel => benchmarks::bump_in_channel(size.scale, n),
            TemplateKind::PlanarDiffuser => benchmarks::planar_diffuser(size.scale, n),
            TemplateKind::ConicalDiffuser => benchmarks::conical_diffuser(size.scale, n),
            TemplateKind::FdaNozzle => benchmarks::fda_nozzle(size.scale, n),
            TemplateKind::DamBreak => benchmarks::dam_break(size.scale, n),
            TemplateKind::SodShockTube => benchmarks::sod_shock_tube(size.scale, n),
            TemplateKind::ForwardStep => benchmarks::forward_step(size.scale, n),
            TemplateKind::Annulus => shapes::annulus(size.radius, size.scale, size.length, n),
            TemplateKind::Reducer => shapes::reducer(size.radius, size.scale, size.length, n),
            TemplateKind::RoundedDuct => {
                shapes::rounded_duct(size.length, size.height, size.depth, size.scale, n)
            }
            TemplateKind::Sphere => shapes::sphere(size.radius, n),
            TemplateKind::Torus => shapes::torus(size.radius, size.scale, n),
            TemplateKind::BoundaryLayerChannel => {
                techniques::boundary_layer_channel(size.length, size.height, n)
            }
            TemplateKind::CurvedEdges => techniques::curved_edges(size.scale, n),
            TemplateKind::CyclicChannel => techniques::cyclic_channel(size.length, size.height, n),
            TemplateKind::Venturi => applications::venturi(size.scale, n),
            TemplateKind::OrificePlate => applications::orifice_plate(size.scale, n),
            TemplateKind::LavalNozzle => applications::laval_nozzle(size.scale, n),
            TemplateKind::LabyrinthSeal => applications::labyrinth_seal(size.scale, n),
            TemplateKind::FinnedChannel => applications::finned_channel(size.scale, n),
            TemplateKind::WindTunnel => applications::wind_tunnel(size.scale, n),
            TemplateKind::Rotor37 => {
                turbomachinery::rotor_passage(turbomachinery::ROTOR37, size.scale, n)
            }
            TemplateKind::Rotor67 => {
                turbomachinery::rotor_passage(turbomachinery::ROTOR67, size.scale, n)
            }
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

/// The standard O-grid of `depth` along z with `n` cells per direction: a square core of
/// half side 0.4 R and four blocks reaching the circle with arc edges. The ends
/// are inlet and outlet, the circle is the wall.
fn o_grid_dictionary(radius: f64, depth: f64, n: u32) -> String {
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
        "hex ({} {} {} {} {} {} {} {}) ({n} {n} {n}) simpleGrading (1 1 1) ",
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
            "hex ({} {} {} {} {} {} {} {}) ({n} {n} {n}) simpleGrading (1 1 1) ",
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
    let _ = write!(
        text,
        "    inlet {{ type patch; faces ({}); }}\n    outlet {{ type patch; faces ({}); }}\n    \
         wall {{ type wall; faces ({wall}); }}\n);",
        end_faces(0),
        end_faces(1)
    );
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
    text.push_str(");\nboundary (\n");
    for (j, name) in ["inlet", "outlet"].into_iter().enumerate() {
        let _ = write!(text, "    {name} {{ type patch; faces (");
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
        text.push_str("); }\n");
    }
    text.push_str("    wall { type wall; faces (");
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
            let size = TemplateSize {
                scale: kind.default_scale(),
                ..TemplateSize::default()
            };
            let model = template_model(kind, &size).unwrap();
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
                TemplateKind::Box | TemplateKind::Wedge | TemplateKind::Cavity => 1,
                TemplateKind::Channel | TemplateKind::BackwardStep => 3,
                TemplateKind::FlatPlate => 2,
                TemplateKind::OGrid => 5,
                TemplateKind::PipeBend => 10,
                TemplateKind::TJunction => 4,
                TemplateKind::OGridImproved | TemplateKind::CylinderInChannel => 12,
                TemplateKind::Naca0012 => 6,
                TemplateKind::SquareCylinder => 8,
                TemplateKind::WallMountedCube => 17,
                TemplateKind::BumpInChannel => 3,
                TemplateKind::PlanarDiffuser => 3,
                TemplateKind::ConicalDiffuser => 3,
                TemplateKind::FdaNozzle => 5,
                TemplateKind::DamBreak => 4,
                TemplateKind::SodShockTube => 1,
                TemplateKind::ForwardStep => 3,
                TemplateKind::Annulus => 4,
                TemplateKind::Reducer => 5,
                TemplateKind::RoundedDuct => 5,
                TemplateKind::Sphere => 7,
                TemplateKind::Torus => 40,
                TemplateKind::BoundaryLayerChannel => 1,
                TemplateKind::CurvedEdges => 1,
                TemplateKind::CyclicChannel => 1,
                TemplateKind::Venturi => 5,
                TemplateKind::OrificePlate => 5,
                TemplateKind::LavalNozzle => 3,
                TemplateKind::LabyrinthSeal => 11,
                TemplateKind::FinnedChannel => 5,
                TemplateKind::WindTunnel => 17,
                TemplateKind::Rotor37 => 15,
                TemplateKind::Rotor67 => 39,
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

/// Writes every template at its default size as an OpenFOAM case, for checking them with
/// blockMesh and checkMesh (`release/check_templates.sh`): into the folder named by
/// `GUI4BLOCKMESH_TEMPLATE_CASES`, one case per template named after it. Does nothing
/// without that variable.
#[cfg(test)]
mod template_cases {
    use super::*;

    /// A `controlDict` blockMesh and checkMesh accept.
    const CONTROL_DICT: &str = "FoamFile { format ascii; class dictionary; object controlDict; }\n\
        application foamRun;\nstartFrom startTime;\nstartTime 0;\nstopAt endTime;\nendTime 1;\n\
        deltaT 1;\nwriteControl timeStep;\nwriteInterval 1;\n";

    #[test]
    fn write_template_cases_when_asked() {
        let Ok(folder) = std::env::var("GUI4BLOCKMESH_TEMPLATE_CASES") else {
            return;
        };
        for kind in TemplateKind::ALL {
            let size = TemplateSize {
                scale: kind.default_scale(),
                ..TemplateSize::default()
            };
            let model = template_model(kind, &size).expect("a template reads");
            let written = dialects::openfoam14::OpenFoam14
                .write(&model, &dialects::ExportOptions::default())
                .expect("a template writes");
            let name: String = format!("{kind:?}");
            let system = std::path::Path::new(&folder).join(name).join("system");
            std::fs::create_dir_all(&system).unwrap();
            std::fs::write(system.join("blockMeshDict"), written.text).unwrap();
            std::fs::write(system.join("controlDict"), CONTROL_DICT).unwrap();
        }
    }
}
