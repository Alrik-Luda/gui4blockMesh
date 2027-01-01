//! Finding what a macro refers to.

use crate::value::{Dict, Entry, Value};

/// Finds the latest entry named `keyword` directly inside `dict`.
pub(super) fn find_latest<'a>(dict: &'a Dict, keyword: &str) -> Option<&'a Entry> {
    dict.entries
        .iter()
        .rev()
        .find(|e| e.keyword() == Some(keyword))
}

pub(super) fn entry_to_found(entry: Option<Entry>) -> Option<Found> {
    match entry? {
        Entry::Values { values, .. } => Some(Found::Values(values)),
        Entry::Dict { dict, .. } => Some(Found::Dict(dict)),
        Entry::Directive { .. } => None,
    }
}

/// Looks up `name` (see the module docs for the syntax) in `scopes`, innermost first.
pub(super) fn lookup(name: &str, scopes: &[Dict]) -> Option<Found> {
    if let Some(path) = name.strip_prefix('!') {
        return lookup_slashed(scopes.first()?, path);
    }
    if name.contains('/') {
        return lookup_relative_slashed(name, scopes);
    }
    if let Some(path) = name.strip_prefix(':') {
        return lookup_path(scopes.first()?, path);
    }
    if name.starts_with('.') {
        let n_dots = name.chars().take_while(|c| *c == '.').count();
        let scope = scopes.get(scopes.len().checked_sub(n_dots)?)?;
        return lookup_path(scope, &name[n_dots..]);
    }
    scopes
        .iter()
        .rev()
        .find_map(|scope| lookup_path(scope, name))
}

/// `a/b/c` inside one scope: each segment names a sub-dictionary, the last one the entry.
pub(super) fn lookup_slashed(scope: &Dict, path: &str) -> Option<Found> {
    let mut segments = path.split('/').filter(|s| !s.is_empty());
    let first = segments.next()?;
    let mut found = entry_to_found(find_latest(scope, first).cloned())?;
    for segment in segments {
        match found {
            Found::Dict(inner) => found = entry_to_found(find_latest(&inner, segment).cloned())?,
            Found::Values(_) => return None,
        }
    }
    Some(found)
}

/// `domain/xMin` or `../xMin`: leading `..` segments step out of the current scope, then the
/// first remaining segment is searched from the innermost scope outwards, as OpenFOAM does.
pub(super) fn lookup_relative_slashed(name: &str, scopes: &[Dict]) -> Option<Found> {
    let n_up = name.split('/').take_while(|s| *s == "..").count();
    let rest: Vec<&str> = name.split('/').skip(n_up).collect();
    let visible = scopes.len().checked_sub(n_up)?;
    let path = rest.join("/");
    scopes[..visible]
        .iter()
        .rev()
        .find_map(|scope| lookup_slashed(scope, &path))
}

/// Resolves a possibly dotted `path` inside one scope; a literal keyword match wins.
pub(super) fn lookup_path(scope: &Dict, path: &str) -> Option<Found> {
    if let Some(entry) = find_latest(scope, path) {
        return entry_to_found(Some(entry.clone()));
    }
    let (head, rest) = path.split_once('.')?;
    match entry_to_found(find_latest(scope, head).cloned())? {
        Found::Dict(inner) => lookup_path(&inner, rest),
        Found::Values(_) => None,
    }
}

/// What a variable lookup found.
pub(super) enum Found {
    Values(Vec<Value>),
    Dict(Dict),
}
