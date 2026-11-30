//! Include resolution: how `#include "name"` finds its text.
//!
//! `foam_dict` does no file I/O. Callers supply an [`IncludeResolver`]; `foam_io` provides one
//! that reads from the case directory, and tests use [`MemoryIncludes`].

use std::collections::HashMap;

/// Why an include could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IncludeError {
    /// No file of that name exists (`#includeIfPresent` ignores this).
    NotFound,
    /// Any other failure, with a human-readable reason.
    Other(String),
}

/// Supplies the text of included files.
pub trait IncludeResolver {
    /// Returns the text of the file `name`, as written in the `#include` directive.
    ///
    /// # Errors
    /// [`IncludeError::NotFound`] if the file does not exist, [`IncludeError::Other`] otherwise.
    fn read_include(&self, name: &str) -> Result<String, IncludeError>;
}

/// A resolver that finds nothing; every `#include` fails with [`IncludeError::NotFound`].
pub struct NoIncludes;

impl IncludeResolver for NoIncludes {
    fn read_include(&self, _name: &str) -> Result<String, IncludeError> {
        Err(IncludeError::NotFound)
    }
}

/// An in-memory resolver keyed by include name, for tests and embedded defaults.
#[derive(Default)]
pub struct MemoryIncludes {
    files: HashMap<String, String>,
}

impl MemoryIncludes {
    /// Creates an empty resolver.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a file and returns the resolver, for chaining.
    pub fn with_file(mut self, name: &str, text: &str) -> Self {
        self.files.insert(name.to_string(), text.to_string());
        self
    }
}

impl IncludeResolver for MemoryIncludes {
    fn read_include(&self, name: &str) -> Result<String, IncludeError> {
        self.files.get(name).cloned().ok_or(IncludeError::NotFound)
    }
}
