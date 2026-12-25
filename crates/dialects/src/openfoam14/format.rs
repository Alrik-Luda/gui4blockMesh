//! Number and text formatting shared by the OpenFOAM 14 writer.

use glam::DVec3;

use crate::ExportError;
use mesh_model::Scaling;

/// File banner in the style of the OpenFOAM tutorials.
pub(crate) const BANNER: &str = r#"/*--------------------------------*- C++ -*----------------------------------*\
  =========                 |
  \\      /  F ield         | OpenFOAM: The Open Source CFD Toolbox
   \\    /   O peration     | Website:  https://openfoam.org
    \\  /    A nd           | Version:  14
     \\/     M anipulation  |
\*---------------------------------------------------------------------------*/
FoamFile
{
    format      ascii;
    class       dictionary;
    location    "system";
    object      blockMeshDict;
}
// * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * * //
"#;

/// Closing line of the file.
pub(crate) const FOOTER: &str =
    "// ************************************************************************* //\n";

/// The length units of OpenFOAM's `units` keyword, metric first, each smallest first: all
/// of the length units `foamUnits` lists (there is no `dm`). `um` is the micrometre, shown
/// as `µm` ([`unit_display_name`]).
pub const KNOWN_UNITS: [&str; 9] = ["um", "mm", "cm", "m", "km", "in", "ft", "yd", "mi"];

/// How a unit name of the `units` keyword is shown: `µm` for `um`, the name itself otherwise.
pub fn unit_display_name(unit: &str) -> &str {
    match unit {
        "um" => "µm",
        other => other,
    }
}

/// Metres per unit for the supported unit names.
pub fn metres_per_unit(unit: &str) -> Option<f64> {
    Some(match unit {
        "m" => 1.0,
        "cm" => 0.01,
        "mm" => 0.001,
        "um" => 1.0e-6,
        "km" => 1000.0,
        "in" => 0.0254,
        "ft" => 0.3048,
        "yd" => 0.9144,
        "mi" => 1609.344,
        _ => return None,
    })
}

/// Metres per dictionary unit for a scaling keyword.
pub(crate) fn scale_factor(scaling: &Scaling) -> Result<f64, ExportError> {
    let factor = match scaling {
        Scaling::None => 1.0,
        Scaling::Units(unit) => {
            metres_per_unit(unit).ok_or_else(|| ExportError::UnsupportedUnit(unit.clone()))?
        }
        Scaling::Scale(s) | Scaling::ConvertToMeters(s) => *s,
    };
    if factor.is_finite() && factor > 0.0 {
        Ok(factor)
    } else {
        Err(ExportError::InvalidScale(factor.to_string()))
    }
}

/// The significant digits `number` keeps unless an export asks for others.
pub(crate) const DEFAULT_DIGITS: u32 = 12;

/// The smallest and largest number of significant digits an export may ask for (beyond 17
/// a double has nothing more to tell).
pub const SIGNIFICANT_DIGITS_RANGE: std::ops::RangeInclusive<u32> = 4..=17;

thread_local! {
    /// The significant digits of the export running on this thread.
    static DIGITS: std::cell::Cell<u32> = const { std::cell::Cell::new(DEFAULT_DIGITS) };
    /// Lengths below this (in dictionary units) are written as 0: the model's largest extent
    /// times ten to the minus the significant digits. 0 when no model size is known.
    static ZERO_BELOW: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// Runs `write` with numbers formatted to `digits` significant digits (`None`: the default)
/// of a model whose largest extent is `extent` dictionary units, and puts the defaults back
/// afterwards. Lengths smaller than the extent's last significant digit are written as 0,
/// so the rounding left by rotations and mirrors (`-2.87e-15`) does not reach the file.
pub(crate) fn with_digits<T>(digits: Option<u32>, extent: f64, write: impl FnOnce() -> T) -> T {
    let digits = digits.unwrap_or(DEFAULT_DIGITS).clamp(
        *SIGNIFICANT_DIGITS_RANGE.start(),
        *SIGNIFICANT_DIGITS_RANGE.end(),
    );
    let zero_below = if extent.is_finite() && extent > 0.0 {
        extent * 10f64.powi(-(digits as i32))
    } else {
        0.0
    };
    let before = DIGITS.with(|d| d.replace(digits));
    let zero_before = ZERO_BELOW.with(|z| z.replace(zero_below));
    let result = write();
    DIGITS.with(|d| d.set(before));
    ZERO_BELOW.with(|z| z.set(zero_before));
    result
}

/// Formats a length with at most 12 significant digits (or as many as the export asks for,
/// `with_digits`), so `0.3 / 0.001` prints as `300`; lengths too small for the model's size
/// print as `0`.
pub(crate) fn number(value: f64) -> String {
    if value.abs() < ZERO_BELOW.with(|z| z.get()) {
        return "0".to_string();
    }
    let decimals = DIGITS.with(|d| d.get()).saturating_sub(1) as usize;
    let rounded: f64 = format!("{value:.decimals$e}").parse().unwrap_or(value);
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    format!("{rounded}")
}

/// How many units in the last place a value may be from a short number and still be
/// written as that number: the rounding of a few operations.
const DUST_ULPS: f64 = 4.0;
/// The longest number (in significant digits) that dust is snapped to.
const SHORT_DIGITS: usize = 12;

/// Formats a value that is not a length (an angle, a ratio, a fraction, an axis component)
/// exactly, as the shortest text that reads back to the same value, so a re-import changes
/// nothing; except that a value within a few units in the last place of a short number
/// (up to 12 significant digits) is written as that number, so the rounding of arithmetic
/// (`90.00000000000001`, `0.30000000000000004`) does not reach the file.
pub fn exact(value: f64) -> String {
    let value = if value == 0.0 { 0.0 } else { value };
    let dust = value.abs() * f64::EPSILON * DUST_ULPS;
    for digits in 1..=SHORT_DIGITS {
        let decimals = digits - 1;
        if let Ok(short) = format!("{value:.decimals$e}").parse::<f64>()
            && (short - value).abs() <= dust
        {
            let short = if short == 0.0 { 0.0 } else { short };
            return format!("{short}");
        }
    }
    format!("{value}")
}

/// Formats a model-space (metres) point in dictionary units.
pub(crate) fn point(position: DVec3, factor: f64) -> String {
    format!(
        "({} {} {})",
        number(position.x / factor),
        number(position.y / factor),
        number(position.z / factor)
    )
}

/// Components of a direction smaller than this, relative to its length, are written as 0.
const DIRECTION_ZERO_BELOW: f64 = 1e-12;

/// Formats a direction vector (not scaled); components that are only rounding left over
/// (below a trillionth of its length) are written as 0.
pub(crate) fn direction(axis: DVec3) -> String {
    let tiny = axis.length() * DIRECTION_ZERO_BELOW;
    let clean = |c: f64| if c.abs() < tiny { 0.0 } else { c };
    format!(
        "({} {} {})",
        exact(clean(axis.x)),
        exact(clean(axis.y)),
        exact(clean(axis.z))
    )
}

/// True if `name` can be written as a bare dictionary word: not empty, not a number, and
/// none of the characters that end a word or start something else in a dictionary
/// (brackets, quotes, `;`, `,`, `$` and `#`), nor `/` and `\`, which scope variables. The one
/// rule for every name the program writes: points, blocks, zones, patches, regions,
/// couples.
pub fn is_valid_word(name: &str) -> bool {
    !name.is_empty()
        && name.parse::<f64>().is_err()
        && !name
            .chars()
            .any(|c| c.is_whitespace() || "\"'(){}[];#$,/\\".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_lose_floating_point_noise() {
        assert_eq!(number(0.3 / 0.001), "300");
        assert_eq!(number(0.1 + 0.2), "0.3");
        assert_eq!(number(-0.0), "0");
        assert_eq!(number(1.5e-7), "0.00000015");
    }

    #[test]
    fn lengths_too_small_for_the_model_are_written_as_zero() {
        // A 200 mm model: 12 digits reach down to 2e-10 mm.
        with_digits(None, 200.0, || {
            assert_eq!(number(-0.00000000000000287), "0");
            assert_eq!(number(1.0e-11), "0");
            assert_eq!(number(17.0), "17");
            assert_eq!(number(0.000001), "0.000001");
        });
        // Outside an export nothing is cut.
        assert_eq!(number(1.0e-11), "0.00000000001");
    }

    #[test]
    fn ratios_and_angles_lose_rounding_dust_but_keep_what_was_typed() {
        assert_eq!(exact(90.00000000000001), "90");
        assert_eq!(exact(0.1 * 3.0), "0.3");
        assert_eq!(exact(1.0 / (1.0 / 5.0)), "5");
        assert_eq!(exact(-0.0), "0");
        // Typed values come back as typed, however long.
        for typed in [
            "0.123456789012345",
            "70.52877936550932",
            "1e-20",
            "123456.789",
            "-4.5",
        ] {
            assert_eq!(
                exact(typed.parse().unwrap()).parse::<f64>().unwrap(),
                typed.parse::<f64>().unwrap()
            );
        }
    }

    #[test]
    fn directions_drop_rounding_left_over() {
        let normal = DVec3::new(0.6, -0.8, 6.123e-17);
        assert_eq!(direction(normal), "(0.6 -0.8 0)");
    }

    #[test]
    fn unit_names_map_to_factors() {
        assert_eq!(scale_factor(&Scaling::Units("mm".into())), Ok(0.001));
        assert!(scale_factor(&Scaling::Units("parsec".into())).is_err());
        assert!(scale_factor(&Scaling::Scale(0.0)).is_err());
    }

    #[test]
    fn words_exclude_numbers_and_specials() {
        assert!(is_valid_word("inlet"));
        assert!(!is_valid_word("12"));
        assert!(!is_valid_word("a b"));
        assert!(!is_valid_word(""));
        assert!(!is_valid_word("a/b"), "a scope, not a name");
    }
}
