//! Tokeniser: turns text into tokens and drops comments.

use crate::error::{ParseError, ParseErrorKind};

/// Token payload.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TokenKind {
    Word(String),
    Str(String),
    Code(String),
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semicolon,
}

/// A token with its 1-based source position.
#[derive(Clone, Debug)]
pub(crate) struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
}

/// Tokenisation result.
pub(crate) struct Lexed {
    pub tokens: Vec<Token>,
    pub n_comments_dropped: usize,
    pub end_line: usize,
    pub end_column: usize,
}

/// True for comments that carry no content of their own: the OpenFOAM file banner
/// (`/*--- ... OpenFOAM ... ---*/`) and rules such as `// * * * //` or `// ---- //`. The
/// writer puts its own banner back, so these are not counted as dropped.
fn is_banner_comment(comment: &str) -> bool {
    let inner = if let Some(line) = comment.strip_prefix("//") {
        line
    } else {
        comment
            .strip_prefix("/*")
            .and_then(|c| c.strip_suffix("*/"))
            .unwrap_or(comment)
    };
    let is_rule = inner
        .chars()
        .all(|c| c.is_whitespace() || matches!(c, '*' | '-' | '=' | '/' | '\\' | '|'));
    let is_file_banner =
        comment.starts_with("/*") && inner.starts_with('-') && inner.contains("OpenFOAM");
    is_rule || is_file_banner
}

/// The openfoam.com directive whose braced form, `#eval{ expression }`, is read as one string,
/// the same as `#eval "expression"`.
pub(crate) const EVAL_DIRECTIVE: &str = "#eval";

/// Returns true for characters that end a bare word.
fn is_word_terminator(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '(' | ')' | '{' | '}' | '[' | ']' | ';')
}

/// Splits `source` into tokens; comments are skipped and counted.
pub(crate) fn tokenize(source: &str) -> Result<Lexed, ParseError> {
    let mut lexer = Lexer {
        chars: source.chars().collect(),
        i: 0,
        line: 1,
        column: 1,
        tokens: Vec::new(),
        n_comments_dropped: 0,
        is_eval_body_next: false,
    };
    while lexer.i < lexer.chars.len() {
        lexer.read_next()?;
    }
    Ok(Lexed {
        tokens: lexer.tokens,
        n_comments_dropped: lexer.n_comments_dropped,
        end_line: lexer.line,
        end_column: lexer.column,
    })
}

/// A 1-based line and column.
type Place = (usize, usize);

/// The text being split and how far it has been read.
struct Lexer {
    chars: Vec<char>,
    /// The next character.
    i: usize,
    line: usize,
    column: usize,
    tokens: Vec<Token>,
    n_comments_dropped: usize,
    /// After `#eval` (and an optional field size), a `{` opens the expression, not a
    /// dictionary.
    is_eval_body_next: bool,
}

impl Lexer {
    /// The character `ahead` places after the next one.
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.i + ahead).copied()
    }

    /// True if the text goes on with `text`.
    fn is_at(&self, text: &str) -> bool {
        (text.chars().enumerate()).all(|(n, c)| self.peek(n) == Some(c))
    }

    /// Takes the next character, if there is one.
    fn take(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        if c == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        self.i += 1;
        Some(c)
    }

    /// Passes over `n` characters.
    fn skip(&mut self, n: usize) {
        for _ in 0..n {
            self.take();
        }
    }

    fn place(&self) -> Place {
        (self.line, self.column)
    }

    fn push(&mut self, kind: TokenKind, (line, column): Place) {
        self.tokens.push(Token { kind, line, column });
    }

    /// Reads white space, a comment or a token.
    fn read_next(&mut self) -> Result<(), ParseError> {
        let start = self.place();
        let Some(c) = self.peek(0) else {
            return Ok(());
        };
        if c.is_whitespace() {
            self.skip(1);
            return Ok(());
        }
        if self.is_at("//") || self.is_at("/*") {
            return self.read_comment();
        }
        let is_eval_body_waiting = std::mem::take(&mut self.is_eval_body_next);
        if c == '{' && is_eval_body_waiting {
            self.skip(1);
            let body_start = self.place();
            let body = self.expression(false, start)?;
            self.push(TokenKind::Str(body), body_start);
        } else if self.is_at("${{") {
            // `${{ expression }}`, the openfoam.com shorthand for `#eval{ expression }`.
            self.skip(3);
            let body_start = self.place();
            let body = self.expression(true, start)?;
            self.push(TokenKind::Word(EVAL_DIRECTIVE.to_string()), start);
            self.push(TokenKind::Str(body), body_start);
        } else if c == '"' {
            self.skip(1);
            let text = self.string(start)?;
            self.push(TokenKind::Str(text), start);
        } else if self.is_at("#{") {
            self.skip(2);
            let code = self.up_to("#}", ParseErrorKind::UnterminatedCodeBlock, start)?;
            self.push(TokenKind::Code(code), start);
        } else if let Some(kind) = sign(c) {
            self.skip(1);
            self.push(kind, start);
        } else {
            let word = self.word();
            self.is_eval_body_next = word == EVAL_DIRECTIVE
                || (is_eval_body_waiting && word.chars().all(|c| c.is_ascii_digit()));
            self.push(TokenKind::Word(word), start);
        }
        Ok(())
    }

    /// Passes over a comment and counts it if it says something.
    fn read_comment(&mut self) -> Result<(), ParseError> {
        let (first, start) = (self.i, self.place());
        let is_block = self.is_at("/*");
        self.skip(2);
        if is_block {
            self.up_to("*/", ParseErrorKind::UnterminatedComment, start)?;
        } else {
            while self.peek(0).is_some_and(|c| c != '\n') {
                self.skip(1);
            }
        }
        let comment: String = self.chars[first..self.i].iter().collect();
        if !is_banner_comment(&comment) {
            self.n_comments_dropped += 1;
        }
        Ok(())
    }

    /// The text up to `end`, which is passed over; `problem` at `start` if it never comes.
    fn up_to(
        &mut self,
        end: &str,
        problem: ParseErrorKind,
        start: Place,
    ) -> Result<String, ParseError> {
        let mut text = String::new();
        while !self.is_at(end) {
            let Some(c) = self.take() else {
                return Err(error_at(problem, start));
            };
            text.push(c);
        }
        self.skip(end.chars().count());
        Ok(text)
    }

    /// An expression up to the brace that closes it (two of them with `is_double`), which is
    /// passed over. Braces inside it come in pairs.
    fn expression(&mut self, is_double: bool, start: Place) -> Result<String, ParseError> {
        let end = if is_double { "}}" } else { "}" };
        let mut depth = 0usize;
        let mut body = String::new();
        while !(depth == 0 && self.is_at(end)) {
            let Some(c) = self.take() else {
                return Err(error_at(ParseErrorKind::UnexpectedEnd, start));
            };
            match c {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
            body.push(c);
        }
        self.skip(end.len());
        Ok(body)
    }

    /// The rest of a string whose opening quote was read; `\"` in it is a quote.
    fn string(&mut self, start: Place) -> Result<String, ParseError> {
        let mut text = String::new();
        loop {
            if self.is_at("\\\"") {
                self.skip(1);
            } else if self.is_at("\"") {
                self.skip(1);
                return Ok(text);
            }
            let Some(c) = self.take() else {
                return Err(error_at(ParseErrorKind::UnterminatedString, start));
            };
            text.push(c);
        }
    }

    /// A bare word. `${name}` in it keeps its braces.
    fn word(&mut self) -> String {
        let mut word = String::new();
        while let Some(c) = self.peek(0) {
            if c == '{' && word.ends_with('$') {
                while let Some(c) = self.take() {
                    word.push(c);
                    if c == '}' {
                        break;
                    }
                }
                continue;
            }
            let is_comment = !word.is_empty() && (self.is_at("//") || self.is_at("/*"));
            if is_word_terminator(c) || is_comment {
                break;
            }
            word.push(c);
            self.skip(1);
        }
        word
    }
}

fn error_at(kind: ParseErrorKind, (line, column): Place) -> ParseError {
    ParseError { kind, line, column }
}

/// The token of a sign that stands for itself.
fn sign(c: char) -> Option<TokenKind> {
    Some(match c {
        '(' => TokenKind::LParen,
        ')' => TokenKind::RParen,
        '{' => TokenKind::LBrace,
        '}' => TokenKind::RBrace,
        '[' => TokenKind::LBracket,
        ']' => TokenKind::RBracket,
        ';' => TokenKind::Semicolon,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dollar_brace_brace_form_reads_as_eval() {
        let lexed = tokenize("a ${{ ${b}*2 }};\nc (${{1}} 0 0);").unwrap();
        let kinds: Vec<&TokenKind> = lexed.tokens.iter().map(|t| &t.kind).collect();
        assert_eq!(kinds[1], &TokenKind::Word("#eval".into()));
        assert_eq!(kinds[2], &TokenKind::Str(" ${b}*2 ".into()));
        assert_eq!(kinds[3], &TokenKind::Semicolon);
        assert_eq!(kinds[7], &TokenKind::Str("1".into()));
        assert!(tokenize("a ${{ 1 + 2 ;").is_err());
    }

    #[test]
    fn the_braced_eval_form_is_one_string() {
        let lexed = tokenize("a #eval{ 2*(1 + {3}) } ;\nb #eval {\n  pi()\n};").unwrap();
        let kinds: Vec<&TokenKind> = lexed.tokens.iter().map(|t| &t.kind).collect();
        assert_eq!(kinds[2], &TokenKind::Str(" 2*(1 + {3}) ".into()));
        assert_eq!(kinds[3], &TokenKind::Semicolon);
        assert_eq!(kinds[6], &TokenKind::Str("\n  pi()\n".into()));
        assert!(
            tokenize("a #eval{ 1 + 2 ;").is_err(),
            "an open brace is reported"
        );
    }

    #[test]
    fn comments_are_dropped_and_counted() {
        let lexed = tokenize("a // x\n/* y\nz */ b;").unwrap();
        assert_eq!(lexed.n_comments_dropped, 2);
        assert_eq!(lexed.tokens.len(), 3);
    }

    #[test]
    fn the_openfoam_banner_and_rules_are_not_counted_as_dropped_comments() {
        let banner = "/*--------------------------------*- C++ -*----------------------------------*\\\n  =========                 |\n  \\\\      /  F ield         | OpenFOAM: The Open Source CFD Toolbox\n\\*---------------------------------------------------------------------------*/\n";
        let text = format!("{banner}// * * * * * //\na 1;\n// inlet section\n// ************ //\n");
        let lexed = tokenize(&text).unwrap();
        assert_eq!(
            lexed.n_comments_dropped, 1,
            "only `// inlet section` has content"
        );
    }

    #[test]
    fn positions_are_one_based() {
        let lexed = tokenize("a\n  b").unwrap();
        assert_eq!((lexed.tokens[1].line, lexed.tokens[1].column), (2, 3));
    }

    #[test]
    fn braced_macro_reference_stays_one_word() {
        let lexed = tokenize("a ${x}y;").unwrap();
        assert_eq!(lexed.tokens.len(), 3);
        assert_eq!(lexed.tokens[1].kind, TokenKind::Word("${x}y".into()));
    }

    #[test]
    fn unterminated_string_reports_its_start() {
        let err = tokenize("x \"abc").err().unwrap();
        assert_eq!(err.kind, ParseErrorKind::UnterminatedString);
        assert_eq!((err.line, err.column), (1, 3));
    }
}
