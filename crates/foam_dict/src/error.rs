//! Parse errors with source positions.

use std::fmt;
use text_src::{Message, ReportId, report};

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

impl ParseErrorKind {
    /// What went wrong, as a message.
    pub fn message(&self) -> Message<ReportId> {
        match self {
            ParseErrorKind::UnterminatedString => {
                Message::new(report::import::syntax::UNTERMINATED_STRING)
            }
            ParseErrorKind::UnterminatedComment => {
                Message::new(report::import::syntax::UNTERMINATED_COMMENT)
            }
            ParseErrorKind::UnterminatedCodeBlock => {
                Message::new(report::import::syntax::UNTERMINATED_CODE_BLOCK)
            }
            ParseErrorKind::UnexpectedToken(t) => {
                Message::new(report::import::syntax::UNEXPECTED_TOKEN).with("token", t)
            }
            ParseErrorKind::UnexpectedEnd => Message::new(report::import::syntax::UNEXPECTED_END),
            ParseErrorKind::MissingSemicolon(k) => {
                Message::new(report::import::syntax::MISSING_SEMICOLON).with("keyword", k)
            }
            ParseErrorKind::NestingTooDeep => {
                Message::new(report::import::syntax::NESTING_TOO_DEEP)
            }
        }
    }
}

impl ParseError {
    /// The error with its position, as a message.
    pub fn message(&self) -> Message<ReportId> {
        Message::new(report::import::syntax::AT_POSITION)
            .with("line", self.line)
            .with("column", self.column)
            .with_text("problem", self.kind.message())
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message().resolve())
    }
}

impl std::error::Error for ParseError {}
