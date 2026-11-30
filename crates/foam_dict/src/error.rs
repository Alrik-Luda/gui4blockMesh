//! Parse errors with source positions.

use std::fmt;

/// What went wrong while parsing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// A `"` string was not closed.
    UnterminatedString,
    /// A `/* ... */` comment was not closed.
    UnterminatedComment,
    /// A `#{ ... #}` code block was not closed.
    UnterminatedCodeBlock,
    /// A token appeared where it is not allowed; holds the token text.
    UnexpectedToken(String),
    /// The input ended inside a list or dictionary.
    UnexpectedEnd,
    /// An entry was not terminated by `;`; holds the entry keyword.
    MissingSemicolon(String),
    /// Lists or dictionaries are nested deeper than the supported limit.
    NestingTooDeep,
}

/// A parse error with a 1-based line and column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// The kind of error.
    pub kind: ParseErrorKind,
    /// 1-based line number.
    pub line: usize,
    /// 1-based column number.
    pub column: usize,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match &self.kind {
            ParseErrorKind::UnterminatedString => "unterminated string".to_string(),
            ParseErrorKind::UnterminatedComment => "unterminated comment".to_string(),
            ParseErrorKind::UnterminatedCodeBlock => "unterminated #{ code block".to_string(),
            ParseErrorKind::UnexpectedToken(t) => format!("unexpected token `{t}`"),
            ParseErrorKind::UnexpectedEnd => "unexpected end of input".to_string(),
            ParseErrorKind::MissingSemicolon(k) => format!("entry `{k}` is missing a `;`"),
            ParseErrorKind::NestingTooDeep => "nesting too deep".to_string(),
        };
        write!(f, "line {}, column {}: {what}", self.line, self.column)
    }
}

impl std::error::Error for ParseError {}
