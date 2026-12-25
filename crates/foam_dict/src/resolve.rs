//! Macro resolution: expands `$var`, `${var}`, `$:abs.path`, `$sub;`, `#include`, `#calc` and
//! the openfoam.com `#eval` (in the forms `#eval "..."`, `#eval{ ... }`, `#eval #{ ... #}` and
//! `${{ ... }}`, with `$[name]` and `$[(type)name]` variables). Expressions may give a number,
//! a vector (written as a list of three numbers) or a boolean (written `true` / `false`); a
//! variable holding a point is used in an expression as `vector(x, y, z)`.
//!
//! The resolver reads macros and never writes them: the result is a plain dictionary with all
//! supported macros replaced by their values. Unsupported constructs (`#codeStream`, `#if`,
//! `#includeEtc`, ...) are reported as [`Diagnostic`]s and left unexpanded.
//!
//! # Variable lookup
//!
//! * `$name` / `${name}`: searched in the current dictionary, then each enclosing one.
//! * `$a.b.c`: `a` is searched as above, then `b` and `c` inside it.
//! * `$:a.b`: absolute, starting at the top-level dictionary.
//! * `$.name`: the current dictionary only; each further leading `.` goes one level up.
//! * `$sub;` as an entry: merges the entries of dictionary `sub` into the current one.
//!
//! The latest definition of a keyword wins.

use crate::calc::{ExprValue, Numbers, evaluate};
use crate::includes::{IncludeError, IncludeResolver};
use crate::lexer::EVAL_DIRECTIVE;
use crate::parser::parse;
use crate::value::{Dict, Entry, Value};
use text_src::{Message, ReportId, report};

/// Maximum depth of nested `#include`s.
const MAX_INCLUDE_DEPTH: usize = 32;

/// What kind of problem the resolver found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiagnosticKind {
    /// `$name` refers to something that is not defined.
    UndefinedVariable,
    /// A directive or macro form that gui4blockMesh does not evaluate.
    UnsupportedDirective,
    /// An `#include` could not be read or parsed.
    IncludeFailed,
    /// An `#include` names a file that does not exist (tutorials often create it in their
    /// run script before blockMesh runs).
    IncludeNotFound,
    /// An `#include` includes itself, directly or indirectly.
    IncludeCycle,
    /// `#include`s are nested too deeply.
    IncludeTooDeep,
    /// A `#calc` or `#eval` expression could not be evaluated.
    CalcFailed,
}

/// A problem found while resolving, with a human-readable message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Machine-readable kind.
    pub kind: DiagnosticKind,
    /// Message naming the offending variable, directive or file.
    pub message: Message<ReportId>,
}

/// The result of resolving a dictionary.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    /// The dictionary with supported macros expanded.
    pub dict: Dict,
    /// Everything that could not be resolved.
    pub diagnostics: Vec<Diagnostic>,
    /// Comments dropped while parsing the top-level text (0 when built by [`resolve`]).
    pub n_comments_dropped: usize,
}

/// Resolves all supported macros in `dict`.
pub fn resolve(dict: &Dict, includes: &dyn IncludeResolver) -> Resolved {
    let mut context = Context {
        includes,
        diagnostics: Vec::new(),
        include_stack: Vec::new(),
    };
    let mut scopes = vec![Dict::default()];
    context.resolve_entries(&dict.entries, &mut scopes);
    Resolved {
        dict: scopes.pop().unwrap_or_default(),
        diagnostics: context.diagnostics,
        n_comments_dropped: 0,
    }
}

/// Parses `source` and resolves its macros in one step.
///
/// # Errors
/// Returns the parse error of the top-level text. Problems in included files become diagnostics.
pub fn parse_resolved(
    source: &str,
    includes: &dyn IncludeResolver,
) -> Result<Resolved, crate::ParseError> {
    let parsed = parse(source)?;
    let mut resolved = resolve(&parsed.dict, includes);
    resolved.n_comments_dropped = parsed.n_comments_dropped;
    Ok(resolved)
}

/// What a variable lookup found.
enum Found {
    Values(Vec<Value>),
    Dict(Dict),
}

struct Context<'a> {
    includes: &'a dyn IncludeResolver,
    diagnostics: Vec<Diagnostic>,
    include_stack: Vec<String>,
}

impl Context<'_> {
    fn report(&mut self, kind: DiagnosticKind, message: Message<ReportId>) {
        self.diagnostics.push(Diagnostic { kind, message });
    }

    /// Resolves `entries` into the innermost scope of `scopes`.
    fn resolve_entries(&mut self, entries: &[Entry], scopes: &mut Vec<Dict>) {
        for entry in entries {
            match entry {
                Entry::Directive { name, args } => self.handle_directive(name, args, scopes),
                Entry::Dict { keyword, dict } => {
                    scopes.push(Dict::default());
                    self.resolve_entries(&dict.entries, scopes);
                    let inner = scopes.pop().unwrap_or_default();
                    push_entry(
                        scopes,
                        Entry::Dict {
                            keyword: keyword.clone(),
                            dict: inner,
                        },
                    );
                }
                Entry::Values { keyword, values }
                    if keyword.starts_with('$') && values.is_empty() =>
                {
                    let name = keyword
                        .trim_start_matches('$')
                        .trim_matches(|c| c == '{' || c == '}');
                    match lookup(name, scopes) {
                        Some(Found::Dict(dict)) => {
                            for merged in dict.entries {
                                push_entry(scopes, merged);
                            }
                        }
                        _ => self.report(
                            DiagnosticKind::UndefinedVariable,
                            Message::new(report::import::macros::NOT_A_DICTIONARY)
                                .with("keyword", keyword),
                        ),
                    }
                }
                Entry::Values { keyword, values } => {
                    let expanded = self.expand_values(values, scopes);
                    push_entry(
                        scopes,
                        Entry::Values {
                            keyword: keyword.clone(),
                            values: expanded,
                        },
                    );
                }
            }
        }
    }

    fn handle_directive(&mut self, name: &str, args: &[Value], scopes: &mut Vec<Dict>) {
        match name {
            "#include" | "#includeIfPresent" => {
                let Some(path) = args.first().and_then(text_of) else {
                    self.report(
                        DiagnosticKind::IncludeFailed,
                        Message::new(report::import::macros::FILE_NAME_MISSING).with("name", name),
                    );
                    return;
                };
                let path = self.expand_string(&path, false, scopes);
                self.include_file(&path, name == "#includeIfPresent", scopes);
            }
            "#inputMode" => {}
            _ => self.report(
                DiagnosticKind::UnsupportedDirective,
                Message::new(report::import::macros::DIRECTIVE_IGNORED).with("name", name),
            ),
        }
    }

    /// Reads an included file whose text stands inside a value (for example inside a list) and
    /// returns its expanded values.
    fn include_values(
        &mut self,
        path: &str,
        is_optional: bool,
        scopes: &mut Vec<Dict>,
    ) -> Vec<Value> {
        let text = match self.includes.read_include(path) {
            Ok(text) => text,
            Err(IncludeError::NotFound) if is_optional => return Vec::new(),
            Err(IncludeError::NotFound) => {
                self.report(
                    DiagnosticKind::IncludeNotFound,
                    Message::new(report::import::macros::INCLUDE_NOT_FOUND).with("path", path),
                );
                return Vec::new();
            }
            Err(IncludeError::Other(reason)) => {
                self.report(
                    DiagnosticKind::IncludeFailed,
                    Message::new(report::import::macros::INCLUDE_FAILED)
                        .with("path", path)
                        .with("reason", reason),
                );
                return Vec::new();
            }
        };
        match parse(&format!("included {text}\n;")) {
            Ok(output) => {
                let values = output.dict.find_values("included").unwrap_or(&[]).to_vec();
                self.expand_values(&values, scopes)
            }
            Err(error) => {
                self.report(
                    DiagnosticKind::IncludeFailed,
                    Message::new(report::import::macros::INCLUDE_UNPARSABLE)
                        .with("path", path)
                        .with_text("reason", error.message()),
                );
                Vec::new()
            }
        }
    }

    fn include_file(&mut self, path: &str, is_optional: bool, scopes: &mut Vec<Dict>) {
        if self.include_stack.iter().any(|p| p == path) {
            self.report(
                DiagnosticKind::IncludeCycle,
                Message::new(report::import::macros::INCLUDES_ITSELF).with("path", path),
            );
            return;
        }
        if self.include_stack.len() >= MAX_INCLUDE_DEPTH {
            self.report(
                DiagnosticKind::IncludeTooDeep,
                Message::new(report::import::macros::INCLUDE_TOO_DEEP).with("path", path),
            );
            return;
        }
        let text = match self.includes.read_include(path) {
            Ok(text) => text,
            Err(IncludeError::NotFound) if is_optional => return,
            Err(IncludeError::NotFound) => {
                self.report(
                    DiagnosticKind::IncludeNotFound,
                    Message::new(report::import::macros::INCLUDE_NOT_FOUND).with("path", path),
                );
                return;
            }
            Err(IncludeError::Other(reason)) => {
                self.report(
                    DiagnosticKind::IncludeFailed,
                    Message::new(report::import::macros::INCLUDE_FAILED)
                        .with("path", path)
                        .with("reason", reason),
                );
                return;
            }
        };
        match parse(&text) {
            Ok(parsed) => {
                self.include_stack.push(path.to_string());
                self.resolve_entries(&parsed.dict.entries, scopes);
                self.include_stack.pop();
            }
            Err(error) => {
                self.report(
                    DiagnosticKind::IncludeFailed,
                    Message::new(report::import::macros::INCLUDE_FAILED)
                        .with("path", path)
                        .with_text("reason", error.message()),
                );
            }
        }
    }

    /// Expands macros in a value sequence; variable references may splice several values.
    fn expand_values(&mut self, values: &[Value], scopes: &mut Vec<Dict>) -> Vec<Value> {
        let mut out = Vec::new();
        let mut index = 0;
        while index < values.len() {
            match &values[index] {
                Value::Word(word) if word == "#calc" || word == EVAL_DIRECTIVE => {
                    index += 1;
                    let is_eval = word == EVAL_DIRECTIVE;
                    let expression = match values.get(index) {
                        Some(Value::Str(expression)) => Some(expression),
                        Some(Value::Verbatim(expression)) if is_eval => Some(expression),
                        _ => None,
                    };
                    let Some(expression) = expression else {
                        let message = Message::new(if is_eval {
                            report::import::macros::EVAL_UNQUOTED
                        } else {
                            report::import::macros::CALC_UNQUOTED
                        });
                        self.report(DiagnosticKind::UnsupportedDirective, message);
                        out.push(Value::Word(word.clone()));
                        continue;
                    };
                    let prepared = if is_eval {
                        eval_expression_text(expression)
                    } else {
                        expression.clone()
                    };
                    let expanded = self.expand_string(&prepared, true, scopes);
                    let numbers = if is_eval {
                        Numbers::Decimal
                    } else {
                        Numbers::Cpp
                    };
                    match evaluate(&expanded, numbers) {
                        Ok(result) => out.push(expression_value(result, numbers)),
                        Err(reason) => {
                            self.report(
                                DiagnosticKind::CalcFailed,
                                Message::new(report::import::macros::CALC_FAILED)
                                    .with("word", word)
                                    .with("expression", expression.trim())
                                    .with_text("reason", reason),
                            );
                            out.push(Value::Word(word.clone()));
                            out.push(values[index].clone());
                        }
                    }
                }
                Value::Word(word) if word == "#neg" => {
                    index += 1;
                    let operand = self.expand_values(
                        &values[index.min(values.len())..(index + 1).min(values.len())],
                        scopes,
                    );
                    match operand.as_slice() {
                        [Value::Int(i)] => out.push(Value::Int(-i)),
                        [Value::Float(f)] => out.push(Value::Float(-f)),
                        _ => {
                            self.report(
                                DiagnosticKind::UnsupportedDirective,
                                Message::new(report::import::macros::NEG_NEEDS_NUMBER),
                            );
                            out.push(Value::Word(word.clone()));
                            out.extend(operand);
                        }
                    }
                }
                Value::Word(word) if word == "#include" || word == "#includeIfPresent" => {
                    index += 1;
                    let is_optional = word == "#includeIfPresent";
                    match values.get(index) {
                        Some(Value::Str(path)) => {
                            let path = self.expand_string(path, false, scopes);
                            out.extend(self.include_values(&path, is_optional, scopes));
                        }
                        _ => {
                            self.report(
                                DiagnosticKind::IncludeFailed,
                                Message::new(report::import::macros::QUOTED_FILE_MISSING)
                                    .with("word", word),
                            );
                            continue;
                        }
                    }
                }
                Value::Word(word) if word.starts_with('#') => {
                    self.report(
                        DiagnosticKind::UnsupportedDirective,
                        Message::new(report::import::macros::UNEXPANDED).with("word", word),
                    );
                    out.push(Value::Word(word.clone()));
                }
                Value::Word(word) => match macro_name(word) {
                    Some(name) => match lookup(name, scopes) {
                        Some(Found::Values(found)) => out.extend(found),
                        Some(Found::Dict(dict)) => out.push(Value::Dict(dict)),
                        None => {
                            self.report(
                                DiagnosticKind::UndefinedVariable,
                                Message::new(report::import::macros::UNDEFINED).with("word", word),
                            );
                            out.push(Value::Word(word.clone()));
                        }
                    },
                    None => out.push(Value::Word(word.clone())),
                },
                Value::Str(text) => {
                    let expanded = self.expand_string(text, false, scopes);
                    out.push(Value::Str(expanded));
                }
                Value::List(items) => out.push(Value::List(self.expand_values(items, scopes))),
                Value::Square(items) => out.push(Value::Square(self.expand_values(items, scopes))),
                Value::Dict(dict) => {
                    scopes.push(Dict::default());
                    self.resolve_entries(&dict.entries, scopes);
                    out.push(Value::Dict(scopes.pop().unwrap_or_default()));
                }
                other => out.push(other.clone()),
            }
            index += 1;
        }
        out
    }

    /// Replaces `$name` and `${name}` inside text when the variable holds a single value.
    ///
    /// Undefined names stay as written (they may be environment variables such as `$FOAM_CASE`);
    /// they are reported only when `is_reporting` is set.
    fn expand_string(&mut self, text: &str, is_reporting: bool, scopes: &[Dict]) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] != '$' {
                out.push(chars[i]);
                i += 1;
                continue;
            }
            // `$<scalar>name` and `$<scalar>{name}` (typed variables): the type is skipped, but
            // a typed variable may hold a number with a unit, such as `45 [deg]`.
            let is_typed = chars.get(i + 1) == Some(&'<');
            let name_start = if is_typed {
                match chars[i + 2..].iter().position(|c| *c == '>') {
                    Some(end) => i + 3 + end,
                    None => i + 1,
                }
            } else {
                i + 1
            };
            let (name, next) = if chars.get(name_start) == Some(&'{') {
                match chars[name_start + 1..].iter().position(|c| *c == '}') {
                    Some(end) => (
                        chars[name_start + 1..name_start + 1 + end]
                            .iter()
                            .collect::<String>(),
                        name_start + 2 + end,
                    ),
                    None => (String::new(), i + 1),
                }
            } else {
                let mut j = name_start;
                if chars.get(j) == Some(&'!') {
                    j += 1;
                }
                while j < chars.len()
                    && (chars[j].is_alphanumeric()
                        || chars[j] == '_'
                        || chars[j] == ':'
                        || (matches!(chars[j], '.' | '/')
                            && chars.get(j + 1).is_some_and(|c| c.is_alphanumeric())))
                {
                    j += 1;
                }
                // `/` is both a scope separator and division in `#calc`, and `.` both a scope
                // separator and component access (`$v.x()`): take the longest name that
                // resolves, dropping trailing `/segment`s and `.segment`s until one does.
                let mut end = j;
                loop {
                    let candidate: String = chars[name_start..end].iter().collect();
                    let shorter = candidate.rfind(['/', '.']).filter(|at| *at > 0);
                    if lookup(&candidate, scopes).is_some() || shorter.is_none() {
                        break;
                    }
                    end = name_start + candidate[..shorter.unwrap_or(0)].chars().count();
                }
                (chars[name_start..end].iter().collect::<String>(), end)
            };
            if name.is_empty() {
                out.push('$');
                i += 1;
                continue;
            }
            match lookup(&name, scopes) {
                Some(Found::Values(values))
                    if values.len() == 1 && text_of(&values[0]).is_some() =>
                {
                    let text = text_of(&values[0]).unwrap_or_default();
                    // Another type than the value's own converts it, as OpenFOAM's lookup does.
                    let kind: String = if is_typed {
                        chars[i + 2..name_start - 1].iter().collect()
                    } else {
                        String::new()
                    };
                    match (kind.as_str(), &values[0]) {
                        ("scalar", Value::Int(_)) | ("label", Value::Float(_)) => {
                            out.push_str(&format!("{kind}({text})"));
                        }
                        _ => out.push_str(&text),
                    }
                }
                Some(Found::Values(values))
                    if values.len() == 1 && vector_text(&values[0]).is_some() =>
                {
                    out.push_str(&vector_text(&values[0]).unwrap_or_default());
                }
                Some(Found::Values(values)) if is_typed && is_number_with_unit(&values) => {
                    match unit_factor(&values[1]) {
                        Some(factor) => {
                            let number = values[0].as_f64().unwrap_or_default() * factor;
                            out.push_str(&format!("{number:?}"));
                        }
                        None => {
                            if is_reporting {
                                self.report(
                                    DiagnosticKind::UnsupportedDirective,
                                    Message::new(report::import::macros::UNIT_NOT_CONVERTED)
                                        .with("name", name),
                                );
                            }
                            out.extend(&chars[i..next]);
                        }
                    }
                }
                found => {
                    if is_reporting {
                        let message = Message::new(if found.is_some() {
                            report::import::macros::VARIABLE_NOT_SINGLE
                        } else {
                            report::import::macros::VARIABLE_UNDEFINED
                        });
                        self.report(
                            DiagnosticKind::UndefinedVariable,
                            message.with("name", name),
                        );
                    }
                    out.extend(&chars[i..next]);
                }
            }
            i = next;
        }
        out
    }
}

/// An `#eval` expression as the `#calc` evaluator reads it: comments removed (openfoam.com
/// strips them too) and the variable forms `$[name]` and `$[(type)name]` written as `${name}`.
fn eval_expression_text(expression: &str) -> String {
    let chars: Vec<char> = expression.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        match (chars[i], chars.get(i + 1)) {
            ('/', Some('/')) => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            ('/', Some('*')) => {
                i += 2;
                while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                    i += 1;
                }
                i += 2;
                out.push(' ');
            }
            ('$', Some('[')) => match chars[i + 2..].iter().position(|c| *c == ']') {
                Some(length) => {
                    let inside: String = chars[i + 2..i + 2 + length].iter().collect();
                    let name = match inside.trim().strip_prefix('(') {
                        Some(typed) => typed.split_once(')').map_or("", |(_, name)| name),
                        None => inside.trim(),
                    };
                    out.push_str(&format!("${{{}}}", name.trim()));
                    i += length + 3;
                }
                None => {
                    out.push('$');
                    i += 1;
                }
            },
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Appends an entry to the innermost scope.
fn push_entry(scopes: &mut [Dict], entry: Entry) {
    if let Some(scope) = scopes.last_mut() {
        scope.entries.push(entry);
    }
}

/// Returns the variable name if `word` is exactly `$name` or `${name}`.
fn macro_name(word: &str) -> Option<&str> {
    if let Some(inner) = word.strip_prefix("${").and_then(|w| w.strip_suffix('}')) {
        return (!inner.is_empty()).then_some(inner);
    }
    let name = word.strip_prefix('$')?;
    let body = name.strip_prefix('!').unwrap_or(name);
    let is_valid = !body.is_empty()
        && body
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '/'));
    is_valid.then_some(name)
}

/// Text form of a scalar value, used for string substitution.
fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::Int(i) => Some(i.to_string()),
        Value::Float(f) => Some(format!("{f:?}")),
        Value::Word(s) | Value::Str(s) => Some(s.clone()),
        _ => None,
    }
}

/// True for a value written as a number followed by a unit, such as `45 [deg]`.
fn is_number_with_unit(values: &[Value]) -> bool {
    matches!(values, [number, Value::Square(_)] if number.as_f64().is_some())
}

/// Radians per degree, for `[deg]`.
const RADIANS_PER_DEGREE: f64 = std::f64::consts::PI / 180.0;

/// The factor that turns a number in this unit into SI, as OpenFOAM does when it reads a
/// typed value: `[deg]` becomes radians, `[rad]` and dimension sets such as
/// `[0 1 -1 0 0 0 0]` leave the number unchanged. Other units give `None`, so they are
/// reported rather than guessed.
fn unit_factor(unit: &Value) -> Option<f64> {
    let Value::Square(items) = unit else {
        return None;
    };
    match items.as_slice() {
        [Value::Word(word)] if word == "deg" => Some(RADIANS_PER_DEGREE),
        [Value::Word(word)] if word == "rad" => Some(1.0),
        numbers if !numbers.is_empty() && numbers.iter().all(|n| n.as_f64().is_some()) => Some(1.0),
        _ => None,
    }
}

/// An expression result as a dictionary value: a number, a list of three numbers, or the word
/// `true` / `false`.
fn expression_value(result: ExprValue, numbers: Numbers) -> Value {
    match result {
        ExprValue::Whole(number) => Value::Int(number),
        // OpenFOAM keeps a decimal result a decimal, also `3.0`: half of it is 1.5.
        ExprValue::Scalar(number) if numbers == Numbers::Cpp => Value::Float(number),
        ExprValue::Scalar(number) => number_value(number),
        ExprValue::Vector(v) => Value::List(v.iter().map(|c| number_value(*c)).collect()),
        ExprValue::Bool(b) => Value::Word(if b { "true" } else { "false" }.to_string()),
    }
}

/// A list of exactly three numbers (a point or a vector), as `vector(x, y, z)` for an
/// expression.
fn vector_text(value: &Value) -> Option<String> {
    let items = value.as_list()?;
    if items.len() != 3 {
        return None;
    }
    let numbers: Option<Vec<f64>> = items.iter().map(Value::as_f64).collect();
    let [x, y, z] = numbers?[..] else {
        return None;
    };
    Some(format!("vector({x:?}, {y:?}, {z:?})"))
}

/// The result of an `#eval`: a whole one becomes `Int` (so it works as a cell count), others
/// `Float`.
fn number_value(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() < 1.0e15 {
        Value::Int(number as i64)
    } else {
        Value::Float(number)
    }
}

/// Finds the latest entry named `keyword` directly inside `dict`.
fn find_latest<'a>(dict: &'a Dict, keyword: &str) -> Option<&'a Entry> {
    dict.entries
        .iter()
        .rev()
        .find(|e| e.keyword() == Some(keyword))
}

fn entry_to_found(entry: Option<Entry>) -> Option<Found> {
    match entry? {
        Entry::Values { values, .. } => Some(Found::Values(values)),
        Entry::Dict { dict, .. } => Some(Found::Dict(dict)),
        Entry::Directive { .. } => None,
    }
}

/// Looks up `name` (see the module docs for the syntax) in `scopes`, innermost first.
fn lookup(name: &str, scopes: &[Dict]) -> Option<Found> {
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
fn lookup_slashed(scope: &Dict, path: &str) -> Option<Found> {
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
fn lookup_relative_slashed(name: &str, scopes: &[Dict]) -> Option<Found> {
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
fn lookup_path(scope: &Dict, path: &str) -> Option<Found> {
    if let Some(entry) = find_latest(scope, path) {
        return entry_to_found(Some(entry.clone()));
    }
    let (head, rest) = path.split_once('.')?;
    match entry_to_found(find_latest(scope, head).cloned())? {
        Found::Dict(inner) => lookup_path(&inner, rest),
        Found::Values(_) => None,
    }
}
