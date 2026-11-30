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
    let chars: Vec<char> = source.chars().collect();
    let (mut i, mut line, mut column) = (0usize, 1usize, 1usize);
    let mut tokens = Vec::new();
    let mut n_comments_dropped = 0;
    // After `#eval` (and an optional field size), a `{` opens the expression, not a dictionary.
    let mut is_eval_body_next = false;

    // Advances one character, tracking the position.
    macro_rules! advance {
        () => {{
            if chars[i] == '\n' {
                line += 1;
                column = 1;
            } else {
                column += 1;
            }
            i += 1;
        }};
    }
    let error_at = |kind, line, column| ParseError { kind, line, column };

    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let (start_line, start_column) = (line, column);
        let is_token_start =
            !(c.is_whitespace() || (c == '/' && matches!(next, Some('/') | Some('*'))));
        let is_eval_body_waiting = is_token_start && std::mem::take(&mut is_eval_body_next);
        if c.is_whitespace() {
            advance!();
        } else if c == '/' && next == Some('/') {
            let start = i;
            while i < chars.len() && chars[i] != '\n' {
                advance!();
            }
            let comment: String = chars[start..i].iter().collect();
            if !is_banner_comment(&comment) {
                n_comments_dropped += 1;
            }
        } else if c == '/' && next == Some('*') {
            let start = i;
            advance!();
            advance!();
            loop {
                if i >= chars.len() {
                    return Err(error_at(
                        ParseErrorKind::UnterminatedComment,
                        start_line,
                        start_column,
                    ));
                }
                if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    advance!();
                    advance!();
                    break;
                }
                advance!();
            }
            let comment: String = chars[start..i].iter().collect();
            if !is_banner_comment(&comment) {
                n_comments_dropped += 1;
            }
        } else if c == '{' && is_eval_body_waiting {
            advance!();
            let (body_line, body_column) = (line, column);
            let mut depth = 1usize;
            let mut body = String::new();
            loop {
                let Some(&ch) = chars.get(i) else {
                    return Err(error_at(
                        ParseErrorKind::UnexpectedEnd,
                        start_line,
                        start_column,
                    ));
                };
                advance!();
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                body.push(ch);
            }
            tokens.push(Token {
                kind: TokenKind::Str(body),
                line: body_line,
                column: body_column,
            });
        } else if c == '$' && next == Some('{') && chars.get(i + 2) == Some(&'{') {
            // `${{ expression }}`, the openfoam.com shorthand for `#eval{ expression }`.
            advance!();
            advance!();
            advance!();
            let (body_line, body_column) = (line, column);
            let mut depth = 0usize;
            let mut body = String::new();
            loop {
                let Some(&ch) = chars.get(i) else {
                    return Err(error_at(
                        ParseErrorKind::UnexpectedEnd,
                        start_line,
                        start_column,
                    ));
                };
                if ch == '}' && depth == 0 && chars.get(i + 1) == Some(&'}') {
                    advance!();
                    advance!();
                    break;
                }
                match ch {
                    '{' => depth += 1,
                    '}' => depth = depth.saturating_sub(1),
                    _ => {}
                }
                body.push(ch);
                advance!();
            }
            tokens.push(Token {
                kind: TokenKind::Word(EVAL_DIRECTIVE.to_string()),
                line: start_line,
                column: start_column,
            });
            tokens.push(Token {
                kind: TokenKind::Str(body),
                line: body_line,
                column: body_column,
            });
        } else if c == '"' {
            advance!();
            let mut text = String::new();
            loop {
                if i >= chars.len() {
                    return Err(error_at(
                        ParseErrorKind::UnterminatedString,
                        start_line,
                        start_column,
                    ));
                }
                if chars[i] == '\\' && chars.get(i + 1) == Some(&'"') {
                    text.push('"');
                    advance!();
                    advance!();
                } else if chars[i] == '"' {
                    advance!();
                    break;
                } else {
                    text.push(chars[i]);
                    advance!();
                }
            }
            tokens.push(Token {
                kind: TokenKind::Str(text),
                line: start_line,
                column: start_column,
            });
        } else if c == '#' && next == Some('{') {
            advance!();
            advance!();
            let mut text = String::new();
            loop {
                if i >= chars.len() {
                    return Err(error_at(
                        ParseErrorKind::UnterminatedCodeBlock,
                        start_line,
                        start_column,
                    ));
                }
                if chars[i] == '#' && chars.get(i + 1) == Some(&'}') {
                    advance!();
                    advance!();
                    break;
                }
                text.push(chars[i]);
                advance!();
            }
            tokens.push(Token {
                kind: TokenKind::Code(text),
                line: start_line,
                column: start_column,
            });
        } else if let Some(kind) = match c {
            '(' => Some(TokenKind::LParen),
            ')' => Some(TokenKind::RParen),
            '{' => Some(TokenKind::LBrace),
            '}' => Some(TokenKind::RBrace),
            '[' => Some(TokenKind::LBracket),
            ']' => Some(TokenKind::RBracket),
            ';' => Some(TokenKind::Semicolon),
            _ => None,
        } {
            advance!();
            tokens.push(Token {
                kind,
                line: start_line,
                column: start_column,
            });
        } else {
            let mut word = String::new();
            while i < chars.len() {
                if chars[i] == '{' && word.ends_with('$') {
                    // `${name}` macro reference: keep the braces inside the word.
                    while i < chars.len() && chars[i] != '}' {
                        word.push(chars[i]);
                        advance!();
                    }
                    if i < chars.len() {
                        word.push('}');
                        advance!();
                    }
                    continue;
                }
                if is_word_terminator(chars[i]) {
                    break;
                }
                let at_comment = chars[i] == '/'
                    && matches!(chars.get(i + 1), Some('/') | Some('*'))
                    && !word.is_empty();
                if at_comment {
                    break;
                }
                word.push(chars[i]);
                advance!();
            }
            is_eval_body_next = word == EVAL_DIRECTIVE
                || (is_eval_body_waiting && word.chars().all(|c| c.is_ascii_digit()));
            tokens.push(Token {
                kind: TokenKind::Word(word),
                line: start_line,
                column: start_column,
            });
        }
    }
    Ok(Lexed {
        tokens,
        n_comments_dropped,
        end_line: line,
        end_column: column,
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
