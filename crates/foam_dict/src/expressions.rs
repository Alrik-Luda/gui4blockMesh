//! Expressions over named variables, as the GUI keeps them and `#calc` writes them.
//!
//! An expression is `#calc` syntax with plain variable names: `L/2`, `2*H*cos(degToRad(30))`,
//! `pow(r, 2)`. Names followed by `(` are functions, `pi`, `e`, `M_PI`, `M_E`, `true` and
//! `false` are constants; every other name must be a variable. [`to_calc`] writes it for the
//! dictionary (`#calc "${L}/2"`), [`from_calc`] reads it back.
//!
//! It means what OpenFOAM's compiler makes of it, in the GUI as in the file: a number without
//! a decimal point is a whole number, and dividing two of them cuts the decimals off
//! ([`Number`]). So an expression is written as it was typed.
//!
//! Variables may use each other; [`evaluate_variables`] works out their values in
//! dependency order and refuses a variable that depends on itself.

use std::collections::{BTreeMap, BTreeSet};

use text_src::{Message, ReportId, report};

use crate::calc::{DECIMAL_FUNCTIONS, Evaluated, ExprValue, Numbers, evaluate_with};

/// Names that are constants, not variables.
const CONSTANTS: [&str; 6] = ["pi", "e", "M_PI", "M_E", "true", "false"];

/// True if `name` is a constant of the expressions, which no variable can be called.
pub fn is_constant(name: &str) -> bool {
    CONSTANTS.contains(&name)
}

/// The value of a variable or an expression, whole or decimal as in C++.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    /// A whole number: written without a decimal point, or calculated from such.
    Whole(i64),
    /// A decimal number.
    Decimal(f64),
}

/// The values of variables, by name.
pub type Values = BTreeMap<String, Number>;

impl Number {
    /// The value, whatever kind it is.
    pub fn value(self) -> f64 {
        match self {
            Number::Whole(i) => i as f64,
            Number::Decimal(v) => v,
        }
    }

    /// True for a whole number.
    pub fn is_whole(self) -> bool {
        matches!(self, Number::Whole(_))
    }

    /// For the evaluator.
    fn as_expression_value(self) -> ExprValue {
        match self {
            Number::Whole(i) => ExprValue::Whole(i),
            Number::Decimal(v) => ExprValue::Scalar(v),
        }
    }
}

/// One piece of an expression's text.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    /// A variable's name.
    Name(String),
    /// Anything else, as written.
    Text(String),
}

/// Splits `expression` into variable names and the text around them.
fn pieces(expression: &str) -> Vec<Piece> {
    let chars: Vec<char> = expression.chars().collect();
    let mut found = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            // A number, with its exponent: the `e` of `1e-3` is no name.
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                text.push(chars[i]);
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let sign = chars.get(i + 1).is_some_and(|s| *s == '+' || *s == '-');
                let digit_at = if sign { i + 2 } else { i + 1 };
                if chars.get(digit_at).is_some_and(char::is_ascii_digit) {
                    text.extend(&chars[i..digit_at]);
                    i = digit_at;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        text.push(chars[i]);
                        i += 1;
                    }
                }
            }
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric()
                    || chars[i] == '_'
                    || (chars[i] == ':' && chars.get(i + 1) == Some(&':')))
            {
                i += if chars[i] == ':' { 2 } else { 1 };
            }
            let word: String = chars[start..i].iter().collect();
            let mut after = i;
            while after < chars.len() && chars[after].is_whitespace() {
                after += 1;
            }
            let is_function = chars.get(after) == Some(&'(');
            let is_component = start > 0 && chars[start - 1] == '.';
            if is_function
                || is_component
                || word.contains("::")
                || CONSTANTS.contains(&word.as_str())
            {
                text.push_str(&word);
            } else {
                if !text.is_empty() {
                    found.push(Piece::Text(std::mem::take(&mut text)));
                }
                found.push(Piece::Name(word));
            }
            continue;
        }
        text.push(c);
        i += 1;
    }
    if !text.is_empty() {
        found.push(Piece::Text(text));
    }
    found
}

/// The variable names `expression` uses, each once, in the order they first appear.
pub fn names_in(expression: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for piece in pieces(expression) {
        if let Piece::Name(name) = piece
            && !names.contains(&name)
        {
            names.push(name);
        }
    }
    names
}

/// `expression` with the variable `old` called `new`.
pub fn renamed(expression: &str, old: &str, new: &str) -> String {
    pieces(expression)
        .into_iter()
        .map(|piece| match piece {
            Piece::Name(name) if name == old => new.to_string(),
            Piece::Name(text) | Piece::Text(text) => text,
        })
        .collect()
}

/// `expression` for the dictionary, for `#calc "…"`: as typed, with a `$` before the
/// variables, and what C++ needs where the GUI is more lenient:
///
/// * `${L}` where the next character would become part of the name (OpenFOAM reads the
///   `/2` of `$L/2` as one);
/// * `pi` and `e` are `M_PI` and `M_E`, and `degToRad()` is `degToRad(1.0)`: OpenFOAM 14
///   knows no others;
/// * `sqrt(scalar($n))` for a whole number, as OpenFOAM has no `sqrt` and the like for
///   those. `values` tells which variables are whole.
pub fn to_calc(expression: &str, values: &Values) -> String {
    let mut places: Vec<(usize, &str)> = evaluated(expression, values)
        .map(|e| e.needs_scalar)
        .unwrap_or_default()
        .into_iter()
        .flat_map(|(from, to)| [(from, "scalar("), (to, ")")])
        .collect();
    places.sort_by_key(|(at, _)| *at);
    let mut cast = String::new();
    let mut places = places.into_iter().peekable();
    for (at, c) in expression.chars().enumerate() {
        while let Some((_, text)) = places.next_if(|(place, _)| *place == at) {
            cast.push_str(text);
        }
        cast.push(c);
    }
    cast.extend(places.map(|(_, text)| text));
    let pieces = pieces(&cast);
    let mut out = String::new();
    for (i, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Name(name) => {
                let next = match pieces.get(i + 1) {
                    Some(Piece::Text(text)) => text.chars().next(),
                    _ => None,
                };
                if next.is_some_and(|c| matches!(c, '/' | '!' | '.' | ':')) {
                    out.push_str(&format!("${{{name}}}"));
                } else {
                    out.push_str(&format!("${name}"));
                }
            }
            Piece::Text(text) => out.push_str(&text_to_cpp(text)),
        }
    }
    out
}

/// The text between variables as C++ (see [`to_calc`]).
fn text_to_cpp(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_digit() || c == '.' {
            let n = number_length(rest);
            out.push_str(&rest[..n]);
            rest = &rest[n..];
        } else if c.is_ascii_alphabetic() || c == '_' {
            let n = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':'))
                .unwrap_or(rest.len());
            let (word, after) = rest.split_at(n);
            let takes_nothing = after
                .trim_start()
                .strip_prefix('(')
                .and_then(|inside| inside.trim_start().strip_prefix(')'));
            rest = after;
            match (word.rsplit("::").next().unwrap_or(word), takes_nothing) {
                ("pi", Some(behind)) => {
                    out.push_str("M_PI");
                    rest = behind;
                }
                ("degToRad" | "radToDeg", Some(behind)) => {
                    out.push_str(word);
                    out.push_str("(1.0)");
                    rest = behind;
                }
                ("pi", None) => out.push_str("M_PI"),
                ("e", None) => out.push_str("M_E"),
                ("hat", _) => out.push_str("normalised"),
                _ => out.push_str(word),
            }
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// The length of the number (or the lone point) `text` starts with, its exponent included.
fn number_length(text: &str) -> usize {
    let digits = |from: usize| {
        text[from..]
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .map_or(text.len(), |n| from + n)
    };
    let end = digits(0).max(1);
    if text[end..].starts_with(['e', 'E']) {
        let sign = usize::from(text[end + 1..].starts_with(['+', '-']));
        let exponent = end + 1 + sign;
        if text[exponent..].starts_with(|c: char| c.is_ascii_digit()) {
            return digits(exponent);
        }
    }
    end
}

/// `#calc` text from a dictionary, or typed with `$`, as an expression: `$L`, `${L}` and
/// `$<scalar>{L}` become `L`, `M_PI` and `M_E` are `pi` and `e`, and the cast [`to_calc`]
/// gives `sqrt` and the like goes. A type that is not the variable's own stays as a cast:
/// `$<scalar>n/2` of a whole `n` is `scalar(n)/2`; `values` tells which are whole.
///
/// `None` if a variable is called like a constant (`$pi`): the expression would mean the
/// constant.
pub fn from_calc(calc: &str, values: &Values) -> Option<String> {
    let mut out = String::new();
    let mut rest = calc;
    while let Some(c) = rest.chars().next() {
        let n = if c.is_ascii_digit() || c == '.' {
            let n = number_length(rest);
            out.push_str(&rest[..n]);
            n
        } else if c.is_ascii_alphabetic() || c == '_' {
            let n = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            out.push_str(match &rest[..n] {
                "M_PI" => "pi",
                "M_E" => "e",
                word => word,
            });
            n
        } else if c == '$' {
            let (kind, after) = match rest[1..].strip_prefix('<') {
                Some(typed) => typed.split_once('>')?,
                None => ("", &rest[1..]),
            };
            let (name, behind) = match after.strip_prefix('{') {
                Some(braced) => braced.split_once('}')?,
                None => after.split_at(
                    after
                        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                        .unwrap_or(after.len()),
                ),
            };
            if name.is_empty() || is_constant(name) {
                return None;
            }
            let is_whole = values.get(name).is_some_and(|v| v.is_whole());
            match kind {
                "" => out.push_str(name),
                "scalar" if !is_whole => out.push_str(name),
                "label" if is_whole => out.push_str(name),
                "scalar" | "label" => out.push_str(&format!("{kind}({name})")),
                _ => return None,
            }
            rest.len() - behind.len()
        } else {
            out.push(c);
            c.len_utf8()
        };
        rest = &rest[n..];
    }
    Some(without_casts(&out))
}

/// `expression` without the `scalar(…)` round a whole first argument of `sqrt` and the
/// like, which gives the same without it.
fn without_casts(expression: &str) -> String {
    const CAST: &str = "scalar(";
    let mut text = expression.to_string();
    for function in DECIMAL_FUNCTIONS {
        let call = format!("{function}({CAST}");
        let mut from = 0;
        while let Some(at) = text[from..].find(&call).map(|n| from + n) {
            from = at + function.len() + 1;
            let is_whole_word = !text[..at]
                .ends_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | ':'));
            let inside = from + CAST.len();
            let mut depth = 1;
            let close = text[inside..].char_indices().find_map(|(i, c)| {
                depth += match c {
                    '(' => 1,
                    ')' => -1,
                    _ => 0,
                };
                (depth == 0).then_some(inside + i)
            });
            if let Some(close) = close
                && is_whole_word
                && text[close + 1..].trim_start().starts_with([')', ','])
            {
                text.replace_range(close..=close, "");
                text.replace_range(from..inside, "");
            }
        }
    }
    text
}

/// `expression` through the evaluator.
fn evaluated(expression: &str, values: &Values) -> Result<Evaluated, Message<ReportId>> {
    if expression.trim().is_empty() {
        return Err(Message::new(report::expressions::EMPTY));
    }
    if let Some(unknown) = names_in(expression)
        .into_iter()
        .find(|name| !values.contains_key(name))
    {
        return Err(Message::new(report::expressions::UNKNOWN_NAME).with("name", unknown));
    }
    let variables = values
        .iter()
        .map(|(name, value)| (name.clone(), value.as_expression_value()))
        .collect();
    evaluate_with(expression, &variables, Numbers::Cpp)
}

/// The value of `expression` with the variables `values`.
///
/// # Errors
/// A name that is no variable, or what the `#calc` evaluator says (syntax, a vector where a
/// number belongs, a result that is not finite).
pub fn evaluate(expression: &str, values: &Values) -> Result<Number, Message<ReportId>> {
    match evaluated(expression, values)?.value {
        ExprValue::Whole(value) => Ok(Number::Whole(value)),
        ExprValue::Scalar(value) => Ok(Number::Decimal(value)),
        ExprValue::Bool(b) => Ok(Number::Whole(i64::from(b))),
        ExprValue::Vector(_) => Err(Message::new(report::expressions::NOT_A_NUMBER)),
    }
}

/// The values of `variables` (name and expression, in any order), worked out in dependency
/// order; the order itself is [`dependency_order`].
///
/// # Errors
/// The first variable that fails and why: a name that is no variable, a variable that
/// depends on itself, or what its expression's evaluation says.
pub fn evaluate_variables(
    variables: &[(String, String)],
) -> Result<Values, (String, Message<ReportId>)> {
    let order = dependency_order(variables)?;
    let mut values = BTreeMap::new();
    for index in order {
        let (name, expression) = &variables[index];
        let value = evaluate(expression, &values).map_err(|error| (name.clone(), error))?;
        values.insert(name.clone(), value);
    }
    Ok(values)
}

/// The positions of `variables` so that each comes after every variable it uses.
///
/// # Errors
/// A variable that uses a name no variable has, or that depends on itself (directly or
/// through others).
pub fn dependency_order(
    variables: &[(String, String)],
) -> Result<Vec<usize>, (String, Message<ReportId>)> {
    let index_of: BTreeMap<&str, usize> = variables
        .iter()
        .enumerate()
        .map(|(i, (name, _))| (name.as_str(), i))
        .collect();
    let mut order = Vec::new();
    let mut done = BTreeSet::new();
    fn visit(
        i: usize,
        variables: &[(String, String)],
        index_of: &BTreeMap<&str, usize>,
        on_path: &mut Vec<usize>,
        done: &mut BTreeSet<usize>,
        order: &mut Vec<usize>,
    ) -> Result<(), (String, Message<ReportId>)> {
        if done.contains(&i) {
            return Ok(());
        }
        let name = &variables[i].0;
        if on_path.contains(&i) {
            return Err((
                name.clone(),
                Message::new(report::expressions::DEPENDS_ON_ITSELF).with("name", name),
            ));
        }
        on_path.push(i);
        for used in names_in(&variables[i].1) {
            let Some(&j) = index_of.get(used.as_str()) else {
                return Err((
                    name.clone(),
                    Message::new(report::expressions::UNKNOWN_NAME).with("name", &used),
                ));
            };
            visit(j, variables, index_of, on_path, done, order)?;
        }
        on_path.pop();
        done.insert(i);
        order.push(i);
        Ok(())
    }
    for i in 0..variables.len() {
        visit(
            i,
            variables,
            &index_of,
            &mut Vec::new(),
            &mut done,
            &mut order,
        )?;
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(n, e)| (n.to_string(), e.to_string()))
            .collect()
    }

    #[test]
    fn names_skip_functions_constants_and_exponents() {
        assert_eq!(
            names_in("2*H*cos(30*degToRad()) + L/2 - 1e-3 + pi"),
            vec!["H", "L"]
        );
        assert_eq!(names_in("pow(r, 2) + r"), vec!["r"]);
        assert!(names_in("constant::mathematical::pi").is_empty());
    }

    /// `n 3; L 2.5; H 0.5; r 1.5; x1 1.5;`.
    fn some_values() -> Values {
        evaluate_variables(&variables(&[
            ("n", "3"),
            ("L", "2.5"),
            ("H", "0.5"),
            ("r", "1.5"),
            ("x1", "1.5"),
        ]))
        .unwrap()
    }

    #[test]
    fn calc_text_is_as_typed_and_reads_back() {
        let values = some_values();
        for (typed, written) in [
            ("L/2 + pow(H, 2)", "${L}/2 + pow($H, 2)"),
            ("n / 2", "$n / 2"),
            ("1/3*x1 - 1e-3", "1/3*$x1 - 1e-3"),
            ("sqrt(L)*0.25", "sqrt($L)*0.25"),
            ("sqrt(n + 1)/2.0", "sqrt(scalar($n + 1))/2.0"),
            (
                "atan2(n, 2) + sqr(n)",
                "atan2(scalar($n), 2) + sqr(scalar($n))",
            ),
            ("2*pi*r + e", "2*M_PI*$r + M_E"),
            ("degToRad(10)", "degToRad(10)"),
            ("n%2", "$n%2"),
            ("n>2?L:H", "$n>2?${L}:$H"),
            ("scalar(n)/2", "scalar($n)/2"),
        ] {
            assert_eq!(to_calc(typed, &values), written);
            assert_eq!(from_calc(written, &values).as_deref(), Some(typed));
        }
        assert_eq!(to_calc("30*degToRad()", &values), "30*degToRad(1.0)");
        assert_eq!(to_calc("pi()", &values), "M_PI");
        assert_eq!(to_calc("constant::mathematical::pi", &values), "M_PI");
    }

    #[test]
    fn hand_written_forms_are_read() {
        let read = |calc: &str| from_calc(calc, &some_values());
        assert_eq!(read("$L/2 + ${H}*${r}").as_deref(), Some("L/2 + H*r"));
        // The type a variable has anyway goes, another is a cast.
        assert_eq!(
            read("$<scalar>{L}/2 + $<label>{n}/2").as_deref(),
            Some("L/2 + n/2")
        );
        assert_eq!(read("$<scalar>n/2").as_deref(), Some("scalar(n)/2"));
        assert_eq!(read("($<scalar>L)/2.0").as_deref(), Some("(L)/2.0"));
        assert_eq!(read("$pi/2"), None, "not the constant");
    }

    #[test]
    fn a_number_without_a_decimal_point_is_whole() {
        let values = some_values();
        assert_eq!(evaluate("n / 2", &values), Ok(Number::Whole(1)));
        assert_eq!(evaluate("n / 2.0", &values), Ok(Number::Decimal(1.5)));
        assert_eq!(evaluate("L / 2", &values), Ok(Number::Decimal(1.25)));
        let chained = variables(&[("n", "3"), ("half", "n/2"), ("q", "half/1.0")]);
        assert_eq!(
            evaluate_variables(&chained).unwrap()["q"],
            Number::Decimal(1.0)
        );
    }

    #[test]
    fn variables_evaluate_in_dependency_order_and_a_loop_is_refused() {
        let list = variables(&[("H", "2*L"), ("L", "0.29"), ("w", "H - L")]);
        let values = evaluate_variables(&list).unwrap();
        assert!((values["w"].value() - 0.29).abs() < 1e-15);
        let looped = variables(&[("a", "b + 1"), ("b", "a")]);
        assert!(evaluate_variables(&looped).is_err());
        let unknown = variables(&[("a", "nothing * 2")]);
        let (name, _) = evaluate_variables(&unknown).unwrap_err();
        assert_eq!(name, "a");
        assert!(evaluate("2 *", &BTreeMap::new()).is_err(), "a syntax error");
    }
}
