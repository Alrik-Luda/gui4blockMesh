//! Headless blockMesh model: elements, derived state, change tracking, commands and undo.
//!
//! The in-memory [`BlockMeshModel`] is the single source of truth. This crate has no GUI
//! dependency and never runs OpenFOAM.
//!
//! # Elements
//!
//! Points, lines, faces and blocks. Faces and blocks come into existence only when closed
//! (the tool that closes them registers them, via [`compose`]); afterwards they are
//! [`ElementState::Closed`] or, if a part was removed and not redrawn, [`ElementState::Broken`].
//! The state is derived on demand, so redrawing a missing line heals a face automatically.
//!
//! # Editing
//!
//! All edits are [`ModelCommand`]s run through a [`History`], which makes each interaction
//! one undoable step and keeps a replayable log.
//!
//! # Relations
//!
//! Relations between edges and points and the locks live in the settings;
//! [`relations`] measures them and solves for positions that keep them.
//!
//! # Examples
//!
//! ```
//! use glam::DVec3;
//! use mesh_model::*;
//!
//! let mut model = BlockMeshModel::new();
//! let mut history = History::new();
//! let a = model.allocate_vertex_id();
//! history
//!     .execute(&mut model, "Add point", vec![ModelCommand::add_vertex(a, Vertex::at(DVec3::ZERO))])
//!     .unwrap();
//! assert_eq!(model.iter_vertices().count(), 1);
//! history.undo(&mut model);
//! assert_eq!(model.iter_vertices().count(), 0);
//! ```
#![warn(missing_docs)]

pub mod command;
pub mod compose;
pub mod curve;
pub mod element;
pub mod history;
pub mod ids;
pub mod model;
pub mod references;
pub mod relations;
mod scale;
pub mod surface;
pub mod vector;

pub use command::{CommandError, FlagUpdate, ModelCommand};
pub use curve::{
    ArcGeometry, arc_geometry, end_direction, end_handle, handle_points, interior_points,
    points_along, sample_line_shape, sample_line_shape_evenly, with_handle_moved,
    with_interior_points,
};
pub use element::{
    Block, Bound, ChangeState, CoupleTransform, DefaultPatch, ElementState, Face, FaceKind,
    Grading, GradingEntry, GradingSegment, Line, LineShape, MappedCoupling, MappedOffset,
    NonConformalCouple, NonConformalSetup, Patch, PatchType, Scaling, Settings, Variable, Vertex,
};
pub use history::{History, HistoryStep, StepError};
pub use ids::{BlockId, ElementKey, FaceId, LineId, VertexId};
pub use model::{BlockMeshModel, HEX_EDGE_CORNERS, HEX_FACE_CORNERS, hex_face_loops, is_same_loop};
pub use references::{Reference, ReferenceShape, new_reference_name, plane_basis};
pub use relations::{
    AreaLimits, LockAxes, LockedElement, RelatedElement, Relation, RelationKind, ValueUnit,
};
pub use scale::{SAME_POSITION_SHARE, model_scale, same_position_tolerance};
pub use surface::{CoonsPatch, Polyline};
pub use vector::{Axis, loop_normal};
