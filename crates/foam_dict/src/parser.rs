//! Recursive-descent parser from tokens to a [`Dict`].

use crate::error::{ParseError, ParseErrorKind};
use crate::lexer::{Lexed, Token, TokenKind, tokenize};
use crate::value::{Dict, Entry, Value};

/// Maximum nesting depth of lists and dictionaries.
const MAX_NESTING_DEPTH: usize = 256;

/// Result of a successful parse.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseOutput {
    /// The parsed top-level dictionary.
    pub dict: Dict,
    /// How many comments with content were discarded (they are not written back on export).
    /// The OpenFOAM file banner and rules such as `// * * * //` do not count: the writer
    /// writes its own.
    pub n_comments_dropped: usize,
}

/// Parses dictionary text.
///
/// # Errors
/// Returns a [`ParseError`] with line and column on malformed input.
pub fn parse(source: &str) -> Result<ParseOutput, ParseError> {
    let Lexed {
        tokens,
        n_comments_dropped,
        end_line,
        end_column,
    } = tokenize(source)?;
    let mut parser = Parser {
        tokens,
        position: 0,
        end_line,
        end_column,
    };
    let dict = parser.parse_dict_body(false, 0)?;
    Ok(ParseOutput {
        dict,
        n_comments_dropped,
    })
}

/// Token cursor with the grammar methods.
struct Parser {
    tokens: Vec<Token>,
    position: usize,
    end_line: usize,
    end_column: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn next_token(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.position).cloned();
        self.position += 1;
        token
    }

    fn error_end(&self, kind: ParseErrorKind) -> ParseError {
        ParseError {
            kind,
            line: self.end_line,
            column: self.end_column,
        }
    }

    fn error_at(token: &Token, kind: ParseErrorKind) -> ParseError {
        ParseError {
            kind,
            line: token.line,
            column: token.column,
        }
    }

    fn unexpected(token: &Token) -> ParseError {
        let text = match &token.kind {
            TokenKind::Word(w) => w.clone(),
            TokenKind::Str(s) => format!("\"{s}\""),
            TokenKind::Code(_) => "#{".to_string(),
            TokenKind::LParen => "(".to_string(),
            TokenKind::RParen => ")".to_string(),
            TokenKind::LBrace => "{".to_string(),
            TokenKind::RBrace => "}".to_string(),
            TokenKind::LBracket => "[".to_string(),
            TokenKind::RBracket => "]".to_string(),
            TokenKind::Semicolon => ";".to_string(),
        };
        Self::error_at(token, ParseErrorKind::UnexpectedToken(text))
    }

    /// Parses entries until EOF (top level) or the closing `}` (nested).
    fn parse_dict_body(&mut self, is_nested: bool, depth: usize) -> Result<Dict, ParseError> {
        if depth > MAX_NESTING_DEPTH {
            return Err(self.error_end(ParseErrorKind::NestingTooDeep));
        }
        let mut dict = Dict::default();
        loop {
            let Some(token) = self.peek() else {
                if is_nested {
                    return Err(self.error_end(ParseErrorKind::UnexpectedEnd));
                }
                return Ok(dict);
            };
            match &token.kind {
                TokenKind::RBrace if is_nested => {
                    self.position += 1;
                    return Ok(dict);
                }
                TokenKind::Word(_) | TokenKind::Str(_) => {
                    let entry = self.parse_entry(depth)?;
                    dict.entries.push(entry);
                }
                _ => return Err(Self::unexpected(token)),
            }
        }
    }

    /// Parses one entry starting at its keyword.
    fn parse_entry(&mut self, depth: usize) -> Result<Entry, ParseError> {
        let keyword_token = self.next_token().expect("caller peeked a token");
        let keyword = match &keyword_token.kind {
            TokenKind::Word(w) | TokenKind::Str(w) => w.clone(),
            _ => return Err(Self::unexpected(&keyword_token)),
        };
        if matches!(keyword_token.kind, TokenKind::Word(_)) && keyword.starts_with('#') {
            let mut args = Vec::new();
            while let Some(token) = self.peek() {
                if token.line != keyword_token.line || token.kind == TokenKind::Semicolon {
                    break;
                }
                args.push(self.parse_value(depth + 1)?);
            }
            return Ok(Entry::Directive {
                name: keyword,
                args,
            });
        }
        if matches!(self.peek().map(|t| &t.kind), Some(TokenKind::LBrace)) {
            self.position += 1;
            let dict = self.parse_dict_body(true, depth + 1)?;
            return Ok(Entry::Dict { keyword, dict });
        }
        let mut values = Vec::new();
        loop {
            match self.peek().map(|t| &t.kind) {
                Some(TokenKind::Semicolon) => {
                    self.position += 1;
                    return Ok(Entry::Values { keyword, values });
                }
                None | Some(TokenKind::RBrace) => {
                    return Err(Self::error_at(
                        &keyword_token,
                        ParseErrorKind::MissingSemicolon(keyword),
                    ));
                }
                _ => values.push(self.parse_value(depth + 1)?),
            }
        }
    }

    /// Parses one value (a scalar, list or nested dictionary).
    fn parse_value(&mut self, depth: usize) -> Result<Value, ParseError> {
        if depth > MAX_NESTING_DEPTH {
            return Err(self.error_end(ParseErrorKind::NestingTooDeep));
        }
        let token = self
            .next_token()
            .ok_or_else(|| self.error_end(ParseErrorKind::UnexpectedEnd))?;
        match &token.kind {
            TokenKind::Word(w) => Ok(classify_word(w)),
            TokenKind::Str(s) => Ok(Value::Str(s.clone())),
            TokenKind::Code(c) => Ok(Value::Verbatim(c.clone())),
            TokenKind::LParen => Ok(Value::List(self.parse_items(TokenKind::RParen, depth)?)),
            TokenKind::LBracket => Ok(Value::Square(self.parse_items(TokenKind::RBracket, depth)?)),
            TokenKind::LBrace => Ok(Value::Dict(self.parse_dict_body(true, depth + 1)?)),
            _ => Err(Self::unexpected(&token)),
        }
    }

    /// Parses list items up to the `closing` token.
    fn parse_items(&mut self, closing: TokenKind, depth: usize) -> Result<Vec<Value>, ParseError> {
        let mut items = Vec::new();
        loop {
            match self.peek() {
                None => return Err(self.error_end(ParseErrorKind::UnexpectedEnd)),
                Some(token) if token.kind == closing => {
                    self.position += 1;
                    return Ok(items);
                }
                Some(_) => items.push(self.parse_value(depth + 1)?),
            }
        }
    }
}

/// Turns a bare word into a number when it is one, otherwise keeps it as a word.
fn classify_word(word: &str) -> Value {
    let starts_numeric = word
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.'));
    if starts_numeric {
        if let Ok(int) = word.parse::<i64>() {
            return Value::Int(int);
        }
        if let Ok(float) = word.parse::<f64>() {
            if float.is_finite() {
                return Value::Float(float);
            }
        }
    }
    Value::Word(word.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values_of(source: &str, keyword: &str) -> Vec<Value> {
        parse(source)
            .unwrap()
            .dict
            .find_values(keyword)
            .unwrap()
            .to_vec()
    }

    #[test]
    fn numbers_and_words_are_classified() {
        let v = values_of("k 1 -2 3.5 1e-3 hex $x;", "k");
        assert_eq!(
            v,
            vec![
                Value::Int(1),
                Value::Int(-2),
                Value::Float(3.5),
                Value::Float(0.001),
                Value::Word("hex".into()),
                Value::Word("$x".into()),
            ]
        );
    }

    #[test]
    fn nested_lists_and_dimension_sets_parse() {
        let v = values_of("k [0 2 -1 0 0 0 0] ((0 0 0) (1 0 0));", "k");
        assert!(matches!(v[0], Value::Square(_)));
        assert_eq!(v[1].as_list().unwrap().len(), 2);
    }

    #[test]
    fn dict_inside_list_follows_its_name_word() {
        let v = values_of("boundary (inlet { type patch; });", "boundary");
        let items = v[0].as_list().unwrap();
        assert_eq!(items[0].as_word(), Some("inlet"));
        assert!(matches!(items[1], Value::Dict(_)));
    }

    #[test]
    fn include_is_a_directive_without_semicolon() {
        let out = parse("#include \"a.dict\"\nk 1;").unwrap();
        assert!(matches!(out.dict.entries[0], Entry::Directive { .. }));
        assert!(out.dict.find_values("k").is_some());
    }

    #[test]
    fn missing_semicolon_names_the_keyword() {
        let err = parse("a 1;\nb 2").unwrap_err();
        assert_eq!(err.kind, ParseErrorKind::MissingSemicolon("b".into()));
        assert_eq!(err.line, 2);
    }

    #[test]
    fn unbalanced_list_is_an_error() {
        assert_eq!(
            parse("a (1 2").unwrap_err().kind,
            ParseErrorKind::UnexpectedEnd
        );
        assert_eq!(
            parse("a (1 2;").unwrap_err().kind,
            ParseErrorKind::UnexpectedToken(";".into())
        );
    }

    #[test]
    fn stray_closing_brace_is_an_error() {
        assert!(matches!(
            parse("}").unwrap_err().kind,
            ParseErrorKind::UnexpectedToken(_)
        ));
    }

    #[test]
    fn very_deep_nesting_does_not_overflow_the_stack() {
        let source = format!("a {}{};", "(".repeat(5000), ")".repeat(5000));
        assert_eq!(
            parse(&source).unwrap_err().kind,
            ParseErrorKind::NestingTooDeep
        );
    }
}
