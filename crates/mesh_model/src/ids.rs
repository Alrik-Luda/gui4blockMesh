//! Typed, never-reused element identifiers.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Declares a typed id wrapping a `u64`.
macro_rules! typed_id {
    ($(#[$doc:meta])* $name:ident, $prefix:literal) => {
        $(#[$doc])*
        #[derive(
            Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        pub struct $name(pub u64);

        impl $name {
            /// The raw numeric value (unique across all element kinds in one model).
            pub fn raw(self) -> u64 {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}{}", $prefix, self.0)
            }
        }
    };
}

typed_id!(
    /// Identifies a point.
    VertexId,
    "v"
);
typed_id!(
    /// Identifies a line.
    LineId,
    "l"
);
typed_id!(
    /// Identifies a face.
    FaceId,
    "f"
);
typed_id!(
    /// Identifies a block (volume).
    BlockId,
    "b"
);

/// Point ids in brackets, for example `(v0 v1 v5 v4)`: how a list of points (a line, a
/// face, a block's corners) is named on screen and in notices.
pub fn point_list(points: &[VertexId]) -> String {
    let listed: Vec<String> = points.iter().map(|p| p.to_string()).collect();
    format!("({})", listed.join(" "))
}

/// Key of any element that can carry a change flag.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ElementKey {
    /// A point.
    Vertex(VertexId),
    /// A line.
    Line(LineId),
    /// A face.
    Face(FaceId),
    /// A block.
    Block(BlockId),
    /// A patch, by name.
    Patch(String),
    /// The model settings.
    Settings,
}

impl ElementKey {
    /// The element in words, such as "point v3" or "patch inlet".
    pub fn message(&self) -> text_src::Message<text_src::StatusId> {
        use text_src::{Message, status};
        match self {
            ElementKey::Vertex(id) => Message::new(status::element::POINT).with("point", id),
            ElementKey::Line(id) => Message::new(status::element::EDGE).with("edge", id),
            ElementKey::Face(id) => Message::new(status::element::FACE).with("points", id),
            ElementKey::Block(id) => Message::new(status::element::BLOCK_ID).with("block", id),
            ElementKey::Patch(name) => Message::new(status::element::PATCH).with("name", name),
            ElementKey::Settings => Message::new(status::element::SETTINGS),
        }
    }
}
