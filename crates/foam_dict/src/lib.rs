//! OpenFOAM dictionary parser and writer (OpenFOAM 14 Foundation syntax).
//!
//! This crate is headless and dependency-free. It turns dictionary text into a [`Dict`] tree
//! with [`parse`] and back into text with [`write()`].
//!
//! # Scope of this slice
//!
//! Comments are dropped while parsing (their number is reported in
//! [`ParseOutput::n_comments_dropped`]). Macros such as `$var`, `#include` and `#calc` are
//! parsed as plain words and directives; [`resolve`] expands the supported ones.
//!
//! # Examples
//!
//! ```
//! let output = foam_dict::parse("convertToMeters 1;\nvertices ((0 0 0) (1 0 0));").unwrap();
//! assert_eq!(output.dict.find_values("convertToMeters").unwrap()[0].as_f64(), Some(1.0));
//! let text = foam_dict::write(&output.dict);
//! assert_eq!(foam_dict::parse(&text).unwrap().dict, output.dict);
//! ```
#![warn(missing_docs)]

mod calc;
mod error;
pub mod expressions;
mod includes;
mod lexer;
mod parser;
mod resolve;
mod value;
mod writer;

pub use error::{ParseError, ParseErrorKind};
pub use includes::{IncludeError, IncludeResolver, MemoryIncludes, NoIncludes};
pub use parser::{ParseOutput, parse};
pub use resolve::{Diagnostic, DiagnosticKind, Resolved, parse_resolved, resolve};
pub use value::{Dict, Entry, Value};
pub use writer::write;
