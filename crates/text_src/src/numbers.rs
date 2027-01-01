//! Numbers shown to the user and typed by them: the one place that turns a number into text
//! for the interface and back, so every field, label and status line writes numbers alike.
//!
//! Shown numbers drop trailing zeros and never show `-0`. Typed numbers take a point or a
//! comma as the decimal separator. When a language with a comma comes, its separator goes
//! in here and nowhere else.

/// The decimals a number field shows: enough for any length a person types.
pub const FIELD_DECIMALS: usize = 6;

/// `value` with at most `n` decimals, trailing zeros dropped: `decimals(22.5, 2)` is
/// `22.5`, `decimals(90.0, 3)` is `90`, and a value that rounds to zero is `0`, never `-0`.
pub fn decimals(value: f64, n: usize) -> String {
    if !value.is_finite() {
        return format!("{value}");
    }
    let text = format!("{value:.n$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        &text
    };
    if text == "-0" {
        "0".to_string()
    } else {
        text.to_string()
    }
}

/// `value` to `n` significant digits, trailing zeros dropped: `significant(0.5433413, 4)` is
/// `0.5433`, `significant(12345.6, 4)` is `12346` (whole digits are never cut).
pub fn significant(value: f64, n: usize) -> String {
    if value == 0.0 || !value.is_finite() {
        return decimals(value, 0);
    }
    let whole_digits = value.abs().log10().floor() as i64 + 1;
    let n = n as i64;
    decimals(value, (n - whole_digits).max(0) as usize)
}

/// `value` to `n` significant digits, with a power of ten where it is below a thousandth or a
/// million and more: `compact(1.2345e-9, 3)` is `1.23e-9`, `compact(12.345, 3)` is `12.3`.
pub fn compact(value: f64, n: usize) -> String {
    if value == 0.0 || !value.is_finite() || (1e-3..1e6).contains(&value.abs()) {
        return significant(value, n);
    }
    let text = format!("{value:.*e}", n.saturating_sub(1));
    let Some((digits, power)) = text.split_once('e') else {
        return text;
    };
    let digits = if digits.contains('.') {
        digits.trim_end_matches('0').trim_end_matches('.')
    } else {
        digits
    };
    format!("{digits}e{power}")
}

/// What a number field shows for `value`: [`FIELD_DECIMALS`] decimals at most.
pub fn field_text(value: f64) -> String {
    decimals(value, FIELD_DECIMALS)
}

/// The number typed into a field: a point or a comma as the decimal separator, spaces
/// around ignored; `None` if it is not a finite number.
pub fn parse_field(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn very_small_and_very_large_numbers_get_a_power_of_ten() {
        for (value, text) in [
            (1.2345e-9, "1.23e-9"),
            (-4.0e-7, "-4e-7"),
            (12.345, "12.3"),
            (0.0012, "0.0012"),
            (2.5e7, "2.5e7"),
            (0.0, "0"),
        ] {
            assert_eq!(compact(value, 3), text);
        }
        assert_eq!(compact(f64::INFINITY, 3), "inf");
    }

    #[test]
    fn shown_numbers_drop_trailing_zeros_and_minus_zero() {
        assert_eq!(decimals(22.5, 2), "22.5");
        assert_eq!(decimals(90.0, 3), "90");
        assert_eq!(decimals(13.3333, 2), "13.33");
        assert_eq!(decimals(-0.0000001, 6), "0");
        assert_eq!(decimals(1200.0, 0), "1200");
        assert_eq!(field_text(0.1), "0.1");
    }

    #[test]
    fn significant_digits_keep_whole_digits() {
        assert_eq!(significant(0.5433413, 4), "0.5433");
        assert_eq!(significant(1.630023, 4), "1.63");
        assert_eq!(significant(1.0, 4), "1");
        assert_eq!(significant(12345.6, 4), "12346");
        assert_eq!(significant(0.0, 4), "0");
    }

    #[test]
    fn typed_numbers_take_a_point_or_a_comma() {
        assert_eq!(parse_field(" 1,5 "), Some(1.5));
        assert_eq!(parse_field("2.25"), Some(2.25));
        assert_eq!(parse_field("abc"), None);
        assert_eq!(parse_field("inf"), None);
    }
}
