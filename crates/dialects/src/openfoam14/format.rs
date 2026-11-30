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
}

/// Runs `write` with numbers formatted to `digits` significant digits (`None`: the default),
/// and puts the default back afterwards.
pub(crate) fn with_digits<T>(digits: Option<u32>, write: impl FnOnce() -> T) -> T {
    let digits = digits.unwrap_or(DEFAULT_DIGITS).clamp(
        *SIGNIFICANT_DIGITS_RANGE.start(),
        *SIGNIFICANT_DIGITS_RANGE.end(),
    );
    let before = DIGITS.with(|d| d.replace(digits));
    let result = write();
    DIGITS.with(|d| d.set(before));
    result
}

/// Formats a number with at most 12 significant digits (or as many as the export asks for,
/// `with_digits`), so `0.3 / 0.001` prints as `300`.
pub(crate) fn number(value: f64) -> String {
    let decimals = DIGITS.with(|d| d.get()).saturating_sub(1) as usize;
    let rounded: f64 = format!("{value:.decimals$e}").parse().unwrap_or(value);
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    format!("{rounded}")
}

/// Formats a number exactly (shortest text that reads back to the same value). Used for values
/// that are not scaled, such as angles, ratios and axes, so a re-import changes nothing.
pub(crate) fn exact(value: f64) -> String {
    let value = if value == 0.0 { 0.0 } else { value };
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

/// Formats a direction vector (not scaled).
pub(crate) fn direction(axis: DVec3) -> String {
    format!("({} {} {})", exact(axis.x), exact(axis.y), exact(axis.z))
}

/// The rule of [`is_valid_word`] in words, for messages that turn a name down.
pub const WORD_RULES: &str =
    "no spaces, quotes, brackets, `;`, `,`, `/`, `$` or `#`, and not a number";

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
