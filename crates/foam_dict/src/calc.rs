//! Evaluator for `#calc "expression"` and the openfoam.com `#eval` (also written `${{ ... }}`):
//! C-style expressions over scalars, vectors and booleans.
//!
//! Supported, from loosest to tightest binding:
//!
//! * `c ? a : b`; `||`; `&&`; `== !=`; `< <= > >=`; `+ -`;
//!   `* / %` with `&` (inner product of two vectors) and `^` (cross product of two vectors);
//!   unary `- + !`; component access `v.x()`, `v.y()`, `v.z()` and `v[0]`.
//! * Numbers, parentheses, `true`, `false`, the constants `pi` and `e` (also spelled `pi()`,
//!   `M_PI`, `M_E`, `constant::mathematical::pi`), `vector(x, y, z)` and the functions listed
//!   in [`call_function`]. A leading `std::` or `Foam::` on a name is ignored.
//!
//! `^` is the cross product, as in OpenFOAM, never exponentiation (use `pow`).
//!
//! **Whole numbers.** `#calc` text is C++, so with [`Numbers::Cpp`] a number without a decimal
//! point is an integer: `3 / 2` is 1, and what the functions make of integers is what
//! OpenFOAM 14's own overloads do (`max` and `pow` keep them, `floor` gives a decimal,
//! `abs` is C's and cuts the decimals off). The table in the tests was taken from
//! OpenFOAM 14 itself. openfoam.com's `#eval` knows decimals only ([`Numbers::Decimal`]).

use std::collections::BTreeMap;

use text_src::{Message, ReportId, report};
/// Maximum nesting of parentheses and function calls.
const MAX_DEPTH: usize = 64;

/// Which numbers an expression is worked out with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Numbers {
    /// As C++ does, for `#calc`: a number without a decimal point is an integer.
    Cpp,
    /// Decimals only, for `#eval`.
    Decimal,
}

/// The value of an expression.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ExprValue {
    /// A whole number (a C++ integer).
    Whole(i64),
    /// A decimal number.
    Scalar(f64),
    /// Three numbers, from `vector(x, y, z)` or a point variable.
    Vector([f64; 3]),
    /// The result of a comparison or a logical operator.
    Bool(bool),
}

impl ExprValue {
    /// The value as a C++ integer: a whole number or a boolean.
    fn whole(self) -> Option<i64> {
        match self {
            Self::Whole(i) => Some(i),
            Self::Bool(b) => Some(i64::from(b)),
            _ => None,
        }
    }

    /// The value as a number; `true` and `false` count as 1 and 0.
    fn scalar(self, what: &str) -> Result<f64, Message<ReportId>> {
        match self {
            Self::Whole(i) => Ok(i as f64),
            Self::Scalar(s) => Ok(s),
            Self::Bool(b) => Ok(if b { 1.0 } else { 0.0 }),
            Self::Vector(_) => {
                Err(Message::new(report::import::calc::NEEDS_NUMBER).with("what", what))
            }
        }
    }

    /// The value as a condition: a boolean, or a number that is not zero.
    fn truth(self) -> Result<bool, Message<ReportId>> {
        match self {
            Self::Bool(b) => Ok(b),
            Self::Whole(i) => Ok(i != 0),
            Self::Scalar(s) => Ok(s != 0.0),
            Self::Vector(_) => Err(Message::new(report::import::calc::VECTOR_CONDITION)),
        }
    }

    /// True if every number in it is finite.
    fn is_finite(self) -> bool {
        match self {
            Self::Scalar(s) => s.is_finite(),
            Self::Vector(v) => v.iter().all(|c| c.is_finite()),
            Self::Whole(_) | Self::Bool(_) => true,
        }
    }
}

/// `value` as a whole number, if it fits OpenFOAM's 32-bit `label`; C++ would go on with a
/// wrong number without a word.
fn whole(value: Option<i64>) -> Result<ExprValue, Message<ReportId>> {
    value
        .filter(|v| i32::try_from(*v).is_ok())
        .map(ExprValue::Whole)
        .ok_or_else(|| Message::new(report::import::calc::WHOLE_TOO_LARGE))
}

/// What an expression gave.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Evaluated {
    /// Its value.
    pub(crate) value: ExprValue,
    /// Where (from and to, in characters) an argument is an integer OpenFOAM's function does
    /// not take: `sqrt(3)` does not compile there, `sqrt(scalar(3))` does.
    pub(crate) needs_scalar: Vec<(usize, usize)>,
}

/// Evaluates `expression`, without variables, to a finite number, vector or boolean.
///
/// # Errors
/// Returns a message for syntax errors, unknown names, wrong argument counts or types, and
/// non-finite results.
pub(crate) fn evaluate(expression: &str, numbers: Numbers) -> Result<ExprValue, Message<ReportId>> {
    evaluate_with(expression, &BTreeMap::new(), numbers).map(|e| e.value)
}

/// [`evaluate`] with `variables`, by name.
///
/// # Errors
/// As [`evaluate`].
pub(crate) fn evaluate_with(
    expression: &str,
    variables: &BTreeMap<String, ExprValue>,
    numbers: Numbers,
) -> Result<Evaluated, Message<ReportId>> {
    let mut parser = ExprParser {
        chars: expression.chars().collect(),
        position: 0,
        variables,
        numbers,
        needs_scalar: Vec::new(),
    };
    let value = parser.parse_conditional(0)?;
    parser.skip_whitespace();
    if parser.position != parser.chars.len() {
        return Err(Message::new(report::import::calc::UNEXPECTED)
            .with("found", parser.chars[parser.position]));
    }
    if value.is_finite() {
        Ok(Evaluated {
            value,
            needs_scalar: parser.needs_scalar,
        })
    } else {
        Err(Message::new(report::import::calc::NOT_FINITE))
    }
}

/// Applies `+ - * / % & ^` to two values; two whole numbers give a whole number.
fn apply_binary(
    op: &str,
    lhs: ExprValue,
    rhs: ExprValue,
    numbers: Numbers,
) -> Result<ExprValue, Message<ReportId>> {
    use ExprValue::{Scalar, Vector};
    let componentwise = |a: [f64; 3], b: [f64; 3], f: fn(f64, f64) -> f64| {
        Vector([f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])])
    };
    match (op, lhs, rhs) {
        ("+", Vector(a), Vector(b)) => Ok(componentwise(a, b, |x, y| x + y)),
        ("-", Vector(a), Vector(b)) => Ok(componentwise(a, b, |x, y| x - y)),
        ("*", Vector(a), s) | ("*", s, Vector(a)) if !matches!(s, Vector(_)) => {
            let s = s.scalar("`*`")?;
            Ok(Vector(a.map(|c| c * s)))
        }
        ("/", Vector(a), s) if !matches!(s, Vector(_)) => {
            let s = s.scalar("`/`")?;
            if s == 0.0 {
                return Err(Message::new(report::import::calc::DIVISION_BY_ZERO));
            }
            Ok(Vector(a.map(|c| c / s)))
        }
        ("&", Vector(a), Vector(b)) => Ok(Scalar(a[0] * b[0] + a[1] * b[1] + a[2] * b[2])),
        ("^", Vector(a), Vector(b)) => Ok(Vector([
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ])),
        ("&" | "^", _, _) => Err(Message::new(if op == "^" {
            report::import::calc::CROSS_NEEDS_VECTORS
        } else {
            report::import::calc::NEEDS_VECTORS
        })
        .with("op", op)),
        (_, Vector(_), _) | (_, _, Vector(_)) => {
            Err(Message::new(report::import::calc::VECTOR_OPERANDS).with("op", op))
        }
        _ => {
            if numbers == Numbers::Cpp {
                match (lhs.whole(), rhs.whole()) {
                    (Some(_), Some(0)) if matches!(op, "/" | "%") => {
                        return Err(Message::new(report::import::calc::DIVISION_BY_ZERO));
                    }
                    (Some(a), Some(b)) => {
                        return whole(match op {
                            "+" => a.checked_add(b),
                            "-" => a.checked_sub(b),
                            "*" => a.checked_mul(b),
                            "/" => a.checked_div(b),
                            _ => a.checked_rem(b),
                        });
                    }
                    _ if op == "%" => {
                        return Err(Message::new(report::import::calc::REMAINDER_OF_DECIMALS));
                    }
                    _ => {}
                }
            }
            let (a, b) = (lhs.scalar(op)?, rhs.scalar(op)?);
            match op {
                "+" => Ok(Scalar(a + b)),
                "-" => Ok(Scalar(a - b)),
                "*" => Ok(Scalar(a * b)),
                "/" if b == 0.0 => Err(Message::new(report::import::calc::DIVISION_BY_ZERO)),
                "/" => Ok(Scalar(a / b)),
                "%" if b == 0.0 => Err(Message::new(report::import::calc::DIVISION_BY_ZERO)),
                "%" => Ok(Scalar(a % b)),
                _ => Err(Message::new(report::import::calc::UNKNOWN_OPERATOR).with("op", op)),
            }
        }
    }
}

/// Applies `== != < <= > >=` to two values; vectors compare only for (in)equality.
fn compare(op: &str, lhs: ExprValue, rhs: ExprValue) -> Result<ExprValue, Message<ReportId>> {
    if let (ExprValue::Vector(a), ExprValue::Vector(b)) = (lhs, rhs) {
        return match op {
            "==" => Ok(ExprValue::Bool(a == b)),
            "!=" => Ok(ExprValue::Bool(a != b)),
            _ => Err(Message::new(report::import::calc::VECTORS_NOT_COMPARED).with("op", op)),
        };
    }
    let (a, b) = (lhs.scalar(op)?, rhs.scalar(op)?);
    Ok(ExprValue::Bool(match op {
        "==" => a == b,
        "!=" => a != b,
        "<" => a < b,
        "<=" => a <= b,
        ">" => a > b,
        _ => a >= b,
    }))
}

struct ExprParser<'a> {
    chars: Vec<char>,
    position: usize,
    variables: &'a BTreeMap<String, ExprValue>,
    numbers: Numbers,
    /// See [`Evaluated::needs_scalar`].
    needs_scalar: Vec<(usize, usize)>,
}

impl ExprParser<'_> {
    fn skip_whitespace(&mut self) {
        while self
            .chars
            .get(self.position)
            .is_some_and(|c| c.is_whitespace())
        {
            self.position += 1;
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.skip_whitespace();
        self.chars.get(self.position).copied()
    }

    /// Consumes the first of `operators` that comes next and returns it.
    fn take_operator(&mut self, operators: &[&'static str]) -> Option<&'static str> {
        self.skip_whitespace();
        let found = operators.iter().copied().find(|op| {
            op.chars()
                .enumerate()
                .all(|(k, c)| self.chars.get(self.position + k) == Some(&c))
        })?;
        self.position += found.chars().count();
        Some(found)
    }

    fn parse_conditional(&mut self, depth: usize) -> Result<ExprValue, Message<ReportId>> {
        let condition = self.parse_or(depth)?;
        if self.peek() != Some('?') {
            return Ok(condition);
        }
        self.position += 1;
        let if_true = self.parse_conditional(depth + 1)?;
        self.expect(':')?;
        let if_false = self.parse_conditional(depth + 1)?;
        let chosen = if condition.truth()? {
            if_true
        } else {
            if_false
        };
        // Both sides of `? :` have one type: with a decimal on either, it is a decimal.
        match (if_true, if_false) {
            (ExprValue::Scalar(_), _) | (_, ExprValue::Scalar(_)) => {
                chosen.scalar("`? :`").map(ExprValue::Scalar)
            }
            _ => Ok(chosen),
        }
    }

    fn parse_or(&mut self, depth: usize) -> Result<ExprValue, Message<ReportId>> {
        let mut value = self.parse_and(depth)?;
        while self.take_operator(&["||"]).is_some() {
            let rhs = self.parse_and(depth)?;
            value = ExprValue::Bool(value.truth()? || rhs.truth()?);
        }
        Ok(value)
    }

    fn parse_and(&mut self, depth: usize) -> Result<ExprValue, Message<ReportId>> {
        let mut value = self.parse_equality(depth)?;
        while self.take_operator(&["&&"]).is_some() {
            let rhs = self.parse_equality(depth)?;
            value = ExprValue::Bool(value.truth()? && rhs.truth()?);
        }
        Ok(value)
    }

    fn parse_equality(&mut self, depth: usize) -> Result<ExprValue, Message<ReportId>> {
        let mut value = self.parse_comparison(depth)?;
        while let Some(op) = self.take_operator(&["==", "!="]) {
            let rhs = self.parse_comparison(depth)?;
            value = compare(op, value, rhs)?;
        }
        Ok(value)
    }

    fn parse_comparison(&mut self, depth: usize) -> Result<ExprValue, Message<ReportId>> {
        let mut value = self.parse_sum(depth)?;
        while let Some(op) = self.take_operator(&["<=", ">=", "<", ">"]) {
            let rhs = self.parse_sum(depth)?;
            value = compare(op, value, rhs)?;
        }
        Ok(value)
    }

    fn parse_sum(&mut self, depth: usize) -> Result<ExprValue, Message<ReportId>> {
        let mut value = self.parse_product(depth)?;
        while let Some(op) = self.take_operator(&["+", "-"]) {
            let rhs = self.parse_product(depth)?;
            value = apply_binary(op, value, rhs, self.numbers)?;
        }
        Ok(value)
    }

    fn parse_product(&mut self, depth: usize) -> Result<ExprValue, Message<ReportId>> {
        let mut value = self.parse_unary(depth)?;
        loop {
            // `&&` belongs to the logical level, so a lone `&` is checked for explicitly.
            self.skip_whitespace();
            let is_logical_and = self.chars.get(self.position) == Some(&'&')
                && self.chars.get(self.position + 1) == Some(&'&');
            if is_logical_and {
                break;
            }
            let Some(op) = self.take_operator(&["*", "/", "%", "&", "^"]) else {
                break;
            };
            let rhs = self.parse_unary(depth)?;
            value = apply_binary(op, value, rhs, self.numbers)?;
        }
        Ok(value)
    }

    fn parse_unary(&mut self, depth: usize) -> Result<ExprValue, Message<ReportId>> {
        if depth > MAX_DEPTH {
            return Err(Message::new(report::import::calc::NESTED_TOO_DEEPLY));
        }
        match self.peek() {
            Some('-') => {
                self.position += 1;
                match self.parse_unary(depth + 1)? {
                    ExprValue::Vector(v) => Ok(ExprValue::Vector(v.map(|c| -c))),
                    other => match other.whole() {
                        Some(i) if self.numbers == Numbers::Cpp => whole(i.checked_neg()),
                        _ => Ok(ExprValue::Scalar(-other.scalar("`-`")?)),
                    },
                }
            }
            Some('+') => {
                self.position += 1;
                self.parse_unary(depth + 1)
            }
            Some('!') if self.chars.get(self.position + 1) != Some(&'=') => {
                self.position += 1;
                Ok(ExprValue::Bool(!self.parse_unary(depth + 1)?.truth()?))
            }
            _ => self.parse_postfix(depth),
        }
    }

    /// A primary followed by component access: `.x()`, `.y()`, `.z()` or `[i]`.
    fn parse_postfix(&mut self, depth: usize) -> Result<ExprValue, Message<ReportId>> {
        let mut value = self.parse_primary(depth)?;
        loop {
            let index = match self.peek() {
                Some('.') => {
                    self.position += 1;
                    let component = match self.peek() {
                        Some('x') => 0,
                        Some('y') => 1,
                        Some('z') => 2,
                        _ => return Err(Message::new(report::import::calc::COMPONENT_EXPECTED)),
                    };
                    self.position += 1;
                    self.expect('(')?;
                    self.expect(')')?;
                    component
                }
                Some('[') => {
                    self.position += 1;
                    let index = self.parse_conditional(depth + 1)?.scalar("an index")?;
                    self.expect(']')?;
                    if !(0.0..3.0).contains(&index) || index.fract() != 0.0 {
                        return Err(Message::new(report::import::calc::INDEX_OUT_OF_RANGE)
                            .with("index", index));
                    }
                    index as usize
                }
                _ => return Ok(value),
            };
            value = match value {
                ExprValue::Vector(v) => ExprValue::Scalar(v[index]),
                _ => return Err(Message::new(report::import::calc::COMPONENTS_OF_SCALAR)),
            };
        }
    }

    fn parse_primary(&mut self, depth: usize) -> Result<ExprValue, Message<ReportId>> {
        match self.peek() {
            Some('(') => {
                self.position += 1;
                let value = self.parse_conditional(depth + 1)?;
                self.expect(')')?;
                Ok(value)
            }
            Some(c) if c.is_ascii_digit() || c == '.' => self.parse_number(),
            Some(c) if c.is_alphabetic() || c == '_' => self.parse_name(depth),
            Some(c) => Err(Message::new(report::import::calc::UNEXPECTED).with("found", c)),
            None => Err(Message::new(report::import::calc::UNEXPECTED_END)),
        }
    }

    fn expect(&mut self, wanted: char) -> Result<(), Message<ReportId>> {
        if self.peek() == Some(wanted) {
            self.position += 1;
            Ok(())
        } else {
            Err(Message::new(report::import::calc::EXPECTED).with("wanted", wanted))
        }
    }

    fn parse_number(&mut self) -> Result<ExprValue, Message<ReportId>> {
        let start = self.position;
        while self
            .chars
            .get(self.position)
            .is_some_and(|c| c.is_ascii_digit() || *c == '.')
        {
            self.position += 1;
        }
        if matches!(self.chars.get(self.position), Some('e' | 'E')) {
            let mut look = self.position + 1;
            if matches!(self.chars.get(look), Some('+' | '-')) {
                look += 1;
            }
            if self.chars.get(look).is_some_and(|c| c.is_ascii_digit()) {
                self.position = look;
                while self
                    .chars
                    .get(self.position)
                    .is_some_and(|c| c.is_ascii_digit())
                {
                    self.position += 1;
                }
            }
        }
        let text: String = self.chars[start..self.position].iter().collect();
        if self.numbers == Numbers::Cpp && text.bytes().all(|b| b.is_ascii_digit()) {
            return whole(text.parse().ok());
        }
        text.parse::<f64>()
            .map(ExprValue::Scalar)
            .map_err(|_| Message::new(report::import::calc::INVALID_NUMBER).with("text", text))
    }

    fn parse_name(&mut self, depth: usize) -> Result<ExprValue, Message<ReportId>> {
        let start = self.position;
        while self
            .chars
            .get(self.position)
            .is_some_and(|c| c.is_alphanumeric() || *c == '_' || *c == ':')
        {
            self.position += 1;
        }
        let raw: String = self.chars[start..self.position].iter().collect();
        let is_std = raw.starts_with("std::");
        let name = raw
            .strip_prefix("std::")
            .or_else(|| raw.strip_prefix("Foam::"))
            .unwrap_or(&raw);
        if self.peek() == Some('(') {
            self.position += 1;
            let mut args = Vec::new();
            let mut first_argument = (self.position, self.position);
            if self.peek() != Some(')') {
                loop {
                    args.push(self.parse_conditional(depth + 1)?);
                    if args.len() == 1 {
                        first_argument.1 = self.position;
                    }
                    if self.peek() == Some(',') {
                        self.position += 1;
                    } else {
                        break;
                    }
                }
            }
            self.expect(')')?;
            if self.numbers == Numbers::Decimal {
                return call_function(name, &args);
            }
            if !is_std
                && DECIMAL_FUNCTIONS.contains(&name)
                && args.iter().all(|a| a.whole().is_some())
                && !args.is_empty()
            {
                self.needs_scalar.push(first_argument);
            }
            match call_with_whole_numbers(name, is_std, &args)? {
                Some(value) => Ok(value),
                None => call_function(name, &args),
            }
        } else if let Some(value) = self.variables.get(&raw) {
            Ok(*value)
        } else {
            match name {
                "pi" | "M_PI" | "constant::mathematical::pi" | "mathematical::pi" => {
                    Ok(ExprValue::Scalar(std::f64::consts::PI))
                }
                "e" | "M_E" | "constant::mathematical::e" | "mathematical::e" => {
                    Ok(ExprValue::Scalar(std::f64::consts::E))
                }
                "true" => Ok(ExprValue::Bool(true)),
                "false" => Ok(ExprValue::Bool(false)),
                _ => Err(Message::new(report::import::calc::UNKNOWN_NAME).with("name", raw)),
            }
        }
    }
}

/// The functions OpenFOAM has for its number types but not for integers: `sqrt(3)` is an
/// "ambiguous call" there.
pub(crate) const DECIMAL_FUNCTIONS: [&str; 18] = [
    "sqrt", "sqr", "cbrt", "exp", "log", "log10", "sin", "cos", "tan", "asin", "acos", "atan",
    "sinh", "cosh", "tanh", "magSqr", "atan2", "hypot",
];

/// Calls a function where C++ tells whole numbers from decimals; `None` for all the others,
/// which give a decimal whatever they get.
fn call_with_whole_numbers(
    name: &str,
    is_std: bool,
    args: &[ExprValue],
) -> Result<Option<ExprValue>, Message<ReportId>> {
    use ExprValue::{Scalar, Vector, Whole};
    let sign_of = |v: f64| if v < 0.0 { -1 } else { 1 };
    let cut = |a: ExprValue| -> Result<ExprValue, Message<ReportId>> {
        let value = a.scalar(&format!("`{name}`"))?.trunc();
        whole((value.abs() < i64::MAX as f64).then_some(value as i64))
    };
    let result = match (name, args) {
        (_, [Vector(_), ..] | [_, Vector(_)]) => None,
        // C's `abs`: the decimals are cut off. `std::abs` keeps them.
        ("abs", [a]) if !is_std || a.whole().is_some() => match cut(*a)? {
            Whole(i) => Some(Whole(i.abs())),
            _ => None,
        },
        ("label" | "int", [a]) => Some(cut(*a)?),
        ("sign", [a]) => Some(Whole(sign_of(a.scalar("`sign`")?))),
        ("mag" | "posPart" | "negPart", [a]) => a.whole().map(|i| {
            Whole(match name {
                "mag" => i.abs(),
                "posPart" => i.max(0),
                _ => i.min(0),
            })
        }),
        ("min" | "max", [a, b]) => match (a.whole(), b.whole()) {
            (Some(a), Some(b)) => Some(Whole(if name == "min" { a.min(b) } else { a.max(b) })),
            (None, None) => None,
            _ if is_std => {
                return Err(Message::new(report::import::calc::MIXED_NUMBERS).with("name", name));
            }
            _ => None,
        },
        ("pow", [a, b]) if !is_std => match (a.whole(), b.whole()) {
            // OpenFOAM's own loop: a negative power gives 1.
            (Some(a), Some(b)) => {
                let power = u32::try_from(b.max(0)).ok().and_then(|b| a.checked_pow(b));
                Some(whole(power)?)
            }
            _ => None,
        },
        _ => None,
    };
    debug_assert!(!matches!(result, Some(Scalar(_))));
    Ok(result)
}

/// Calls a supported function on numbers, giving decimals:
///
/// * no argument: `pi()`, and `degToRad()` / `radToDeg()` (the conversion factors);
/// * one number: `sqrt sqr cbrt exp log log10 sin cos tan asin acos atan sinh cosh tanh fabs
///   abs floor ceil round trunc sign posPart negPart degToRad radToDeg`, and the casts `scalar(x)` and
///   `label(x)`;
/// * a number or a vector: `mag magSqr`; a vector: `normalised` (also `hat`);
/// * two numbers: `pow atan2 fmod hypot min max`; three numbers: `vector`.
fn call_function(name: &str, args: &[ExprValue]) -> Result<ExprValue, Message<ReportId>> {
    use ExprValue::{Scalar, Vector};
    let one = |f: fn(f64) -> f64| match args {
        [a] => Ok(Scalar(f(a.scalar(&format!("`{name}`"))?))),
        _ => Err(Message::new(report::import::calc::TAKES_ONE_ARGUMENT).with("name", name)),
    };
    let two = |f: fn(f64, f64) -> f64| match args {
        [a, b] => Ok(Scalar(f(
            a.scalar(&format!("`{name}`"))?,
            b.scalar(&format!("`{name}`"))?,
        ))),
        _ => Err(Message::new(report::import::calc::TAKES_TWO_ARGUMENTS).with("name", name)),
    };
    let length = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    match (name, args) {
        ("pi", []) => Ok(Scalar(std::f64::consts::PI)),
        ("degToRad", []) => Ok(Scalar(std::f64::consts::PI / 180.0)),
        ("radToDeg", []) => Ok(Scalar(180.0 / std::f64::consts::PI)),
        ("vector", [x, y, z]) => Ok(Vector([
            x.scalar("`vector`")?,
            y.scalar("`vector`")?,
            z.scalar("`vector`")?,
        ])),
        ("vector", _) => Err(Message::new(report::import::calc::VECTOR_ARGUMENTS)),
        ("mag" | "fabs" | "abs", [Vector(v)]) => Ok(Scalar(length(*v))),
        ("magSqr", [Vector(v)]) => Ok(Scalar(length(*v).powi(2))),
        ("normalised" | "hat", [Vector(v)]) => {
            let l = length(*v);
            if l == 0.0 {
                Err(Message::new(report::import::calc::ZERO_VECTOR_NORMALISED))
            } else {
                Ok(Vector(v.map(|c| c / l)))
            }
        }
        ("sqrt", _) => one(f64::sqrt),
        ("sqr", _) => one(|a| a * a),
        ("cbrt", _) => one(f64::cbrt),
        ("exp", _) => one(f64::exp),
        ("log", _) => one(f64::ln),
        ("log10", _) => one(f64::log10),
        ("sin", _) => one(f64::sin),
        ("cos", _) => one(f64::cos),
        ("tan", _) => one(f64::tan),
        ("asin", _) => one(f64::asin),
        ("acos", _) => one(f64::acos),
        ("atan", _) => one(f64::atan),
        ("sinh", _) => one(f64::sinh),
        ("cosh", _) => one(f64::cosh),
        ("tanh", _) => one(f64::tanh),
        ("fabs" | "abs" | "mag", _) => one(f64::abs),
        ("magSqr", _) => one(|a| a * a),
        ("sign", _) => one(|a| if a < 0.0 { -1.0 } else { 1.0 }),
        ("posPart", _) => one(|a| a.max(0.0)),
        ("negPart", _) => one(|a| a.min(0.0)),
        ("floor", _) => one(f64::floor),
        ("ceil", _) => one(f64::ceil),
        ("round", _) => one(f64::round),
        ("degToRad", _) => one(f64::to_radians),
        ("radToDeg", _) => one(f64::to_degrees),
        ("pow", _) => two(f64::powf),
        ("atan2", _) => two(f64::atan2),
        ("fmod", _) => two(|a, b| a % b),
        ("hypot", _) => two(f64::hypot),
        ("min", _) => two(f64::min),
        ("max", _) => two(f64::max),
        ("scalar" | "double" | "float", _) => one(|a| a),
        ("label" | "int" | "trunc", _) => one(f64::trunc),
        _ => Err(Message::new(report::import::calc::UNKNOWN_FUNCTION).with("name", name)),
    }
}

#[cfg(test)]
mod tests {
    use super::{ExprValue, Numbers, evaluate_with};
    use std::collections::BTreeMap;
    use text_src::{Message, ReportId};

    /// An expression as `#calc` works it out.
    fn evaluate(expression: &str) -> Result<ExprValue, Message<ReportId>> {
        super::evaluate(expression, Numbers::Cpp)
    }

    /// The scalar an expression evaluates to.
    fn number(expression: &str) -> f64 {
        match evaluate(expression) {
            Ok(ExprValue::Scalar(s)) => s,
            Ok(ExprValue::Whole(i)) => i as f64,
            other => panic!("`{expression}` gave {other:?}"),
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn arithmetic_respects_precedence_and_parentheses() {
        assert!(close(number("1 + 2 * 3"), 7.0));
        assert!(close(number("(1 + 2) * 3"), 9.0));
        assert!(close(number("-2 * -3"), 6.0));
        assert!(close(number("10 / 4.0 - 0.5"), 2.0));
        assert!(close(number("7 % 3 + 1"), 2.0));
    }

    #[test]
    fn exponents_in_numbers_are_read() {
        assert!(close(number("1e-3 * 2E2"), 0.2));
    }

    #[test]
    fn functions_and_constants_work() {
        assert!(close(number("sqrt(16) + pow(2, 3)"), 12.0));
        assert!(close(number("sin(pi / 2)"), 1.0));
        assert!(close(number("degToRad(180)"), std::f64::consts::PI));
        assert!(close(number("180*degToRad()"), std::f64::consts::PI));
        assert!(close(number("radToDeg()*pi()"), 180.0));
        assert!(close(number("std::max(1, 4)"), 4.0));
        assert!(close(number("2*pi()"), std::f64::consts::TAU));
        assert!(close(number("sign(-3) + sign(0) + magSqr(3)"), 9.0));
        assert!(close(
            number("constant::mathematical::pi"),
            std::f64::consts::PI
        ));
    }

    #[test]
    fn conditions_choose_between_values() {
        assert!(close(number("2 > 1 ? 5 : 6"), 5.0));
        assert!(close(number("1 >= 2 || false ? 5 : 6"), 6.0));
        assert!(close(number("true && 3 != 3 ? 1 : 0"), 0.0));
        assert!(close(number("!(1 < 2) ? 1 : 2"), 2.0));
        assert!(close(number("0 ? 1 : 2 ? 3 : 4"), 3.0), "right-associative");
        assert_eq!(evaluate("1 == 1"), Ok(ExprValue::Bool(true)));
    }

    #[test]
    fn vectors_add_scale_and_multiply() {
        assert_eq!(
            evaluate("2*vector(1, 0, 0) + vector(0, 1, 0)/2"),
            Ok(ExprValue::Vector([2.0, 0.5, 0.0]))
        );
        assert_eq!(
            evaluate("vector(1, 0, 0) ^ vector(0, 1, 0)"),
            Ok(ExprValue::Vector([0.0, 0.0, 1.0]))
        );
        assert!(close(number("vector(1, 2, 3) & vector(1, 1, 1)"), 6.0));
        assert!(close(number("mag(vector(3, 4, 0))"), 5.0));
        assert!(close(
            number("vector(1, 2, 3).y() + vector(1, 2, 3)[2]"),
            5.0
        ));
        assert!(close(number("mag(normalised(vector(0, 0, -9)))"), 1.0));
        assert_eq!(
            evaluate("-vector(1, 2, 3)"),
            Ok(ExprValue::Vector([-1.0, -2.0, -3.0]))
        );
    }

    #[test]
    fn errors_are_reported_not_panicked() {
        assert!(evaluate("1 / 0").is_err());
        assert!(evaluate("1 % 0").is_err());
        assert!(evaluate("1 +").is_err());
        assert!(evaluate("foo").is_err());
        assert!(evaluate("sqrt(1, 2)").is_err());
        assert!(evaluate("sqrt(-1)").is_err(), "NaN is rejected");
        assert!(evaluate("2 ^ 3").is_err(), "^ is the cross product");
        assert!(evaluate("vector(1, 2)").is_err());
        assert!(evaluate("vector(1, 2, 3) * vector(1, 2, 3)").is_err());
        assert!(evaluate("vector(1, 2, 3)[3]").is_err());
        assert!(evaluate("sin(vector(1, 2, 3))").is_err());
        assert!(evaluate("vector(1, 2, 3) ? 1 : 0").is_err());
        assert!(evaluate(&format!("{}1{}", "(".repeat(500), ")".repeat(500))).is_err());
        assert!(evaluate(&"-".repeat(500)).is_err());
    }

    /// What OpenFOAM 14 gives for these, with `n 3; m 2; L 3.0; x 3.5;`: whole (`W`),
    /// decimal (`D`) or boolean (`B`), and the value. Taken from its own compiler and
    /// libraries with 32-bit labels; not made by this evaluator.
    #[allow(clippy::approx_constant)] // As OpenFOAM printed them.
    const OPENFOAM: &[(&str, char, f64)] = {
        const W: char = 'W';
        const D: char = 'D';
        const B: char = 'B';
        &[
            ("n", W, 3.0),
            ("L", D, 3.0),
            ("x", D, 3.5),
            ("n / 2", W, 1.0),
            ("L / 2", D, 1.5),
            ("x / 2", D, 1.75),
            ("-n / 2", W, -1.0),
            ("-7 / 2", W, -3.0),
            ("n % 2", W, 1.0),
            ("-n % 2", W, -1.0),
            ("n / m", W, 1.0),
            ("n / L", D, 1.0),
            ("n + 1.0", D, 4.0),
            ("n * 1", W, 3.0),
            ("1/3", W, 0.0),
            ("1/3*x", D, 0.0),
            ("x*1/3", D, 1.16666666666667),
            ("2.", D, 2.0),
            ("2.0", D, 2.0),
            ("1e3", D, 1000.0),
            ("sqrt(x)", D, 1.87082869338697),
            ("sqr(x)", D, 12.25),
            ("cbrt(x)", D, 1.51829448593783),
            ("sin(x)", D, -0.35078322768962),
            ("abs(n)", W, 3.0),
            ("abs(-3)", W, 3.0),
            ("abs(x)", W, 3.0),
            ("abs(-0.75)", W, 0.0),
            ("fabs(n)", D, 3.0),
            ("fabs(x)", D, 3.5),
            ("mag(n)", W, 3.0),
            ("mag(-3)", W, 3.0),
            ("mag(x)", D, 3.5),
            ("magSqr(x)", D, 12.25),
            ("sign(n)", W, 1.0),
            ("sign(-3)", W, -1.0),
            ("sign(-3.5)", W, -1.0),
            ("posPart(x)", D, 3.5),
            ("negPart(x)", D, 0.0),
            ("posPart(n)", W, 3.0),
            ("floor(n)", D, 3.0),
            ("floor(x)", D, 3.0),
            ("ceil(n)", D, 3.0),
            ("ceil(x)", D, 4.0),
            ("round(n)", D, 3.0),
            ("round(x)", D, 4.0),
            ("trunc(n)", D, 3.0),
            ("trunc(x)", D, 3.0),
            ("degToRad(n)", D, 0.0523598775598299),
            ("degToRad(30)", D, 0.523598775598299),
            ("degToRad(30.0)", D, 0.523598775598299),
            ("radToDeg(1)", D, 57.2957795130823),
            ("radToDeg(1.0)", D, 57.2957795130823),
            ("pow(n, 2)", W, 9.0),
            ("pow(n, 2.0)", D, 9.0),
            ("pow(x, 2)", D, 12.25),
            ("pow(x, 2.0)", D, 12.25),
            ("pow(n, 0.5)", D, 1.73205080756888),
            ("atan2(x, 2)", D, 1.05165021254837),
            ("atan2(1.0, 2.0)", D, 0.463647609000806),
            ("fmod(5, 3)", D, 2.0),
            ("fmod(x, 2)", D, 1.5),
            ("hypot(3.0, 4.0)", D, 5.0),
            ("min(n, 2)", W, 2.0),
            ("min(n, 2.0)", D, 2.0),
            ("min(x, 2.0)", D, 2.0),
            ("max(n, 2)", W, 3.0),
            ("max(n, 2.5)", D, 3.0),
            ("max(n, 4.5)", D, 4.5),
            ("max(2.5, n)", D, 3.0),
            ("std::max(n, 2)", W, 3.0),
            ("scalar(n)", D, 3.0),
            ("scalar(n)/2", D, 1.5),
            ("double(n)/2", D, 1.5),
            ("float(n)/2", D, 1.5),
            ("label(x)", W, 3.0),
            ("label(x)/2", W, 1.0),
            ("int(x)", W, 3.0),
            ("int(x)/2", W, 1.0),
            ("n > 2 ? 3 : 1", W, 3.0),
            ("n > 2 ? 3 : 1.5", D, 3.0),
            ("(n > 2 ? 3 : 1.5) / 2", D, 1.5),
            ("(n > 2 ? 3 : 1) / 2", W, 1.0),
            ("n > 2", B, 1.0),
            ("n == 3.0", B, 1.0),
            ("(n > 2) + 1", W, 2.0),
            ("(n > 2) / 2", W, 0.0),
            ("!n", B, 0.0),
            ("!x", B, 0.0),
            ("n && x", B, 1.0),
            ("-(n > 2)", W, -1.0),
            ("true", B, 1.0),
            ("true + 1", W, 2.0),
            ("true ? n : x", D, 3.0),
            ("M_PI", D, 3.14159265358979),
            ("M_E", D, 2.71828182845905),
            ("round(x)/2", D, 2.0),
            ("floor(x)/2", D, 1.5),
            ("label(round(x))", W, 4.0),
            ("label(3.7)", W, 3.0),
            ("label(-3.7)", W, -3.0),
            ("int(-3.7)/2", W, -1.0),
            ("label(n > 2)", W, 1.0),
            ("scalar(1)/2", D, 0.5),
            ("scalar(1/2)", D, 0.0),
            ("pow(2, 3)", W, 8.0),
            ("pow(2, 3)/3", W, 2.0),
            ("pow(2, -1)", W, 1.0),
            ("sqr(2.0)", D, 4.0),
            ("sqr(scalar(n))", D, 9.0),
            ("n > 2 && x < 4", B, 1.0),
            ("3.7e0", D, 3.7),
            (".5", D, 0.5),
            ("5/2*2.0", D, 4.0),
            ("2.0*5/2", D, 5.0),
            ("2.0*(5/2)", D, 4.0),
            ("+n", W, 3.0),
            ("- -n", W, 3.0),
            ("std::sqrt(n)", D, 1.73205080756888),
            ("std::pow(n, 2)", D, 9.0),
            ("std::abs(-3)", W, 3.0),
            ("std::abs(-3.5)", D, 3.5),
            ("std::floor(n)", D, 3.0),
            ("std::sin(1)", D, 0.841470984807897),
            ("max(x, n)/2", D, 1.75),
        ]
    };

    /// The variables of [`OPENFOAM`].
    fn table_variables() -> BTreeMap<String, ExprValue> {
        BTreeMap::from([
            ("n".to_string(), ExprValue::Whole(3)),
            ("m".to_string(), ExprValue::Whole(2)),
            ("L".to_string(), ExprValue::Scalar(3.0)),
            ("x".to_string(), ExprValue::Scalar(3.5)),
        ])
    }

    #[test]
    fn whole_and_decimal_numbers_are_openfoams() {
        for (expression, kind, value) in OPENFOAM {
            let ours = evaluate_with(expression, &table_variables(), Numbers::Cpp)
                .unwrap_or_else(|e| panic!("`{expression}`: {}", e.resolve()))
                .value;
            let ours_kind = match ours {
                ExprValue::Whole(_) => 'W',
                ExprValue::Scalar(_) => 'D',
                ExprValue::Bool(_) => 'B',
                ExprValue::Vector(_) => 'V',
            };
            let number = ours.scalar("").unwrap();
            assert_eq!(ours_kind, *kind, "`{expression}` gives {ours:?}");
            assert!(
                (number - value).abs() <= 1e-12 * value.abs().max(1.0),
                "`{expression}` gives {ours:?}, not {value}"
            );
        }
    }

    #[test]
    fn what_openfoam_refuses_is_refused_or_marked() {
        let read = |e: &str| evaluate_with(e, &table_variables(), Numbers::Cpp);
        for refused in [
            "x % 2",
            "std::max(n, 2.0)",
            "100000*100000",
            "2147483647 + 1",
            "n/0",
        ] {
            assert!(read(refused).is_err(), "{refused}");
        }
        // It has no `sqrt` for integers: the place for a cast comes back.
        assert_eq!(read("sqrt(n) + 1").unwrap().needs_scalar, [(5, 6)]);
        assert!(
            read("sqrt(x) + std::sqrt(n)")
                .unwrap()
                .needs_scalar
                .is_empty()
        );
    }

    #[test]
    fn eval_knows_decimals_only() {
        let number = |e: &str| super::evaluate(e, Numbers::Decimal).unwrap();
        assert_eq!(number("3 / 2"), ExprValue::Scalar(1.5));
        assert_eq!(number("3.5 % 2"), ExprValue::Scalar(1.5));
    }
}
