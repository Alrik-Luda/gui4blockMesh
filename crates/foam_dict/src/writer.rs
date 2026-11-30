//! Writes a [`Dict`] back to OpenFOAM dictionary text.
//!
//! Layout rule: a list that contains another list or a dictionary is written one item per line;
//! flat lists are written inline. The output is always valid OpenFOAM syntax, but does not try
//! to reproduce the original line grouping (block lines such as `hex (...) (...)` are split).
//! Dialect writers that need a specific layout build their own text.

use crate::value::{Dict, Entry, Value};

/// Spaces per indentation level.
const INDENT_WIDTH: usize = 4;

/// Writes `dict` as dictionary text, ending with a newline.
pub fn write(dict: &Dict) -> String {
    let mut out = String::new();
    write_entries(&mut out, dict, 0);
    out
}

fn indent(out: &mut String, level: usize) {
    out.push_str(&" ".repeat(level * INDENT_WIDTH));
}

/// Returns true if the value must be written over several lines.
fn is_multiline(value: &Value) -> bool {
    match value {
        Value::List(items) | Value::Square(items) => items
            .iter()
            .any(|i| matches!(i, Value::List(_) | Value::Dict(_) | Value::Square(_))),
        Value::Dict(_) => true,
        _ => false,
    }
}

/// Quotes a keyword when it cannot be written as a bare word.
fn format_keyword(keyword: &str) -> String {
    let needs_quotes = keyword.is_empty()
        || keyword
            .chars()
            .any(|c| c.is_whitespace() || "\"(){}[];".contains(c));
    if needs_quotes {
        format!("\"{}\"", keyword.replace('"', "\\\""))
    } else {
        keyword.to_string()
    }
}

fn write_entries(out: &mut String, dict: &Dict, level: usize) {
    for entry in &dict.entries {
        indent(out, level);
        match entry {
            Entry::Directive { name, args } => {
                out.push_str(name);
                for arg in args {
                    out.push(' ');
                    write_inline(out, arg);
                }
                out.push('\n');
            }
            Entry::Dict { keyword, dict } => {
                out.push_str(&format_keyword(keyword));
                out.push('\n');
                indent(out, level);
                write_block(out, dict, level);
                out.push('\n');
            }
            Entry::Values { keyword, values } => {
                out.push_str(&format_keyword(keyword));
                if values.iter().any(is_multiline) {
                    for value in values {
                        if is_multiline(value) {
                            out.push('\n');
                            indent(out, level);
                            write_multiline(out, value, level);
                        } else {
                            out.push(' ');
                            write_inline(out, value);
                        }
                    }
                } else {
                    for value in values {
                        out.push(' ');
                        write_inline(out, value);
                    }
                }
                out.push_str(";\n");
            }
        }
    }
}

/// Writes `{ entries }`; the cursor is already indented to `level`.
fn write_block(out: &mut String, dict: &Dict, level: usize) {
    out.push_str("{\n");
    write_entries(out, dict, level + 1);
    indent(out, level);
    out.push('}');
}

/// Writes a multi-line value whose opening bracket is already positioned at `level`.
fn write_multiline(out: &mut String, value: &Value, level: usize) {
    match value {
        Value::Dict(dict) => write_block(out, dict, level),
        Value::List(items) | Value::Square(items) => {
            let (open, close) = if matches!(value, Value::List(_)) {
                ('(', ')')
            } else {
                ('[', ']')
            };
            out.push(open);
            out.push('\n');
            for item in items {
                indent(out, level + 1);
                if is_multiline(item) {
                    write_multiline(out, item, level + 1);
                } else {
                    write_inline(out, item);
                }
                out.push('\n');
            }
            indent(out, level);
            out.push(close);
        }
        other => write_inline(out, other),
    }
}

/// Writes a value on one line (a dictionary falls back to a block at indent level 0).
fn write_inline(out: &mut String, value: &Value) {
    match value {
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Float(f) => out.push_str(&format!("{f:?}")),
        Value::Word(w) => out.push_str(w),
        Value::Str(s) => {
            out.push('"');
            out.push_str(&s.replace('"', "\\\""));
            out.push('"');
        }
        Value::Verbatim(code) => {
            out.push_str("#{");
            out.push_str(code);
            out.push_str("#}");
        }
        Value::List(items) | Value::Square(items) => {
            let (open, close) = if matches!(value, Value::List(_)) {
                ('(', ')')
            } else {
                ('[', ']')
            };
            out.push(open);
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write_inline(out, item);
            }
            out.push(close);
        }
        Value::Dict(dict) => write_block(out, dict, 0),
    }
}
