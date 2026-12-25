//! gui4blockMesh application shell.
//!
//! Components live in the folders of `src/`; single-purpose, GUI-free logic lives in `crates/`.
#![warn(missing_docs)]

pub mod app;
pub mod compatibility;
pub mod editing;
pub mod input;
pub mod project;
pub mod reports;
pub mod selection;
#[cfg(test)]
mod test_support;
pub mod ui;
#[cfg(test)]
mod user_docs;
pub mod viewport;
